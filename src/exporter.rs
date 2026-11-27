use crate::parser::{parse_currency_and_value, ParsedReceipt};
use crc32fast::Hasher as Crc32Hasher;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const AUTO_RECAP_XLSX_NAME: &str = "Rekap_ResitRapih.xlsx";
pub const AUTO_RECAP_CSV_NAME: &str = "Rekap_ResitRapih.csv";

#[derive(Debug, Clone, PartialEq)]
pub struct RekapRow {
    pub date: String,
    pub category: String,
    pub vendor: String,
    pub student_name: String,
    pub invoice: String,
    pub currency: String,
    pub amount_value: Option<f64>,
    pub status: String,
    pub wa_recipient: String,
    pub filename: String,
    pub file_path: String,
}

impl RekapRow {
    pub fn from_receipt(
        parsed: &ParsedReceipt,
        status: &str,
        wa_recipient: Option<&str>,
        filename: &str,
        file_path: &Path,
    ) -> Self {
        let (parsed_cur, amount_value) = match parse_currency_and_value(&parsed.amount) {
            Some((cur, val)) => (cur, Some(val)),
            None => (parsed.currency.clone(), None),
        };
        let currency = if !parsed_cur.trim().is_empty() {
            parsed_cur.trim().to_string()
        } else if !parsed.currency.trim().is_empty() {
            parsed.currency.trim().to_string()
        } else {
            "-".to_string()
        };

        Self {
            date: or_dash(&parsed.date),
            category: if parsed.category.trim().is_empty() {
                "Lainnya".to_string()
            } else {
                parsed.category.trim().to_string()
            },
            vendor: or_dash(&parsed.vendor),
            student_name: or_dash(&parsed.student_name),
            invoice: or_dash(&parsed.invoice),
            currency,
            amount_value,
            status: status.trim().to_string(),
            wa_recipient: wa_recipient
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("-")
                .to_string(),
            filename: filename.to_string(),
            file_path: file_path.display().to_string(),
        }
    }
}

fn or_dash(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        "-".to_string()
    } else {
        t.to_string()
    }
}

pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            other => out.push(other),
        }
    }
    out
}

fn format_excel_number(val: f64) -> String {
    let rounded_cents = (val * 100.0).round() as i64;
    let whole = rounded_cents / 100;
    let cents = (rounded_cents % 100).abs();
    if cents == 0 {
        format!("{whole}")
    } else {
        format!("{whole}.{cents:02}")
    }
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub fn export_rekap_csv(path: &Path, rows: &[RekapRow]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder ekspor CSV: {e}"))?;
        }
    }

    let mut out = String::with_capacity(rows.len() * 140 + 256);
    out.push('\u{FEFF}');
    out.push_str("No,Tanggal,Kategori,Vendor / Instansi,Nama Siswa,No. Resit,Mata Uang,Nominal,Status,Penerima WA,Nama File,Lokasi File\r\n");

    for (idx, row) in rows.iter().enumerate() {
        let num_str = row
            .amount_value
            .map(format_excel_number)
            .unwrap_or_default();
        let cols = [
            (idx + 1).to_string(),
            row.date.clone(),
            row.category.clone(),
            row.vendor.clone(),
            row.student_name.clone(),
            row.invoice.clone(),
            row.currency.clone(),
            num_str,
            row.status.clone(),
            row.wa_recipient.clone(),
            row.filename.clone(),
            row.file_path.clone(),
        ];
        for (c_idx, col) in cols.iter().enumerate() {
            if c_idx > 0 {
                out.push(',');
            }
            out.push_str(&csv_escape(col));
        }
        out.push_str("\r\n");
    }

    fs::write(path, out.as_bytes()).map_err(|e| format!("Gagal menyimpan file CSV: {e}"))
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

pub fn load_rekap_csv(path: &Path) -> Vec<RekapRow> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let trimmed = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    let mut rows = Vec::new();

    for (line_idx, line) in trimmed.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line_idx == 0 || line.trim().is_empty() {
            continue;
        }
        let cols = parse_csv_line(line);
        if cols.len() < 12 {
            continue;
        }
        if cols[0].trim().eq_ignore_ascii_case("TOTAL") {
            continue;
        }
        let amount_value = cols[7].trim().parse::<f64>().ok().filter(|v| v.is_finite());
        rows.push(RekapRow {
            date: cols[1].clone(),
            category: cols[2].clone(),
            vendor: cols[3].clone(),
            student_name: cols[4].clone(),
            invoice: cols[5].clone(),
            currency: cols[6].clone(),
            amount_value,
            status: cols[8].clone(),
            wa_recipient: cols[9].clone(),
            filename: cols[10].clone(),
            file_path: cols[11].clone(),
        });
    }

    rows
}

fn normalize_row_path_key(file_path: &str) -> String {
    file_path.trim().replace('\\', "/").to_ascii_lowercase()
}

