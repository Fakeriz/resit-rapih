use crate::config::{
    AiProvider, AntiBanPreset, AppConfig, GuardianMapping, MaliPostMode, MaliWaMode, OcrMode,
    TeacherContact, ThemeMode, DEFAULT_MALI_BASE_URL, DEFAULT_SUBFOLDER_TEMPLATE,
    DEFAULT_WAHA_CAPTION_TEMPLATE, MAX_GLASS_OPACITY_PCT, MIN_GLASS_OPACITY_PCT,
};
use crate::duplicates::{detect_duplicates, DuplicateCandidate};
use crate::exporter::{
    export_rekap_csv, export_rekap_xlsx, update_auto_recap, RekapRow, AUTO_RECAP_XLSX_NAME,
};
use crate::extractor::{
    compute_file_sha256, extract_document, ExtractionOutcome, ExtractionSource, ThumbnailData,
};
use crate::lucian_ui::{
    file_type_tag, install_fonts, mono, mono_font, paint_avatar, paint_brand_mark,
    paint_dashed_rounded_rect, paint_glass_specular_edge, paint_hairline, paint_icon,
    paint_mini_doc_badge, paint_progress_ring, regular, regular_font, ux_checkbox,
    ux_day_night_switch, ux_file_type_badge, ux_floating_toast, ux_icon_button, ux_kbd_badge,
    ux_kv_tile, ux_modal, ux_radio, ux_segmented_tabs, ux_status_pill, ux_switch,
    ux_teacher_picker, SegTab, ToastKind, ToastState, UxButton, UxIcon, UxModalConfig, UxTokens,
};
use crate::mali_sync::{
    apply_mali_student_cache, fetch_mali_bootstrap, is_rm_currency, merge_bootstrap_into_config,
    push_item_to_mali, test_mali_connection, MaliBootstrapPayload, MaliPushJob, MaliPushOutcome,
};
use crate::parser::{
    format_currency_total, match_teacher_index_with_guardians, parse_currency_and_value,
    ParsedReceipt,
};
use crate::platform::{self, BackdropMode, ClipboardPayload};
use crate::renamer::{
    execute_renames, format_subfolder_display, is_already_in_target_location,
    render_target_filename, render_target_subfolder, resolve_batch_targets, undo_last_batch,
    UndoHistory,
};
use crate::waha::{
    execute_waha_batch_safe, normalize_wa_chat_id, now_epoch_secs, render_waha_caption,
    test_waha_connection, WahaBatchEvent, WahaBatchJob, WahaBatchReport, WahaHistoryStatus,
    WahaJobOutcome, WahaLedger, WahaSendOptions,
};
use crate::watcher::{is_supported_receipt_file, FolderWatcher, RecentRenames};
use chrono::Local;
use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, Order, Pos2,
    Rect, Sense, Stroke, StrokeKind, TextFormat, Vec2,
};
use egui_extras::{Column, TableBuilder};
use raw_window_handle::HasWindowHandle;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

const TEMPLATE_PRESETS: &[(&str, &str)] = &[
    ("Tanggal_Vendor_Total", "{date}_{vendor}_{amount}"),
    (
        "Tanggal_Kategori_Siswa_Total",
        "{date}_{category}_{student}_{amount}",
    ),
    (
        "Kategori_Tanggal_Vendor_Total",
        "{category}_{date}_{vendor}_{amount}",
    ),
    (
        "Tanggal_NoResit_Vendor_Total",
        "{date}_{invoice}_{vendor}_{amount}",
    ),
    (
        "Tahun-Bulan_Vendor_Total",
        "{year}-{month}_{vendor}_{amount}",
    ),
];

const SUBFOLDER_PRESETS: &[(&str, &str)] = &[
    (
        "Kategori / Tahun-Bulan (Default)",
        "{category}/{year}-{month}",
    ),
    ("Tahun-Bulan / Kategori", "{year}-{month}/{category}"),
    ("Kategori Saja", "{category}"),
    ("Tahun / Bulan", "{year}/{year}-{month}"),
    ("Kategori / Nama Siswa", "{category}/{student}"),
    ("Vendor / Tahun", "{vendor}/{year}"),
];

