use crate::config::{GuardianMapping, TeacherContact};
use chrono::NaiveDate;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedReceipt {
    pub date: String,
    pub date_from_file_mtime: bool,
    pub vendor: String,
    pub amount: String,
    pub currency: String,
    pub invoice: String,
    pub category: String,
    pub is_student_fee: bool,
    pub student_name: String,
}

struct VendorAlias {
    pattern: &'static str,
    whole_word: bool,
    canonical: &'static str,
}

const BUILTIN_VENDORS: &[VendorAlias] = &[
    VendorAlias {
        pattern: "SUMBER ALFARIA",
        whole_word: false,
        canonical: "Alfamart",
    },
    VendorAlias {
        pattern: "ALFAMART",
        whole_word: false,
        canonical: "Alfamart",
    },
    VendorAlias {
        pattern: "ALFAMIDI",
        whole_word: false,
        canonical: "Alfamidi",
    },
    VendorAlias {
        pattern: "MIDI UTAMA",
        whole_word: false,
        canonical: "Alfamidi",
    },
    VendorAlias {
        pattern: "INDOMARCO PRISMATAMA",
        whole_word: false,
        canonical: "Indomaret",
    },
    VendorAlias {
        pattern: "INDOMARET",
        whole_word: false,
        canonical: "Indomaret",
    },
    VendorAlias {
        pattern: "PERUSAHAAN LISTRIK NEGARA",
        whole_word: false,
        canonical: "PLN",
    },
    VendorAlias {
        pattern: "PLN",
        whole_word: true,
        canonical: "PLN",
    },
    VendorAlias {
        pattern: "TELEKOMUNIKASI INDONESIA",
        whole_word: false,
        canonical: "IndiHome",
    },
    VendorAlias {
        pattern: "INDIHOME",
        whole_word: false,
        canonical: "IndiHome",
    },
    VendorAlias {
        pattern: "TELKOMSEL",
        whole_word: false,
        canonical: "Telkomsel",
    },
    VendorAlias {
        pattern: "XL AXIATA",
        whole_word: false,
        canonical: "XLAxiata",
    },
    VendorAlias {
        pattern: "INDOSAT",
        whole_word: false,
        canonical: "Indosat",
    },
    VendorAlias {
        pattern: "BIZNET",
        whole_word: false,
        canonical: "Biznet",
    },
    VendorAlias {
        pattern: "TOKOPEDIA",
        whole_word: false,
        canonical: "Tokopedia",
    },
    VendorAlias {
        pattern: "SHOPEE",
        whole_word: false,
        canonical: "Shopee",
    },
    VendorAlias {
        pattern: "BUKALAPAK",
        whole_word: false,
        canonical: "Bukalapak",
    },
    VendorAlias {
        pattern: "LAZADA",
        whole_word: false,
        canonical: "Lazada",
    },
    VendorAlias {
        pattern: "BLIBLI",
        whole_word: false,
        canonical: "Blibli",
    },
    VendorAlias {
        pattern: "APLIKASI KARYA ANAK BANGSA",
        whole_word: false,
        canonical: "Gojek",
    },
    VendorAlias {
        pattern: "GOJEK",
        whole_word: false,
        canonical: "Gojek",
    },
    VendorAlias {
        pattern: "GO-JEK",
        whole_word: false,
        canonical: "Gojek",
    },
    VendorAlias {
        pattern: "GOTO",
        whole_word: true,
        canonical: "Gojek",
    },
    VendorAlias {
        pattern: "GRAB",
        whole_word: true,
        canonical: "Grab",
    },
    VendorAlias {
        pattern: "PERTAMINA",
        whole_word: false,
        canonical: "Pertamina",
    },
    VendorAlias {
        pattern: "SHELL",
        whole_word: true,
        canonical: "Shell",
    },
    VendorAlias {
        pattern: "BANK CENTRAL ASIA",
        whole_word: false,
        canonical: "BCA",
    },
    VendorAlias {
        pattern: "BCA",
        whole_word: true,
        canonical: "BCA",
    },
    VendorAlias {
        pattern: "BANK MANDIRI",
        whole_word: false,
        canonical: "Mandiri",
    },
    VendorAlias {
        pattern: "MANDIRI",
        whole_word: true,
        canonical: "Mandiri",
    },
    VendorAlias {
        pattern: "BANK RAKYAT INDONESIA",
        whole_word: false,
        canonical: "BRI",
    },
    VendorAlias {
        pattern: "BRI",
        whole_word: true,
        canonical: "BRI",
    },
    VendorAlias {
        pattern: "BANK NEGARA INDONESIA",
        whole_word: false,
        canonical: "BNI",
    },
    VendorAlias {
        pattern: "BNI",
        whole_word: true,
        canonical: "BNI",
    },
    VendorAlias {
        pattern: "PDAM",
        whole_word: true,
        canonical: "PDAM",
    },
    VendorAlias {
        pattern: "BPJS",
        whole_word: true,
        canonical: "BPJS",
    },
    VendorAlias {
        pattern: "TENAGA NASIONAL",
        whole_word: false,
        canonical: "TNB",
    },
    VendorAlias {
        pattern: "TNB",
        whole_word: true,
        canonical: "TNB",
    },
    VendorAlias {
        pattern: "PETRONAS",
        whole_word: false,
        canonical: "Petronas",
    },
    VendorAlias {
        pattern: "TELEKOM MALAYSIA",
        whole_word: false,
        canonical: "Unifi",
    },
    VendorAlias {
        pattern: "UNIFI",
        whole_word: true,
        canonical: "Unifi",
    },
    VendorAlias {
        pattern: "BIM BIRLESIK",
        whole_word: false,
        canonical: "BIM",
    },
    VendorAlias {
        pattern: "BIM",
        whole_word: true,
        canonical: "BIM",
    },
    VendorAlias {
        pattern: "MIGROS",
        whole_word: false,
        canonical: "Migros",
    },
    VendorAlias {
        pattern: "A101",
        whole_word: true,
        canonical: "A101",
    },
    VendorAlias {
        pattern: "SOK MARKET",
        whole_word: false,
        canonical: "SOK",
    },
    VendorAlias {
        pattern: "SOK",
        whole_word: true,
        canonical: "SOK",
    },
    VendorAlias {
        pattern: "TURK TELEKOM",
        whole_word: false,
        canonical: "TurkTelekom",
    },
    VendorAlias {
        pattern: "TURKCELL",
        whole_word: false,
        canonical: "Turkcell",
    },
    VendorAlias {
        pattern: "STRIPE",
        whole_word: true,
        canonical: "Stripe",
    },
    VendorAlias {
        pattern: "AMAZON WEB SERVICES",
        whole_word: false,
        canonical: "AWS",
    },
    VendorAlias {
        pattern: "AMAZON",
        whole_word: true,
        canonical: "Amazon",
    },
    VendorAlias {
        pattern: "STARBUCKS",
        whole_word: false,
        canonical: "Starbucks",
    },
    VendorAlias {
        pattern: "MCDONALD",
        whole_word: false,
        canonical: "McDonalds",
    },
    VendorAlias {
        pattern: "KFC",
        whole_word: true,
        canonical: "KFC",
    },
];

