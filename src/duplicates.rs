use crate::extractor::compute_file_sha256;
use crate::parser::{parse_amount_value, ParsedReceipt};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub struct DuplicateCandidate<'a> {
    pub original_name: &'a str,
    pub path: &'a Path,
    pub target_dir: &'a Path,
    pub base_target_name: &'a str,
    pub file_sha256: &'a str,
    pub parsed: &'a ParsedReceipt,
}

fn same_path_best_effort(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
        return ca == cb;
    }
    a.to_string_lossy()
        .replace('\\', "/")
        .eq_ignore_ascii_case(&b.to_string_lossy().replace('\\', "/"))
}

fn identity_matches(a: &ParsedReceipt, b: &ParsedReceipt) -> bool {
    let inv_a = a.invoice.trim();
    let inv_b = b.invoice.trim();
    if !inv_a.is_empty() && !inv_b.is_empty() && inv_a.eq_ignore_ascii_case(inv_b) {
        return true;
    }

    let stu_a = a.student_name.trim();
    let stu_b = b.student_name.trim();
    if !stu_a.is_empty() && !stu_b.is_empty() && stu_a.eq_ignore_ascii_case(stu_b) {
        return true;
    }

    let ven_a = a.vendor.trim();
    let ven_b = b.vendor.trim();
    !ven_a.is_empty() && !ven_b.is_empty() && ven_a.eq_ignore_ascii_case(ven_b)
}

pub fn detect_duplicates(items: &[DuplicateCandidate<'_>]) -> Vec<Option<String>> {
    let mut results: Vec<Option<String>> = vec![None; items.len()];
    let mut seen_hashes: HashMap<&str, usize> = HashMap::new();
    let mut disk_hash_cache: HashMap<String, String> = HashMap::new();

    for (idx, item) in items.iter().enumerate() {
        // 1. Exact byte match against earlier items in queue
        if !item.file_sha256.is_empty() {
            if let Some(&earlier_idx) = seen_hashes.get(item.file_sha256) {
                results[idx] = Some(format!(
                    "Duplikat persis file {}",
                    items[earlier_idx].original_name
                ));
                continue;
            }
            seen_hashes.insert(item.file_sha256, idx);
        }

        // 2. Semantic transaction match against earlier items
        let date_trim = item.parsed.date.trim();
        let amount_val = parse_amount_value(&item.parsed.amount);
        if !date_trim.is_empty() {
            if let Some(val) = amount_val.filter(|&v| v > 0.0) {
                let mut matched_earlier: Option<usize> = None;
                for (earlier_idx, earlier) in items.iter().enumerate().take(idx) {
                    if earlier.parsed.date.trim() != date_trim {
                        continue;
                    }
                    let Some(earlier_val) = parse_amount_value(&earlier.parsed.amount) else {
                        continue;
                    };
                    if (earlier_val - val).abs() < 0.005
                        && identity_matches(item.parsed, earlier.parsed)
                    {
                        matched_earlier = Some(earlier_idx);
                        break;
                    }
                }
                if let Some(earlier_idx) = matched_earlier {
                    results[idx] = Some(format!(
                        "Transaksi serupa dgn {} (tanggal, nominal & identitas sama)",
                        items[earlier_idx].original_name
                    ));
                    continue;
                }
            }
        }

        // 3. Existing disk file hash match at base destination (O(1) check only when collision candidate exists)
        if !item.file_sha256.is_empty() && !item.base_target_name.trim().is_empty() {
            let candidate_disk = item.target_dir.join(item.base_target_name);
            if candidate_disk.is_file() && !same_path_best_effort(item.path, &candidate_disk) {
                let cache_key = candidate_disk.to_string_lossy().to_string();
                let disk_hash = disk_hash_cache
                    .entry(cache_key)
                    .or_insert_with(|| compute_file_sha256(&candidate_disk));
                if !disk_hash.is_empty() && disk_hash == item.file_sha256 {
                    results[idx] = Some(format!(
                        "File identik sudah ada di folder tujuan ({})",
                        item.base_target_name
                    ));
                }
            }
        }
    }

    results
}