const CATEGORIES: &[&str] = &[
    "Yuran Siswa",
    "Belanja",
    "Listrik",
    "Internet",
    "Air",
    "BBM",
    "Makan",
    "Transport",
    "Kesehatan",
    "Bank",
    "Lainnya",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemStatus {
    Ready,
    NeedsReview(String),
    AlreadyMatching,
    Renamed,
    Error(String),
}

impl ItemStatus {
    pub fn label(&self) -> &'static str {
        match self {
            ItemStatus::Ready => "Siap",
            ItemStatus::NeedsReview(_) => "Perlu Cek",
            ItemStatus::AlreadyMatching => "Sudah Sesuai",
            ItemStatus::Renamed => "Selesai",
            ItemStatus::Error(_) => "Gagal",
        }
    }

    pub fn is_done(&self) -> bool {
        matches!(self, ItemStatus::AlreadyMatching | ItemStatus::Renamed)
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            ItemStatus::NeedsReview(msg) | ItemStatus::Error(msg) => Some(msg.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Ready,
    NeedsReview,
    Done,
}

impl StatusFilter {
    fn to_index(self) -> usize {
        match self {
            StatusFilter::All => 0,
            StatusFilter::Ready => 1,
            StatusFilter::NeedsReview => 2,
            StatusFilter::Done => 3,
        }
    }

    fn from_index(idx: usize) -> Self {
        match idx {
            1 => StatusFilter::Ready,
            2 => StatusFilter::NeedsReview,
            3 => StatusFilter::Done,
            _ => StatusFilter::All,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    FolderAndArchive,
    OcrAndAi,
    WahaAndTeachers,
    WahaHistory,
    MaliIntegration,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MaliStatusState {
    #[default]
    Idle,
    Working(String),
    Ok(String),
    Err(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WahaTestState {
    #[default]
    Idle,
    Testing,
    Ok(String),
    Err(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WahaItemSendState {
    Pending,
    Sending,
    Sent(String),
    Deferred(String),
    SkippedDuplicate(String),
    Failed(String),
}

pub struct WahaSendEntry {
    pub item_id: u64,
    pub file_path: PathBuf,
    pub filename: String,
    pub file_sha256: String,
    pub parsed: ParsedReceipt,
    pub raw_text: String,
    pub selected: bool,
    pub teacher_idx: Option<usize>,
    pub manual_name: String,
    pub manual_phone: String,
    pub caption: String,
    pub caption_edited: bool,
    pub send_state: WahaItemSendState,
}

#[derive(Default)]
pub struct WahaSendModalState {
    pub open: bool,
    pub entries: Vec<WahaSendEntry>,
    pub active_entry_idx: usize,
    pub sending_in_progress: bool,
    pub sending_done: usize,
    pub sending_total: usize,
    pub sending_label: String,
    pub summary_msg: Option<(bool, String)>,
    pub force_resend: bool,
    open_picker_id: Option<Id>,
    picker_search: String,
}

pub struct QueueItem {
    pub id: u64,
    pub path: PathBuf,
    pub original_name: String,
    pub parsed: ParsedReceipt,
    pub raw_text: String,
    pub source: ExtractionSource,
    pub thumbnail: Option<ThumbnailData>,
    pub texture: Option<egui::TextureHandle>,
    pub target_name: String,
    pub target_subfolder: PathBuf,
    pub target_dir: PathBuf,
    pub selected: bool,
    pub status: ItemStatus,
    pub wa_sent_to: Option<String>,
    pub mali_synced: Option<String>,
    pub file_sha256: String,
    pub duplicate_of: Option<String>,
}

struct ScannedItemMsg {
    path: PathBuf,
    outcome: Result<ExtractionOutcome, String>,
    from_watch: bool,
}

enum WorkerMsg {
    Progress {
        done: usize,
        total: usize,
        current_name: String,
    },
    ItemScanned(Box<ScannedItemMsg>),
    Finished,
}

enum WahaMsg {
    TestResult(Result<String, String>),
    SendProgress {
        from_retry_tab: bool,
        entry_idx: usize,
        done: usize,
        total: usize,
        label: String,
    },
    SendItemResult {
        from_retry_tab: bool,
        entry_idx: usize,
        item_id: u64,
        recipient_label: String,
        outcome: WahaJobOutcome,
    },
    LedgerUpdated(Box<WahaLedger>),
    SendFinished {
        from_retry_tab: bool,
        report: WahaBatchReport,
    },
}

enum MaliMsg {
    PingResult(Result<String, String>),
    BootstrapResult(Result<MaliBootstrapPayload, String>),
    PushItemResult {
        item_id: u64,
        result: Result<MaliPushOutcome, String>,
    },
    PushBatchFinished {
        pushed: usize,
        deduplicated: usize,
        skipped_non_rm: usize,
        skipped_bills: usize,
        failed: usize,
        first_err: Option<String>,
    },
}

struct ScanProgress {
    done: usize,
    total: usize,
    current_name: String,
}

pub struct ResitRapihApp {
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub history_path: PathBuf,
    pub waha_ledger_path: PathBuf,
    pub waha_ledger: WahaLedger,
    pub active_folder: Option<PathBuf>,
    pub items: Vec<QueueItem>,
    pub selected_item_id: Option<u64>,
    pub search_query: String,
    pub status_filter: StatusFilter,
    pub template_editor_open: bool,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub waha_modal: WahaSendModalState,
    pub waha_test_state: WahaTestState,
    pub mali_state: MaliStatusState,
    pub show_mali_token: bool,
    pub mali_push_in_progress: bool,
    explorer_menu_registered: bool,
    show_api_key: bool,
    show_waha_api_key: bool,
    new_alias_from: String,
    new_alias_to: String,
    new_teacher_name: String,
    new_teacher_phone: String,
    new_teacher_keywords: String,
    new_teacher_error: Option<String>,
    new_guardian_sender: String,
    new_guardian_student: String,
    new_guardian_note: String,
    waha_retry_in_progress: bool,
    waha_retry_label: String,
    next_id: u64,
    worker_tx: Sender<WorkerMsg>,
    worker_rx: Receiver<WorkerMsg>,
    waha_tx: Sender<WahaMsg>,
    waha_rx: Receiver<WahaMsg>,
    mali_tx: Sender<MaliMsg>,
    mali_rx: Receiver<MaliMsg>,
    scan_progress: Option<ScanProgress>,
    watch_enabled: bool,
    watcher: Option<FolderWatcher>,
    watch_tx: Sender<PathBuf>,
    watch_rx: Receiver<PathBuf>,
    recent_renames: RecentRenames,
    undo_last_count: usize,
    toast: Option<ToastState>,
    fonts_installed: bool,
    theme_applied: Option<(ThemeMode, u8, bool)>,
    backdrop_applied: Option<(BackdropMode, u8)>,
    native_blur_active: bool,
    // OS blur needs a transparent surface; only the glow fallback creates one (wgpu on DX12 is opaque).
    os_blur_allowed: bool,
}

impl ResitRapihApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_paths(cc, Vec::new())
    }

    pub fn new_with_paths(cc: &eframe::CreationContext<'_>, startup_paths: Vec<PathBuf>) -> Self {
        let config = AppConfig::load();
        let config_path = AppConfig::config_path();
        let history_path = AppConfig::undo_history_path();
        let waha_ledger_path = AppConfig::waha_ledger_path();
        let mut app = Self::build(config, config_path, history_path, waha_ledger_path);
        app.os_blur_allowed = cc.gl.is_some();
        app.ensure_fonts(&cc.egui_ctx);
        app.apply_theme(&cc.egui_ctx);
        app.sync_os_backdrop(cc);
        if !startup_paths.is_empty() {
            if startup_paths.len() == 1 && startup_paths[0].is_dir() {
                app.scan_folder(startup_paths[0].clone(), &cc.egui_ctx);
            } else {
                app.add_files(startup_paths, false, &cc.egui_ctx);
            }
        }
        app
    }

    pub fn new_for_test(config: AppConfig, config_path: PathBuf, history_path: PathBuf) -> Self {
        let waha_ledger_path = config_path.with_file_name("waha_ledger.json");
        Self::build(config, config_path, history_path, waha_ledger_path)
    }

    fn build(
        config: AppConfig,
        config_path: PathBuf,
        history_path: PathBuf,
        waha_ledger_path: PathBuf,
    ) -> Self {
        let (worker_tx, worker_rx) = mpsc::channel();
        let (waha_tx, waha_rx) = mpsc::channel();
        let (mali_tx, mali_rx) = mpsc::channel();
        let (watch_tx, watch_rx) = mpsc::channel();
        let undo_last_count = UndoHistory::load_from(&history_path).last_batch_len();
        let waha_ledger = WahaLedger::load_from(&waha_ledger_path);
        let active_folder = config.last_folder.clone().filter(|p| p.is_dir());
        let explorer_menu_registered = platform::is_explorer_menu_registered();

        Self {
            config,
            config_path,
            history_path,
            waha_ledger_path,
            waha_ledger,
            active_folder,
            items: Vec::new(),
            selected_item_id: None,
            search_query: String::new(),
            status_filter: StatusFilter::All,
            template_editor_open: false,
            settings_open: false,
            settings_tab: SettingsTab::FolderAndArchive,
            waha_modal: WahaSendModalState::default(),
            waha_test_state: WahaTestState::Idle,
            mali_state: MaliStatusState::Idle,
            show_mali_token: false,
            mali_push_in_progress: false,
            explorer_menu_registered,
            show_api_key: false,
            show_waha_api_key: false,
            new_alias_from: String::new(),
            new_alias_to: String::new(),
            new_teacher_name: String::new(),
            new_teacher_phone: String::new(),
            new_teacher_keywords: String::new(),
            new_teacher_error: None,
            new_guardian_sender: String::new(),
            new_guardian_student: String::new(),
            new_guardian_note: String::new(),
            waha_retry_in_progress: false,
            waha_retry_label: String::new(),
            next_id: 1,
            worker_tx,
            worker_rx,
            waha_tx,
            waha_rx,
            mali_tx,
            mali_rx,
            scan_progress: None,
            watch_enabled: false,
            watcher: None,
            watch_tx,
            watch_rx,
            recent_renames: RecentRenames::new(),
            undo_last_count,
            toast: None,
            fonts_installed: false,
            theme_applied: None,
            backdrop_applied: None,
            native_blur_active: false,
            os_blur_allowed: false,
        }
    }

    fn ensure_fonts(&mut self, ctx: &egui::Context) {
        if self.fonts_installed {
            return;
        }
        install_fonts(ctx);
        self.fonts_installed = true;
    }

    fn push_toast(&mut self, kind: ToastKind, message: impl Into<String>, can_undo: bool) {
        self.toast = Some(ToastState {
            kind,
            message: message.into(),
            can_undo,
        });
    }

    pub fn effective_output_root_for(&self, item_path: &Path) -> PathBuf {
        if self.config.organize_into_folders {
            self.config
                .output_root_folder
                .clone()
                .or_else(|| self.active_folder.clone())
                .unwrap_or_else(|| {
                    item_path
                        .parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| PathBuf::from("."))
                })
        } else {
            item_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        }
    }

    fn compute_target_location(
        &self,
        item_path: &Path,
        parsed: &ParsedReceipt,
    ) -> (PathBuf, PathBuf) {
        let root = self.effective_output_root_for(item_path);
        let subfolder = if self.config.organize_into_folders {
            render_target_subfolder(&self.config.subfolder_template, parsed)
        } else {
            PathBuf::new()
        };
        let target_dir = if subfolder.as_os_str().is_empty() {
            root
        } else {
            root.join(&subfolder)
        };
        (subfolder, target_dir)
    }

    pub fn push_test_item(&mut self, path: PathBuf, parsed: ParsedReceipt, raw_text: String) {
        let original_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file.pdf")
            .to_string();
        let id = self.next_id;
        self.next_id += 1;
        let file_sha256 = if path.is_file() {
            compute_file_sha256(&path)
        } else {
            String::new()
        };
        let (target_subfolder, target_dir) = self.compute_target_location(&path, &parsed);
        let item = QueueItem {
            id,
            path,
            original_name,
            parsed,
            raw_text,
            source: ExtractionSource::PdfDigital,
            thumbnail: None,
            texture: None,
            target_name: String::new(),
            target_subfolder,
            target_dir,
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
            mali_synced: None,
            file_sha256,
            duplicate_of: None,
        };
        self.items.push(item);
        self.recompute_targets();
    }

    pub fn build_rekap_rows(&self) -> Vec<RekapRow> {
        self.items
            .iter()
            .map(|item| {
                let status_label = if item.wa_sent_to.is_some() {
                    "Terkirim WA"
                } else if item.duplicate_of.is_some() && !item.status.is_done() {
                    "Duplikat"
                } else {
                    item.status.label()
                };
                RekapRow::from_receipt(
                    &item.parsed,
                    status_label,
                    item.wa_sent_to.as_deref(),
                    &item.original_name,
                    &item.path,
                )
            })
            .collect()
    }

    pub fn maybe_auto_export_recap(&mut self) {
        if !self.config.auto_export_recap || self.items.is_empty() {
            return;
        }
        let Some(root) = self
            .config
            .output_root_folder
            .clone()
            .or_else(|| self.active_folder.clone())
        else {
            return;
        };
        let rows = self.build_rekap_rows();
        if let Err(e) = update_auto_recap(&root, &rows) {
            self.push_toast(
                ToastKind::Error,
                format!("Gagal memperbarui rekap otomatis: {e}"),
                false,
            );
        }
    }

    fn export_rekap_manual(&mut self) {
        if self.items.is_empty() {
            self.push_toast(
                ToastKind::Info,
                "Belum ada data resit di antrean untuk diekspor.",
                false,
            );
            return;
        }
        let default_name = format!("Rekap_Resit_{}.xlsx", Local::now().format("%Y-%m"));
        let start_dir = self
            .config
            .output_root_folder
            .as_deref()
            .or(self.active_folder.as_deref());
        let Some(mut target_path) = platform::pick_save_rekap_file(start_dir, &default_name) else {
            return;
        };
        let ext = target_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext.is_empty() {
            target_path.set_extension("xlsx");
        }
        let rows = self.build_rekap_rows();
        let res = if target_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        {
            export_rekap_csv(&target_path, &rows)
        } else {
            export_rekap_xlsx(&target_path, &rows)
        };
        match res {
            Ok(()) => {
                let name = target_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(AUTO_RECAP_XLSX_NAME);
                self.push_toast(
                    ToastKind::Success,
                    format!("Rekap {} resit berhasil diekspor ke {name}", rows.len()),
                    false,
                );
            }
            Err(e) => self.push_toast(ToastKind::Error, e, false),
        }
    }

    pub fn paste_from_clipboard(&mut self, ctx: &egui::Context) {
        match platform::read_clipboard_payload() {
            Ok(ClipboardPayload::Files(paths)) => {
                let n = paths.len();
                self.add_files(paths, false, ctx);
                self.push_toast(
                    ToastKind::Success,
                    format!("{n} file dari clipboard ditambahkan & sedang dipindai\u{2026}"),
                    false,
                );
            }
            Ok(ClipboardPayload::ImageRgba {
                width,
                height,
                rgba,
            }) => {
                match platform::save_clipboard_image_to_inbox(
                    width,
                    height,
                    rgba,
                    self.active_folder.as_deref(),
                ) {
                    Ok(saved_path) => {
                        self.add_files(vec![saved_path], false, ctx);
                        self.push_toast(
                            ToastKind::Success,
                            "Gambar dari clipboard ditambahkan & sedang dipindai\u{2026}",
                            false,
                        );
                    }
                    Err(e) => self.push_toast(ToastKind::Error, e, false),
                }
            }
            Ok(ClipboardPayload::Empty) => {
                self.push_toast(
                    ToastKind::Info,
                    "Clipboard kosong atau tidak berisi gambar / file struk (PDF, JPG, PNG).",
                    false,
                );
            }
            Err(e) => self.push_toast(ToastKind::Error, e, false),
        }
    }

    pub fn open_waha_send_modal_for_items(&mut self, item_ids: &[u64]) {
        let mut entries = Vec::new();
        for &id in item_ids {
            let Some(item) = self.items.iter().find(|i| i.id == id) else {
                continue;
            };
            let teacher_idx = match_teacher_index_with_guardians(
                &self.config.teachers,
                &item.parsed,
                &item.raw_text,
                &self.config.guardian_mappings,
            );
            let teacher_name = teacher_idx
                .and_then(|idx| self.config.teachers.get(idx))
                .map(|t| t.name.as_str())
                .unwrap_or("");
            let caption = render_waha_caption(
                &self.config.waha.caption_template,
                teacher_name,
                &item.parsed,
                &item.original_name,
            );
            entries.push(WahaSendEntry {
                item_id: item.id,
                file_path: item.path.clone(),
                filename: item.original_name.clone(),
                file_sha256: item.file_sha256.clone(),
                parsed: item.parsed.clone(),
                raw_text: item.raw_text.clone(),
                selected: true,
                teacher_idx,
                manual_name: String::new(),
                manual_phone: String::new(),
                caption,
                caption_edited: false,
                send_state: WahaItemSendState::Pending,
            });
        }

        if entries.is_empty() {
            return;
        }

        self.waha_modal = WahaSendModalState {
            open: true,
            entries,
            active_entry_idx: 0,
            sending_in_progress: false,
            sending_done: 0,
            sending_total: 0,
            sending_label: String::new(),
            summary_msg: None,
            force_resend: false,
            open_picker_id: None,
            picker_search: String::new(),
        };
    }

    fn save_config(&mut self) {
        if let Err(e) = self.config.save_to(&self.config_path) {
            self.push_toast(ToastKind::Error, e, false);
        }
    }

    fn effective_theme(&self) -> ThemeMode {
        if self.config.reduced_motion {
            self.config.theme.with_blur(false)
        } else {
            self.config.theme
        }
    }

    fn sync_os_backdrop<W: HasWindowHandle>(&mut self, window: &W) {
        let mode = BackdropMode::from_theme(
            self.config.theme,
            self.config.reduced_motion || !self.os_blur_allowed,
        );
        let pct = self.config.clamped_glass_opacity_pct();
        if self.backdrop_applied == Some((mode, pct)) {
            return;
        }
        self.native_blur_active = platform::sync_window_backdrop(window, mode, pct);
        self.backdrop_applied = Some((mode, pct));
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let pct = self.config.clamped_glass_opacity_pct();
        let key = (self.config.theme, pct, self.config.reduced_motion);
        if self.theme_applied == Some(key) {
            return;
        }
        let eff_theme = self.effective_theme();
        let t = UxTokens::for_ctx_with_opacity(ctx, eff_theme, pct);
        if !t.has_semibold_font {
            ctx.request_repaint();
        }
        let mut visuals = if eff_theme.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        visuals.window_fill = t.surface;
        visuals.panel_fill = t.page;
        visuals.faint_bg_color = t.surface_2;
        visuals.extreme_bg_color = if t.is_dark { t.surface_2 } else { t.surface };
        visuals.override_text_color = Some(t.ink);
        visuals.selection.bg_fill = t.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, t.accent);
        visuals.hyperlink_color = t.accent;
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.menu_corner_radius = CornerRadius::same(12);
        visuals.window_stroke = Stroke::new(1.0_f32, t.line_2);

        visuals.widgets.noninteractive.bg_fill = t.surface;
        visuals.widgets.noninteractive.weak_bg_fill = t.surface_2;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.line);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.ink);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

        visuals.widgets.inactive.bg_fill = if t.is_dark { t.surface_2 } else { t.surface };
        visuals.widgets.inactive.weak_bg_fill = t.surface_2;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.line_2);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.ink);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

        visuals.widgets.hovered.bg_fill = t.surface_2;
        visuals.widgets.hovered.weak_bg_fill = t.surface_3;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.ink);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

        visuals.widgets.active.bg_fill = t.accent;
        visuals.widgets.active.weak_bg_fill = t.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent_hover);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, t.accent_ink);
        visuals.widgets.active.corner_radius = CornerRadius::same(7);

        visuals.widgets.open.bg_fill = t.surface_2;
        visuals.widgets.open.weak_bg_fill = t.surface_2;
        visuals.widgets.open.bg_stroke = Stroke::new(1.2_f32, t.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, t.ink);
        visuals.widgets.open.corner_radius = CornerRadius::same(7);

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 6.0);
        style.spacing.indent = 14.0;
        style.spacing.interact_size.y = 26.0;
        ctx.set_style(style);

        self.theme_applied = Some(key);
    }

    fn scan_folder(&mut self, dir: PathBuf, ctx: &egui::Context) {
        let mut files = match collect_receipt_files(&dir, self.config.scan_subfolders, 4) {
            Ok(list) => list,
            Err(e) => {
                self.push_toast(
                    ToastKind::Error,
                    format!("Gagal membaca folder {}: {e}", dir.display()),
                    false,
                );
                return;
            }
        };
        files.sort();
        self.active_folder = Some(dir.clone());
        self.config.last_folder = Some(dir.clone());
        self.save_config();

        if self.watch_enabled {
            self.restart_watcher();
        }

        self.items.clear();
        self.selected_item_id = None;

        if files.is_empty() {
            self.push_toast(
                ToastKind::Info,
                "Tidak ada file PDF, JPG, atau PNG di folder ini.",
                false,
            );
            return;
        }

        self.toast = None;
        self.spawn_scan_worker(files, false, ctx);
    }

    fn add_files(&mut self, paths: Vec<PathBuf>, from_watch: bool, ctx: &egui::Context) {
        let mut to_scan = Vec::new();
        let existing: HashSet<PathBuf> = self.items.iter().map(|i| i.path.clone()).collect();

        for path in paths {
            if path.is_dir() {
                if let Ok(found) = collect_receipt_files(&path, self.config.scan_subfolders, 4) {
                    for p in found {
                        if !existing.contains(&p) {
                            to_scan.push(p);
                        }
                    }
                }
                if self.active_folder.is_none() {
                    self.active_folder = Some(path);
                }
            } else if path.is_file()
                && is_supported_receipt_file(&path)
                && !existing.contains(&path)
            {
                if self.active_folder.is_none() {
                    self.active_folder = path.parent().map(Path::to_path_buf);
                }
                to_scan.push(path);
            }
        }

        if to_scan.is_empty() {
            if !from_watch {
                self.push_toast(
                    ToastKind::Info,
                    "Tidak ada file baru berformat PDF, JPG, atau PNG untuk ditambahkan.",
                    false,
                );
            }
            return;
        }

        to_scan.sort();
        self.spawn_scan_worker(to_scan, from_watch, ctx);
    }

    fn spawn_scan_worker(&mut self, files: Vec<PathBuf>, from_watch: bool, ctx: &egui::Context) {
        let total = files.len();
        self.scan_progress = Some(ScanProgress {
            done: 0,
            total,
            current_name: files
                .first()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string(),
        });

        let tx = self.worker_tx.clone();
        let cfg = self.config.clone();
        let repaint_ctx = ctx.clone();

        thread::spawn(move || {
            for (idx, path) in files.into_iter().enumerate() {
                let current_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let _ = tx.send(WorkerMsg::Progress {
                    done: idx,
                    total,
                    current_name,
                });
                repaint_ctx.request_repaint();

                let outcome = extract_document(&path, &cfg);
                let _ = tx.send(WorkerMsg::ItemScanned(Box::new(ScannedItemMsg {
                    path,
                    outcome,
                    from_watch,
                })));
                repaint_ctx.request_repaint();
            }
            let _ = tx.send(WorkerMsg::Finished);
            repaint_ctx.request_repaint();
        });
    }

    fn poll_background_events(&mut self, ctx: &egui::Context) {
        let mut watched_paths = Vec::new();
        while let Ok(path) = self.watch_rx.try_recv() {
            watched_paths.push(path);
        }
        if !watched_paths.is_empty() {
            self.add_files(watched_paths, true, ctx);
        }

        let mut changed = false;
        let mut auto_rename_ids = Vec::new();

        while let Ok(msg) = self.worker_rx.try_recv() {
            match msg {
                WorkerMsg::Progress {
                    done,
                    total,
                    current_name,
                } => {
                    self.scan_progress = Some(ScanProgress {
                        done,
                        total,
                        current_name,
                    });
                }
                WorkerMsg::ItemScanned(scanned_box) => {
                    let scanned = *scanned_box;
                    let original_name = scanned
                        .path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("dokumen")
                        .to_string();
                    let id = self.next_id;
                    self.next_id += 1;

                    let item = match scanned.outcome {
                        Ok(out) => {
                            let (target_subfolder, target_dir) =
                                self.compute_target_location(&scanned.path, &out.parsed);
                            let status = Self::evaluate_item_status(
                                &original_name,
                                &out.parsed,
                                &self.config.template,
                                out.warning.as_deref(),
                                &scanned.path,
                                &target_dir,
                            );
                            let selected = matches!(status, ItemStatus::Ready);
                            QueueItem {
                                id,
                                path: scanned.path,
                                original_name,
                                parsed: out.parsed,
                                raw_text: out.raw_text,
                                source: out.source,
                                thumbnail: out.thumbnail,
                                texture: None,
                                target_name: String::new(),
                                target_subfolder,
                                target_dir,
                                selected,
                                status,
                                wa_sent_to: None,
                                mali_synced: None,
                                file_sha256: out.file_sha256,
                                duplicate_of: None,
                            }
                        }
                        Err(err) => {
                            let target_dir = scanned
                                .path
                                .parent()
                                .map(Path::to_path_buf)
                                .unwrap_or_else(|| PathBuf::from("."));
                            QueueItem {
                                id,
                                path: scanned.path,
                                original_name,
                                parsed: ParsedReceipt::default(),
                                raw_text: String::new(),
                                source: ExtractionSource::FallbackOnly,
                                thumbnail: None,
                                texture: None,
                                target_name: String::new(),
                                target_subfolder: PathBuf::new(),
                                target_dir,
                                selected: false,
                                status: ItemStatus::Error(err),
                                wa_sent_to: None,
                                mali_synced: None,
                                file_sha256: String::new(),
                                duplicate_of: None,
                            }
                        }
                    };

                    if scanned.from_watch
                        && self.config.auto_rename_on_watch
                        && matches!(item.status, ItemStatus::Ready)
                    {
                        auto_rename_ids.push(id);
                    }

                    if let Some(pos) = self.items.iter().position(|i| i.path == item.path) {
                        self.items[pos] = item;
                    } else {
                        self.items.push(item);
                    }
                    changed = true;
                }
                WorkerMsg::Finished => {
                    self.scan_progress = None;
                    changed = true;
                }
            }
        }

        if changed {
            self.recompute_targets();
        }

        if !auto_rename_ids.is_empty() {
            let indices: Vec<usize> = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| auto_rename_ids.contains(&item.id))
                .map(|(i, _)| i)
                .collect();
            if !indices.is_empty() {
                self.rename_indices(&indices, Some(ctx));
            }
        }

        while let Ok(msg) = self.waha_rx.try_recv() {
            match msg {
                WahaMsg::TestResult(res) => {
                    self.waha_test_state = match res {
                        Ok(ok_msg) => WahaTestState::Ok(ok_msg),
                        Err(err_msg) => WahaTestState::Err(err_msg),
                    };
                }
                WahaMsg::LedgerUpdated(updated) => {
                    self.waha_ledger = *updated;
                }
                WahaMsg::SendProgress {
                    from_retry_tab,
                    entry_idx,
                    done,
                    total,
                    label,
                } => {
                    if from_retry_tab {
                        self.waha_retry_in_progress = true;
                        self.waha_retry_label = label;
                    } else {
                        self.waha_modal.sending_in_progress = true;
                        self.waha_modal.sending_done = done;
                        self.waha_modal.sending_total = total;
                        self.waha_modal.sending_label = label;
                        if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                            entry.send_state = WahaItemSendState::Sending;
                        }
                    }
                }
                WahaMsg::SendItemResult {
                    from_retry_tab,
                    entry_idx,
                    item_id,
                    recipient_label,
                    outcome,
                } => match outcome {
                    WahaJobOutcome::Sent(ok_detail) => {
                        if !from_retry_tab {
                            if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                                entry.send_state = WahaItemSendState::Sent(ok_detail);
                                entry.selected = false;
                            }
                        }
                        if item_id > 0 {
                            if let Some(item) = self.items.iter_mut().find(|i| i.id == item_id) {
                                item.wa_sent_to = Some(recipient_label);
                            }
                        }
                    }
                    WahaJobOutcome::Deferred(reason) => {
                        if !from_retry_tab {
                            if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                                entry.send_state = WahaItemSendState::Deferred(reason);
                            }
                        }
                    }
                    WahaJobOutcome::SkippedDuplicate(reason) => {
                        if !from_retry_tab {
                            if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                                entry.send_state = WahaItemSendState::SkippedDuplicate(reason);
                            }
                        }
                    }
                    WahaJobOutcome::Failed(err_msg) => {
                        if !from_retry_tab {
                            if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                                entry.send_state = WahaItemSendState::Failed(err_msg);
                            }
                        }
                    }
                },
                WahaMsg::SendFinished {
                    from_retry_tab,
                    report,
                } => {
                    if from_retry_tab {
                        self.waha_retry_in_progress = false;
                        self.waha_retry_label.clear();
                        let summary = format!(
                            "Kirim ulang selesai: {} terkirim, {} tertunda, {} gagal.",
                            report.sent, report.deferred, report.failed
                        );
                        let kind = if report.failed > 0 {
                            ToastKind::Error
                        } else if report.sent > 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Info
                        };
                        self.push_toast(kind, summary, false);
                    } else {
                        self.waha_modal.sending_in_progress = false;
                        self.waha_modal.sending_done = self.waha_modal.sending_total;
                        if report.failed == 0
                            && report.deferred == 0
                            && report.skipped_duplicate == 0
                            && report.sent > 0
                        {
                            let msg = format!(
                                "Berhasil mengirim {} resit ke Guru via WAHA.",
                                report.sent
                            );
                            self.waha_modal.summary_msg = Some((true, msg.clone()));
                            self.push_toast(ToastKind::Success, msg, false);
                        } else {
                            let mut parts = Vec::new();
                            if report.sent > 0 {
                                parts.push(format!("terkirim {}", report.sent));
                            }
                            if report.deferred > 0 {
                                parts.push(format!(
                                    "tertunda {} (cek tab Riwayat WAHA)",
                                    report.deferred
                                ));
                            }
                            if report.skipped_duplicate > 0 {
                                parts.push(format!(
                                    "dilewati {} (baru dikirim <10 mnt)",
                                    report.skipped_duplicate
                                ));
                            }
                            if report.failed > 0 {
                                parts.push(format!("gagal {}", report.failed));
                            }
                            let msg = format!("Ringkasan WAHA: {}.", parts.join(", "));
                            let is_ok = report.failed == 0 && report.sent > 0;
                            self.waha_modal.summary_msg = Some((is_ok, msg.clone()));
                            self.push_toast(
                                if report.failed > 0 {
                                    ToastKind::Error
                                } else {
                                    ToastKind::Info
                                },
                                msg,
                                false,
                            );
                        }
                    }

                    if report.sent > 0 {
                        self.maybe_auto_export_recap();
                    }
                }
            }
        }

        while let Ok(msg) = self.mali_rx.try_recv() {
            match msg {
                MaliMsg::PingResult(res) => {
                    self.mali_state = match res {
                        Ok(ok_msg) => MaliStatusState::Ok(ok_msg),
                        Err(err_msg) => MaliStatusState::Err(err_msg),
                    };
                }
                MaliMsg::BootstrapResult(res) => match res {
                    Ok(payload) => {
                        let stats = merge_bootstrap_into_config(&mut self.config, &payload);
                        let mut items_updated = false;
                        for item in &mut self.items {
                            if apply_mali_student_cache(
                                &mut item.parsed,
                                &item.raw_text,
                                &self.config.mali.cached_students,
                            ) {
                                items_updated = true;
                            }
                        }
                        if items_updated {
                            self.recompute_targets();
                        }
                        self.save_config();
                        self.mali_state = MaliStatusState::Ok(stats.summary.clone());
                        self.push_toast(
                            ToastKind::Success,
                            format!("Sinkronisasi Mali selesai: {}", stats.summary),
                            false,
                        );
                    }
                    Err(err_msg) => {
                        self.mali_state = MaliStatusState::Err(err_msg.clone());
                        self.push_toast(ToastKind::Error, err_msg, false);
                    }
                },
                MaliMsg::PushItemResult { item_id, result } => {
                    if let Ok(MaliPushOutcome::Pushed {
                        badge_label,
                        wa_status,
                        ..
                    }) = result
                    {
                        if let Some(item) = self.items.iter_mut().find(|i| i.id == item_id) {
                            item.mali_synced = Some(badge_label);
                            if item.wa_sent_to.is_none() {
                                if wa_status.as_deref() == Some("pending") {
                                    item.wa_sent_to = Some("Antrean WA Mali".to_string());
                                } else if wa_status.as_deref() == Some("sent") {
                                    item.wa_sent_to = Some("WA via Mali".to_string());
                                }
                            }
                        }
                    }
                }
                MaliMsg::PushBatchFinished {
                    pushed,
                    deduplicated,
                    skipped_non_rm,
                    skipped_bills,
                    failed,
                    first_err,
                } => {
                    self.mali_push_in_progress = false;
                    let mut parts = Vec::new();
                    if pushed > 0 {
                        parts.push(format!("{pushed} tercatat"));
                    }
                    if deduplicated > 0 {
                        parts.push(format!("{deduplicated} sudah ada di Mali"));
                    }
                    if skipped_non_rm > 0 {
                        parts.push(format!("{skipped_non_rm} non-RM dilewati"));
                    }
                    if skipped_bills > 0 {
                        parts.push(format!("{skipped_bills} tagihan dilewati"));
                    }
                    if failed > 0 {
                        parts.push(format!("{failed} gagal"));
                    }

                    if failed > 0 {
                        let detail = first_err.unwrap_or_else(|| "Gagal mengirim ke Mali.".into());
                        let msg = if parts.is_empty() {
                            detail
                        } else {
                            format!("Mali ({}): {detail}", parts.join(", "))
                        };
                        self.push_toast(ToastKind::Error, msg, false);
                    } else if pushed > 0 || deduplicated > 0 {
                        self.push_toast(
                            ToastKind::Success,
                            format!("Sinkronisasi ke Mali selesai: {}.", parts.join(", ")),
                            false,
                        );
                    } else if skipped_non_rm > 0 {
                        self.push_toast(
                            ToastKind::Info,
                            format!(
                                "Dokumen non-RM ({skipped_non_rm} file) dilewati karena buku Mali hanya menerima mata uang RM."
                            ),
                            false,
                        );
                    }

                    if pushed > 0 {
                        self.maybe_auto_export_recap();
                    }
                }
            }
        }
    }

    fn evaluate_item_status(
        original_name: &str,
        parsed: &ParsedReceipt,
        template: &str,
        warning: Option<&str>,
        path: &Path,
        target_dir: &Path,
    ) -> ItemStatus {
        let base_target = render_target_filename(template, parsed, path);
        if is_already_in_target_location(path, target_dir, original_name, &base_target) {
            return ItemStatus::AlreadyMatching;
        }

        let mut notes = Vec::new();
        if parsed.vendor.trim().is_empty() {
            notes.push("vendor belum terbaca");
        }
        if template.contains("{amount}") && parsed.amount.trim().is_empty() {
            notes.push("nominal belum terbaca");
        }
        if parsed.date.trim().is_empty() {
            notes.push("tanggal kosong");
        }

        if !notes.is_empty() {
            let mut detail = format!("Perlu cek: {}", notes.join(", "));
            if let Some(w) = warning {
                detail.push_str(&format!(" ({w})"));
            }
            ItemStatus::NeedsReview(detail)
        } else if let Some(w) = warning {
            ItemStatus::NeedsReview(w.to_string())
        } else {
            ItemStatus::Ready
        }
    }

    pub fn recompute_targets(&mut self) {
        let template = self.config.template.clone();
        let organize = self.config.organize_into_folders;
        let subfolder_tpl = self.config.subfolder_template.clone();
        let output_root = self.config.output_root_folder.clone();
        let active_folder = self.active_folder.clone();
        let mut plan_inputs = Vec::with_capacity(self.items.len());

        for item in &mut self.items {
            let root = if organize {
                output_root
                    .clone()
                    .or_else(|| active_folder.clone())
                    .unwrap_or_else(|| {
                        item.path
                            .parent()
                            .map(Path::to_path_buf)
                            .unwrap_or_else(|| PathBuf::from("."))
                    })
            } else {
                item.path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| PathBuf::from("."))
            };
            let subfolder = if organize {
                render_target_subfolder(&subfolder_tpl, &item.parsed)
            } else {
                PathBuf::new()
            };
            let target_dir = if subfolder.as_os_str().is_empty() {
                root
            } else {
                root.join(&subfolder)
            };
            item.target_subfolder = subfolder;
            item.target_dir = target_dir.clone();

            let base = render_target_filename(&template, &item.parsed, &item.path);
            let skip = match &item.status {
                ItemStatus::Renamed | ItemStatus::Error(_) => true,
                _ => {
                    if is_already_in_target_location(
                        &item.path,
                        &target_dir,
                        &item.original_name,
                        &base,
                    ) {
                        item.status = ItemStatus::AlreadyMatching;
                        item.selected = false;
                        true
                    } else {
                        if matches!(item.status, ItemStatus::AlreadyMatching) {
                            item.status = Self::evaluate_item_status(
                                &item.original_name,
                                &item.parsed,
                                &template,
                                None,
                                &item.path,
                                &target_dir,
                            );
                            item.selected = matches!(item.status, ItemStatus::Ready);
                        }
                        false
                    }
                }
            };
            plan_inputs.push((item.path.clone(), target_dir, base, skip));
        }

        let resolved = resolve_batch_targets(&plan_inputs);
        for (item, target) in self.items.iter_mut().zip(resolved) {
            item.target_name = target;
        }

        let dup_candidates: Vec<DuplicateCandidate<'_>> = self
            .items
            .iter()
            .zip(plan_inputs.iter())
            .map(
                |(item, (_, target_dir, base_target, _))| DuplicateCandidate {
                    original_name: &item.original_name,
                    path: &item.path,
                    target_dir,
                    base_target_name: base_target,
                    file_sha256: &item.file_sha256,
                    parsed: &item.parsed,
                },
            )
            .collect();
        let dup_results = detect_duplicates(&dup_candidates);
        for (item, new_dup) in self.items.iter_mut().zip(dup_results) {
            if item.duplicate_of.is_none() && new_dup.is_some() && !item.status.is_done() {
                item.selected = false;
            }
            item.duplicate_of = new_dup;
        }
    }

    pub fn rename_selected(&mut self) {
        self.rename_selected_with_ctx(None);
    }

    fn rename_selected_with_ctx(&mut self, ctx: Option<&egui::Context>) {
        let indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.selected && !item.status.is_done())
            .map(|(idx, _)| idx)
            .collect();

        if indices.is_empty() {
            self.push_toast(
                ToastKind::Info,
                "Tidak ada file terpilih yang siap di-rename.",
                false,
            );
            return;
        }

        self.rename_indices(&indices, ctx);
    }

    fn rename_indices(&mut self, indices: &[usize], ctx: Option<&egui::Context>) {
        self.recompute_targets();

        let mut plan = Vec::new();
        for &idx in indices {
            let Some(item) = self.items.get(idx) else {
                continue;
            };
            let to_path = item.target_dir.join(&item.target_name);
            self.recent_renames.mark(&item.path);
            self.recent_renames.mark(&to_path);
            plan.push((idx, item.path.clone(), to_path));
        }

        let (outcomes, history_err) = execute_renames(&plan, &self.history_path);
        let mut ok_count = 0usize;
        let mut err_msgs = Vec::new();
        let mut renamed_ok_ids = Vec::new();
        let mut renamed_student_fee_ids = Vec::new();

        for outcome in outcomes {
            if let Some(item) = self.items.get_mut(outcome.index) {
                match outcome.result {
                    Ok(()) => {
                        ok_count += 1;
                        self.recent_renames.mark(&outcome.to_path);
                        item.path = outcome.to_path;
                        item.original_name = item
                            .path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&item.target_name)
                            .to_string();
                        item.selected = false;
                        item.status = ItemStatus::Renamed;
                        renamed_ok_ids.push(item.id);
                        if item.parsed.is_student_fee
                            || item.parsed.category.eq_ignore_ascii_case("Yuran Siswa")
                        {
                            renamed_student_fee_ids.push(item.id);
                        }
                    }
                    Err(e) => {
                        item.status = ItemStatus::Error(e.clone());
                        err_msgs.push(format!("{}: {e}", item.original_name));
                    }
                }
            }
        }

        self.undo_last_count = UndoHistory::load_from(&self.history_path).last_batch_len();
        self.recompute_targets();

        if let Some(herr) = history_err {
            err_msgs.push(herr);
        }

        if err_msgs.is_empty() {
            let msg = if self.config.organize_into_folders {
                format!("Berhasil me-rename & mengelompokkan {ok_count} file.")
            } else {
                format!("Berhasil me-rename {ok_count} file.")
            };
            self.push_toast(ToastKind::Success, msg, self.undo_last_count > 0);
        } else {
            self.push_toast(
                ToastKind::Error,
                format!(
                    "Berhasil {ok_count} file, gagal {} file: {}",
                    err_msgs.len(),
                    err_msgs.first().cloned().unwrap_or_default()
                ),
                self.undo_last_count > 0,
            );
        }

        if ok_count > 0 {
            self.maybe_auto_export_recap();
        }

        let mali_auto_push = self.config.mali.enabled
            && self.config.mali.auto_push_after_rename
            && !self.config.mali.api_token.trim().is_empty();
        if mali_auto_push && !renamed_ok_ids.is_empty() {
            self.start_mali_push_items(&renamed_ok_ids, false, ctx);
        }

        // Mutual Double-Send Guard: when Mali server WAHA handles RM student receipts,
        // do not also open the desktop WAHA send modal for those same RM receipts.
        if mali_auto_push && self.config.mali.wa_mode == MaliWaMode::ViaMaliServer {
            renamed_student_fee_ids.retain(|id| {
                self.items
                    .iter()
                    .find(|i| i.id == *id)
                    .is_some_and(|item| !is_rm_currency(&item.parsed.currency, &item.parsed.amount))
            });
        }

        if !renamed_student_fee_ids.is_empty() && self.config.waha.auto_prompt_after_rename {
            self.open_waha_send_modal_for_items(&renamed_student_fee_ids);
        }
    }

    pub fn perform_undo(&mut self) {
        match undo_last_batch(&self.history_path) {
            Ok(report) => {
                let template = self.config.template.clone();
                let organize = self.config.organize_into_folders;
                let subfolder_tpl = self.config.subfolder_template.clone();
                let output_root = self.config.output_root_folder.clone();
                let active_folder = self.active_folder.clone();

                for restored in &report.restored {
                    self.recent_renames.mark(&restored.from_path);
                    self.recent_renames.mark(&restored.to_path);
                    if let Some(item) = self.items.iter_mut().find(|i| i.path == restored.to_path) {
                        item.path = restored.from_path.clone();
                        item.original_name = item
                            .path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        let root = if organize {
                            output_root
                                .clone()
                                .or_else(|| active_folder.clone())
                                .unwrap_or_else(|| {
                                    item.path
                                        .parent()
                                        .map(Path::to_path_buf)
                                        .unwrap_or_else(|| PathBuf::from("."))
                                })
                        } else {
                            item.path
                                .parent()
                                .map(Path::to_path_buf)
                                .unwrap_or_else(|| PathBuf::from("."))
                        };
                        let sub = if organize {
                            render_target_subfolder(&subfolder_tpl, &item.parsed)
                        } else {
                            PathBuf::new()
                        };
                        let target_dir = if sub.as_os_str().is_empty() {
                            root
                        } else {
                            root.join(&sub)
                        };
                        item.status = Self::evaluate_item_status(
                            &item.original_name,
                            &item.parsed,
                            &template,
                            None,
                            &item.path,
                            &target_dir,
                        );
                        item.selected = matches!(item.status, ItemStatus::Ready);
                    }
                }
                self.undo_last_count = UndoHistory::load_from(&self.history_path).last_batch_len();
                self.recompute_targets();

                if report.errors.is_empty() {
                    self.push_toast(
                        ToastKind::Success,
                        format!(
                            "Undo berhasil: {} file dikembalikan ke lokasi dan nama awal.",
                            report.restored.len()
                        ),
                        false,
                    );
                } else {
                    self.push_toast(
                        ToastKind::Error,
                        format!(
                            "Dikembalikan {} file, {} kendala: {}",
                            report.restored.len(),
                            report.errors.len(),
                            report.errors.first().cloned().unwrap_or_default()
                        ),
                        false,
                    );
                }
            }
            Err(e) => {
                self.push_toast(ToastKind::Info, e, false);
            }
        }
    }

    fn set_watcher_enabled(&mut self, enable: bool) {
        if !enable {
            self.watch_enabled = false;
            self.watcher = None;
            self.push_toast(ToastKind::Info, "Auto-Watch dimatikan.", false);
            return;
        }
        let Some(dir) = self.active_folder.clone() else {
            self.watch_enabled = false;
            self.push_toast(
                ToastKind::Info,
                "Pilih folder terlebih dahulu untuk mengaktifkan Auto-Watch.",
                false,
            );
            return;
        };
        match FolderWatcher::start(
            dir.clone(),
            self.watch_tx.clone(),
            self.recent_renames.clone(),
        ) {
            Ok(w) => {
                self.watcher = Some(w);
                self.watch_enabled = true;
                self.push_toast(
                    ToastKind::Success,
                    format!("Auto-Watch aktif memantau {}", dir.display()),
                    false,
                );
            }
            Err(e) => {
                self.watch_enabled = false;
                self.push_toast(ToastKind::Error, e, false);
            }
        }
    }

    fn restart_watcher(&mut self) {
        self.watcher = None;
        if let Some(dir) = self.active_folder.clone() {
            match FolderWatcher::start(dir, self.watch_tx.clone(), self.recent_renames.clone()) {
                Ok(w) => self.watcher = Some(w),
                Err(e) => {
                    self.watch_enabled = false;
                    self.push_toast(ToastKind::Error, e, false);
                }
            }
        }
    }

    fn visible_item_indices(&self) -> Vec<usize> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let status_ok = match self.status_filter {
                    StatusFilter::All => true,
                    StatusFilter::Ready => matches!(item.status, ItemStatus::Ready),
                    StatusFilter::NeedsReview => {
                        matches!(
                            item.status,
                            ItemStatus::NeedsReview(_) | ItemStatus::Error(_)
                        ) || (item.duplicate_of.is_some() && !item.status.is_done())
                    }
                    StatusFilter::Done => item.status.is_done(),
                };
                if !status_ok {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                item.original_name.to_ascii_lowercase().contains(&q)
                    || item.parsed.vendor.to_ascii_lowercase().contains(&q)
                    || item.parsed.amount.to_ascii_lowercase().contains(&q)
                    || item.parsed.date.to_ascii_lowercase().contains(&q)
                    || item.parsed.student_name.to_ascii_lowercase().contains(&q)
                    || item.parsed.category.to_ascii_lowercase().contains(&q)
                    || format_subfolder_display(&item.target_subfolder)
                        .to_ascii_lowercase()
                        .contains(&q)
                    || item.target_name.to_ascii_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn render_ui(&mut self, ctx: &egui::Context) {
        self.ensure_fonts(ctx);
        self.apply_theme(ctx);
        self.poll_background_events(ctx);
        self.handle_shortcuts_and_drop(ctx);

        let eff_theme = self.effective_theme();
        let t =
            UxTokens::for_ctx_with_opacity(ctx, eff_theme, self.config.clamped_glass_opacity_pct());
        if !t.has_semibold_font {
            ctx.request_repaint();
        }
        if t.is_glass && !self.native_blur_active {
            paint_ambient_glass_backdrop(ctx, t.is_dark);
        }
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());

        // 1. Top Command Bar
        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(t.surface)
                    .stroke(Stroke::new(1.0_f32, t.line))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                self.render_top_bar(ui, ctx, &t);
            });

        // 2. Template & Filter Floating Card Strip (full width so template chips stay clean)
        egui::TopBottomPanel::top("workspace_controls_panel")
            .frame(egui::Frame::new().fill(t.page).inner_margin(Margin {
                left: 14,
                right: 14,
                top: 12,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                self.render_template_and_filter_card(ui, &t);
            });

        // 3. Bottom Action Bar
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(t.surface)
                    .stroke(Stroke::new(1.0_f32, t.line))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                self.render_bottom_bar(ui, ctx, &t);
            });

        // 4. Right Inspector Drawer (#273)
        if let Some(sel_id) = self.selected_item_id {
            if self.items.iter().any(|i| i.id == sel_id) {
                egui::SidePanel::right("inspector_panel")
                    .resizable(true)
                    .default_width(306.0)
                    .min_width(296.0)
                    .max_width(440.0)
                    .frame(egui::Frame::new().fill(t.page).inner_margin(Margin {
                        left: 0,
                        right: 14,
                        top: 12,
                        bottom: 12,
                    }))
                    .show(ctx, |ui| {
                        let card_resp = egui::Frame::new()
                            .fill(t.surface)
                            .stroke(Stroke::new(1.0_f32, t.line))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_min_height(ui.available_height());
                                self.render_inspector(ui, ctx, sel_id, &t);
                            });
                        if t.is_glass {
                            paint_glass_specular_edge(
                                ui.painter(),
                                card_resp.response.rect,
                                14,
                                t.glass_highlight,
                            );
                        }
                    });
            } else {
                self.selected_item_id = None;
            }
        }

        // 5. Main Center Workspace
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(t.page).inner_margin(Margin {
                left: 14,
                right: 14,
                top: 12,
                bottom: 12,
            }))
            .show(ctx, |ui| {
                self.render_scan_progress_card(ui, &t);
                if self.items.is_empty() && self.scan_progress.is_none() {
                    self.render_empty_state(ui, ctx, &t, hovering_files);
                } else {
                    self.render_queue_table(ui, &t);
                }
            });

        // 6. Floating Toast Notification (#435) when no modal covers it
        if !self.settings_open && !self.waha_modal.open {
            if let Some(toast) = self.toast.clone() {
                let action = ux_floating_toast(ctx, &toast, 66.0, &t);
                if action.undo {
                    self.perform_undo();
                } else if action.dismiss {
                    self.toast = None;
                }
            }
        }

        // 7. Custom Frameless Settings Modal
        if self.settings_open {
            self.render_settings_modal(ctx, &t);
        }

        // 8. Custom Frameless WAHA Send Modal
        if self.waha_modal.open {
            self.render_waha_send_modal(ctx, &t);
        }

        // 9. Full-window Drag-Hover Overlay (#432)
        if hovering_files && !self.items.is_empty() {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                Order::Foreground,
                Id::new("drop_overlay"),
            ));
            painter.rect_filled(screen, 0.0, t.scrim);

            let box_rect = Rect::from_center_size(screen.center(), Vec2::new(450.0, 200.0));
            painter.rect_filled(box_rect, CornerRadius::same(22), t.surface);
            painter.rect_filled(box_rect, CornerRadius::same(22), t.accent_soft);
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(22),
                Stroke::new(2.0_f32, t.accent),
                StrokeKind::Inside,
            );

            let icon_box =
                Rect::from_center_size(box_rect.center() - Vec2::new(0.0, 38.0), Vec2::splat(52.0));
            painter.rect_filled(icon_box, CornerRadius::same(15), t.surface);
            painter.rect_stroke(
                icon_box,
                CornerRadius::same(15),
                Stroke::new(1.2_f32, t.accent),
                StrokeKind::Inside,
            );
            paint_icon(&painter, icon_box.shrink(14.0), UxIcon::Upload, t.accent);

            painter.text(
                box_rect.center() + Vec2::new(0.0, 14.0),
                Align2::CENTER_CENTER,
                "Lepaskan File atau Folder di Sini",
                t.semibold_font(18.0),
                t.ink,
            );
            painter.text(
                box_rect.center() + Vec2::new(0.0, 42.0),
                Align2::CENTER_CENTER,
                "Mendukung PDF (digital & scan), JPG, JPEG, dan PNG",
                regular_font(12.5),
                t.ink_2,
            );
        }
    }

    fn handle_shortcuts_and_drop(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_files(dropped, false, ctx);
        }

        let any_text_focused = ctx.memory(|m| m.focused().is_some());
        let (ctrl_o, ctrl_r, ctrl_z, ctrl_v, esc, arrow_down, arrow_up, key_j, key_k) =
            ctx.input(|i| {
                (
                    i.modifiers.command && i.key_pressed(egui::Key::O),
                    i.modifiers.command && i.key_pressed(egui::Key::R),
                    i.modifiers.command && i.key_pressed(egui::Key::Z),
                    i.modifiers.command && i.key_pressed(egui::Key::V),
                    i.key_pressed(egui::Key::Escape),
                    !i.modifiers.any() && i.key_pressed(egui::Key::ArrowDown),
                    !i.modifiers.any() && i.key_pressed(egui::Key::ArrowUp),
                    !i.modifiers.any() && i.key_pressed(egui::Key::J),
                    !i.modifiers.any() && i.key_pressed(egui::Key::K),
                )
            });

        if esc {
            if self.waha_modal.open && self.waha_modal.open_picker_id.is_some() {
                self.waha_modal.open_picker_id = None;
            } else if self.waha_modal.open && !self.waha_modal.sending_in_progress {
                self.waha_modal.open = false;
            } else if self.settings_open {
                self.settings_open = false;
            } else if !any_text_focused && self.selected_item_id.is_some() {
                self.selected_item_id = None;
            }
        }

        let step_next = arrow_down || (self.selected_item_id.is_some() && key_j);
        let step_prev = arrow_up || (self.selected_item_id.is_some() && key_k);
        if !any_text_focused
            && !self.settings_open
            && !self.waha_modal.open
            && (step_next || step_prev)
        {
            let visible = self.visible_item_indices();
            if !visible.is_empty() {
                let current_pos = self
                    .selected_item_id
                    .and_then(|id| visible.iter().position(|&idx| self.items[idx].id == id));
                let next_pos = match current_pos {
                    Some(pos) if step_next => (pos + 1).min(visible.len() - 1),
                    Some(pos) => pos.saturating_sub(1),
                    None => 0,
                };
                self.selected_item_id = Some(self.items[visible[next_pos]].id);
            }
        }
        if ctrl_o {
            if let Some(dir) = platform::pick_folder(self.active_folder.as_deref()) {
                self.scan_folder(dir, ctx);
            }
        }
        if ctrl_r {
            self.rename_selected_with_ctx(Some(ctx));
        }
        if ctrl_z && !any_text_focused && self.undo_last_count > 0 {
            self.perform_undo();
        }
        if ctrl_v && !any_text_focused && !self.settings_open && !self.waha_modal.open {
            self.paste_from_clipboard(ctx);
        }
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, t: &UxTokens) {
        let folder_clone = self.active_folder.clone();
        let waha_configured = !self.config.waha.base_url.trim().is_empty();
        let rm = self.config.reduced_motion;
        let mut is_dark = self.config.theme.is_dark();
        let is_blur = self.config.theme.is_blur();
        let mut theme_toggled = false;
        let mut blur_toggled = false;
        let mut open_settings_tab: Option<SettingsTab> = None;
        let mut pick_folder_clicked = false;
        let mut add_files_clicked = false;
        let mut paste_clicked = false;
        let mut rescan_clicked = false;
        let mut watch_next: Option<bool> = None;
        let pending_waha_n = self.waha_ledger.pending_or_failed_count();
        let mali_ready = self.config.mali.enabled && !self.config.mali.api_token.trim().is_empty();
        let mali_has_err = matches!(self.mali_state, MaliStatusState::Err(_));
        let mali_last_sync = self.config.mali.last_sync_summary.clone();

        egui::Sides::new().show(
            ui,
            |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                // Brand Mark + Title
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                paint_brand_mark(ui.painter(), rect, t);
                ui.label(t.semibold("ResitRapih", 16.5, t.ink));

                // Clickable Active Folder Pill (compact folder name; full path on hover)
                if let Some(folder) = &folder_clone {
                    let display = folder_badge_name(folder, 10);
                    let pill_resp = UxButton::secondary(&display)
                        .icon(UxIcon::Folder)
                        .min_size(Vec2::new(0.0, 28.0))
                        .corner_radius(8)
                        .show(ui, t)
                        .on_hover_text(format!(
                            "Folder aktif: {}\nKlik untuk ganti folder",
                            folder.display()
                        ));
                    if pill_resp.clicked() {
                        pick_folder_clicked = true;
                    }
                }

                // Vertical divider
                let (div_r, _) = ui.allocate_exact_size(Vec2::new(3.0, 20.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(div_r.center().x, div_r.top()),
                        Pos2::new(div_r.center().x, div_r.bottom()),
                    ],
                    Stroke::new(1.0_f32, t.line),
                );

                if UxButton::secondary("Folder")
                    .icon(UxIcon::Folder)
                    .show(ui, t)
                    .on_hover_text("Pilih folder struk dan tagihan (Ctrl+O)")
                    .clicked()
                {
                    pick_folder_clicked = true;
                }

                if UxButton::secondary("File")
                    .icon(UxIcon::FilePlus)
                    .show(ui, t)
                    .on_hover_text("Tambahkan satu atau beberapa file PDF, JPG, PNG")
                    .clicked()
                {
                    add_files_clicked = true;
                }

                if UxButton::secondary("Tempel")
                    .icon(UxIcon::Clipboard)
                    .show(ui, t)
                    .on_hover_text("Tempel screenshot gambar atau file dari clipboard (Ctrl+V)")
                    .clicked()
                {
                    paste_clicked = true;
                }

                if UxButton::secondary("Pindai")
                    .icon(UxIcon::Refresh)
                    .enabled(self.active_folder.is_some() && self.scan_progress.is_none())
                    .show(ui, t)
                    .on_hover_text("Pindai ulang semua file di folder aktif")
                    .clicked()
                {
                    rescan_clicked = true;
                }

                ui.add_space(2.0);
                let mut watch_val = self.watch_enabled;
                if ux_switch(ui, &mut watch_val, "Watch", true, t, rm)
                    .on_hover_text("Auto-Watch: pantau folder otomatis saat ada file baru masuk")
                    .changed()
                {
                    watch_next = Some(watch_val);
                }

                if self.watch_enabled {
                    let mut auto_ren = self.config.auto_rename_on_watch;
                    if ux_switch(ui, &mut auto_ren, "Auto-Rename", true, t, rm)
                        .on_hover_text(
                            "Langsung rename file baru jika tanggal, vendor, dan total lengkap",
                        )
                        .changed()
                    {
                        self.config.auto_rename_on_watch = auto_ren;
                        self.save_config();
                    }
                }
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Note: egui::Sides right closure uses right_to_left layout
                if ux_day_night_switch(ui, &mut is_dark, t, rm).changed() {
                    theme_toggled = true;
                }

                if paint_glass_toggle_button(ui, is_blur, rm, t).clicked() {
                    blur_toggled = true;
                }

                if ux_icon_button(
                    ui,
                    UxIcon::Sliders,
                    30.0,
                    true,
                    "Pengaturan Folder & Arsip, OCR, AI Vision, WAHA, Guru, dan Integrasi Mali",
                    t,
                )
                .clicked()
                {
                    open_settings_tab = Some(SettingsTab::FolderAndArchive);
                }

                let mut waha_btn = UxButton::secondary("WAHA").icon(UxIcon::Send);
                if pending_waha_n > 0 {
                    waha_btn = waha_btn.dot(t.warn_dot);
                } else if waha_configured {
                    waha_btn = waha_btn.dot(t.mint_dot);
                }
                let waha_tip = if pending_waha_n > 0 {
                    format!("Atur WAHA, Anti-Ban, dan Guru ({pending_waha_n} resit tertunda/gagal di Riwayat WAHA)")
                } else {
                    "Atur koneksi WhatsApp WAHA, Anti-Ban, dan daftar kontak Guru".to_string()
                };
                if waha_btn.show(ui, t).on_hover_text(waha_tip).clicked() {
                    open_settings_tab = Some(SettingsTab::WahaAndTeachers);
                }

                let mut mali_btn = UxButton::secondary("Mali").icon(UxIcon::CloudSync);
                if mali_has_err {
                    mali_btn = mali_btn.dot(t.danger_dot);
                } else if mali_ready {
                    mali_btn = mali_btn.dot(t.mint_dot);
                }
                let mali_tip = if mali_ready {
                    if mali_last_sync.is_empty() {
                        "Integrasi Akuntansi Mali aktif. Klik untuk pengaturan & sinkronisasi."
                            .to_string()
                    } else {
                        format!("Integrasi Mali aktif ({mali_last_sync})")
                    }
                } else {
                    "Hubungkan ResitRapih dengan aplikasi akuntansi Mali (mali.makeapp.biz.id)"
                        .to_string()
                };
                if mali_btn.show(ui, t).on_hover_text(mali_tip).clicked() {
                    open_settings_tab = Some(SettingsTab::MaliIntegration);
                }
            },
        );

        if pick_folder_clicked {
            if let Some(dir) = platform::pick_folder(self.active_folder.as_deref()) {
                self.scan_folder(dir, ctx);
            }
        }
        if add_files_clicked {
            let picked = platform::pick_files(self.active_folder.as_deref());
            if !picked.is_empty() {
                self.add_files(picked, false, ctx);
            }
        }
        if paste_clicked {
            self.paste_from_clipboard(ctx);
        }
        if rescan_clicked {
            if let Some(dir) = self.active_folder.clone() {
                self.scan_folder(dir, ctx);
            }
        }
        if let Some(next_watch) = watch_next {
            self.set_watcher_enabled(next_watch);
        }
        if theme_toggled {
            self.config.theme = self.config.theme.with_dark(is_dark);
            self.save_config();
            self.apply_theme(ctx);
        }
        if blur_toggled {
            self.config.theme = self.config.theme.with_blur(!self.config.theme.is_blur());
            self.save_config();
            self.apply_theme(ctx);
        }
        if let Some(tab) = open_settings_tab {
            self.settings_tab = tab;
            self.settings_open = true;
        }
    }

    fn render_template_and_filter_card(&mut self, ui: &mut egui::Ui, t: &UxTokens) {
        let mut config_changed = false;
        let rm = self.config.reduced_motion;
        let is_empty_state = self.items.is_empty() && self.scan_progress.is_none();
        let card_margin = if is_empty_state && !self.template_editor_open {
            Margin::symmetric(14, 8)
        } else {
            Margin::symmetric(14, 10)
        };

        let sample = sample_preview_receipt();
        let example_name =
            render_target_filename(&self.config.template, &sample, Path::new("struk.pdf"));
        let example_sub = if self.config.organize_into_folders {
            format_subfolder_display(&render_target_subfolder(
                &self.config.subfolder_template,
                &sample,
            ))
        } else {
            String::new()
        };
        let full_example = if example_sub.is_empty() {
            example_name.clone()
        } else {
            format!("{example_sub}/{example_name}")
        };

        let card_resp = egui::Frame::new()
            .fill(t.surface)
            .stroke(Stroke::new(1.0_f32, t.line))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(card_margin)
            .show(ui, |ui| {
                // Top Row: 1-line Baris Aturan Arsip (Switch + Folder Utama + Contoh + Sesuaikan Pola)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ux_switch(
                        ui,
                        &mut self.config.organize_into_folders,
                        "Kelompokkan Folder",
                        true,
                        t,
                        rm,
                    )
                    .on_hover_text(
                        "Kelompokkan file hasil rename otomatis ke dalam subfolder rapi",
                    )
                    .changed()
                    {
                        config_changed = true;
                    }

                    if self.config.organize_into_folders {
                        let (div_r, _) =
                            ui.allocate_exact_size(Vec2::new(4.0, 18.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(div_r.center().x, div_r.top()),
                                Pos2::new(div_r.center().x, div_r.bottom()),
                            ],
                            Stroke::new(1.0_f32, t.line),
                        );

                        let output_root_snapshot = self.config.output_root_folder.clone();
                        let picker_start = output_root_snapshot
                            .as_deref()
                            .or(self.active_folder.as_deref());
                        if let Some(root) = &output_root_snapshot {
                            let label = format!("Utama: {}", folder_badge_name(root, 16));
                            if UxButton::secondary(&label)
                                .icon(UxIcon::Folder)
                                .min_size(Vec2::new(0.0, 28.0))
                                .corner_radius(8)
                                .show(ui, t)
                                .on_hover_text(format!(
                                    "Folder Utama Arsip: {}\nKlik untuk mengganti Folder Utama Tujuan",
                                    root.display()
                                ))
                                .clicked()
                            {
                                if let Some(dir) = platform::pick_folder(picker_start) {
                                    self.config.output_root_folder = Some(dir);
                                    config_changed = true;
                                }
                            }
                            if ux_icon_button(
                                ui,
                                UxIcon::Close,
                                24.0,
                                true,
                                "Reset ke Ikuti Folder Sumber",
                                t,
                            )
                            .clicked()
                            {
                                self.config.output_root_folder = None;
                                config_changed = true;
                            }
                        } else if UxButton::secondary("Utama: Folder Sumber")
                            .icon(UxIcon::Folder)
                            .min_size(Vec2::new(0.0, 28.0))
                            .corner_radius(8)
                            .show(ui, t)
                            .on_hover_text(
                                "Saat ini subfolder dibuat di dalam Folder Sumber aktif. Klik untuk memilih Folder Utama Arsip terpisah.",
                            )
                            .clicked()
                        {
                            if let Some(dir) = platform::pick_folder(picker_start) {
                                self.config.output_root_folder = Some(dir);
                                config_changed = true;
                            }
                        }
                    }

                    let toggle_label = if self.template_editor_open {
                        "Sembunyikan Pola"
                    } else {
                        "Sesuaikan Pola"
                    };
                    let toggle_reserve_w = if self.template_editor_open {
                        166.0
                    } else {
                        148.0
                    };
                    let preview_budget = (ui.available_width() - toggle_reserve_w).max(0.0);
                    if preview_budget >= 110.0 {
                        let (div_r, _) =
                            ui.allocate_exact_size(Vec2::new(4.0, 18.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(div_r.center().x, div_r.top()),
                                Pos2::new(div_r.center().x, div_r.bottom()),
                            ],
                            Stroke::new(1.0_f32, t.line),
                        );

                        let preview_font = mono_font(11.0);
                        let disp_example = fit_middle_truncate(
                            ui.painter(),
                            &full_example,
                            &preview_font,
                            (preview_budget - 56.0).max(80.0),
                        );
                        ui.label(regular("Contoh:", 11.0, t.ink_3));
                        ui.label(mono(disp_example, 11.0, t.ink_2))
                            .on_hover_text(&full_example);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if UxButton::secondary(toggle_label)
                            .icon(UxIcon::Sliders)
                            .min_size(Vec2::new(124.0, 28.0))
                            .corner_radius(8)
                            .show(ui, t)
                            .on_hover_text(
                                "Tampilkan atau sembunyikan editor pola nama file & subfolder",
                            )
                            .clicked()
                        {
                            self.template_editor_open = !self.template_editor_open;
                        }
                    });
                });

                // Collapsible Pattern Editor Drawer (wrapped chips so zero edge spill at 960px or 1480px)
                if self.template_editor_open {
                    ui.add_space(7.0);
                    paint_hairline(ui, t.line);
                    ui.add_space(7.0);

                    // Row A: Nama File
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                        ui.label(t.semibold("Nama File:", 12.0, t.ink_2));

                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.config.template)
                                .font(mono_font(11.6))
                                .desired_width(190.0)
                                .hint_text("{date}_{vendor}_{amount}"),
                        );
                        if resp.changed() {
                            config_changed = true;
                        }

                        egui::ComboBox::from_id_salt("template_preset_combo")
                            .selected_text(regular("Preset", 11.6, t.ink))
                            .width(68.0)
                            .show_ui(ui, |ui| {
                                for (label, tpl) in TEMPLATE_PRESETS {
                                    if ui
                                        .selectable_label(self.config.template == *tpl, *label)
                                        .clicked()
                                    {
                                        self.config.template = (*tpl).to_string();
                                        config_changed = true;
                                    }
                                }
                            });

                        for token in [
                            "{date}",
                            "{vendor}",
                            "{student}",
                            "{amount}",
                            "{category}",
                            "{invoice}",
                        ] {
                            if paint_token_chip(ui, token, t).clicked() {
                                if !self.config.template.is_empty()
                                    && !self.config.template.ends_with('_')
                                    && !self.config.template.ends_with('-')
                                {
                                    self.config.template.push('_');
                                }
                                self.config.template.push_str(token);
                                config_changed = true;
                            }
                        }
                    });

                    // Row B: Pola Subfolder (only when organize_into_folders is enabled)
                    if self.config.organize_into_folders {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                            ui.label(t.semibold("Pola Subfolder:", 12.0, t.ink_2));

                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.config.subfolder_template)
                                        .font(mono_font(11.6))
                                        .desired_width(190.0)
                                        .hint_text(DEFAULT_SUBFOLDER_TEMPLATE),
                                )
                                .changed()
                            {
                                config_changed = true;
                            }

                            egui::ComboBox::from_id_salt("subfolder_preset_combo")
                                .selected_text(regular("Preset", 11.6, t.ink))
                                .width(68.0)
                                .show_ui(ui, |ui| {
                                    for (label, tpl) in SUBFOLDER_PRESETS {
                                        if ui
                                            .selectable_label(
                                                self.config.subfolder_template == *tpl,
                                                *label,
                                            )
                                            .clicked()
                                        {
                                            self.config.subfolder_template = (*tpl).to_string();
                                            config_changed = true;
                                        }
                                    }
                                });

                            for token in ["{category}", "{year}-{month}", "{vendor}", "{student}"] {
                                if paint_token_chip(ui, token, t).clicked() {
                                    append_subfolder_token(
                                        &mut self.config.subfolder_template,
                                        token,
                                    );
                                    config_changed = true;
                                }
                            }
                        });
                    }
                }

                if config_changed {
                    self.recompute_targets();
                    self.save_config();
                }

                if is_empty_state {
                    return;
                }

                ui.add_space(7.0);
                paint_hairline(ui, t.line);
                ui.add_space(7.0);

                // Filter, Live Totals & Search Row (only when queue is active)
                let total_n = self.items.len();
                let ready_n = self
                    .items
                    .iter()
                    .filter(|i| matches!(i.status, ItemStatus::Ready) && i.duplicate_of.is_none())
                    .count();
                let dup_n = self
                    .items
                    .iter()
                    .filter(|i| i.duplicate_of.is_some() && !i.status.is_done())
                    .count();
                let review_n = self
                    .items
                    .iter()
                    .filter(|i| {
                        matches!(i.status, ItemStatus::NeedsReview(_) | ItemStatus::Error(_))
                            || (i.duplicate_of.is_some() && !i.status.is_done())
                    })
                    .count();
                let done_n = self.items.iter().filter(|i| i.status.is_done()).count();

                // Compute live currency totals for currently visible items
                let visible_indices = self.visible_item_indices();
                let mut totals_all: BTreeMap<String, f64> = BTreeMap::new();
                let mut totals_fee: BTreeMap<String, f64> = BTreeMap::new();
                let mut totals_other: BTreeMap<String, f64> = BTreeMap::new();
                for &v_idx in &visible_indices {
                    let item = &self.items[v_idx];
                    if let Some((cur, val)) = parse_currency_and_value(&item.parsed.amount) {
                        let key = if cur.is_empty() {
                            if item.parsed.currency.trim().is_empty() {
                                "-".to_string()
                            } else {
                                item.parsed.currency.trim().to_string()
                            }
                        } else {
                            cur
                        };
                        *totals_all.entry(key.clone()).or_insert(0.0) += val;
                        if item.parsed.is_student_fee
                            || item.parsed.category.eq_ignore_ascii_case("Yuran Siswa")
                        {
                            *totals_fee.entry(key).or_insert(0.0) += val;
                        } else {
                            *totals_other.entry(key).or_insert(0.0) += val;
                        }
                    }
                }

                ui.horizontal(|ui| {
                    let mut filter_idx = self.status_filter.to_index();
                    let tabs = [
                        SegTab {
                            label: "Semua",
                            count: Some(total_n),
                        },
                        SegTab {
                            label: "Siap",
                            count: Some(ready_n),
                        },
                        SegTab {
                            label: "Perlu Cek",
                            count: Some(review_n),
                        },
                        SegTab {
                            label: "Selesai",
                            count: Some(done_n),
                        },
                    ];
                    if ux_segmented_tabs(ui, "status_filter_tabs", &tabs, &mut filter_idx, t, rm) {
                        self.status_filter = StatusFilter::from_index(filter_idx);
                    }

                    if dup_n > 0 {
                        let dup_resp = ux_status_pill(
                            ui,
                            &format!("{dup_n} duplikat"),
                            t.warn_fg,
                            t.warn_bg,
                            t.warn_dot,
                            t,
                        )
                        .on_hover_text(
                            "Ada resit terindikasi ganda (otomatis tidak dicentang). Klik untuk lihat di tab Perlu Cek.",
                        );
                        if dup_resp.clicked() {
                            self.status_filter = StatusFilter::NeedsReview;
                        }
                    }

                    if !totals_all.is_empty() {
                        let summary_parts: Vec<String> = totals_all
                            .iter()
                            .map(|(cur, sum)| format_currency_total(cur, *sum))
                            .collect();
                        let amounts_text = summary_parts.join(" · ");

                        let mut hover_lines = vec![format!(
                            "Ringkasan nominal ({} dokumen tampil):",
                            visible_indices.len()
                        )];
                        if !totals_fee.is_empty() {
                            let fee_parts: Vec<String> = totals_fee
                                .iter()
                                .map(|(c, v)| format_currency_total(c, *v))
                                .collect();
                            hover_lines.push(format!("Yuran Siswa: {}", fee_parts.join(" · ")));
                        }
                        if !totals_other.is_empty() {
                            let other_parts: Vec<String> = totals_other
                                .iter()
                                .map(|(c, v)| format_currency_total(c, *v))
                                .collect();
                            hover_lines
                                .push(format!("Tagihan & Belanja: {}", other_parts.join(" · ")));
                        }
                        let hover_tip = hover_lines.join("\n");

                        let pill = egui::Frame::new()
                            .fill(t.surface_2)
                            .stroke(Stroke::new(1.0_f32, t.line))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(9, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    ui.label(regular("Total:", 11.2, t.ink_3));
                                    ui.add(
                                        egui::Label::new(mono(&amounts_text, 11.5, t.ink))
                                            .truncate(),
                                    );
                                });
                            });
                        pill.response.on_hover_text(hover_tip);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let search_w = 244.0_f32.min(ui.available_width().max(170.0));
                        let inner_w = (search_w - 20.0).max(150.0);
                        egui::Frame::new()
                            .fill(t.surface_2)
                            .stroke(Stroke::new(1.0_f32, t.line))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.set_width(inner_w);
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let (ic_r, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    paint_icon(ui.painter(), ic_r, UxIcon::Search, t.ink_3);

                                    let input_w = if self.search_query.is_empty() {
                                        (inner_w - 22.0).max(110.0)
                                    } else {
                                        (inner_w - 46.0).max(90.0)
                                    };
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.search_query)
                                            .frame(false)
                                            .font(regular_font(12.0))
                                            .desired_width(input_w)
                                            .hint_text("Cari vendor, siswa, nominal\u{2026}"),
                                    );

                                    if !self.search_query.is_empty()
                                        && ux_icon_button(
                                            ui,
                                            UxIcon::Close,
                                            20.0,
                                            true,
                                            "Bersihkan pencarian",
                                            t,
                                        )
                                        .clicked()
                                    {
                                        self.search_query.clear();
                                    }
                                });
                            });
                    });
                });
            });
        if t.is_glass {
            paint_glass_specular_edge(ui.painter(), card_resp.response.rect, 14, t.glass_highlight);
        }
    }

    fn render_scan_progress_card(&self, ui: &mut egui::Ui, t: &UxTokens) {
        let Some(prog) = &self.scan_progress else {
            return;
        };
        let frac = if prog.total == 0 {
            0.0
        } else {
            (prog.done as f32 / prog.total as f32).clamp(0.0, 1.0)
        };
        let pct = (frac * 100.0).round() as u32;

        let card_resp = egui::Frame::new()
            .fill(t.surface)
            .stroke(Stroke::new(1.0_f32, t.line))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    // #432 Circular Progress Ring
                    let (ring_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    paint_progress_ring(
                        ui.painter(),
                        ring_rect.center(),
                        16.0,
                        frac,
                        t.line,
                        t.accent,
                        3.0,
                    );
                    ui.painter().text(
                        ring_rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{pct}%"),
                        t.semibold_font(9.5),
                        t.ink,
                    );

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.horizontal(|ui| {
                            ui.label(t.semibold(
                                format!(
                                    "Memindai {} / {} file\u{2026}",
                                    (prog.done + 1).min(prog.total),
                                    prog.total
                                ),
                                13.0,
                                t.ink,
                            ));
                            ui.label(mono(&prog.current_name, 12.0, t.ink_2));
                        });
                        // Determinate bar
                        let bar_w = ui.available_width().max(120.0);
                        let (bar_r, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                        ui.painter()
                            .rect_filled(bar_r, CornerRadius::same(3), t.surface_3);
                        let fill_r =
                            Rect::from_min_size(bar_r.min, Vec2::new((bar_w * frac).max(8.0), 6.0));
                        ui.painter()
                            .rect_filled(fill_r, CornerRadius::same(3), t.accent);
                    });
                });
            });
        if t.is_glass {
            paint_glass_specular_edge(ui.painter(), card_resp.response.rect, 14, t.glass_highlight);
        }
        ui.add_space(10.0);
    }

    fn render_empty_state(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        t: &UxTokens,
        hovering_files: bool,
    ) {
        let avail = ui.available_size();
        ui.allocate_ui_with_layout(
            avail,
            Layout::centered_and_justified(egui::Direction::TopDown),
            |ui| {
                let card_bg = if hovering_files {
                    t.accent_soft
                } else {
                    t.surface
                };
                let frame_resp = egui::Frame::new()
                    .fill(card_bg)
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(40, 34))
                    .show(ui, |ui| {
                        ui.set_max_width(540.0);
                        ui.vertical_centered(|ui| {
                            // #432 Elevated 56x56 upload icon badge
                            let (icon_box, _) =
                                ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(
                                icon_box.translate(Vec2::new(0.0, 4.0)),
                                CornerRadius::same(16),
                                t.shadow_soft,
                            );
                            p.rect_filled(
                                icon_box,
                                CornerRadius::same(16),
                                if t.is_dark { t.surface_2 } else { t.surface },
                            );
                            p.rect_stroke(
                                icon_box,
                                CornerRadius::same(16),
                                Stroke::new(
                                    1.2_f32,
                                    if hovering_files { t.accent } else { t.line_2 },
                                ),
                                StrokeKind::Inside,
                            );
                            paint_icon(
                                p,
                                icon_box.shrink(15.0),
                                UxIcon::Upload,
                                if hovering_files { t.accent } else { t.ink_2 },
                            );

                            ui.add_space(16.0);
                            let headline = if hovering_files {
                                "Lepaskan File untuk Mulai Memindai"
                            } else {
                                "Seret & Lepas Struk, Tagihan, atau Resit Yuran"
                            };
                            ui.label(t.semibold(
                                headline,
                                19.5,
                                if hovering_files { t.accent } else { t.ink },
                            ));

                            ui.add_space(6.0);
                            ui.label(regular(
                                "Otomatis mendeteksi tanggal, vendor, nama siswa, dan total dari file PDF (digital maupun scan), JPG, dan PNG.",
                                13.0,
                                t.ink_2,
                            ));

                            ui.add_space(14.0);
                            // Symmetrical trio of #432 mini folded-corner document badges
                            let (docs_rect, _) = ui
                                .allocate_exact_size(Vec2::new(168.0, 44.0), Sense::hover());
                            let dc = docs_rect.center();
                            let dp = ui.painter();
                            let (pdf_lbl, pdf_col) = file_type_tag("sample.pdf");
                            let (jpg_lbl, jpg_col) = file_type_tag("sample.jpg");
                            let (png_lbl, png_col) = file_type_tag("sample.png");
                            paint_mini_doc_badge(dp, dc + Vec2::new(-52.0, 0.0), pdf_lbl, pdf_col, t);
                            paint_mini_doc_badge(dp, dc, jpg_lbl, jpg_col, t);
                            paint_mini_doc_badge(dp, dc + Vec2::new(52.0, 0.0), png_lbl, png_col, t);

                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                let btn_group_w = 136.0 + 10.0 + 132.0 + 10.0 + 150.0;
                                let side_pad = ((ui.available_width() - btn_group_w) * 0.5).max(0.0);
                                ui.add_space(side_pad);
                                ui.spacing_mut().item_spacing.x = 10.0;

                                if UxButton::primary("Pilih Folder")
                                    .icon(UxIcon::Folder)
                                    .min_size(Vec2::new(136.0, 38.0))
                                    .corner_radius(11)
                                    .show(ui, t)
                                    .clicked()
                                {
                                    if let Some(dir) =
                                        platform::pick_folder(self.active_folder.as_deref())
                                    {
                                        self.scan_folder(dir, ctx);
                                    }
                                }

                                if UxButton::secondary("Tambah File")
                                    .icon(UxIcon::FilePlus)
                                    .min_size(Vec2::new(132.0, 38.0))
                                    .corner_radius(11)
                                    .show(ui, t)
                                    .clicked()
                                {
                                    let picked =
                                        platform::pick_files(self.active_folder.as_deref());
                                    if !picked.is_empty() {
                                        self.add_files(picked, false, ctx);
                                    }
                                }

                                if UxButton::secondary("Tempel Clipboard")
                                    .icon(UxIcon::Clipboard)
                                    .min_size(Vec2::new(150.0, 38.0))
                                    .corner_radius(11)
                                    .show(ui, t)
                                    .on_hover_text(
                                        "Tempel gambar screenshot atau file dari clipboard (Ctrl+V)",
                                    )
                                    .clicked()
                                {
                                    self.paste_from_clipboard(ctx);
                                }
                            });

                            ui.add_space(22.0);
                            paint_hairline(ui, t.line);
                            ui.add_space(12.0);

                            ui.horizontal(|ui| {
                                let kbd_w = 485.0;
                                let side_pad = ((ui.available_width() - kbd_w) * 0.5).max(0.0);
                                ui.add_space(side_pad);
                                ui.spacing_mut().item_spacing.x = 12.0;
                                ux_kbd_badge(ui, "Ctrl+O", "Folder", t);
                                ux_kbd_badge(ui, "Ctrl+V", "Tempel", t);
                                ux_kbd_badge(ui, "Ctrl+R", "Rename", t);
                                ux_kbd_badge(ui, "Ctrl+Z", "Undo", t);
                            });
                        });
                    });

                // Custom dashed rounded-rectangle border (#432), switching to solid 2px accent on drag hover
                let rect = frame_resp.response.rect;
                if t.is_glass {
                    paint_glass_specular_edge(ui.painter(), rect, 22, t.glass_highlight);
                }
                if hovering_files {
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(22),
                        Stroke::new(2.0_f32, t.accent),
                        StrokeKind::Inside,
                    );
                } else {
                    paint_dashed_rounded_rect(
                        ui.painter(),
                        rect.shrink(1.0),
                        21.0,
                        Stroke::new(1.5_f32, t.line_2),
                        7.0,
                        5.0,
                    );
                }
            },
        );
    }

    fn render_queue_table(&mut self, ui: &mut egui::Ui, t: &UxTokens) {
        let visible = self.visible_item_indices();
        let rm = self.config.reduced_motion;
        let modal_open = self.settings_open || self.waha_modal.open;

        let actionable_visible: Vec<usize> = visible
            .iter()
            .copied()
            .filter(|&i| !self.items[i].status.is_done())
            .collect();
        let all_checked = !actionable_visible.is_empty()
            && actionable_visible.iter().all(|&i| self.items[i].selected);

        let mut toggle_all: Option<bool> = None;
        let mut clicked_id: Option<u64> = None;

        let table_card_resp = egui::Frame::new()
            .fill(t.surface)
            .stroke(Stroke::new(1.0_f32, t.line))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                if visible.is_empty() {
                    let avail = ui.available_size();
                    ui.allocate_ui_with_layout(
                        avail,
                        Layout::centered_and_justified(egui::Direction::TopDown),
                        |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(t.semibold(
                                    "Tidak ada dokumen yang cocok dengan filter ini.",
                                    14.0,
                                    t.ink,
                                ));
                                ui.add_space(6.0);
                                ui.label(regular(
                                    "Ubah kata kunci pencarian atau pilih tab Semua untuk melihat seluruh antrean.",
                                    12.5,
                                    t.ink_2,
                                ));
                                ui.add_space(12.0);
                                if UxButton::secondary("Reset Filter")
                                    .min_size(Vec2::new(112.0, 30.0))
                                    .show(ui, t)
                                    .clicked()
                                {
                                    self.status_filter = StatusFilter::All;
                                    self.search_query.clear();
                                }
                            });
                        },
                    );
                    return;
                }

                let avail_height = ui.available_height().max(200.0);
                ui.spacing_mut().item_spacing.x = 5.0;
                let avail_w = ui.available_width();
                let any_mali_synced = visible
                    .iter()
                    .any(|&idx| self.items[idx].mali_synced.is_some());
                let status_col_w = if any_mali_synced { 142.0 } else { 96.0 };
                let date_col_w = 88.0;
                let total_col_w = 70.0;
                let fixed_and_gaps = 26.0 + date_col_w + total_col_w + status_col_w + 32.0;
                let flex_budget = (avail_w - fixed_and_gaps).max(240.0);
                let orig_col_w = (flex_budget * 0.27).clamp(92.0, 146.0);
                let vendor_col_w = (flex_budget * 0.22).clamp(76.0, 124.0);
                let target_col_w = (flex_budget - orig_col_w - vendor_col_w).max(144.0);

                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(false)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .sense(Sense::click())
                    .min_scrolled_height(avail_height)
                    .max_scroll_height(avail_height)
                    .column(Column::exact(26.0))
                    .column(Column::exact(orig_col_w).clip(true))
                    .column(Column::exact(date_col_w))
                    .column(Column::exact(vendor_col_w).clip(true))
                    .column(Column::exact(total_col_w))
                    .column(Column::exact(target_col_w).clip(true))
                    .column(Column::exact(status_col_w).clip(true))
                    .header(32.0, |mut header| {
                        header.col(|ui| {
                            ui.add_space(5.0);
                            let mut checked = all_checked;
                            if ux_checkbox(ui, &mut checked, !actionable_visible.is_empty(), t, rm)
                                .changed()
                            {
                                toggle_all = Some(checked);
                            }
                        });
                        for title in [
                            "Nama Asli",
                            "Tanggal",
                            "Vendor",
                            "Total",
                            "Tujuan / Nama Baru",
                            "Status",
                        ] {
                            header.col(|ui| {
                                ui.label(t.semibold(title, 11.5, t.ink_3));
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(44.0, visible.len(), |mut row| {
                            let idx = visible[row.index()];
                            let item = &mut self.items[idx];
                            let is_selected_row = self.selected_item_id == Some(item.id);
                            row.set_selected(is_selected_row);

                            // Col 1: Checkbox + #273 3px vertical left accent bar when inspected
                            row.col(|ui| {
                                if is_selected_row {
                                    let cell_r = ui.max_rect();
                                    let bar = Rect::from_min_max(
                                        Pos2::new(cell_r.left(), cell_r.top() + 3.0),
                                        Pos2::new(cell_r.left() + 3.0, cell_r.bottom() - 3.0),
                                    );
                                    ui.painter().rect_filled(bar, CornerRadius::same(2), t.accent);
                                }
                                ui.add_space(5.0);
                                ux_checkbox(ui, &mut item.selected, !item.status.is_done(), t, rm);
                            });

                            // Col 2: #432 file-type badge + pixel-fitted middle-truncated original filename
                            row.col(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ux_file_type_badge(ui, &item.original_name, t);
                                let font = regular_font(11.8);
                                let disp_orig = fit_middle_truncate(
                                    ui.painter(),
                                    &item.original_name,
                                    &font,
                                    (orig_col_w - 38.0).max(36.0),
                                );
                                let lbl_resp = ui.add(
                                    egui::Label::new(regular(disp_orig, 11.8, t.ink))
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                if !modal_open {
                                    lbl_resp.on_hover_text(item.path.display().to_string());
                                }
                            });

                            // Col 3: Monospace ISO date
                            row.col(|ui| {
                                let date_txt = if item.parsed.date.is_empty() {
                                    "-".to_string()
                                } else if item.parsed.date_from_file_mtime {
                                    format!("{}*", item.parsed.date)
                                } else {
                                    item.parsed.date.clone()
                                };
                                let col = if item.parsed.date_from_file_mtime {
                                    t.ink_3
                                } else {
                                    t.ink
                                };
                                let resp = ui.label(mono(date_txt, 12.0, col));
                                if item.parsed.date_from_file_mtime {
                                    resp.on_hover_text("Diambil dari tanggal modifikasi file");
                                }
                            });

                            // Col 4: Vendor + inline Student tag (pixel-fitted with breathing room before Total)
                            row.col(|ui| {
                                let v = if item.parsed.vendor.is_empty() {
                                    "TanpaVendor"
                                } else {
                                    &item.parsed.vendor
                                };
                                let v_col = if item.parsed.vendor.is_empty() {
                                    t.ink_3
                                } else {
                                    t.ink
                                };
                                let full_vendor = if item.parsed.student_name.trim().is_empty() {
                                    v.to_string()
                                } else {
                                    format!("{v} · {}", item.parsed.student_name.trim())
                                };
                                let v_font = regular_font(12.2);
                                let disp_v = fit_middle_truncate(
                                    ui.painter(),
                                    &full_vendor,
                                    &v_font,
                                    (vendor_col_w - 8.0).max(44.0),
                                );
                                let resp = ui.add(
                                    egui::Label::new(regular(disp_v, 12.2, v_col))
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                                if !modal_open && full_vendor.chars().count() > 12 {
                                    resp.on_hover_text(full_vendor);
                                }
                            });

                            // Col 5: Monospace SemiBold amount
                            row.col(|ui| {
                                let amt = if item.parsed.amount.is_empty() {
                                    "-"
                                } else {
                                    &item.parsed.amount
                                };
                                let col = if item.parsed.amount.is_empty() {
                                    t.ink_3
                                } else {
                                    t.ink
                                };
                                ui.label(mono(amt, 12.0, col));
                            });

                            // Col 6: Two-deck target filename + subfolder preview (pixel-fitted)
                            row.col(|ui| {
                                let full_dest = item.target_dir.join(&item.target_name);
                                let sub_disp = format_subfolder_display(&item.target_subfolder);
                                let name_font = mono_font(11.4);
                                let sub_font = mono_font(10.0);
                                let fit_w = (target_col_w - 4.0).max(80.0);
                                let disp_name = fit_middle_truncate(
                                    ui.painter(),
                                    &item.target_name,
                                    &name_font,
                                    fit_w,
                                );
                                let name_col = if is_selected_row { t.accent } else { t.ink };
                                let resp = ui
                                    .vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.5;
                                        ui.add(
                                            egui::Label::new(mono(disp_name, 11.4, name_col))
                                                .wrap_mode(egui::TextWrapMode::Extend),
                                        );
                                        if !sub_disp.is_empty() {
                                            let disp_sub = fit_middle_truncate(
                                                ui.painter(),
                                                &sub_disp,
                                                &sub_font,
                                                fit_w,
                                            );
                                            ui.add(
                                                egui::Label::new(mono(disp_sub, 10.0, t.ink_3))
                                                    .wrap_mode(egui::TextWrapMode::Extend),
                                            );
                                        }
                                    })
                                    .response;
                                if !modal_open {
                                    resp.on_hover_text(full_dest.display().to_string());
                                }
                            });

                            // Col 7: Semantic Status Pill with 6px colored dot (+ Mali badge)
                            row.col(|ui| {
                                let has_mali = item.mali_synced.is_some();
                                let (label, fg, bg, dot, tooltip) =
                                    if let Some(guru) = &item.wa_sent_to {
                                        (
                                            if has_mali { "WA" } else { "Terkirim WA" },
                                            t.mint_fg,
                                            t.mint_bg,
                                            t.mint_dot,
                                            Some(format!(
                                                "Resit sudah dikirim via WAHA ke {guru}"
                                            )),
                                        )
                                    } else if let Some(dup_reason) = &item.duplicate_of {
                                        if !item.status.is_done() {
                                            (
                                                "Duplikat",
                                                t.warn_fg,
                                                t.warn_bg,
                                                t.warn_dot,
                                                Some(dup_reason.clone()),
                                            )
                                        } else {
                                            (
                                                item.status.label(),
                                                t.info_fg,
                                                t.info_bg,
                                                t.info_dot,
                                                Some(dup_reason.clone()),
                                            )
                                        }
                                    } else {
                                        let (fg, bg, dot) = match &item.status {
                                            ItemStatus::Ready => (t.ink_2, t.surface_2, t.ink_3),
                                            ItemStatus::NeedsReview(_) => {
                                                (t.warn_fg, t.warn_bg, t.warn_dot)
                                            }
                                            ItemStatus::AlreadyMatching | ItemStatus::Renamed => {
                                                (t.info_fg, t.info_bg, t.info_dot)
                                            }
                                            ItemStatus::Error(_) => {
                                                (t.danger_fg, t.danger_bg, t.danger_dot)
                                            }
                                        };
                                        (
                                            item.status.label(),
                                            fg,
                                            bg,
                                            dot,
                                            item.status.detail().map(str::to_string),
                                        )
                                    };
                                let pill_resp = ux_status_pill(ui, label, fg, bg, dot, t);
                                if let Some(detail) = tooltip {
                                    pill_resp.on_hover_text(detail);
                                }
                                if let Some(mali_badge) = &item.mali_synced {
                                    ui.add_space(4.0);
                                    let is_draft = mali_badge.contains("Draft");
                                    let (m_fg, m_bg, m_dot) = if is_draft {
                                        (t.info_fg, t.info_bg, t.info_dot)
                                    } else {
                                        (t.mint_fg, t.mint_bg, t.mint_dot)
                                    };
                                    ux_status_pill(ui, mali_badge, m_fg, m_bg, m_dot, t)
                                        .on_hover_text(format!(
                                            "Tersinkron ke pembukuan Mali: {mali_badge}"
                                        ));
                                }
                            });

                            if row.response().clicked() {
                                clicked_id = Some(item.id);
                            }
                        });
                    });
            });
        if t.is_glass {
            paint_glass_specular_edge(
                ui.painter(),
                table_card_resp.response.rect,
                14,
                t.glass_highlight,
            );
        }

        if let Some(state) = toggle_all {
            for idx in actionable_visible {
                self.items[idx].selected = state;
            }
        }
        if let Some(id) = clicked_id {
            self.selected_item_id = Some(id);
        }
    }

    fn render_inspector(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        sel_id: u64,
        t: &UxTokens,
    ) {
        let Some(idx) = self.items.iter().position(|i| i.id == sel_id) else {
            return;
        };
        let visible = self.visible_item_indices();
        let vis_pos = visible.iter().position(|&i| i == idx);
        let vis_len = visible.len();
        let rm = self.config.reduced_motion;

        let mut close_inspector = false;
        let mut nav_target_id: Option<u64> = None;
        let mut field_edited = false;
        let mut rename_this = false;
        let mut send_waha_this = false;
        let mut push_mali_this = false;
        let mut open_location = false;
        let mali_push_busy = self.mali_push_in_progress;

        // #273 Inspector Header Toolbar: < > "1 dari 6" "Inspektor" [X]
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let can_prev = vis_pos.is_some_and(|p| p > 0);
            let can_next = vis_pos.is_some_and(|p| p + 1 < vis_len);

            if ux_icon_button(
                ui,
                UxIcon::ChevronLeft,
                28.0,
                can_prev,
                "Dokumen sebelumnya (K)",
                t,
            )
            .clicked()
            {
                if let Some(p) = vis_pos {
                    if p > 0 {
                        nav_target_id = Some(self.items[visible[p - 1]].id);
                    }
                }
            }
            if ux_icon_button(
                ui,
                UxIcon::ChevronRight,
                28.0,
                can_next,
                "Dokumen berikutnya (J)",
                t,
            )
            .clicked()
            {
                if let Some(p) = vis_pos {
                    if p + 1 < vis_len {
                        nav_target_id = Some(self.items[visible[p + 1]].id);
                    }
                }
            }

            if let Some(p) = vis_pos {
                ui.add_space(3.0);
                ui.label(t.semibold(format!("{} dari {}", p + 1, vis_len), 11.5, t.ink_3));
            }

            ui.add_space(4.0);
            ui.label(t.semibold("Inspektor", 14.0, t.ink));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ux_icon_button(ui, UxIcon::Close, 28.0, true, "Tutup Inspektor (Esc)", t)
                    .clicked()
                {
                    close_inspector = true;
                }
            });
        });

        ui.add_space(8.0);
        paint_hairline(ui, t.line);
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                let item = &mut self.items[idx];

                // Filename + file-type badge (single-line pixel-fitted so header stays crisp)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    ux_file_type_badge(ui, &item.original_name, t);
                    let hdr_font = t.semibold_font(12.6);
                    let fit_hdr = fit_middle_truncate(
                        ui.painter(),
                        &item.original_name,
                        &hdr_font,
                        (ui.available_width() - 6.0).max(110.0),
                    );
                    ui.add(
                        egui::Label::new(t.semibold(fit_hdr, 12.6, t.ink))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    )
                    .on_hover_text(&item.original_name);
                });
                ui.add_space(7.0);

                // #273 Two-column surface_2 rounded-10px KV summary tiles (equal 1-line height)
                let (status_lbl, status_col, status_tip) = if let Some(guru) = &item.wa_sent_to {
                    (
                        "Terkirim WA".to_string(),
                        t.mint_fg,
                        Some(format!("Terkirim via WAHA ke {guru}")),
                    )
                } else {
                    let col = match &item.status {
                        ItemStatus::Ready => t.ink,
                        ItemStatus::NeedsReview(_) => t.warn_fg,
                        ItemStatus::AlreadyMatching | ItemStatus::Renamed => t.info_fg,
                        ItemStatus::Error(_) => t.danger_fg,
                    };
                    (item.status.label().to_string(), col, None)
                };
                ui.columns(2, |cols| {
                    ux_kv_tile(&mut cols[0], "SUMBER", item.source.label(), t.ink, t);
                    ux_kv_tile(&mut cols[1], "STATUS", &status_lbl, status_col, t);
                    if let Some(tip) = &status_tip {
                        cols[1]
                            .interact(
                                cols[1].min_rect(),
                                Id::new("insp_status_tip"),
                                Sense::hover(),
                            )
                            .on_hover_text(tip);
                    }
                });

                if let Some(mali_badge) = &item.mali_synced {
                    ui.add_space(7.0);
                    let is_draft = mali_badge.contains("Draft");
                    let (m_fg, m_bg, m_dot) = if is_draft {
                        (t.info_fg, t.info_bg, t.info_dot)
                    } else {
                        (t.mint_fg, t.mint_bg, t.mint_dot)
                    };
                    egui::Frame::new()
                        .fill(m_bg)
                        .stroke(Stroke::new(1.0_f32, m_dot))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, UxIcon::CloudSync, m_fg);
                                ui.label(t.semibold("Status Mali:", 11.5, m_fg));
                                ui.label(mono(mali_badge, 11.5, m_fg));
                            });
                        });
                }

                if let Some(dup_reason) = &item.duplicate_of {
                    ui.add_space(7.0);
                    egui::Frame::new()
                        .fill(t.warn_bg)
                        .stroke(Stroke::new(1.0_f32, t.warn_dot))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, UxIcon::AlertTriangle, t.warn_fg);
                                ui.label(t.semibold("Terindikasi Duplikat:", 11.5, t.warn_fg));
                                ui.label(regular(dup_reason, 11.5, t.warn_fg));
                            });
                        });
                }

                if let Some(detail) = item.status.detail() {
                    ui.add_space(7.0);
                    let (fg, bg) = match &item.status {
                        ItemStatus::Error(_) => (t.danger_fg, t.danger_bg),
                        _ => (t.warn_fg, t.warn_bg),
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, UxIcon::AlertTriangle, fg);
                                ui.label(regular(detail, 11.5, fg));
                            });
                        });
                }

                // Lazy upload thumbnail texture
                if item.texture.is_none() {
                    if let Some(thumb) = &item.thumbnail {
                        let color_img = egui::ColorImage::from_rgba_unmultiplied(
                            [thumb.width, thumb.height],
                            &thumb.rgba,
                        );
                        let tex = ctx.load_texture(
                            format!("thumb_{}", item.id),
                            color_img,
                            egui::TextureOptions::LINEAR,
                        );
                        item.texture = Some(tex);
                    }
                }

                if let Some(tex) = &item.texture {
                    ui.add_space(6.0);
                    let tex_size = tex.size_vec2();
                    let max_w = ui.available_width().min(276.0);
                    let max_h = 72.0;
                    let scale = (max_w / tex_size.x).min(max_h / tex_size.y).min(1.0);
                    let draw_size = tex_size * scale;
                    egui::Frame::new()
                        .fill(t.surface_2)
                        .stroke(Stroke::new(1.0_f32, t.line))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.image((tex.id(), draw_size));
                            });
                        });
                }

                ui.add_space(7.0);
                ui.label(t.semibold("Data Terdeteksi", 12.0, t.ink_2));
                ui.add_space(4.0);

                let input_w = (ui.available_width() - 94.0).clamp(144.0, 236.0);
                egui::Grid::new("inspector_fields_grid")
                    .num_columns(2)
                    .spacing([8.0, 4.5])
                    .show(ui, |ui| {
                        let date_label = if item.parsed.date_from_file_mtime {
                            "Tanggal (file):"
                        } else {
                            "Tanggal:"
                        };
                        ui.label(regular(date_label, 12.0, t.ink_2));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut item.parsed.date)
                                    .font(mono_font(12.0))
                                    .desired_width(input_w)
                                    .hint_text("YYYY-MM-DD"),
                            )
                            .changed()
                        {
                            item.parsed.date_from_file_mtime = false;
                            field_edited = true;
                        }
                        ui.end_row();

                        ui.label(regular("Vendor:", 12.0, t.ink_2));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut item.parsed.vendor)
                                    .desired_width(input_w)
                                    .hint_text("Nama toko / penyedia"),
                            )
                            .changed()
                        {
                            field_edited = true;
                        }
                        ui.end_row();

                        ui.label(regular("Total:", 12.0, t.ink_2));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut item.parsed.amount)
                                    .font(mono_font(12.0))
                                    .desired_width(input_w)
                                    .hint_text("Rp125000 / RM45.90"),
                            )
                            .changed()
                        {
                            field_edited = true;
                        }
                        ui.end_row();

                        ui.label(regular("No. Resit:", 12.0, t.ink_2));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut item.parsed.invoice)
                                    .font(mono_font(12.0))
                                    .desired_width(input_w)
                                    .hint_text("Opsional"),
                            )
                            .changed()
                        {
                            field_edited = true;
                        }
                        ui.end_row();

                        ui.label(regular("Kategori:", 12.0, t.ink_2));
                        egui::ComboBox::from_id_salt("inspector_category")
                            .selected_text(if item.parsed.category.is_empty() {
                                "Lainnya"
                            } else {
                                &item.parsed.category
                            })
                            .width(input_w)
                            .show_ui(ui, |ui| {
                                for &cat in CATEGORIES {
                                    if ui
                                        .selectable_label(item.parsed.category == cat, cat)
                                        .clicked()
                                    {
                                        item.parsed.category = cat.to_string();
                                        item.parsed.is_student_fee = cat == "Yuran Siswa";
                                        field_edited = true;
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label(regular("Yuran Siswa:", 12.0, t.ink_2));
                        let mut is_fee =
                            item.parsed.is_student_fee || item.parsed.category == "Yuran Siswa";
                        if ux_switch(ui, &mut is_fee, "Resit Yuran Siswa", true, t, rm).changed() {
                            item.parsed.is_student_fee = is_fee;
                            if is_fee {
                                item.parsed.category = "Yuran Siswa".to_string();
                            } else if item.parsed.category == "Yuran Siswa" {
                                item.parsed.category = "Lainnya".to_string();
                            }
                            field_edited = true;
                        }
                        ui.end_row();

                        if item.parsed.is_student_fee
                            || item.parsed.category == "Yuran Siswa"
                            || !item.parsed.student_name.is_empty()
                        {
                            ui.label(regular("Nama Siswa:", 12.0, t.ink_2));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut item.parsed.student_name)
                                        .desired_width(input_w)
                                        .hint_text("Nama siswa / murid"),
                                )
                                .changed()
                            {
                                field_edited = true;
                            }
                            ui.end_row();
                        }
                    });

                ui.add_space(9.0);
                ui.label(t.semibold("Preview Tujuan:", 11.5, t.ink_3));
                ui.add_space(4.0);
                let sub_disp = if self.config.organize_into_folders {
                    format_subfolder_display(&item.target_subfolder)
                } else {
                    String::new()
                };
                let full_dest_hover = item
                    .target_dir
                    .join(&item.target_name)
                    .display()
                    .to_string();
                let preview_frame = egui::Frame::new()
                    .fill(t.surface_2)
                    .stroke(Stroke::new(1.0_f32, t.line))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if !sub_disp.is_empty() {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, UxIcon::Folder, t.ink_2);
                                ui.label(mono(&sub_disp, 11.2, t.ink_2));
                            });
                            ui.add_space(2.0);
                        }
                        ui.label(mono(&item.target_name, 11.8, t.accent));
                    });
                preview_frame.response.on_hover_text(full_dest_hover);

                ui.add_space(10.0);
                let can_rename = !item.status.is_done();
                let full_w = ui.available_width();
                if UxButton::primary("Rename File Ini")
                    .icon(UxIcon::Check)
                    .enabled(can_rename)
                    .min_size(Vec2::new(full_w, 34.0))
                    .corner_radius(10)
                    .show(ui, t)
                    .clicked()
                {
                    rename_this = true;
                }
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    let w0 = cols[0].available_width();
                    if UxButton::secondary("Kirim via WAHA")
                        .icon(UxIcon::Send)
                        .min_size(Vec2::new(w0, 30.0))
                        .show(&mut cols[0], t)
                        .on_hover_text("Kirim resit ini ke Guru via WhatsApp (WAHA)")
                        .clicked()
                    {
                        send_waha_this = true;
                    }
                    let w1 = cols[1].available_width();
                    if UxButton::secondary("Buka Lokasi")
                        .icon(UxIcon::ExternalLink)
                        .min_size(Vec2::new(w1, 30.0))
                        .show(&mut cols[1], t)
                        .clicked()
                    {
                        open_location = true;
                    }
                });
                ui.add_space(6.0);
                let mali_btn_label = if mali_push_busy {
                    "Mengirim ke Mali\u{2026}"
                } else {
                    "Kirim ke Mali"
                };
                if UxButton::secondary(mali_btn_label)
                    .icon(UxIcon::CloudSync)
                    .busy(mali_push_busy)
                    .enabled(!mali_push_busy)
                    .min_size(Vec2::new(full_w, 30.0))
                    .corner_radius(9)
                    .show(ui, t)
                    .on_hover_text("Kirim dokumen RM ini ke pembukuan Mali (Fiş / Draft Fiş)")
                    .clicked()
                {
                    push_mali_this = true;
                }

                ui.add_space(10.0);
                egui::CollapsingHeader::new(t.semibold("Teks Terbaca", 12.0, t.ink_2))
                    .default_open(false)
                    .show(ui, |ui| {
                        let preview_text = if item.raw_text.trim().is_empty() {
                            "(Tidak ada teks terbaca)"
                        } else {
                            item.raw_text.as_str()
                        };
                        egui::ScrollArea::vertical()
                            .max_height(160.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut preview_text.to_string())
                                        .font(mono_font(11.0))
                                        .desired_width(f32::INFINITY)
                                        .interactive(false),
                                );
                            });
                    });
                ui.add_space(12.0);
            });

        if let Some(next_id) = nav_target_id {
            self.selected_item_id = Some(next_id);
        }
        if close_inspector {
            self.selected_item_id = None;
        }
        if field_edited {
            let template = self.config.template.clone();
            let (target_subfolder, target_dir) =
                self.compute_target_location(&self.items[idx].path, &self.items[idx].parsed);
            let item = &mut self.items[idx];
            item.target_subfolder = target_subfolder;
            item.target_dir = target_dir.clone();
            if !matches!(item.status, ItemStatus::Renamed) {
                item.status = Self::evaluate_item_status(
                    &item.original_name,
                    &item.parsed,
                    &template,
                    None,
                    &item.path,
                    &target_dir,
                );
                item.selected = matches!(item.status, ItemStatus::Ready);
            }
            self.recompute_targets();
        }
        if rename_this {
            self.rename_indices(&[idx], Some(ctx));
        }
        if send_waha_this {
            self.open_waha_send_modal_for_items(&[sel_id]);
        }
        if push_mali_this {
            if self.config.mali.api_token.trim().is_empty() {
                self.settings_tab = SettingsTab::MaliIntegration;
                self.settings_open = true;
                self.push_toast(
                    ToastKind::Info,
                    "Tempel Token API Mali terlebih dahulu untuk mengirim resit ke Mali.",
                    false,
                );
            } else {
                self.start_mali_push_items(&[sel_id], true, Some(ctx));
            }
        }
        if open_location {
            let path = self.items[idx].path.clone();
            if let Err(e) = platform::reveal_in_file_manager(&path) {
                self.push_toast(ToastKind::Error, e, false);
            }
        }
    }

    fn render_bottom_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, t: &UxTokens) {
        let total = self.items.len();
        let selected_count = self
            .items
            .iter()
            .filter(|i| i.selected && !i.status.is_done())
            .count();

        let mali_candidate_ids: Vec<u64> = if self.config.mali.enabled {
            let selected_rm: Vec<u64> = self
                .items
                .iter()
                .filter(|i| {
                    i.selected
                        && i.mali_synced.is_none()
                        && is_rm_currency(&i.parsed.currency, &i.parsed.amount)
                })
                .map(|i| i.id)
                .collect();
            if !selected_rm.is_empty() {
                selected_rm
            } else {
                let done_rm: Vec<u64> = self
                    .items
                    .iter()
                    .filter(|i| {
                        i.status.is_done()
                            && i.mali_synced.is_none()
                            && is_rm_currency(&i.parsed.currency, &i.parsed.amount)
                    })
                    .map(|i| i.id)
                    .collect();
                if !done_rm.is_empty() {
                    done_rm
                } else {
                    self.items
                        .iter()
                        .filter(|i| {
                            i.mali_synced.is_none()
                                && is_rm_currency(&i.parsed.currency, &i.parsed.amount)
                        })
                        .map(|i| i.id)
                        .collect()
                }
            }
        } else {
            Vec::new()
        };

        let mut trigger_rename = false;
        let mut trigger_mali_batch = false;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(t.semibold(format!("{selected_count} dipilih"), 13.0, t.ink));
            ui.label(regular(format!("dari {total} file"), 13.0, t.ink_2));
            let shortcut_text = if self.config.mali.enabled {
                "Ctrl+V · Ctrl+R · Ctrl+Z"
            } else {
                "Ctrl+V Tempel · Ctrl+R Rename · Ctrl+Z Undo"
            };
            if ui.available_width() > 740.0 {
                ui.add_space(6.0);
                ui.label(regular(shortcut_text, 11.2, t.ink_3));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                let cta_text = format!("Rename Terpilih ({selected_count} File)");
                if UxButton::primary(&cta_text)
                    .icon(UxIcon::Check)
                    .enabled(selected_count > 0)
                    .min_size(Vec2::new(186.0, 34.0))
                    .corner_radius(11)
                    .show(ui, t)
                    .clicked()
                {
                    trigger_rename = true;
                }

                let undo_label = if self.undo_last_count > 0 {
                    format!("Undo Terakhir ({} file)", self.undo_last_count)
                } else {
                    "Undo Terakhir".to_string()
                };
                if UxButton::secondary(&undo_label)
                    .icon(UxIcon::Undo)
                    .enabled(self.undo_last_count > 0)
                    .min_size(Vec2::new(146.0, 34.0))
                    .corner_radius(10)
                    .show(ui, t)
                    .on_hover_text("Batalkan batch rename terakhir (Ctrl+Z)")
                    .clicked()
                {
                    self.perform_undo();
                }

                if UxButton::secondary("Ekspor Excel / CSV")
                    .icon(UxIcon::Download)
                    .enabled(total > 0)
                    .min_size(Vec2::new(144.0, 34.0))
                    .corner_radius(10)
                    .show(ui, t)
                    .on_hover_text("Ekspor rekap seluruh dokumen ke Excel (.xlsx) atau CSV UTF-8")
                    .clicked()
                {
                    self.export_rekap_manual();
                }

                if self.config.mali.enabled {
                    let mali_n = mali_candidate_ids.len();
                    let mali_lbl = if self.mali_push_in_progress {
                        "Mengirim ke Mali\u{2026}".to_string()
                    } else if mali_n > 0 {
                        format!("Kirim RM ke Mali ({mali_n})")
                    } else {
                        "Kirim RM ke Mali".to_string()
                    };
                    if UxButton::secondary(&mali_lbl)
                        .icon(UxIcon::CloudSync)
                        .busy(self.mali_push_in_progress)
                        .enabled(mali_n > 0 && !self.mali_push_in_progress)
                        .min_size(Vec2::new(138.0, 34.0))
                        .corner_radius(10)
                        .show(ui, t)
                        .on_hover_text(
                            "Kirim resit & tagihan RM yang belum tersinkron ke pembukuan Mali",
                        )
                        .clicked()
                    {
                        trigger_mali_batch = true;
                    }
                }
            });
        });

        if trigger_rename {
            self.rename_selected_with_ctx(Some(ctx));
        }
        if trigger_mali_batch {
            if self.config.mali.api_token.trim().is_empty() {
                self.settings_tab = SettingsTab::MaliIntegration;
                self.settings_open = true;
                self.push_toast(
                    ToastKind::Info,
                    "Tempel Token API Mali terlebih dahulu untuk mengirim resit ke Mali.",
                    false,
                );
            } else {
                self.start_mali_push_items(&mali_candidate_ids, true, Some(ctx));
            }
        }
    }

    fn start_mali_connection_test(&mut self, ctx: &egui::Context) {
        self.mali_state =
            MaliStatusState::Working("Memeriksa koneksi ke server Mali\u{2026}".into());
        let cfg = self.config.mali.clone();
        let tx = self.mali_tx.clone();
        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            let res = test_mali_connection(&cfg).map(|info| info.summary);
            let _ = tx.send(MaliMsg::PingResult(res));
            repaint_ctx.request_repaint();
        });
    }

    fn start_mali_bootstrap_sync(&mut self, ctx: &egui::Context) {
        self.mali_state = MaliStatusState::Working(
            "Menarik daftar murid, guru, wali & akun kas/bank\u{2026}".into(),
        );
        let cfg = self.config.mali.clone();
        let tx = self.mali_tx.clone();
        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            let res = fetch_mali_bootstrap(&cfg);
            let _ = tx.send(MaliMsg::BootstrapResult(res));
            repaint_ctx.request_repaint();
        });
    }

    pub fn start_mali_push_items(
        &mut self,
        item_ids: &[u64],
        is_manual: bool,
        ctx: Option<&egui::Context>,
    ) {
        let mut jobs = Vec::new();
        for &id in item_ids {
            let Some(item) = self.items.iter().find(|i| i.id == id) else {
                continue;
            };
            jobs.push(MaliPushJob {
                item_id: item.id,
                file_path: item.path.clone(),
                filename: item.original_name.clone(),
                parsed: item.parsed.clone(),
                raw_text: item.raw_text.clone(),
                wa_already_sent: item.wa_sent_to.is_some(),
                wa_as_doc: self.config.waha.send_all_as_document,
                is_manual,
            });
        }
        if jobs.is_empty() {
            return;
        }
        self.mali_push_in_progress = true;
        let cfg = self.config.mali.clone();
        let tx = self.mali_tx.clone();
        let repaint_ctx = ctx.cloned();

        thread::spawn(move || {
            let mut pushed = 0usize;
            let mut deduplicated = 0usize;
            let mut skipped_non_rm = 0usize;
            let mut skipped_bills = 0usize;
            let mut failed = 0usize;
            let mut first_err: Option<String> = None;

            for job in jobs {
                let item_id = job.item_id;
                let res = push_item_to_mali(&cfg, &job);
                match &res {
                    Ok(MaliPushOutcome::Pushed {
                        deduplicated: true, ..
                    }) => deduplicated += 1,
                    Ok(MaliPushOutcome::Pushed {
                        deduplicated: false,
                        ..
                    }) => pushed += 1,
                    Ok(MaliPushOutcome::SkippedNonRm { .. }) => skipped_non_rm += 1,
                    Ok(MaliPushOutcome::SkippedBillsDisabled) => skipped_bills += 1,
                    Err(e) => {
                        failed += 1;
                        if first_err.is_none() {
                            first_err = Some(e.clone());
                        }
                    }
                }
                let _ = tx.send(MaliMsg::PushItemResult {
                    item_id,
                    result: res,
                });
                if let Some(ref c) = repaint_ctx {
                    c.request_repaint();
                }
            }

            let _ = tx.send(MaliMsg::PushBatchFinished {
                pushed,
                deduplicated,
                skipped_non_rm,
                skipped_bills,
                failed,
                first_err,
            });
            if let Some(ref c) = repaint_ctx {
                c.request_repaint();
            }
        });
    }

    fn start_waha_connection_test(&mut self, ctx: &egui::Context) {
        self.waha_test_state = WahaTestState::Testing;
        let cfg = self.config.waha.clone();
        let tx = self.waha_tx.clone();
        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            let res = test_waha_connection(&cfg);
            let _ = tx.send(WahaMsg::TestResult(res));
            repaint_ctx.request_repaint();
        });
    }

    fn start_waha_send_batch(&mut self, ctx: &egui::Context) {
        if self.config.waha.base_url.trim().is_empty() {
            self.waha_modal.summary_msg = Some((
                false,
                "URL server WAHA belum diatur. Klik 'Buka Pengaturan WAHA & Guru' terlebih dahulu."
                    .to_string(),
            ));
            return;
        }

        let mut jobs: Vec<WahaBatchJob> = Vec::new();
        for (entry_idx, entry) in self.waha_modal.entries.iter().enumerate() {
            if !entry.selected {
                continue;
            }
            let (recipient_label, raw_phone) = match entry.teacher_idx {
                Some(t_idx) => match self.config.teachers.get(t_idx) {
                    Some(t) => (t.name.clone(), t.phone.clone()),
                    None => {
                        self.waha_modal.summary_msg = Some((
                            false,
                            format!(
                                "Kontak Guru untuk '{}' tidak ditemukan. Pilih ulang penerima.",
                                entry.filename
                            ),
                        ));
                        return;
                    }
                },
                None => {
                    let lbl = if entry.manual_name.trim().is_empty() {
                        entry.manual_phone.trim().to_string()
                    } else {
                        entry.manual_name.trim().to_string()
                    };
                    (lbl, entry.manual_phone.clone())
                }
            };

            let normalized_chat_id = match normalize_wa_chat_id(&raw_phone) {
                Ok((_, jid)) => jid,
                Err(e) => {
                    self.waha_modal.summary_msg = Some((
                        false,
                        format!("Nomor WA untuk '{}' tidak valid: {e}", entry.filename),
                    ));
                    return;
                }
            };

            let file_sha256 = if entry.file_sha256.is_empty() && entry.file_path.is_file() {
                compute_file_sha256(&entry.file_path)
            } else {
                entry.file_sha256.clone()
            };

            jobs.push(WahaBatchJob {
                entry_idx,
                item_id: entry.item_id,
                history_id: None,
                file_path: entry.file_path.clone(),
                filename: entry.filename.clone(),
                file_sha256,
                student_name: entry.parsed.student_name.clone(),
                amount: entry.parsed.amount.clone(),
                date: entry.parsed.date.clone(),
                recipient_label,
                chat_id: normalized_chat_id,
                caption: entry.caption.clone(),
            });
        }

        if jobs.is_empty() {
            self.waha_modal.summary_msg = Some((
                false,
                "Pilih minimal satu resit untuk dikirim via WAHA.".to_string(),
            ));
            return;
        }

        let total = jobs.len();
        self.waha_modal.sending_in_progress = true;
        self.waha_modal.sending_done = 0;
        self.waha_modal.sending_total = total;
        self.waha_modal.sending_label = format!("Menyiapkan pengiriman {total} resit\u{2026}");
        self.waha_modal.summary_msg = None;
        self.waha_modal.open_picker_id = None;

        let opts = WahaSendOptions {
            fast_test_mode: false,
            force_resend: self.waha_modal.force_resend,
            seed_override: None,
        };
        self.spawn_waha_batch_worker(jobs, opts, false, ctx);
    }

    fn start_waha_retry_pending(&mut self, ctx: &egui::Context) {
        if self.waha_retry_in_progress || self.waha_modal.sending_in_progress {
            return;
        }
        if self.config.waha.base_url.trim().is_empty() {
            self.push_toast(
                ToastKind::Error,
                "URL server WAHA belum diatur. Isi URL WAHA pada tab WAHA & Anti-Ban.",
                false,
            );
            return;
        }

        let mut jobs: Vec<WahaBatchJob> = Vec::new();
        for (idx, rec) in self.waha_ledger.records.iter().enumerate() {
            if !matches!(
                rec.status,
                WahaHistoryStatus::PendingRetry { .. } | WahaHistoryStatus::Failed { .. }
            ) {
                continue;
            }
            let matched_item_id = self
                .items
                .iter()
                .find(|i| i.path == rec.file_path)
                .map(|i| i.id)
                .unwrap_or(0);
            jobs.push(WahaBatchJob {
                entry_idx: idx,
                item_id: matched_item_id,
                history_id: Some(rec.id.clone()),
                file_path: rec.file_path.clone(),
                filename: rec.filename.clone(),
                file_sha256: rec.file_sha256.clone(),
                student_name: rec.student_name.clone(),
                amount: rec.amount.clone(),
                date: rec.date.clone(),
                recipient_label: rec.recipient_name.clone(),
                chat_id: rec.chat_id.clone(),
                caption: rec.caption.clone(),
            });
        }

        if jobs.is_empty() {
            self.push_toast(
                ToastKind::Info,
                "Tidak ada resit tertunda atau gagal untuk dikirim ulang.",
                false,
            );
            return;
        }

        self.waha_retry_in_progress = true;
        self.waha_retry_label = format!("Menyiapkan kirim ulang {} resit\u{2026}", jobs.len());
        let opts = WahaSendOptions {
            fast_test_mode: false,
            force_resend: true,
            seed_override: None,
        };
        self.spawn_waha_batch_worker(jobs, opts, true, ctx);
    }

    fn spawn_waha_batch_worker(
        &self,
        jobs: Vec<WahaBatchJob>,
        opts: WahaSendOptions,
        from_retry_tab: bool,
        ctx: &egui::Context,
    ) {
        let waha_cfg = self.config.waha.clone();
        let mut ledger = self.waha_ledger.clone();
        let ledger_path = self.waha_ledger_path.clone();
        let tx = self.waha_tx.clone();
        let repaint_ctx = ctx.clone();

        thread::spawn(move || {
            let report = execute_waha_batch_safe(&waha_cfg, &jobs, &mut ledger, opts, |ev| {
                match ev {
                    WahaBatchEvent::Progress {
                        entry_idx,
                        done,
                        total,
                        label,
                    } => {
                        let _ = tx.send(WahaMsg::SendProgress {
                            from_retry_tab,
                            entry_idx,
                            done,
                            total,
                            label,
                        });
                    }
                    WahaBatchEvent::ItemDone {
                        entry_idx,
                        item_id,
                        recipient_label,
                        outcome,
                    } => {
                        let _ = tx.send(WahaMsg::SendItemResult {
                            from_retry_tab,
                            entry_idx,
                            item_id,
                            recipient_label,
                            outcome,
                        });
                    }
                }
                repaint_ctx.request_repaint();
            });
            let _ = ledger.save_to(&ledger_path);
            let _ = tx.send(WahaMsg::LedgerUpdated(Box::new(ledger)));
            let _ = tx.send(WahaMsg::SendFinished {
                from_retry_tab,
                report,
            });
            repaint_ctx.request_repaint();
        });
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, t: &UxTokens) {
        let mut close_clicked = false;
        let mut should_save = false;
        let mut theme_changed = false;
        let mut targets_changed = false;
        let mut trigger_waha_test = false;
        let mut trigger_waha_retry = false;
        let mut clear_sent_history = false;
        let mut trigger_mali_ping = false;
        let mut trigger_mali_bootstrap = false;
        let mut explorer_action: Option<bool> = None;
        let rm = self.config.reduced_motion;
        let pending_waha_n = self.waha_ledger.pending_or_failed_count();

        let scroll_max_h = (ctx.screen_rect().height() - 190.0).clamp(240.0, 505.0);
        let modal_cfg = UxModalConfig {
            id: "settings_modal",
            title: "Pengaturan ResitRapih",
            subtitle:
                "Konfigurasi folder arsip, ekspor, OCR, AI Vision, proteksi Anti-Ban WAHA, dan integrasi Mali",
            icon: UxIcon::Sliders,
            width: 760.0,
            closable: true,
            suppress_backdrop_close: false,
        };

        let (backdrop_or_x_closed, ()) = ux_modal(ctx, &modal_cfg, t, rm, |ui| {
            // #416 Sliding Pill 5-Tab Segmented Control
            let mut tab_idx = match self.settings_tab {
                SettingsTab::FolderAndArchive => 0,
                SettingsTab::OcrAndAi => 1,
                SettingsTab::WahaAndTeachers => 2,
                SettingsTab::WahaHistory => 3,
                SettingsTab::MaliIntegration => 4,
            };
            let tabs = [
                SegTab {
                    label: "Folder & Ekspor",
                    count: None,
                },
                SegTab {
                    label: "OCR & AI",
                    count: None,
                },
                SegTab {
                    label: "WAHA & Guru",
                    count: if self.config.teachers.is_empty() {
                        None
                    } else {
                        Some(self.config.teachers.len())
                    },
                },
                SegTab {
                    label: "Riwayat WAHA",
                    count: if pending_waha_n == 0 {
                        None
                    } else {
                        Some(pending_waha_n)
                    },
                },
                SegTab {
                    label: "Integrasi Mali",
                    count: if self.config.mali.cached_students.is_empty() {
                        None
                    } else {
                        Some(self.config.mali.cached_students.len())
                    },
                },
            ];
            if ux_segmented_tabs(ui, "settings_header_tabs", &tabs, &mut tab_idx, t, rm) {
                self.settings_tab = match tab_idx {
                    0 => SettingsTab::FolderAndArchive,
                    1 => SettingsTab::OcrAndAi,
                    2 => SettingsTab::WahaAndTeachers,
                    3 => SettingsTab::WahaHistory,
                    _ => SettingsTab::MaliIntegration,
                };
            }

            ui.add_space(12.0);

            egui::ScrollArea::vertical()
                .id_salt("settings_body_scroll")
                .max_height(scroll_max_h)
                .show(ui, |ui| match self.settings_tab {
                    SettingsTab::FolderAndArchive => {
                        self.render_settings_tab_folder_archive(
                            ui,
                            t,
                            &mut should_save,
                            &mut theme_changed,
                            &mut targets_changed,
                            &mut explorer_action,
                        );
                    }
                    SettingsTab::OcrAndAi => {
                        self.render_settings_tab_ocr_ai(
                            ui,
                            t,
                            &mut should_save,
                            &mut theme_changed,
                        );
                    }
                    SettingsTab::WahaAndTeachers => {
                        self.render_settings_tab_waha_teachers(
                            ui,
                            t,
                            &mut should_save,
                            &mut trigger_waha_test,
                        );
                    }
                    SettingsTab::WahaHistory => {
                        self.render_settings_tab_waha_history(
                            ui,
                            t,
                            &mut trigger_waha_retry,
                            &mut clear_sent_history,
                        );
                    }
                    SettingsTab::MaliIntegration => {
                        self.render_settings_tab_mali(
                            ui,
                            t,
                            &mut should_save,
                            &mut trigger_mali_ping,
                            &mut trigger_mali_bootstrap,
                        );
                    }
                });

            ui.add_space(12.0);
            paint_hairline(ui, t.line);
            ui.add_space(12.0);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if UxButton::primary("Simpan & Tutup")
                    .icon(UxIcon::Check)
                    .min_size(Vec2::new(152.0, 34.0))
                    .corner_radius(10)
                    .show(ui, t)
                    .clicked()
                {
                    should_save = true;
                    close_clicked = true;
                }
            });
        });

        if backdrop_or_x_closed || close_clicked {
            self.settings_open = false;
        }
        if targets_changed {
            self.recompute_targets();
        }
        if theme_changed {
            self.apply_theme(ctx);
        }
        if should_save {
            self.save_config();
        }
        if trigger_waha_test {
            self.start_waha_connection_test(ctx);
        }
        if trigger_waha_retry {
            self.start_waha_retry_pending(ctx);
        }
        if trigger_mali_ping {
            self.start_mali_connection_test(ctx);
        }
        if trigger_mali_bootstrap {
            self.start_mali_bootstrap_sync(ctx);
        }
        if clear_sent_history {
            self.waha_ledger.clear_sent_records();
            let _ = self.waha_ledger.save_to(&self.waha_ledger_path);
            self.push_toast(
                ToastKind::Info,
                "Riwayat WAHA yang sudah terkirim telah dibersihkan.",
                false,
            );
        }
        if let Some(register) = explorer_action {
            let res = if register {
                platform::register_explorer_menu()
            } else {
                platform::unregister_explorer_menu()
            };
            self.explorer_menu_registered = platform::is_explorer_menu_registered();
            match res {
                Ok(msg) => self.push_toast(ToastKind::Success, msg, false),
                Err(err) => self.push_toast(ToastKind::Info, err, false),
            }
        }
    }

    fn render_settings_tab_folder_archive(
        &mut self,
        ui: &mut egui::Ui,
        t: &UxTokens,
        should_save: &mut bool,
        theme_changed: &mut bool,
        targets_changed: &mut bool,
        explorer_action: &mut Option<bool>,
    ) {
        let rm = self.config.reduced_motion;

        ui.horizontal(|ui| {
            ui.label(t.semibold("Tema & Efek Kaca Transparan Blur", 12.8, t.ink));
            ui.add_space(6.0);
            if self.config.theme.is_blur() && !self.config.reduced_motion {
                ux_status_pill(ui, "Kaca Blur Aktif", t.mint_fg, t.mint_bg, t.mint_dot, t);
            } else if self.config.theme.is_blur() && self.config.reduced_motion {
                ux_status_pill(
                    ui,
                    "Solid (Reduced Motion)",
                    t.warn_fg,
                    t.warn_bg,
                    t.warn_dot,
                    t,
                );
            }
        });
        ui.add_space(5.0);

        let all_themes = [
            ThemeMode::Light,
            ThemeMode::Dark,
            ThemeMode::LightBlur,
            ThemeMode::DarkBlur,
        ];
        ui.columns(2, |cols| {
            for (idx, mode) in all_themes.iter().copied().enumerate() {
                let col = &mut cols[idx % 2];
                if ux_radio(col, self.config.theme == mode, mode.label(), t, rm).clicked() {
                    self.config.theme = mode;
                    *should_save = true;
                    *theme_changed = true;
                }
                col.add_space(2.0);
            }
        });

        ui.add_space(6.0);
        let blur_slider_enabled = self.config.theme.is_blur() && !self.config.reduced_motion;
        ui.add_enabled_ui(blur_slider_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                ui.label(regular("Tingkat Kepekatan Kaca:", 11.8, t.ink_2));
                let mut pct = self.config.clamped_glass_opacity_pct();
                if ui
                    .add(
                        egui::Slider::new(&mut pct, MIN_GLASS_OPACITY_PCT..=MAX_GLASS_OPACITY_PCT)
                            .suffix("%"),
                    )
                    .changed()
                {
                    self.config.glass_opacity_pct = pct;
                    *should_save = true;
                    *theme_changed = true;
                }
                for (chip_lbl, preset_pct) in [
                    ("Bening 74%", 74u8),
                    ("Seimbang 82%", 82u8),
                    ("Pekat 90%", 90u8),
                ] {
                    let is_active = self.config.clamped_glass_opacity_pct() == preset_pct
                        && blur_slider_enabled;
                    if paint_preset_pill(ui, chip_lbl, is_active, blur_slider_enabled, t).clicked()
                    {
                        self.config.glass_opacity_pct = preset_pct;
                        *should_save = true;
                        *theme_changed = true;
                    }
                }
            });
        });
        if self.config.theme.is_blur() && self.config.reduced_motion {
            ui.add_space(3.0);
            ui.label(regular(
                "Mode Reduced Motion aktif pada tab OCR & AI sehingga latar kaca sementara dibuat solid agar nyaman di mata.",
                11.0,
                t.ink_3,
            ));
        }

        ui.add_space(8.0);
        paint_hairline(ui, t.line);
        ui.add_space(7.0);

        ui.label(t.semibold("Pengelompokan Subfolder Otomatis", 12.8, t.ink));
        ui.add_space(4.0);
        if ux_switch(
            ui,
            &mut self.config.organize_into_folders,
            "Kelompokkan hasil rename ke dalam subfolder otomatis (Rekomendasi)",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
            *targets_changed = true;
        }
        ui.add_space(2.0);
        ui.label(regular(
            "Saat aktif, resit yang di-rename otomatis dipindahkan ke subfolder sesuai pola di bawah. Matikan jika ingin me-rename langsung di folder asal.",
            11.2,
            t.ink_2,
        ));

        ui.add_space(8.0);
        paint_hairline(ui, t.line);
        ui.add_space(7.0);

        ui.label(t.semibold("Folder Utama Arsip", 12.8, t.ink));
        ui.add_space(5.0);

        let output_root_snapshot = self.config.output_root_folder.clone();
        egui::Frame::new()
            .fill(t.surface_2)
            .stroke(Stroke::new(1.0_f32, t.line))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    if let Some(root) = &output_root_snapshot {
                        paint_icon(ui.painter(), ic_r, UxIcon::Folder, t.accent);
                        ui.label(t.semibold("Folder Utama Kustom:", 11.8, t.ink));
                        ui.label(mono(root.display().to_string(), 11.2, t.accent));
                    } else {
                        paint_icon(ui.painter(), ic_r, UxIcon::Folder, t.ink_2);
                        ui.label(t.semibold("Mengikuti Folder Sumber Aktif", 11.8, t.ink));
                        if let Some(active) = &self.active_folder {
                            ui.label(mono(active.display().to_string(), 11.0, t.ink_2));
                        }
                    }
                });
            });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let start_dir = output_root_snapshot
                .as_deref()
                .or(self.active_folder.as_deref());
            if UxButton::secondary("Pilih Folder Utama\u{2026}")
                .icon(UxIcon::Folder)
                .min_size(Vec2::new(164.0, 29.0))
                .show(ui, t)
                .clicked()
            {
                if let Some(dir) = platform::pick_folder(start_dir) {
                    self.config.output_root_folder = Some(dir);
                    *should_save = true;
                    *targets_changed = true;
                }
            }
            if UxButton::secondary("Gunakan Folder Sumber")
                .enabled(self.config.output_root_folder.is_some())
                .min_size(Vec2::new(164.0, 29.0))
                .show(ui, t)
                .clicked()
            {
                self.config.output_root_folder = None;
                *should_save = true;
                *targets_changed = true;
            }
        });

        ui.add_space(8.0);
        paint_hairline(ui, t.line);
        ui.add_space(7.0);

        ui.label(t.semibold("Struktur Subfolder", 12.8, t.ink));
        ui.add_space(5.0);
        ui.columns(2, |cols| {
            for (idx, (label, tpl)) in SUBFOLDER_PRESETS.iter().enumerate() {
                let col = &mut cols[idx % 2];
                if ux_radio(col, self.config.subfolder_template == *tpl, label, t, rm).clicked() {
                    self.config.subfolder_template = (*tpl).to_string();
                    *should_save = true;
                    *targets_changed = true;
                }
                col.add_space(2.0);
            }
        });

        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            ui.label(regular("Pola Kustom:", 11.8, t.ink_2));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.config.subfolder_template)
                        .font(mono_font(11.8))
                        .desired_width(260.0)
                        .hint_text(DEFAULT_SUBFOLDER_TEMPLATE),
                )
                .changed()
            {
                *should_save = true;
                *targets_changed = true;
            }
            if UxButton::secondary("Reset Default")
                .min_size(Vec2::new(96.0, 26.0))
                .show(ui, t)
                .clicked()
            {
                self.config.subfolder_template = DEFAULT_SUBFOLDER_TEMPLATE.to_string();
                *should_save = true;
                *targets_changed = true;
            }
        });

        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            for token in [
                "{category}",
                "{year}-{month}",
                "{year}",
                "{month}",
                "{vendor}",
                "{student}",
            ] {
                if paint_token_chip(ui, token, t).clicked() {
                    append_subfolder_token(&mut self.config.subfolder_template, token);
                    *should_save = true;
                    *targets_changed = true;
                }
            }
        });

        ui.add_space(6.0);
        let sim_receipt = ParsedReceipt {
            date: "2026-11-27".to_string(),
            date_from_file_mtime: false,
            vendor: "MadrasahAlHikmah".to_string(),
            amount: "RM150".to_string(),
            currency: "RM".to_string(),
            invoice: "MAH-2026-088".to_string(),
            category: "Yuran Siswa".to_string(),
            is_student_fee: true,
            student_name: "Ahmad Fauzi".to_string(),
        };
        let sim_filename =
            render_target_filename(&self.config.template, &sim_receipt, Path::new("resit.pdf"));
        let sim_root = self
            .config
            .output_root_folder
            .as_deref()
            .map(|p| folder_badge_name(p, 22))
            .unwrap_or_else(|| "FolderUtama".to_string());
        let sim_sub = if self.config.organize_into_folders {
            format_subfolder_display(&render_target_subfolder(
                &self.config.subfolder_template,
                &sim_receipt,
            ))
        } else {
            String::new()
        };
        egui::Frame::new()
            .fill(t.surface_2)
            .stroke(Stroke::new(1.0_f32, t.line))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(t.semibold("SIMULASI LOKASI HASIL", 9.8, t.ink_3));
                ui.add_space(2.0);
                let mut job = LayoutJob::default();
                let prefix = if sim_sub.is_empty() {
                    format!("{sim_root} / ")
                } else {
                    format!("{} / {} / ", sim_root, sim_sub.replace('/', " / "))
                };
                job.append(
                    &prefix,
                    0.0,
                    TextFormat {
                        font_id: mono_font(11.2),
                        color: t.ink_2,
                        ..Default::default()
                    },
                );
                job.append(
                    &sim_filename,
                    0.0,
                    TextFormat {
                        font_id: mono_font(11.2),
                        color: t.accent,
                        ..Default::default()
                    },
                );
                ui.label(job);
            });

        ui.add_space(8.0);
        paint_hairline(ui, t.line);
        ui.add_space(7.0);

        ui.label(t.semibold("Opsi Pemindaian & Ekspor Rekap Otomatis", 12.8, t.ink));
        ui.add_space(4.0);
        if ux_switch(
            ui,
            &mut self.config.scan_subfolders,
            "Pindai juga file di dalam subfolder (Rekursif, maks. 4 tingkat)",
            true,
            t,
            rm,
        )
        .on_hover_text(
            "Default nonaktif agar subfolder arsip yang sudah rapi tidak terpindai ulang",
        )
        .changed()
        {
            *should_save = true;
        }
        ui.add_space(5.0);
        if ux_switch(
            ui,
            &mut self.config.auto_export_recap,
            "Perbarui otomatis Rekap_ResitRapih.xlsx & .csv di Folder Utama setelah rename / kirim WAHA",
            true,
            t,
            rm,
        )
        .on_hover_text(
            "Menyimpan rekap Excel (.xlsx) dengan angka numerik SUM() dan CSV UTF-8 otomatis tanpa langkah tambahan",
        )
        .changed()
        {
            *should_save = true;
        }

        ui.add_space(8.0);
        paint_hairline(ui, t.line);
        ui.add_space(7.0);

        ui.horizontal(|ui| {
            ui.label(t.semibold("Integrasi Menu Klik Kanan Windows Explorer", 12.8, t.ink));
            ui.add_space(6.0);
            if self.explorer_menu_registered {
                ux_status_pill(ui, "Terpasang", t.mint_fg, t.mint_bg, t.mint_dot, t);
            } else {
                ux_status_pill(ui, "Belum Terpasang", t.info_fg, t.info_bg, t.info_dot, t);
            }
        });
        ui.add_space(3.0);
        ui.label(regular(
            "Tambahkan pintasan 'Rapikan Struk dgn ResitRapih' saat klik kanan folder atau file PDF/JPG/PNG di Windows Explorer (tanpa perlu hak Administrator).",
            11.2,
            t.ink_2,
        ));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if UxButton::secondary("Pasang Menu Klik Kanan Explorer")
                .icon(UxIcon::ExternalLink)
                .min_size(Vec2::new(220.0, 29.0))
                .show(ui, t)
                .clicked()
            {
                *explorer_action = Some(true);
            }
            if UxButton::secondary("Hapus Menu Klik Kanan")
                .icon(UxIcon::Trash)
                .min_size(Vec2::new(172.0, 29.0))
                .show(ui, t)
                .clicked()
            {
                *explorer_action = Some(false);
            }
        });
    }

    fn render_settings_tab_ocr_ai(
        &mut self,
        ui: &mut egui::Ui,
        t: &UxTokens,
        should_save: &mut bool,
        theme_changed: &mut bool,
    ) {
        let rm = self.config.reduced_motion;

        ui.label(t.semibold("Mode Pembacaan Dokumen", 13.0, t.ink));
        ui.add_space(6.0);
        for mode in [
            OcrMode::OfflineOnly,
            OcrMode::HybridAiFallback,
            OcrMode::AiVisionAlways,
        ] {
            if ux_radio(ui, self.config.ocr_mode == mode, mode.label(), t, rm).clicked() {
                self.config.ocr_mode = mode;
                *should_save = true;
            }
            ui.add_space(3.0);
        }

        ui.add_space(10.0);
        paint_hairline(ui, t.line);
        ui.add_space(10.0);

        ui.label(t.semibold(
            "AI Vision API (Opsional untuk Mode Hibrida / AI)",
            13.0,
            t.ink,
        ));
        ui.add_space(6.0);

        egui::Grid::new("ai_settings_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(regular("Provider:", 12.5, t.ink_2));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for prov in [AiProvider::Gemini, AiProvider::OpenAiCompatible] {
                        if ux_radio(ui, self.config.ai_provider == prov, prov.label(), t, rm)
                            .clicked()
                        {
                            self.config.apply_provider_defaults(prov);
                            *should_save = true;
                        }
                    }
                });
                ui.end_row();

                ui.label(regular("Endpoint URL:", 12.5, t.ink_2));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.ai_endpoint)
                            .font(mono_font(12.0))
                            .desired_width(390.0),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label(regular("Model:", 12.5, t.ink_2));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.ai_model)
                            .font(mono_font(12.0))
                            .desired_width(260.0),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label(regular("API Key:", 12.5, t.ink_2));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.config.ai_api_key)
                                .password(!self.show_api_key)
                                .font(mono_font(12.0))
                                .desired_width(310.0)
                                .hint_text("Tempel API key di sini\u{2026}"),
                        )
                        .changed()
                    {
                        *should_save = true;
                    }
                    let eye_ic = if self.show_api_key {
                        UxIcon::EyeOff
                    } else {
                        UxIcon::Eye
                    };
                    let tip = if self.show_api_key {
                        "Sembunyikan API Key"
                    } else {
                        "Lihat API Key"
                    };
                    if ux_icon_button(ui, eye_ic, 28.0, true, tip, t).clicked() {
                        self.show_api_key = !self.show_api_key;
                    }
                });
                ui.end_row();
            });

        ui.add_space(12.0);
        paint_hairline(ui, t.line);
        ui.add_space(10.0);

        ui.label(t.semibold("Alias Vendor Kustom", 13.0, t.ink));
        ui.label(regular(
            "Contoh: jika di struk tertulis 'KOPERASI MAJU', ubah otomatis menjadi 'KoperasiMaju'.",
            11.5,
            t.ink_2,
        ));
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_alias_from)
                    .desired_width(210.0)
                    .hint_text("Teks di struk"),
            );
            ui.label(t.semibold("->", 12.0, t.ink_3));
            ui.add(
                egui::TextEdit::singleline(&mut self.new_alias_to)
                    .desired_width(185.0)
                    .hint_text("Nama vendor singkat"),
            );
            if UxButton::secondary("Tambah")
                .min_size(Vec2::new(82.0, 28.0))
                .show(ui, t)
                .clicked()
            {
                let from = self.new_alias_from.trim().to_string();
                let to = self.new_alias_to.trim().to_string();
                if !from.is_empty() && !to.is_empty() {
                    self.config.custom_vendor_aliases.push((from, to));
                    self.new_alias_from.clear();
                    self.new_alias_to.clear();
                    *should_save = true;
                }
            }
        });

        let mut remove_idx = None;
        for (i, (from, to)) in self.config.custom_vendor_aliases.iter().enumerate() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(mono(format!("{from} -> {to}"), 12.0, t.ink));
                if ux_icon_button(ui, UxIcon::Trash, 24.0, true, "Hapus alias", t).clicked() {
                    remove_idx = Some(i);
                }
            });
        }
        if let Some(i) = remove_idx {
            self.config.custom_vendor_aliases.remove(i);
            *should_save = true;
        }

        ui.add_space(12.0);
        paint_hairline(ui, t.line);
        ui.add_space(10.0);

        ui.label(t.semibold("Aksesibilitas & Gerakan", 13.0, t.ink));
        ui.add_space(6.0);
        let mut next_rm = self.config.reduced_motion;
        if ux_switch(
            ui,
            &mut next_rm,
            "Kurangi animasi & transparansi kaca (Reduced Motion)",
            true,
            t,
            rm,
        )
        .on_hover_text(
            "Matikan transisi geser pada tab/sakelar/modal serta ubah tema kaca blur menjadi solid",
        )
        .changed()
        {
            self.config.reduced_motion = next_rm;
            *should_save = true;
            *theme_changed = true;
        }
    }

    fn render_settings_tab_waha_teachers(
        &mut self,
        ui: &mut egui::Ui,
        t: &UxTokens,
        should_save: &mut bool,
        trigger_waha_test: &mut bool,
    ) {
        let rm = self.config.reduced_motion;

        ui.label(t.semibold("Konfigurasi Server WAHA (WhatsApp HTTP API)", 13.0, t.ink));
        ui.add_space(6.0);

        egui::Grid::new("waha_settings_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(regular("URL Server WAHA:", 12.5, t.ink_2));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.waha.base_url)
                            .font(mono_font(12.0))
                            .desired_width(390.0)
                            .hint_text("http://localhost:3000 atau https://waha.domain.com"),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label(regular("Nama Sesi:", 12.5, t.ink_2));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.waha.session)
                            .font(mono_font(12.0))
                            .desired_width(210.0)
                            .hint_text("default"),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label(regular("API Key WAHA:", 12.5, t.ink_2));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.config.waha.api_key)
                                .password(!self.show_waha_api_key)
                                .font(mono_font(12.0))
                                .desired_width(310.0)
                                .hint_text("Header X-Api-Key (opsional)"),
                        )
                        .changed()
                    {
                        *should_save = true;
                    }
                    let eye_ic = if self.show_waha_api_key {
                        UxIcon::EyeOff
                    } else {
                        UxIcon::Eye
                    };
                    let tip = if self.show_waha_api_key {
                        "Sembunyikan API Key WAHA"
                    } else {
                        "Lihat API Key WAHA"
                    };
                    if ux_icon_button(ui, eye_ic, 28.0, true, tip, t).clicked() {
                        self.show_waha_api_key = !self.show_waha_api_key;
                    }
                });
                ui.end_row();
            });

        ui.add_space(10.0);
        if ux_switch(
            ui,
            &mut self.config.waha.auto_prompt_after_rename,
            "Kirim otomatis pasca-rename resit yuran siswa",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
        }
        ui.add_space(5.0);
        if ux_switch(
            ui,
            &mut self.config.waha.send_all_as_document,
            "Kirim semua file sebagai dokumen (termasuk JPG/PNG)",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            let testing = matches!(self.waha_test_state, WahaTestState::Testing);
            let btn_lbl = if testing {
                "Memeriksa\u{2026}"
            } else {
                "Tes Koneksi WAHA"
            };
            if UxButton::secondary(btn_lbl)
                .icon(UxIcon::Refresh)
                .busy(testing)
                .min_size(Vec2::new(150.0, 32.0))
                .show(ui, t)
                .clicked()
            {
                *should_save = true;
                *trigger_waha_test = true;
            }
            match &self.waha_test_state {
                WahaTestState::Idle => {}
                WahaTestState::Testing => {
                    ui.label(regular(
                        "Memeriksa koneksi ke server WAHA\u{2026}",
                        12.0,
                        t.ink_2,
                    ));
                }
                WahaTestState::Ok(msg) => {
                    egui::Frame::new()
                        .fill(t.mint_bg)
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, UxIcon::Check, t.mint_fg);
                                ui.label(t.semibold(msg, 11.5, t.mint_fg));
                            });
                        });
                }
                WahaTestState::Err(err) => {
                    egui::Frame::new()
                        .fill(t.danger_bg)
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, UxIcon::AlertCircle, t.danger_fg);
                                ui.label(t.semibold(err, 11.5, t.danger_fg));
                            });
                        });
                }
            }
        });

        ui.add_space(10.0);
        paint_hairline(ui, t.line);
        ui.add_space(8.0);

        // 7-Layer WhatsApp Anti-Ban Engine Configuration (flat on modal surface, max 2 nesting levels)
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_icon(ui.painter(), ic_r, UxIcon::Shield, t.accent);
            ui.label(t.semibold("Proteksi Anti-Ban WhatsApp (7 Lapis)", 13.0, t.ink));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ux_status_pill(
                    ui,
                    self.config.waha.anti_ban.preset.label(),
                    t.mint_fg,
                    t.mint_bg,
                    t.mint_dot,
                    t,
                );
            });
        });
        ui.add_space(4.0);
        ui.label(regular(
            "Menjaga nomor WhatsApp tetap aman dari pembatasan otomatis saat mengirim banyak resit ke Guru.",
            11.2,
            t.ink_2,
        ));
        ui.add_space(7.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 5.0);
            for preset in [
                AntiBanPreset::StandardSafe,
                AntiBanPreset::StrictWarmup,
                AntiBanPreset::Custom,
            ] {
                if ux_radio(
                    ui,
                    self.config.waha.anti_ban.preset == preset,
                    preset.label(),
                    t,
                    rm,
                )
                .clicked()
                {
                    self.config.waha.anti_ban.apply_preset(preset);
                    *should_save = true;
                }
            }
        });

        ui.add_space(7.0);
        let ab = &mut self.config.waha.anti_ban;
        ui.columns(2, |cols| {
            if ux_switch(
                &mut cols[0],
                &mut ab.verify_contact_exists,
                "1. Cek nomor terdaftar (check-exists)",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }
            cols[0].add_space(4.0);
            if ux_switch(
                &mut cols[0],
                &mut ab.send_seen_and_typing,
                "2. Baca & ketik alami (sendSeen+Typing)",
                true,
                t,
                rm,
            )
            .changed()
            {
                self.config.waha.humanize_typing = ab.send_seen_and_typing;
                *should_save = true;
            }
            cols[0].add_space(4.0);
            if ux_switch(
                &mut cols[0],
                &mut ab.randomize_delays,
                "3. Jeda acak anti-burst antar resit",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }
            cols[0].add_space(4.0);
            if ux_switch(
                &mut cols[0],
                &mut ab.enforce_rate_limits,
                "4. Batas aman per menit / jam / hari",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }

            if ux_switch(
                &mut cols[1],
                &mut ab.vary_greeting_closing,
                "5. Variasi salam & penutup alami",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }
            cols[1].add_space(4.0);
            if ux_switch(
                &mut cols[1],
                &mut ab.prevent_duplicate_send,
                "6. Cegah kirim ganda (10 menit)",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }
            cols[1].add_space(4.0);
            if ux_switch(
                &mut cols[1],
                &mut ab.circuit_breaker_enabled,
                "7. Circuit breaker (3x gagal -> jeda)",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }
            cols[1].add_space(4.0);
            if ux_switch(
                &mut cols[1],
                &mut ab.sanitize_urls_anti_spam,
                "Saring tautan http:// anti-spam",
                true,
                t,
                rm,
            )
            .changed()
            {
                *should_save = true;
            }
        });

        ui.add_space(7.0);
        if ab.preset == AntiBanPreset::Custom {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(regular("Maks/mnt:", 11.2, t.ink_2));
                if ui
                    .add(egui::DragValue::new(&mut ab.max_per_minute).range(1..=30))
                    .changed()
                {
                    *should_save = true;
                }
                ui.label(regular("Maks/jam:", 11.2, t.ink_2));
                if ui
                    .add(egui::DragValue::new(&mut ab.max_per_hour).range(1..=200))
                    .changed()
                {
                    *should_save = true;
                }
                ui.label(regular("Maks/hari:", 11.2, t.ink_2));
                if ui
                    .add(egui::DragValue::new(&mut ab.max_per_day).range(5..=600))
                    .changed()
                {
                    *should_save = true;
                }
                ui.label(regular("Jeda beda chat (dtk):", 11.2, t.ink_2));
                if ui
                    .add(egui::DragValue::new(&mut ab.diff_chat_min_secs).range(3..=60))
                    .changed()
                {
                    *should_save = true;
                }
                ui.label(regular("s/d", 11.2, t.ink_3));
                if ui
                    .add(egui::DragValue::new(&mut ab.diff_chat_max_secs).range(5..=90))
                    .changed()
                {
                    *should_save = true;
                }
            });
        } else {
            ui.label(mono(
                format!(
                    "Batas aktif: {}/mnt · {}/jam · {}/hari · Jeda chat sama {}-{} dtk · Beda chat {}-{} dtk",
                    ab.max_per_minute,
                    ab.max_per_hour,
                    ab.max_per_day,
                    ab.same_chat_min_secs,
                    ab.same_chat_max_secs,
                    ab.diff_chat_min_secs,
                    ab.diff_chat_max_secs
                ),
                10.8,
                t.ink_2,
            ));
        }

        ui.add_space(12.0);
        paint_hairline(ui, t.line);
        ui.add_space(10.0);

        ui.label(t.semibold("Daftar Guru", 13.0, t.ink));
        ui.label(regular(
            "Simpan kontak Guru dan kata kunci siswa atau kelas agar penerima otomatis terpilih saat mengirim resit yuran.",
            11.5,
            t.ink_2,
        ));
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.new_teacher_name)
                    .desired_width(142.0)
                    .hint_text("Nama Guru"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_teacher_phone)
                    .font(mono_font(12.0))
                    .desired_width(155.0)
                    .hint_text("No. WA / Chat ID"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_teacher_keywords)
                    .desired_width(170.0)
                    .hint_text("Siswa / Kelas (opsional)"),
            );
            if UxButton::primary("Tambah Guru")
                .icon(UxIcon::UserPlus)
                .min_size(Vec2::new(118.0, 30.0))
                .corner_radius(9)
                .show(ui, t)
                .clicked()
            {
                let name = self.new_teacher_name.trim().to_string();
                let phone = self.new_teacher_phone.trim().to_string();
                let keywords = self.new_teacher_keywords.trim().to_string();
                if name.is_empty() {
                    self.new_teacher_error = Some("Nama Guru wajib diisi.".to_string());
                } else {
                    match normalize_wa_chat_id(&phone) {
                        Ok(_) => {
                            self.config.teachers.push(TeacherContact {
                                name,
                                phone,
                                student_keywords: keywords,
                            });
                            self.new_teacher_name.clear();
                            self.new_teacher_phone.clear();
                            self.new_teacher_keywords.clear();
                            self.new_teacher_error = None;
                            *should_save = true;
                        }
                        Err(err) => {
                            self.new_teacher_error = Some(err);
                        }
                    }
                }
            }
        });

        if !self.new_teacher_phone.trim().is_empty() {
            ui.add_space(3.0);
            match normalize_wa_chat_id(&self.new_teacher_phone) {
                Ok((_, jid)) => {
                    ui.label(regular(
                        format!("Chat ID WAHA valid: {jid}"),
                        11.0,
                        t.mint_fg,
                    ));
                }
                Err(err) => {
                    ui.label(regular(err, 11.0, t.danger_fg));
                }
            }
        } else if let Some(err) = &self.new_teacher_error {
            ui.add_space(3.0);
            ui.label(regular(err, 11.0, t.danger_fg));
        }

        ui.add_space(8.0);
        if self.config.teachers.is_empty() {
            egui::Frame::new()
                .fill(t.surface_2)
                .stroke(Stroke::new(1.0_f32, t.line))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.label(regular(
                        "Belum ada kontak Guru tersimpan. Tambahkan kontak Guru di atas.",
                        12.0,
                        t.ink_2,
                    ));
                });
        } else {
            let mut remove_teacher_idx = None;
            egui::Frame::new()
                .fill(t.surface_2)
                .stroke(Stroke::new(1.0_f32, t.line))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    for (idx, teacher) in self.config.teachers.iter().enumerate() {
                        if idx > 0 {
                            ui.add_space(4.0);
                            paint_hairline(ui, t.line);
                            ui.add_space(4.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            // #430 Colored Initials Avatar
                            let (av_r, _) =
                                ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            paint_avatar(ui.painter(), av_r.center(), 14.0, &teacher.name, t);

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(t.semibold(&teacher.name, 12.5, t.ink));
                                let normalized_hint = normalize_wa_chat_id(&teacher.phone)
                                    .map(|(_, jid)| jid)
                                    .unwrap_or_else(|_| teacher.phone.clone());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.label(mono(&teacher.phone, 11.0, t.ink_2))
                                        .on_hover_text(normalized_hint);
                                    if !teacher.student_keywords.trim().is_empty() {
                                        egui::Frame::new()
                                            .fill(t.surface_3)
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(regular(
                                                    teacher.student_keywords.trim(),
                                                    10.5,
                                                    t.ink_2,
                                                ));
                                            });
                                    }
                                });
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ux_icon_button(
                                    ui,
                                    UxIcon::Trash,
                                    26.0,
                                    true,
                                    "Hapus kontak Guru",
                                    t,
                                )
                                .clicked()
                                {
                                    remove_teacher_idx = Some(idx);
                                }
                            });
                        });
                    }
                });
            if let Some(i) = remove_teacher_idx {
                self.config.teachers.remove(i);
                *should_save = true;
            }
        }

        ui.add_space(12.0);
        paint_hairline(ui, t.line);
        ui.add_space(10.0);

        ui.label(t.semibold("Pemetaan Wali / Pemilik Rekening ke Siswa", 13.0, t.ink));
        ui.label(regular(
            "Otomatis kenali transfer bank atas nama orang tua / wali sebagai Yuran Siswa, isi Nama Siswa, dan cocokkan Guru kelasnya.",
            11.5,
            t.ink_2,
        ));
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.new_guardian_sender)
                    .desired_width(175.0)
                    .hint_text("Nama Pengirim / Rekening"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_guardian_student)
                    .desired_width(155.0)
                    .hint_text("Nama Siswa"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_guardian_note)
                    .desired_width(145.0)
                    .hint_text("Kelas / Catatan"),
            );
            if UxButton::secondary("Tambah")
                .min_size(Vec2::new(82.0, 29.0))
                .show(ui, t)
                .clicked()
            {
                let sender = self.new_guardian_sender.trim().to_string();
                let student = self.new_guardian_student.trim().to_string();
                let note = self.new_guardian_note.trim().to_string();
                if sender.chars().count() >= 3 && !student.is_empty() {
                    self.config.guardian_mappings.push(GuardianMapping {
                        sender_keyword: sender,
                        student_name: student,
                        class_or_note: note,
                    });
                    self.new_guardian_sender.clear();
                    self.new_guardian_student.clear();
                    self.new_guardian_note.clear();
                    *should_save = true;
                }
            }
        });

        if !self.config.guardian_mappings.is_empty() {
            ui.add_space(6.0);
            let mut remove_guardian_idx = None;
            egui::Frame::new()
                .fill(t.surface_2)
                .stroke(Stroke::new(1.0_f32, t.line))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    for (idx, m) in self.config.guardian_mappings.iter().enumerate() {
                        if idx > 0 {
                            ui.add_space(3.0);
                            paint_hairline(ui, t.line);
                            ui.add_space(3.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(t.semibold(&m.sender_keyword, 12.0, t.ink));
                            ui.label(regular("->", 11.5, t.ink_3));
                            ui.label(t.semibold(&m.student_name, 12.0, t.accent));
                            if !m.class_or_note.trim().is_empty() {
                                egui::Frame::new()
                                    .fill(t.surface_3)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(6, 1))
                                    .show(ui, |ui| {
                                        ui.label(regular(m.class_or_note.trim(), 10.5, t.ink_2));
                                    });
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ux_icon_button(
                                    ui,
                                    UxIcon::Trash,
                                    24.0,
                                    true,
                                    "Hapus pemetaan wali",
                                    t,
                                )
                                .clicked()
                                {
                                    remove_guardian_idx = Some(idx);
                                }
                            });
                        });
                    }
                });
            if let Some(i) = remove_guardian_idx {
                self.config.guardian_mappings.remove(i);
                *should_save = true;
            }
        }

        ui.add_space(10.0);
        egui::CollapsingHeader::new(t.semibold("Template Pesan WAHA", 12.5, t.ink))
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(regular(
                        "Variabel: {guru}, {student}, {date}, {amount}, {vendor}, {invoice}, {category}, {filename}",
                        11.0,
                        t.ink_3,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if UxButton::secondary("Reset Default")
                            .min_size(Vec2::new(96.0, 24.0))
                            .show(ui, t)
                            .clicked()
                        {
                            self.config.waha.caption_template =
                                DEFAULT_WAHA_CAPTION_TEMPLATE.to_string();
                            *should_save = true;
                        }
                    });
                });
                ui.add_space(4.0);
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut self.config.waha.caption_template)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    *should_save = true;
                }
            });
    }

    fn render_settings_tab_waha_history(
        &mut self,
        ui: &mut egui::Ui,
        t: &UxTokens,
        trigger_waha_retry: &mut bool,
        clear_sent_history: &mut bool,
    ) {
        let now = now_epoch_secs();
        let (per_min, per_hour, per_day) = self.waha_ledger.sent_counts(now);
        let ab = &self.config.waha.anti_ban;
        let pending_n = self.waha_ledger.pending_or_failed_count();
        let sent_n = self
            .waha_ledger
            .records
            .iter()
            .filter(|r| matches!(r.status, WahaHistoryStatus::Sent { .. }))
            .count();

        let (health_label, health_col) = if ab.enforce_rate_limits
            && ((ab.max_per_minute > 0 && per_min >= ab.max_per_minute)
                || (ab.max_per_hour > 0 && per_hour >= ab.max_per_hour)
                || (ab.max_per_day > 0 && per_day >= ab.max_per_day))
        {
            ("Batas Tercapai", t.danger_fg)
        } else if ab.enforce_rate_limits
            && ((ab.max_per_hour > 0 && per_hour * 5 >= ab.max_per_hour * 4)
                || (ab.max_per_day > 0 && per_day * 5 >= ab.max_per_day * 4))
        {
            ("Mendekati Batas", t.warn_fg)
        } else {
            ("Aman", t.mint_fg)
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_icon(ui.painter(), ic_r, UxIcon::Shield, t.accent);
            ui.label(t.semibold("Status Proteksi Anti-Ban & Riwayat WAHA", 13.0, t.ink));
        });
        ui.add_space(8.0);

        ui.columns(3, |cols| {
            ux_kv_tile(
                &mut cols[0],
                "TERKIRIM 1 JAM TERAKHIR",
                &format!("{per_hour} / {}", ab.max_per_hour),
                t.ink,
                t,
            );
            ux_kv_tile(
                &mut cols[1],
                "TERKIRIM HARI INI",
                &format!("{per_day} / {}", ab.max_per_day),
                t.ink,
                t,
            );
            ux_kv_tile(&mut cols[2], "STATUS PROTEKSI", health_label, health_col, t);
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            let retry_lbl = if self.waha_retry_in_progress {
                "Mengirim Ulang\u{2026}".to_string()
            } else {
                format!("Kirim Ulang Tertunda / Gagal ({pending_n})")
            };
            if UxButton::primary(&retry_lbl)
                .icon(UxIcon::Refresh)
                .busy(self.waha_retry_in_progress)
                .enabled(
                    pending_n > 0
                        && !self.waha_retry_in_progress
                        && !self.waha_modal.sending_in_progress
                        && !self.config.waha.base_url.trim().is_empty(),
                )
                .min_size(Vec2::new(240.0, 32.0))
                .corner_radius(9)
                .show(ui, t)
                .clicked()
            {
                *trigger_waha_retry = true;
            }

            if UxButton::secondary("Bersihkan Riwayat Terkirim")
                .icon(UxIcon::Trash)
                .enabled(sent_n > 0 && !self.waha_retry_in_progress)
                .min_size(Vec2::new(192.0, 32.0))
                .corner_radius(9)
                .show(ui, t)
                .clicked()
            {
                *clear_sent_history = true;
            }
        });

        if self.waha_retry_in_progress && !self.waha_retry_label.is_empty() {
            ui.add_space(6.0);
            ui.label(regular(&self.waha_retry_label, 11.8, t.accent));
        }

        ui.add_space(10.0);
        paint_hairline(ui, t.line);
        ui.add_space(8.0);

        if self.waha_ledger.records.is_empty() {
            egui::Frame::new()
                .fill(t.surface_2)
                .stroke(Stroke::new(1.0_f32, t.line))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::symmetric(14, 14))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(regular(
                        "Belum ada riwayat pengiriman WAHA. Setiap resit yang dikirim atau ditunda Anti-Ban akan tercatat di sini.",
                        12.0,
                        t.ink_2,
                    ));
                });
        } else {
            for rec in self.waha_ledger.records.iter().rev() {
                egui::Frame::new()
                    .fill(t.surface_2)
                    .stroke(Stroke::new(1.0_f32, t.line))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::symmetric(11, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            ux_file_type_badge(ui, &rec.filename, t);
                            ui.label(mono(&rec.filename, 11.6, t.ink));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                match &rec.status {
                                    WahaHistoryStatus::Sent { msg_id } => {
                                        let pill = ux_status_pill(
                                            ui, "Terkirim", t.mint_fg, t.mint_bg, t.mint_dot, t,
                                        );
                                        if !msg_id.is_empty() {
                                            pill.on_hover_text(format!("ID Pesan: {msg_id}"));
                                        }
                                    }
                                    WahaHistoryStatus::PendingRetry { reason } => {
                                        ux_status_pill(
                                            ui, "Tertunda", t.warn_fg, t.warn_bg, t.warn_dot, t,
                                        )
                                        .on_hover_text(reason);
                                    }
                                    WahaHistoryStatus::Failed { error } => {
                                        ux_status_pill(
                                            ui,
                                            "Gagal",
                                            t.danger_fg,
                                            t.danger_bg,
                                            t.danger_dot,
                                            t,
                                        )
                                        .on_hover_text(error);
                                    }
                                }
                                ui.label(mono(&rec.timestamp, 10.5, t.ink_3));
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(regular("Penerima:", 11.2, t.ink_3));
                            ui.label(t.semibold(&rec.recipient_name, 11.2, t.ink));
                            if !rec.student_name.trim().is_empty() {
                                ui.label(regular("·", 11.2, t.ink_3));
                                ui.label(regular("Siswa:", 11.2, t.ink_3));
                                ui.label(regular(&rec.student_name, 11.2, t.ink));
                            }
                            if !rec.amount.trim().is_empty() {
                                ui.label(regular("·", 11.2, t.ink_3));
                                ui.label(mono(&rec.amount, 11.2, t.accent));
                            }
                        });
                        match &rec.status {
                            WahaHistoryStatus::PendingRetry { reason } => {
                                ui.add_space(3.0);
                                ui.label(regular(reason, 11.0, t.warn_fg));
                            }
                            WahaHistoryStatus::Failed { error } => {
                                ui.add_space(3.0);
                                ui.label(regular(error, 11.0, t.danger_fg));
                            }
                            WahaHistoryStatus::Sent { .. } => {}
                        }
                    });
                ui.add_space(6.0);
            }
        }
    }

    fn render_settings_tab_mali(
        &mut self,
        ui: &mut egui::Ui,
        t: &UxTokens,
        should_save: &mut bool,
        trigger_mali_ping: &mut bool,
        trigger_mali_bootstrap: &mut bool,
    ) {
        let rm = self.config.reduced_motion;
        let mali_busy = matches!(self.mali_state, MaliStatusState::Working(_));

        // Section 1: Koneksi Server Mali (flat on modal surface, max 2 nesting levels)
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_icon(ui.painter(), ic_r, UxIcon::CloudSync, t.accent);
            ui.label(t.semibold("Koneksi Server Mali (mali.makeapp.biz.id)", 13.0, t.ink));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready =
                    self.config.mali.enabled && !self.config.mali.api_token.trim().is_empty();
                if ready {
                    ux_status_pill(ui, "Aktif", t.mint_fg, t.mint_bg, t.mint_dot, t);
                } else {
                    ux_status_pill(ui, "Nonaktif", t.info_fg, t.info_bg, t.info_dot, t);
                }
            });
        });

        ui.add_space(6.0);
        if ux_switch(
            ui,
            &mut self.config.mali.enabled,
            "Aktifkan Integrasi Akuntansi Mali",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
        }

        ui.add_space(6.0);
        egui::Grid::new("mali_settings_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(regular("URL Server Mali:", 12.2, t.ink_2));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.mali.base_url)
                            .font(mono_font(12.0))
                            .desired_width(430.0)
                            .hint_text(DEFAULT_MALI_BASE_URL),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label(regular("Token API Scoped:", 12.2, t.ink_2));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.config.mali.api_token)
                                .password(!self.show_mali_token)
                                .font(mono_font(12.0))
                                .desired_width(394.0)
                                .hint_text("mali_rr_..."),
                        )
                        .changed()
                    {
                        *should_save = true;
                    }
                    let eye_ic = if self.show_mali_token {
                        UxIcon::EyeOff
                    } else {
                        UxIcon::Eye
                    };
                    let tip = if self.show_mali_token {
                        "Sembunyikan Token API Mali"
                    } else {
                        "Lihat Token API Mali"
                    };
                    if ux_icon_button(ui, eye_ic, 28.0, true, tip, t).clicked() {
                        self.show_mali_token = !self.show_mali_token;
                    }
                });
                ui.end_row();
            });

        ui.add_space(4.0);
        ui.label(regular(
            "Buat token di halaman Profil & Keamanan pada web Mali, lalu tempel di sini.",
            11.2,
            t.ink_3,
        ));

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            if UxButton::secondary("Tes Koneksi")
                .icon(UxIcon::Refresh)
                .busy(mali_busy)
                .enabled(!mali_busy)
                .min_size(Vec2::new(132.0, 32.0))
                .corner_radius(9)
                .show(ui, t)
                .clicked()
            {
                *should_save = true;
                *trigger_mali_ping = true;
            }
            if UxButton::primary("Sinkron Data dari Mali")
                .icon(UxIcon::CloudSync)
                .busy(mali_busy)
                .enabled(!mali_busy)
                .min_size(Vec2::new(192.0, 32.0))
                .corner_radius(9)
                .show(ui, t)
                .on_hover_text(
                    "Tarik daftar murid aktif, guru, alias wali, dan akun kas/bank dari Mali",
                )
                .clicked()
            {
                *should_save = true;
                *trigger_mali_bootstrap = true;
            }
        });

        match &self.mali_state {
            MaliStatusState::Idle => {}
            MaliStatusState::Working(msg) => {
                ui.add_space(8.0);
                ui.label(regular(msg, 11.8, t.accent));
            }
            MaliStatusState::Ok(msg) => {
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(t.mint_bg)
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (ic_r, _) =
                                ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                            paint_icon(ui.painter(), ic_r, UxIcon::Check, t.mint_fg);
                            ui.label(t.semibold(msg, 11.5, t.mint_fg));
                        });
                    });
            }
            MaliStatusState::Err(err) => {
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(t.danger_bg)
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (ic_r, _) =
                                ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                            paint_icon(ui.painter(), ic_r, UxIcon::AlertCircle, t.danger_fg);
                            ui.label(t.semibold(err, 11.5, t.danger_fg));
                        });
                    });
            }
        }

        if !self.config.mali.last_sync_summary.is_empty()
            || !self.config.mali.cached_students.is_empty()
            || !self.config.mali.cached_cash_accounts.is_empty()
        {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                if !self.config.mali.last_sync_summary.is_empty() {
                    ui.label(regular(&self.config.mali.last_sync_summary, 11.2, t.ink_2));
                }
                ux_status_pill(
                    ui,
                    &format!("{} Murid", self.config.mali.cached_students.len()),
                    t.mint_fg,
                    t.mint_bg,
                    t.mint_dot,
                    t,
                );
                ux_status_pill(
                    ui,
                    &format!("{} Guru", self.config.teachers.len()),
                    t.info_fg,
                    t.info_bg,
                    t.info_dot,
                    t,
                );
                ux_status_pill(
                    ui,
                    &format!(
                        "{} Akun Kas/Bank",
                        self.config.mali.cached_cash_accounts.len()
                    ),
                    t.info_fg,
                    t.info_bg,
                    t.info_dot,
                    t,
                );
            });
        }

        ui.add_space(9.0);
        paint_hairline(ui, t.line);
        ui.add_space(8.0);

        // Section 2: Aturan Pembukuan Fiş & Pengiriman WAHA Terpusat
        ui.label(t.semibold(
            "Aturan Pembukuan Fiş & Koordinasi WhatsApp Guru",
            13.0,
            t.ink,
        ));
        ui.add_space(5.0);

        egui::Frame::new()
            .fill(t.info_bg)
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(ui.painter(), ic_r, UxIcon::Info, t.info_fg);
                    ui.label(regular(
                        "Hanya dokumen bermata uang RM (Ringgit Malaysia) yang dikirim ke pembukuan Mali. Dokumen Rp / mata uang lain tetap dirapikan secara lokal.",
                        11.4,
                        t.info_fg,
                    ));
                });
            });

        ui.add_space(6.0);
        if ux_switch(
            ui,
            &mut self.config.mali.auto_push_after_rename,
            "Otomatis kirim ke Mali setelah Rename berhasil",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
        }
        ui.add_space(4.0);
        if ux_switch(
            ui,
            &mut self.config.mali.push_bills_as_draft,
            "Kirim juga tagihan umum RM (Listrik, Internet, Belanja) sebagai Draft Fiş",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
        }
        ui.add_space(4.0);
        if ux_switch(
            ui,
            &mut self.config.mali.backup_gdrive,
            "Cadangkan juga ke Google Drive Mali jika terhubung",
            true,
            t,
            rm,
        )
        .changed()
        {
            *should_save = true;
        }

        ui.add_space(10.0);
        paint_hairline(ui, t.line);
        ui.add_space(8.0);

        ui.label(t.semibold("Mode Pencatatan Yuran Murid", 12.2, t.ink));
        ui.add_space(4.0);
        for mode in [MaliPostMode::CreateFis, MaliPostMode::DraftOnly] {
            if ux_radio(ui, self.config.mali.post_mode == mode, mode.label(), t, rm).clicked() {
                self.config.mali.post_mode = mode;
                *should_save = true;
            }
            ui.add_space(2.0);
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(t.semibold("Akun Kas / Bank Default:", 12.2, t.ink));
            if self.config.mali.cached_cash_accounts.is_empty() {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.mali.default_cash_code)
                            .font(mono_font(12.0))
                            .desired_width(180.0)
                            .hint_text("Contoh: 102.01.01"),
                    )
                    .changed()
                {
                    *should_save = true;
                }
            } else {
                let selected_label = self
                    .config
                    .mali
                    .cached_cash_accounts
                    .iter()
                    .find(|a| a.code == self.config.mali.default_cash_code)
                    .map(|a| format!("{} - {}", a.code, a.name))
                    .unwrap_or_else(|| {
                        if self.config.mali.default_cash_code.trim().is_empty() {
                            "Pilih akun kas / bank\u{2026}".to_string()
                        } else {
                            self.config.mali.default_cash_code.clone()
                        }
                    });
                let accounts_snapshot = self.config.mali.cached_cash_accounts.clone();
                egui::ComboBox::from_id_salt("mali_default_cash_combo")
                    .selected_text(mono(&selected_label, 11.8, t.ink))
                    .width(320.0)
                    .show_ui(ui, |ui| {
                        for acc in &accounts_snapshot {
                            let opt_label = format!("{} - {}", acc.code, acc.name);
                            if ui
                                .selectable_label(
                                    self.config.mali.default_cash_code == acc.code,
                                    opt_label,
                                )
                                .clicked()
                            {
                                self.config.mali.default_cash_code = acc.code.clone();
                                *should_save = true;
                            }
                        }
                    });
            }
        });

        ui.add_space(10.0);
        paint_hairline(ui, t.line);
        ui.add_space(8.0);

        ui.label(t.semibold("Koordinasi WhatsApp Guru (Anti Kirim Ganda)", 12.2, t.ink));
        ui.add_space(4.0);
        for wa_mode in [
            MaliWaMode::ViaMaliServer,
            MaliWaMode::ViaLocalWaha,
            MaliWaMode::Disabled,
        ] {
            if ux_radio(
                ui,
                self.config.mali.wa_mode == wa_mode,
                wa_mode.label(),
                t,
                rm,
            )
            .clicked()
            {
                self.config.mali.wa_mode = wa_mode;
                *should_save = true;
            }
            ui.add_space(2.0);
        }
    }

    fn render_waha_send_modal(&mut self, ctx: &egui::Context, t: &UxTokens) {
        let mut close_clicked = false;
        let mut open_waha_settings = false;
        let mut trigger_send = false;
        let mut save_manual_teacher_for_entry: Option<(usize, TeacherContact)> = None;

        let waha_configured = !self.config.waha.base_url.trim().is_empty();
        let teachers_snapshot = self.config.teachers.clone();
        let caption_tpl = self.config.waha.caption_template.clone();
        let rm = self.config.reduced_motion;
        let entries_max_h = (ctx.screen_rect().height() * 0.28).clamp(135.0, 225.0);
        let sending = self.waha_modal.sending_in_progress;
        let picker_was_open = self.waha_modal.open_picker_id.is_some();

        let modal_cfg = UxModalConfig {
            id: "waha_send_modal",
            title: "Kirim Resit Yuran ke Guru via WAHA",
            subtitle: "Pilih guru penerima dan periksa pesan sebelum mengirim resit",
            icon: UxIcon::Send,
            width: 670.0,
            closable: !sending,
            suppress_backdrop_close: picker_was_open,
        };

        let (backdrop_or_x_closed, ()) = ux_modal(ctx, &modal_cfg, t, rm, |ui| {
            // Compact Emerald Anti-Ban Shield Banner
            egui::Frame::new()
                .fill(t.mint_bg)
                .stroke(Stroke::new(1.0_f32, t.mint_dot))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                        paint_icon(ui.painter(), ic_r, UxIcon::Shield, t.mint_fg);
                        ui.label(t.semibold(
                            "Proteksi Anti-Ban Aktif (Jeda acak, cek nomor, ketik alami, batas aman)",
                            11.5,
                            t.mint_fg,
                        ));
                    });
                });
            ui.add_space(8.0);

            if !waha_configured {
                egui::Frame::new()
                    .fill(t.warn_bg)
                    .stroke(Stroke::new(1.0_f32, t.warn_dot))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let (ic_r, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            paint_icon(ui.painter(), ic_r, UxIcon::AlertTriangle, t.warn_fg);
                            ui.label(regular(
                                "Server WAHA belum diatur. Atur URL server WAHA dan Daftar Guru terlebih dahulu.",
                                12.0,
                                t.warn_fg,
                            ));
                            if UxButton::primary("Buka Pengaturan WAHA & Guru")
                                .min_size(Vec2::new(0.0, 28.0))
                                .corner_radius(8)
                                .show(ui, t)
                                .clicked()
                            {
                                open_waha_settings = true;
                            }
                        });
                    });
                ui.add_space(10.0);
            }

            ui.label(t.semibold("Daftar Resit Siap Dikirim", 13.0, t.ink));
            ui.add_space(6.0);

            if self.waha_modal.active_entry_idx >= self.waha_modal.entries.len()
                && !self.waha_modal.entries.is_empty()
            {
                self.waha_modal.active_entry_idx = 0;
            }

            let open_picker_id = &mut self.waha_modal.open_picker_id;
            let picker_search = &mut self.waha_modal.picker_search;
            let active_entry_idx = &mut self.waha_modal.active_entry_idx;

            egui::ScrollArea::vertical()
                .id_salt("waha_entries_scroll")
                .max_height(entries_max_h)
                .show(ui, |ui| {
                    for (idx, entry) in self.waha_modal.entries.iter_mut().enumerate() {
                        let is_active = *active_entry_idx == idx;
                        let card_bg = if is_active { t.surface_2 } else { t.surface };
                        let card_stroke = if is_active { t.accent } else { t.line };

                        egui::Frame::new()
                            .fill(card_bg)
                            .stroke(Stroke::new(if is_active { 1.3_f32 } else { 1.0_f32 }, card_stroke))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let can_toggle = !sending
                                        && !matches!(entry.send_state, WahaItemSendState::Sent(_));
                                    ux_checkbox(ui, &mut entry.selected, can_toggle, t, rm);
                                    ux_file_type_badge(ui, &entry.filename, t);

                                    let fname_resp = ui.add(
                                        egui::Label::new(mono(&entry.filename, 12.0, t.ink))
                                            .sense(Sense::click()),
                                    );
                                    if fname_resp.clicked() {
                                        *active_entry_idx = idx;
                                    }

                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| match &entry.send_state {
                                            WahaItemSendState::Pending => {}
                                            WahaItemSendState::Sending => {
                                                ux_status_pill(ui, "Mengirim\u{2026}", t.info_fg, t.info_bg, t.info_dot, t);
                                            }
                                            WahaItemSendState::Sent(info) => {
                                                ux_status_pill(ui, "Terkirim", t.mint_fg, t.mint_bg, t.mint_dot, t)
                                                .on_hover_text(info);
                                            }
                                            WahaItemSendState::Deferred(reason) => {
                                                ux_status_pill(ui, "Tertunda", t.warn_fg, t.warn_bg, t.warn_dot, t)
                                                .on_hover_text(reason);
                                            }
                                            WahaItemSendState::SkippedDuplicate(reason) => {
                                                ux_status_pill(ui, "Sudah Dikirim", t.info_fg, t.info_bg, t.info_dot, t)
                                                .on_hover_text(reason);
                                            }
                                            WahaItemSendState::Failed(err) => {
                                                ux_status_pill(ui, "Gagal", t.danger_fg, t.danger_bg, t.danger_dot, t)
                                                .on_hover_text(err);
                                            }
                                        },
                                    );
                                });

                                ui.add_space(6.0);
                                let student_disp = if entry.parsed.student_name.trim().is_empty() {
                                    "-"
                                } else {
                                    entry.parsed.student_name.as_str()
                                };
                                let amount_disp = if entry.parsed.amount.trim().is_empty() {
                                    "-"
                                } else {
                                    entry.parsed.amount.as_str()
                                };
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(regular("Siswa:", 11.5, t.ink_3));
                                    ui.label(t.semibold(student_disp, 11.5, t.ink));
                                    ui.label(regular("·", 11.5, t.ink_3));
                                    ui.label(regular("Jumlah:", 11.5, t.ink_3));
                                    ui.label(mono(amount_disp, 11.5, t.accent));
                                });

                                ui.add_space(7.0);
                                ui.label(t.semibold("Guru Penerima", 11.5, t.ink_2));
                                ui.add_space(3.0);

                                // #430 Searchable Guru Picker with Colored Avatar
                                let picker_out = ux_teacher_picker(
                                    ui,
                                    format!("waha_teacher_picker_{}", entry.item_id),
                                    &teachers_snapshot,
                                    &mut entry.teacher_idx,
                                    open_picker_id,
                                    picker_search,
                                    !sending,
                                    t,
                                );
                                if picker_out.changed {
                                    *active_entry_idx = idx;
                                    if !entry.caption_edited {
                                        let guru_name = match entry.teacher_idx {
                                            Some(t_idx) => teachers_snapshot
                                                .get(t_idx)
                                                .map(|tc| tc.name.as_str())
                                                .unwrap_or(""),
                                            None => entry.manual_name.as_str(),
                                        };
                                        entry.caption = render_waha_caption(
                                            &caption_tpl,
                                            guru_name,
                                            &entry.parsed,
                                            &entry.filename,
                                        );
                                    }
                                }

                                if entry.teacher_idx.is_none() {
                                    ui.add_space(6.0);
                                    let phone_valid =
                                        normalize_wa_chat_id(&entry.manual_phone).is_ok();
                                    let can_save_teacher = !sending
                                        && !entry.manual_name.trim().is_empty()
                                        && phone_valid;
                                    ui.horizontal_wrapped(|ui| {
                                        let name_resp = ui.add_enabled(
                                            !sending,
                                            egui::TextEdit::singleline(&mut entry.manual_name)
                                                .desired_width(165.0)
                                                .hint_text("Nama Guru (opsional)"),
                                        );
                                        if name_resp.changed() && !entry.caption_edited {
                                            entry.caption = render_waha_caption(
                                                &caption_tpl,
                                                &entry.manual_name,
                                                &entry.parsed,
                                                &entry.filename,
                                            );
                                        }
                                        ui.add_enabled(
                                            !sending,
                                            egui::TextEdit::singleline(&mut entry.manual_phone)
                                                .font(mono_font(12.0))
                                                .desired_width(205.0)
                                                .hint_text(
                                                    "No. WA / Chat ID (0812\u{2026} / 6012\u{2026})",
                                                ),
                                        );
                                        if UxButton::secondary("Simpan Guru")
                                            .icon(UxIcon::UserPlus)
                                            .enabled(can_save_teacher)
                                            .min_size(Vec2::new(112.0, 28.0))
                                            .show(ui, t)
                                            .on_hover_text(
                                                "Simpan nama dan nomor ini ke Daftar Guru",
                                            )
                                            .clicked()
                                        {
                                            save_manual_teacher_for_entry = Some((
                                                idx,
                                                TeacherContact {
                                                    name: entry.manual_name.trim().to_string(),
                                                    phone: entry.manual_phone.trim().to_string(),
                                                    student_keywords: entry
                                                        .parsed
                                                        .student_name
                                                        .trim()
                                                        .to_string(),
                                                },
                                            ));
                                        }
                                    });
                                    if !entry.manual_phone.trim().is_empty() {
                                        ui.add_space(3.0);
                                        match normalize_wa_chat_id(&entry.manual_phone) {
                                            Ok((_, jid)) => {
                                                ui.label(regular(
                                                    format!("Tujuan WAHA: {jid}"),
                                                    11.0,
                                                    t.mint_fg,
                                                ));
                                            }
                                            Err(err) => {
                                                ui.label(regular(err, 11.0, t.danger_fg));
                                            }
                                        }
                                    }
                                }
                            });
                        ui.add_space(6.0);
                    }
                });

            ui.add_space(10.0);
            paint_hairline(ui, t.line);
            ui.add_space(10.0);

            if let Some(active) = self
                .waha_modal
                .entries
                .get_mut(self.waha_modal.active_entry_idx)
            {
                ui.horizontal(|ui| {
                    ui.label(t.semibold("Preview Pesan WhatsApp", 12.5, t.ink));
                    ui.label(mono(&active.filename, 11.5, t.ink_3));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if UxButton::secondary("Reset Pesan")
                            .icon(UxIcon::Refresh)
                            .enabled(!sending)
                            .min_size(Vec2::new(104.0, 26.0))
                            .show(ui, t)
                            .clicked()
                        {
                            let guru_name = match active.teacher_idx {
                                Some(t_idx) => teachers_snapshot
                                    .get(t_idx)
                                    .map(|tc| tc.name.as_str())
                                    .unwrap_or(""),
                                None => active.manual_name.as_str(),
                            };
                            active.caption = render_waha_caption(
                                &caption_tpl,
                                guru_name,
                                &active.parsed,
                                &active.filename,
                            );
                            active.caption_edited = false;
                        }
                    });
                });
                ui.add_space(6.0);
                let edit_resp = ui.add_enabled(
                    !sending,
                    egui::TextEdit::multiline(&mut active.caption)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
                if edit_resp.changed() {
                    active.caption_edited = true;
                }
            }

            if self.waha_modal.sending_in_progress {
                ui.add_space(8.0);
                let frac = if self.waha_modal.sending_total == 0 {
                    0.0
                } else {
                    (self.waha_modal.sending_done as f32 / self.waha_modal.sending_total as f32)
                        .clamp(0.0, 1.0)
                };
                ui.label(regular(&self.waha_modal.sending_label, 12.0, t.ink));
                ui.add_space(4.0);
                let bar_w = ui.available_width();
                let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                ui.painter()
                    .rect_filled(bar_r, CornerRadius::same(3), t.surface_3);
                ui.painter().rect_filled(
                    Rect::from_min_size(bar_r.min, Vec2::new((bar_w * frac).max(8.0), 6.0)),
                    CornerRadius::same(3),
                    t.accent,
                );
            } else if let Some((is_ok, msg)) = &self.waha_modal.summary_msg {
                ui.add_space(8.0);
                let (fg, bg) = if *is_ok {
                    (t.mint_fg, t.mint_bg)
                } else {
                    (t.danger_fg, t.danger_bg)
                };
                egui::Frame::new()
                    .fill(bg)
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.label(t.semibold(msg, 12.0, fg));
                    });
            }

            ui.add_space(12.0);
            paint_hairline(ui, t.line);
            ui.add_space(12.0);

            let selected_count = self
                .waha_modal
                .entries
                .iter()
                .filter(|e| e.selected)
                .count();
            ui.horizontal(|ui| {
                ux_checkbox(ui, &mut self.waha_modal.force_resend, !sending, t, rm);
                ui.label(regular(
                    "Izinkan kirim ulang jika baru saja dikirim",
                    11.5,
                    t.ink_2,
                ));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let send_label = if sending {
                        "Mengirim\u{2026}".to_string()
                    } else {
                        format!("Kirim via WAHA ({selected_count} Resit)")
                    };
                    if UxButton::primary(&send_label)
                        .icon(UxIcon::Send)
                        .busy(sending)
                        .enabled(waha_configured && !sending && selected_count > 0)
                        .min_size(Vec2::new(194.0, 34.0))
                        .corner_radius(10)
                        .show(ui, t)
                        .clicked()
                    {
                        trigger_send = true;
                    }

                    let close_label = if selected_count == 0
                        && self
                            .waha_modal
                            .entries
                            .iter()
                            .any(|e| matches!(e.send_state, WahaItemSendState::Sent(_)))
                    {
                        "Selesai"
                    } else {
                        "Nanti Saja"
                    };
                    if UxButton::secondary(close_label)
                        .enabled(!sending)
                        .min_size(Vec2::new(108.0, 34.0))
                        .corner_radius(10)
                        .show(ui, t)
                        .clicked()
                    {
                        close_clicked = true;
                    }
                });
            });
        });

        if let Some((entry_idx, contact)) = save_manual_teacher_for_entry {
            let new_t_idx = self.config.teachers.len();
            let guru_name = contact.name.clone();
            self.config.teachers.push(contact);
            self.save_config();
            if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                entry.teacher_idx = Some(new_t_idx);
                if !entry.caption_edited {
                    entry.caption = render_waha_caption(
                        &self.config.waha.caption_template,
                        &guru_name,
                        &entry.parsed,
                        &entry.filename,
                    );
                }
            }
        }
        if !self.waha_modal.sending_in_progress && (backdrop_or_x_closed || close_clicked) {
            self.waha_modal.open = false;
            self.waha_modal.open_picker_id = None;
        }
        if open_waha_settings {
            self.settings_tab = SettingsTab::WahaAndTeachers;
            self.settings_open = true;
        }
        if trigger_send {
            self.start_waha_send_batch(ctx);
        }
    }
}

