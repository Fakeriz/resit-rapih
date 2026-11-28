pub mod ocr_ai;
pub mod ocr_offline;
pub mod pdf;

use crate::config::{AppConfig, OcrMode};
use crate::parser::{
    apply_guardian_mappings, classify_category, parse_receipt_text, ParsedReceipt,
};
use chrono::{DateTime, Local, NaiveDate};
use image::imageops::FilterType;
use image::DynamicImage;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionSource {
    PdfDigital,
    PdfScannedOcr,
    OfflineOcr,
    AiVision,
    FallbackOnly,
}

impl ExtractionSource {
    pub fn label(self) -> &'static str {
        match self {
            ExtractionSource::PdfDigital => "PDF Digital",
            ExtractionSource::PdfScannedOcr => "PDF Scan + Offline OCR",
            ExtractionSource::OfflineOcr => "Offline OCR",
            ExtractionSource::AiVision => "AI Vision",
            ExtractionSource::FallbackOnly => "Metadata File",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThumbnailData {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ExtractionOutcome {
    pub parsed: ParsedReceipt,
    pub raw_text: String,
    pub source: ExtractionSource,
    pub thumbnail: Option<ThumbnailData>,
    pub warning: Option<String>,
    pub file_sha256: String,
}

pub fn compute_bytes_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn compute_file_sha256(path: &Path) -> String {
    match fs::read(path) {
        Ok(bytes) => compute_bytes_sha256(&bytes),
        Err(_) => String::new(),
    }
}

pub fn make_thumbnail(img: &DynamicImage, max_dim: u32) -> ThumbnailData {
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        img.clone()
    };
    let rgba_img = resized.to_rgba8();
    ThumbnailData {
        width: rgba_img.width() as usize,
        height: rgba_img.height() as usize,
        rgba: rgba_img.into_raw(),
    }
}

pub fn file_mtime_date(path: &Path) -> Option<NaiveDate> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dt: DateTime<Local> = modified.into();
    Some(dt.date_naive())
}

pub fn extract_document(path: &Path, config: &AppConfig) -> Result<ExtractionOutcome, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mtime = file_mtime_date(path);
    let file_sha256 = compute_file_sha256(path);

    let mut outcome = match ext.as_str() {
        "pdf" => extract_pdf_document(path, config, mtime)?,
        "jpg" | "jpeg" | "png" => extract_image_document(path, config, mtime)?,
        _ => return Err(format!("Format file tidak didukung: .{ext}")),
    };
    outcome.file_sha256 = file_sha256;
    apply_guardian_mappings(
        &mut outcome.parsed,
        &outcome.raw_text,
        &config.guardian_mappings,
    );
    crate::mali_sync::apply_mali_student_cache(
        &mut outcome.parsed,
        &outcome.raw_text,
        &config.mali.cached_students,
    );
    Ok(outcome)
}