pub fn parse_receipt_text(
    text: &str,
    custom_aliases: &[(String, String)],
    file_mtime: Option<NaiveDate>,
) -> ParsedReceipt {
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let (date, date_from_file_mtime) = match extract_date(&lines) {
        Some(d) => (d.format("%Y-%m-%d").to_string(), false),
        None => match file_mtime {
            Some(d) => (d.format("%Y-%m-%d").to_string(), true),
            None => (String::new(), false),
        },
    };

    let vendor = extract_vendor(&lines, text, custom_aliases);
    let (amount, currency) = extract_total_amount(&lines, text);
    let invoice = extract_invoice(&lines);
    let is_student_fee = detect_student_fee(&vendor, text);
    let student_name = extract_student_name(&lines, is_student_fee);
    let category = if is_student_fee {
        "Yuran Siswa".to_string()
    } else {
        classify_category(&vendor, text)
    };

    ParsedReceipt {
        date,
        date_from_file_mtime,
        vendor,
        amount,
        currency,
        invoice,
        category,
        is_student_fee,
        student_name,
    }
}

pub fn fold_turkish_and_accents(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push(if ch.is_uppercase() { 'I' } else { 'i' }),
            'Ş' | 'ş' => out.push(if ch.is_uppercase() { 'S' } else { 's' }),
            'Ğ' | 'ğ' => out.push(if ch.is_uppercase() { 'G' } else { 'g' }),
            'Ü' | 'ü' => out.push(if ch.is_uppercase() { 'U' } else { 'u' }),
            'Ö' | 'ö' => out.push(if ch.is_uppercase() { 'O' } else { 'o' }),
            'Ç' | 'ç' => out.push(if ch.is_uppercase() { 'C' } else { 'c' }),
            'É' | 'È' | 'Ê' | 'Ë' => out.push('E'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'Á' | 'À' | 'Â' | 'Ä' => out.push('A'),
            'á' | 'à' | 'â' | 'ä' => out.push('a'),
            other => out.push(other),
        }
    }
    out
}

fn contains_whole_word(haystack_upper: &str, needle_upper: &str) -> bool {
    if needle_upper.is_empty() {
        return false;
    }
    let bytes = haystack_upper.as_bytes();
    let mut start = 0;
    while let Some(pos) = haystack_upper[start..].find(needle_upper) {
        let abs = start + pos;
        let before_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
        let after_idx = abs + needle_upper.len();
        let after_ok = after_idx >= bytes.len() || !bytes[after_idx].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn parse_month_name(token: &str) -> Option<u32> {
    let folded = fold_turkish_and_accents(token)
        .trim_matches(|c: char| !c.is_ascii_alphabetic())
        .to_ascii_lowercase();
    match folded.as_str() {
        "jan" | "januari" | "january" | "ocak" | "oca" => Some(1),
        "feb" | "februari" | "february" | "subat" | "sub" => Some(2),
        "mar" | "maret" | "march" | "mac" | "mart" => Some(3),
        "apr" | "april" | "nisan" | "nis" => Some(4),
        "mei" | "may" | "mayis" => Some(5),
        "jun" | "juni" | "june" | "haziran" | "haz" => Some(6),
        "jul" | "juli" | "july" | "temmuz" | "tem" => Some(7),
        "agu" | "agt" | "agustus" | "aug" | "august" | "ogos" | "agustos" => Some(8),
        "sep" | "sept" | "september" | "eylul" | "eyl" => Some(9),
        "okt" | "oktober" | "oct" | "october" | "ekim" | "eki" => Some(10),
        "nov" | "november" | "kasim" | "kas" => Some(11),
        "des" | "desember" | "dis" | "disember" | "dec" | "december" | "aralik" | "ara" => Some(12),
        _ => None,
    }
}

fn normalize_year(raw: i32) -> Option<i32> {
    if (1990..=2099).contains(&raw) {
        Some(raw)
    } else if (0..=99).contains(&raw) {
        Some(2000 + raw)
    } else {
        None
    }
}

fn date_regexes() -> &'static (Regex, Regex, Regex, Regex) {
    static RES: OnceLock<(Regex, Regex, Regex, Regex)> = OnceLock::new();
    RES.get_or_init(|| {
        (
            // ISO: YYYY-MM-DD / YYYY/MM/DD / YYYY.MM.DD
            Regex::new(r"\b(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})\b").unwrap(),
            // Named: DD Mon YYYY (supports accented Turkish letters)
            Regex::new(r"(?i)\b(\d{1,2})[\s\-./]+([A-Za-z\p{L}]{3,12})\.?[\s,/\-]+(\d{2,4})\b")
                .unwrap(),
            // Named: Mon DD, YYYY
            Regex::new(
                r"(?i)\b([A-Za-z\p{L}]{3,12})\.?\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+(\d{2,4})\b",
            )
            .unwrap(),
            // Numeric: DD/MM/YYYY or MM/DD/YYYY or DD-MM-YY
            Regex::new(r"\b(\d{1,2})[-/.](\d{1,2})[-/.](\d{2,4})\b").unwrap(),
        )
    })
}

fn extract_date_from_line(line: &str) -> Option<NaiveDate> {
    let (re_iso, re_dmy_named, re_mdy_named, re_num) = date_regexes();

    if let Some(cap) = re_iso.captures(line) {
        let y: i32 = cap[1].parse().ok()?;
        let m: u32 = cap[2].parse().ok()?;
        let d: u32 = cap[3].parse().ok()?;
        if (1990..=2099).contains(&y) {
            if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                return Some(date);
            }
        }
    }

    for cap in re_dmy_named.captures_iter(line) {
        if let Some(m) = parse_month_name(&cap[2]) {
            if let (Ok(d), Ok(y_raw)) = (cap[1].parse::<u32>(), cap[3].parse::<i32>()) {
                if let Some(y) = normalize_year(y_raw) {
                    if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                        return Some(date);
                    }
                }
            }
        }
    }

    for cap in re_mdy_named.captures_iter(line) {
        if let Some(m) = parse_month_name(&cap[1]) {
            if let (Ok(d), Ok(y_raw)) = (cap[2].parse::<u32>(), cap[3].parse::<i32>()) {
                if let Some(y) = normalize_year(y_raw) {
                    if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                        return Some(date);
                    }
                }
            }
        }
    }

    for cap in re_num.captures_iter(line) {
        if let (Ok(a), Ok(b), Ok(y_raw)) = (
            cap[1].parse::<u32>(),
            cap[2].parse::<u32>(),
            cap[3].parse::<i32>(),
        ) {
            if let Some(y) = normalize_year(y_raw) {
                let (day, month) = if a <= 12 && b > 12 { (b, a) } else { (a, b) };
                if let Some(date) = NaiveDate::from_ymd_opt(y, month, day) {
                    return Some(date);
                }
            }
        }
    }

    None
}

