use crate::parser::{format_person_slug, ParsedReceipt};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_STEM_CHARS: usize = 160;
const MAX_FOLDER_SEGMENT_CHARS: usize = 64;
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

pub fn sanitize_folder_segment(raw: &str) -> String {
    let mut replaced = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            replaced.push('-');
        } else if ch.is_whitespace() {
            replaced.push(' ');
        } else {
            replaced.push(ch);
        }
    }

    let mut collapsed = String::with_capacity(replaced.len());
    let mut prev_space = false;
    for ch in replaced.chars() {
        if ch == ' ' {
            if !prev_space {
                collapsed.push(' ');
                prev_space = true;
            }
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }

    let mut cleaned = collapsed.trim_matches([' ', '.', '_', '-']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return String::new();
    }

    if cleaned.chars().count() > MAX_FOLDER_SEGMENT_CHARS {
        cleaned = cleaned.chars().take(MAX_FOLDER_SEGMENT_CHARS).collect();
        cleaned = cleaned.trim_end_matches([' ', '.', '_', '-']).to_string();
    }
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return String::new();
    }

    let upper_base = cleaned
        .split('.')
        .next()
        .unwrap_or(&cleaned)
        .trim()
        .to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&upper_base.as_str()) {
        cleaned = format!("_{cleaned}");
    }

    cleaned
}

pub fn render_target_subfolder(subfolder_template: &str, parsed: &ParsedReceipt) -> PathBuf {
    let (year, month, day) = split_iso_date(&parsed.date);
    let category = if parsed.category.trim().is_empty() {
        "Lainnya"
    } else {
        parsed.category.trim()
    };
    let vendor = if parsed.vendor.trim().is_empty() {
        "TanpaVendor"
    } else {
        parsed.vendor.trim()
    };
    let student = parsed.student_name.trim();
    let currency = parsed.currency.trim();
    let invoice = parsed.invoice.trim();
    let date = parsed.date.trim();

    let mut rel_path = PathBuf::new();
    for raw_seg in subfolder_template.split(['/', '\\']) {
        let trimmed = raw_seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        let has_date_token =
            trimmed.contains("{year}") || trimmed.contains("{month}") || trimmed.contains("{date}");

        let expanded = trimmed
            .replace("{category}", category)
            .replace("{year}", year)
            .replace("{month}", month)
            .replace("{day}", day)
            .replace("{date}", date)
            .replace("{vendor}", vendor)
            .replace("{student}", student)
            .replace("{currency}", currency)
            .replace("{invoice}", invoice);

        let sanitized = sanitize_folder_segment(&expanded);
        if sanitized.is_empty() {
            if has_date_token {
                rel_path.push("Tanpa Tanggal");
            }
        } else {
            rel_path.push(sanitized);
        }
    }

    rel_path
}