fn extract_pdf_document(
    path: &Path,
    config: &AppConfig,
    mtime: Option<NaiveDate>,
) -> Result<ExtractionOutcome, String> {
    let pdf_res = pdf::extract_pdf(path)?;
    let thumbnail = pdf_res
        .embedded_images
        .first()
        .map(|img| make_thumbnail(img, 520));

    let ai_ready = !config.ai_api_key.trim().is_empty();

    // If user explicitly chose AI Vision Always and has an API key
    if config.ocr_mode == OcrMode::AiVisionAlways && ai_ready {
        let ai_attempt = if let Some(first_img) = pdf_res.embedded_images.first() {
            ocr_ai::extract_with_ai_image(first_img, config)
        } else {
            ocr_ai::extract_with_ai_pdf(path, config)
        };
        match ai_attempt {
            Ok(mut parsed) => {
                apply_mtime_and_category(&mut parsed, mtime, &pdf_res.text);
                return Ok(ExtractionOutcome {
                    parsed,
                    raw_text: if pdf_res.text.is_empty() {
                        "[Diekstrak langsung oleh AI Vision dari PDF]".to_string()
                    } else {
                        pdf_res.text
                    },
                    source: ExtractionSource::AiVision,
                    thumbnail,
                    warning: None,
                    file_sha256: String::new(),
                });
            }
            Err(ai_err) => {
                // Fall back to offline text if available, carrying warning
                let mut outcome = build_offline_pdf_outcome(pdf_res, config, mtime, thumbnail);
                outcome.warning = Some(format!(
                    "AI Vision gagal ({ai_err}); memakai ekstraksi lokal."
                ));
                return Ok(outcome);
            }
        }
    }

    let mut outcome = build_offline_pdf_outcome(pdf_res.clone(), config, mtime, thumbnail.clone());

    // Hybrid AI fallback if vendor or amount is missing
    if config.ocr_mode == OcrMode::HybridAiFallback
        && ai_ready
        && (outcome.parsed.vendor.is_empty() || outcome.parsed.amount.is_empty())
    {
        let ai_attempt = if let Some(first_img) = pdf_res.embedded_images.first() {
            ocr_ai::extract_with_ai_image(first_img, config)
        } else {
            ocr_ai::extract_with_ai_pdf(path, config)
        };
        match ai_attempt {
            Ok(ai_parsed) => {
                merge_ai_parsed(&mut outcome.parsed, ai_parsed, mtime);
                outcome.source = ExtractionSource::AiVision;
                outcome.warning = None;
            }
            Err(ai_err) => {
                outcome.warning = Some(format!("Fallback AI gagal: {ai_err}"));
            }
        }
    }

    Ok(outcome)
}

fn build_offline_pdf_outcome(
    pdf_res: pdf::PdfExtraction,
    config: &AppConfig,
    mtime: Option<NaiveDate>,
    thumbnail: Option<ThumbnailData>,
) -> ExtractionOutcome {
    if !pdf_res.is_scanned_fallback {
        let parsed = parse_receipt_text(&pdf_res.text, &config.custom_vendor_aliases, mtime);
        return ExtractionOutcome {
            parsed,
            raw_text: pdf_res.text,
            source: ExtractionSource::PdfDigital,
            thumbnail,
            warning: None,
            file_sha256: String::new(),
        };
    }

    // Scanned PDF: run offline OCR on embedded page images
    let mut combined_text = String::new();
    let mut warning = None;
    for img in pdf_res.embedded_images.iter().take(2) {
        match ocr_offline::run_offline_ocr(img) {
            Ok(txt) => {
                if !combined_text.is_empty() {
                    combined_text.push('\n');
                }
                combined_text.push_str(&txt);
            }
            Err(err) => {
                warning = Some(err);
            }
        }
    }

    let final_text = if combined_text.trim().is_empty() {
        pdf_res.text
    } else {
        combined_text
    };
    let parsed = parse_receipt_text(&final_text, &config.custom_vendor_aliases, mtime);
    let source = if final_text.trim().is_empty() {
        ExtractionSource::FallbackOnly
    } else {
        ExtractionSource::PdfScannedOcr
    };

    ExtractionOutcome {
        parsed,
        raw_text: final_text,
        source,
        thumbnail,
        warning,
        file_sha256: String::new(),
    }
}