fn extract_date(lines: &[String]) -> Option<NaiveDate> {
    const PRIORITY_KEYWORDS: &[&str] = &[
        "tanggal",
        "tgl",
        "invoice date",
        "date of issue",
        "issued",
        "billing date",
        "payment date",
        "date",
        "tarih",
        "tarikh",
        "waktu",
    ];

    let mut best: Option<(i32, NaiveDate)> = None;

    for (idx, line) in lines.iter().enumerate() {
        let lower = fold_turkish_and_accents(line).to_ascii_lowercase();
        let has_kw = PRIORITY_KEYWORDS.iter().any(|kw| lower.contains(kw));
        let is_due_only = lower.contains("due date") || lower.contains("jatuh tempo");

        if let Some(date) = extract_date_from_line(line) {
            let mut score = if has_kw { 100 } else { 30 };
            if is_due_only {
                score -= 25;
            }
            if idx < 12 {
                score += 10;
            }
            if best.map(|(s, _)| score > s).unwrap_or(true) {
                best = Some((score, date));
            }
        } else if has_kw && idx + 1 < lines.len() {
            if let Some(date) = extract_date_from_line(&lines[idx + 1]) {
                let score = if is_due_only { 65 } else { 90 };
                if best.map(|(s, _)| score > s).unwrap_or(true) {
                    best = Some((score, date));
                }
            }
        }
    }

    best.map(|(_, d)| d)
}

fn extract_vendor(
    lines: &[String],
    full_text: &str,
    custom_aliases: &[(String, String)],
) -> String {
    let folded_upper = fold_turkish_and_accents(full_text).to_ascii_uppercase();

    // 1. User-defined custom aliases take top precedence
    for (needle, canonical) in custom_aliases {
        let n = fold_turkish_and_accents(needle).trim().to_ascii_uppercase();
        if !n.is_empty() && folded_upper.contains(&n) {
            let slug = format_vendor_slug(canonical);
            if !slug.is_empty() {
                return slug;
            }
        }
    }

    // 2. Built-in aliases: scan header lines first (first 15 lines), then full text
    let header_upper = fold_turkish_and_accents(
        &lines
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .to_ascii_uppercase();

    for scope in [&header_upper, &folded_upper] {
        for alias in BUILTIN_VENDORS {
            let matched = if alias.whole_word {
                contains_whole_word(scope, alias.pattern)
            } else {
                scope.contains(alias.pattern)
            };
            if matched {
                return alias.canonical.to_string();
            }
        }
    }

    // 3. Heuristic fallback from first 12 lines
    const SKIP_TITLES: &[&str] = &[
        "INVOICE",
        "TAX INVOICE",
        "RECEIPT",
        "OFFICIAL RECEIPT",
        "PAYMENT RECEIPT",
        "SALES RECEIPT",
        "RESIT",
        "RESIT RASMI",
        "RESIT YURAN",
        "RESIT YURAN PENGAJIAN",
        "RESIT YURAN SISWA",
        "RESIT YURAN MURID",
        "RESIT YURAN BULANAN",
        "RESIT YURAN SEKOLAH",
        "RESIT YURAN MADRASAH",
        "RESIT YURAN TAHFIZ",
        "RESIT YURAN ASRAMA",
        "STRUK",
        "STRUK PEMBAYARAN",
        "STRUK BELANJA",
        "NOTA",
        "NOTA PEMBAYARAN",
        "KWITANSI",
        "KUITANSI",
        "KWITANSI PEMBAYARAN",
        "KWITANSI PEMBAYARAN SPP",
        "KWITANSI SPP",
        "FAKTUR",
        "FAKTUR PAJAK",
        "TAGIHAN",
        "TAGIHAN SPP",
        "BUKTI PEMBAYARAN",
        "BUKTI PEMBAYARAN SPP",
        "BUKTI TRANSAKSI",
        "MAKBUZ",
        "TAHSILAT MAKBUZU",
        "AIDAT MAKBUZU",
        "TALEBE AIDAT MAKBUZU",
        "OGRENCI AIDAT MAKBUZU",
        "TUITION FEE RECEIPT",
        "SCHOOL FEE RECEIPT",
        "STUDENT FEE RECEIPT",
        "E-ARSIV FATURA",
        "E-FATURA",
        "FATURA",
        "FIS",
        "BILL",
        "STATEMENT",
        "RINGKASAN",
        "TERIMA KASIH",
        "THANK YOU",
        "WELCOME",
    ];

    const SKIP_CONTAINS: &[&str] = &[
        "JL.",
        "JL ",
        "JALAN ",
        "TELP",
        "TEL:",
        "PHONE",
        "FAX",
        "NPWP",
        "WWW.",
        "HTTP",
        "EMAIL",
        "@",
        "NO. INVOICE",
        "INVOICE NO",
        "TANGGAL",
        "DATE:",
        "TARIH",
        "KASIR",
        "CASHIER",
        "MERCHANT ID",
        "TERMINAL",
        "BILL TO",
        "KEPADA",
        "PELANGGAN",
        "CUSTOMER",
        "ALAMAT",
        "ADDRESS",
        "NAMA SISWA",
        "NAMA MURID",
        "NAMA PELAJAR",
        "NAMA SANTRI",
        "NAMA ANAK",
        "STUDENT NAME",
        "TALEBE ADI",
        "OGRENCI ADI",
        "DITERIMA DARI",
        "TERIMA DARI",
        "RECEIVED FROM",
    ];

    for line in lines.iter().take(12) {
        let trimmed = line.trim();
        if trimmed.len() < 2 {
            continue;
        }
        let upper = fold_turkish_and_accents(trimmed).to_ascii_uppercase();

        if SKIP_TITLES.iter().any(|t| upper == *t) {
            continue;
        }
        if SKIP_CONTAINS.iter().any(|c| upper.contains(c)) {
            continue;
        }

        // Skip lines that are mostly digits / dates / punctuation
        let alpha_count = upper.chars().filter(|c| c.is_ascii_alphabetic()).count();
        let digit_count = upper.chars().filter(|c| c.is_ascii_digit()).count();
        if alpha_count < 2 || digit_count > alpha_count {
            continue;
        }

        let slug = format_vendor_slug(trimmed);
        if slug.len() >= 2 {
            return slug;
        }
    }

    String::new()
}

pub fn format_vendor_slug(raw: &str) -> String {
    let folded = fold_turkish_and_accents(raw);
    let cleaned = folded
        .replace(['(', ')', '[', ']', '{', '}', ',', ';', ':'], " ")
        .replace('&', " ");

    const DROP_WORDS: &[&str] = &[
        "PT", "CV", "UD", "TBK", "PERSERO", "SDN", "BHD", "BERHAD", "LTD", "LIMITED", "INC", "LLC",
        "CORP", "CO", "GMBH", "AS", "TIC", "SAN", "STI", "THE",
    ];

    let mut out = String::new();
    for token in cleaned.split_whitespace() {
        let alnum: String = token
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if alnum.is_empty() {
            continue;
        }
        let upper = alnum.to_ascii_uppercase();
        if DROP_WORDS.contains(&upper.as_str()) {
            continue;
        }
        // Preserve short all-caps acronyms (PLN, BCA, TNB, KFC, A101)
        // or already intentionally mixed-case brand names (IndiHome, KopiNusantara)
        let has_upper = alnum.chars().any(|c| c.is_ascii_uppercase());
        let has_lower = alnum.chars().any(|c| c.is_ascii_lowercase());
        if (has_upper && has_lower)
            || (alnum.len() <= 4
                && alnum
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && has_upper)
        {
            out.push_str(&alnum);
        } else {
            let mut chars = alnum.chars();
            if let Some(first) = chars.next() {
                out.push(first.to_ascii_uppercase());
                for rest in chars {
                    out.push(rest.to_ascii_lowercase());
                }
            }
        }
        if out.len() >= 28 {
            break;
        }
    }

    if out.len() > 28 {
        out.truncate(28);
    }
    out
}

pub fn format_person_slug(raw: &str) -> String {
    let folded = fold_turkish_and_accents(raw);
    let cleaned = folded
        .replace(['(', ')', '[', ']', '{', '}', ',', ';', ':', '.'], " ")
        .replace('&', " ");

    let mut out = String::new();
    for token in cleaned.split_whitespace() {
        let alnum: String = token
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if alnum.is_empty() {
            continue;
        }
        let mut chars = alnum.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            for rest in chars {
                out.push(rest.to_ascii_lowercase());
            }
        }
        if out.len() >= 28 {
            break;
        }
    }

    if out.len() > 28 {
        out.truncate(28);
    }
    out
}

