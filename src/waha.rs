use crate::config::{WahaConfig, DEFAULT_WAHA_CAPTION_TEMPLATE, DEFAULT_WAHA_SESSION};
use crate::parser::ParsedReceipt;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

pub use crate::parser::match_teacher_index;

const DEFAULT_TYPING_DELAY_MS: u64 = 1100;

pub fn redact_secret(text: &str, secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return text.to_string();
    }
    let out = text.replace(trimmed, "<REDACTED>");
    if secret != trimmed && !secret.is_empty() {
        out.replace(secret, "<REDACTED>")
    } else {
        out
    }
}

pub fn normalize_wa_chat_id(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Nomor WhatsApp atau Chat ID tidak boleh kosong.".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    for suffix in ["@c.us", "@g.us", "@lid"] {
        if lower.ends_with(suffix) {
            let local_raw = &trimmed[..trimmed.len() - suffix.len()];
            let local: String = local_raw
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
                .collect();
            if local.is_empty() {
                return Err(format!(
                    "Bagian ID sebelum '{suffix}' tidak valid atau kosong."
                ));
            }
            return Ok((local.clone(), format!("{local}{suffix}")));
        }
    }

    if trimmed.contains('@') {
        return Err(
            "Akhiran Chat ID harus berupa @c.us, @g.us, atau @lid (atau masukkan nomor telepon)."
                .to_string(),
        );
    }

    let has_plus = trimmed.starts_with('+');
    let has_double_zero = trimmed.starts_with("00");
    let mut digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();

    if has_double_zero {
        while digits.starts_with("00") {
            digits = digits[2..].to_string();
        }
    } else if !has_plus {
        if digits.starts_with("08") && digits.len() >= 9 {
            digits = format!("62{}", &digits[1..]);
        } else if digits.starts_with("01") && (9..=11).contains(&digits.len()) {
            digits = format!("60{}", &digits[1..]);
        } else if digits.starts_with("05") && digits.len() == 11 {
            digits = format!("90{}", &digits[1..]);
        }
    }

    if !(8..=16).contains(&digits.len()) {
        return Err(
            "Nomor WhatsApp harus terdiri dari 8 sampai 16 digit (contoh: 0812..., 6012..., +905...)."
                .to_string(),
        );
    }

    Ok((digits.clone(), format!("{digits}@c.us")))
}

fn normalize_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("URL server WAHA belum diisi.".to_string());
    }
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .ok_or_else(|| "URL server WAHA harus diawali dengan http:// atau https://.".to_string())?;
    if rest.is_empty() || rest.starts_with('/') {
        return Err("URL server WAHA tidak memuat nama host yang valid.".to_string());
    }
    Ok(trimmed.to_string())
}

fn effective_session(cfg: &WahaConfig) -> &str {
    let s = cfg.session.trim();
    if s.is_empty() {
        DEFAULT_WAHA_SESSION
    } else {
        s
    }
}

fn percent_encode_path_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn format_ureq_error(action: &str, err: ureq::Error, api_key: &str) -> String {
    let raw = match err {
        ureq::Error::Status(code, resp) => {
            let body_snippet = resp
                .into_string()
                .ok()
                .map(|s| s.trim().chars().take(180).collect::<String>())
                .unwrap_or_default();
            let hint = match code {
                401 | 403 => " Periksa kembali API Key WAHA (X-Api-Key).",
                404 => " Pastikan nama sesi dan URL server WAHA sudah benar.",
                _ => "",
            };
            if body_snippet.is_empty() {
                format!("{action} gagal (HTTP {code}).{hint}")
            } else {
                format!("{action} gagal (HTTP {code}): {body_snippet}.{hint}")
            }
        }
        ureq::Error::Transport(t) => {
            format!("{action} gagal (jaringan tidak dapat dihubungi): {t}")
        }
    };
    redact_secret(&raw, api_key)
}

pub fn test_waha_connection(cfg: &WahaConfig) -> Result<String, String> {
    let base_url = normalize_base_url(&cfg.base_url)?;
    let session = effective_session(cfg);
    let encoded_session = percent_encode_path_segment(session);
    let url = format!("{base_url}/api/sessions/{encoded_session}");
    let api_key = cfg.api_key.trim();

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let mut req = agent.get(&url).set("Accept", "application/json");
    if !api_key.is_empty() {
        req = req.set("X-Api-Key", api_key);
    }

    let resp = req
        .call()
        .map_err(|e| format_ureq_error("Tes koneksi WAHA", e, api_key))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| redact_secret(&format!("Respons WAHA bukan JSON valid: {e}"), api_key))?;

    let status = body["status"].as_str().unwrap_or("UNKNOWN").trim();
    let me_label = body["me"]["pushName"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            body["me"]["id"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        });

    let account_suffix = match me_label {
        Some(acc) => format!(" - Akun: {acc}"),
        None => String::new(),
    };

    if status.eq_ignore_ascii_case("WORKING") {
        Ok(format!(
            "Terhubung: Sesi '{session}' aktif (WORKING){account_suffix}"
        ))
    } else if status.eq_ignore_ascii_case("SCAN_QR_CODE") {
        Err(format!(
            "Sesi '{session}' menunggu pemindaian QR (SCAN_QR_CODE). Pindai QR di dashboard WAHA terlebih dahulu."
        ))
    } else if status.eq_ignore_ascii_case("STOPPED") || status.eq_ignore_ascii_case("FAILED") {
        Err(format!(
            "Sesi '{session}' berstatus {status}. Jalankan sesi di dashboard WAHA terlebih dahulu."
        ))
    } else {
        Ok(format!(
            "Terhubung ke server WAHA: Sesi '{session}' berstatus {status}{account_suffix}"
        ))
    }
}

