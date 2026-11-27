use crate::config::{AiProvider, AppConfig};
use crate::parser::{
    format_amount_token, format_vendor_slug, parse_localized_number, ParsedReceipt,
};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::DynamicImage;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;

const AI_SYSTEM_PROMPT: &str = "You extract structured fields from bills, invoices, and receipts. \
Return ONLY a compact JSON object with keys: date (YYYY-MM-DD or empty), vendor (short clean merchant or school name without PT/CV/Sdn Bhd), \
amount (numeric total paid or amount due, ignore cash/change/subtotal), currency (Rp, RM, USD, EUR, TL, GBP, SGD, or empty), \
invoice (invoice or receipt number or empty), category (one of Yuran Siswa, Listrik, Internet, Air, BBM, Belanja, Makan, Transport, Kesehatan, Bank, Lainnya), \
is_student_fee (boolean, true if tuition/SPP/yuran/school/madrasah student fee receipt), student_name (student full name or empty).";

#[derive(Debug, Deserialize)]
struct AiJsonReceipt {
    #[serde(default)]
    date: String,
    #[serde(default)]
    vendor: String,
    #[serde(default)]
    amount: Value,
    #[serde(default)]
    currency: String,
    #[serde(default)]
    invoice: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    is_student_fee: bool,
    #[serde(default)]
    student_name: String,
}

pub fn extract_with_ai_image(
    img: &DynamicImage,
    config: &AppConfig,
) -> Result<ParsedReceipt, String> {
    let jpeg_bytes = encode_resized_jpeg(img, 1400)?;
    let b64 = BASE64_STANDARD.encode(&jpeg_bytes);
    match config.ai_provider {
        AiProvider::Gemini => call_gemini_api(&b64, "image/jpeg", config),
        AiProvider::OpenAiCompatible => call_openai_compatible_api(&b64, config),
    }
}

pub fn extract_with_ai_pdf(path: &Path, config: &AppConfig) -> Result<ParsedReceipt, String> {
    match config.ai_provider {
        AiProvider::Gemini => {
            let bytes = fs::read(path).map_err(|e| format!("Gagal membaca PDF untuk AI: {e}"))?;
            let b64 = BASE64_STANDARD.encode(&bytes);
            call_gemini_api(&b64, "application/pdf", config)
        }
        AiProvider::OpenAiCompatible => Err(
            "OpenAI-compatible Vision memerlukan gambar atau PDF scan yang berisi gambar."
                .to_string(),
        ),
    }
}

fn encode_resized_jpeg(img: &DynamicImage, max_dim: u32) -> Result<Vec<u8>, String> {
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        img.clone()
    };
    let rgb = resized.to_rgb8();
    let mut buf = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut buf, 82);
    encoder
        .encode_image(&rgb)
        .map_err(|e| format!("Gagal encode JPEG untuk AI: {e}"))?;
    Ok(buf)
}

fn call_gemini_api(
    base64_data: &str,
    mime_type: &str,
    config: &AppConfig,
) -> Result<ParsedReceipt, String> {
    let api_key = config.ai_api_key.trim();
    if api_key.is_empty() {
        return Err("API key Gemini belum diisi.".to_string());
    }
    let endpoint = config.ai_endpoint.trim().trim_end_matches('/');
    let model = config.ai_model.trim();
    let url = format!("{endpoint}/v1beta/models/{model}:generateContent?key={api_key}");

    let payload = json!({
        "contents": [{
            "parts": [
                { "text": AI_SYSTEM_PROMPT },
                {
                    "inline_data": {
                        "mime_type": mime_type,
                        "data": base64_data
                    }
                }
            ]
        }],
        "generationConfig": {
            "temperature": 0.1,
            "responseMimeType": "application/json"
        }
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(35))
        .build();
    let resp = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .send_json(payload)
        .map_err(|e| format!("Permintaan Gemini gagal: {e}"))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| format!("Respons Gemini bukan JSON valid: {e}"))?;
    let text = body["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| "Respons Gemini tidak memuat teks JSON.".to_string())?;

    parse_ai_json_response(text)
}

fn call_openai_compatible_api(
    base64_jpeg: &str,
    config: &AppConfig,
) -> Result<ParsedReceipt, String> {
    let api_key = config.ai_api_key.trim();
    if api_key.is_empty() {
        return Err("API key OpenAI-compatible belum diisi.".to_string());
    }
    let url = config.ai_endpoint.trim();
    let model = config.ai_model.trim();

    let payload = json!({
        "model": model,
        "temperature": 0.1,
        "messages": [
            { "role": "system", "content": AI_SYSTEM_PROMPT },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": "Extract receipt fields as strict JSON." },
                    {
                        "type": "image_url",
                        "image_url": {
                            "url": format!("data:image/jpeg;base64,{base64_jpeg}")
                        }
                    }
                ]
            }
        ]
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(35))
        .build();
    let resp = agent
        .post(url)
        .set("Content-Type", "application/json")
        .set("Authorization", &format!("Bearer {api_key}"))
        .send_json(payload)
        .map_err(|e| format!("Permintaan OpenAI API gagal: {e}"))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| format!("Respons OpenAI API bukan JSON valid: {e}"))?;
    let text = body["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| "Respons OpenAI API tidak memuat konten.".to_string())?;

    parse_ai_json_response(text)
}

pub fn parse_ai_json_response(raw: &str) -> Result<ParsedReceipt, String> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed)
        .trim()
        .strip_suffix("```")
        .unwrap_or(trimmed)
        .trim();

    let json_slice = if let (Some(start), Some(end)) = (stripped.find('{'), stripped.rfind('}')) {
        &stripped[start..=end]
    } else {
        stripped
    };

    let dto: AiJsonReceipt = serde_json::from_str(json_slice)
        .map_err(|e| format!("Format JSON dari AI tidak sesuai: {e}"))?;

    let currency = dto.currency.trim().to_string();
    let amount_raw = match &dto.amount {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => String::new(),
    };

    let amount = if amount_raw.is_empty() {
        String::new()
    } else if let Some(val) = parse_localized_number(
        amount_raw
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .trim_end_matches(|c: char| !c.is_ascii_digit()),
        &currency,
    ) {
        format_amount_token(val, &currency)
    } else {
        amount_raw
    };

    let vendor = format_vendor_slug(&dto.vendor);

    let category = dto.category.trim().to_string();
    let is_student_fee = dto.is_student_fee || category.eq_ignore_ascii_case("Yuran Siswa");

    Ok(ParsedReceipt {
        date: dto.date.trim().to_string(),
        date_from_file_mtime: false,
        vendor,
        amount,
        currency,
        invoice: dto.invoice.trim().to_string(),
        category: if is_student_fee && category.is_empty() {
            "Yuran Siswa".to_string()
        } else {
            category
        },
        is_student_fee,
        student_name: dto.student_name.trim().to_string(),
    })
}
