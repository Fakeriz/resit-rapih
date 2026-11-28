use eframe::egui;
use image::RgbaImage;
use resit_rapih::config::{
    AppConfig, GuardianMapping, MaliCashAccount, MaliPostMode, MaliStudentCache, MaliWaMode,
    TeacherContact, ThemeMode,
};
use resit_rapih::extractor::{ExtractionSource, ThumbnailData};
use resit_rapih::parser::ParsedReceipt;
use resit_rapih::platform::generate_app_icon;
use resit_rapih::ui::{
    ItemStatus, MaliStatusState, QueueItem, ResitRapihApp, SettingsTab, WahaTestState,
};
use resit_rapih::waha::{now_epoch_secs, WahaHistoryEntry, WahaHistoryStatus};
use std::path::PathBuf;
use std::sync::Arc;

fn make_synthetic_receipt_thumb() -> ThumbnailData {
    let w = 260usize;
    let h = 340usize;
    let mut rgba = vec![0u8; w * h * 4];

    // Soft desk backdrop + paper sheet with subtle shadow
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let in_paper = (22..238).contains(&x) && (14..326).contains(&y);
            let in_shadow = (26..242).contains(&x) && (18..330).contains(&y);
            let (r, g, b) = if in_paper {
                (252, 251, 247)
            } else if in_shadow {
                (205, 200, 190)
            } else {
                (236, 232, 224)
            };
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = 255;
        }
    }

    let mut fill_rect = |x0: usize, y0: usize, x1: usize, y1: usize, col: [u8; 3]| {
        for y in y0.min(h)..y1.min(h) {
            for x in x0.min(w)..x1.min(w) {
                let i = (y * w + x) * 4;
                rgba[i] = col[0];
                rgba[i + 1] = col[1];
                rgba[i + 2] = col[2];
            }
        }
    };

    // Receipt top accent bar + title block
    fill_rect(42, 30, 218, 36, [22, 101, 52]);
    fill_rect(68, 46, 192, 56, [35, 35, 32]);
    fill_rect(56, 63, 204, 69, [130, 126, 118]);

    // Dashed divider
    for x in (38..222).step_by(8) {
        fill_rect(x, 84, x + 5, 86, [175, 170, 160]);
    }

    // Line items (left label + right price)
    for (row_y, left_w) in [(102, 88), (122, 104), (142, 74), (162, 96), (182, 66)] {
        fill_rect(40, row_y, 40 + left_w, row_y + 7, [75, 72, 66]);
        fill_rect(176, row_y, 218, row_y + 7, [60, 58, 54]);
    }

    // Dashed divider above total
    for x in (38..222).step_by(8) {
        fill_rect(x, 206, x + 5, 208, [175, 170, 160]);
    }

    // Highlighted GRAND TOTAL row
    fill_rect(36, 218, 224, 240, [220, 252, 231]);
    fill_rect(42, 225, 112, 234, [22, 101, 52]);
    fill_rect(154, 224, 218, 234, [22, 101, 52]);

    // Tunai & Kembali muted rows + barcode at bottom
    fill_rect(42, 252, 92, 258, [140, 136, 128]);
    fill_rect(168, 252, 218, 258, [140, 136, 128]);
    fill_rect(42, 268, 98, 274, [140, 136, 128]);
    fill_rect(176, 268, 218, 274, [140, 136, 128]);

    for (i, x) in (62..198).step_by(4).enumerate() {
        let bar_w = if i % 3 == 0 { 2 } else { 1 };
        fill_rect(x, 292, x + bar_w, 314, [45, 44, 40]);
    }

    ThumbnailData {
        width: w,
        height: h,
        rgba,
    }
}