impl eframe::App for ResitRapihApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.config.theme.is_blur() && !self.config.reduced_motion && self.native_blur_active {
            return [0.0, 0.0, 0.0, 0.0];
        }
        let rgb = match self.config.theme {
            ThemeMode::LightBlur => [0xEA, 0xE7, 0xE0],
            ThemeMode::DarkBlur => [0x08, 0x0C, 0x12],
            solid => {
                let t = UxTokens::for_theme(solid);
                let [r, g, b, _] = t.page.to_srgba_unmultiplied();
                [r, g, b]
            }
        };
        [
            rgb[0] as f32 / 255.0,
            rgb[1] as f32 / 255.0,
            rgb[2] as f32 / 255.0,
            1.0,
        ]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.sync_os_backdrop(frame);
        self.render_ui(ctx);
        if self.watch_enabled
            || self.scan_progress.is_some()
            || self.waha_modal.sending_in_progress
            || self.waha_retry_in_progress
            || matches!(self.waha_test_state, WahaTestState::Testing)
            || self.mali_push_in_progress
            || matches!(self.mali_state, MaliStatusState::Working(_))
        {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

fn paint_ambient_glass_backdrop(ctx: &egui::Context, is_dark: bool) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let base = if is_dark {
        Color32::from_rgb(0x07, 0x0B, 0x12)
    } else {
        Color32::from_rgb(0xE6, 0xE3, 0xDA)
    };
    painter.rect_filled(screen, CornerRadius::ZERO, base);

    // Subtle tonal depth wash bands across the canvas
    let band_count = 6usize;
    let band_h = screen.height() / band_count as f32;
    for i in 0..band_count {
        let frac = i as f32 / (band_count.saturating_sub(1).max(1)) as f32;
        let band_rect = Rect::from_min_size(
            Pos2::new(screen.left(), screen.top() + band_h * i as f32),
            Vec2::new(screen.width(), band_h + 1.0),
        );
        let wash = if is_dark {
            let b_ch = (0x12 as f32 + frac * 14.0) as u8;
            let g_ch = (0x0E as f32 + (1.0 - frac) * 10.0) as u8;
            Color32::from_rgba_unmultiplied(0x0A, g_ch, b_ch, 150)
        } else {
            let r_ch = (0xE8 as f32 - frac * 10.0) as u8;
            let g_ch = (0xEC as f32 - frac * 8.0) as u8;
            Color32::from_rgba_unmultiplied(r_ch, g_ch, 0xE4, 140)
        };
        painter.rect_filled(band_rect, CornerRadius::ZERO, wash);
    }

    // Soft layered radial ambient depth blooms that refract subtly through frosted cards
    let w = screen.width();
    let h = screen.height();
    let blooms: [(Pos2, f32, [u8; 3], u8); 3] = if is_dark {
        [
            (
                Pos2::new(screen.left() + w * 0.16, screen.top() + h * 0.22),
                w.max(h) * 0.34,
                [0x10, 0x7A, 0x56],
                34,
            ),
            (
                Pos2::new(screen.left() + w * 0.84, screen.top() + h * 0.28),
                w.max(h) * 0.36,
                [0x1E, 0x3A, 0x6D],
                38,
            ),
            (
                Pos2::new(screen.left() + w * 0.52, screen.top() + h * 0.88),
                w.max(h) * 0.38,
                [0x0F, 0x5E, 0x5A],
                30,
            ),
        ]
    } else {
        [
            (
                Pos2::new(screen.left() + w * 0.15, screen.top() + h * 0.22),
                w.max(h) * 0.34,
                [0x15, 0x80, 0x48],
                26,
            ),
            (
                Pos2::new(screen.left() + w * 0.85, screen.top() + h * 0.26),
                w.max(h) * 0.34,
                [0x3B, 0x82, 0xB6],
                24,
            ),
            (
                Pos2::new(screen.left() + w * 0.50, screen.top() + h * 0.86),
                w.max(h) * 0.36,
                [0xC2, 0x9B, 0x61],
                24,
            ),
        ]
    };
    for (center, radius, rgb, peak_a) in blooms {
        for (scale, mult) in [(1.0_f32, 0.32_f32), (0.68, 0.52), (0.40, 0.72)] {
            let a = (peak_a as f32 * mult).round() as u8;
            painter.circle_filled(
                center,
                radius * scale,
                Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a),
            );
        }
    }
}

