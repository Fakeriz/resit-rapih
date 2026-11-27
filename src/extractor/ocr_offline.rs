use image::imageops::FilterType;
use image::DynamicImage;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct OcrWordBox {
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub text: String,
}

/// Groups OCR word bounding boxes onto horizontal receipt rows so left-aligned labels
/// ("TOTAL") and right-aligned amounts ("Rp 125.000") reconstruct onto a single line.
pub fn reconstruct_physical_rows(words: &[OcrWordBox]) -> String {
    if words.is_empty() {
        return String::new();
    }

    let mut sorted: Vec<&OcrWordBox> = words.iter().filter(|w| !w.text.trim().is_empty()).collect();
    if sorted.is_empty() {
        return String::new();
    }

    sorted.sort_by(|a, b| {
        let ay = a.y + a.height * 0.5;
        let by = b.y + b.height * 0.5;
        ay.total_cmp(&by).then_with(|| a.x.total_cmp(&b.x))
    });

    let mut rows: Vec<(f32, f32, Vec<&OcrWordBox>)> = Vec::new();
    for word in sorted {
        let center_y = word.y + word.height * 0.5;
        let mut placed = false;

        for (row_center, row_avg_h, row_words) in rows.iter_mut() {
            let threshold = (*row_avg_h).max(word.height).max(4.0) * 0.6;
            if (center_y - *row_center).abs() <= threshold {
                let n = row_words.len() as f32;
                *row_center = (*row_center * n + center_y) / (n + 1.0);
                *row_avg_h = (*row_avg_h * n + word.height) / (n + 1.0);
                row_words.push(word);
                placed = true;
                break;
            }
        }

        if !placed {
            rows.push((center_y, word.height.max(4.0), vec![word]));
        }
    }

    rows.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut lines = Vec::with_capacity(rows.len());
    for (_, _, mut row_words) in rows {
        row_words.sort_by(|a, b| a.x.total_cmp(&b.x));
        let line = row_words
            .into_iter()
            .map(|w| w.text.trim())
            .collect::<Vec<_>>()
            .join(" ");
        if !line.is_empty() {
            lines.push(line);
        }
    }

    lines.join("\n")
}

pub fn preprocess_for_ocr(img: &DynamicImage) -> DynamicImage {
    if img.width() < 900 && img.width() > 0 && img.height() > 0 {
        img.resize(
            img.width().saturating_mul(2),
            img.height().saturating_mul(2),
            FilterType::Lanczos3,
        )
    } else {
        img.clone()
    }
}

pub fn run_offline_ocr(img: &DynamicImage) -> Result<String, String> {
    let prepared = preprocess_for_ocr(img);

    #[cfg(windows)]
    {
        match run_winrt_ocr(&prepared) {
            Ok(text) => Ok(text),
            Err(win_err) => {
                if let Ok(tess) = run_tesseract_cli(&prepared) {
                    return Ok(tess);
                }
                Err(format!(
                    "Windows Native OCR gagal ({win_err}). Pastikan paket bahasa Windows OCR terpasang atau aktifkan AI Vision di Pengaturan."
                ))
            }
        }
    }

    #[cfg(not(windows))]
    {
        match run_tesseract_cli(&prepared) {
            Ok(text) => Ok(text),
            Err(_) => Err(
                "OCR offline pada Linux membutuhkan `tesseract` di PATH (di Windows memakai Windows Native OCR tanpa instalasi tambahan).".to_string(),
            ),
        }
    }
}

#[cfg(windows)]
fn run_winrt_ocr(img: &DynamicImage) -> Result<String, String> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    // Initialize WinRT apartment on current worker thread (ignore already-initialized)
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };

    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut bgra = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for px in rgba.as_raw().as_chunks::<4>().0 {
        bgra.push(px[2]); // B
        bgra.push(px[1]); // G
        bgra.push(px[0]); // R
        bgra.push(px[3]); // A
    }

    let writer = DataWriter::new().map_err(|e| format!("DataWriter error: {e}"))?;
    writer
        .WriteBytes(&bgra)
        .map_err(|e| format!("WriteBytes error: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("DetachBuffer error: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Ignore,
    )
    .map_err(|e| format!("SoftwareBitmap error: {e}"))?;

    let engine = match OcrEngine::TryCreateFromUserProfileLanguages() {
        Ok(eng) => eng,
        Err(_) => {
            let langs = OcrEngine::AvailableRecognizerLanguages()
                .map_err(|e| format!("AvailableRecognizerLanguages error: {e}"))?;
            let count = langs.Size().unwrap_or(0);
            if count == 0 {
                return Err("Tidak ada bahasa OCR Windows yang tersedia.".to_string());
            }
            let first = langs
                .GetAt(0)
                .map_err(|e| format!("Gagal membaca bahasa OCR: {e}"))?;
            OcrEngine::TryCreateFromLanguage(&first)
                .map_err(|e| format!("Gagal membuat OcrEngine: {e}"))?
        }
    };

    let async_op = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("RecognizeAsync error: {e}"))?;
    let ocr_result = async_op
        .get()
        .map_err(|e| format!("RecognizeAsync wait error: {e}"))?;

    let mut boxes = Vec::new();
    let lines = ocr_result
        .Lines()
        .map_err(|e| format!("OcrResult::Lines error: {e}"))?;
    for line in lines {
        if let Ok(words) = line.Words() {
            for word in words {
                if let (Ok(rect), Ok(text)) = (word.BoundingRect(), word.Text()) {
                    boxes.push(OcrWordBox {
                        x: rect.X,
                        y: rect.Y,
                        height: rect.Height,
                        text: text.to_string_lossy(),
                    });
                }
            }
        }
    }

    if boxes.is_empty() {
        return ocr_result
            .Text()
            .map(|t| t.to_string_lossy())
            .map_err(|e| format!("OcrResult::Text error: {e}"));
    }

    Ok(reconstruct_physical_rows(&boxes))
}

fn run_tesseract_cli(img: &DynamicImage) -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = std::env::temp_dir().join(format!(
        "resit_rapih_ocr_{}_{}.png",
        std::process::id(),
        stamp
    ));

    img.save(&tmp_path)
        .map_err(|e| format!("Gagal membuat file sementara OCR: {e}"))?;

    let output = Command::new("tesseract")
        .arg(&tmp_path)
        .arg("stdout")
        .arg("-l")
        .arg("ind+eng")
        .output()
        .or_else(|_| {
            Command::new("tesseract")
                .arg(&tmp_path)
                .arg("stdout")
                .arg("-l")
                .arg("eng")
                .output()
        });

    let _ = fs::remove_file(&tmp_path);

    let out = output.map_err(|e| format!("tesseract tidak tersedia: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("tesseract gagal: {}", stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}