fn populate_demo_items(app: &mut ResitRapihApp) {
    app.active_folder = Some(PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026"));
    app.items = vec![
        QueueItem {
            id: 1,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\IMG_20261127_091422.jpg"),
            original_name: "IMG_20261127_091422.jpg".into(),
            parsed: ParsedReceipt {
                date: "2026-11-27".into(),
                date_from_file_mtime: false,
                vendor: "Indomaret".into(),
                amount: "Rp125000".into(),
                currency: "Rp".into(),
                invoice: "INV-2711-0914".into(),
                category: "Belanja".into(),
                is_student_fee: false,
                student_name: String::new(),
            },
            raw_text: "PT INDOMARCO PRISMATAMA\nTGL: 27/11/2026 09:14\nNO. NOTA: INV-2711-0914\nBERAS PREMIUM 5KG    74.500\nMINYAK GORENG 2L     36.500\nAIR MINERAL 1.5L     14.000\nTOTAL BAYAR      Rp 125.000\nTUNAI               150.000\nKEMBALI              25.000".into(),
            source: ExtractionSource::OfflineOcr,
            thumbnail: Some(make_synthetic_receipt_thumb()),
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
            mali_synced: None,
            file_sha256: "a1b2c3d40001".into(),
            duplicate_of: None,
        },
        QueueItem {
            id: 2,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\tagihan_listrik_nov.pdf"),
            original_name: "tagihan_listrik_nov.pdf".into(),
            parsed: ParsedReceipt {
                date: "2026-11-25".into(),
                date_from_file_mtime: false,
                vendor: "PLN".into(),
                amount: "Rp485000".into(),
                currency: "Rp".into(),
                invoice: "PLN-5382910".into(),
                category: "Listrik".into(),
                is_student_fee: false,
                student_name: String::new(),
            },
            raw_text: "PT PLN (PERSERO)\nBUKTI PEMBAYARAN TAGIHAN LISTRIK\nTanggal: 25 November 2026\nTotal Tagihan: Rp 485.000,-".into(),
            source: ExtractionSource::PdfDigital,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
            mali_synced: None,
            file_sha256: "a1b2c3d40002".into(),
            duplicate_of: None,
        },
        QueueItem {
            id: 3,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\INV_8821904_tokopedia.pdf"),
            original_name: "INV_8821904_tokopedia.pdf".into(),
            parsed: ParsedReceipt {
                date: "2026-11-24".into(),
                date_from_file_mtime: false,
                vendor: "Tokopedia".into(),
                amount: "Rp1250000".into(),
                currency: "Rp".into(),
                invoice: "INV-8821904".into(),
                category: "Belanja".into(),
                is_student_fee: false,
                student_name: String::new(),
            },
            raw_text: "TOKOPEDIA INVOICE\nTanggal: 24/11/2026\nTotal Belanja: Rp 1.250.000".into(),
            source: ExtractionSource::PdfDigital,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
            mali_synced: None,
            file_sha256: "a1b2c3d40003".into(),
            duplicate_of: None,
        },
        QueueItem {
            id: 4,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\scan_indihome_kantor.pdf"),
            original_name: "scan_indihome_kantor.pdf".into(),
            parsed: ParsedReceipt {
                date: "2026-11-20".into(),
                date_from_file_mtime: false,
                vendor: "IndiHome".into(),
                amount: "Rp385000".into(),
                currency: "Rp".into(),
                invoice: "IH-122904".into(),
                category: "Internet".into(),
                is_student_fee: false,
                student_name: String::new(),
            },
            raw_text: "INDIHOME BY TELKOMSEL\nTgl: 20 Nov 2026\nJumlah Tagihan: Rp 385.000".into(),
            source: ExtractionSource::PdfScannedOcr,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
            mali_synced: None,
            file_sha256: "a1b2c3d40004".into(),
            duplicate_of: None,
        },
        QueueItem {
            id: 5,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\WhatsApp_Image_buram.png"),
            original_name: "WhatsApp_Image_buram.png".into(),
            parsed: ParsedReceipt {
                date: "2026-11-19".into(),
                date_from_file_mtime: true,
                vendor: "KopiKenangan".into(),
                amount: String::new(),
                currency: "Rp".into(),
                invoice: String::new(),
                category: "Makan".into(),
                is_student_fee: false,
                student_name: String::new(),
            },
            raw_text: "KOPI KENANGAN\n1x Kopi Kenangan Mantan".into(),
            source: ExtractionSource::OfflineOcr,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: false,
            status: ItemStatus::NeedsReview("Perlu cek: nominal belum terbaca".into()),
            wa_sent_to: None,
            mali_synced: None,
            file_sha256: "a1b2c3d40005".into(),
            duplicate_of: None,
        },
        QueueItem {
            id: 6,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\IMG_20261127_091422_copy.jpg"),
            original_name: "IMG_20261127_091422_copy.jpg".into(),
            parsed: ParsedReceipt {
                date: "2026-11-27".into(),
                date_from_file_mtime: false,
                vendor: "Indomaret".into(),
                amount: "Rp125000".into(),
                currency: "Rp".into(),
                invoice: "INV-2711-0914".into(),
                category: "Belanja".into(),
                is_student_fee: false,
                student_name: String::new(),
            },
            raw_text: "PT INDOMARCO PRISMATAMA\nTOTAL BAYAR Rp 125.000".into(),
            source: ExtractionSource::OfflineOcr,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
            mali_synced: None,
            file_sha256: "a1b2c3d40001".into(),
            duplicate_of: None,
        },
        QueueItem {
            id: 7,
            path: PathBuf::from(r"C:\Users\Admin\Documents\Struk_Nov_2026\Yuran Siswa\2026-11\2026-11-27_MadrasahAlHikmah_RM150.pdf"),
            original_name: "2026-11-27_MadrasahAlHikmah_RM150.pdf".into(),
            parsed: ParsedReceipt {
                date: "2026-11-27".into(),
                date_from_file_mtime: false,
                vendor: "MadrasahAlHikmah".into(),
                amount: "RM150".into(),
                currency: "RM".into(),
                invoice: "MAH-2026-088".into(),
                category: "Yuran Siswa".into(),
                is_student_fee: true,
                student_name: "Ahmad Fauzi".into(),
            },
            raw_text: "RESIT YURAN PENGAJIAN\nMadrasah Al-Hikmah\nTarikh: 27 Nov 2026\nNo. Resit: MAH-2026-088\nNama Murid: Ahmad Fauzi\nKelas: 4A\nJumlah Bayar: RM 150.00".into(),
            source: ExtractionSource::PdfDigital,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder: PathBuf::new(),
            target_dir: PathBuf::new(),
            selected: false,
            status: ItemStatus::Renamed,
            wa_sent_to: Some("Ustaz Mahmud".into()),
            mali_synced: Some("Fiş Mali #512".into()),
            file_sha256: "a1b2c3d40007".into(),
            duplicate_of: None,
        },
    ];
    app.selected_item_id = Some(1);
    app.recompute_targets();
}

fn configure_demo_waha(app: &mut ResitRapihApp) {
    app.config.waha.base_url = "https://waha.madrasah.example.com".to_string();
    app.config.waha.session = "default".to_string();
    app.config.waha.api_key = "waha_live_demo_key_hidden".to_string();
    app.config.waha.auto_prompt_after_rename = true;
    app.config.waha.humanize_typing = true;
    app.config.teachers = vec![
        TeacherContact {
            name: "Ustaz Mahmud".to_string(),
            phone: "+60123456789".to_string(),
            student_keywords: "Ahmad Fauzi, Kelas 4A".to_string(),
        },
        TeacherContact {
            name: "Ustazah Fatimah".to_string(),
            phone: "081234567890".to_string(),
            student_keywords: "Siti Aisyah, Kelas 3B".to_string(),
        },
        TeacherContact {
            name: "Grup Wali Kelas 4A".to_string(),
            phone: "120363041234567890@g.us".to_string(),
            student_keywords: "Tahfiz, Asrama".to_string(),
        },
    ];
    app.config.guardian_mappings = vec![
        GuardianMapping {
            sender_keyword: "HENDRA WIJAYA".to_string(),
            student_name: "Siti Aisyah".to_string(),
            class_or_note: "Kelas 3B".to_string(),
        },
        GuardianMapping {
            sender_keyword: "MOHD FAIZAL".to_string(),
            student_name: "Ahmad Fauzi".to_string(),
            class_or_note: "Kelas 4A".to_string(),
        },
    ];
    app.waha_test_state = WahaTestState::Ok(
        "Terhubung: Sesi 'default' aktif (WORKING) - Akun: Bendahara Madrasah".to_string(),
    );

    let now = now_epoch_secs();
    app.waha_ledger.sent_timestamps = vec![
        now.saturating_sub(1800),
        now.saturating_sub(1200),
        now.saturating_sub(420),
    ];
    app.waha_ledger.records = vec![
        WahaHistoryEntry {
            id: "demo_1".into(),
            timestamp: "2026-11-27 09:12:04".into(),
            epoch_secs: now.saturating_sub(1800),
            file_path: PathBuf::from(
                r"C:\Users\Admin\Documents\Struk_Nov_2026\Yuran Siswa\2026-11\2026-11-27_MadrasahAlHikmah_RM150.pdf",
            ),
            filename: "2026-11-27_MadrasahAlHikmah_RM150.pdf".into(),
            file_sha256: "a1b2c3d40007".into(),
            student_name: "Ahmad Fauzi".into(),
            amount: "RM150".into(),
            date: "2026-11-27".into(),
            recipient_name: "Ustaz Mahmud".into(),
            chat_id: "60123456789@c.us".into(),
            caption: "Assalamualaikum Ustaz Mahmud, resit yuran Ahmad Fauzi.".into(),
            status: WahaHistoryStatus::Sent {
                msg_id: "true_60123456789@c.us_3EB0A1".into(),
            },
        },
        WahaHistoryEntry {
            id: "demo_2".into(),
            timestamp: "2026-11-27 09:20:41".into(),
            epoch_secs: now.saturating_sub(420),
            file_path: PathBuf::from(
                r"C:\Users\Admin\Documents\Struk_Nov_2026\Yuran Siswa\2026-11\2026-11-27_SDITAlAzhar_Rp750000.jpg",
            ),
            filename: "2026-11-27_SDITAlAzhar_Rp750000.jpg".into(),
            file_sha256: "b2c3d4e50008".into(),
            student_name: "Siti Aisyah".into(),
            amount: "Rp750000".into(),
            date: "2026-11-27".into(),
            recipient_name: "Ustazah Fatimah".into(),
            chat_id: "6281234567890@c.us".into(),
            caption: "Bismillah, Assalamualaikum Ustazah Fatimah, resit SPP Siti Aisyah.".into(),
            status: WahaHistoryStatus::Sent {
                msg_id: "true_6281234567890@c.us_3EB0B4".into(),
            },
        },
        WahaHistoryEntry {
            id: "demo_3".into(),
            timestamp: "2026-11-27 09:25:10".into(),
            epoch_secs: now.saturating_sub(90),
            file_path: PathBuf::from(
                r"C:\Users\Admin\Documents\Struk_Nov_2026\Yuran Siswa\2026-11\2026-11-27_TahfizDarulQuran_Rp500000.pdf",
            ),
            filename: "2026-11-27_TahfizDarulQuran_Rp500000.pdf".into(),
            file_sha256: "c3d4e5f60009".into(),
            student_name: "Muhammad Bilal".into(),
            amount: "Rp500000".into(),
            date: "2026-11-27".into(),
            recipient_name: "Grup Wali Kelas 4A".into(),
            chat_id: "120363041234567890@g.us".into(),
            caption: "Assalamualaikum wr. wb. Grup Wali Kelas 4A, resit yuran Muhammad Bilal."
                .into(),
            status: WahaHistoryStatus::PendingRetry {
                reason: "Batas aman per menit tercapai (6/6), disimpan ke Antrean Tertunda".into(),
            },
        },
    ];
}

fn configure_demo_mali(app: &mut ResitRapihApp) {
    app.config.mali.enabled = true;
    app.config.mali.base_url = "https://mali.makeapp.biz.id".to_string();
    app.config.mali.api_token = "mali_rr_demo_live_token_hidden_2026".to_string();
    app.config.mali.auto_push_after_rename = true;
    app.config.mali.push_bills_as_draft = true;
    app.config.mali.backup_gdrive = true;
    app.config.mali.post_mode = MaliPostMode::CreateFis;
    app.config.mali.wa_mode = MaliWaMode::ViaMaliServer;
    app.config.mali.default_cash_code = "102.01.01".to_string();
    app.config.mali.last_sync_summary =
        "Tersinkron: 42 murid · 3 guru · 2 wali · 3 akun kas/bank".to_string();
    app.config.mali.cached_cash_accounts = vec![
        MaliCashAccount {
            code: "102.01.01".to_string(),
            name: "MAYBANK".to_string(),
        },
        MaliCashAccount {
            code: "100.01".to_string(),
            name: "KASA RM".to_string(),
        },
        MaliCashAccount {
            code: "102.01.02".to_string(),
            name: "CIMB ISLAMIC".to_string(),
        },
    ];
    app.config.mali.cached_students = (1..=42)
        .map(|i| MaliStudentCache {
            id: i,
            name: if i == 1 {
                "Ahmad Fauzi".to_string()
            } else {
                format!("Murid Demo {i:02}")
            },
            guardian: "Ustaz Mahmud".to_string(),
            teacher_id: Some(1),
            monthly_fee_sen: 15000,
            egitim_fee_sen: 30000,
        })
        .collect();
    app.mali_state = MaliStatusState::Ok(
        "Terhubung ke Mali v1.2 (akun: bendahara) · WAHA Server: Aktif · Google Drive: Aktif"
            .to_string(),
    );
}

struct ShotHarness {
    inner: ResitRapihApp,
    stage: usize,
    frames_in_stage: usize,
    waiting_shot: bool,
    out_dir: PathBuf,
}

impl ShotHarness {
    fn configure_stage(&mut self) {
        match self.stage {
            0 => {
                // Stage 0: Loaded Light theme ("Kertas Struk") + Inspector open + Live Totals + Duplicate pill + Mali badge
                self.inner.config.theme = ThemeMode::Light;
                self.inner.settings_open = false;
                self.inner.waha_modal.open = false;
                configure_demo_waha(&mut self.inner);
                configure_demo_mali(&mut self.inner);
                populate_demo_items(&mut self.inner);
            }
            1 => {
                // Stage 1: Loaded Dark theme ("Meja Malam") + Inspector open
                self.inner.config.theme = ThemeMode::Dark;
                self.inner.settings_open = false;
                self.inner.waha_modal.open = false;
            }
            2 => {
                // Stage 2: Settings modal Tab 2 (OCR & AI Vision) in Light theme
                self.inner.config.theme = ThemeMode::Light;
                self.inner.waha_modal.open = false;
                self.inner.settings_tab = SettingsTab::OcrAndAi;
                self.inner.settings_open = true;
            }
            3 => {
                // Stage 3: Empty state dropzone in Light theme (with Tempel Clipboard)
                self.inner.config.theme = ThemeMode::Light;
                self.inner.settings_open = false;
                self.inner.waha_modal.open = false;
                self.inner.items.clear();
                self.inner.selected_item_id = None;
                self.inner.active_folder = None;
            }
            4 => {
                // Stage 4: Post-rename "Kirim Resit Yuran ke Guru via WAHA" modal with Anti-Ban banner
                self.inner.config.theme = ThemeMode::Light;
                self.inner.settings_open = false;
                configure_demo_waha(&mut self.inner);
                configure_demo_mali(&mut self.inner);
                populate_demo_items(&mut self.inner);
                self.inner.selected_item_id = Some(7);
                self.inner.open_waha_send_modal_for_items(&[7]);
            }
            5 => {
                // Stage 5: Settings modal Tab 3 (WAHA & Anti-Ban + Daftar Guru + Pemetaan Wali)
                self.inner.config.theme = ThemeMode::Light;
                self.inner.waha_modal.open = false;
                configure_demo_waha(&mut self.inner);
                self.inner.settings_tab = SettingsTab::WahaAndTeachers;
                self.inner.settings_open = true;
            }
            6 => {
                // Stage 6: Settings modal Tab 1 (Folder & Ekspor + Explorer context menu)
                self.inner.config.theme = ThemeMode::Light;
                self.inner.waha_modal.open = false;
                self.inner.settings_tab = SettingsTab::FolderAndArchive;
                self.inner.settings_open = true;
            }
            7 => {
                // Stage 7: Settings modal Tab 4 (Riwayat WAHA & Anti-Ban Health)
                self.inner.config.theme = ThemeMode::Light;
                self.inner.waha_modal.open = false;
                configure_demo_waha(&mut self.inner);
                self.inner.settings_tab = SettingsTab::WahaHistory;
                self.inner.settings_open = true;
            }
            8 => {
                // Stage 8: Settings modal Tab 5 (Integrasi Mali)
                self.inner.config.theme = ThemeMode::Light;
                self.inner.waha_modal.open = false;
                configure_demo_waha(&mut self.inner);
                configure_demo_mali(&mut self.inner);
                self.inner.settings_tab = SettingsTab::MaliIntegration;
                self.inner.settings_open = true;
            }
            9 => {
                // Stage 9: Frosted Glass Dark Blur ("Kaca Malam") with Inspector open on student fee item #7
                self.inner.config.theme = ThemeMode::DarkBlur;
                self.inner.config.glass_opacity_pct = 78;
                self.inner.config.reduced_motion = false;
                self.inner.settings_open = false;
                self.inner.waha_modal.open = false;
                configure_demo_waha(&mut self.inner);
                configure_demo_mali(&mut self.inner);
                populate_demo_items(&mut self.inner);
                self.inner.selected_item_id = Some(7);
            }
            _ => {}
        }
    }

    fn stage_filename(&self) -> &'static str {
        match self.stage {
            0 => "resit-rapih-light.png",
            1 => "resit-rapih-dark.png",
            2 => "resit-rapih-settings.png",
            3 => "resit-rapih-empty.png",
            4 => "resit-rapih-waha-send.png",
            5 => "resit-rapih-waha-settings.png",
            6 => "resit-rapih-folders.png",
            7 => "resit-rapih-waha-history.png",
            8 => "resit-rapih-mali-sync.png",
            _ => "resit-rapih-glass-blur.png",
        }
    }
}