fn paint_glass_toggle_button(
    ui: &mut egui::Ui,
    is_blur: bool,
    reduced_motion: bool,
    t: &UxTokens,
) -> egui::Response {
    let size = 30.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let draw_rect = if resp.is_pointer_button_down_on() {
        Rect::from_center_size(rect.center(), rect.size() * 0.93)
    } else {
        rect
    };

    let (bg, border, fg) = if is_blur {
        (t.accent_soft, t.accent, t.accent)
    } else if resp.hovered() {
        (t.surface_3, t.line_2, t.ink)
    } else {
        (t.surface_2, t.line, t.ink_2)
    };

    let painter = ui.painter();
    painter.rect_filled(draw_rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        draw_rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    paint_icon(
        painter,
        draw_rect.shrink(size * 0.24),
        UxIcon::FrostGlass,
        fg,
    );

    let tip = if is_blur && reduced_motion {
        "Mode Transparan Blur dipilih (sementara Solid karena Reduced Motion aktif)"
    } else if is_blur {
        "Mode Transparan Blur: Aktif (Klik untuk kembali ke mode Solid)"
    } else {
        "Aktifkan Tema Transparan Blur (Kaca Es / Kaca Malam)"
    };
    resp.on_hover_text(tip)
}

fn paint_preset_pill(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    enabled: bool,
    t: &UxTokens,
) -> egui::Response {
    let measure = ui
        .painter()
        .layout_no_wrap(label.to_string(), regular_font(11.0), t.ink_2);
    let size = Vec2::new(measure.size().x + 14.0, 24.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let (bg, border, fg) = if active {
        (t.accent_soft, t.accent, t.accent)
    } else if enabled && resp.hovered() {
        (t.surface_3, t.line_2, t.ink)
    } else {
        (t.surface_2, t.line, if enabled { t.ink_2 } else { t.ink_3 })
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), regular_font(11.0), fg);
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp
}

pub fn middle_truncate(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    if max_chars == 1 {
        return "\u{2026}".to_string();
    }
    let budget = max_chars - 1;
    let head_len = (budget * 55 / 100).max(1).min(budget);
    let tail_len = budget.saturating_sub(head_len);
    let head: String = text.chars().take(head_len).collect();
    let tail: String = text.chars().skip(total.saturating_sub(tail_len)).collect();
    format!("{head}\u{2026}{tail}")
}

fn fit_middle_truncate(
    painter: &egui::Painter,
    text: &str,
    font: &egui::FontId,
    max_width: f32,
) -> String {
    if painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= max_width
    {
        return text.to_string();
    }
    let total = text.chars().count();
    let mut lo = 3usize;
    let mut hi = total;
    let mut best = middle_truncate(text, lo);
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let cand = middle_truncate(text, mid);
        let w = painter
            .layout_no_wrap(cand.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        if w <= max_width {
            best = cand;
            lo = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            hi = mid - 1;
        }
    }
    best
}

fn folder_badge_name(path: &Path, max_chars: usize) -> String {
    let base = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string());
    let count = base.chars().count();
    if count <= max_chars {
        return base;
    }
    let tail: String = base
        .chars()
        .skip(count.saturating_sub(max_chars.saturating_sub(1)))
        .collect();
    format!("\u{2026}{tail}")
}