pub fn merge_rekap_rows(existing: Vec<RekapRow>, incoming: &[RekapRow]) -> Vec<RekapRow> {
    let mut merged = existing;
    let mut index_by_path: HashMap<String, usize> = HashMap::new();
    for (idx, row) in merged.iter().enumerate() {
        let key = normalize_row_path_key(&row.file_path);
        if !key.is_empty() {
            index_by_path.insert(key, idx);
        }
    }

    for row in incoming {
        let key = normalize_row_path_key(&row.file_path);
        if let Some(&pos) = index_by_path.get(&key) {
            merged[pos] = row.clone();
        } else {
            let pos = merged.len();
            merged.push(row.clone());
            if !key.is_empty() {
                index_by_path.insert(key, pos);
            }
        }
    }

    merged
}

pub fn update_auto_recap(
    root_dir: &Path,
    current_rows: &[RekapRow],
) -> Result<(PathBuf, PathBuf), String> {
    fs::create_dir_all(root_dir)
        .map_err(|e| format!("Gagal menyiapkan folder rekap {}: {e}", root_dir.display()))?;
    let csv_path = root_dir.join(AUTO_RECAP_CSV_NAME);
    let xlsx_path = root_dir.join(AUTO_RECAP_XLSX_NAME);

    let existing = load_rekap_csv(&csv_path);
    let merged = merge_rekap_rows(existing, current_rows);

    export_rekap_csv(&csv_path, &merged)?;
    export_rekap_xlsx(&xlsx_path, &merged)?;
    Ok((xlsx_path, csv_path))
}

pub fn export_rekap_xlsx(path: &Path, rows: &[RekapRow]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder ekspor Excel: {e}"))?;
        }
    }

    let sheet_xml = build_sheet1_xml(rows);
    let entries: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", CONTENT_TYPES_XML.as_bytes().to_vec()),
        ("_rels/.rels", ROOT_RELS_XML.as_bytes().to_vec()),
        ("xl/workbook.xml", WORKBOOK_XML.as_bytes().to_vec()),
        (
            "xl/_rels/workbook.xml.rels",
            WORKBOOK_RELS_XML.as_bytes().to_vec(),
        ),
        ("xl/styles.xml", STYLES_XML.as_bytes().to_vec()),
        ("xl/worksheets/sheet1.xml", sheet_xml.into_bytes()),
    ];

    let zip_bytes = build_zip_archive(&entries)?;
    fs::write(path, zip_bytes).map_err(|e| format!("Gagal menyimpan file Excel (.xlsx): {e}"))
}

fn col_letter(col_idx: usize) -> char {
    (b'A' + col_idx as u8) as char
}

fn write_inline_str_cell(out: &mut String, col_idx: usize, row_num: usize, style: u32, text: &str) {
    let col = col_letter(col_idx);
    let escaped = xml_escape(text);
    out.push_str(&format!(
        "<c r=\"{col}{row_num}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{escaped}</t></is></c>"
    ));
}

fn write_number_cell(out: &mut String, col_idx: usize, row_num: usize, style: u32, num_text: &str) {
    let col = col_letter(col_idx);
    out.push_str(&format!(
        "<c r=\"{col}{row_num}\" s=\"{style}\"><v>{num_text}</v></c>"
    ));
}

fn excel_formula_string_escape(raw: &str) -> String {
    raw.replace('"', "\"\"")
}