pub fn send_receipt_via_waha(
    cfg: &WahaConfig,
    chat_id: &str,
    file_path: &Path,
    caption: &str,
) -> Result<String, String> {
    send_receipt_via_waha_with_typing_delay(
        cfg,
        chat_id,
        file_path,
        caption,
        Duration::from_millis(DEFAULT_TYPING_DELAY_MS),
    )
}

pub fn send_receipt_via_waha_with_typing_delay(
    cfg: &WahaConfig,
    chat_id: &str,
    file_path: &Path,
    caption: &str,
    typing_delay: Duration,
) -> Result<String, String> {
    let base_url = normalize_base_url(&cfg.base_url)?;
    let (_, normalized_chat_id) = normalize_wa_chat_id(chat_id)?;
    let session = effective_session(cfg);
    let api_key = cfg.api_key.trim();

    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (mimetype, is_pdf) = match ext.as_str() {
        "pdf" => ("application/pdf", true),
        "png" => ("image/png", false),
        "jpg" | "jpeg" => ("image/jpeg", false),
        _ => {
            return Err(format!(
                "Format file tidak didukung untuk pengiriman WAHA: .{ext}"
            ));
        }
    };

    let bytes = fs::read(file_path).map_err(|e| {
        redact_secret(
            &format!("Gagal membaca file resit {}: {e}", file_path.display()),
            api_key,
        )
    })?;
    let b64 = BASE64_STANDARD.encode(&bytes);
    let filename = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("resit");

    if cfg.humanize_typing {
        let typing_agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(5))
            .build();
        let typing_payload = json!({
            "session": session,
            "chatId": normalized_chat_id,
        });
        let mut start_req = typing_agent
            .post(&format!("{base_url}/api/startTyping"))
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        if !api_key.is_empty() {
            start_req = start_req.set("X-Api-Key", api_key);
        }
        let _ = start_req.send_json(typing_payload.clone());

        if !typing_delay.is_zero() {
            thread::sleep(typing_delay);
        }

        let mut stop_req = typing_agent
            .post(&format!("{base_url}/api/stopTyping"))
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        if !api_key.is_empty() {
            stop_req = stop_req.set("X-Api-Key", api_key);
        }
        let _ = stop_req.send_json(typing_payload);
    }

    let endpoint = if is_pdf || cfg.send_all_as_document {
        format!("{base_url}/api/sendFile")
    } else {
        format!("{base_url}/api/sendImage")
    };

    let payload = json!({
        "session": session,
        "chatId": normalized_chat_id,
        "file": {
            "mimetype": mimetype,
            "filename": filename,
            "data": b64,
        },
        "caption": caption,
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(45))
        .build();
    let mut req = agent
        .post(&endpoint)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json");
    if !api_key.is_empty() {
        req = req.set("X-Api-Key", api_key);
    }

    let resp = req
        .send_json(payload)
        .map_err(|e| format_ureq_error("Pengiriman resit via WAHA", e, api_key))?;

    let msg_id = resp
        .into_json::<Value>()
        .ok()
        .and_then(|v| {
            v["id"]
                .as_str()
                .or_else(|| v["key"]["id"].as_str())
                .map(str::to_string)
        })
        .unwrap_or_default();

    if msg_id.is_empty() {
        Ok(format!("Terkirim ke {normalized_chat_id}"))
    } else {
        Ok(format!("Terkirim ke {normalized_chat_id} (ID: {msg_id})"))
    }
}

pub fn render_waha_caption(
    template: &str,
    teacher_name: &str,
    parsed: &ParsedReceipt,
    filename: &str,
) -> String {
    let active_tpl = if template.trim().is_empty() {
        DEFAULT_WAHA_CAPTION_TEMPLATE
    } else {
        template
    };

    let guru = if teacher_name.trim().is_empty() {
        "Bapak/Ibu Guru"
    } else {
        teacher_name.trim()
    };

    fn or_dash(s: &str) -> &str {
        let t = s.trim();
        if t.is_empty() {
            "-"
        } else {
            t
        }
    }

    active_tpl
        .replace("{guru}", guru)
        .replace("{student}", or_dash(&parsed.student_name))
        .replace("{date}", or_dash(&parsed.date))
        .replace("{amount}", or_dash(&parsed.amount))
        .replace("{vendor}", or_dash(&parsed.vendor))
        .replace("{invoice}", or_dash(&parsed.invoice))
        .replace("{category}", or_dash(&parsed.category))
        .replace("{filename}", or_dash(filename))
}
