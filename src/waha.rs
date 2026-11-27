use crate::config::{
    WahaAntiBanConfig, WahaConfig, DEFAULT_WAHA_CAPTION_TEMPLATE, DEFAULT_WAHA_SESSION,
};
use crate::extractor::compute_bytes_sha256;
use crate::parser::ParsedReceipt;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use crate::parser::match_teacher_index;

const DEFAULT_TYPING_DELAY_MS: u64 = 1100;
const DEDUP_WINDOW_SECS: u64 = 600;
const MAX_LEDGER_RECORDS: usize = 500;
const CIRCUIT_BREAKER_THRESHOLD: u32 = 3;
const CIRCUIT_BREAKER_COOLDOWN_SECS: u64 = 120;

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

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

fn format_ureq_error(action: &str, err: ureq::Error, api_key: &str) -> (String, bool) {
    let (raw, is_transient_or_5xx) = match err {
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
            let msg = if body_snippet.is_empty() {
                format!("{action} gagal (HTTP {code}).{hint}")
            } else {
                format!("{action} gagal (HTTP {code}): {body_snippet}.{hint}")
            };
            (msg, code >= 500 || code == 429)
        }
        ureq::Error::Transport(t) => (
            format!("{action} gagal (jaringan tidak dapat dihubungi): {t}"),
            true,
        ),
    };
    (redact_secret(&raw, api_key), is_transient_or_5xx)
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
        .map_err(|e| format_ureq_error("Tes koneksi WAHA", e, api_key).0)?;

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
        .map_err(|e| format_ureq_error("Pengiriman resit via WAHA", e, api_key).0)?;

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

// ===========================================================================
// 7-Layer WhatsApp Anti-Ban Engine & Persistent WAHA Ledger (v1.2.0)
// ===========================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WahaHistoryStatus {
    Sent { msg_id: String },
    PendingRetry { reason: String },
    Failed { error: String },
}