pub fn format_subfolder_display(rel: &Path) -> String {
    rel.components()
        .filter_map(|c| match c {
            std::path::Component::Normal(os) => Some(os.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn normalize_path_lexical(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    let leading_slash = raw.starts_with('/');
    for seg in raw.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    let joined = parts.join("/");
    let normalized = if leading_slash {
        format!("/{joined}")
    } else {
        joined
    };
    normalized.to_ascii_lowercase()
}

fn canonicalish_key(path: &Path) -> String {
    if let Ok(canon) = fs::canonicalize(path) {
        return normalize_path_lexical(&canon);
    }
    let mut cur = Some(path);
    let mut tail_parts = Vec::new();
    while let Some(p) = cur {
        if let Ok(canon) = fs::canonicalize(p) {
            let mut combined = canon;
            for part in tail_parts.into_iter().rev() {
                combined.push(part);
            }
            return normalize_path_lexical(&combined);
        }
        if let Some(name) = p.file_name() {
            tail_parts.push(name.to_os_string());
        }
        cur = p.parent().filter(|parent| *parent != p);
    }
    normalize_path_lexical(path)
}

fn same_file_path(a: &Path, b: &Path) -> bool {
    if a.exists() && b.exists() {
        if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
            return normalize_path_lexical(&ca) == normalize_path_lexical(&cb);
        }
    }
    canonicalish_key(a) == canonicalish_key(b)
}

fn same_dir_path(a: &Path, b: &Path) -> bool {
    let a_exists = a.exists();
    let b_exists = b.exists();
    if a_exists && b_exists {
        if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
            return normalize_path_lexical(&ca) == normalize_path_lexical(&cb);
        }
    } else if a_exists != b_exists {
        return false;
    }
    canonicalish_key(a) == canonicalish_key(b)
}

fn normalize_dir_key(dir: &Path) -> String {
    canonicalish_key(dir)
}

pub fn is_already_in_target_location(
    source_path: &Path,
    target_dir: &Path,
    current_filename: &str,
    base_target_filename: &str,
) -> bool {
    if !is_already_matching(current_filename, base_target_filename) {
        return false;
    }
    if let Some(parent) = source_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        return same_dir_path(parent, target_dir);
    }
    // Cross-platform fallback when inspecting synthetic Windows-style paths on non-Windows hosts
    let raw = source_path.to_string_lossy();
    if let Some(idx) = raw.rfind(['/', '\\']) {
        let parent_str = &raw[..idx];
        return same_dir_path(Path::new(parent_str), target_dir);
    }
    same_dir_path(Path::new("."), target_dir)
}

pub fn resolve_batch_collisions(
    items: &[(PathBuf, String, bool)], // (source_path, base_target_filename, skip_collision)
) -> Vec<String> {
    let mapped: Vec<(PathBuf, PathBuf, String, bool)> = items
        .iter()
        .map(|(source_path, base_target, skip)| {
            let parent = source_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            (source_path.clone(), parent, base_target.clone(), *skip)
        })
        .collect();
    resolve_batch_targets(&mapped)
}

pub fn resolve_batch_targets(
    items: &[(PathBuf, PathBuf, String, bool)], // (source_path, target_dir, base_target_filename, skip_collision)
) -> Vec<String> {
    let mut claimed_per_dir: HashMap<String, HashSet<String>> = HashMap::new();
    let mut resolved = Vec::with_capacity(items.len());

    for (source_path, target_dir, base_target, skip_collision) in items {
        if *skip_collision {
            resolved.push(base_target.clone());
            continue;
        }

        let dir_key = normalize_dir_key(target_dir);
        let claimed = claimed_per_dir.entry(dir_key).or_default();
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
            let disk_path = target_dir.join(&candidate);
            let exists_other_on_disk =
                disk_path.exists() && !same_file_path(source_path, &disk_path);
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_dirs: Vec<PathBuf>,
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
        self.push_batch_with_dirs(entries, Vec::new());
    }

    pub fn push_batch_with_dirs(&mut self, entries: Vec<UndoEntry>, created_dirs: Vec<PathBuf>) {
        if entries.is_empty() {
            return;
        }
        self.batches.push(UndoBatch {
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            entries,
            created_dirs,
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

pub fn move_file_with_fallback(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            if !from.exists() || same_file_path(from, to) {
                return Err(rename_err);
            }
            fs::copy(from, to)?;
            if let Err(rm_err) = fs::remove_file(from) {
                let _ = fs::remove_file(to);
                return Err(rm_err);
            }
            Ok(())
        }
    }
}

fn collect_missing_parent_dirs(target_file: &Path) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    let mut cur = target_file.parent();
    while let Some(dir) = cur {
        if dir.as_os_str().is_empty() || dir.exists() {
            break;
        }
        missing.push(dir.to_path_buf());
        cur = dir.parent().filter(|p| *p != dir);
    }
    missing.reverse();
    missing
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
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut created_dir_keys: HashSet<String> = HashSet::new();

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

        if to_path.exists() && !same_file_path(from_path, to_path) {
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

        let newly_missing_dirs = collect_missing_parent_dirs(to_path);

        match move_file_with_fallback(from_path, to_path) {
            Ok(()) => {
                for dir in newly_missing_dirs {
                    let key = normalize_dir_key(&dir);
                    if created_dir_keys.insert(key) {
                        created_dirs.push(dir);
                    }
                }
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
        history.push_batch_with_dirs(succeeded_entries, created_dirs);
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

    let has_recorded_dirs = !batch.created_dirs.is_empty();
    let mut report = UndoReport::default();
    for entry in batch.entries.into_iter().rev() {
        if !entry.to_path.exists() {
            report
                .errors
                .push(format!("File tidak ditemukan: {}", entry.to_path.display()));
            continue;
        }
        if entry.from_path.exists() && !same_file_path(&entry.from_path, &entry.to_path) {
            report.errors.push(format!(
                "Nama asal sudah dipakai file lain: {}",
                entry.from_path.display()
            ));
            continue;
        }
        match move_file_with_fallback(&entry.to_path, &entry.from_path) {
            Ok(()) => {
                if !has_recorded_dirs {
                    // Fallback for legacy undo batches without recorded created_dirs:
                    // walk up to 3 parent levels and prune empty auto-created subfolders.
                    let from_parent = entry.from_path.parent();
                    let mut cur_dir = entry.to_path.parent();
                    for _ in 0..3 {
                        let Some(dir) = cur_dir else {
                            break;
                        };
                        if from_parent.is_some_and(|fp| same_dir_path(dir, fp)) {
                            break;
                        }
                        if fs::remove_dir(dir).is_ok() {
                            cur_dir = dir.parent();
                        } else {
                            break;
                        }
                    }
                }
                report.restored.push(entry);
            }
            Err(e) => report.errors.push(format!(
                "Gagal mengembalikan {}: {e}",
                entry.to_path.display()
            )),
        }
    }

    if has_recorded_dirs {
        // Remove deepest auto-created directories first; non-empty dirs are safely left intact.
        let mut dirs = batch.created_dirs;
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        for dir in dirs {
            let _ = fs::remove_dir(&dir);
        }
    }

    history.save_to(history_path)?;
    Ok(report)
}
