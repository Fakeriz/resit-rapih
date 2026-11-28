use crate::config::{
    AppConfig, GuardianMapping, MaliCashAccount, MaliConfig, MaliStudentCache, MaliWaMode,
    TeacherContact,
};
use crate::parser::{fold_turkish_and_accents, parse_currency_and_value, ParsedReceipt};
use crate::waha::{normalize_wa_chat_id, now_epoch_secs, redact_secret};
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaliPingInfo {
    pub app: String,
    pub version: String,
    pub user: String,
    pub currency: String,
    pub waha_configured: bool,
    pub gdrive_connected: bool,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliBootstrapStudent {
    pub id: i64,
    pub name: String,
    pub guardian: String,
    pub teacher_id: Option<i64>,
    pub monthly_fee: i64,
    pub egitim_fee: i64,
    pub start_month: u32,
    pub end_month: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliBootstrapTeacher {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub wa_chat_id: String,
    pub wa_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliBootstrapGuardianAlias {
    pub id: i64,
    pub sender_keyword: String,
    pub student_id: Option<i64>,
    pub student_name: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliBootstrapPayload {
    pub user: String,
    pub currency: String,
    pub students: Vec<MaliBootstrapStudent>,
    pub teachers: Vec<MaliBootstrapTeacher>,
    pub guardian_aliases: Vec<MaliBootstrapGuardianAlias>,
    pub cash_accounts: Vec<MaliCashAccount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MaliSyncMergeStats {
    pub students_count: usize,
    pub teachers_added: usize,
    pub teachers_updated: usize,
    pub aliases_added: usize,
    pub aliases_updated: usize,
    pub cash_accounts_count: usize,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct MaliPushJob {
    pub item_id: u64,
    pub file_path: PathBuf,
    pub filename: String,
    pub parsed: ParsedReceipt,
    pub raw_text: String,
    pub wa_already_sent: bool,
    pub wa_as_doc: bool,
    pub is_manual: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaliPushOutcome {
    Pushed {
        badge_label: String,
        detail_msg: String,
        deduplicated: bool,
        voucher_id: Option<i64>,
        draft_id: Option<i64>,
        receipt_id: Option<i64>,
        wa_status: Option<String>,
    },
    SkippedNonRm {
        currency: String,
    },
    SkippedBillsDisabled,
}

pub fn normalize_mali_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("URL server Mali belum diisi.".to_string());
    }
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .ok_or_else(|| "URL server Mali harus diawali dengan http:// atau https://.".to_string())?;
    if rest.is_empty() || rest.starts_with('/') {
        return Err("URL server Mali tidak memuat nama host yang valid.".to_string());
    }
    Ok(trimmed.to_string())
}

fn require_token(cfg: &MaliConfig) -> Result<&str, String> {
    let tok = cfg.api_token.trim();
    if tok.is_empty() {
        return Err("Token API Mali (mali_rr_...) belum diisi.".to_string());
    }
    Ok(tok)
}

fn build_http_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(timeout_secs))
        .build()
}

fn format_mali_ureq_error(action: &str, err: ureq::Error, token: &str) -> String {
    let raw = match err {
        ureq::Error::Status(code, resp) => {
            let body_text = resp.into_string().unwrap_or_default();
            let parsed_msg = serde_json::from_str::<Value>(&body_text)
                .ok()
                .and_then(|v| {
                    v["message"]
                        .as_str()
                        .or_else(|| v["error"].as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                });
            let hint = match code {
                401 => " Token API Mali tidak valid atau telah dicabut.",
                403 => " Cakupan (scope) token API Mali tidak mencukupi.",
                409 => " Periode pembukuan di Mali sedang terkunci.",
                422 => " Data dokumen tidak sesuai aturan pembukuan RM Mali.",
                429 => " Server Mali sedang sibuk, coba ulangi sesaat lagi.",
                _ => "",
            };
            if let Some(detail) = parsed_msg {
                format!("{action} gagal (HTTP {code}): {detail}.{hint}")
            } else {
                let snippet: String = body_text.trim().chars().take(180).collect();
                if snippet.is_empty() {
                    format!("{action} gagal (HTTP {code}).{hint}")
                } else {
                    format!("{action} gagal (HTTP {code}): {snippet}.{hint}")
                }
            }
        }
        ureq::Error::Transport(t) => {
            format!("{action} gagal (server Mali tidak dapat dihubungi): {t}")
        }
    };
    redact_secret(&raw, token)
}

pub fn is_rm_currency(currency: &str, amount_token: &str) -> bool {
    let cur = currency.trim().to_ascii_uppercase();
    if !cur.is_empty() {
        return matches!(cur.as_str(), "RM" | "MYR");
    }
    let amt = amount_token.trim();
    if amt.is_empty() {
        return true;
    }
    if let Some((parsed_cur, _)) = parse_currency_and_value(amt) {
        if parsed_cur.is_empty() {
            return true;
        }
        return parsed_cur.eq_ignore_ascii_case("RM") || parsed_cur.eq_ignore_ascii_case("MYR");
    }
    let upper = amt.to_ascii_uppercase();
    !(upper.starts_with("RP")
        || upper.starts_with("IDR")
        || upper.starts_with('$')
        || upper.starts_with("USD")
        || upper.starts_with("SGD")
        || upper.starts_with("S$")
        || upper.starts_with("TL")
        || upper.starts_with("TRY")
        || upper.starts_with("EUR")
        || upper.starts_with("GBP")
        || amt.starts_with('₺')
        || amt.starts_with('€')
        || amt.starts_with('£'))
}

pub fn effective_non_rm_label(currency: &str, amount_token: &str) -> String {
    let cur = currency.trim();
    if !cur.is_empty() {
        return cur.to_string();
    }
    if let Some((parsed_cur, _)) = parse_currency_and_value(amount_token) {
        if !parsed_cur.is_empty() {
            return parsed_cur;
        }
    }
    "Non-RM".to_string()
}

pub fn amount_to_sen(amount_token: &str) -> Option<i64> {
    let (_, val) = parse_currency_and_value(amount_token)?;
    if !val.is_finite() || val <= 0.0 {
        return None;
    }
    let sen = (val * 100.0).round() as i64;
    if sen > 0 {
        Some(sen)
    } else {
        None
    }
}

fn contains_phrase_word_boundary(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return false;
    }
    let bytes = haystack_lower.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = haystack_lower[start..].find(needle_lower) {
        let abs = start + pos;
        let before_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
        let after_idx = abs + needle_lower.len();
        let after_ok = after_idx >= bytes.len() || !bytes[after_idx].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

pub fn apply_mali_student_cache(
    parsed: &mut ParsedReceipt,
    raw_text: &str,
    cached_students: &[MaliStudentCache],
) -> bool {
    if cached_students.is_empty() || !parsed.student_name.trim().is_empty() {
        return false;
    }
    let raw_folded = fold_turkish_and_accents(raw_text).to_ascii_lowercase();
    if raw_folded.trim().is_empty() {
        return false;
    }

    let mut best: Option<(usize, &MaliStudentCache)> = None;
    for stu in cached_students {
        let folded_name = fold_turkish_and_accents(&stu.name)
            .trim()
            .to_ascii_lowercase();
        let norm_name = folded_name.split_whitespace().collect::<Vec<_>>().join(" ");
        if norm_name.chars().count() < 4 {
            continue;
        }
        if contains_phrase_word_boundary(&raw_folded, &norm_name) {
            let score = norm_name.len();
            if best.map(|(s, _)| score > s).unwrap_or(true) {
                best = Some((score, stu));
            }
        }
    }

    if let Some((_, stu)) = best {
        parsed.student_name = stu.name.clone();
        parsed.is_student_fee = true;
        parsed.category = "Yuran Siswa".to_string();
        true
    } else {
        false
    }
}

pub fn resolve_mali_student(
    cfg: &MaliConfig,
    parsed: &ParsedReceipt,
    raw_text: &str,
) -> Option<MaliStudentCache> {
    if cfg.cached_students.is_empty() {
        return None;
    }
    let target_name = fold_turkish_and_accents(&parsed.student_name)
        .trim()
        .to_ascii_lowercase();
    let target_norm = target_name.split_whitespace().collect::<Vec<_>>().join(" ");

    if !target_norm.is_empty() {
        // 1. Exact case-insensitive match
        for stu in &cfg.cached_students {
            let s_norm = fold_turkish_and_accents(&stu.name)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            if s_norm == target_norm {
                return Some(stu.clone());
            }
        }
        // 2. Substring match on longer name
        let mut best_sub: Option<(usize, &MaliStudentCache)> = None;
        for stu in &cfg.cached_students {
            let s_norm = fold_turkish_and_accents(&stu.name)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            if s_norm.chars().count() >= 4
                && (target_norm.contains(&s_norm) || s_norm.contains(&target_norm))
            {
                let score = s_norm.len().min(target_norm.len());
                if best_sub.map(|(s, _)| score > s).unwrap_or(true) {
                    best_sub = Some((score, stu));
                }
            }
        }
        if let Some((_, stu)) = best_sub {
            return Some(stu.clone());
        }
    }

    // 3. Fallback: exact full student name in raw OCR text
    let raw_folded = fold_turkish_and_accents(raw_text).to_ascii_lowercase();
    let mut best_raw: Option<(usize, &MaliStudentCache)> = None;
    for stu in &cfg.cached_students {
        let s_norm = fold_turkish_and_accents(&stu.name)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        if s_norm.chars().count() >= 4 && contains_phrase_word_boundary(&raw_folded, &s_norm) {
            let score = s_norm.len();
            if best_raw.map(|(s, _)| score > s).unwrap_or(true) {
                best_raw = Some((score, stu));
            }
        }
    }
    best_raw.map(|(_, s)| s.clone())
}

pub fn detect_fee_kind_and_months(
    parsed: &ParsedReceipt,
    raw_text: &str,
    payment_date: &str,
) -> (&'static str, Vec<u32>) {
    let combined = format!(
        "{} {} {}",
        fold_turkish_and_accents(raw_text),
        fold_turkish_and_accents(&parsed.invoice),
        fold_turkish_and_accents(&parsed.vendor)
    )
    .to_ascii_lowercase();

    const EGITIM_KEYWORDS: &[&str] = &[
        "egitim",
        "pendaftaran",
        "tahunan",
        "yillik",
        "uang pangkal",
        "registration fee",
    ];

    if EGITIM_KEYWORDS.iter().any(|kw| combined.contains(kw)) {
        return ("egitim", Vec::new());
    }

    let month = NaiveDate::parse_from_str(payment_date, "%Y-%m-%d")
        .ok()
        .map(|d| d.format("%m").to_string().parse::<u32>().unwrap_or(1))
        .filter(|&m| (1..=12).contains(&m))
        .unwrap_or_else(|| {
            Local::now()
                .format("%m")
                .to_string()
                .parse::<u32>()
                .unwrap_or(1)
        });
    ("monthly", vec![month])
}

pub fn test_mali_connection(cfg: &MaliConfig) -> Result<MaliPingInfo, String> {
    let base_url = normalize_mali_url(&cfg.base_url)?;
    let token = require_token(cfg)?;
    let url = format!("{base_url}/api/bridge/v1/ping");

    let agent = build_http_agent(15);
    let resp = agent
        .get(&url)
        .set("Accept", "application/json")
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format_mali_ureq_error("Tes koneksi Mali", e, token))?;

    let body: Value = resp
        .into_json()
        .map_err(|e| redact_secret(&format!("Respons Mali bukan JSON valid: {e}"), token))?;

    let app = body["app"].as_str().unwrap_or("mali").to_string();
    let version = body["version"].as_str().unwrap_or("1.2").to_string();
    let user = body["user"].as_str().unwrap_or("-").to_string();
    let currency = body["currency"].as_str().unwrap_or("RM").to_string();
    let waha_configured = body["waha_configured"].as_bool().unwrap_or(false);
    let gdrive_connected = body["gdrive_connected"].as_bool().unwrap_or(false);

    let waha_label = if waha_configured {
        "Aktif"
    } else {
        "Belum Aktif"
    };
    let gd_label = if gdrive_connected {
        "Aktif"
    } else {
        "Nonaktif"
    };
    let summary = format!(
        "Terhubung ke Mali v{version} (akun: {user}) · WAHA Server: {waha_label} · Google Drive: {gd_label}"
    );

    Ok(MaliPingInfo {
        app,
        version,
        user,
        currency,
        waha_configured,
        gdrive_connected,
        summary,
    })
}

pub fn fetch_mali_bootstrap(cfg: &MaliConfig) -> Result<MaliBootstrapPayload, String> {
    let base_url = normalize_mali_url(&cfg.base_url)?;
    let token = require_token(cfg)?;
    let url = format!("{base_url}/api/bridge/v1/bootstrap");

    let agent = build_http_agent(30);
    let resp = agent
        .get(&url)
        .set("Accept", "application/json")
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format_mali_ureq_error("Sinkronisasi data Mali", e, token))?;

    let payload: MaliBootstrapPayload = resp.into_json().map_err(|e| {
        redact_secret(
            &format!("Respons bootstrap Mali bukan JSON valid: {e}"),
            token,
        )
    })?;
    Ok(payload)
}

fn merge_keywords_csv(existing: &str, additions: &[String]) -> String {
    let mut items: Vec<String> = existing
        .split([',', ';', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    for add in additions {
        let trimmed = add.trim();
        if trimmed.is_empty() {
            continue;
        }
        let exists = items.iter().any(|cur| cur.eq_ignore_ascii_case(trimmed));
        if !exists {
            items.push(trimmed.to_string());
        }
    }
    items.join(", ")
}

pub fn merge_bootstrap_into_config(
    config: &mut AppConfig,
    payload: &MaliBootstrapPayload,
) -> MaliSyncMergeStats {
    // 1. Update cached students
    config.mali.cached_students = payload
        .students
        .iter()
        .map(|s| MaliStudentCache {
            id: s.id,
            name: s.name.trim().to_string(),
            guardian: s.guardian.trim().to_string(),
            teacher_id: s.teacher_id,
            monthly_fee_sen: s.monthly_fee,
            egitim_fee_sen: s.egitim_fee,
        })
        .collect();

    // 2. Update cached cash/bank leaf accounts & pick sensible default
    config.mali.cached_cash_accounts = payload.cash_accounts.clone();
    if !config.mali.cached_cash_accounts.is_empty() {
        let cur_valid = !config.mali.default_cash_code.trim().is_empty()
            && config
                .mali
                .cached_cash_accounts
                .iter()
                .any(|a| a.code == config.mali.default_cash_code.trim());
        if !cur_valid {
            let preferred = config
                .mali
                .cached_cash_accounts
                .iter()
                .find(|a| a.code.starts_with("102.01"))
                .or_else(|| {
                    config
                        .mali
                        .cached_cash_accounts
                        .iter()
                        .find(|a| a.code == "100.01")
                })
                .unwrap_or(&config.mali.cached_cash_accounts[0]);
            config.mali.default_cash_code = preferred.code.clone();
        }
    }

    // 3. Merge teachers non-destructively (keep existing custom local teachers)
    let mut teachers_added = 0usize;
    let mut teachers_updated = 0usize;
    for mt in &payload.teachers {
        let contact_raw = if !mt.phone.trim().is_empty() {
            mt.phone.trim()
        } else {
            mt.wa_chat_id.trim()
        };
        if contact_raw.is_empty() || mt.name.trim().is_empty() {
            continue;
        }
        let mt_jid = normalize_wa_chat_id(contact_raw).ok().map(|(_, jid)| jid);
        let assigned_students: Vec<String> = payload
            .students
            .iter()
            .filter(|s| {
                s.teacher_id == Some(mt.id)
                    || (!s.guardian.trim().is_empty()
                        && s.guardian.trim().eq_ignore_ascii_case(mt.name.trim()))
            })
            .map(|s| s.name.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();

        let existing_pos = config.teachers.iter().position(|local| {
            let local_jid = normalize_wa_chat_id(&local.phone).ok().map(|(_, j)| j);
            let same_jid = mt_jid.is_some() && local_jid == mt_jid;
            let same_name = local.name.trim().eq_ignore_ascii_case(mt.name.trim());
            same_jid || same_name
        });

        if let Some(pos) = existing_pos {
            let local = &mut config.teachers[pos];
            if local.phone.trim().is_empty() {
                local.phone = contact_raw.to_string();
            }
            local.student_keywords =
                merge_keywords_csv(&local.student_keywords, &assigned_students);
            teachers_updated += 1;
        } else {
            config.teachers.push(TeacherContact {
                name: mt.name.trim().to_string(),
                phone: contact_raw.to_string(),
                student_keywords: assigned_students.join(", "),
            });
            teachers_added += 1;
        }
    }

    // 4. Merge guardian aliases non-destructively
    let mut aliases_added = 0usize;
    let mut aliases_updated = 0usize;
    for alias in &payload.guardian_aliases {
        let sender = alias.sender_keyword.trim();
        let student = alias.student_name.trim();
        if sender.is_empty() || student.is_empty() {
            continue;
        }
        if let Some(local) = config
            .guardian_mappings
            .iter_mut()
            .find(|g| g.sender_keyword.trim().eq_ignore_ascii_case(sender))
        {
            local.student_name = student.to_string();
            if local.class_or_note.trim().is_empty() && !alias.note.trim().is_empty() {
                local.class_or_note = alias.note.trim().to_string();
            }
            aliases_updated += 1;
        } else {
            config.guardian_mappings.push(GuardianMapping {
                sender_keyword: sender.to_string(),
                student_name: student.to_string(),
                class_or_note: alias.note.trim().to_string(),
            });
            aliases_added += 1;
        }
    }

    let students_count = config.mali.cached_students.len();
    let cash_accounts_count = config.mali.cached_cash_accounts.len();
    let summary = format!(
        "Tersinkron: {} murid · {} guru · {} wali · {} akun kas/bank",
        students_count,
        payload.teachers.len(),
        payload.guardian_aliases.len(),
        cash_accounts_count
    );
    config.mali.last_sync_summary = summary.clone();

    MaliSyncMergeStats {
        students_count,
        teachers_added,
        teachers_updated,
        aliases_added,
        aliases_updated,
        cash_accounts_count,
        summary,
    }
}

fn sanitize_multipart_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !matches!(c, '"' | '\r' | '\n' | '\\'))
        .collect();
    if cleaned.trim().is_empty() {
        "resit.pdf".to_string()
    } else {
        cleaned
    }
}

pub fn build_multipart_body(
    boundary: &str,
    file_name: &str,
    file_mime: &str,
    file_bytes: &[u8],
    metadata_json: &str,
) -> Vec<u8> {
    let safe_name = sanitize_multipart_filename(file_name);
    let mut body = Vec::with_capacity(file_bytes.len() + metadata_json.len() + 512);

    // Part 1: file
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"file\"; filename=\"{safe_name}\"\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(format!("Content-Type: {file_mime}\r\n\r\n").as_bytes());
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(b"\r\n");

    // Part 2: metadata JSON form field (no filename so Flask/Werkzeug places it in request.form)
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"metadata\"\r\n");
    body.extend_from_slice(b"Content-Type: application/json; charset=utf-8\r\n\r\n");
    body.extend_from_slice(metadata_json.as_bytes());
    body.extend_from_slice(b"\r\n");

    // Closing boundary
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

pub fn push_item_to_mali(cfg: &MaliConfig, job: &MaliPushJob) -> Result<MaliPushOutcome, String> {
    let base_url = normalize_mali_url(&cfg.base_url)?;
    let token = require_token(cfg)?;

    // Hard client guard: Mali ledger is RM/MYR only
    if !is_rm_currency(&job.parsed.currency, &job.parsed.amount) {
        return Ok(MaliPushOutcome::SkippedNonRm {
            currency: effective_non_rm_label(&job.parsed.currency, &job.parsed.amount),
        });
    }

    let is_student_fee =
        job.parsed.is_student_fee || job.parsed.category.eq_ignore_ascii_case("Yuran Siswa");
    if !is_student_fee && !job.is_manual && !cfg.push_bills_as_draft {
        return Ok(MaliPushOutcome::SkippedBillsDisabled);
    }

    let ext = job
        .file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (file_mime, output_format) = match ext.as_str() {
        "pdf" => ("application/pdf", "pdf"),
        "png" => ("image/png", "jpg"),
        "jpg" | "jpeg" => ("image/jpeg", "jpg"),
        _ => {
            return Err(format!(
                "Format file tidak didukung untuk dikirim ke Mali: .{ext}"
            ));
        }
    };

    let file_bytes = fs::read(&job.file_path).map_err(|e| {
        redact_secret(
            &format!("Gagal membaca file {}: {e}", job.file_path.display()),
            token,
        )
    })?;

    let payment_date = if NaiveDate::parse_from_str(job.parsed.date.trim(), "%Y-%m-%d").is_ok() {
        job.parsed.date.trim().to_string()
    } else {
        Local::now().format("%Y-%m-%d").to_string()
    };

    let matched_student = if is_student_fee {
        resolve_mali_student(cfg, &job.parsed, &job.raw_text)
    } else {
        None
    };

    let (fee_kind, months) = if is_student_fee {
        detect_fee_kind_and_months(&job.parsed, &job.raw_text, &payment_date)
    } else {
        ("monthly", Vec::new())
    };

    let total_amount_sen = amount_to_sen(&job.parsed.amount)
        .or_else(|| {
            matched_student.as_ref().and_then(|s| {
                let fallback = if fee_kind == "egitim" {
                    s.egitim_fee_sen
                } else {
                    s.monthly_fee_sen
                };
                if fallback > 0 {
                    Some(fallback)
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| "Nominal RM belum terbaca pada dokumen ini.".to_string())?;

    let ocr_truncated: String = job.raw_text.chars().take(4000).collect();

    let (endpoint, metadata_val) = if is_student_fee {
        let student_name = if !job.parsed.student_name.trim().is_empty() {
            job.parsed.student_name.trim().to_string()
        } else {
            matched_student
                .as_ref()
                .map(|s| s.name.clone())
                .unwrap_or_default()
        };
        let enqueue_wa = !job.wa_already_sent && matches!(cfg.wa_mode, MaliWaMode::ViaMaliServer);
        let meta = json!({
            "currency": "RM",
            "payment_date": payment_date,
            "total_amount_sen": total_amount_sen,
            "belge_no": job.parsed.invoice.trim(),
            "student_id": matched_student.as_ref().map(|s| s.id),
            "student_name": student_name,
            "fee_kind": fee_kind,
            "months": months,
            "cash_code": cfg.default_cash_code.trim(),
            "post_mode": cfg.post_mode.api_value(),
            "output_format": output_format,
            "renamed_filename": job.filename,
            "ocr_text": ocr_truncated,
            "backup_gdrive": cfg.backup_gdrive,
            "enqueue_wa": enqueue_wa,
            "wa_already_sent": job.wa_already_sent,
            "wa_as_doc": job.wa_as_doc,
        });
        (format!("{base_url}/api/bridge/v1/resit/push"), meta)
    } else {
        let category = if job.parsed.category.trim().is_empty() {
            "Lainnya"
        } else {
            job.parsed.category.trim()
        };
        let meta = json!({
            "currency": "RM",
            "payment_date": payment_date,
            "total_amount_sen": total_amount_sen,
            "belge_no": job.parsed.invoice.trim(),
            "category": category,
            "vendor": job.parsed.vendor.trim(),
            "cash_code": cfg.default_cash_code.trim(),
            "output_format": output_format,
            "renamed_filename": job.filename,
            "ocr_text": ocr_truncated,
            "backup_gdrive": cfg.backup_gdrive,
        });
        (format!("{base_url}/api/bridge/v1/bill/push"), meta)
    };

    let metadata_json = serde_json::to_string(&metadata_val)
        .map_err(|e| format!("Gagal menyusun metadata Mali: {e}"))?;
    let boundary = format!(
        "----ResitRapihMaliBoundary{:x}{:x}",
        now_epoch_secs(),
        job.item_id
    );
    let multipart_bytes = build_multipart_body(
        &boundary,
        &job.filename,
        file_mime,
        &file_bytes,
        &metadata_json,
    );

    let agent = build_http_agent(45);
    let resp = agent
        .post(&endpoint)
        .set("Accept", "application/json")
        .set("Authorization", &format!("Bearer {token}"))
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send_bytes(&multipart_bytes)
        .map_err(|e| format_mali_ureq_error("Pengiriman dokumen ke Mali", e, token))?;

    let val: Value = resp
        .into_json()
        .map_err(|e| redact_secret(&format!("Respons Mali bukan JSON valid: {e}"), token))?;

    let deduplicated = val["deduplicated"].as_bool().unwrap_or(false);
    let voucher_id = val["voucher_id"].as_i64();
    let draft_id = val["draft_id"].as_i64();
    let receipt_id = val["receipt_id"].as_i64();
    let wa_status = val["wa_status"].as_str().map(str::to_string);

    let badge_label = if deduplicated {
        if let Some(vid) = voucher_id {
            format!("Sudah di Mali (Fiş #{vid})")
        } else if let Some(did) = draft_id {
            format!("Sudah di Mali (Draft #{did})")
        } else if let Some(rid) = receipt_id {
            format!("Sudah di Mali (#{rid})")
        } else {
            "Sudah di Mali".to_string()
        }
    } else if let Some(vid) = voucher_id {
        format!("Fiş Mali #{vid}")
    } else if let Some(did) = draft_id {
        format!("Draft Mali #{did}")
    } else if let Some(rid) = receipt_id {
        format!("Arsip Mali #{rid}")
    } else {
        "Tersinkron Mali".to_string()
    };

    let detail_msg = if deduplicated {
        format!(
            "Dokumen '{}' sudah tersimpan di Mali ({badge_label}).",
            job.filename
        )
    } else if let Some(vid) = voucher_id {
        format!("Tercatat di Mali sebagai Fiş #{vid}.")
    } else if let Some(did) = draft_id {
        format!("Tersimpan di Mali sebagai Draft Fiş #{did} untuk tinjauan bendahara.")
    } else {
        format!("Berhasil dikirim ke Mali ({badge_label}).")
    };

    Ok(MaliPushOutcome::Pushed {
        badge_label,
        detail_msg,
        deduplicated,
        voucher_id,
        draft_id,
        receipt_id,
        wa_status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rm_currency_and_amount_to_sen_checks() {
        assert!(is_rm_currency("RM", "RM150"));
        assert!(is_rm_currency("MYR", "MYR 45.90"));
        assert!(is_rm_currency("", "RM150"));
        assert!(is_rm_currency("", "150.00"));
        assert!(!is_rm_currency("Rp", "Rp125000"));
        assert!(!is_rm_currency("", "Rp125000"));
        assert!(!is_rm_currency("USD", "$29.99"));
        assert!(!is_rm_currency("", "$29.99"));
        assert!(!is_rm_currency("TL", "TL450.75"));

        assert_eq!(amount_to_sen("RM150"), Some(15000));
        assert_eq!(amount_to_sen("RM 1,250.50"), Some(125050));
        assert_eq!(amount_to_sen("RM45.90"), Some(4590));
        assert_eq!(amount_to_sen(""), None);
    }

    #[test]
    fn normalize_url_and_multipart_builder_are_rfc7578_valid() {
        assert_eq!(
            normalize_mali_url("https://mali.makeapp.biz.id/").unwrap(),
            "https://mali.makeapp.biz.id"
        );
        assert!(normalize_mali_url("").is_err());
        assert!(normalize_mali_url("ftp://mali.example.com").is_err());

        let body = build_multipart_body(
            "BOUND123",
            "2026-11-27_Test_RM150.pdf",
            "application/pdf",
            b"%PDF-1.4\nhello",
            r#"{"currency":"RM","total_amount_sen":15000}"#,
        );
        let body_str = String::from_utf8_lossy(&body);
        assert!(body_str.starts_with("--BOUND123\r\n"));
        assert!(body_str.contains(
            "Content-Disposition: form-data; name=\"file\"; filename=\"2026-11-27_Test_RM150.pdf\"\r\n"
        ));
        assert!(body_str.contains("Content-Type: application/pdf\r\n\r\n%PDF-1.4\nhello\r\n"));
        assert!(body_str.contains("Content-Disposition: form-data; name=\"metadata\"\r\n"));
        assert!(body_str.contains(r#"{"currency":"RM","total_amount_sen":15000}"#));
        assert!(body_str.ends_with("--BOUND123--\r\n"));
    }

    #[test]
    fn offline_mali_student_cache_matches_word_boundary() {
        let cache = vec![MaliStudentCache {
            id: 7,
            name: "Ahmad Fauzi".into(),
            guardian: "Ustaz Mahmud".into(),
            teacher_id: Some(1),
            monthly_fee_sen: 15000,
            egitim_fee_sen: 30000,
        }];
        let mut parsed = ParsedReceipt {
            date: "2026-11-27".into(),
            vendor: "Maybank".into(),
            amount: "RM150".into(),
            currency: "RM".into(),
            category: "Bank".into(),
            ..Default::default()
        };
        let raw = "MAYBANK2U\nRecipient Reference: Yuran Nov Ahmad Fauzi\nAmount: RM 150.00";
        assert!(apply_mali_student_cache(&mut parsed, raw, &cache));
        assert!(parsed.is_student_fee);
        assert_eq!(parsed.category, "Yuran Siswa");
        assert_eq!(parsed.student_name, "Ahmad Fauzi");
    }
}