fn extract_image_document(
    path: &Path,
    config: &AppConfig,
    mtime: Option<NaiveDate>,
) -> Result<ExtractionOutcome, String> {
    let img = image::open(path).map_err(|e| format!("Gagal membaca gambar: {e}"))?;
    let thumbnail = Some(make_thumbnail(&img, 520));
    let ai_ready = !config.ai_api_key.trim().is_empty();

    if config.ocr_mode == OcrMode::AiVisionAlways && ai_ready {
        match ocr_ai::extract_with_ai_image(&img, config) {
            Ok(mut parsed) => {
                apply_mtime_and_category(&mut parsed, mtime, "");
                return Ok(ExtractionOutcome {
                    parsed,
                    raw_text: "[Diekstrak langsung oleh AI Vision dari gambar]".to_string(),
                    source: ExtractionSource::AiVision,
                    thumbnail,
                    warning: None,
                    file_sha256: String::new(),
                });
            }
            Err(ai_err) => {
                let mut offline = run_offline_image_outcome(&img, config, mtime, thumbnail);
                offline.warning = Some(format!("AI Vision gagal ({ai_err}); memakai OCR offline."));
                return Ok(offline);
            }
        }
    }

    let mut outcome = run_offline_image_outcome(&img, config, mtime, thumbnail);

    if config.ocr_mode == OcrMode::HybridAiFallback
        && ai_ready
        && (outcome.parsed.vendor.is_empty() || outcome.parsed.amount.is_empty())
    {
        match ocr_ai::extract_with_ai_image(&img, config) {
            Ok(ai_parsed) => {
                merge_ai_parsed(&mut outcome.parsed, ai_parsed, mtime);
                outcome.source = ExtractionSource::AiVision;
                outcome.warning = None;
            }
            Err(ai_err) => {
                outcome.warning = Some(format!("Fallback AI gagal: {ai_err}"));
            }
        }
    }

    Ok(outcome)
}

fn run_offline_image_outcome(
    img: &DynamicImage,
    config: &AppConfig,
    mtime: Option<NaiveDate>,
    thumbnail: Option<ThumbnailData>,
) -> ExtractionOutcome {
    match ocr_offline::run_offline_ocr(img) {
        Ok(raw_text) => {
            let parsed = parse_receipt_text(&raw_text, &config.custom_vendor_aliases, mtime);
            ExtractionOutcome {
                parsed,
                raw_text,
                source: ExtractionSource::OfflineOcr,
                thumbnail,
                warning: None,
                file_sha256: String::new(),
            }
        }
        Err(err) => {
            let parsed = parse_receipt_text("", &config.custom_vendor_aliases, mtime);
            ExtractionOutcome {
                parsed,
                raw_text: String::new(),
                source: ExtractionSource::FallbackOnly,
                thumbnail,
                warning: Some(err),
                file_sha256: String::new(),
            }
        }
    }
}

fn apply_mtime_and_category(
    parsed: &mut ParsedReceipt,
    mtime: Option<NaiveDate>,
    fallback_text: &str,
) {
    if parsed.date.trim().is_empty() {
        if let Some(d) = mtime {
            parsed.date = d.format("%Y-%m-%d").to_string();
            parsed.date_from_file_mtime = true;
        }
    }
    if parsed.category.trim().is_empty() {
        parsed.category = classify_category(&parsed.vendor, fallback_text);
    }
}

fn merge_ai_parsed(target: &mut ParsedReceipt, ai: ParsedReceipt, mtime: Option<NaiveDate>) {
    if !ai.date.trim().is_empty() {
        target.date = ai.date;
        target.date_from_file_mtime = false;
    } else if target.date.trim().is_empty() {
        if let Some(d) = mtime {
            target.date = d.format("%Y-%m-%d").to_string();
            target.date_from_file_mtime = true;
        }
    }
    if !ai.vendor.trim().is_empty() {
        target.vendor = ai.vendor;
    }
    if !ai.amount.trim().is_empty() {
        target.amount = ai.amount;
    }
    if !ai.currency.trim().is_empty() {
        target.currency = ai.currency;
    }
    if !ai.invoice.trim().is_empty() {
        target.invoice = ai.invoice;
    }
    if !ai.category.trim().is_empty() {
        target.category = ai.category;
    }
    if ai.is_student_fee {
        target.is_student_fee = true;
        if target.category.trim().is_empty() || target.category == "Lainnya" {
            target.category = "Yuran Siswa".to_string();
        }
    }
    if !ai.student_name.trim().is_empty() {
        target.student_name = ai.student_name;
    }
}