fn build_sheet1_xml(rows: &[RekapRow]) -> String {
    let mut xml = String::with_capacity(rows.len() * 720 + 2048);
    xml.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<sheetViews><sheetView tabSelected=\"1\" workbookViewId=\"0\">\
<pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/>\
</sheetView></sheetViews>\
<cols>\
<col min=\"1\" max=\"1\" width=\"6\" customWidth=\"1\"/>\
<col min=\"2\" max=\"2\" width=\"13\" customWidth=\"1\"/>\
<col min=\"3\" max=\"3\" width=\"16\" customWidth=\"1\"/>\
<col min=\"4\" max=\"4\" width=\"24\" customWidth=\"1\"/>\
<col min=\"5\" max=\"5\" width=\"22\" customWidth=\"1\"/>\
<col min=\"6\" max=\"6\" width=\"18\" customWidth=\"1\"/>\
<col min=\"7\" max=\"7\" width=\"11\" customWidth=\"1\"/>\
<col min=\"8\" max=\"8\" width=\"16\" customWidth=\"1\"/>\
<col min=\"9\" max=\"9\" width=\"15\" customWidth=\"1\"/>\
<col min=\"10\" max=\"10\" width=\"20\" customWidth=\"1\"/>\
<col min=\"11\" max=\"11\" width=\"34\" customWidth=\"1\"/>\
<col min=\"12\" max=\"12\" width=\"48\" customWidth=\"1\"/>\
<col min=\"13\" max=\"13\" width=\"13\" customWidth=\"1\"/>\
</cols>\
<sheetData>",
    );

    let headers = [
        "No",
        "Tanggal",
        "Kategori",
        "Vendor / Instansi",
        "Nama Siswa",
        "No. Resit",
        "Mata Uang",
        "Nominal",
        "Status",
        "Penerima WA",
        "Nama File",
        "Lokasi File",
        "Buka File",
    ];
    xml.push_str("<row r=\"1\" ht=\"24\" customHeight=\"1\">");
    for (col_idx, header) in headers.iter().enumerate() {
        write_inline_str_cell(&mut xml, col_idx, 1, 1, header);
    }
    xml.push_str("</row>");

    let mut currency_totals: BTreeMap<String, f64> = BTreeMap::new();

    for (idx, row) in rows.iter().enumerate() {
        let r = idx + 2;
        xml.push_str(&format!("<row r=\"{r}\">"));
        write_number_cell(&mut xml, 0, r, 0, &(idx + 1).to_string());
        write_inline_str_cell(&mut xml, 1, r, 0, &row.date);
        write_inline_str_cell(&mut xml, 2, r, 0, &row.category);
        write_inline_str_cell(&mut xml, 3, r, 0, &row.vendor);
        write_inline_str_cell(&mut xml, 4, r, 0, &row.student_name);
        write_inline_str_cell(&mut xml, 5, r, 0, &row.invoice);
        write_inline_str_cell(&mut xml, 6, r, 0, &row.currency);

        if let Some(val) = row.amount_value {
            write_number_cell(&mut xml, 7, r, 2, &format_excel_number(val));
            *currency_totals.entry(row.currency.clone()).or_insert(0.0) += val;
        } else {
            write_inline_str_cell(&mut xml, 7, r, 0, "");
        }

        write_inline_str_cell(&mut xml, 8, r, 0, &row.status);
        write_inline_str_cell(&mut xml, 9, r, 0, &row.wa_recipient);
        write_inline_str_cell(&mut xml, 10, r, 0, &row.filename);
        write_inline_str_cell(&mut xml, 11, r, 0, &row.file_path);

        if row.file_path.trim().is_empty() {
            write_inline_str_cell(&mut xml, 12, r, 0, "-");
        } else {
            let safe_target = xml_escape(&excel_formula_string_escape(&row.file_path));
            xml.push_str(&format!(
                "<c r=\"M{r}\" s=\"5\" t=\"str\"><f>HYPERLINK(&quot;{safe_target}&quot;,&quot;Buka File&quot;)</f><v>Buka File</v></c>"
            ));
        }
        xml.push_str("</row>");
    }

    // Summary row(s) at the bottom
    let last_data_row = rows.len() + 1;
    if !rows.is_empty() {
        if currency_totals.len() <= 1 {
            let sum_row = last_data_row + 1;
            let (cur_label, sum_val) = currency_totals
                .into_iter()
                .next()
                .unwrap_or_else(|| ("-".to_string(), 0.0));
            xml.push_str(&format!(
                "<row r=\"{sum_row}\" ht=\"22\" customHeight=\"1\">"
            ));
            write_inline_str_cell(&mut xml, 0, sum_row, 3, "TOTAL");
            write_inline_str_cell(&mut xml, 1, sum_row, 3, &format!("{} dokumen", rows.len()));
            for col_idx in 2..6 {
                write_inline_str_cell(&mut xml, col_idx, sum_row, 3, "");
            }
            write_inline_str_cell(&mut xml, 6, sum_row, 3, &cur_label);
            let cached = format_excel_number(sum_val);
            xml.push_str(&format!(
                "<c r=\"H{sum_row}\" s=\"4\"><f>SUM(H2:H{last_data_row})</f><v>{cached}</v></c>"
            ));
            for col_idx in 8..13 {
                write_inline_str_cell(&mut xml, col_idx, sum_row, 3, "");
            }
            xml.push_str("</row>");
        } else {
            for (offset, (cur, sum_val)) in currency_totals.into_iter().enumerate() {
                let sum_row = last_data_row + 1 + offset;
                xml.push_str(&format!(
                    "<row r=\"{sum_row}\" ht=\"22\" customHeight=\"1\">"
                ));
                write_inline_str_cell(&mut xml, 0, sum_row, 3, "TOTAL");
                write_inline_str_cell(&mut xml, 1, sum_row, 3, &format!("Total ({cur})"));
                for col_idx in 2..6 {
                    write_inline_str_cell(&mut xml, col_idx, sum_row, 3, "");
                }
                write_inline_str_cell(&mut xml, 6, sum_row, 3, &cur);
                let safe_cur = xml_escape(&excel_formula_string_escape(&cur));
                let cached = format_excel_number(sum_val);
                xml.push_str(&format!(
                    "<c r=\"H{sum_row}\" s=\"4\"><f>SUMIF(G2:G{last_data_row},&quot;{safe_cur}&quot;,H2:H{last_data_row})</f><v>{cached}</v></c>"
                ));
                for col_idx in 8..13 {
                    write_inline_str_cell(&mut xml, col_idx, sum_row, 3, "");
                }
                xml.push_str("</row>");
            }
        }
    }

    xml.push_str("</sheetData></worksheet>");
    xml
}