fn detect_currency_in_text(text: &str) -> String {
    let upper = fold_turkish_and_accents(text).to_ascii_uppercase();
    if text.contains("Rp")
        || text.contains("RP")
        || contains_whole_word(&upper, "RP")
        || contains_whole_word(&upper, "IDR")
    {
        return "Rp".to_string();
    }
    if contains_whole_word(&upper, "RM") || contains_whole_word(&upper, "MYR") {
        return "RM".to_string();
    }
    if text.contains('₺') || contains_whole_word(&upper, "TL") || contains_whole_word(&upper, "TRY")
    {
        return "TL".to_string();
    }
    if text.contains("S$") || contains_whole_word(&upper, "SGD") {
        return "SGD".to_string();
    }
    if text.contains('€') || contains_whole_word(&upper, "EUR") {
        return "EUR".to_string();
    }
    if text.contains('£') || contains_whole_word(&upper, "GBP") {
        return "GBP".to_string();
    }
    if text.contains('$') || contains_whole_word(&upper, "USD") {
        return "USD".to_string();
    }
    String::new()
}

fn amount_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:(?P<pre>Rp\.?|IDR|RM|MYR|USD|EUR|GBP|SGD|TRY|TL|S\$|\$|€|£|₺)\s*)?(?P<num>\d{1,3}(?:[.,]\d{3})*(?:[.,]\d{1,2})?|\d+(?:[.,]\d{1,2})?)(?:,-|\.-)?(?:\s*(?P<post>Rp|IDR|RM|MYR|USD|EUR|GBP|SGD|TRY|TL|₺|€))?",
        )
        .unwrap()
    })
}

fn normalize_currency_token(raw: &str) -> String {
    let t = raw.trim().trim_end_matches('.');
    match t.to_ascii_uppercase().as_str() {
        "RP" | "IDR" => "Rp".to_string(),
        "RM" | "MYR" => "RM".to_string(),
        "TL" | "TRY" | "₺" => "TL".to_string(),
        "S$" | "SGD" => "SGD".to_string(),
        "$" | "USD" => "USD".to_string(),
        "€" | "EUR" => "EUR".to_string(),
        "£" | "GBP" => "GBP".to_string(),
        _ => String::new(),
    }
}

pub fn parse_localized_number(raw: &str, currency: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let dot_count = s.matches('.').count();
    let comma_count = s.matches(',').count();

    let normalized = if dot_count > 0 && comma_count > 0 {
        let last_dot = s.rfind('.').unwrap();
        let last_comma = s.rfind(',').unwrap();
        if last_comma > last_dot {
            // 1.250.000,50 -> 1250000.50
            s.replace('.', "").replace(',', ".")
        } else {
            // 1,250,000.50 -> 1250000.50
            s.replace(',', "")
        }
    } else if dot_count > 1 {
        // 1.250.000 -> 1250000
        s.replace('.', "")
    } else if comma_count > 1 {
        // 1,250,000 -> 1250000
        s.replace(',', "")
    } else if dot_count == 1 {
        let frac_len = s.len() - s.rfind('.').unwrap() - 1;
        if frac_len == 3 {
            // 125.000 -> 125000
            s.replace('.', "")
        } else {
            s.to_string()
        }
    } else if comma_count == 1 {
        let frac_len = s.len() - s.rfind(',').unwrap() - 1;
        if frac_len == 3 && currency != "TL" && currency != "EUR" {
            // 125,000 -> 125000
            s.replace(',', "")
        } else if frac_len == 3 {
            // e.g. 1,250 in TL/EUR also has 3 trailing digits -> thousands separator
            s.replace(',', "")
        } else {
            // 450,75 -> 450.75
            s.replace(',', ".")
        }
    } else {
        s.to_string()
    };

    let val: f64 = normalized.parse().ok()?;
    if !val.is_finite() || val <= 0.0 || val > 10_000_000_000.0 {
        return None;
    }
    Some(val)
}