impl Default for WahaHistoryStatus {
    fn default() -> Self {
        WahaHistoryStatus::PendingRetry {
            reason: "Menunggu pengiriman".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WahaHistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub epoch_secs: u64,
    pub file_path: PathBuf,
    pub filename: String,
    pub file_sha256: String,
    pub student_name: String,
    pub amount: String,
    pub date: String,
    pub recipient_name: String,
    pub chat_id: String,
    pub caption: String,
    pub status: WahaHistoryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DedupRecord {
    pub key: String,
    pub timestamp_epoch: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WahaLedger {
    pub verified_jids: HashSet<String>,
    pub sent_timestamps: Vec<u64>,
    pub recent_dedup: Vec<DedupRecord>,
    pub records: Vec<WahaHistoryEntry>,
}

impl WahaLedger {
    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder riwayat WAHA: {e}"))?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Gagal serialisasi riwayat WAHA: {e}"))?;
        fs::write(path, body).map_err(|e| format!("Gagal menyimpan riwayat WAHA: {e}"))
    }

    pub fn sent_counts(&self, now_epoch: u64) -> (u32, u32, u32) {
        let mut last_min = 0u32;
        let mut last_hour = 0u32;
        let mut last_day = 0u32;
        for &ts in &self.sent_timestamps {
            let age = now_epoch.saturating_sub(ts);
            if age < 60 {
                last_min += 1;
            }
            if age < 3600 {
                last_hour += 1;
            }
            if age < 86_400 {
                last_day += 1;
            }
        }
        (last_min, last_hour, last_day)
    }

    pub fn check_rate_limit(
        &self,
        anti_ban: &WahaAntiBanConfig,
        now_epoch: u64,
    ) -> Result<(), String> {
        if !anti_ban.enforce_rate_limits {
            return Ok(());
        }
        let (per_min, per_hour, per_day) = self.sent_counts(now_epoch);
        if anti_ban.max_per_minute > 0 && per_min >= anti_ban.max_per_minute {
            return Err(format!(
                "Batas aman per menit tercapai ({per_min}/{}), disimpan ke Antrean Tertunda",
                anti_ban.max_per_minute
            ));
        }
        if anti_ban.max_per_hour > 0 && per_hour >= anti_ban.max_per_hour {
            return Err(format!(
                "Batas aman per jam tercapai ({per_hour}/{}), disimpan ke Antrean Tertunda",
                anti_ban.max_per_hour
            ));
        }
        if anti_ban.max_per_day > 0 && per_day >= anti_ban.max_per_day {
            return Err(format!(
                "Batas aman harian tercapai ({per_day}/{}), disimpan ke Antrean Tertunda",
                anti_ban.max_per_day
            ));
        }
        Ok(())
    }

    pub fn dedup_key(chat_id: &str, file_sha256: &str, amount: &str, date: &str) -> String {
        let raw = format!(
            "{}|{}|{}|{}",
            chat_id.trim().to_ascii_lowercase(),
            file_sha256.trim().to_ascii_lowercase(),
            amount.trim().to_ascii_lowercase(),
            date.trim()
        );
        compute_bytes_sha256(raw.as_bytes())
    }

    pub fn is_recent_duplicate(&self, key: &str, now_epoch: u64) -> bool {
        self.recent_dedup.iter().any(|rec| {
            rec.key == key && now_epoch.saturating_sub(rec.timestamp_epoch) < DEDUP_WINDOW_SECS
        })
    }

    pub fn prune(&mut self, now_epoch: u64) {
        self.sent_timestamps
            .retain(|&ts| now_epoch.saturating_sub(ts) < 86_400);
        self.recent_dedup
            .retain(|rec| now_epoch.saturating_sub(rec.timestamp_epoch) < DEDUP_WINDOW_SECS);
        if self.records.len() > MAX_LEDGER_RECORDS {
            let overflow = self.records.len() - MAX_LEDGER_RECORDS;
            self.records.drain(0..overflow);
        }
    }

    pub fn upsert_record(&mut self, entry: WahaHistoryEntry) {
        if let Some(pos) = self.records.iter().position(|r| r.id == entry.id) {
            self.records[pos] = entry;
        } else {
            self.records.push(entry);
        }
        if self.records.len() > MAX_LEDGER_RECORDS {
            let overflow = self.records.len() - MAX_LEDGER_RECORDS;
            self.records.drain(0..overflow);
        }
    }

    pub fn record_sent(&mut self, entry: WahaHistoryEntry, dedup_key: String, now_epoch: u64) {
        self.sent_timestamps.push(now_epoch);
        self.recent_dedup.push(DedupRecord {
            key: dedup_key,
            timestamp_epoch: now_epoch,
        });
        self.upsert_record(entry);
        self.prune(now_epoch);
    }

    pub fn pending_or_failed_count(&self) -> usize {
        self.records
            .iter()
            .filter(|r| {
                matches!(
                    r.status,
                    WahaHistoryStatus::PendingRetry { .. } | WahaHistoryStatus::Failed { .. }
                )
            })
            .count()
    }

    pub fn clear_sent_records(&mut self) {
        self.records
            .retain(|r| !matches!(r.status, WahaHistoryStatus::Sent { .. }));
    }
}

// Layer 5: Natural Greeting & Closing Variation + Anti-Spam URL Sanitizer
pub fn vary_caption_natural(caption: &str, seed: u64) -> String {
    let mut lines: Vec<String> = caption.lines().map(str::to_string).collect();
    if lines.is_empty() {
        return caption.to_string();
    }

    // Greeting variation on first non-empty line
    if let Some(first_idx) = lines.iter().position(|l| !l.trim().is_empty()) {
        let trimmed = lines[first_idx].trim().to_string();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("assalamualaikum ")
            && !lower.starts_with("assalamualaikum wr.")
            && !lower.starts_with("bismillah")
        {
            let rest = trimmed["Assalamualaikum ".len()..].trim();
            let variant = splitmix64(seed) % 3;
            lines[first_idx] = match variant {
                1 => format!("Assalamualaikum wr. wb. {rest}"),
                2 => format!("Bismillah, Assalamualaikum {rest}"),
                _ => format!("Assalamualaikum {rest}"),
            };
        }
    }

    // Closing variation on last non-empty line
    if let Some(last_idx) = lines.iter().rposition(|l| !l.trim().is_empty()) {
        let trimmed = lines[last_idx].trim();
        if trimmed.eq_ignore_ascii_case("Terima kasih.") {
            let variant = splitmix64(seed ^ 0xA5A5_5A5A) % 3;
            lines[last_idx] = match variant {
                1 => "Jazakumullahu khairan.".to_string(),
                2 => "Terima kasih atas maklumannya.".to_string(),
                _ => "Terima kasih.".to_string(),
            };
        }
    }

    lines.join("\n")
}

pub fn sanitize_caption_anti_spam(caption: &str) -> String {
    let mut out_lines = Vec::new();
    for line in caption.lines() {
        let mut words = Vec::new();
        for token in line.split(' ') {
            if token.to_ascii_lowercase().starts_with("http://") {
                words.push("[tautan-dihapus]");
            } else {
                words.push(token);
            }
        }
        out_lines.push(words.join(" "));
    }
    out_lines.join("\n")
}

pub fn compute_inter_message_delay_secs(
    anti_ban: &WahaAntiBanConfig,
    same_chat: bool,
    seed: u64,
) -> u64 {
    if !anti_ban.randomize_delays {
        return 2;
    }
    let (min_s, max_s) = if same_chat {
        (
            anti_ban.same_chat_min_secs.min(anti_ban.same_chat_max_secs),
            anti_ban.same_chat_min_secs.max(anti_ban.same_chat_max_secs),
        )
    } else {
        (
            anti_ban.diff_chat_min_secs.min(anti_ban.diff_chat_max_secs),
            anti_ban.diff_chat_min_secs.max(anti_ban.diff_chat_max_secs),
        )
    };
    let span = max_s.saturating_sub(min_s);
    if span == 0 {
        min_s
    } else {
        min_s + (splitmix64(seed) % (span + 1))
    }
}

pub fn compute_typing_duration_ms(caption: &str, seed: u64) -> u64 {
    let base_secs = caption.chars().count() as f64 * 0.022;
    let jitter_secs = (splitmix64(seed) % 900) as f64 / 1000.0;
    let clamped = (base_secs + jitter_secs).clamp(1.6, 4.2);
    (clamped * 1000.0).round() as u64
}

// Layer 1: Contact Existence Check
pub fn check_contact_exists(
    cfg: &WahaConfig,
    normalized_chat_id: &str,
    ledger: &mut WahaLedger,
) -> Result<(), (String, bool)> {
    if !cfg.anti_ban.verify_contact_exists || !normalized_chat_id.ends_with("@c.us") {
        return Ok(());
    }
    if ledger.verified_jids.contains(normalized_chat_id) {
        return Ok(());
    }

    let base_url = normalize_base_url(&cfg.base_url).map_err(|e| (e, false))?;
    let session = effective_session(cfg);
    let encoded_session = percent_encode_path_segment(session);
    let digits = normalized_chat_id.trim_end_matches("@c.us");
    let url =
        format!("{base_url}/api/contacts/check-exists?phone={digits}&session={encoded_session}");
    let api_key = cfg.api_key.trim();

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .build();
    let mut req = agent.get(&url).set("Accept", "application/json");
    if !api_key.is_empty() {
        req = req.set("X-Api-Key", api_key);
    }

    match req.call() {
        Ok(resp) => {
            if let Ok(body) = resp.into_json::<Value>() {
                if let Some(exists) = body["numberExists"].as_bool() {
                    if !exists {
                        return Err((
                            format!(
                                "Nomor {digits} tidak terdaftar di WhatsApp (dicegah proteksi Anti-Ban)."
                            ),
                            false,
                        ));
                    }
                    ledger.verified_jids.insert(normalized_chat_id.to_string());
                }
            }
            Ok(())
        }
        Err(ureq::Error::Status(404 | 405 | 501, _)) => {
            // Engine does not implement check-exists; continue gracefully
            Ok(())
        }
        Err(err) => Err(format_ureq_error("Cek nomor WhatsApp", err, api_key)),
    }
}

#[derive(Debug, Clone, Default)]
pub struct WahaSendOptions {
    pub fast_test_mode: bool,
    pub force_resend: bool,
    pub seed_override: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct WahaBatchJob {
    pub entry_idx: usize,
    pub item_id: u64,
    pub history_id: Option<String>,
    pub file_path: PathBuf,
    pub filename: String,
    pub file_sha256: String,
    pub student_name: String,
    pub amount: String,
    pub date: String,
    pub recipient_label: String,
    pub chat_id: String,
    pub caption: String,
}

#[derive(Debug, Clone)]
pub enum WahaBatchEvent {
    Progress {
        entry_idx: usize,
        done: usize,
        total: usize,
        label: String,
    },
    ItemDone {
        entry_idx: usize,
        item_id: u64,
        recipient_label: String,
        outcome: WahaJobOutcome,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WahaJobOutcome {
    Sent(String),
    Deferred(String),
    SkippedDuplicate(String),
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct WahaBatchReport {
    pub sent: usize,
    pub deferred: usize,
    pub skipped_duplicate: usize,
    pub failed: usize,
    pub circuit_breaker_tripped: bool,
}

fn send_single_with_presence(
    cfg: &WahaConfig,
    normalized_chat_id: &str,
    file_path: &Path,
    caption: &str,
    fast_test_mode: bool,
    seed: u64,
) -> Result<(String, String), (String, bool)> {
    let base_url = normalize_base_url(&cfg.base_url).map_err(|e| (e, false))?;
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
            return Err((
                format!("Format file tidak didukung untuk pengiriman WAHA: .{ext}"),
                false,
            ));
        }
    };

    let bytes = fs::read(file_path).map_err(|e| {
        (
            redact_secret(
                &format!("Gagal membaca file resit {}: {e}", file_path.display()),
                api_key,
            ),
            false,
        )
    })?;
    let b64 = BASE64_STANDARD.encode(&bytes);
    let filename = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("resit");

    // Layer 2: sendSeen + reading pause + proportional startTyping + stopTyping
    if cfg.anti_ban.send_seen_and_typing || cfg.humanize_typing {
        let presence_agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(5))
            .build();
        let chat_payload = json!({
            "session": session,
            "chatId": normalized_chat_id,
        });

        if cfg.anti_ban.send_seen_and_typing {
            let mut seen_req = presence_agent
                .post(&format!("{base_url}/api/sendSeen"))
                .set("Content-Type", "application/json")
                .set("Accept", "application/json");
            if !api_key.is_empty() {
                seen_req = seen_req.set("X-Api-Key", api_key);
            }
            let _ = seen_req.send_json(chat_payload.clone());

            if !fast_test_mode {
                let read_ms = 800 + (splitmix64(seed ^ 0x1111) % 701);
                thread::sleep(Duration::from_millis(read_ms));
            }
        }

        let mut start_req = presence_agent
            .post(&format!("{base_url}/api/startTyping"))
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        if !api_key.is_empty() {
            start_req = start_req.set("X-Api-Key", api_key);
        }
        let _ = start_req.send_json(chat_payload.clone());

        if !fast_test_mode {
            let typing_ms = compute_typing_duration_ms(caption, seed ^ 0x2222);
            thread::sleep(Duration::from_millis(typing_ms));
        }

        let mut stop_req = presence_agent
            .post(&format!("{base_url}/api/stopTyping"))
            .set("Content-Type", "application/json")
            .set("Accept", "application/json");
        if !api_key.is_empty() {
            stop_req = stop_req.set("X-Api-Key", api_key);
        }
        let _ = stop_req.send_json(chat_payload);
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

    let display = if msg_id.is_empty() {
        format!("Terkirim ke {normalized_chat_id}")
    } else {
        format!("Terkirim ke {normalized_chat_id} (ID: {msg_id})")
    };
    Ok((msg_id, display))
}

pub fn execute_waha_batch_safe<F>(
    cfg: &WahaConfig,
    jobs: &[WahaBatchJob],
    ledger: &mut WahaLedger,
    opts: WahaSendOptions,
    mut on_event: F,
) -> WahaBatchReport
where
    F: FnMut(WahaBatchEvent),
{
    let mut report = WahaBatchReport::default();
    let total = jobs.len();
    let mut consecutive_failures = 0u32;
    let mut last_sent_chat_id: Option<String> = None;

    for (job_pos, job) in jobs.iter().enumerate() {
        let now = now_epoch_secs();
        let seed = opts
            .seed_override
            .unwrap_or_else(|| now.wrapping_mul(31).wrapping_add(job_pos as u64 + 1));
        let history_id = job
            .history_id
            .clone()
            .unwrap_or_else(|| format!("waha_{now}_{}_{}", job.item_id, job_pos));
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        let normalized_chat_id = match normalize_wa_chat_id(&job.chat_id) {
            Ok((_, jid)) => jid,
            Err(err) => {
                report.failed += 1;
                ledger.upsert_record(WahaHistoryEntry {
                    id: history_id,
                    timestamp,
                    epoch_secs: now,
                    file_path: job.file_path.clone(),
                    filename: job.filename.clone(),
                    file_sha256: job.file_sha256.clone(),
                    student_name: job.student_name.clone(),
                    amount: job.amount.clone(),
                    date: job.date.clone(),
                    recipient_name: job.recipient_label.clone(),
                    chat_id: job.chat_id.clone(),
                    caption: job.caption.clone(),
                    status: WahaHistoryStatus::Failed { error: err.clone() },
                });
                on_event(WahaBatchEvent::ItemDone {
                    entry_idx: job.entry_idx,
                    item_id: job.item_id,
                    recipient_label: job.recipient_label.clone(),
                    outcome: WahaJobOutcome::Failed(err),
                });
                continue;
            }
        };

        // Layer 7: Circuit breaker already tripped -> defer remaining items cleanly
        if report.circuit_breaker_tripped {
            let reason = format!(
                "Circuit breaker aktif ({CIRCUIT_BREAKER_THRESHOLD}x gagal beruntun, jeda {CIRCUIT_BREAKER_COOLDOWN_SECS} dtk). Disimpan ke Antrean Tertunda."
            );
            report.deferred += 1;
            ledger.upsert_record(WahaHistoryEntry {
                id: history_id,
                timestamp,
                epoch_secs: now,
                file_path: job.file_path.clone(),
                filename: job.filename.clone(),
                file_sha256: job.file_sha256.clone(),
                student_name: job.student_name.clone(),
                amount: job.amount.clone(),
                date: job.date.clone(),
                recipient_name: job.recipient_label.clone(),
                chat_id: normalized_chat_id,
                caption: job.caption.clone(),
                status: WahaHistoryStatus::PendingRetry {
                    reason: reason.clone(),
                },
            });
            on_event(WahaBatchEvent::ItemDone {
                entry_idx: job.entry_idx,
                item_id: job.item_id,
                recipient_label: job.recipient_label.clone(),
                outcome: WahaJobOutcome::Deferred(reason),
            });
            continue;
        }

        // Layer 3: Randomized anti-burst jitter before sending subsequent items
        if let Some(prev_chat) = &last_sent_chat_id {
            let same_chat = prev_chat.eq_ignore_ascii_case(&normalized_chat_id);
            let delay_secs = compute_inter_message_delay_secs(&cfg.anti_ban, same_chat, seed);
            if !opts.fast_test_mode && delay_secs > 0 {
                for remaining in (1..=delay_secs).rev() {
                    on_event(WahaBatchEvent::Progress {
                        entry_idx: job.entry_idx,
                        done: job_pos,
                        total,
                        label: format!(
                            "Jeda aman Anti-Ban ({remaining} dtk) sebelum kirim ke {}\u{2026}",
                            job.recipient_label
                        ),
                    });
                    thread::sleep(Duration::from_secs(1));
                }
            }
        }

        // Layer 6: 10-minute duplicate send guard
        let dedup_key = WahaLedger::dedup_key(
            &normalized_chat_id,
            &job.file_sha256,
            &job.amount,
            &job.date,
        );
        if cfg.anti_ban.prevent_duplicate_send
            && !opts.force_resend
            && ledger.is_recent_duplicate(&dedup_key, now)
        {
            let reason = "Resit identik baru saja dikirim ke penerima ini dalam 10 menit terakhir (dicegah Anti-Ban). Centang 'Izinkan kirim ulang' jika ingin mengirim ulang.".to_string();
            report.skipped_duplicate += 1;
            on_event(WahaBatchEvent::ItemDone {
                entry_idx: job.entry_idx,
                item_id: job.item_id,
                recipient_label: job.recipient_label.clone(),
                outcome: WahaJobOutcome::SkippedDuplicate(reason),
            });
            continue;
        }

        // Layer 4: Sliding-window rate limit check (minute / hour / day)
        if let Err(limit_reason) = ledger.check_rate_limit(&cfg.anti_ban, now) {
            report.deferred += 1;
            ledger.upsert_record(WahaHistoryEntry {
                id: history_id,
                timestamp,
                epoch_secs: now,
                file_path: job.file_path.clone(),
                filename: job.filename.clone(),
                file_sha256: job.file_sha256.clone(),
                student_name: job.student_name.clone(),
                amount: job.amount.clone(),
                date: job.date.clone(),
                recipient_name: job.recipient_label.clone(),
                chat_id: normalized_chat_id,
                caption: job.caption.clone(),
                status: WahaHistoryStatus::PendingRetry {
                    reason: limit_reason.clone(),
                },
            });
            on_event(WahaBatchEvent::ItemDone {
                entry_idx: job.entry_idx,
                item_id: job.item_id,
                recipient_label: job.recipient_label.clone(),
                outcome: WahaJobOutcome::Deferred(limit_reason),
            });
            continue;
        }

        on_event(WahaBatchEvent::Progress {
            entry_idx: job.entry_idx,
            done: job_pos,
            total,
            label: format!(
                "Mengirim {} / {} resit ke {}\u{2026}",
                job_pos + 1,
                total,
                job.recipient_label
            ),
        });

        // Layer 1: Verify contact exists on WhatsApp before first send to @c.us
        if let Err((err_msg, is_transient)) = check_contact_exists(cfg, &normalized_chat_id, ledger)
        {
            report.failed += 1;
            if is_transient && cfg.anti_ban.circuit_breaker_enabled {
                consecutive_failures += 1;
                if consecutive_failures >= CIRCUIT_BREAKER_THRESHOLD {
                    report.circuit_breaker_tripped = true;
                }
            }
            ledger.upsert_record(WahaHistoryEntry {
                id: history_id,
                timestamp,
                epoch_secs: now,
                file_path: job.file_path.clone(),
                filename: job.filename.clone(),
                file_sha256: job.file_sha256.clone(),
                student_name: job.student_name.clone(),
                amount: job.amount.clone(),
                date: job.date.clone(),
                recipient_name: job.recipient_label.clone(),
                chat_id: normalized_chat_id,
                caption: job.caption.clone(),
                status: WahaHistoryStatus::Failed {
                    error: err_msg.clone(),
                },
            });
            on_event(WahaBatchEvent::ItemDone {
                entry_idx: job.entry_idx,
                item_id: job.item_id,
                recipient_label: job.recipient_label.clone(),
                outcome: WahaJobOutcome::Failed(err_msg),
            });
            continue;
        }

        // Layer 5: Natural greeting/closing variation & anti-spam HTTP URL sanitization
        let mut prepared_caption = job.caption.clone();
        if cfg.anti_ban.vary_greeting_closing {
            prepared_caption = vary_caption_natural(&prepared_caption, seed);
        }
        if cfg.anti_ban.sanitize_urls_anti_spam {
            prepared_caption = sanitize_caption_anti_spam(&prepared_caption);
        }

        // Layer 2 + actual sendFile/sendImage
        match send_single_with_presence(
            cfg,
            &normalized_chat_id,
            &job.file_path,
            &prepared_caption,
            opts.fast_test_mode,
            seed,
        ) {
            Ok((msg_id, display)) => {
                consecutive_failures = 0;
                last_sent_chat_id = Some(normalized_chat_id.clone());
                report.sent += 1;
                let sent_epoch = now_epoch_secs();
                ledger.record_sent(
                    WahaHistoryEntry {
                        id: history_id,
                        timestamp,
                        epoch_secs: sent_epoch,
                        file_path: job.file_path.clone(),
                        filename: job.filename.clone(),
                        file_sha256: job.file_sha256.clone(),
                        student_name: job.student_name.clone(),
                        amount: job.amount.clone(),
                        date: job.date.clone(),
                        recipient_name: job.recipient_label.clone(),
                        chat_id: normalized_chat_id,
                        caption: prepared_caption,
                        status: WahaHistoryStatus::Sent { msg_id },
                    },
                    dedup_key,
                    sent_epoch,
                );
                on_event(WahaBatchEvent::ItemDone {
                    entry_idx: job.entry_idx,
                    item_id: job.item_id,
                    recipient_label: job.recipient_label.clone(),
                    outcome: WahaJobOutcome::Sent(display),
                });
            }
            Err((err_msg, is_transient)) => {
                report.failed += 1;
                if is_transient && cfg.anti_ban.circuit_breaker_enabled {
                    consecutive_failures += 1;
                    if consecutive_failures >= CIRCUIT_BREAKER_THRESHOLD {
                        report.circuit_breaker_tripped = true;
                    }
                }
                ledger.upsert_record(WahaHistoryEntry {
                    id: history_id,
                    timestamp,
                    epoch_secs: now,
                    file_path: job.file_path.clone(),
                    filename: job.filename.clone(),
                    file_sha256: job.file_sha256.clone(),
                    student_name: job.student_name.clone(),
                    amount: job.amount.clone(),
                    date: job.date.clone(),
                    recipient_name: job.recipient_label.clone(),
                    chat_id: normalized_chat_id,
                    caption: prepared_caption,
                    status: WahaHistoryStatus::Failed {
                        error: err_msg.clone(),
                    },
                });
                on_event(WahaBatchEvent::ItemDone {
                    entry_idx: job.entry_idx,
                    item_id: job.item_id,
                    recipient_label: job.recipient_label.clone(),
                    outcome: WahaJobOutcome::Failed(err_msg),
                });
            }
        }
    }

    report
}