struct ZipCdEntry {
    name: Vec<u8>,
    crc32: u32,
    compressed_size: u32,
    uncompressed_size: u32,
    local_header_offset: u32,
}

fn build_zip_archive(files: &[(&str, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cd_entries = Vec::with_capacity(files.len());

    // Fixed DOS timestamp: 2026-11-27 12:00:00
    let dos_time: u16 = 12 << 11;
    let dos_date: u16 = ((2026 - 1980) << 9) | (11 << 5) | 27;

    for (name, data) in files {
        let mut crc_hasher = Crc32Hasher::new();
        crc_hasher.update(data);
        let crc32 = crc_hasher.finalize();

        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(data)
            .map_err(|e| format!("Gagal kompresi ZIP ({name}): {e}"))?;
        let compressed = encoder
            .finish()
            .map_err(|e| format!("Gagal menyelesaikan kompresi ZIP ({name}): {e}"))?;

        let local_header_offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        let compressed_size = compressed.len() as u32;
        let uncompressed_size = data.len() as u32;

        // Local File Header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        out.extend_from_slice(&8u16.to_le_bytes()); // Deflate
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&crc32.to_le_bytes());
        out.extend_from_slice(&compressed_size.to_le_bytes());
        out.extend_from_slice(&uncompressed_size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&compressed);

        cd_entries.push(ZipCdEntry {
            name: name_bytes.to_vec(),
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });
    }

    let cd_offset = out.len() as u32;
    for entry in &cd_entries {
        out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version made by
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        out.extend_from_slice(&8u16.to_le_bytes()); // Deflate
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&entry.crc32.to_le_bytes());
        out.extend_from_slice(&entry.compressed_size.to_le_bytes());
        out.extend_from_slice(&entry.uncompressed_size.to_le_bytes());
        out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out.extend_from_slice(&0u16.to_le_bytes()); // disk start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        out.extend_from_slice(&entry.local_header_offset.to_le_bytes());
        out.extend_from_slice(&entry.name);
    }

    let cd_size = (out.len() as u32) - cd_offset;
    let total_entries = cd_entries.len() as u16;

    // End of Central Directory Record
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&total_entries.to_le_bytes());
    out.extend_from_slice(&total_entries.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    Ok(out)
}

const CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

const WORKBOOK_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Rekap Resit" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#;

const WORKBOOK_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

const STYLES_XML: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <numFmts count="1">
    <numFmt numFmtId="164" formatCode="#,##0.##"/>
  </numFmts>
  <fonts count="4">
    <font><sz val="11"/><color rgb="FF16151B"/><name val="Calibri"/></font>
    <font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font>
    <font><b/><sz val="11"/><color rgb="FF14532D"/><name val="Calibri"/></font>
    <font><u/><sz val="11"/><color rgb="FF156F3D"/><name val="Calibri"/></font>
  </fonts>
  <fills count="4">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FF156F3D"/><bgColor indexed="64"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFDCFCE7"/><bgColor indexed="64"/></patternFill></fill>
  </fills>
  <borders count="2">
    <border><left/><right/><top/><bottom/><diagonal/></border>
    <border>
      <left style="thin"><color rgb="FFE2DFD8"/></left>
      <right style="thin"><color rgb="FFE2DFD8"/></right>
      <top style="thin"><color rgb="FFE2DFD8"/></top>
      <bottom style="thin"><color rgb="FFE2DFD8"/></bottom>
      <diagonal/>
    </border>
  </borders>
  <cellStyleXfs count="1">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>
  </cellStyleXfs>
  <cellXfs count="6">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0"/>
    <xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyAlignment="1">
      <alignment horizontal="left" vertical="center"/>
    </xf>
    <xf numFmtId="164" fontId="0" fillId="0" borderId="1" xfId="0" applyNumberFormat="1"/>
    <xf numFmtId="0" fontId="2" fillId="3" borderId="1" xfId="0" applyFont="1" applyFill="1"/>
    <xf numFmtId="164" fontId="2" fillId="3" borderId="1" xfId="0" applyFont="1" applyFill="1" applyNumberFormat="1"/>
    <xf numFmtId="0" fontId="3" fillId="0" borderId="1" xfId="0" applyFont="1"/>
  </cellXfs>
</styleSheet>"##;