pub fn format_amount_token(value: f64, currency: &str) -> String {
    let rounded_cents = (value * 100.0).round() as i64;
    let whole = rounded_cents / 100;
    let cents = (rounded_cents % 100).abs();

    if currency == "Rp" {
        if cents == 0 {
            format!("Rp{whole}")
        } else {
            format!("Rp{whole}.{cents:02}")
        }
    } else if cents == 0 {
        format!("{currency}{whole}")
    } else {
        format!("{currency}{whole}.{cents:02}")
    }
}

pub fn parse_currency_and_value(amount_token: &str) -> Option<(String, f64)> {
    let trimmed = amount_token.trim();
    if trimmed.is_empty() {
        return None;
    }

    let cleaned = trimmed.trim_end_matches(",-").trim_end_matches(".-").trim();

    let known_prefixes: &[(&str, &str)] = &[
        ("IDR", "Rp"),
        ("RP.", "Rp"),
        ("RP", "Rp"),
        ("MYR", "RM"),
        ("RM", "RM"),
        ("TRY", "TL"),
        ("TL", "TL"),
        ("₺", "TL"),
        ("SGD", "SGD"),
        ("S$", "SGD"),
        ("USD", "USD"),
        ("$", "USD"),
        ("EUR", "EUR"),
        ("€", "EUR"),
        ("GBP", "GBP"),
        ("£", "GBP"),
    ];

    let upper = cleaned.to_ascii_uppercase();
    let mut currency = String::new();
    let mut num_part = cleaned;

    for &(prefix, norm) in known_prefixes {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            currency = norm.to_string();
            num_part = rest.trim();
            break;
        }
        if upper.starts_with(prefix) && cleaned.is_char_boundary(prefix.len()) {
            currency = norm.to_string();
            num_part = cleaned[prefix.len()..].trim();
            break;
        }
    }

    if currency.is_empty() {
        let upper_num = num_part.to_ascii_uppercase();
        for &(suffix, norm) in known_prefixes {
            if let Some(rest) = num_part.strip_suffix(suffix) {
                currency = norm.to_string();
                num_part = rest.trim();
                break;
            }
            if upper_num.ends_with(suffix) && num_part.len() > suffix.len() {
                let cut = num_part.len() - suffix.len();
                if num_part.is_char_boundary(cut) {
                    currency = norm.to_string();
                    num_part = num_part[..cut].trim();
                    break;
                }
            }
        }
    }

    let num_clean: String = num_part
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .collect();
    let val = parse_localized_number(&num_clean, &currency)?;
    Some((currency, val))
}

pub fn parse_amount_value(amount_token: &str) -> Option<f64> {
    parse_currency_and_value(amount_token).map(|(_, v)| v)
}

