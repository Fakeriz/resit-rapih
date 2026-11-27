use chrono::NaiveDate;
use eframe::egui;
use image::codecs::jpeg::JpegEncoder;
use image::{Rgb, RgbImage};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use resit_rapih::config::{AppConfig, ThemeMode};
use resit_rapih::extractor::ocr_ai::parse_ai_json_response;
use resit_rapih::extractor::ocr_offline::{reconstruct_physical_rows, OcrWordBox};
use resit_rapih::extractor::pdf::extract_pdf;
use resit_rapih::parser::{parse_receipt_text, ParsedReceipt};
use resit_rapih::renamer::{
    execute_renames, guard_windows_stem, is_already_matching, render_target_filename,
    resolve_batch_collisions, undo_last_batch,
};
use resit_rapih::ui::ResitRapihApp;
use resit_rapih::watcher::{is_supported_receipt_file, FolderWatcher, RecentRenames};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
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
            },
            "PT INDOMARCO PRISMATAMA\nTOTAL BAYAR Rp 125.000".to_string(),
        );
        app.selected_item_id = Some(app.items[0].id);
        let _ = ctx.run(raw_input.clone(), |ctx| {
            app.render_ui(ctx);
        });

        // 3. Settings modal open
        app.settings_open = true;
        let _ = ctx.run(raw_input, |ctx| {
            app.render_ui(ctx);
        });
    }
}