fn sample_preview_receipt() -> ParsedReceipt {
    ParsedReceipt {
        date: "2026-11-27".to_string(),
        date_from_file_mtime: false,
        vendor: "Indomaret".to_string(),
        amount: "Rp125000".to_string(),
        currency: "Rp".to_string(),
        invoice: "INV402".to_string(),
        category: "Belanja".to_string(),
        is_student_fee: false,
        student_name: "Ahmad Fauzi".to_string(),
    }
}

fn paint_token_chip(ui: &mut egui::Ui, token: &str, t: &UxTokens) -> egui::Response {
    let chip_lbl = format!("+{token}");
    let measure = ui
        .painter()
        .layout_no_wrap(chip_lbl.clone(), mono_font(10.6), t.ink_2);
    let chip_size = Vec2::new(measure.size().x + 10.0, 24.0);
    let (c_rect, c_resp) = ui.allocate_exact_size(chip_size, Sense::click());
    if c_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if c_resp.hovered() {
        t.accent_soft
    } else {
        t.surface_2
    };
    let border = if c_resp.hovered() { t.accent } else { t.line };
    let fg = if c_resp.hovered() { t.accent } else { t.ink_2 };
    let galley = ui.painter().layout_no_wrap(chip_lbl, mono_font(10.6), fg);
    ui.painter().rect_filled(c_rect, CornerRadius::same(7), bg);
    ui.painter().rect_stroke(
        c_rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        Pos2::new(
            c_rect.center().x - galley.size().x * 0.5,
            c_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    c_resp
}

fn append_subfolder_token(template: &mut String, token: &str) {
    let trimmed = template.trim_end();
    if trimmed.len() != template.len() {
        *template = trimmed.to_string();
    }
    if !template.is_empty() && !template.ends_with('/') && !template.ends_with('\\') {
        template.push('/');
    }
    template.push_str(token);
}

fn collect_receipt_files(
    dir: &Path,
    recursive: bool,
    max_depth: usize,
) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    collect_receipt_files_inner(dir, recursive, 0, max_depth, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_receipt_files_inner(
    dir: &Path,
    recursive: bool,
    depth: usize,
    max_depth: usize,
    out: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_file() && is_supported_receipt_file(&path) {
            out.push(path);
        } else if recursive && ft.is_dir() && depth < max_depth {
            let is_hidden = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if !is_hidden {
                let _ = collect_receipt_files_inner(&path, true, depth + 1, max_depth, out);
            }
        }
    }
    Ok(())
}