impl eframe::App for ShotHarness {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_pixels_per_point(1.25);
        if self.frames_in_stage == 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(egui::pos2(6.0, 6.0)));
        }

        let captured: Option<Arc<egui::ColorImage>> = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(Arc::clone(image))
                } else {
                    None
                }
            })
        });

        if let Some(img) = captured {
            let w = img.size[0] as u32;
            let h = img.size[1] as u32;
            let path = self.out_dir.join(self.stage_filename());
            if let Some(rgba) = RgbaImage::from_raw(w, h, img.as_raw().to_vec()) {
                rgba.save(&path).expect("save screenshot png");
                println!("Saved screenshot: {} ({}x{})", path.display(), w, h);
            }
            self.stage += 1;
            self.frames_in_stage = 0;
            self.waiting_shot = false;
            if self.stage >= 10 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            self.configure_stage();
            ctx.clear_animations();
        }

        self.inner.render_ui(ctx);
        self.frames_in_stage += 1;

        if !self.waiting_shot && self.frames_in_stage >= 6 {
            self.waiting_shot = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
}

fn main() -> eframe::Result<()> {
    let out_dir = PathBuf::from("/data/exe/resit-rapih/docs");
    std::fs::create_dir_all(&out_dir).unwrap();

    let tmp_dir = std::env::temp_dir().join("resit_rapih_shot_cfg");
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let cfg_path = tmp_dir.join("config.json");
    let hist_path = tmp_dir.join("undo_history.json");
    let mut seed_hist = resit_rapih::renamer::UndoHistory::default();
    seed_hist.push_batch(vec![
        resit_rapih::renamer::UndoEntry {
            from_path: PathBuf::from("a.pdf"),
            to_path: PathBuf::from("b.pdf"),
        };
        4
    ]);
    let _ = seed_hist.save_to(&hist_path);

    let viewport = egui::ViewportBuilder::default()
        .with_title("ResitRapih - Pengatur Nama Struk & Tagihan")
        .with_inner_size([1480.0, 920.0])
        .with_icon(generate_app_icon());

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ResitRapih",
        options,
        Box::new(move |cc| {
            resit_rapih::lucian_ui::install_fonts(&cc.egui_ctx);
            let inner = ResitRapihApp::new_for_test(AppConfig::default(), cfg_path, hist_path);
            let mut harness = ShotHarness {
                inner,
                stage: 0,
                frames_in_stage: 0,
                waiting_shot: false,
                out_dir,
            };
            harness.configure_stage();
            Ok(Box::new(harness))
        }),
    )
}