fn format_thousands(whole: i64, sep: char) -> String {
    let neg = whole < 0;
    let digits = whole.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

pub fn format_currency_total(currency: &str, total: f64) -> String {
    let rounded_cents = (total * 100.0).round() as i64;
    let whole = rounded_cents / 100;
    let cents = (rounded_cents % 100).abs();

    let (thousands_sep, decimal_sep) = match currency {
        "Rp" | "TL" | "EUR" => ('.', ','),
        _ => (',', '.'),
    };

    let whole_str = format_thousands(whole, thousands_sep);
    let num_str = if cents == 0 {
        whole_str
    } else {
        format!("{whole_str}{decimal_sep}{cents:02}")
    };

    if currency.trim().is_empty() || currency == "-" {
        num_str
    } else {
        format!("{} {num_str}", currency.trim())
    }
}

struct AmountCandidate {
    score: i32,
    line_idx: usize,
    value: f64,
    currency: String,
    has_explicit_currency: bool,
}

fn score_amount_line(line_lower: &str) -> (i32, bool) {
    const STRONG_POSITIVE: &[&str] = &[
        "grand total",
        "total bayar",
        "total pembayaran",
        "total tagihan",
        "jumlah bayar",
        "jumlah tagihan",
        "total belanja",
        "harus dibayar",
        "amount due",
        "total due",
        "balance due",
        "jumlah perlu dibayar",
        "genel toplam",
        "odenecek tutar",
        "toplam tutar",
        "net total",
        "total amount",
        "total paid",
        "amount paid",
        "total harga",
    ];

    const MEDIUM_POSITIVE: &[&str] = &[
        "total", "jumlah", "toplam", "dibayar", "tagihan", "nett", "netto", "bayar",
    ];

    const STRONG_NEGATIVE: &[&str] = &[
        "tunai",
        "cash",
        "kembali",
        "kembalian",
        "change",
        "subtotal",
        "sub total",
        "sub-total",
        "diskon",
        "discount",
        "potongan",
        "hemat",
        "voucher",
        "biaya admin",
        "biaya layanan",
        "ongkir",
        "shipping",
        "npwp",
        "nik",
        "id pelanggan",
        "id pel",
        "no. meter",
        "no meter",
        "telp",
        "phone",
        "tanggal",
        "tgl",
        "invoice no",
        "no. invoice",
        "no. struk",
        "no. nota",
        "no. resit",
        "fatura no",
        "qty",
        "harga satuan",
        "unit price",
        "rekening",
        "virtual account",
        "poin",
        "point",
    ];

    const TAX_WORDS: &[&str] = &["ppn", "pajak", "tax", "vat", "kdv", "gst", "sst"];

    let mut score = 0;
    let is_strong_pos = STRONG_POSITIVE.iter().any(|k| line_lower.contains(k));
    if is_strong_pos {
        score += 120;
    } else if MEDIUM_POSITIVE
        .iter()
        .any(|k| contains_whole_word(&line_lower.to_ascii_uppercase(), &k.to_ascii_uppercase()))
    {
        score += 65;
    }

    // Check subtotal before generic positive
    if line_lower.contains("subtotal")
        || line_lower.contains("sub total")
        || line_lower.contains("sub-total")
    {
        return (-120, false);
    }

    for neg in STRONG_NEGATIVE {
        if line_lower.contains(neg)
            && (!is_strong_pos
                || matches!(*neg, "tunai" | "cash" | "kembali" | "kembalian" | "change"))
        {
            score -= 140;
        }
    }

    if !is_strong_pos {
        for tax in TAX_WORDS {
            if contains_whole_word(&line_lower.to_ascii_uppercase(), &tax.to_ascii_uppercase()) {
                score -= 110;
            }
        }
    }

    (score, is_strong_pos)
}

fn extract_total_amount(lines: &[String], full_text: &str) -> (String, String) {
    let doc_currency = detect_currency_in_text(full_text);
    let re = amount_regex();

    let mut candidates: Vec<AmountCandidate> = Vec::new();
    let mut carry_boost: i32 = 0;

    for (idx, line) in lines.iter().enumerate() {
        let lower = fold_turkish_and_accents(line).to_ascii_lowercase();
        let (mut line_score, is_strong) = score_amount_line(&lower);

        // Skip lines that look purely like a date or phone line unless strong total
        let has_date_like = extract_date_from_line(line).is_some() && !is_strong && line_score <= 0;
        if has_date_like {
            carry_boost = 0;
            continue;
        }

        let mut line_candidates = Vec::new();
        for cap in re.captures_iter(line) {
            let full_m = cap.get(0).unwrap();
            let num_m = cap.name("num").unwrap();
            let num_str = num_m.as_str();

            // Skip percentages (immediately followed by '%')
            if line[full_m.end()..].trim_start().starts_with('%') {
                continue;
            }
            // Skip dates like 2026-11-27 or 27/11/2026
            let before_ch = line[..num_m.start()].chars().next_back();
            let after_ch = line[num_m.end()..].chars().next();
            if matches!(before_ch, Some('/' | '-' | ':'))
                || matches!(after_ch, Some('/' | '-' | ':'))
            {
                continue;
            }
            // Skip if embedded in an alphanumeric ID like INV2026001
            if before_ch.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                && cap.name("pre").is_none()
            {
                continue;
            }
            if after_ch.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                && cap.name("post").is_none()
            {
                continue;
            }

            let explicit_cur = cap
                .name("pre")
                .or_else(|| cap.name("post"))
                .map(|m| normalize_currency_token(m.as_str()))
                .unwrap_or_default();
            let has_explicit_currency = !explicit_cur.is_empty();
            let cur = if has_explicit_currency {
                explicit_cur
            } else {
                doc_currency.clone()
            };

            let has_sep = num_str.contains('.') || num_str.contains(',');
            if !has_explicit_currency && !has_sep {
                // Avoid bare 4-digit years or long plain numbers without separators
                if let Ok(int_v) = num_str.parse::<u64>() {
                    if (1990..=2035).contains(&int_v) || num_str.len() > 8 {
                        continue;
                    }
                    if line_score <= 0 && carry_boost <= 0 && int_v < 100 {
                        continue;
                    }
                }
            }

            if let Some(val) = parse_localized_number(num_str, &cur) {
                line_candidates.push((val, cur, has_explicit_currency));
            }
        }

        if line_candidates.is_empty() {
            // A pure label line like "GRAND TOTAL" or "TOTAL BAYAR" carries boost to next line
            carry_boost = if line_score >= 60 { 85 } else { 0 };
            continue;
        }

        if carry_boost > 0 && line_score >= 0 {
            line_score += carry_boost;
        }
        carry_boost = 0;

        // On a receipt line, the rightmost number is almost always the line total (left is qty/unit price)
        if let Some((val, cur, has_explicit)) = line_candidates.pop() {
            let mut final_score = line_score;
            if has_explicit {
                final_score += 25;
            }
            if idx * 2 >= lines.len() {
                final_score += 8;
            }
            candidates.push(AmountCandidate {
                score: final_score,
                line_idx: idx,
                value: val,
                currency: cur,
                has_explicit_currency: has_explicit,
            });
        }
    }

    // Filter out heavily penalized candidates if any positive/neutral exist
    let pool: Vec<&AmountCandidate> = {
        let non_neg: Vec<&AmountCandidate> = candidates.iter().filter(|c| c.score >= 0).collect();
        if non_neg.is_empty() {
            return (String::new(), doc_currency);
        }
        non_neg
    };

    let best = pool
        .into_iter()
        .max_by(|a, b| {
            // Group scores within 15 points when both are strong total lines, preferring bottom-most
            if a.score >= 80 && b.score >= 80 && (a.score - b.score).abs() <= 20 {
                a.line_idx
                    .cmp(&b.line_idx)
                    .then_with(|| a.score.cmp(&b.score))
            } else {
                a.score
                    .cmp(&b.score)
                    .then_with(|| a.has_explicit_currency.cmp(&b.has_explicit_currency))
                    .then_with(|| a.value.total_cmp(&b.value))
                    .then_with(|| a.line_idx.cmp(&b.line_idx))
            }
        })
        .unwrap();

    let formatted = format_amount_token(best.value, &best.currency);
    (formatted, best.currency.clone())
}

fn invoice_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:no\.?\s*(?:invoice|nota|struk|resit|faktur|ref|transaksi|bon)|invoice\s*(?:no\.?|number|#)|inv\.?\s*(?:no\.?|#)|receipt\s*(?:no\.?|#)|fatura\s*no\.?|order\s*(?:id|no\.?)|ref(?:erence)?\s*(?:no\.?|#))\s*[:#\-]?\s*([A-Za-z0-9][A-Za-z0-9\-/]{2,26})",
        )
        .unwrap()
    })
}

fn extract_invoice(lines: &[String]) -> String {
    let re = invoice_regex();
    for line in lines {
        if let Some(cap) = re.captures(line) {
            let raw = cap[1].trim();
            let clean: String = raw
                .chars()
                .map(|c| if c == '/' { '-' } else { c })
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(24)
                .collect();
            let clean = clean.trim_matches('-').to_string();
            if clean.len() >= 3 && clean.chars().any(|c| c.is_ascii_digit()) {
                return clean;
            }
        }
    }
    String::new()
}

