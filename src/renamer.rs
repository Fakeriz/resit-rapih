use crate::parser::{format_person_slug, ParsedReceipt};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_STEM_CHARS: usize = 160;
const MAX_UNDO_BATCHES: usize = 50;

const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn sanitize_filename_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    collapse_separators(&out)
}

fn collapse_separators(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_sep: Option<char> = None;

    for ch in input.chars() {
        if matches!(ch, '_' | '-' | ' ') {
            let mapped = if ch == ' ' { '_' } else { ch };
            if prev_sep.is_none() {
                out.push(mapped);
                prev_sep = Some(mapped);
            } else if prev_sep == Some('-') && mapped == '_' {
                // Prefer underscore when adjacent mix like "-_" appears
                out.pop();
                out.push('_');
                prev_sep = Some('_');
            }
        } else {
            out.push(ch);
            prev_sep = None;
        }
    }

    out.trim_matches(['_', '-', '.', ' ']).to_string()
}

pub fn guard_windows_stem(stem: &str) -> String {
    let mut cleaned = sanitize_filename_component(stem);
    cleaned = cleaned.trim_matches(['_', '-', '.', ' ']).to_string();

    if cleaned.is_empty() {
        cleaned = "Dokumen".to_string();
    }

    // Truncate cleanly on char boundaries
    if cleaned.chars().count() > MAX_STEM_CHARS {
        cleaned = cleaned.chars().take(MAX_STEM_CHARS).collect();
        cleaned = cleaned.trim_end_matches(['_', '-', '.', ' ']).to_string();
    }

    let upper_base = cleaned
        .split('.')
        .next()
        .unwrap_or(&cleaned)
        .to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&upper_base.as_str()) {
        cleaned = format!("_{cleaned}");
    }

    cleaned
}

pub fn render_target_filename(
    template: &str,
    parsed: &ParsedReceipt,
    original_path: &Path,
) -> String {
    let orig_stem = original_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dokumen");
    let ext = original_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (year, month, day) = split_iso_date(&parsed.date);
    let vendor_val = if parsed.vendor.trim().is_empty() {
        "TanpaVendor"
    } else {
        parsed.vendor.trim()
    };

    let active_template = if template.trim().is_empty() {
        "{date}_{vendor}_{amount}"
    } else {
        template
    };

    let student_slug = format_person_slug(&parsed.student_name);

    let expanded = active_template
        .replace("{date}", parsed.date.trim())
        .replace("{year}", year)
        .replace("{month}", month)
        .replace("{day}", day)
        .replace("{vendor}", vendor_val)
        .replace("{student}", &student_slug)
        .replace("{amount}", parsed.amount.trim())
        .replace("{invoice}", parsed.invoice.trim())
        .replace("{category}", parsed.category.trim())
        .replace("{orig}", orig_stem);

    let safe_stem = guard_windows_stem(&expanded);
    if ext.is_empty() {
        safe_stem
    } else {
        format!("{safe_stem}.{ext}")
    }
}

fn split_iso_date(date: &str) -> (&str, &str, &str) {
    let mut parts = date.split('-');
    let y = parts.next().unwrap_or("");
    let m = parts.next().unwrap_or("");
    let d = parts.next().unwrap_or("");
    if y.len() == 4 && m.len() == 2 && d.len() == 2 {
        (y, m, d)
    } else {
        ("", "", "")
    }
}

pub fn is_already_matching(current_filename: &str, base_target_filename: &str) -> bool {
    if current_filename.eq_ignore_ascii_case(base_target_filename) {
        return true;
    }

    let curr_path = Path::new(current_filename);
    let target_path = Path::new(base_target_filename);

    let curr_ext = curr_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let target_ext = target_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if curr_ext != target_ext {
        return false;
    }

    let curr_stem = curr_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let target_stem = target_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if let Some(rest) = curr_stem.strip_prefix(&format!("{target_stem}_")) {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit());
    }

    false
}

