use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chrono::NaiveDate;
use eframe::egui;
use image::codecs::jpeg::JpegEncoder;
use image::{Rgb, RgbImage};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use resit_rapih::config::{
    AppConfig, TeacherContact, ThemeMode, WahaConfig, DEFAULT_SUBFOLDER_TEMPLATE,
};
use resit_rapih::extractor::ocr_ai::parse_ai_json_response;
use resit_rapih::extractor::ocr_offline::{reconstruct_physical_rows, OcrWordBox};
use resit_rapih::extractor::pdf::extract_pdf;
use resit_rapih::parser::{match_teacher_index, parse_receipt_text, ParsedReceipt};
use resit_rapih::renamer::{
    execute_renames, format_subfolder_display, guard_windows_stem, is_already_in_target_location,
    is_already_matching, render_target_filename, render_target_subfolder, resolve_batch_collisions,
    resolve_batch_targets, sanitize_folder_segment, undo_last_batch,
};
use resit_rapih::ui::{ResitRapihApp, SettingsTab, WahaTestState};
use resit_rapih::waha::{
    normalize_wa_chat_id, redact_secret, render_waha_caption, send_receipt_via_waha,
    send_receipt_via_waha_with_typing_delay, test_waha_connection,
};
use resit_rapih::watcher::{is_supported_receipt_file, FolderWatcher, RecentRenames};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn parse_indonesian_indomaret_with_tunai_kembali_exclusion() {
    let text = r#"
        PT INDOMARCO PRISMATAMA
        JL. SUDIRMAN NO. 12 JAKARTA
        Tgl: 27/11/2026 14:32
        No. Struk: STR-20261127-01
        AQUA 600ML           4.500
        ROTI TAWAR          18.500
        MINYAK GORENG      102.000
        SUBTOTAL           125.000
        PPN 11%             12.387
        TOTAL BAYAR     Rp 125.000
        TUNAI              150.000
        KEMBALI             25.000
    "#;
    let parsed = parse_receipt_text(text, &[], None);
    assert_eq!(parsed.date, "2026-11-27");
    assert!(!parsed.date_from_file_mtime);
    assert_eq!(parsed.vendor, "Indomaret");
    assert_eq!(parsed.amount, "Rp125000");
    assert_eq!(parsed.invoice, "STR-20261127-01");
    assert_eq!(parsed.category, "Belanja");
}

#[test]
fn parse_pln_utility_bill_with_dash_suffix_and_named_month() {
    let text = r#"
        PT PLN (PERSERO)
        BUKTI PEMBAYARAN TAGIHAN LISTRIK
        Tanggal Bayar: 14 Agt 2026
        ID PELANGGAN: 538710029311
        REF NO: PLN998877
        BIAYA ADMIN         Rp 3.000
        TOTAL TAGIHAN   Rp1.450.000,-
    "#;
    let parsed = parse_receipt_text(text, &[], None);
    assert_eq!(parsed.date, "2026-08-14");
    assert_eq!(parsed.vendor, "PLN");
    assert_eq!(parsed.amount, "Rp1450000");
    assert_eq!(parsed.invoice, "PLN998877");
    assert_eq!(parsed.category, "Listrik");
}

#[test]
fn parse_alfamart_and_tokopedia_receipts() {
    let alfa = "PT SUMBER ALFARIA TRIJAYA TBK\n05 Des 2025\nTOTAL BELANJA Rp 87.500\nTUNAI Rp 100.000\nKEMBALIAN Rp 12.500";
    let p1 = parse_receipt_text(alfa, &[], None);
    assert_eq!(p1.date, "2025-12-05");
    assert_eq!(p1.vendor, "Alfamart");
    assert_eq!(p1.amount, "Rp87500");

    let tokped = "TOKOPEDIA\nInvoice No: INV/20261101/MPL/9921\nTanggal: 01 November 2026\nTotal Belanja Rp 340.000\nDiskon -Rp 20.000\nTotal Pembayaran Rp 320.000";
    let p2 = parse_receipt_text(tokped, &[], None);
    assert_eq!(p2.date, "2026-11-01");
    assert_eq!(p2.vendor, "Tokopedia");
    assert_eq!(p2.amount, "Rp320000");
    assert_eq!(p2.invoice, "INV-20261101-MPL-9921");
}

#[test]
fn parse_malaysian_tnb_turkish_bim_and_english_stripe() {
    let tnb = "TENAGA NASIONAL BERHAD\nTarikh: 18 Ogos 2026\nJumlah Perlu Dibayar RM 45.90";
    let p_tnb = parse_receipt_text(tnb, &[], None);
    assert_eq!(p_tnb.date, "2026-08-18");
    assert_eq!(p_tnb.vendor, "TNB");
    assert_eq!(p_tnb.amount, "RM45.90");
    assert_eq!(p_tnb.category, "Listrik");

    let bim =
        "BİM BİRLEŞİK MAĞAZALAR A.Ş.\nTarih: 15 Şubat 2026\nKDV 45,00 TL\nGENEL TOPLAM 450,75 TL";
    let p_bim = parse_receipt_text(bim, &[], None);
    assert_eq!(p_bim.date, "2026-02-15");
    assert_eq!(p_bim.vendor, "BIM");
    assert_eq!(p_bim.amount, "TL450.75");
    assert_eq!(p_bim.category, "Belanja");

    let stripe = "STRIPE INC.\nRECEIPT\nDate: Nov 27, 2026\nInvoice # ST-88412\nSubtotal $25.00\nTax $4.99\nAmount Paid $29.99";
    let p_stripe = parse_receipt_text(stripe, &[], None);
    assert_eq!(p_stripe.date, "2026-11-27");
    assert_eq!(p_stripe.vendor, "Stripe");
    assert_eq!(p_stripe.amount, "USD29.99");
    assert_eq!(p_stripe.invoice, "ST-88412");
}

#[test]
fn parse_custom_alias_and_file_mtime_fallback() {
    let mtime = NaiveDate::from_ymd_opt(2026, 11, 20);
    let aliases = vec![(
        "WARUNG KOPI NUSANTARA".to_string(),
        "KopiNusantara".to_string(),
    )];
    let text = "WARUNG KOPI NUSANTARA\nTotal Bayar Rp 38.000";
    let parsed = parse_receipt_text(text, &aliases, mtime);
    assert_eq!(parsed.date, "2026-11-20");
    assert!(parsed.date_from_file_mtime);
    assert_eq!(parsed.vendor, "KopiNusantara");
    assert_eq!(parsed.amount, "Rp38000");
}

#[test]
fn physical_row_reconstruction_joins_split_columns() {
    let words = vec![
        OcrWordBox {
            x: 20.0,
            y: 100.0,
            height: 18.0,
            text: "TOTAL".to_string(),
        },
        OcrWordBox {
            x: 320.0,
            y: 103.0,
            height: 18.0,
            text: "Rp".to_string(),
        },
        OcrWordBox {
            x: 350.0,
            y: 102.0,
            height: 18.0,
            text: "125.000".to_string(),
        },
        OcrWordBox {
            x: 22.0,
            y: 40.0,
            height: 18.0,
            text: "ALFAMART".to_string(),
        },
    ];
    let reconstructed = reconstruct_physical_rows(&words);
    assert_eq!(reconstructed, "ALFAMART\nTOTAL Rp 125.000");
}

fn create_digital_text_pdf(path: &Path) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        },
    });
    let content = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![50.into(), 720.into()]),
            Operation::new(
                "Tj",
                vec![Object::string_literal("PT INDOMARCO PRISMATAMA")],
            ),
            Operation::new("Td", vec![0.into(), (-20).into()]),
            Operation::new("Tj", vec![Object::string_literal("Tanggal: 27/11/2026")]),
            Operation::new("Td", vec![0.into(), (-20).into()]),
            Operation::new("Tj", vec![Object::string_literal("TOTAL BAYAR Rp 125.000")]),
            Operation::new("ET", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Resources" => resources_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.save(path).unwrap();
}

fn create_scanned_jpeg_pdf(path: &Path, width: u32, height: u32) {
    let img = RgbImage::from_pixel(width, height, Rgb([245, 243, 238]));
    let mut jpeg_bytes = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut jpeg_bytes, 85);
    enc.encode_image(&img).unwrap();

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let image_stream = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => width as i64,
            "Height" => height as i64,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        },
        jpeg_bytes,
    );
    let image_id = doc.add_object(image_stream);
    let resources_id = doc.add_object(dictionary! {
        "XObject" => dictionary! {
            "Im0" => image_id,
        },
    });
    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            Operation::new(
                "cm",
                vec![
                    (width as i64).into(),
                    0.into(),
                    0.into(),
                    (height as i64).into(),
                    0.into(),
                    0.into(),
                ],
            ),
            Operation::new("Do", vec!["Im0".into()]),
            Operation::new("Q", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Resources" => resources_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.save(path).unwrap();
}

#[test]
fn pdf_digital_and_scanned_jpeg_extraction() {
    let dir = tempdir().unwrap();

    // 1. Digital text PDF
    let digital_path = dir.path().join("digital_receipt.pdf");
    create_digital_text_pdf(&digital_path);
    let digital_res = extract_pdf(&digital_path).unwrap();
    assert!(!digital_res.is_scanned_fallback);
    let parsed = parse_receipt_text(&digital_res.text, &[], None);
    assert_eq!(parsed.vendor, "Indomaret");
    assert_eq!(parsed.date, "2026-11-27");
    assert_eq!(parsed.amount, "Rp125000");

    // 2. Scanned image-only PDF (DCTDecode JPEG)
    let scanned_path = dir.path().join("scanned_receipt.pdf");
    create_scanned_jpeg_pdf(&scanned_path, 160, 120);
    let scanned_res = extract_pdf(&scanned_path).unwrap();
    assert!(scanned_res.is_scanned_fallback);
    assert_eq!(scanned_res.embedded_images.len(), 1);
    assert_eq!(scanned_res.embedded_images[0].width(), 160);
    assert_eq!(scanned_res.embedded_images[0].height(), 120);
}

#[test]
fn renamer_sanitization_collisions_and_persistent_undo() {
    // Sanitization & Windows reserved names
    assert_eq!(guard_windows_stem("CON"), "_CON");
    assert_eq!(guard_windows_stem("nul."), "_nul");
    assert_eq!(guard_windows_stem("2026:11/27*A?B... "), "2026-11-27-A-B");

    // Empty token collapsing
    let partial = ParsedReceipt {
        date: "2026-11-27".to_string(),
        vendor: "Alfamart".to_string(),
        amount: String::new(),
        ..Default::default()
    };
    let name = render_target_filename(
        "{date}_{vendor}_{amount}",
        &partial,
        Path::new("IMG_01.JPG"),
    );
    assert_eq!(name, "2026-11-27_Alfamart.jpg");

    // Already matching check
    assert!(is_already_matching(
        "2026-11-27_Alfamart.jpg",
        "2026-11-27_Alfamart.jpg"
    ));
    assert!(is_already_matching(
        "2026-11-27_Alfamart_2.jpg",
        "2026-11-27_Alfamart.jpg"
    ));
    assert!(!is_already_matching(
        "IMG_001.jpg",
        "2026-11-27_Alfamart.jpg"
    ));

    // Disk + batch collision resolution + persistent Undo
    let dir = tempdir().unwrap();
    let f1 = dir.path().join("a.pdf");
    let f2 = dir.path().join("b.pdf");
    let existing = dir.path().join("2026-11-27_PLN_Rp100000.pdf");
    fs::write(&f1, b"file-1").unwrap();
    fs::write(&f2, b"file-2").unwrap();
    fs::write(&existing, b"existing").unwrap();

    let resolved = resolve_batch_collisions(&[
        (f1.clone(), "2026-11-27_PLN_Rp100000.pdf".to_string(), false),
        (f2.clone(), "2026-11-27_PLN_Rp100000.pdf".to_string(), false),
    ]);
    assert_eq!(
        resolved,
        vec![
            "2026-11-27_PLN_Rp100000_2.pdf".to_string(),
            "2026-11-27_PLN_Rp100000_3.pdf".to_string()
        ]
    );

    let history_path = dir.path().join("undo_history.json");
    let t1 = dir.path().join(&resolved[0]);
    let t2 = dir.path().join(&resolved[1]);
    let (outcomes, hist_err) = execute_renames(
        &[(0, f1.clone(), t1.clone()), (1, f2.clone(), t2.clone())],
        &history_path,
    );
    assert!(hist_err.is_none());
    assert!(outcomes.iter().all(|o| o.result.is_ok()));
    assert!(t1.exists() && t2.exists() && !f1.exists() && !f2.exists());
    assert_eq!(fs::read(&existing).unwrap(), b"existing");

    // Undo round-trip
    let report = undo_last_batch(&history_path).unwrap();
    assert_eq!(report.restored.len(), 2);
    assert!(report.errors.is_empty());
    assert!(f1.exists() && f2.exists() && !t1.exists() && !t2.exists());
    assert_eq!(fs::read(&f1).unwrap(), b"file-1");
    assert_eq!(fs::read(&f2).unwrap(), b"file-2");
}