pub fn detect_student_fee(vendor: &str, text: &str) -> bool {
    let combined = format!(
        "{} {}",
        fold_turkish_and_accents(vendor),
        fold_turkish_and_accents(text)
    )
    .to_ascii_lowercase();
    let combined_upper = combined.to_ascii_uppercase();

    const DIRECT_INDICATORS: &[&str] = &[
        "yuran",
        "pembayaran spp",
        "tagihan spp",
        "iuran spp",
        "uang sekolah",
        "uang pangkal",
        "syahriah",
        "infaq pendidikan",
        "wali murid",
        "talebe aidat",
        "talebe ucreti",
        "ogrenci aidat",
        "ogrenci ucreti",
        "tuition fee",
        "school fee",
        "student fee",
    ];

    if DIRECT_INDICATORS.iter().any(|kw| combined.contains(kw)) {
        return true;
    }

    let has_spp_or_talebe = contains_whole_word(&combined_upper, "SPP")
        || contains_whole_word(&combined_upper, "TALEBE");
    if has_spp_or_talebe {
        const CONTEXT_WORDS: &[&str] = &[
            "makbuz",
            "resit",
            "kwitansi",
            "kuitansi",
            "bukti pembayaran",
            "bukti bayar",
            "tahsilat",
            "bulan",
            "pembayaran",
            "tagihan",
            "receipt",
            "invoice",
            "total",
            "jumlah",
            "aidat",
            "ucret",
        ];
        if CONTEXT_WORDS.iter().any(|ctx| combined.contains(ctx)) {
            return true;
        }
    }

    false
}

fn clean_student_name_value(raw: &str) -> String {
    let mut s = raw
        .trim()
        .trim_start_matches([':', '-', ' '])
        .trim()
        .to_string();

    // Strip inline trailing metadata separated by pipe or secondary field labels
    if let Some(pos) = s.find('|') {
        s.truncate(pos);
    }
    let lower_folded = fold_turkish_and_accents(&s).to_ascii_lowercase();
    for stop in [
        " kelas:",
        " kelas :",
        " class:",
        " class :",
        " tingkatan:",
        " nis:",
        " nisn:",
        " no.",
        " tanggal:",
        " tarikh:",
        " tarih:",
        " jumlah:",
        " total:",
    ] {
        if let Some(pos) = lower_folded.find(stop) {
            if pos > 0 {
                // Map char count safely via folded index (ASCII-safe boundary)
                let cut_chars = lower_folded[..pos].chars().count();
                s = s.chars().take(cut_chars).collect();
                break;
            }
        }
    }

    let collapsed = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches([':', '-', '.', ',', ' '])
        .to_string();

    let alpha_count = collapsed.chars().filter(|c| c.is_alphabetic()).count();
    let digit_count = collapsed.chars().filter(|c| c.is_ascii_digit()).count();
    if alpha_count < 2 || digit_count > alpha_count {
        return String::new();
    }

    collapsed.chars().take(60).collect()
}

fn split_label_and_value(line: &str) -> Option<(&str, &str)> {
    if let Some(idx) = line.find(':') {
        return Some((&line[..idx], &line[idx + 1..]));
    }
    if let Some(idx) = line.find(" - ") {
        return Some((&line[..idx], &line[idx + 3..]));
    }
    None
}

pub fn extract_student_name(lines: &[String], is_student_fee: bool) -> String {
    const EXPLICIT_LABELS: &[&str] = &[
        "nama siswa",
        "nama murid",
        "nama pelajar",
        "nama santri",
        "nama anak",
        "student name",
        "student",
        "talebe adi",
        "talebe adi soyadi",
        "talebe",
        "ogrenci adi",
        "ogrenci adi soyadi",
        "ogrenci",
        "murid",
        "siswa",
        "pelajar",
        "santri",
    ];

    const FALLBACK_LABELS: &[&str] = &[
        "diterima dari",
        "terima dari",
        "telah terima dari",
        "received from",
        "nama",
    ];

    for (idx, line) in lines.iter().enumerate() {
        if let Some((label_raw, val_raw)) = split_label_and_value(line) {
            let label = fold_turkish_and_accents(label_raw)
                .trim()
                .trim_matches(['.', '-', ' '])
                .to_ascii_lowercase();
            let normalized_label = label.split_whitespace().collect::<Vec<_>>().join(" ");

            if EXPLICIT_LABELS.contains(&normalized_label.as_str()) {
                let cleaned = clean_student_name_value(val_raw);
                if !cleaned.is_empty() {
                    return cleaned;
                }
                if idx + 1 < lines.len() && !lines[idx + 1].contains(':') {
                    let next_cleaned = clean_student_name_value(&lines[idx + 1]);
                    if !next_cleaned.is_empty() {
                        return next_cleaned;
                    }
                }
            }
        }
    }

    if is_student_fee {
        for (idx, line) in lines.iter().enumerate() {
            if let Some((label_raw, val_raw)) = split_label_and_value(line) {
                let label = fold_turkish_and_accents(label_raw)
                    .trim()
                    .trim_matches(['.', '-', ' '])
                    .to_ascii_lowercase();
                let normalized_label = label.split_whitespace().collect::<Vec<_>>().join(" ");

                if FALLBACK_LABELS.contains(&normalized_label.as_str()) {
                    let cleaned = clean_student_name_value(val_raw);
                    if !cleaned.is_empty() {
                        return cleaned;
                    }
                    if idx + 1 < lines.len() && !lines[idx + 1].contains(':') {
                        let next_cleaned = clean_student_name_value(&lines[idx + 1]);
                        if !next_cleaned.is_empty() {
                            return next_cleaned;
                        }
                    }
                }
            }
        }
    }

    String::new()
}

pub fn apply_guardian_mappings(
    parsed: &mut ParsedReceipt,
    raw_text: &str,
    mappings: &[GuardianMapping],
) -> Option<GuardianMapping> {
    if mappings.is_empty() {
        return None;
    }
    let raw_folded = fold_turkish_and_accents(raw_text).to_ascii_lowercase();
    let vendor_folded = fold_turkish_and_accents(&parsed.vendor).to_ascii_lowercase();

    for mapping in mappings {
        let kw = fold_turkish_and_accents(&mapping.sender_keyword)
            .trim()
            .to_ascii_lowercase();
        if kw.chars().count() < 3 {
            continue;
        }
        if raw_folded.contains(&kw) || vendor_folded.contains(&kw) {
            parsed.is_student_fee = true;
            parsed.category = "Yuran Siswa".to_string();
            if parsed.student_name.trim().is_empty() && !mapping.student_name.trim().is_empty() {
                parsed.student_name = mapping.student_name.trim().to_string();
            }
            return Some(mapping.clone());
        }
    }
    None
}