pub fn resolve_batch_collisions(
    items: &[(PathBuf, String, bool)], // (source_path, base_target_filename, skip_collision)
) -> Vec<String> {
    let mut claimed_per_dir: HashMap<PathBuf, HashSet<String>> = HashMap::new();
    let mut resolved = Vec::with_capacity(items.len());

    for (source_path, base_target, skip_collision) in items {
        if *skip_collision {
            resolved.push(base_target.clone());
            continue;
        }

        let parent = source_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let source_name_lower = source_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let claimed = claimed_per_dir.entry(parent.clone()).or_default();
        let target_path = Path::new(base_target);
        let stem = target_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Dokumen");
        let ext = target_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let mut candidate = base_target.clone();
        let mut suffix: u32 = 2;

        loop {
            let cand_lower = candidate.to_ascii_lowercase();
            let disk_path = parent.join(&candidate);
            let exists_other_on_disk = cand_lower != source_name_lower && disk_path.exists();
            let taken_in_batch = claimed.contains(&cand_lower);

            if !exists_other_on_disk && !taken_in_batch {
                claimed.insert(cand_lower);
                resolved.push(candidate);
                break;
            }

            candidate = if ext.is_empty() {
                format!("{stem}_{suffix}")
            } else {
                format!("{stem}_{suffix}.{ext}")
            };
            suffix += 1;
        }
    }

    resolved
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoEntry {
    pub from_path: PathBuf,
    pub to_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoBatch {
    pub timestamp: String,
    pub entries: Vec<UndoEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UndoHistory {
    pub batches: Vec<UndoBatch>,
}

impl UndoHistory {
    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder riwayat undo: {e}"))?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Gagal menyimpan riwayat undo: {e}"))?;
        fs::write(path, body).map_err(|e| format!("Gagal menulis file riwayat undo: {e}"))
    }

    pub fn push_batch(&mut self, entries: Vec<UndoEntry>) {
        if entries.is_empty() {
            return;
        }
        self.batches.push(UndoBatch {
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            entries,
        });
        if self.batches.len() > MAX_UNDO_BATCHES {
            let overflow = self.batches.len() - MAX_UNDO_BATCHES;
            self.batches.drain(0..overflow);
        }
    }

    pub fn last_batch_len(&self) -> usize {
        self.batches.last().map(|b| b.entries.len()).unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct RenameOutcome {
    pub index: usize,
    pub from_path: PathBuf,
    pub to_path: PathBuf,
    pub result: Result<(), String>,
}

pub fn execute_renames(
    plan: &[(usize, PathBuf, PathBuf)],
    history_path: &Path,
) -> (Vec<RenameOutcome>, Option<String>) {
    let mut outcomes = Vec::with_capacity(plan.len());
    let mut succeeded_entries = Vec::new();

    for (idx, from_path, to_path) in plan {
        if from_path == to_path {
            outcomes.push(RenameOutcome {
                index: *idx,
                from_path: from_path.clone(),
                to_path: to_path.clone(),
                result: Ok(()),
            });
            continue;
        }

        if to_path.exists()
            && !from_path
                .to_string_lossy()
                .eq_ignore_ascii_case(&to_path.to_string_lossy())
        {
            outcomes.push(RenameOutcome {
                index: *idx,
                from_path: from_path.clone(),
                to_path: to_path.clone(),
                result: Err(format!(
                    "File tujuan sudah ada: {}",
                    to_path.file_name().and_then(|n| n.to_str()).unwrap_or("")
                )),
            });
            continue;
        }

        match fs::rename(from_path, to_path) {
            Ok(()) => {
                succeeded_entries.push(UndoEntry {
                    from_path: from_path.clone(),
                    to_path: to_path.clone(),
                });
                outcomes.push(RenameOutcome {
                    index: *idx,
                    from_path: from_path.clone(),
                    to_path: to_path.clone(),
                    result: Ok(()),
                });
            }
            Err(e) => {
                outcomes.push(RenameOutcome {
                    index: *idx,
                    from_path: from_path.clone(),
                    to_path: to_path.clone(),
                    result: Err(format!("Gagal rename (file mungkin sedang dibuka): {e}")),
                });
            }
        }
    }

    let mut history_err = None;
    if !succeeded_entries.is_empty() {
        let mut history = UndoHistory::load_from(history_path);
        history.push_batch(succeeded_entries);
        if let Err(e) = history.save_to(history_path) {
            history_err = Some(e);
        }
    }

    (outcomes, history_err)
}

#[derive(Debug, Clone, Default)]
pub struct UndoReport {
    pub restored: Vec<UndoEntry>,
    pub errors: Vec<String>,
}

pub fn undo_last_batch(history_path: &Path) -> Result<UndoReport, String> {
    let mut history = UndoHistory::load_from(history_path);
    let Some(batch) = history.batches.pop() else {
        return Err("Belum ada riwayat rename untuk dibatalkan.".to_string());
    };

    let mut report = UndoReport::default();
    for entry in batch.entries.into_iter().rev() {
        if !entry.to_path.exists() {
            report
                .errors
                .push(format!("File tidak ditemukan: {}", entry.to_path.display()));
            continue;
        }
        if entry.from_path.exists()
            && !entry
                .from_path
                .to_string_lossy()
                .eq_ignore_ascii_case(&entry.to_path.to_string_lossy())
        {
            report.errors.push(format!(
                "Nama asal sudah dipakai file lain: {}",
                entry.from_path.display()
            ));
            continue;
        }
        match fs::rename(&entry.to_path, &entry.from_path) {
            Ok(()) => report.restored.push(entry),
            Err(e) => report.errors.push(format!(
                "Gagal mengembalikan {}: {e}",
                entry.to_path.display()
            )),
        }
    }

    history.save_to(history_path)?;
    Ok(report)
}