#[test]
fn ai_json_response_parses_fenced_json() {
    let raw = r#"```json
    {
      "date": "2026-11-27",
      "vendor": "PT. Sumber Alfaria Trijaya Tbk",
      "amount": "125.000",
      "currency": "Rp",
      "invoice": "ALF-991",
      "category": "Belanja"
    }
    ```"#;
    let parsed = parse_ai_json_response(raw).unwrap();
    assert_eq!(parsed.date, "2026-11-27");
    assert_eq!(parsed.vendor, "SumberAlfariaTrijaya");
    assert_eq!(parsed.amount, "Rp125000");
    assert_eq!(parsed.invoice, "ALF-991");
    assert_eq!(parsed.category, "Belanja");
}

#[test]
fn folder_watcher_detects_new_file_and_ignores_recent_and_temp() {
    assert!(!is_supported_receipt_file(Path::new("receipt.tmp")));
    assert!(!is_supported_receipt_file(Path::new("file.crdownload")));
    assert!(!is_supported_receipt_file(Path::new("~$temp.pdf")));
    assert!(is_supported_receipt_file(Path::new("scan_01.JPG")));

    let dir = tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let recent = RecentRenames::new();
    let _watcher = FolderWatcher::start(dir.path().to_path_buf(), tx, recent.clone()).unwrap();

    // Pre-mark self-renamed file so watcher suppresses it
    let ignored_path = dir.path().join("already_renamed.jpg");
    recent.mark(&ignored_path);
    fs::write(&ignored_path, b"dummy-jpeg-bytes").unwrap();

    // Drop a genuine new file
    let dropped_path = dir.path().join("new_receipt.png");
    fs::write(&dropped_path, b"dummy-png-bytes").unwrap();

    let received = rx.recv_timeout(Duration::from_secs(4)).unwrap();
    assert_eq!(
        received.file_name().unwrap(),
        dropped_path.file_name().unwrap()
    );
    // Ensure the recent-marked file did not come through
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
}

#[test]
fn headless_egui_renders_light_dark_empty_loaded_inspector_and_settings() {
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("config.json");
    let hist_path = dir.path().join("undo.json");

    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        let cfg = AppConfig {
            theme,
            ..Default::default()
        };
        let mut app = ResitRapihApp::new_for_test(cfg, cfg_path.clone(), hist_path.clone());
        let ctx = egui::Context::default();
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1140.0, 720.0),
            )),
            ..Default::default()
        };

        // 1. Empty state
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 2. Loaded item + Inspector open
        app.push_test_item(
            PathBuf::from("/tmp/IMG_2026.jpg"),
            ParsedReceipt {
                date: "2026-11-27".to_string(),
                date_from_file_mtime: false,
                vendor: "Indomaret".to_string(),
                amount: "Rp125000".to_string(),
                currency: "Rp".to_string(),
                invoice: "STR-100".to_string(),
                category: "Belanja".to_string(),
                is_student_fee: false,
                student_name: String::new(),
            },
            "PT INDOMARCO PRISMATAMA\nTOTAL BAYAR Rp 125.000".to_string(),
        );
        app.selected_item_id = Some(app.items[0].id);
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 3. Settings modal Tab 1 (Folder & Arsip)
        app.settings_open = true;
        app.settings_tab = SettingsTab::FolderAndArchive;
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 3b. Settings modal Tab 2 (OCR & AI Vision)
        app.settings_tab = SettingsTab::OcrAndAi;
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 4. Settings modal Tab 3 (WAHA & Daftar Guru)
        app.config.waha.base_url = "http://localhost:3000".to_string();
        app.config.teachers.push(TeacherContact {
            name: "Ustaz Mahmud".to_string(),
            phone: "60123456789".to_string(),
            student_keywords: "Ahmad Fauzi, Kelas 4A".to_string(),
        });
        app.waha_test_state =
            WahaTestState::Ok("Terhubung: Sesi 'default' aktif (WORKING)".to_string());
        app.settings_tab = SettingsTab::WahaAndTeachers;
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 4b. Settings modal Tab 5 (Integrasi Mali)
        app.config.mali.enabled = true;
        app.config.mali.api_token = "mali_rr_headless_test".to_string();
        app.items[0].mali_synced = Some("Fiş Mali #512".to_string());
        app.settings_tab = SettingsTab::MaliIntegration;
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 5. Post-rename Kirim Resit Yuran ke Guru modal (configured & unconfigured)
        app.settings_open = false;
        app.push_test_item(
            PathBuf::from("/tmp/2026-11-27_MadrasahAlHikmah_RM150.pdf"),
            ParsedReceipt {
                date: "2026-11-27".to_string(),
                date_from_file_mtime: false,
                vendor: "MadrasahAlHikmah".to_string(),
                amount: "RM150".to_string(),
                currency: "RM".to_string(),
                invoice: "YR-2026-088".to_string(),
                category: "Yuran Siswa".to_string(),
                is_student_fee: true,
                student_name: "Ahmad Fauzi".to_string(),
            },
            "RESIT YURAN PENGAJIAN\nMadrasah Al-Hikmah\nNama Murid: Ahmad Fauzi\nJumlah: RM 150.00"
                .to_string(),
        );
        let fee_id = app.items[1].id;
        app.open_waha_send_modal_for_items(&[fee_id]);
        assert!(app.waha_modal.open);
        assert_eq!(app.waha_modal.entries.len(), 1);
        assert_eq!(app.waha_modal.entries[0].teacher_idx, Some(0));
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // Also test unconfigured WAHA warning branch inside send modal
        app.config.waha.base_url.clear();
        let _ = ctx.run(raw_input, |ctx| {
            app.render_ui(ctx);
        });
    }
}

#[test]
fn waha_phone_normalization_and_secret_redaction() {
    // Indonesian local 08...
    assert_eq!(
        normalize_wa_chat_id("0812-3456-7890").unwrap(),
        (
            "6281234567890".to_string(),
            "6281234567890@c.us".to_string()
        )
    );
    // Malaysian local 01... (9..=11 digits)
    assert_eq!(
        normalize_wa_chat_id("012-345 6789").unwrap(),
        ("60123456789".to_string(), "60123456789@c.us".to_string())
    );
    // Turkish local 05... (11 digits)
    assert_eq!(
        normalize_wa_chat_id("0532 123 45 67").unwrap(),
        ("905321234567".to_string(), "905321234567@c.us".to_string())
    );
    // International +62 and 0060
    assert_eq!(
        normalize_wa_chat_id("+62 813-9900-1122").unwrap(),
        (
            "6281399001122".to_string(),
            "6281399001122@c.us".to_string()
        )
    );
    assert_eq!(
        normalize_wa_chat_id("0060198877665").unwrap(),
        ("60198877665".to_string(), "60198877665@c.us".to_string())
    );
    // Group and explicit JIDs
    assert_eq!(
        normalize_wa_chat_id("120363041234567890@g.us").unwrap(),
        (
            "120363041234567890".to_string(),
            "120363041234567890@g.us".to_string()
        )
    );
    assert_eq!(
        normalize_wa_chat_id("user_12-3@lid").unwrap(),
        ("user_12-3".to_string(), "user_12-3@lid".to_string())
    );
    // Reject invalid
    assert!(normalize_wa_chat_id("1234").is_err());
    assert!(normalize_wa_chat_id("bad@domain.com").is_err());

    // Secret redaction
    let leaked = "HTTP 401 error for key super_secret_key_991 in header super_secret_key_991";
    let redacted = redact_secret(leaked, "super_secret_key_991");
    assert!(!redacted.contains("super_secret_key_991"));
    assert_eq!(
        redacted,
        "HTTP 401 error for key <REDACTED> in header <REDACTED>"
    );
}

#[test]
fn parse_student_fee_receipts_indonesian_malay_turkish_and_teacher_matching() {
    // 1. Indonesian SPP receipt
    let id_spp = r#"
        SDIT AL-AZHAR JAKARTA
        KWITANSI PEMBAYARAN SPP
        Tanggal: 27/11/2026
        No. Resit: SPP-2026-1102
        Nama Siswa: Budi Santoso
        Kelas: 4A
        Total Bayar: Rp 750.000
    "#;
    let p_id = parse_receipt_text(id_spp, &[], None);
    assert!(p_id.is_student_fee);
    assert_eq!(p_id.category, "Yuran Siswa");
    assert_eq!(p_id.student_name, "Budi Santoso");
    assert_eq!(p_id.amount, "Rp750000");
    assert_eq!(p_id.date, "2026-11-27");

    // 2. Malaysian Yuran Pengajian receipt
    let my_yuran = r#"
        RESIT YURAN PENGAJIAN
        Madrasah Al-Hikmah
        Tarikh: 27 Nov 2026
        No. Resit: MAH-2026-088
        Nama Murid: Ahmad Fauzi
        Jumlah Bayar: RM 150.00
    "#;
    let p_my = parse_receipt_text(my_yuran, &[], None);
    assert!(p_my.is_student_fee);
    assert_eq!(p_my.category, "Yuran Siswa");
    assert_eq!(p_my.student_name, "Ahmad Fauzi");
    assert_eq!(p_my.vendor, "MadrasahAlHikmah");
    assert_eq!(p_my.amount, "RM150");

    // 3. Turkish Talebe Aidat Makbuzu
    let tr_talebe = r#"
        TALEBE AİDAT MAKBUZU
        Fatih Kuran Kursu
        Tarih: 15 Kasım 2026
        Talebe Adı: Mehmet Yılmaz
        Toplam Tutar: 1.250,00 TL
    "#;
    let p_tr = parse_receipt_text(tr_talebe, &[], None);
    assert!(p_tr.is_student_fee);
    assert_eq!(p_tr.category, "Yuran Siswa");
    assert_eq!(p_tr.student_name, "Mehmet Yılmaz");
    assert_eq!(p_tr.amount, "TL1250");
    assert_eq!(p_tr.date, "2026-11-15");

    // 4. {student} token in renamer
    let rendered = render_target_filename(
        "{date}_{category}_{student}_{amount}",
        &p_my,
        Path::new("scan_01.pdf"),
    );
    assert_eq!(rendered, "2026-11-27_Yuran_Siswa_AhmadFauzi_RM150.pdf");

    let no_student = ParsedReceipt {
        date: "2026-11-27".to_string(),
        vendor: "Indomaret".to_string(),
        amount: "Rp50000".to_string(),
        ..Default::default()
    };
    assert_eq!(
        render_target_filename(
            "{date}_{vendor}_{student}_{amount}",
            &no_student,
            Path::new("a.jpg")
        ),
        "2026-11-27_Indomaret_Rp50000.jpg"
    );

    // 5. Smart teacher auto-matching
    let teachers = vec![
        TeacherContact {
            name: "Ustaz Mahmud".to_string(),
            phone: "60123456789".to_string(),
            student_keywords: "Ahmad Fauzi, Kelas 5B".to_string(),
        },
        TeacherContact {
            name: "Ustazah Fatimah".to_string(),
            phone: "081234567890".to_string(),
            student_keywords: "Budi Santoso, Kelas 4A".to_string(),
        },
    ];
    assert_eq!(match_teacher_index(&teachers, &p_my, my_yuran), Some(0));
    assert_eq!(match_teacher_index(&teachers, &p_id, id_spp), Some(1));

    // Single teacher defaults to index 0
    assert_eq!(
        match_teacher_index(&teachers[..1], &p_tr, tr_talebe),
        Some(0)
    );

    // Caption rendering
    let caption = render_waha_caption(
        "",
        "Ustaz Mahmud",
        &p_my,
        "2026-11-27_MadrasahAlHikmah_RM150.pdf",
    );
    assert!(caption.contains("Assalamualaikum Ustaz Mahmud,"));
    assert!(caption.contains("Nama Siswa: Ahmad Fauzi"));
    assert!(caption.contains("Jumlah: RM150"));
    assert!(caption.contains("File: 2026-11-27_MadrasahAlHikmah_RM150.pdf"));
}

#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    path: String,
    api_key_header: Option<String>,
    body: String,
}

fn spawn_mock_waha_server(
    expected_requests: usize,
) -> (
    String,
    Arc<Mutex<Vec<RecordedRequest>>>,
    thread::JoinHandle<()>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let recorded_clone = Arc::clone(&recorded);

    let handle = thread::spawn(move || {
        for _ in 0..expected_requests {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut header_end = None;
            let mut content_length = 0usize;

            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let headers_str = String::from_utf8_lossy(&buf[..pos]);
                        for line in headers_str.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_length = v.trim().parse().unwrap_or(0);
                                }
                            }
                        }
                    }
                }
                if let Some(h_end) = header_end {
                    if buf.len() >= h_end + content_length {
                        break;
                    }
                }
            }

            let h_end = header_end.unwrap_or(buf.len());
            let head_str = String::from_utf8_lossy(&buf[..h_end]);
            let mut head_lines = head_str.lines();
            let req_line = head_lines.next().unwrap_or("");
            let mut parts = req_line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let mut api_key_header = None;
            for line in head_lines {
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("x-api-key") {
                        api_key_header = Some(v.trim().to_string());
                    }
                }
            }
            let body = String::from_utf8_lossy(&buf[h_end..]).to_string();

            let (status_line, resp_body) = if path.starts_with("/api/sessions/fail401") {
                (
                    "HTTP/1.1 401 Unauthorized",
                    r#"{"error":"Invalid key secret_waha_tok_777"}"#,
                )
            } else if path.starts_with("/api/sessions/") {
                (
                    "HTTP/1.1 200 OK",
                    r#"{"name":"default","status":"WORKING","me":{"id":"628111222333@c.us","pushName":"Ustaz Bendahara"}}"#,
                )
            } else {
                ("HTTP/1.1 201 Created", r#"{"id":"wamid.mock.12345"}"#)
            };

            recorded_clone.lock().unwrap().push(RecordedRequest {
                method,
                path,
                api_key_header,
                body,
            });

            let response = format!(
                "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });

    (format!("http://{addr}"), recorded, handle)
}

#[test]
fn waha_mock_server_connection_and_receipt_sending_end_to_end() {
    // 1. Session check + 401 redaction + PDF sendFile (with typing) + JPG sendImage
    // Expected requests:
    // 1) GET /api/sessions/default
    // 2) GET /api/sessions/fail401
    // 3) POST /api/startTyping
    // 4) POST /api/stopTyping
    // 5) POST /api/sendFile (PDF)
    // 6) POST /api/sendImage (JPG)
    let (base_url, recorded, handle) = spawn_mock_waha_server(6);

    let cfg = WahaConfig {
        base_url: base_url.clone(),
        api_key: "secret_waha_tok_777".to_string(),
        session: "default".to_string(),
        send_all_as_document: false,
        humanize_typing: true,
        auto_prompt_after_rename: true,
        ..Default::default()
    };

    // Test 1: Healthy session check
    let status_msg = test_waha_connection(&cfg).unwrap();
    assert!(status_msg.contains("WORKING"));
    assert!(status_msg.contains("Ustaz Bendahara"));

    // Test 2: 401 error redacts API key
    let mut bad_cfg = cfg.clone();
    bad_cfg.session = "fail401".to_string();
    let err_msg = test_waha_connection(&bad_cfg).unwrap_err();
    assert!(err_msg.contains("401"));
    assert!(!err_msg.contains("secret_waha_tok_777"));
    assert!(err_msg.contains("<REDACTED>"));

    // Test 3: Send PDF -> /api/sendFile with humanized typing (zero delay for fast test)
    let dir = tempdir().unwrap();
    let pdf_path = dir.path().join("2026-11-27_MadrasahAlHikmah_RM150.pdf");
    let pdf_bytes = b"%PDF-1.4\n%mock receipt bytes\n";
    fs::write(&pdf_path, pdf_bytes).unwrap();

    let send_pdf_res = send_receipt_via_waha_with_typing_delay(
        &cfg,
        "012-345 6789",
        &pdf_path,
        "Assalamualaikum Ustaz Mahmud,\nResit yuran Ahmad Fauzi.",
        Duration::ZERO,
    )
    .unwrap();
    assert!(send_pdf_res.contains("60123456789@c.us"));

    // Test 4: Send JPG -> /api/sendImage (typing disabled)
    let jpg_path = dir.path().join("2026-11-27_SDITAlAzhar_Rp750000.jpg");
    let jpg_bytes = b"\xff\xd8\xff\xe0mock-jpeg-data";
    fs::write(&jpg_path, jpg_bytes).unwrap();

    let mut img_cfg = cfg.clone();
    img_cfg.humanize_typing = false;
    let send_jpg_res = send_receipt_via_waha(
        &img_cfg,
        "0812-3456-7890",
        &jpg_path,
        "Konfirmasi SPP Budi Santoso",
    )
    .unwrap();
    assert!(send_jpg_res.contains("6281234567890@c.us"));

    handle.join().unwrap();

    let reqs = recorded.lock().unwrap();
    assert_eq!(reqs.len(), 6);

    // Verify GET session
    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].path, "/api/sessions/default");
    assert_eq!(
        reqs[0].api_key_header.as_deref(),
        Some("secret_waha_tok_777")
    );

    // Verify typing sequence
    assert_eq!(reqs[2].method, "POST");
    assert_eq!(reqs[2].path, "/api/startTyping");
    assert_eq!(reqs[3].method, "POST");
    assert_eq!(reqs[3].path, "/api/stopTyping");

    // Verify PDF sendFile payload
    assert_eq!(reqs[4].method, "POST");
    assert_eq!(reqs[4].path, "/api/sendFile");
    assert_eq!(
        reqs[4].api_key_header.as_deref(),
        Some("secret_waha_tok_777")
    );
    let pdf_json: serde_json::Value = serde_json::from_str(&reqs[4].body).unwrap();
    assert_eq!(pdf_json["session"], "default");
    assert_eq!(pdf_json["chatId"], "60123456789@c.us");
    assert_eq!(pdf_json["file"]["mimetype"], "application/pdf");
    assert_eq!(
        pdf_json["file"]["filename"],
        "2026-11-27_MadrasahAlHikmah_RM150.pdf"
    );
    assert_eq!(pdf_json["file"]["data"], BASE64_STANDARD.encode(pdf_bytes));
    assert!(pdf_json["caption"]
        .as_str()
        .unwrap()
        .contains("Ahmad Fauzi"));

    // Verify JPG sendImage payload
    assert_eq!(reqs[5].method, "POST");
    assert_eq!(reqs[5].path, "/api/sendImage");
    let jpg_json: serde_json::Value = serde_json::from_str(&reqs[5].body).unwrap();
    assert_eq!(jpg_json["session"], "default");
    assert_eq!(jpg_json["chatId"], "6281234567890@c.us");
    assert_eq!(jpg_json["file"]["mimetype"], "image/jpeg");
    assert_eq!(
        jpg_json["file"]["filename"],
        "2026-11-27_SDITAlAzhar_Rp750000.jpg"
    );
    assert_eq!(jpg_json["file"]["data"], BASE64_STANDARD.encode(jpg_bytes));
    assert_eq!(jpg_json["caption"], "Konfirmasi SPP Budi Santoso");
}

#[test]
fn legacy_config_json_deserializes_with_waha_defaults() {
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("legacy_config.json");
    fs::write(
        &cfg_path,
        r#"{
            "template": "{date}_{vendor}_{amount}",
            "theme": "Dark",
            "ocr_mode": "OfflineOnly"
        }"#,
    )
    .unwrap();
    let loaded = AppConfig::load_from(&cfg_path);
    assert_eq!(loaded.theme, ThemeMode::Dark);
    assert!(!loaded.reduced_motion);
    assert!(loaded.organize_into_folders);
    assert_eq!(loaded.subfolder_template, DEFAULT_SUBFOLDER_TEMPLATE);
    assert!(loaded.output_root_folder.is_none());
    assert!(!loaded.scan_subfolders);
    assert_eq!(loaded.waha.session, "default");
    assert!(loaded.waha.humanize_typing);
    assert!(loaded.waha.auto_prompt_after_rename);
    assert!(loaded.teachers.is_empty());
}

#[test]
fn subfolder_sanitization_template_rendering_and_destination_collisions() {
    // Sanitization preserves clean single spaces while removing illegal chars & reserved names
    assert_eq!(sanitize_folder_segment("Yuran   Siswa"), "Yuran Siswa");
    assert_eq!(sanitize_folder_segment("Ahmad Fauzi"), "Ahmad Fauzi");
    assert_eq!(sanitize_folder_segment("CON"), "_CON");
    assert_eq!(sanitize_folder_segment(".."), "");
    assert_eq!(sanitize_folder_segment("."), "");
    assert_eq!(sanitize_folder_segment("PT: A/B*C?"), "PT- A-B-C");
    let long_seg = "A".repeat(90);
    assert_eq!(sanitize_folder_segment(&long_seg).chars().count(), 64);

    // {category}/{student} keeps student subfolder when present and skips cleanly when empty
    let student_receipt = ParsedReceipt {
        date: "2026-11-27".to_string(),
        vendor: "MadrasahAlHikmah".to_string(),
        amount: "RM150".to_string(),
        currency: "RM".to_string(),
        category: "Yuran Siswa".to_string(),
        is_student_fee: true,
        student_name: "Ahmad Fauzi".to_string(),
        ..Default::default()
    };
    let grocery_receipt = ParsedReceipt {
        date: "2026-11-27".to_string(),
        vendor: "Indomaret".to_string(),
        amount: "Rp125000".to_string(),
        currency: "Rp".to_string(),
        category: "Belanja".to_string(),
        ..Default::default()
    };
    let empty_date_receipt = ParsedReceipt::default();

    let sub_student = render_target_subfolder("{category}/{student}", &student_receipt);
    assert_eq!(
        format_subfolder_display(&sub_student),
        "Yuran Siswa/Ahmad Fauzi"
    );

    let sub_grocery = render_target_subfolder("{category}/{student}", &grocery_receipt);
    assert_eq!(format_subfolder_display(&sub_grocery), "Belanja");

    let sub_default_missing =
        render_target_subfolder(DEFAULT_SUBFOLDER_TEMPLATE, &empty_date_receipt);
    assert_eq!(
        format_subfolder_display(&sub_default_missing),
        "Lainnya/Tanpa Tanggal"
    );

    // Destination-aware collision resolution across distinct source folders landing in same target_dir
    let dir = tempdir().unwrap();
    let src_a = dir.path().join("in_a");
    let src_b = dir.path().join("in_b");
    let dst_same = dir.path().join("archive").join("Belanja").join("2026-11");
    let dst_other = dir.path().join("archive").join("Listrik").join("2026-11");
    fs::create_dir_all(&src_a).unwrap();
    fs::create_dir_all(&src_b).unwrap();
    let fa = src_a.join("scan1.pdf");
    let fb = src_b.join("scan2.pdf");
    let fc = src_b.join("scan3.pdf");
    fs::write(&fa, b"a").unwrap();
    fs::write(&fb, b"b").unwrap();
    fs::write(&fc, b"c").unwrap();

    let resolved = resolve_batch_targets(&[
        (
            fa.clone(),
            dst_same.clone(),
            "2026-11-27_Indomaret_Rp50000.pdf".to_string(),
            false,
        ),
        (
            fb.clone(),
            dst_same.clone(),
            "2026-11-27_Indomaret_Rp50000.pdf".to_string(),
            false,
        ),
        (
            fc.clone(),
            dst_other.clone(),
            "2026-11-27_Indomaret_Rp50000.pdf".to_string(),
            false,
        ),
    ]);
    assert_eq!(
        resolved,
        vec![
            "2026-11-27_Indomaret_Rp50000.pdf".to_string(),
            "2026-11-27_Indomaret_Rp50000_2.pdf".to_string(),
            "2026-11-27_Indomaret_Rp50000.pdf".to_string(),
        ]
    );

    // Already-in-target-location check
    let in_root = dir.path().join("2026-11-27_Indomaret_Rp50000.pdf");
    fs::write(&in_root, b"root").unwrap();
    assert!(!is_already_in_target_location(
        &in_root,
        &dst_same,
        "2026-11-27_Indomaret_Rp50000.pdf",
        "2026-11-27_Indomaret_Rp50000.pdf"
    ));
    fs::create_dir_all(&dst_same).unwrap();
    let in_sub = dst_same.join("2026-11-27_Indomaret_Rp50000.pdf");
    fs::write(&in_sub, b"sub").unwrap();
    assert!(is_already_in_target_location(
        &in_sub,
        &dst_same,
        "2026-11-27_Indomaret_Rp50000.pdf",
        "2026-11-27_Indomaret_Rp50000.pdf"
    ));
}

#[test]
fn default_folder_grouping_organizes_mixed_receipts_and_undo_cleans_subfolders() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Struk_Masuk");
    fs::create_dir_all(&root).unwrap();
    let cfg_path = dir.path().join("config.json");
    let hist_path = dir.path().join("undo_history.json");

    let f_indomaret = root.join("IMG_001.jpg");
    let f_pln = root.join("tagihan_pln.pdf");
    let f_yuran = root.join("resit_yuran.pdf");
    fs::write(&f_indomaret, b"indomaret-bytes").unwrap();
    fs::write(&f_pln, b"pln-bytes").unwrap();
    fs::write(&f_yuran, b"yuran-bytes").unwrap();

    // Default config has organize_into_folders == true & "{category}/{year}-{month}"
    let mut cfg = AppConfig::default();
    assert!(cfg.organize_into_folders);
    assert_eq!(cfg.subfolder_template, "{category}/{year}-{month}");
    cfg.waha.auto_prompt_after_rename = false;

    let mut app = ResitRapihApp::new_for_test(cfg, cfg_path, hist_path);
    app.active_folder = Some(root.clone());

    app.push_test_item(
        f_indomaret.clone(),
        ParsedReceipt {
            date: "2026-11-27".to_string(),
            vendor: "Indomaret".to_string(),
            amount: "Rp125000".to_string(),
            currency: "Rp".to_string(),
            category: "Belanja".to_string(),
            ..Default::default()
        },
        String::new(),
    );
    app.push_test_item(
        f_pln.clone(),
        ParsedReceipt {
            date: "2026-11-25".to_string(),
            vendor: "PLN".to_string(),
            amount: "Rp485000".to_string(),
            currency: "Rp".to_string(),
            category: "Listrik".to_string(),
            ..Default::default()
        },
        String::new(),
    );
    app.push_test_item(
        f_yuran.clone(),
        ParsedReceipt {
            date: "2026-11-27".to_string(),
            vendor: "MadrasahAlHikmah".to_string(),
            amount: "RM150".to_string(),
            currency: "RM".to_string(),
            category: "Yuran Siswa".to_string(),
            is_student_fee: true,
            student_name: "Ahmad Fauzi".to_string(),
            ..Default::default()
        },
        String::new(),
    );

    app.rename_selected();

    let dst_indomaret = root
        .join("Belanja")
        .join("2026-11")
        .join("2026-11-27_Indomaret_Rp125000.jpg");
    let dst_pln = root
        .join("Listrik")
        .join("2026-11")
        .join("2026-11-25_PLN_Rp485000.pdf");
    let dst_yuran = root
        .join("Yuran Siswa")
        .join("2026-11")
        .join("2026-11-27_MadrasahAlHikmah_RM150.pdf");

    assert!(dst_indomaret.exists() && !f_indomaret.exists());
    assert!(dst_pln.exists() && !f_pln.exists());
    assert!(dst_yuran.exists() && !f_yuran.exists());
    assert_eq!(fs::read(&dst_yuran).unwrap(), b"yuran-bytes");

    // Undo restores all files to root and cleans up every auto-created empty subfolder
    app.perform_undo();
    assert!(f_indomaret.exists() && !dst_indomaret.exists());
    assert!(f_pln.exists() && !dst_pln.exists());
    assert!(f_yuran.exists() && !dst_yuran.exists());
    assert!(!root.join("Belanja").exists());
    assert!(!root.join("Listrik").exists());
    assert!(!root.join("Yuran Siswa").exists());
    assert!(root.exists());
}

#[test]
fn custom_output_root_folder_and_disabled_grouping_mode_work_and_undo() {
    let dir = tempdir().unwrap();
    let temp_in = dir.path().join("Downloads");
    let temp_archive = dir.path().join("Arsip_Resit");
    fs::create_dir_all(&temp_in).unwrap();
    fs::create_dir_all(&temp_archive).unwrap();

    let cfg_path = dir.path().join("config.json");
    let hist_path = dir.path().join("undo_history.json");

    // 1. Custom output_root_folder moves files from Downloads -> Arsip_Resit/<cat>/<yyyy-mm>/...
    let f1 = temp_in.join("wa_struk_01.jpg");
    fs::write(&f1, b"wa-bytes").unwrap();

    let mut cfg = AppConfig {
        output_root_folder: Some(temp_archive.clone()),
        ..Default::default()
    };
    cfg.waha.auto_prompt_after_rename = false;

    let mut app = ResitRapihApp::new_for_test(cfg, cfg_path.clone(), hist_path.clone());
    app.active_folder = Some(temp_in.clone());
    app.push_test_item(
        f1.clone(),
        ParsedReceipt {
            date: "2026-11-27".to_string(),
            vendor: "Tokopedia".to_string(),
            amount: "Rp320000".to_string(),
            currency: "Rp".to_string(),
            category: "Belanja".to_string(),
            ..Default::default()
        },
        String::new(),
    );

    app.rename_selected();

    let archived = temp_archive
        .join("Belanja")
        .join("2026-11")
        .join("2026-11-27_Tokopedia_Rp320000.jpg");
    assert!(archived.exists() && !f1.exists());

    // Undo restores back to Downloads, cleans Belanja/2026-11, preserves Arsip_Resit root
    app.perform_undo();
    assert!(f1.exists() && !archived.exists());
    assert!(!temp_archive.join("Belanja").exists());
    assert!(temp_archive.exists());

    // 2. Optional OFF mode (organize_into_folders = false) renames in-place without subfolders
    app.config.organize_into_folders = false;
    app.recompute_targets();
    app.rename_selected();

    let in_place = temp_in.join("2026-11-27_Tokopedia_Rp320000.jpg");
    assert!(in_place.exists() && !f1.exists());
    assert!(!temp_in.join("Belanja").exists());
    assert!(!temp_archive.join("Belanja").exists());

    app.perform_undo();
    assert!(f1.exists() && !in_place.exists());
}

#[test]
fn ux_tokens_meet_wcag_aa_contrast_and_avatar_helpers_are_deterministic() {
    use resit_rapih::lucian_ui::{
        anim_time, avatar_color_for, avatar_initials, contrast_ratio, file_type_tag, UxTokens,
    };

    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        let t = UxTokens::for_theme(theme);
        assert!(
            contrast_ratio(t.ink, t.surface) >= 12.0,
            "ink on surface contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.ink_2, t.surface) >= 4.5,
            "ink_2 on surface contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.ink_3, t.surface) >= 4.5,
            "ink_3 on surface contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.accent_ink, t.accent) >= 4.5,
            "accent_ink on accent contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.mint_fg, t.mint_bg) >= 4.5,
            "mint badge contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.warn_fg, t.warn_bg) >= 4.5,
            "warn badge contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.danger_fg, t.danger_bg) >= 4.5,
            "danger badge contrast too low for {theme:?}"
        );
        assert!(
            contrast_ratio(t.info_fg, t.info_bg) >= 4.5,
            "info badge contrast too low for {theme:?}"
        );
    }

    assert_eq!(anim_time(0.25, true), 0.0);
    assert_eq!(anim_time(0.25, false), 0.25);

    assert_eq!(avatar_initials("Ustaz Mahmud"), "UM");
    assert_eq!(avatar_initials("Grup Wali Kelas 4A"), "GW");
    assert_eq!(avatar_initials("Fatimah"), "F");
    assert_eq!(
        avatar_color_for("Ustaz Mahmud"),
        avatar_color_for("ustaz mahmud")
    );

    assert_eq!(file_type_tag("resit.PDF").0, "PDF");
    assert_eq!(file_type_tag("photo.jpeg").0, "JPG");
    assert_eq!(file_type_tag("scan.png").0, "PNG");
}

#[test]
fn reduced_motion_config_persists_and_headless_ui_renders_with_reduced_motion() {
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("reduced_motion_config.json");
    let hist_path = dir.path().join("undo.json");

    let cfg = AppConfig {
        theme: ThemeMode::Dark,
        reduced_motion: true,
        ..Default::default()
    };
    cfg.save_to(&cfg_path).unwrap();
    let reloaded = AppConfig::load_from(&cfg_path);
    assert!(reloaded.reduced_motion);
    assert_eq!(reloaded.theme, ThemeMode::Dark);

    let mut app = ResitRapihApp::new_for_test(reloaded, cfg_path, hist_path);
    let ctx = egui::Context::default();
    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1240.0, 760.0),
        )),
        ..Default::default()
    };

    app.push_test_item(
        PathBuf::from("/tmp/resit_yuran.pdf"),
        ParsedReceipt {
            date: "2026-11-27".to_string(),
            date_from_file_mtime: false,
            vendor: "MadrasahAlHikmah".to_string(),
            amount: "RM150".to_string(),
            currency: "RM".to_string(),
            invoice: "MAH-88".to_string(),
            category: "Yuran Siswa".to_string(),
            is_student_fee: true,
            student_name: "Ahmad Fauzi".to_string(),
        },
        "RESIT YURAN PENGAJIAN\nNama Murid: Ahmad Fauzi\nRM 150".to_string(),
    );
    app.selected_item_id = Some(app.items[0].id);

    // Pump multiple frames across empty/loaded/settings/waha states
    for _ in 0..3 {
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
    }
    app.settings_open = true;
    app.settings_tab = SettingsTab::OcrAndAi;
    for _ in 0..2 {
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
    }
    app.settings_tab = SettingsTab::WahaAndTeachers;
    for _ in 0..2 {
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
    }
    app.settings_open = false;
    let id = app.items[0].id;
    app.open_waha_send_modal_for_items(&[id]);
    for _ in 0..2 {
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
    }
    app.waha_modal.open = false;
    app.settings_open = true;
    app.settings_tab = SettingsTab::WahaHistory;
    for _ in 0..2 {
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
    }
}

fn read_zip_entries_deflate(zip_bytes: &[u8]) -> std::collections::HashMap<String, String> {
    use flate2::read::DeflateDecoder;
    use std::io::Read as _;

    let mut out = std::collections::HashMap::new();
    let mut pos = 0usize;
    while pos + 30 <= zip_bytes.len() {
        let sig = u32::from_le_bytes([
            zip_bytes[pos],
            zip_bytes[pos + 1],
            zip_bytes[pos + 2],
            zip_bytes[pos + 3],
        ]);
        if sig != 0x0403_4b50 {
            break;
        }
        let method = u16::from_le_bytes([zip_bytes[pos + 8], zip_bytes[pos + 9]]);
        let comp_size = u32::from_le_bytes([
            zip_bytes[pos + 18],
            zip_bytes[pos + 19],
            zip_bytes[pos + 20],
            zip_bytes[pos + 21],
        ]) as usize;
        let name_len = u16::from_le_bytes([zip_bytes[pos + 26], zip_bytes[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([zip_bytes[pos + 28], zip_bytes[pos + 29]]) as usize;
        let name_start = pos + 30;
        let name =
            String::from_utf8(zip_bytes[name_start..name_start + name_len].to_vec()).unwrap();
        let data_start = name_start + name_len + extra_len;
        let comp_slice = &zip_bytes[data_start..data_start + comp_size];
        let content = if method == 8 {
            let mut dec = DeflateDecoder::new(comp_slice);
            let mut s = String::new();
            dec.read_to_string(&mut s).unwrap();
            s
        } else {
            String::from_utf8(comp_slice.to_vec()).unwrap()
        };
        out.insert(name, content);
        pos = data_start + comp_size;
    }
    out
}

#[test]
fn exporter_writes_valid_xlsx_and_bom_csv_and_auto_recap_merges() {
    use resit_rapih::exporter::{
        export_rekap_csv, export_rekap_xlsx, load_rekap_csv, update_auto_recap, RekapRow,
        AUTO_RECAP_CSV_NAME, AUTO_RECAP_XLSX_NAME,
    };

    let dir = tempdir().unwrap();
    let xlsx_path = dir.path().join("Rekap_Test.xlsx");
    let csv_path = dir.path().join("Rekap_Test.csv");

    let r1 = RekapRow::from_receipt(
        &ParsedReceipt {
            date: "2026-11-27".into(),
            vendor: "Toko A & B <Utama>".into(),
            amount: "Rp125000".into(),
            currency: "Rp".into(),
            invoice: "INV-01".into(),
            category: "Belanja".into(),
            ..Default::default()
        },
        "Selesai",
        None,
        "2026-11-27_TokoAB_Rp125000.pdf",
        Path::new(r"D:\Arsip\Belanja\2026-11\2026-11-27_TokoAB_Rp125000.pdf"),
    );
    let r2 = RekapRow::from_receipt(
        &ParsedReceipt {
            date: "2026-11-27".into(),
            vendor: "MadrasahAlHikmah".into(),
            amount: "RM45.90".into(),
            currency: "RM".into(),
            invoice: "MAH-88".into(),
            category: "Yuran Siswa".into(),
            is_student_fee: true,
            student_name: "Ahmad \"Fauzi\" & Co".into(),
            ..Default::default()
        },
        "Terkirim WA",
        Some("Ustaz Mahmud"),
        "2026-11-27_MadrasahAlHikmah_RM45.90.pdf",
        Path::new(r"D:\Arsip\Yuran Siswa\2026-11\2026-11-27_MadrasahAlHikmah_RM45.90.pdf"),
    );

    export_rekap_xlsx(&xlsx_path, &[r1.clone(), r2.clone()]).unwrap();
    export_rekap_csv(&csv_path, &[r1.clone(), r2.clone()]).unwrap();

    // Verify UTF-8 BOM CSV
    let csv_bytes = fs::read(&csv_path).unwrap();
    assert!(csv_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    let csv_str = String::from_utf8(csv_bytes).unwrap();
    assert!(csv_str.contains("No,Tanggal,Kategori,Vendor / Instansi"));
    assert!(csv_str.contains("125000"));
    assert!(csv_str.contains("45.90"));
    let reloaded = load_rekap_csv(&csv_path);
    assert_eq!(reloaded.len(), 2);
    assert_eq!(reloaded[0].amount_value, Some(125000.0));
    assert_eq!(reloaded[1].amount_value, Some(45.90));
    assert_eq!(reloaded[1].wa_recipient, "Ustaz Mahmud");

    // Verify valid ZIP/OpenXML .xlsx structure, numeric cells, XML escaping, SUMIF, HYPERLINK
    let zip_bytes = fs::read(&xlsx_path).unwrap();
    assert_eq!(&zip_bytes[0..4], b"PK\x03\x04");
    let entries = read_zip_entries_deflate(&zip_bytes);
    assert!(entries.contains_key("[Content_Types].xml"));
    assert!(entries.contains_key("_rels/.rels"));
    assert!(entries.contains_key("xl/workbook.xml"));
    assert!(entries.contains_key("xl/_rels/workbook.xml.rels"));
    assert!(entries.contains_key("xl/styles.xml"));
    let sheet = entries.get("xl/worksheets/sheet1.xml").unwrap();
    assert!(sheet.contains("<c r=\"H2\" s=\"2\"><v>125000</v></c>"));
    assert!(sheet.contains("<c r=\"H3\" s=\"2\"><v>45.90</v></c>"));
    assert!(sheet.contains("Toko A &amp; B &lt;Utama&gt;"));
    assert!(sheet.contains("Ahmad &quot;Fauzi&quot; &amp; Co"));
    assert!(sheet.contains("HYPERLINK("));
    assert!(sheet.contains("SUMIF("));
    assert!(entries.get("xl/styles.xml").unwrap().contains("FF156F3D"));

    // Verify auto-recap creates and merges cleanly
    let auto_dir = dir.path().join("auto_root");
    let (auto_xlsx, auto_csv) = update_auto_recap(&auto_dir, std::slice::from_ref(&r1)).unwrap();
    assert_eq!(auto_xlsx.file_name().unwrap(), AUTO_RECAP_XLSX_NAME);
    assert_eq!(auto_csv.file_name().unwrap(), AUTO_RECAP_CSV_NAME);
    assert_eq!(load_rekap_csv(&auto_csv).len(), 1);

    let mut r1_updated = r1.clone();
    r1_updated.status = "Terkirim WA".into();
    r1_updated.wa_recipient = "Ustazah Fatimah".into();
    update_auto_recap(&auto_dir, &[r1_updated, r2]).unwrap();
    let merged = load_rekap_csv(&auto_csv);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].wa_recipient, "Ustazah Fatimah");
}

#[test]
fn duplicate_detection_flags_exact_sha256_semantic_and_disk_matches_and_unchecks() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("inbox");
    fs::create_dir_all(&root).unwrap();
    let cfg_path = dir.path().join("cfg.json");
    let hist_path = dir.path().join("undo.json");

    let f1 = root.join("scan_01.pdf");
    let f2_exact = root.join("scan_01_copy.pdf");
    let f3_semantic = root.join("scan_01_rephoto.jpg");
    let f4_disk_dup = root.join("re_download_pln.pdf");
    fs::write(&f1, b"exact-pdf-bytes-12345").unwrap();
    fs::write(&f2_exact, b"exact-pdf-bytes-12345").unwrap();
    fs::write(&f3_semantic, b"different-image-bytes-67890").unwrap();
    fs::write(&f4_disk_dup, b"already-archived-pln-bytes").unwrap();

    // Place identical file already on disk at destination for f4
    let archived_dir = root.join("Listrik").join("2026-11");
    fs::create_dir_all(&archived_dir).unwrap();
    fs::write(
        archived_dir.join("2026-11-25_PLN_Rp485000.pdf"),
        b"already-archived-pln-bytes",
    )
    .unwrap();

    let mut app = ResitRapihApp::new_for_test(AppConfig::default(), cfg_path, hist_path);
    app.active_folder = Some(root.clone());

    let indomaret_parsed = ParsedReceipt {
        date: "2026-11-27".into(),
        vendor: "Indomaret".into(),
        amount: "Rp125000".into(),
        currency: "Rp".into(),
        invoice: "INV-2711".into(),
        category: "Belanja".into(),
        ..Default::default()
    };

    app.push_test_item(f1, indomaret_parsed.clone(), String::new());
    app.push_test_item(f2_exact, indomaret_parsed.clone(), String::new());
    app.push_test_item(f3_semantic, indomaret_parsed, String::new());
    app.push_test_item(
        f4_disk_dup,
        ParsedReceipt {
            date: "2026-11-25".into(),
            vendor: "PLN".into(),
            amount: "Rp485000".into(),
            currency: "Rp".into(),
            category: "Listrik".into(),
            ..Default::default()
        },
        String::new(),
    );

    assert!(app.items[0].duplicate_of.is_none());
    assert!(app.items[0].selected);

    assert!(app.items[1]
        .duplicate_of
        .as_deref()
        .unwrap()
        .contains("Duplikat persis"));
    assert!(!app.items[1].selected);

    assert!(app.items[2]
        .duplicate_of
        .as_deref()
        .unwrap()
        .contains("Transaksi serupa"));
    assert!(!app.items[2].selected);

    assert!(app.items[3]
        .duplicate_of
        .as_deref()
        .unwrap()
        .contains("File identik sudah ada"));
    assert!(!app.items[3].selected);
}

#[test]
fn currency_parsing_live_formatting_guardian_mapping_and_clipboard_inbox() {
    use resit_rapih::config::GuardianMapping;
    use resit_rapih::parser::{
        apply_guardian_mappings, format_currency_total, match_teacher_index_with_guardians,
        parse_currency_and_value,
    };
    use resit_rapih::platform::save_clipboard_image_to_inbox;

    // Currency parsing & formatting
    assert_eq!(
        parse_currency_and_value("Rp125000"),
        Some(("Rp".to_string(), 125000.0))
    );
    assert_eq!(
        parse_currency_and_value("RM45.90"),
        Some(("RM".to_string(), 45.90))
    );
    assert_eq!(format_currency_total("Rp", 2_255_000.0), "Rp 2.255.000");
    assert_eq!(format_currency_total("RM", 150.0), "RM 150");
    assert_eq!(format_currency_total("RM", 150.5), "RM 150.50");

    // Guardian mapping auto-tags bank transfer slip as Yuran Siswa & matches teacher via class note
    let bank_slip = "BCA MOBILE\nTransfer Berhasil\nTanggal: 27/11/2026\nDari Rekening: HENDRA WIJAYA\nNominal: Rp 750.000";
    let mut parsed = parse_receipt_text(bank_slip, &[], None);
    assert!(!parsed.is_student_fee);
    assert!(parsed.student_name.is_empty());

    let guardians = vec![GuardianMapping {
        sender_keyword: "Hendra Wijaya".into(),
        student_name: "Siti Aisyah".into(),
        class_or_note: "Kelas 3B".into(),
    }];
    let matched = apply_guardian_mappings(&mut parsed, bank_slip, &guardians);
    assert!(matched.is_some());
    assert!(parsed.is_student_fee);
    assert_eq!(parsed.category, "Yuran Siswa");
    assert_eq!(parsed.student_name, "Siti Aisyah");

    let teachers = vec![
        TeacherContact {
            name: "Ustaz Mahmud".into(),
            phone: "60123456789".into(),
            student_keywords: "Kelas 4A".into(),
        },
        TeacherContact {
            name: "Ustazah Fatimah".into(),
            phone: "081234567890".into(),
            student_keywords: "Kelas 3B".into(),
        },
    ];
    let teacher_idx = match_teacher_index_with_guardians(&teachers, &parsed, bank_slip, &guardians);
    assert_eq!(teacher_idx, Some(1));

    // Clipboard RGBA image saved cleanly as PNG
    let dir = tempdir().unwrap();
    let rgba = vec![255u8; 4 * 4 * 4];
    let saved = save_clipboard_image_to_inbox(4, 4, rgba, Some(dir.path())).unwrap();
    assert!(saved.exists());
    assert!(saved
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("Tempel_"));
    assert_eq!(saved.extension().unwrap(), "png");
}

#[test]
fn waha_seven_layer_antiban_engine_all_layers_end_to_end() {
    use resit_rapih::config::AntiBanPreset;
    use resit_rapih::waha::{
        compute_inter_message_delay_secs, execute_waha_batch_safe, sanitize_caption_anti_spam,
        vary_caption_natural, WahaBatchJob, WahaHistoryStatus, WahaJobOutcome, WahaLedger,
        WahaSendOptions,
    };

    // Layer 3 & Layer 5 unit assertions
    let mut cfg = WahaConfig::default();
    cfg.anti_ban.apply_preset(AntiBanPreset::StandardSafe);
    for seed in 0..25 {
        let same_d = compute_inter_message_delay_secs(&cfg.anti_ban, true, seed);
        let diff_d = compute_inter_message_delay_secs(&cfg.anti_ban, false, seed);
        assert!((4..=8).contains(&same_d));
        assert!((12..=24).contains(&diff_d));
    }
    let sample_cap = "Assalamualaikum Ustaz Mahmud,\nLihat http://spam.example/x\nTerima kasih.";
    let sanitized = sanitize_caption_anti_spam(sample_cap);
    assert!(!sanitized.contains("http://"));
    assert!(sanitized.contains("[tautan-dihapus]"));

    let mut greetings = std::collections::HashSet::new();
    let mut closings = std::collections::HashSet::new();
    for s in 0..30 {
        let v = vary_caption_natural(sample_cap, s);
        greetings.insert(v.lines().next().unwrap().to_string());
        closings.insert(v.lines().last().unwrap().to_string());
    }
    assert_eq!(greetings.len(), 3);
    assert_eq!(closings.len(), 3);

    // Mock WAHA server supporting check-exists, sendSeen, startTyping, stopTyping, sendFile, and 500 failure mode
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let paths_log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let paths_clone = Arc::clone(&paths_log);
    let fail_send_file = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fail_clone = Arc::clone(&fail_send_file);

    // Expected requests:
    // Batch A:
    //   Job 0 (unregistered 628000000000): 1x GET check-exists -> false (blocked!)
    //   Job 1 (valid 60123456789): 1x GET check-exists -> true, POST sendSeen, POST startTyping, POST stopTyping, POST sendFile (5 reqs)
    //   Job 2 (duplicate of Job 1 within 10 min): 0 reqs (blocked by Layer 6!)
    // Batch B (force_resend = true on Job 1, JID already cached in verified_jids!):
    //   POST sendSeen, POST startTyping, POST stopTyping, POST sendFile (4 reqs)
    // Batch C (rate limit max_per_minute = 2 already reached):
    //   0 reqs (deferred by Layer 4!)
    // Batch D (circuit breaker with 4 jobs, sendFile returns HTTP 500):
    //   3 jobs each do sendSeen + startTyping + stopTyping + sendFile(500) = 12 reqs, 4th job deferred with 0 reqs!
    // Total = 1 + 5 + 4 + 12 = 22 requests
    let handle = thread::spawn(move || {
        for _ in 0..22 {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut expected_total: Option<usize> = None;
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        if expected_total.is_none() {
                            if let Some(h_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                let header_str = String::from_utf8_lossy(&buf[..h_end]);
                                let content_len = header_str
                                    .lines()
                                    .find_map(|l| {
                                        let (k, v) = l.split_once(':')?;
                                        if k.eq_ignore_ascii_case("content-length") {
                                            v.trim().parse::<usize>().ok()
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(0);
                                expected_total = Some(h_end + 4 + content_len);
                            }
                        }
                        if let Some(t) = expected_total {
                            if buf.len() >= t {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            let raw = String::from_utf8_lossy(&buf);
            let first_line = raw.lines().next().unwrap_or("");
            let path = first_line
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .to_string();
            paths_clone.lock().unwrap().push(path.clone());

            let (status, body) = if path.starts_with("/api/contacts/check-exists") {
                if path.contains("phone=628000000000") {
                    ("HTTP/1.1 200 OK", r#"{"numberExists":false}"#)
                } else {
                    ("HTTP/1.1 200 OK", r#"{"numberExists":true}"#)
                }
            } else if path == "/api/sendFile"
                && fail_clone.load(std::sync::atomic::Ordering::SeqCst)
            {
                (
                    "HTTP/1.1 500 Internal Server Error",
                    r#"{"error":"WAHA down"}"#,
                )
            } else if path == "/api/sendFile" {
                ("HTTP/1.1 200 OK", r#"{"id":"msg_ok_antiban"}"#)
            } else {
                ("HTTP/1.1 200 OK", r#"{"ok":true}"#)
            };

            let resp = format!(
                "{status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    let dir = tempdir().unwrap();
    let pdf_path = dir.path().join("2026-11-27_Madrasah_RM150.pdf");
    fs::write(&pdf_path, b"%PDF-1.4\nantiban-test").unwrap();

    cfg.base_url = format!("http://{addr}");
    cfg.session = "default".into();
    cfg.anti_ban.max_per_minute = 2;

    let mut ledger = WahaLedger::default();
    let make_job = |entry_idx: usize, phone: &str, sha: &str| WahaBatchJob {
        entry_idx,
        item_id: entry_idx as u64 + 1,
        history_id: None,
        file_path: pdf_path.clone(),
        filename: "2026-11-27_Madrasah_RM150.pdf".into(),
        file_sha256: sha.into(),
        student_name: "Ahmad Fauzi".into(),
        amount: "RM150".into(),
        date: "2026-11-27".into(),
        recipient_label: "Ustaz Mahmud".into(),
        chat_id: phone.into(),
        caption: "Assalamualaikum Ustaz Mahmud,\nResit yuran.\nTerima kasih.".into(),
    };

    // Batch A: unregistered number + valid send + 10-min duplicate guard
    let mut outcomes_a = Vec::new();
    let rep_a = execute_waha_batch_safe(
        &cfg,
        &[
            make_job(0, "628000000000", "sha_a"),
            make_job(1, "60123456789", "sha_b"),
            make_job(2, "60123456789", "sha_b"),
        ],
        &mut ledger,
        WahaSendOptions {
            fast_test_mode: true,
            force_resend: false,
            seed_override: Some(7),
        },
        |ev| {
            if let resit_rapih::waha::WahaBatchEvent::ItemDone { outcome, .. } = ev {
                outcomes_a.push(outcome);
            }
        },
    );
    assert_eq!(rep_a.failed, 1);
    assert_eq!(rep_a.sent, 1);
    assert_eq!(rep_a.skipped_duplicate, 1);
    assert!(matches!(&outcomes_a[0], WahaJobOutcome::Failed(m) if m.contains("tidak terdaftar")));
    assert!(matches!(&outcomes_a[1], WahaJobOutcome::Sent(_)));
    assert!(matches!(
        &outcomes_a[2],
        WahaJobOutcome::SkippedDuplicate(_)
    ));

    // Batch B: force_resend overrides 10-min dedup guard (and skips check-exists via verified_jids cache)
    let rep_b = execute_waha_batch_safe(
        &cfg,
        &[make_job(0, "60123456789", "sha_b")],
        &mut ledger,
        WahaSendOptions {
            fast_test_mode: true,
            force_resend: true,
            seed_override: Some(8),
        },
        |_| {},
    );
    assert_eq!(rep_b.sent, 1);

    // Batch C: max_per_minute = 2 reached -> deferred to WahaLedger as PendingRetry!
    let rep_c = execute_waha_batch_safe(
        &cfg,
        &[make_job(0, "60123456789", "sha_c")],
        &mut ledger,
        WahaSendOptions {
            fast_test_mode: true,
            force_resend: false,
            seed_override: Some(9),
        },
        |_| {},
    );
    assert_eq!(rep_c.deferred, 1);
    assert!(ledger
        .records
        .iter()
        .any(|r| matches!(r.status, WahaHistoryStatus::PendingRetry { .. })));

    // Batch D: raise rate limit, turn on 500 errors, verify 3-strike circuit breaker defers 4th job!
    cfg.anti_ban.max_per_minute = 20;
    fail_send_file.store(true, std::sync::atomic::Ordering::SeqCst);
    let rep_d = execute_waha_batch_safe(
        &cfg,
        &[
            make_job(0, "60123456789", "sha_d1"),
            make_job(1, "60123456789", "sha_d2"),
            make_job(2, "60123456789", "sha_d3"),
            make_job(3, "60123456789", "sha_d4"),
        ],
        &mut ledger,
        WahaSendOptions {
            fast_test_mode: true,
            force_resend: true,
            seed_override: Some(10),
        },
        |_| {},
    );
    assert!(rep_d.circuit_breaker_tripped);
    assert_eq!(rep_d.failed, 3);
    assert_eq!(rep_d.deferred, 1);

    handle.join().unwrap();

    // Verify exact endpoint sequence for Job 1 (indices 1..6): check-exists -> sendSeen -> startTyping -> stopTyping -> sendFile
    let logged = paths_log.lock().unwrap();
    assert_eq!(logged.len(), 22);
    assert!(logged[0].starts_with("/api/contacts/check-exists?phone=628000000000"));
    assert!(logged[1].starts_with("/api/contacts/check-exists?phone=60123456789"));
    assert_eq!(logged[2], "/api/sendSeen");
    assert_eq!(logged[3], "/api/startTyping");
    assert_eq!(logged[4], "/api/stopTyping");
    assert_eq!(logged[5], "/api/sendFile");

    // Verify ledger save/reload persistence
    let ledger_path = dir.path().join("waha_ledger.json");
    ledger.save_to(&ledger_path).unwrap();
    let reloaded = WahaLedger::load_from(&ledger_path);
    assert!(reloaded.verified_jids.contains("60123456789@c.us"));
    assert!(reloaded.pending_or_failed_count() >= 4);
}

#[test]
fn mali_bridge_v1_end_to_end_ping_bootstrap_push_and_redaction() {
    use resit_rapih::config::{MaliConfig, MaliPostMode, MaliWaMode, DEFAULT_MALI_BASE_URL};
    use resit_rapih::mali_sync::{
        apply_mali_student_cache, fetch_mali_bootstrap, merge_bootstrap_into_config,
        push_item_to_mali, test_mali_connection, MaliPushJob, MaliPushOutcome,
    };

    // 1. Old config.json without "mali" deserializes cleanly with defaults
    let legacy_json = r#"{"template":"{date}_{vendor}_{amount}","theme":"Light"}"#;
    let legacy_cfg: AppConfig = serde_json::from_str(legacy_json).unwrap();
    assert!(!legacy_cfg.mali.enabled);
    assert_eq!(legacy_cfg.mali.base_url, DEFAULT_MALI_BASE_URL);
    assert_eq!(legacy_cfg.mali.post_mode, MaliPostMode::CreateFis);
    assert_eq!(legacy_cfg.mali.wa_mode, MaliWaMode::ViaMaliServer);
    assert!(legacy_cfg.mali.auto_push_after_rename);
    assert!(legacy_cfg.mali.push_bills_as_draft);
    assert!(legacy_cfg.mali.backup_gdrive);

    // 2. Spin up mock Mali HTTP server
    // Expected requests:
    //   1. GET /api/bridge/v1/ping (valid token) -> 200 OK
    //   2. GET /api/bridge/v1/ping (invalid token echoing secret) -> 401 Unauthorized
    //   3. GET /api/bridge/v1/bootstrap -> 200 OK
    //   4. POST /api/bridge/v1/resit/push -> 201 Created (voucher_id: 512)
    //   5. POST /api/bridge/v1/resit/push (duplicate) -> 200 OK (deduplicated: true)
    //   6. POST /api/bridge/v1/bill/push -> 201 Created (draft_id: 19)
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    #[derive(Debug, Clone)]
    struct MockReq {
        method: String,
        path: String,
        auth: Option<String>,
        content_type: Option<String>,
        body: Vec<u8>,
    }
    let captured: Arc<Mutex<Vec<MockReq>>> = Arc::new(Mutex::new(Vec::new()));
    let cap_clone = Arc::clone(&captured);

    let handle = thread::spawn(move || {
        let mut resit_push_calls = 0usize;
        for _ in 0..6 {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut header_end: Option<usize> = None;
            let mut content_length = 0usize;

            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        if header_end.is_none() {
                            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                header_end = Some(pos + 4);
                                let hdr = String::from_utf8_lossy(&buf[..pos]);
                                for line in hdr.lines() {
                                    if let Some((k, v)) = line.split_once(':') {
                                        if k.trim().eq_ignore_ascii_case("content-length") {
                                            content_length = v.trim().parse().unwrap_or(0);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(h_end) = header_end {
                            if buf.len() >= h_end + content_length {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }

            let h_end = header_end.unwrap_or(buf.len());
            let head_str = String::from_utf8_lossy(&buf[..h_end]);
            let mut lines = head_str.lines();
            let req_line = lines.next().unwrap_or("");
            let mut parts = req_line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let mut auth = None;
            let mut content_type = None;
            for line in lines {
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("authorization") {
                        auth = Some(v.trim().to_string());
                    } else if k.trim().eq_ignore_ascii_case("content-type") {
                        content_type = Some(v.trim().to_string());
                    }
                }
            }
            let body = buf[h_end..].to_vec();
            cap_clone.lock().unwrap().push(MockReq {
                method,
                path: path.clone(),
                auth: auth.clone(),
                content_type,
                body,
            });

            let (status, resp_body) = if path == "/api/bridge/v1/ping" {
                if auth.as_deref() == Some("Bearer mali_rr_test_secret_999") {
                    (
                        "HTTP/1.1 200 OK",
                        r#"{"ok":true,"app":"mali","version":"1.2","user":"bendahara","currency":"RM","waha_configured":true,"gdrive_connected":true}"#,
                    )
                } else {
                    (
                        "HTTP/1.1 401 Unauthorized",
                        r#"{"ok":false,"error":"invalid_token","message":"Token mali_rr_bad_secret_123 ditolak"}"#,
                    )
                }
            } else if path == "/api/bridge/v1/bootstrap" {
                (
                    "HTTP/1.1 200 OK",
                    r#"{
                        "ok": true,
                        "user": "bendahara",
                        "currency": "RM",
                        "students": [
                            {"id": 11, "name": "Ahmad Fauzi", "guardian": "Ustaz Mahmud", "teacher_id": 1, "monthly_fee": 15000, "egitim_fee": 30000, "start_month": 1, "end_month": 12},
                            {"id": 12, "name": "Zainab Kareem", "guardian": "Ustaz Mahmud", "teacher_id": 1, "monthly_fee": 15000, "egitim_fee": 30000, "start_month": 1, "end_month": 12}
                        ],
                        "teachers": [
                            {"id": 1, "name": "Ustaz Mahmud", "phone": "+60123456789", "wa_chat_id": "60123456789@c.us", "wa_verified": true}
                        ],
                        "guardian_aliases": [
                            {"id": 1, "sender_keyword": "MOHD FAIZAL", "student_id": 11, "student_name": "Ahmad Fauzi", "note": "Kelas 4A"}
                        ],
                        "cash_accounts": [
                            {"code": "100.01", "name": "KASA RM"},
                            {"code": "102.01.01", "name": "MAYBANK"}
                        ]
                    }"#,
                )
            } else if path == "/api/bridge/v1/resit/push" {
                resit_push_calls += 1;
                if resit_push_calls == 1 {
                    (
                        "HTTP/1.1 201 Created",
                        r#"{"ok":true,"deduplicated":false,"post_mode":"fis","receipt_id":42,"voucher_id":512,"draft_id":null,"belge_no":"MAH-2026-088","renamed_filename":"2026-11-27_MadrasahAlHikmah_RM150.pdf","total_amount_sen":15000,"wa_status":"pending","gdrive_status":"ok"}"#,
                    )
                } else {
                    (
                        "HTTP/1.1 200 OK",
                        r#"{"ok":true,"deduplicated":true,"receipt_id":42,"voucher_id":512,"renamed_filename":"2026-11-27_MadrasahAlHikmah_RM150.pdf"}"#,
                    )
                }
            } else if path == "/api/bridge/v1/bill/push" {
                (
                    "HTTP/1.1 201 Created",
                    r#"{"ok":true,"deduplicated":false,"receipt_id":43,"draft_id":19,"expense_code":"630.01.01","cash_code":"102.01.01","renamed_filename":"2026-11-25_TNB_RM485.pdf","total_amount_sen":48500,"review_url":"/fis?draft=19"}"#,
                )
            } else {
                (
                    "HTTP/1.1 404 Not Found",
                    r#"{"ok":false,"error":"not_found"}"#,
                )
            };

            let resp = format!(
                "{status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                resp_body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    let mut cfg = AppConfig::default();
    // Seed a custom local teacher to prove bootstrap merge is non-destructive
    cfg.teachers.push(TeacherContact {
        name: "Ustazah Lokal".into(),
        phone: "081299998888".into(),
        student_keywords: "Kelas 1C".into(),
    });
    cfg.mali = MaliConfig {
        enabled: true,
        base_url: format!("http://{addr}"),
        api_token: "mali_rr_test_secret_999".into(),
        ..Default::default()
    };

    // Req 1: Ping success
    let ping = test_mali_connection(&cfg.mali).unwrap();
    assert_eq!(ping.user, "bendahara");
    assert!(ping.waha_configured);
    assert!(ping.gdrive_connected);
    assert!(ping.summary.contains("Mali v1.2"));

    // Req 2: Ping 401 error redacts token
    let mut bad_mali = cfg.mali.clone();
    bad_mali.api_token = "mali_rr_bad_secret_123".into();
    let err = test_mali_connection(&bad_mali).unwrap_err();
    assert!(!err.contains("mali_rr_bad_secret_123"));
    assert!(err.contains("<REDACTED>"));

    // Req 3: Bootstrap pull + non-destructive merge
    let bootstrap = fetch_mali_bootstrap(&cfg.mali).unwrap();
    let stats = merge_bootstrap_into_config(&mut cfg, &bootstrap);
    assert_eq!(stats.students_count, 2);
    assert_eq!(stats.cash_accounts_count, 2);
    assert_eq!(cfg.mali.default_cash_code, "102.01.01");
    assert_eq!(cfg.teachers.len(), 2); // Ustazah Lokal preserved + Ustaz Mahmud added
    assert!(cfg.teachers.iter().any(|t| t.name == "Ustazah Lokal"));
    let mahmud = cfg
        .teachers
        .iter()
        .find(|t| t.name == "Ustaz Mahmud")
        .unwrap();
    assert!(mahmud.student_keywords.contains("Ahmad Fauzi"));
    assert!(mahmud.student_keywords.contains("Zainab Kareem"));
    assert!(cfg
        .guardian_mappings
        .iter()
        .any(|g| g.sender_keyword == "MOHD FAIZAL" && g.student_name == "Ahmad Fauzi"));

    // Verify offline cached student matching picks up synced student
    let mut offline_parsed = ParsedReceipt {
        date: "2026-11-27".into(),
        vendor: "Maybank".into(),
        amount: "RM150".into(),
        currency: "RM".into(),
        category: "Bank".into(),
        ..Default::default()
    };
    assert!(apply_mali_student_cache(
        &mut offline_parsed,
        "MAYBANK TRANSFER\nREF: Yuran Nov Zainab Kareem\nRM 150.00",
        &cfg.mali.cached_students,
    ));
    assert_eq!(offline_parsed.student_name, "Zainab Kareem");
    assert!(offline_parsed.is_student_fee);

    // Prepare real temporary PDF files for multipart push
    let dir = tempdir().unwrap();
    let fee_pdf = dir.path().join("2026-11-27_MadrasahAlHikmah_RM150.pdf");
    let bill_pdf = dir.path().join("2026-11-25_TNB_RM485.pdf");
    fs::write(&fee_pdf, b"%PDF-1.4\nresit-yuran-ahmad-fauzi").unwrap();
    fs::write(&bill_pdf, b"%PDF-1.4\nbil-tnb-rm485").unwrap();

    // Req 4: Student fee push (201 Created -> Fis Mali #512)
    let fee_job = MaliPushJob {
        item_id: 7,
        file_path: fee_pdf.clone(),
        filename: "2026-11-27_MadrasahAlHikmah_RM150.pdf".into(),
        parsed: ParsedReceipt {
            date: "2026-11-27".into(),
            vendor: "MadrasahAlHikmah".into(),
            amount: "RM150".into(),
            currency: "RM".into(),
            invoice: "MAH-2026-088".into(),
            category: "Yuran Siswa".into(),
            is_student_fee: true,
            student_name: "Ahmad Fauzi".into(),
            ..Default::default()
        },
        raw_text: "RESIT YURAN\nNama Murid: Ahmad Fauzi\nRM 150.00".into(),
        wa_already_sent: false,
        wa_as_doc: false,
        is_manual: false,
    };
    let out1 = push_item_to_mali(&cfg.mali, &fee_job).unwrap();
    assert_eq!(
        out1,
        MaliPushOutcome::Pushed {
            badge_label: "Fiş Mali #512".into(),
            detail_msg: "Tercatat di Mali sebagai Fiş #512.".into(),
            deduplicated: false,
            voucher_id: Some(512),
            draft_id: None,
            receipt_id: Some(42),
            wa_status: Some("pending".into()),
        }
    );

    // Req 5: Duplicate fee push (200 OK -> Sudah di Mali (Fiş #512))
    let out_dup = push_item_to_mali(&cfg.mali, &fee_job).unwrap();
    assert!(matches!(
        out_dup,
        MaliPushOutcome::Pushed {
            deduplicated: true,
            ref badge_label,
            ..
        } if badge_label == "Sudah di Mali (Fiş #512)"
    ));

    // Req 6: Utility bill push (201 Created -> Draft Mali #19)
    let bill_job = MaliPushJob {
        item_id: 8,
        file_path: bill_pdf,
        filename: "2026-11-25_TNB_RM485.pdf".into(),
        parsed: ParsedReceipt {
            date: "2026-11-25".into(),
            vendor: "TNB".into(),
            amount: "RM485".into(),
            currency: "RM".into(),
            invoice: "TNB-5382910".into(),
            category: "Listrik".into(),
            is_student_fee: false,
            student_name: String::new(),
            ..Default::default()
        },
        raw_text: "TENAGA NASIONAL BERHAD\nRM 485.00".into(),
        wa_already_sent: false,
        wa_as_doc: false,
        is_manual: false,
    };
    let out_bill = push_item_to_mali(&cfg.mali, &bill_job).unwrap();
    assert!(matches!(
        out_bill,
        MaliPushOutcome::Pushed {
            deduplicated: false,
            draft_id: Some(19),
            ref badge_label,
            ..
        } if badge_label == "Draft Mali #19"
    ));

    // Client-side RM guard: Rupiah receipt skips cleanly without network request
    let idr_job = MaliPushJob {
        item_id: 9,
        file_path: fee_pdf,
        filename: "2026-11-27_Indomaret_Rp125000.pdf".into(),
        parsed: ParsedReceipt {
            date: "2026-11-27".into(),
            vendor: "Indomaret".into(),
            amount: "Rp125000".into(),
            currency: "Rp".into(),
            category: "Belanja".into(),
            ..Default::default()
        },
        raw_text: "INDOMARET Rp 125.000".into(),
        wa_already_sent: false,
        wa_as_doc: false,
        is_manual: true,
    };
    assert_eq!(
        push_item_to_mali(&cfg.mali, &idr_job).unwrap(),
        MaliPushOutcome::SkippedNonRm {
            currency: "Rp".into()
        }
    );

    handle.join().unwrap();

    // Inspect recorded multipart payload on Req 4
    let reqs = captured.lock().unwrap();
    assert_eq!(reqs.len(), 6);
    assert_eq!(reqs[3].method, "POST");
    assert_eq!(reqs[3].path, "/api/bridge/v1/resit/push");
    assert_eq!(
        reqs[3].auth.as_deref(),
        Some("Bearer mali_rr_test_secret_999")
    );
    let ct = reqs[3].content_type.as_deref().unwrap_or("");
    assert!(ct.starts_with("multipart/form-data; boundary="));
    let body_str = String::from_utf8_lossy(&reqs[3].body);
    assert!(body_str.contains("%PDF-1.4\nresit-yuran-ahmad-fauzi"));
    assert!(body_str.contains(r#""student_id":11"#));
    assert!(body_str.contains(r#""total_amount_sen":15000"#));
    assert!(body_str.contains(r#""wa_already_sent":false"#));
    assert!(body_str.contains(r#""enqueue_wa":true"#));
    assert!(body_str.contains(r#""cash_code":"102.01.01""#));

    // Inspect recorded bill payload on Req 6
    assert_eq!(reqs[5].path, "/api/bridge/v1/bill/push");
    let bill_str = String::from_utf8_lossy(&reqs[5].body);
    assert!(bill_str.contains(r#""total_amount_sen":48500"#));
    assert!(bill_str.contains(r#""category":"Listrik""#));
    assert!(bill_str.contains(r#""vendor":"TNB""#));
}

#[test]
fn blur_themes_meet_wcag_aa_contrast_over_black_and_white_wallpapers() {
    use eframe::egui::Color32;
    use resit_rapih::lucian_ui::{composite_over, contrast_ratio, lerp_color, UxTokens};

    for theme in [ThemeMode::LightBlur, ThemeMode::DarkBlur] {
        for pct in [72u8, 78, 82, 90, 94] {
            let t = UxTokens::for_theme_with_opacity(theme, pct);
            assert!(t.is_glass);
            assert_ne!(t.glass_highlight, Color32::TRANSPARENT);

            for bg in [Color32::BLACK, Color32::WHITE] {
                let effective_surface = composite_over(t.surface, bg);
                let ink_ratio = contrast_ratio(t.ink, effective_surface);
                let ink2_ratio = contrast_ratio(t.ink_2, effective_surface);
                let ink3_ratio = contrast_ratio(t.ink_3, effective_surface);

                assert!(
                    ink_ratio >= 7.0,
                    "ink contrast too low ({ink_ratio:.2}) for {theme:?} at {pct}% over {bg:?}"
                );
                assert!(
                    ink2_ratio >= 4.5,
                    "ink_2 contrast too low ({ink2_ratio:.2}) for {theme:?} at {pct}% over {bg:?}"
                );
                assert!(
                    ink3_ratio >= 4.5,
                    "ink_3 contrast too low ({ink3_ratio:.2}) for {theme:?} at {pct}% over {bg:?}"
                );
            }

            assert!(
                contrast_ratio(t.accent_ink, t.accent) >= 4.5,
                "accent_ink on accent contrast too low for {theme:?}"
            );
            assert!(
                contrast_ratio(t.mint_fg, t.mint_bg) >= 4.5,
                "mint badge contrast too low for {theme:?}"
            );
            assert!(
                contrast_ratio(t.warn_fg, t.warn_bg) >= 4.5,
                "warn badge contrast too low for {theme:?}"
            );
            assert!(
                contrast_ratio(t.danger_fg, t.danger_bg) >= 4.5,
                "danger badge contrast too low for {theme:?}"
            );
            assert!(
                contrast_ratio(t.info_fg, t.info_bg) >= 4.5,
                "info badge contrast too low for {theme:?}"
            );
        }
    }

    // Verify lerp_color preserves unmultiplied RGB without double premultiplication
    let a = Color32::from_rgba_unmultiplied(240, 240, 240, 128);
    let b = Color32::from_rgba_unmultiplied(240, 240, 240, 255);
    let mid = lerp_color(a, b, 0.5);
    let [mr, mg, mb, ma] = mid.to_srgba_unmultiplied();
    assert!((236..=244).contains(&mr));
    assert!((236..=244).contains(&mg));
    assert!((236..=244).contains(&mb));
    assert!((188..=195).contains(&ma));
}

#[test]
fn theme_mode_helpers_and_backward_compatible_config_serde() {
    use resit_rapih::config::{
        DEFAULT_GLASS_OPACITY_PCT, MAX_GLASS_OPACITY_PCT, MIN_GLASS_OPACITY_PCT,
    };

    assert!(!ThemeMode::Light.is_dark());
    assert!(!ThemeMode::Light.is_blur());
    assert!(ThemeMode::Dark.is_dark());
    assert!(!ThemeMode::Dark.is_blur());
    assert!(!ThemeMode::LightBlur.is_dark());
    assert!(ThemeMode::LightBlur.is_blur());
    assert!(ThemeMode::DarkBlur.is_dark());
    assert!(ThemeMode::DarkBlur.is_blur());

    assert_eq!(ThemeMode::Light.with_blur(true), ThemeMode::LightBlur);
    assert_eq!(ThemeMode::Dark.with_blur(true), ThemeMode::DarkBlur);
    assert_eq!(ThemeMode::LightBlur.with_dark(true), ThemeMode::DarkBlur);
    assert_eq!(ThemeMode::DarkBlur.with_dark(false), ThemeMode::LightBlur);
    assert_eq!(ThemeMode::DarkBlur.with_blur(false), ThemeMode::Dark);
    assert_eq!(ThemeMode::LightBlur.toggle(), ThemeMode::DarkBlur);
    assert_eq!(ThemeMode::DarkBlur.toggle(), ThemeMode::LightBlur);

    let dir = tempdir().unwrap();

    // Legacy config without glass_opacity_pct loads default 82%
    let legacy_path = dir.path().join("legacy_light.json");
    fs::write(&legacy_path, r#"{"theme":"Light"}"#).unwrap();
    let legacy_cfg = AppConfig::load_from(&legacy_path);
    assert_eq!(legacy_cfg.theme, ThemeMode::Light);
    assert_eq!(legacy_cfg.glass_opacity_pct, DEFAULT_GLASS_OPACITY_PCT);

    // Round-trip LightBlur & DarkBlur
    for (theme, expected_json) in [
        (ThemeMode::LightBlur, "\"LightBlur\""),
        (ThemeMode::DarkBlur, "\"DarkBlur\""),
    ] {
        let cfg_path = dir.path().join(format!("{theme:?}.json"));
        let cfg = AppConfig {
            theme,
            glass_opacity_pct: 76,
            ..Default::default()
        };
        cfg.save_to(&cfg_path).unwrap();
        let raw = fs::read_to_string(&cfg_path).unwrap();
        assert!(raw.contains(expected_json));
        let reloaded = AppConfig::load_from(&cfg_path);
        assert_eq!(reloaded.theme, theme);
        assert_eq!(reloaded.glass_opacity_pct, 76);
    }

    // Out-of-range glass_opacity_pct clamps cleanly on load
    let low_path = dir.path().join("low_opacity.json");
    fs::write(&low_path, r#"{"theme":"DarkBlur","glass_opacity_pct":10}"#).unwrap();
    assert_eq!(
        AppConfig::load_from(&low_path).glass_opacity_pct,
        MIN_GLASS_OPACITY_PCT
    );

    let high_path = dir.path().join("high_opacity.json");
    fs::write(
        &high_path,
        r#"{"theme":"LightBlur","glass_opacity_pct":250}"#,
    )
    .unwrap();
    assert_eq!(
        AppConfig::load_from(&high_path).glass_opacity_pct,
        MAX_GLASS_OPACITY_PCT
    );
}

#[test]
fn win10_accent_color_packing_and_backdrop_mode_reduced_motion() {
    use resit_rapih::platform::{pack_win10_accent_color, BackdropMode};

    for dark in [false, true] {
        for pct in [0u8, 50, 72, 82, 94, 100, 255] {
            let packed = pack_win10_accent_color(dark, pct);
            let alpha = (packed >> 24) & 0xFF;
            assert!(
                alpha >= 0x10,
                "Win10 acrylic alpha byte must never be near-zero (got {alpha:#x})"
            );
            assert!(alpha <= 0x90);
        }
    }

    assert_eq!(
        BackdropMode::from_theme(ThemeMode::Light, false),
        BackdropMode::SolidLight
    );
    assert_eq!(
        BackdropMode::from_theme(ThemeMode::Dark, false),
        BackdropMode::SolidDark
    );
    assert_eq!(
        BackdropMode::from_theme(ThemeMode::LightBlur, false),
        BackdropMode::BlurLight
    );
    assert_eq!(
        BackdropMode::from_theme(ThemeMode::DarkBlur, false),
        BackdropMode::BlurDark
    );
    // Reduced motion forces blur modes down to crisp solid equivalents
    assert_eq!(
        BackdropMode::from_theme(ThemeMode::LightBlur, true),
        BackdropMode::SolidLight
    );
    assert_eq!(
        BackdropMode::from_theme(ThemeMode::DarkBlur, true),
        BackdropMode::SolidDark
    );
}

#[test]
fn headless_ui_renders_cleanly_in_light_blur_and_dark_blur_modes() {
    use eframe::App as _;

    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("blur_ui_cfg.json");
    let hist_path = dir.path().join("blur_ui_undo.json");

    for theme in [ThemeMode::LightBlur, ThemeMode::DarkBlur] {
        let cfg = AppConfig {
            theme,
            glass_opacity_pct: 78,
            reduced_motion: false,
            ..Default::default()
        };
        let mut app = ResitRapihApp::new_for_test(cfg, cfg_path.clone(), hist_path.clone());
        app.push_test_item(
            PathBuf::from("/tmp/2026-11-27_MadrasahAlHikmah_RM150.pdf"),
            ParsedReceipt {
                date: "2026-11-27".to_string(),
                date_from_file_mtime: false,
                vendor: "MadrasahAlHikmah".to_string(),
                amount: "RM150".to_string(),
                currency: "RM".to_string(),
                invoice: "MAH-88".to_string(),
                category: "Yuran Siswa".to_string(),
                is_student_fee: true,
                student_name: "Ahmad Fauzi".to_string(),
            },
            "RESIT YURAN\nNama Murid: Ahmad Fauzi\nRM 150".to_string(),
        );
        app.selected_item_id = Some(app.items[0].id);

        // When native OS blur is not active, clear_color must stay opaque (alpha == 1.0)
        let visuals = if theme.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let cc = app.clear_color(&visuals);
        assert!(
            (cc[3] - 1.0).abs() < f32::EPSILON,
            "clear_color alpha must be 1.0 without active native DWM blur (got {})",
            cc[3]
        );

        let ctx = egui::Context::default();
        for (w, h) in [(960.0_f32, 600.0_f32), (1240.0, 760.0)] {
            let raw_input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            // Main workspace with inspector open
            app.settings_open = false;
            let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));

            // Settings modal Tab 1 (Folder & Ekspor + Tema Kaca Transparan Blur)
            app.settings_open = true;
            app.settings_tab = SettingsTab::FolderAndArchive;
            let _ = ctx.run(raw_input, |ctx| app.render_ui(ctx));
        }
    }
}

#[test]
fn middle_truncate_preserves_head_and_tail_safely_for_utf8() {
    use resit_rapih::ui::middle_truncate;

    assert_eq!(middle_truncate("short.pdf", 16), "short.pdf");
    assert_eq!(middle_truncate("exact_ten!", 10), "exact_ten!");
    assert_eq!(middle_truncate("anything", 0), "");
    assert_eq!(middle_truncate("anything", 1), "\u{2026}");

    let long = "2026-11-27_MadrasahAlHikmah_RM150.pdf";
    let trunc = middle_truncate(long, 24);
    assert_eq!(trunc.chars().count(), 24);
    assert!(trunc.starts_with("2026-11-27"));
    assert!(trunc.contains('\u{2026}'));
    assert!(trunc.ends_with("RM150.pdf"));

    // Multi-byte UTF-8 characters must never panic or split codepoints
    let utf8 = "2026-11-27_Fiş_Şahin_Öztürk_RM150.pdf";
    let utf8_trunc = middle_truncate(utf8, 22);
    assert_eq!(utf8_trunc.chars().count(), 22);
    assert!(utf8_trunc.starts_with("2026-11-27_"));
    assert!(utf8_trunc.ends_with(".pdf"));
}

#[test]
fn avatar_and_file_type_palettes_have_zero_violet_and_pass_wcag_aa() {
    use eframe::egui::Color32;
    use resit_rapih::lucian_ui::{contrast_ratio, file_type_tag, AVATAR_COLORS};

    fn is_violet_or_pink(c: Color32) -> bool {
        let r = c.r() as f32 / 255.0;
        let g = c.g() as f32 / 255.0;
        let b = c.b() as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if delta < 0.08 {
            return false;
        }
        let mut hue = if (max - r).abs() < f32::EPSILON {
            60.0 * (((g - b) / delta) % 6.0)
        } else if (max - g).abs() < f32::EPSILON {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        if hue < 0.0 {
            hue += 360.0;
        }
        (255.0..=335.0).contains(&hue)
    }

    for c in AVATAR_COLORS {
        assert!(
            !is_violet_or_pink(c),
            "AVATAR_COLORS must not contain violet/pink hue: {c:?}"
        );
        let ratio = contrast_ratio(Color32::WHITE, c);
        assert!(
            ratio >= 4.5,
            "AVATAR_COLORS entry {c:?} has contrast {ratio:.2} < 4.5 against white"
        );
    }

    for sample in ["a.pdf", "b.jpg", "c.jpeg", "d.png", "e.txt"] {
        let (_lbl, c) = file_type_tag(sample);
        assert!(
            !is_violet_or_pink(c),
            "file_type_tag({sample}) must not use violet/pink hue: {c:?}"
        );
        let ratio = contrast_ratio(Color32::WHITE, c);
        assert!(
            ratio >= 4.5,
            "file_type_tag({sample}) color {c:?} has contrast {ratio:.2} < 4.5 against white"
        );
    }
}

#[test]
fn headless_ui_template_editor_toggle_and_flat_settings_render_cleanly() {
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("tasteskill_cfg.json");
    let hist_path = dir.path().join("tasteskill_undo.json");

    let mut app = ResitRapihApp::new_for_test(AppConfig::default(), cfg_path, hist_path);
    assert!(!app.template_editor_open);

    let ctx = egui::Context::default();
    for (w, h) in [(960.0_f32, 600.0_f32), (1240.0, 760.0)] {
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(w, h),
            )),
            ..Default::default()
        };

        // Empty state with collapsed and expanded pattern editor
        app.items.clear();
        app.template_editor_open = false;
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
        app.template_editor_open = true;
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));

        // Active queue with collapsed and expanded pattern editor + Inspector
        app.push_test_item(
            PathBuf::from("/tmp/IMG_20261127_091422.jpg"),
            ParsedReceipt {
                date: "2026-11-27".to_string(),
                date_from_file_mtime: false,
                vendor: "Indomaret".to_string(),
                amount: "Rp125000".to_string(),
                currency: "Rp".to_string(),
                invoice: "INV-2711".to_string(),
                category: "Belanja".to_string(),
                is_student_fee: false,
                student_name: String::new(),
            },
            "INDOMARET Rp 125.000".to_string(),
        );
        app.selected_item_id = Some(app.items[0].id);
        app.template_editor_open = false;
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
        app.template_editor_open = true;
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));

        // Flat settings tabs (WAHA & Mali)
        app.settings_open = true;
        app.settings_tab = SettingsTab::WahaAndTeachers;
        let _ = ctx.run(raw_input.clone(), |ctx| app.render_ui(ctx));
        app.settings_tab = SettingsTab::MaliIntegration;
        let _ = ctx.run(raw_input, |ctx| app.render_ui(ctx));
        app.settings_open = false;
    }
}