pub fn match_teacher_index_with_guardians(
    teachers: &[TeacherContact],
    parsed: &ParsedReceipt,
    raw_text: &str,
    guardians: &[GuardianMapping],
) -> Option<usize> {
    if teachers.is_empty() {
        return None;
    }

    let mut augmented_text = raw_text.to_string();
    let raw_folded = fold_turkish_and_accents(raw_text).to_ascii_lowercase();
    let vendor_folded = fold_turkish_and_accents(&parsed.vendor).to_ascii_lowercase();
    let student_folded = fold_turkish_and_accents(&parsed.student_name).to_ascii_lowercase();

    for mapping in guardians {
        let kw = fold_turkish_and_accents(&mapping.sender_keyword)
            .trim()
            .to_ascii_lowercase();
        let stu = fold_turkish_and_accents(&mapping.student_name)
            .trim()
            .to_ascii_lowercase();
        let matched_sender =
            kw.chars().count() >= 3 && (raw_folded.contains(&kw) || vendor_folded.contains(&kw));
        let matched_student =
            !stu.is_empty() && !student_folded.is_empty() && student_folded.contains(&stu);
        if (matched_sender || matched_student) && !mapping.class_or_note.trim().is_empty() {
            augmented_text.push('\n');
            augmented_text.push_str(mapping.class_or_note.trim());
        }
    }

    match_teacher_index(teachers, parsed, &augmented_text)
}

pub fn match_teacher_index(
    teachers: &[TeacherContact],
    parsed: &ParsedReceipt,
    raw_text: &str,
) -> Option<usize> {
    if teachers.is_empty() {
        return None;
    }

    let student_folded = fold_turkish_and_accents(&parsed.student_name).to_ascii_lowercase();
    let raw_folded = fold_turkish_and_accents(raw_text).to_ascii_lowercase();
    let raw_upper = raw_folded.to_ascii_uppercase();

    const HONORIFICS: &[&str] = &[
        "ustaz", "ustadz", "ustazah", "ustadzah", "guru", "cikgu", "bapak", "ibu", "pak", "bu",
        "hoca", "hocam", "wali", "kelas",
    ];

    let mut best: Option<(usize, usize)> = None;

    for (idx, teacher) in teachers.iter().enumerate() {
        let mut score = 0usize;

        for raw_kw in teacher.student_keywords.split([',', ';', '\n']) {
            let kw = fold_turkish_and_accents(raw_kw).trim().to_ascii_lowercase();
            if kw.len() < 2 {
                continue;
            }
            if !student_folded.is_empty() && student_folded.contains(&kw) {
                score += 100 + kw.len();
            } else if raw_folded.contains(&kw) {
                score += 50 + kw.len();
            }
        }

        let name_folded = fold_turkish_and_accents(&teacher.name)
            .trim()
            .to_ascii_lowercase();
        if name_folded.len() >= 3 && raw_folded.contains(&name_folded) {
            score += 40 + name_folded.len();
        } else {
            for part in name_folded.split_whitespace() {
                if part.len() >= 4
                    && !HONORIFICS.contains(&part)
                    && contains_whole_word(&raw_upper, &part.to_ascii_uppercase())
                {
                    score += 25;
                }
            }
        }

        if score > 0 && best.map(|(best_s, _)| score > best_s).unwrap_or(true) {
            best = Some((score, idx));
        }
    }

    if let Some((_, idx)) = best {
        return Some(idx);
    }

    if teachers.len() == 1 {
        Some(0)
    } else {
        None
    }
}

pub fn classify_category(vendor: &str, text: &str) -> String {
    if detect_student_fee(vendor, text) {
        return "Yuran Siswa".to_string();
    }

    let combined = format!(
        "{} {}",
        fold_turkish_and_accents(vendor),
        fold_turkish_and_accents(text)
    )
    .to_ascii_lowercase();

    let checks: &[(&str, &[&str])] = &[
        (
            "Listrik",
            &[
                "pln",
                "tenaga nasional",
                "tnb",
                "listrik",
                "token listrik",
                "kwh",
                "electricity",
            ],
        ),
        (
            "Internet",
            &[
                "indihome",
                "telkomsel",
                "biznet",
                "unifi",
                "turktelekom",
                "turkcell",
                "xlaxiata",
                "indosat",
                "broadband",
                "internet",
                "fiber",
                "wifi",
                "kuota",
            ],
        ),
        ("Air", &["pdam", "pam jaya", "air bersih", "water bill"]),
        (
            "BBM",
            &[
                "pertamina",
                "petronas",
                "shell",
                "spbu",
                "pertalite",
                "pertamax",
                "solar",
                "bbm",
                "petrol",
                "fuel",
            ],
        ),
        (
            "Belanja",
            &[
                "alfamart",
                "alfamidi",
                "indomaret",
                "tokopedia",
                "shopee",
                "lazada",
                "blibli",
                "bukalapak",
                "bim",
                "migros",
                "a101",
                "sok",
                "supermarket",
                "minimarket",
                "hypermart",
                "grocery",
                "belanja",
            ],
        ),
        (
            "Makan",
            &[
                "starbucks",
                "mcdonald",
                "kfc",
                "coffee",
                "kopi",
                "cafe",
                "resto",
                "restaurant",
                "warung",
                "bakery",
                "gofood",
                "grabfood",
            ],
        ),
        (
            "Transport",
            &[
                "gojek",
                "grab",
                "taxi",
                "taksi",
                "kereta",
                "garuda",
                "airasia",
                "parkir",
                "e-toll",
                "transport",
            ],
        ),
        (
            "Kesehatan",
            &[
                "apotek",
                "kimia farma",
                "guardian",
                "klinik",
                "rumah sakit",
                "hospital",
                "bpjs",
                "farmasi",
            ],
        ),
        (
            "Bank",
            &[
                "bca", "mandiri", "bri", "bni", "stripe", "transfer", "atm", "bank",
            ],
        ),
    ];

    for (cat, keywords) in checks {
        for kw in *keywords {
            if kw.len() <= 3 {
                if contains_whole_word(&combined.to_ascii_uppercase(), &kw.to_ascii_uppercase()) {
                    return (*cat).to_string();
                }
            } else if combined.contains(kw) {
                return (*cat).to_string();
            }
        }
    }

    "Lainnya".to_string()
}
