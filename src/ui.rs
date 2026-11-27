use crate::config::{
    AiProvider, AppConfig, OcrMode, TeacherContact, ThemeMode, DEFAULT_WAHA_CAPTION_TEMPLATE,
};
use crate::extractor::{extract_document, ExtractionOutcome, ExtractionSource, ThumbnailData};
use crate::parser::{match_teacher_index, ParsedReceipt};
use crate::platform;
use crate::renamer::{
    execute_renames, is_already_matching, render_target_filename, resolve_batch_collisions,
    undo_last_batch, UndoHistory,
};
use crate::waha::{
    normalize_wa_chat_id, render_waha_caption, send_receipt_via_waha, test_waha_connection,
};
use crate::watcher::{is_supported_receipt_file, FolderWatcher, RecentRenames};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};
use std::collections::HashSet;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BannerKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    OcrAndAi,
    WahaAndTeachers,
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
    Failed(String),
}

pub struct WahaSendEntry {
    pub item_id: u64,
    pub file_path: PathBuf,
    pub filename: String,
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
    pub selected: bool,
    pub status: ItemStatus,
    pub wa_sent_to: Option<String>,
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
        entry_idx: usize,
        done: usize,
        total: usize,
        label: String,
    },
    SendItemResult {
        entry_idx: usize,
        item_id: u64,
        recipient_label: String,
        result: Result<String, String>,
    },
    SendFinished,
}

struct ScanProgress {
    done: usize,
    total: usize,
    current_name: String,
}

#[derive(Clone, Copy)]
struct Palette {
    canvas: Color32,
    surface: Color32,
    subtle: Color32,
    border: Color32,
    ink: Color32,
    muted: Color32,
    accent: Color32,
    accent_hover: Color32,
    accent_fg: Color32,
    ready_fg: Color32,
    ready_bg: Color32,
    review_fg: Color32,
    review_bg: Color32,
    done_fg: Color32,
    done_bg: Color32,
    err_fg: Color32,
    err_bg: Color32,
}

impl Palette {
    fn for_theme(theme: ThemeMode) -> Self {
        match theme {
            ThemeMode::Light => Self {
                canvas: Color32::from_rgb(0xF6, 0xF4, 0xEF),
                surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                subtle: Color32::from_rgb(0xEF, 0xEC, 0xE4),
                border: Color32::from_rgb(0xDD, 0xD7, 0xCA),
                ink: Color32::from_rgb(0x1C, 0x1B, 0x18),
                muted: Color32::from_rgb(0x57, 0x53, 0x4A),
                accent: Color32::from_rgb(0x16, 0x65, 0x34),
                accent_hover: Color32::from_rgb(0x14, 0x53, 0x2D),
                accent_fg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                ready_fg: Color32::from_rgb(0x16, 0x65, 0x34),
                ready_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
                review_fg: Color32::from_rgb(0x9A, 0x34, 0x12),
                review_bg: Color32::from_rgb(0xFF, 0xED, 0xD5),
                done_fg: Color32::from_rgb(0x1E, 0x40, 0xAF),
                done_bg: Color32::from_rgb(0xDB, 0xEA, 0xFE),
                err_fg: Color32::from_rgb(0x99, 0x1B, 0x1B),
                err_bg: Color32::from_rgb(0xFE, 0xE2, 0xE2),
            },
            ThemeMode::Dark => Self {
                canvas: Color32::from_rgb(0x14, 0x16, 0x15),
                surface: Color32::from_rgb(0x1D, 0x20, 0x1F),
                subtle: Color32::from_rgb(0x25, 0x29, 0x28),
                border: Color32::from_rgb(0x31, 0x37, 0x35),
                ink: Color32::from_rgb(0xF2, 0xF0, 0xEA),
                muted: Color32::from_rgb(0xA8, 0xA4, 0x9A),
                accent: Color32::from_rgb(0x22, 0xC5, 0x5E),
                accent_hover: Color32::from_rgb(0x4A, 0xDE, 0x80),
                accent_fg: Color32::from_rgb(0x09, 0x1E, 0x11),
                ready_fg: Color32::from_rgb(0x86, 0xEF, 0xAC),
                ready_bg: Color32::from_rgb(0x14, 0x33, 0x22),
                review_fg: Color32::from_rgb(0xFD, 0xBA, 0x74),
                review_bg: Color32::from_rgb(0x3B, 0x21, 0x10),
                done_fg: Color32::from_rgb(0x93, 0xC5, 0xFD),
                done_bg: Color32::from_rgb(0x17, 0x27, 0x47),
                err_fg: Color32::from_rgb(0xFC, 0xA5, 0xA5),
                err_bg: Color32::from_rgb(0x3F, 0x15, 0x17),
            },
        }
    }
}

pub struct ResitRapihApp {
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub history_path: PathBuf,
    pub active_folder: Option<PathBuf>,
    pub items: Vec<QueueItem>,
    pub selected_item_id: Option<u64>,
    pub search_query: String,
    pub status_filter: StatusFilter,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub waha_modal: WahaSendModalState,
    pub waha_test_state: WahaTestState,
    show_api_key: bool,
    show_waha_api_key: bool,
    new_alias_from: String,
    new_alias_to: String,
    new_teacher_name: String,
    new_teacher_phone: String,
    new_teacher_keywords: String,
    new_teacher_error: Option<String>,
    next_id: u64,
    worker_tx: Sender<WorkerMsg>,
    worker_rx: Receiver<WorkerMsg>,
    waha_tx: Sender<WahaMsg>,
    waha_rx: Receiver<WahaMsg>,
    scan_progress: Option<ScanProgress>,
    watch_enabled: bool,
    watcher: Option<FolderWatcher>,
    watch_tx: Sender<PathBuf>,
    watch_rx: Receiver<PathBuf>,
    recent_renames: RecentRenames,
    undo_last_count: usize,
    banner: Option<(BannerKind, String)>,
    theme_applied: Option<ThemeMode>,
}

impl ResitRapihApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        let config_path = AppConfig::config_path();
        let history_path = AppConfig::undo_history_path();
        let mut app = Self::build(config, config_path, history_path);
        app.apply_theme(&cc.egui_ctx);
        app
    }

    pub fn new_for_test(config: AppConfig, config_path: PathBuf, history_path: PathBuf) -> Self {
        Self::build(config, config_path, history_path)
    }

    fn build(config: AppConfig, config_path: PathBuf, history_path: PathBuf) -> Self {
        let (worker_tx, worker_rx) = mpsc::channel();
        let (waha_tx, waha_rx) = mpsc::channel();
        let (watch_tx, watch_rx) = mpsc::channel();
        let undo_last_count = UndoHistory::load_from(&history_path).last_batch_len();
        let active_folder = config.last_folder.clone().filter(|p| p.is_dir());

        Self {
            config,
            config_path,
            history_path,
            active_folder,
            items: Vec::new(),
            selected_item_id: None,
            search_query: String::new(),
            status_filter: StatusFilter::All,
            settings_open: false,
            settings_tab: SettingsTab::OcrAndAi,
            waha_modal: WahaSendModalState::default(),
            waha_test_state: WahaTestState::Idle,
            show_api_key: false,
            show_waha_api_key: false,
            new_alias_from: String::new(),
            new_alias_to: String::new(),
            new_teacher_name: String::new(),
            new_teacher_phone: String::new(),
            new_teacher_keywords: String::new(),
            new_teacher_error: None,
            next_id: 1,
            worker_tx,
            worker_rx,
            waha_tx,
            waha_rx,
            scan_progress: None,
            watch_enabled: false,
            watcher: None,
            watch_tx,
            watch_rx,
            recent_renames: RecentRenames::new(),
            undo_last_count,
            banner: None,
            theme_applied: None,
        }
    }

    pub fn push_test_item(&mut self, path: PathBuf, parsed: ParsedReceipt, raw_text: String) {
        let original_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file.pdf")
            .to_string();
        let id = self.next_id;
        self.next_id += 1;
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
            selected: true,
            status: ItemStatus::Ready,
            wa_sent_to: None,
        };
        self.items.push(item);
        self.recompute_targets();
    }

    pub fn open_waha_send_modal_for_items(&mut self, item_ids: &[u64]) {
        let mut entries = Vec::new();
        for &id in item_ids {
            let Some(item) = self.items.iter().find(|i| i.id == id) else {
                continue;
            };
            let teacher_idx =
                match_teacher_index(&self.config.teachers, &item.parsed, &item.raw_text);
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
        };
    }

    fn save_config(&mut self) {
        if let Err(e) = self.config.save_to(&self.config_path) {
            self.banner = Some((BannerKind::Error, e));
        }
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        if self.theme_applied == Some(self.config.theme) {
            return;
        }
        let p = Palette::for_theme(self.config.theme);
        let mut visuals = match self.config.theme {
            ThemeMode::Light => egui::Visuals::light(),
            ThemeMode::Dark => egui::Visuals::dark(),
        };

        visuals.window_fill = p.surface;
        visuals.panel_fill = p.canvas;
        visuals.faint_bg_color = p.subtle;
        visuals.extreme_bg_color = p.surface;
        visuals.override_text_color = Some(p.ink);
        visuals.selection.bg_fill = p.ready_bg;
        visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
        visuals.hyperlink_color = p.accent;

        visuals.widgets.noninteractive.bg_fill = p.surface;
        visuals.widgets.noninteractive.weak_bg_fill = p.subtle;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

        visuals.widgets.inactive.bg_fill = p.surface;
        visuals.widgets.inactive.weak_bg_fill = p.subtle;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

        visuals.widgets.hovered.bg_fill = p.subtle;
        visuals.widgets.hovered.weak_bg_fill = p.subtle;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

        visuals.widgets.active.bg_fill = p.accent;
        visuals.widgets.active.weak_bg_fill = p.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_hover);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.accent_fg);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);

        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.indent = 14.0;
        ctx.set_style(style);

        self.theme_applied = Some(self.config.theme);
    }

    fn scan_folder(&mut self, dir: PathBuf, ctx: &egui::Context) {
        let mut files = Vec::new();
        match fs::read_dir(&dir) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && is_supported_receipt_file(&path) {
                        files.push(path);
                    }
                }
            }
            Err(e) => {
                self.banner = Some((
                    BannerKind::Error,
                    format!("Gagal membaca folder {}: {e}", dir.display()),
                ));
                return;
            }
        }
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
            self.banner = Some((
                BannerKind::Info,
                "Tidak ada file PDF, JPG, atau PNG di folder ini.".to_string(),
            ));
            return;
        }

        self.banner = None;
        self.spawn_scan_worker(files, false, ctx);
    }

    fn add_files(&mut self, paths: Vec<PathBuf>, from_watch: bool, ctx: &egui::Context) {
        let mut to_scan = Vec::new();
        let existing: HashSet<PathBuf> = self.items.iter().map(|i| i.path.clone()).collect();

        for path in paths {
            if path.is_dir() {
                if let Ok(entries) = fs::read_dir(&path) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() && is_supported_receipt_file(&p) && !existing.contains(&p) {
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
                self.banner = Some((
                    BannerKind::Info,
                    "Tidak ada file baru berformat PDF, JPG, atau PNG untuk ditambahkan."
                        .to_string(),
                ));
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
        // 1. Watcher events
        let mut watched_paths = Vec::new();
        while let Ok(path) = self.watch_rx.try_recv() {
            watched_paths.push(path);
        }
        if !watched_paths.is_empty() {
            self.add_files(watched_paths, true, ctx);
        }

        // 2. Worker scan events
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
                            let status = Self::evaluate_item_status(
                                &original_name,
                                &out.parsed,
                                &self.config.template,
                                out.warning.as_deref(),
                                &scanned.path,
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
                                selected,
                                status,
                                wa_sent_to: None,
                            }
                        }
                        Err(err) => QueueItem {
                            id,
                            path: scanned.path,
                            original_name,
                            parsed: ParsedReceipt::default(),
                            raw_text: String::new(),
                            source: ExtractionSource::FallbackOnly,
                            thumbnail: None,
                            texture: None,
                            target_name: String::new(),
                            selected: false,
                            status: ItemStatus::Error(err),
                            wa_sent_to: None,
                        },
                    };

                    if scanned.from_watch
                        && self.config.auto_rename_on_watch
                        && matches!(item.status, ItemStatus::Ready)
                    {
                        auto_rename_ids.push(id);
                    }

                    // Replace existing item with same path if present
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
                self.rename_indices(&indices);
            }
        }

        // 3. WAHA background results
        while let Ok(msg) = self.waha_rx.try_recv() {
            match msg {
                WahaMsg::TestResult(res) => {
                    self.waha_test_state = match res {
                        Ok(ok_msg) => WahaTestState::Ok(ok_msg),
                        Err(err_msg) => WahaTestState::Err(err_msg),
                    };
                }
                WahaMsg::SendProgress {
                    entry_idx,
                    done,
                    total,
                    label,
                } => {
                    self.waha_modal.sending_in_progress = true;
                    self.waha_modal.sending_done = done;
                    self.waha_modal.sending_total = total;
                    self.waha_modal.sending_label = label;
                    if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                        entry.send_state = WahaItemSendState::Sending;
                    }
                }
                WahaMsg::SendItemResult {
                    entry_idx,
                    item_id,
                    recipient_label,
                    result,
                } => match result {
                    Ok(ok_detail) => {
                        if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                            entry.send_state = WahaItemSendState::Sent(ok_detail);
                            entry.selected = false;
                        }
                        if let Some(item) = self.items.iter_mut().find(|i| i.id == item_id) {
                            item.wa_sent_to = Some(recipient_label);
                        }
                    }
                    Err(err_msg) => {
                        if let Some(entry) = self.waha_modal.entries.get_mut(entry_idx) {
                            entry.send_state = WahaItemSendState::Failed(err_msg);
                        }
                    }
                },
                WahaMsg::SendFinished => {
                    self.waha_modal.sending_in_progress = false;
                    self.waha_modal.sending_done = self.waha_modal.sending_total;
                    let sent_n = self
                        .waha_modal
                        .entries
                        .iter()
                        .filter(|e| matches!(e.send_state, WahaItemSendState::Sent(_)))
                        .count();
                    let fail_n = self
                        .waha_modal
                        .entries
                        .iter()
                        .filter(|e| matches!(e.send_state, WahaItemSendState::Failed(_)))
                        .count();
                    if fail_n == 0 && sent_n > 0 {
                        let msg = format!("Berhasil mengirim {sent_n} resit ke Guru via WAHA.");
                        self.waha_modal.summary_msg = Some((true, msg.clone()));
                        self.banner = Some((BannerKind::Success, msg));
                    } else if fail_n > 0 {
                        let first_err = self
                            .waha_modal
                            .entries
                            .iter()
                            .find_map(|e| match &e.send_state {
                                WahaItemSendState::Failed(m) => Some(m.clone()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        let msg =
                            format!("Terkirim {sent_n} resit, gagal {fail_n} resit: {first_err}");
                        self.waha_modal.summary_msg = Some((false, msg.clone()));
                        self.banner = Some((BannerKind::Error, msg));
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
    ) -> ItemStatus {
        let base_target = render_target_filename(template, parsed, path);
        if is_already_matching(original_name, &base_target) {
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
        let mut plan_inputs = Vec::with_capacity(self.items.len());

        for item in &mut self.items {
            let base = render_target_filename(&template, &item.parsed, &item.path);
            let skip = match &item.status {
                ItemStatus::Renamed | ItemStatus::Error(_) => true,
                _ => {
                    if is_already_matching(&item.original_name, &base) {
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
                            );
                        }
                        false
                    }
                }
            };
            plan_inputs.push((item.path.clone(), base, skip));
        }

        let resolved = resolve_batch_collisions(&plan_inputs);
        for (item, target) in self.items.iter_mut().zip(resolved) {
            item.target_name = target;
        }
    }

    fn rename_selected(&mut self) {
        let indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.selected && !item.status.is_done())
            .map(|(idx, _)| idx)
            .collect();

        if indices.is_empty() {
            self.banner = Some((
                BannerKind::Info,
                "Tidak ada file terpilih yang siap di-rename.".to_string(),
            ));
            return;
        }

        self.rename_indices(&indices);
    }

    fn rename_indices(&mut self, indices: &[usize]) {
        self.recompute_targets();

        let mut plan = Vec::new();
        for &idx in indices {
            let Some(item) = self.items.get(idx) else {
                continue;
            };
            let parent = item
                .path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let to_path = parent.join(&item.target_name);
            self.recent_renames.mark(&item.path);
            self.recent_renames.mark(&to_path);
            plan.push((idx, item.path.clone(), to_path));
        }

        let (outcomes, history_err) = execute_renames(&plan, &self.history_path);
        let mut ok_count = 0usize;
        let mut err_msgs = Vec::new();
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
            self.banner = Some((
                BannerKind::Success,
                format!("Berhasil me-rename {ok_count} file. Tekan Ctrl+Z jika ingin membatalkan."),
            ));
        } else {
            self.banner = Some((
                BannerKind::Error,
                format!(
                    "Berhasil {ok_count} file, gagal {} file: {}",
                    err_msgs.len(),
                    err_msgs.first().cloned().unwrap_or_default()
                ),
            ));
        }

        if !renamed_student_fee_ids.is_empty() && self.config.waha.auto_prompt_after_rename {
            self.open_waha_send_modal_for_items(&renamed_student_fee_ids);
        }
    }

    fn perform_undo(&mut self) {
        match undo_last_batch(&self.history_path) {
            Ok(report) => {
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
                        item.status = Self::evaluate_item_status(
                            &item.original_name,
                            &item.parsed,
                            &self.config.template,
                            None,
                            &item.path,
                        );
                        item.selected = matches!(item.status, ItemStatus::Ready);
                    }
                }
                self.undo_last_count = UndoHistory::load_from(&self.history_path).last_batch_len();
                self.recompute_targets();

                if report.errors.is_empty() {
                    self.banner = Some((
                        BannerKind::Success,
                        format!(
                            "Undo berhasil: {} file dikembalikan ke nama awal.",
                            report.restored.len()
                        ),
                    ));
                } else {
                    self.banner = Some((
                        BannerKind::Error,
                        format!(
                            "Dikembalikan {} file, {} kendala: {}",
                            report.restored.len(),
                            report.errors.len(),
                            report.errors.first().cloned().unwrap_or_default()
                        ),
                    ));
                }
            }
            Err(e) => {
                self.banner = Some((BannerKind::Info, e));
            }
        }
    }

    fn toggle_watcher(&mut self) {
        if self.watch_enabled {
            self.watch_enabled = false;
            self.watcher = None;
            self.banner = Some((BannerKind::Info, "Auto-Watch dimatikan.".to_string()));
        } else {
            let Some(dir) = self.active_folder.clone() else {
                self.banner = Some((
                    BannerKind::Info,
                    "Pilih folder terlebih dahulu untuk mengaktifkan Auto-Watch.".to_string(),
                ));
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
                    self.banner = Some((
                        BannerKind::Success,
                        format!("Auto-Watch aktif memantau {}", dir.display()),
                    ));
                }
                Err(e) => {
                    self.banner = Some((BannerKind::Error, e));
                }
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
                    self.banner = Some((BannerKind::Error, e));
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
                        )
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
                    || item.target_name.to_ascii_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn render_ui(&mut self, ctx: &egui::Context) {
        self.apply_theme(ctx);
        self.poll_background_events(ctx);
        self.handle_shortcuts_and_drop(ctx);

        let p = Palette::for_theme(self.config.theme);

        // Top Bar + Template/Filter Strip
        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                self.render_top_bar(ui, ctx, p);
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                self.render_template_and_filter_bar(ui, p);
            });

        // Bottom Action Bar
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                self.render_bottom_bar(ui, p);
            });

        // Right Inspector Drawer (when an item is selected)
        if let Some(sel_id) = self.selected_item_id {
            if self.items.iter().any(|i| i.id == sel_id) {
                egui::SidePanel::right("inspector_panel")
                    .resizable(true)
                    .default_width(305.0)
                    .min_width(275.0)
                    .max_width(440.0)
                    .frame(
                        egui::Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .inner_margin(Margin::same(14)),
                    )
                    .show(ctx, |ui| {
                        self.render_inspector(ui, ctx, sel_id, p);
                    });
            } else {
                self.selected_item_id = None;
            }
        }

        // Main Center Workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                self.render_banners_and_progress(ui, p);
                if self.items.is_empty() && self.scan_progress.is_none() {
                    self.render_empty_state(ui, ctx, p);
                } else {
                    self.render_queue_table(ui, p);
                }
            });

        // Settings Modal
        if self.settings_open {
            self.render_settings_modal(ctx, p);
        }

        // Post-Rename / Manual WAHA Send Modal
        if self.waha_modal.open {
            self.render_waha_send_modal(ctx, p);
        }

        // File Hover Overlay for Drag & Drop
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(145));
            let box_rect = egui::Rect::from_center_size(screen.center(), Vec2::new(420.0, 140.0));
            painter.rect_filled(box_rect, CornerRadius::same(12), p.surface);
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(12),
                Stroke::new(2.0_f32, p.accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                box_rect.center() - Vec2::new(0.0, 12.0),
                egui::Align2::CENTER_CENTER,
                "Lepaskan file atau folder di sini",
                egui::FontId::proportional(18.0),
                p.ink,
            );
            painter.text(
                box_rect.center() + Vec2::new(0.0, 16.0),
                egui::Align2::CENTER_CENTER,
                "Mendukung PDF, JPG, JPEG, dan PNG",
                egui::FontId::proportional(13.0),
                p.muted,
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
        let (ctrl_o, ctrl_r, ctrl_z, esc, arrow_down, arrow_up) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::O),
                i.modifiers.command && i.key_pressed(egui::Key::R),
                i.modifiers.command && i.key_pressed(egui::Key::Z),
                i.key_pressed(egui::Key::Escape),
                !i.modifiers.any() && i.key_pressed(egui::Key::ArrowDown),
                !i.modifiers.any() && i.key_pressed(egui::Key::ArrowUp),
            )
        });

        if esc {
            if self.waha_modal.open && !self.waha_modal.sending_in_progress {
                self.waha_modal.open = false;
            } else if self.settings_open {
                self.settings_open = false;
            } else if !any_text_focused && self.selected_item_id.is_some() {
                self.selected_item_id = None;
            }
        }
        if !any_text_focused
            && !self.settings_open
            && !self.waha_modal.open
            && (arrow_down || arrow_up)
        {
            let visible = self.visible_item_indices();
            if !visible.is_empty() {
                let current_pos = self
                    .selected_item_id
                    .and_then(|id| visible.iter().position(|&idx| self.items[idx].id == id));
                let next_pos = match current_pos {
                    Some(pos) if arrow_down => (pos + 1).min(visible.len() - 1),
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
            self.rename_selected();
        }
        if ctrl_z && !any_text_focused && self.undo_last_count > 0 {
            self.perform_undo();
        }
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        let cur_theme = self.config.theme;
        let folder_clone = self.active_folder.clone();
        let mut toggle_theme = false;
        let mut open_settings_tab: Option<SettingsTab> = None;

        egui::Sides::new().show(
            ui,
            |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), egui::Sense::hover());
                paint_brand_icon(ui.painter(), rect, p);

                ui.label(RichText::new("ResitRapih").strong().size(17.0).color(p.ink));

                ui.separator();

                if ui
                    .button(RichText::new("Pilih Folder").color(p.ink))
                    .on_hover_text("Buka folder struk dan tagihan (Ctrl+O)")
                    .clicked()
                {
                    if let Some(dir) = platform::pick_folder(self.active_folder.as_deref()) {
                        self.scan_folder(dir, ctx);
                    }
                }

                if ui
                    .button(RichText::new("Tambah File").color(p.ink))
                    .on_hover_text("Tambahkan satu atau beberapa file PDF, JPG, PNG")
                    .clicked()
                {
                    let picked = platform::pick_files(self.active_folder.as_deref());
                    if !picked.is_empty() {
                        self.add_files(picked, false, ctx);
                    }
                }

                if ui
                    .add_enabled(
                        self.active_folder.is_some() && self.scan_progress.is_none(),
                        egui::Button::new(RichText::new("Pindai Ulang").color(p.ink)),
                    )
                    .on_hover_text("Pindai ulang semua file di folder aktif")
                    .clicked()
                {
                    if let Some(dir) = self.active_folder.clone() {
                        self.scan_folder(dir, ctx);
                    }
                }

                let watch_label = if self.watch_enabled {
                    "Auto-Watch: Aktif"
                } else {
                    "Auto-Watch: Mati"
                };
                let watch_btn =
                    egui::Button::new(RichText::new(watch_label).color(if self.watch_enabled {
                        p.accent_fg
                    } else {
                        p.ink
                    }))
                    .fill(if self.watch_enabled {
                        p.accent
                    } else {
                        p.subtle
                    });
                if ui
                    .add(watch_btn)
                    .on_hover_text("Pantau folder otomatis saat ada file baru masuk")
                    .clicked()
                {
                    self.toggle_watcher();
                }

                if self.watch_enabled {
                    let mut auto_ren = self.config.auto_rename_on_watch;
                    if ui
                        .checkbox(&mut auto_ren, "Langsung rename")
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
                if let Some(folder) = &folder_clone {
                    let display = shorten_path(folder, 24);
                    egui::Frame::new()
                        .fill(p.subtle)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(RichText::new(display).size(11.5).color(p.muted))
                                .on_hover_text(folder.display().to_string());
                        });
                }

                if ui
                    .button(RichText::new("WAHA & Guru").color(p.ink))
                    .on_hover_text("Atur koneksi WhatsApp WAHA dan daftar kontak Guru")
                    .clicked()
                {
                    open_settings_tab = Some(SettingsTab::WahaAndTeachers);
                }

                if ui
                    .button(RichText::new("Pengaturan").color(p.ink))
                    .on_hover_text("Pengaturan OCR, AI Vision, WAHA, dan Daftar Guru")
                    .clicked()
                {
                    open_settings_tab = Some(SettingsTab::OcrAndAi);
                }

                let theme_btn_text = match cur_theme {
                    ThemeMode::Light => "Mode Gelap",
                    ThemeMode::Dark => "Mode Terang",
                };
                if ui
                    .button(RichText::new(theme_btn_text).color(p.ink))
                    .on_hover_text("Ganti tema Kertas Struk / Meja Malam")
                    .clicked()
                {
                    toggle_theme = true;
                }
            },
        );

        if toggle_theme {
            self.config.theme = self.config.theme.toggle();
            self.save_config();
            self.apply_theme(ctx);
        }
        if let Some(tab) = open_settings_tab {
            self.settings_tab = tab;
            self.settings_open = true;
        }
    }

    fn render_template_and_filter_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        let mut template_changed = false;

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Template:")
                    .strong()
                    .size(12.5)
                    .color(p.muted),
            );

            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.config.template)
                    .desired_width(162.0)
                    .hint_text("{date}_{vendor}_{amount}"),
            );
            if resp.changed() {
                template_changed = true;
            }

            egui::ComboBox::from_id_salt("template_preset_combo")
                .selected_text("Preset")
                .width(84.0)
                .show_ui(ui, |ui| {
                    for (label, tpl) in TEMPLATE_PRESETS {
                        if ui
                            .selectable_label(self.config.template == *tpl, *label)
                            .clicked()
                        {
                            self.config.template = (*tpl).to_string();
                            template_changed = true;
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
                let chip =
                    egui::Button::new(RichText::new(format!("+{token}")).size(11.5).color(p.ink))
                        .fill(p.subtle)
                        .stroke(Stroke::new(1.0_f32, p.border));
                if ui.add(chip).clicked() {
                    if !self.config.template.is_empty()
                        && !self.config.template.ends_with('_')
                        && !self.config.template.ends_with('-')
                    {
                        self.config.template.push('_');
                    }
                    self.config.template.push_str(token);
                    template_changed = true;
                }
            }

            let sample = ParsedReceipt {
                date: "2026-11-27".to_string(),
                date_from_file_mtime: false,
                vendor: "Indomaret".to_string(),
                amount: "Rp125000".to_string(),
                currency: "Rp".to_string(),
                invoice: "INV402".to_string(),
                category: "Belanja".to_string(),
                is_student_fee: false,
                student_name: "Ahmad Fauzi".to_string(),
            };
            let example_name =
                render_target_filename(&self.config.template, &sample, Path::new("struk.pdf"));
            ui.label(
                RichText::new(format!("Contoh: {example_name}"))
                    .size(12.0)
                    .monospace()
                    .color(p.muted),
            );
        });

        if template_changed {
            self.recompute_targets();
            self.save_config();
        }

        ui.add_space(6.0);

        // Filter tabs + Search bar
        let total_n = self.items.len();
        let ready_n = self
            .items
            .iter()
            .filter(|i| matches!(i.status, ItemStatus::Ready))
            .count();
        let review_n = self
            .items
            .iter()
            .filter(|i| matches!(i.status, ItemStatus::NeedsReview(_) | ItemStatus::Error(_)))
            .count();
        let done_n = self.items.iter().filter(|i| i.status.is_done()).count();

        ui.horizontal_wrapped(|ui| {
            for (filter, label) in [
                (StatusFilter::All, format!("Semua ({total_n})")),
                (StatusFilter::Ready, format!("Siap ({ready_n})")),
                (StatusFilter::NeedsReview, format!("Perlu Cek ({review_n})")),
                (StatusFilter::Done, format!("Selesai ({done_n})")),
            ] {
                let active = self.status_filter == filter;
                let btn = egui::Button::new(RichText::new(label).size(12.5).color(if active {
                    p.accent_fg
                } else {
                    p.ink
                }))
                .fill(if active { p.accent } else { p.subtle });
                if ui.add(btn).clicked() {
                    self.status_filter = filter;
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.search_query.is_empty() && ui.small_button("Bersihkan").clicked() {
                    self.search_query.clear();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .desired_width(220.0)
                        .hint_text("Cari nama file, vendor, nominal..."),
                );
            });
        });
    }

    fn render_banners_and_progress(&mut self, ui: &mut egui::Ui, p: Palette) {
        if let Some(prog) = &self.scan_progress {
            let frac = if prog.total == 0 {
                0.0
            } else {
                (prog.done as f32 / prog.total as f32).clamp(0.0, 1.0)
            };
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Memindai {} / {} file: {}",
                                (prog.done + 1).min(prog.total),
                                prog.total,
                                prog.current_name
                            ))
                            .size(12.5)
                            .color(p.ink),
                        );
                    });
                    ui.add_space(4.0);
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .fill(p.accent)
                            .desired_height(6.0),
                    );
                });
            ui.add_space(8.0);
        }

        let mut dismiss = false;
        if let Some((kind, msg)) = &self.banner {
            let (fg, bg) = match kind {
                BannerKind::Info => (p.done_fg, p.done_bg),
                BannerKind::Success => (p.ready_fg, p.ready_bg),
                BannerKind::Error => (p.err_fg, p.err_bg),
            };
            egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.4)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(msg).size(12.5).color(fg));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Tutup").clicked() {
                                dismiss = true;
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }
        if dismiss {
            self.banner = None;
        }
    }

    fn render_empty_state(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        let avail = ui.available_size();
        ui.allocate_ui_with_layout(
            avail,
            egui::Layout::centered_and_justified(egui::Direction::TopDown),
            |ui| {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.5_f32, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(36, 32))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0);
                        ui.vertical_centered(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::new(48.0, 48.0), egui::Sense::hover());
                            paint_brand_icon(ui.painter(), icon_rect, p);
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("Seret & Lepas Struk atau Tagihan ke Sini")
                                    .strong()
                                    .size(19.0)
                                    .color(p.ink),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "Otomatis mendeteksi tanggal, vendor, dan total dari file PDF (digital maupun hasil scan), JPG, dan PNG.",
                                )
                                .size(13.0)
                                .color(p.muted),
                            );
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                ui.add_space(100.0);
                                let primary = egui::Button::new(
                                    RichText::new("Pilih Folder")
                                        .strong()
                                        .color(p.accent_fg),
                                )
                                .fill(p.accent)
                                .min_size(Vec2::new(140.0, 34.0));
                                if ui.add(primary).clicked() {
                                    if let Some(dir) =
                                        platform::pick_folder(self.active_folder.as_deref())
                                    {
                                        self.scan_folder(dir, ctx);
                                    }
                                }

                                let secondary = egui::Button::new(
                                    RichText::new("Pilih File").color(p.ink),
                                )
                                .fill(p.subtle)
                                .min_size(Vec2::new(130.0, 34.0));
                                if ui.add(secondary).clicked() {
                                    let picked = platform::pick_files(self.active_folder.as_deref());
                                    if !picked.is_empty() {
                                        self.add_files(picked, false, ctx);
                                    }
                                }
                            });
                            ui.add_space(18.0);
                            ui.separator();
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(
                                    "Pintasan: Ctrl+O Pilih Folder  |  Ctrl+R Rename Terpilih  |  Ctrl+Z Undo Terakhir",
                                )
                                .size(11.5)
                                .color(p.muted),
                            );
                        });
                    });
            },
        );
    }

    fn render_queue_table(&mut self, ui: &mut egui::Ui, p: Palette) {
        let visible = self.visible_item_indices();

        let actionable_visible: Vec<usize> = visible
            .iter()
            .copied()
            .filter(|&i| !self.items[i].status.is_done())
            .collect();
        let all_checked = !actionable_visible.is_empty()
            && actionable_visible.iter().all(|&i| self.items[i].selected);

        let mut toggle_all: Option<bool> = None;
        let mut clicked_id: Option<u64> = None;

        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                let avail_height = ui.available_height().max(200.0);
                let avail_w = ui.available_width();
                let orig_col_w = (avail_w * 0.18).clamp(95.0, 150.0);
                let vendor_col_w = (avail_w * 0.11).clamp(68.0, 102.0);
                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .sense(egui::Sense::click())
                    .min_scrolled_height(avail_height)
                    .max_scroll_height(avail_height)
                    .column(Column::exact(26.0))
                    .column(Column::initial(orig_col_w).at_least(90.0).clip(true))
                    .column(Column::exact(82.0))
                    .column(Column::initial(vendor_col_w).at_least(66.0).clip(true))
                    .column(Column::exact(78.0))
                    .column(Column::remainder().at_least(120.0).clip(true))
                    .column(Column::exact(96.0))
                    .header(26.0, |mut header| {
                        header.col(|ui| {
                            let mut checked = all_checked;
                            if ui
                                .add_enabled(
                                    !actionable_visible.is_empty(),
                                    egui::Checkbox::without_text(&mut checked),
                                )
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
                            "Nama Baru (Preview)",
                            "Status",
                        ] {
                            header.col(|ui| {
                                ui.label(RichText::new(title).strong().size(12.0).color(p.muted));
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(30.0, visible.len(), |mut row| {
                            let idx = visible[row.index()];
                            let item = &mut self.items[idx];
                            let is_selected_row = self.selected_item_id == Some(item.id);
                            row.set_selected(is_selected_row);

                            row.col(|ui| {
                                ui.add_enabled(
                                    !item.status.is_done(),
                                    egui::Checkbox::without_text(&mut item.selected),
                                );
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(&item.original_name).size(12.5).color(p.ink),
                                )
                                .on_hover_text(item.path.display().to_string());
                            });
                            row.col(|ui| {
                                let date_txt = if item.parsed.date.is_empty() {
                                    "-".to_string()
                                } else if item.parsed.date_from_file_mtime {
                                    format!("{}*", item.parsed.date)
                                } else {
                                    item.parsed.date.clone()
                                };
                                let resp =
                                    ui.label(RichText::new(date_txt).monospace().size(12.0).color(
                                        if item.parsed.date_from_file_mtime {
                                            p.muted
                                        } else {
                                            p.ink
                                        },
                                    ));
                                if item.parsed.date_from_file_mtime {
                                    resp.on_hover_text("Diambil dari tanggal modifikasi file");
                                }
                            });
                            row.col(|ui| {
                                let v = if item.parsed.vendor.is_empty() {
                                    "TanpaVendor"
                                } else {
                                    &item.parsed.vendor
                                };
                                ui.label(RichText::new(v).size(12.5).color(
                                    if item.parsed.vendor.is_empty() {
                                        p.muted
                                    } else {
                                        p.ink
                                    },
                                ));
                            });
                            row.col(|ui| {
                                let amt = if item.parsed.amount.is_empty() {
                                    "-"
                                } else {
                                    &item.parsed.amount
                                };
                                ui.label(RichText::new(amt).monospace().size(12.0).color(p.ink));
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(&item.target_name)
                                        .monospace()
                                        .size(12.0)
                                        .color(p.accent),
                                )
                                .on_hover_text(&item.target_name);
                            });
                            row.col(|ui| {
                                let (label, fg, bg, tooltip) = if let Some(guru) = &item.wa_sent_to
                                {
                                    (
                                        "Terkirim WA",
                                        p.ready_fg,
                                        p.ready_bg,
                                        Some(format!("Resit sudah dikirim via WAHA ke {guru}")),
                                    )
                                } else {
                                    let (fg, bg) = match &item.status {
                                        ItemStatus::Ready => (p.ready_fg, p.ready_bg),
                                        ItemStatus::NeedsReview(_) => (p.review_fg, p.review_bg),
                                        ItemStatus::AlreadyMatching | ItemStatus::Renamed => {
                                            (p.done_fg, p.done_bg)
                                        }
                                        ItemStatus::Error(_) => (p.err_fg, p.err_bg),
                                    };
                                    (
                                        item.status.label(),
                                        fg,
                                        bg,
                                        item.status.detail().map(str::to_string),
                                    )
                                };
                                let badge = egui::Frame::new()
                                    .fill(bg)
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(label).strong().size(11.0).color(fg),
                                        );
                                    });
                                if let Some(detail) = tooltip {
                                    badge.response.on_hover_text(detail);
                                }
                            });

                            if row.response().clicked() {
                                clicked_id = Some(item.id);
                            }
                        });
                    });
            });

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
        p: Palette,
    ) {
        let Some(idx) = self.items.iter().position(|i| i.id == sel_id) else {
            return;
        };

        let mut close_inspector = false;
        let mut field_edited = false;
        let mut rename_this = false;
        let mut send_waha_this = false;
        let mut open_location = false;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Inspektor Dokumen")
                    .strong()
                    .size(15.0)
                    .color(p.ink),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Tutup").clicked() {
                    close_inspector = true;
                }
            });
        });
        ui.separator();

        egui::ScrollArea::vertical().show(ui, |ui| {
            let item = &mut self.items[idx];

            ui.label(
                RichText::new(&item.original_name)
                    .strong()
                    .size(13.0)
                    .color(p.ink),
            );
            ui.label(
                RichText::new(format!("Sumber: {}", item.source.label()))
                    .size(11.5)
                    .color(p.muted),
            );
            if let Some(detail) = item.status.detail() {
                ui.add_space(4.0);
                ui.label(RichText::new(detail).size(11.5).color(p.review_fg));
            }
            if let Some(guru) = &item.wa_sent_to {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("Terkirim WA ke: {guru}"))
                        .strong()
                        .size(11.5)
                        .color(p.ready_fg),
                );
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
                let max_w = ui.available_width().min(280.0);
                let max_h = 115.0;
                let scale = (max_w / tex_size.x).min(max_h / tex_size.y).min(1.0);
                let draw_size = tex_size * scale;
                egui::Frame::new()
                    .fill(p.subtle)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.image((tex.id(), draw_size));
                        });
                    });
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new("Data Terdeteksi (Bisa Diedit)")
                    .strong()
                    .size(12.5)
                    .color(p.muted),
            );
            ui.add_space(4.0);

            egui::Grid::new("inspector_fields_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    let date_label = if item.parsed.date_from_file_mtime {
                        "Tanggal (tgl file):"
                    } else {
                        "Tanggal:"
                    };
                    ui.label(RichText::new(date_label).size(12.0).color(p.muted));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut item.parsed.date)
                                .desired_width(185.0)
                                .hint_text("YYYY-MM-DD"),
                        )
                        .changed()
                    {
                        item.parsed.date_from_file_mtime = false;
                        field_edited = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Vendor:").size(12.0).color(p.muted));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut item.parsed.vendor)
                                .desired_width(185.0)
                                .hint_text("Nama toko / penyedia"),
                        )
                        .changed()
                    {
                        field_edited = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Total:").size(12.0).color(p.muted));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut item.parsed.amount)
                                .desired_width(185.0)
                                .hint_text("Rp125000 / RM45.90"),
                        )
                        .changed()
                    {
                        field_edited = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("No. Resit:").size(12.0).color(p.muted));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut item.parsed.invoice)
                                .desired_width(185.0)
                                .hint_text("Opsional"),
                        )
                        .changed()
                    {
                        field_edited = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Kategori:").size(12.0).color(p.muted));
                    egui::ComboBox::from_id_salt("inspector_category")
                        .selected_text(if item.parsed.category.is_empty() {
                            "Lainnya"
                        } else {
                            &item.parsed.category
                        })
                        .width(185.0)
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

                    ui.label(RichText::new("Yuran:").size(12.0).color(p.muted));
                    if ui
                        .checkbox(&mut item.parsed.is_student_fee, "Resit Yuran Siswa")
                        .changed()
                    {
                        if item.parsed.is_student_fee {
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
                        ui.label(RichText::new("Nama Siswa:").size(12.0).color(p.muted));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut item.parsed.student_name)
                                    .desired_width(185.0)
                                    .hint_text("Nama siswa / murid"),
                            )
                            .changed()
                        {
                            field_edited = true;
                        }
                        ui.end_row();
                    }
                });

            ui.add_space(10.0);
            ui.label(
                RichText::new("Preview Nama Baru:")
                    .strong()
                    .size(12.0)
                    .color(p.muted),
            );
            egui::Frame::new()
                .fill(p.subtle)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&item.target_name)
                            .monospace()
                            .size(12.5)
                            .color(p.accent),
                    );
                });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let can_rename = !item.status.is_done();
                let btn =
                    egui::Button::new(RichText::new("Rename File Ini").strong().color(p.accent_fg))
                        .fill(p.accent);
                if ui.add_enabled(can_rename, btn).clicked() {
                    rename_this = true;
                }
                if ui
                    .button(RichText::new("Kirim via WAHA").color(p.ink))
                    .on_hover_text("Kirim resit ini ke Guru via WhatsApp (WAHA)")
                    .clicked()
                {
                    send_waha_this = true;
                }
                if ui.button("Buka Lokasi File").clicked() {
                    open_location = true;
                }
            });

            ui.add_space(12.0);
            egui::CollapsingHeader::new("Teks Terbaca")
                .default_open(false)
                .show(ui, |ui| {
                    let preview_text = if item.raw_text.trim().is_empty() {
                        "(Tidak ada teks terbaca)"
                    } else {
                        item.raw_text.as_str()
                    };
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut preview_text.to_string())
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .interactive(false),
                            );
                        });
                });
        });

        if close_inspector {
            self.selected_item_id = None;
        }
        if field_edited {
            let template = self.config.template.clone();
            let item = &mut self.items[idx];
            if !matches!(item.status, ItemStatus::Renamed) {
                item.status = Self::evaluate_item_status(
                    &item.original_name,
                    &item.parsed,
                    &template,
                    None,
                    &item.path,
                );
                item.selected = matches!(item.status, ItemStatus::Ready);
            }
            self.recompute_targets();
        }
        if rename_this {
            self.rename_indices(&[idx]);
        }
        if send_waha_this {
            self.open_waha_send_modal_for_items(&[sel_id]);
        }
        if open_location {
            let path = self.items[idx].path.clone();
            if let Err(e) = platform::reveal_in_file_manager(&path) {
                self.banner = Some((BannerKind::Error, e));
            }
        }
    }

    fn render_bottom_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        let total = self.items.len();
        let selected_count = self
            .items
            .iter()
            .filter(|i| i.selected && !i.status.is_done())
            .count();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{selected_count} dipilih dari {total} file"))
                    .size(13.0)
                    .color(p.muted),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cta_text = format!("Rename Terpilih ({selected_count} File)");
                let cta_btn =
                    egui::Button::new(RichText::new(cta_text).strong().color(p.accent_fg))
                        .fill(p.accent)
                        .min_size(Vec2::new(185.0, 32.0));
                if ui.add_enabled(selected_count > 0, cta_btn).clicked() {
                    self.rename_selected();
                }

                let undo_label = if self.undo_last_count > 0 {
                    format!("Undo Terakhir ({} file, Ctrl+Z)", self.undo_last_count)
                } else {
                    "Undo Terakhir (Ctrl+Z)".to_string()
                };
                if ui
                    .add_enabled(
                        self.undo_last_count > 0,
                        egui::Button::new(RichText::new(undo_label).color(p.ink))
                            .min_size(Vec2::new(175.0, 32.0)),
                    )
                    .clicked()
                {
                    self.perform_undo();
                }
            });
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

        let mut jobs: Vec<(usize, u64, PathBuf, String, String, String)> = Vec::new();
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

            jobs.push((
                entry_idx,
                entry.item_id,
                entry.file_path.clone(),
                recipient_label,
                normalized_chat_id,
                entry.caption.clone(),
            ));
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
        self.waha_modal.sending_label = format!("Menyiapkan pengiriman {total} resit...");
        self.waha_modal.summary_msg = None;

        let waha_cfg = self.config.waha.clone();
        let tx = self.waha_tx.clone();
        let repaint_ctx = ctx.clone();

        thread::spawn(move || {
            for (job_pos, (entry_idx, item_id, file_path, recipient_label, chat_id, caption)) in
                jobs.into_iter().enumerate()
            {
                let _ = tx.send(WahaMsg::SendProgress {
                    entry_idx,
                    done: job_pos,
                    total,
                    label: format!(
                        "Mengirim {} / {} resit ke {}...",
                        job_pos + 1,
                        total,
                        recipient_label
                    ),
                });
                repaint_ctx.request_repaint();

                let result = send_receipt_via_waha(&waha_cfg, &chat_id, &file_path, &caption);
                let _ = tx.send(WahaMsg::SendItemResult {
                    entry_idx,
                    item_id,
                    recipient_label,
                    result,
                });
                repaint_ctx.request_repaint();

                if job_pos + 1 < total {
                    thread::sleep(Duration::from_millis(1500));
                }
            }
            let _ = tx.send(WahaMsg::SendFinished);
            repaint_ctx.request_repaint();
        });
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context, p: Palette) {
        let mut open = self.settings_open;
        let mut close_clicked = false;
        let mut should_save = false;
        let mut trigger_waha_test = false;

        let screen_center = ctx.screen_rect().center();
        let scroll_max_h = (ctx.screen_rect().height() - 210.0).clamp(240.0, 470.0);

        egui::Window::new("Pengaturan ResitRapih")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen_center)
            .default_width(640.0)
            .show(ctx, |ui| {
                // Tab header bar
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (SettingsTab::OcrAndAi, "OCR & AI Vision"),
                        (SettingsTab::WahaAndTeachers, "WAHA & Daftar Guru"),
                    ] {
                        let active = self.settings_tab == tab;
                        let btn = egui::Button::new(
                            RichText::new(label).strong().size(13.0).color(if active {
                                p.accent_fg
                            } else {
                                p.ink
                            }),
                        )
                        .fill(if active { p.accent } else { p.subtle })
                        .min_size(Vec2::new(155.0, 28.0));
                        if ui.add(btn).clicked() {
                            self.settings_tab = tab;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .max_height(scroll_max_h)
                    .show(ui, |ui| match self.settings_tab {
                        SettingsTab::OcrAndAi => {
                            self.render_settings_tab_ocr_ai(ui, p, &mut should_save);
                        }
                        SettingsTab::WahaAndTeachers => {
                            self.render_settings_tab_waha_teachers(
                                ui,
                                p,
                                &mut should_save,
                                &mut trigger_waha_test,
                            );
                        }
                    });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Simpan & Tutup").strong().color(p.accent_fg),
                            )
                            .fill(p.accent),
                        )
                        .clicked()
                    {
                        should_save = true;
                        close_clicked = true;
                    }
                });
            });

        self.settings_open = open && !close_clicked;
        if should_save {
            self.save_config();
        }
        if trigger_waha_test {
            self.start_waha_connection_test(ctx);
        }
    }

    fn render_settings_tab_ocr_ai(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        should_save: &mut bool,
    ) {
        ui.label(
            RichText::new("Mode Pembacaan Dokumen")
                .strong()
                .color(p.ink),
        );
        for mode in [
            OcrMode::OfflineOnly,
            OcrMode::HybridAiFallback,
            OcrMode::AiVisionAlways,
        ] {
            if ui
                .radio_value(&mut self.config.ocr_mode, mode, mode.label())
                .changed()
            {
                *should_save = true;
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            RichText::new("AI Vision API (Opsional untuk Mode Hibrida / AI)")
                .strong()
                .color(p.ink),
        );
        ui.add_space(4.0);

        egui::Grid::new("ai_settings_grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Provider:");
                ui.horizontal(|ui| {
                    let mut provider = self.config.ai_provider;
                    if ui
                        .radio_value(
                            &mut provider,
                            AiProvider::Gemini,
                            AiProvider::Gemini.label(),
                        )
                        .changed()
                    {
                        self.config.apply_provider_defaults(provider);
                        *should_save = true;
                    }
                    if ui
                        .radio_value(
                            &mut provider,
                            AiProvider::OpenAiCompatible,
                            AiProvider::OpenAiCompatible.label(),
                        )
                        .changed()
                    {
                        self.config.apply_provider_defaults(provider);
                        *should_save = true;
                    }
                });
                ui.end_row();

                ui.label("Endpoint URL:");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.ai_endpoint)
                            .desired_width(360.0),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label("Model:");
                if ui
                    .add(egui::TextEdit::singleline(&mut self.config.ai_model).desired_width(240.0))
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label("API Key:");
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.config.ai_api_key)
                                .password(!self.show_api_key)
                                .desired_width(280.0)
                                .hint_text("Tempel API key di sini"),
                        )
                        .changed()
                    {
                        *should_save = true;
                    }
                    let toggle_lbl = if self.show_api_key {
                        "Sembunyikan"
                    } else {
                        "Lihat"
                    };
                    if ui.small_button(toggle_lbl).clicked() {
                        self.show_api_key = !self.show_api_key;
                    }
                });
                ui.end_row();
            });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(RichText::new("Alias Vendor Kustom").strong().color(p.ink));
        ui.label(
            RichText::new(
                "Contoh: jika di struk tertulis 'KOPERASI MAJU', ubah otomatis menjadi 'KoperasiMaju'.",
            )
            .size(11.5)
            .color(p.muted),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_alias_from)
                    .desired_width(190.0)
                    .hint_text("Teks di struk"),
            );
            ui.label("->");
            ui.add(
                egui::TextEdit::singleline(&mut self.new_alias_to)
                    .desired_width(170.0)
                    .hint_text("Nama vendor singkat"),
            );
            if ui.button("Tambah").clicked() {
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
            ui.horizontal(|ui| {
                ui.label(format!("{from} -> {to}"));
                if ui.small_button("Hapus").clicked() {
                    remove_idx = Some(i);
                }
            });
        }
        if let Some(i) = remove_idx {
            self.config.custom_vendor_aliases.remove(i);
            *should_save = true;
        }
    }

    fn render_settings_tab_waha_teachers(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        should_save: &mut bool,
        trigger_waha_test: &mut bool,
    ) {
        ui.label(
            RichText::new("Konfigurasi Server WAHA (WhatsApp HTTP API)")
                .strong()
                .color(p.ink),
        );
        ui.add_space(4.0);

        egui::Grid::new("waha_settings_grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("URL Server WAHA:");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.waha.base_url)
                            .desired_width(370.0)
                            .hint_text("http://localhost:3000 atau https://waha.domain.com"),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label("Nama Sesi:");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.config.waha.session)
                            .desired_width(200.0)
                            .hint_text("default"),
                    )
                    .changed()
                {
                    *should_save = true;
                }
                ui.end_row();

                ui.label("API Key WAHA:");
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.config.waha.api_key)
                                .password(!self.show_waha_api_key)
                                .desired_width(280.0)
                                .hint_text("Header X-Api-Key (opsional)"),
                        )
                        .changed()
                    {
                        *should_save = true;
                    }
                    let toggle_lbl = if self.show_waha_api_key {
                        "Sembunyikan"
                    } else {
                        "Lihat"
                    };
                    if ui.small_button(toggle_lbl).clicked() {
                        self.show_waha_api_key = !self.show_waha_api_key;
                    }
                });
                ui.end_row();
            });

        ui.add_space(6.0);
        if ui
            .checkbox(
                &mut self.config.waha.auto_prompt_after_rename,
                "Tampilkan pilihan kirim ke Guru otomatis setelah rename resit yuran",
            )
            .changed()
        {
            *should_save = true;
        }
        if ui
            .checkbox(
                &mut self.config.waha.humanize_typing,
                "Simulasi mengetik alami sebelum kirim",
            )
            .changed()
        {
            *should_save = true;
        }
        if ui
            .checkbox(
                &mut self.config.waha.send_all_as_document,
                "Kirim semua file sebagai dokumen (termasuk JPG/PNG)",
            )
            .changed()
        {
            *should_save = true;
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let testing = matches!(self.waha_test_state, WahaTestState::Testing);
            let test_btn =
                egui::Button::new(RichText::new("Tes Koneksi WAHA").color(p.ink)).fill(p.subtle);
            if ui.add_enabled(!testing, test_btn).clicked() {
                *should_save = true;
                *trigger_waha_test = true;
            }
            match &self.waha_test_state {
                WahaTestState::Idle => {}
                WahaTestState::Testing => {
                    ui.label(
                        RichText::new("Memeriksa koneksi ke server WAHA...")
                            .size(12.0)
                            .color(p.muted),
                    );
                }
                WahaTestState::Ok(msg) => {
                    egui::Frame::new()
                        .fill(p.ready_bg)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).size(12.0).color(p.ready_fg));
                        });
                }
                WahaTestState::Err(err) => {
                    egui::Frame::new()
                        .fill(p.err_bg)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(err).size(12.0).color(p.err_fg));
                        });
                }
            }
        });

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(RichText::new("Daftar Guru").strong().color(p.ink));
        ui.label(
            RichText::new(
                "Simpan kontak Guru dan kata kunci nama siswa atau kelas agar Guru penerima otomatis terpilih saat mengirim resit yuran.",
            )
            .size(11.5)
            .color(p.muted),
        );
        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_teacher_name)
                    .desired_width(140.0)
                    .hint_text("Nama Guru"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_teacher_phone)
                    .desired_width(155.0)
                    .hint_text("No. WA / Chat ID"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_teacher_keywords)
                    .desired_width(175.0)
                    .hint_text("Siswa / Kelas (opsional)"),
            );
            if ui
                .add(
                    egui::Button::new(RichText::new("Tambah Guru").strong().color(p.accent_fg))
                        .fill(p.accent),
                )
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
            match normalize_wa_chat_id(&self.new_teacher_phone) {
                Ok((_, jid)) => {
                    ui.label(
                        RichText::new(format!("Chat ID WAHA valid: {jid}"))
                            .size(11.0)
                            .color(p.ready_fg),
                    );
                }
                Err(err) => {
                    ui.label(RichText::new(err).size(11.0).color(p.err_fg));
                }
            }
        } else if let Some(err) = &self.new_teacher_error {
            ui.label(RichText::new(err).size(11.0).color(p.err_fg));
        }

        ui.add_space(6.0);
        if self.config.teachers.is_empty() {
            egui::Frame::new()
                .fill(p.subtle)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Belum ada kontak Guru tersimpan. Tambahkan kontak Guru di atas.",
                        )
                        .size(12.0)
                        .color(p.muted),
                    );
                });
        } else {
            let mut remove_teacher_idx = None;
            egui::Frame::new()
                .fill(p.subtle)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    egui::Grid::new("teachers_list_grid")
                        .num_columns(4)
                        .spacing([14.0, 5.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Nama Guru")
                                    .strong()
                                    .size(11.5)
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new("No. WA / Chat ID")
                                    .strong()
                                    .size(11.5)
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new("Kata Kunci Siswa/Kelas")
                                    .strong()
                                    .size(11.5)
                                    .color(p.muted),
                            );
                            ui.label(RichText::new("Aksi").strong().size(11.5).color(p.muted));
                            ui.end_row();

                            for (idx, teacher) in self.config.teachers.iter().enumerate() {
                                ui.label(RichText::new(&teacher.name).size(12.0).color(p.ink));
                                let normalized_hint = normalize_wa_chat_id(&teacher.phone)
                                    .map(|(_, jid)| jid)
                                    .unwrap_or_else(|_| teacher.phone.clone());
                                ui.label(
                                    RichText::new(&teacher.phone)
                                        .monospace()
                                        .size(11.5)
                                        .color(p.ink),
                                )
                                .on_hover_text(normalized_hint);
                                let kw_disp = if teacher.student_keywords.trim().is_empty() {
                                    "-"
                                } else {
                                    teacher.student_keywords.as_str()
                                };
                                ui.label(RichText::new(kw_disp).size(11.5).color(p.muted));
                                if ui.small_button("Hapus").clicked() {
                                    remove_teacher_idx = Some(idx);
                                }
                                ui.end_row();
                            }
                        });
                });
            if let Some(i) = remove_teacher_idx {
                self.config.teachers.remove(i);
                *should_save = true;
            }
        }

        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new("Template Pesan WAHA").strong().color(p.ink))
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(
                            "Variabel: {guru}, {student}, {date}, {amount}, {vendor}, {invoice}, {category}, {filename}",
                        )
                        .size(11.0)
                        .color(p.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Reset Default").clicked() {
                            self.config.waha.caption_template =
                                DEFAULT_WAHA_CAPTION_TEMPLATE.to_string();
                            *should_save = true;
                        }
                    });
                });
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

    fn render_waha_send_modal(&mut self, ctx: &egui::Context, p: Palette) {
        let mut open = self.waha_modal.open;
        let mut close_clicked = false;
        let mut open_waha_settings = false;
        let mut trigger_send = false;
        let mut save_manual_teacher_for_entry: Option<(usize, TeacherContact)> = None;

        let waha_configured = !self.config.waha.base_url.trim().is_empty();
        let teachers_snapshot = self.config.teachers.clone();
        let caption_tpl = self.config.waha.caption_template.clone();
        let screen_center = ctx.screen_rect().center();
        let entries_max_h = (ctx.screen_rect().height() * 0.27).clamp(125.0, 200.0);

        egui::Window::new("Kirim Resit Yuran ke Guru via WAHA")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen_center)
            .default_width(650.0)
            .show(ctx, |ui| {
                if !waha_configured {
                    egui::Frame::new()
                        .fill(p.review_bg)
                        .stroke(Stroke::new(1.0_f32, p.review_fg.linear_multiply(0.5)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(
                                        "Server WAHA belum diatur. Atur URL server WAHA dan Daftar Guru terlebih dahulu.",
                                    )
                                    .size(12.5)
                                    .color(p.review_fg),
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Buka Pengaturan WAHA & Guru")
                                                .strong()
                                                .color(p.accent_fg),
                                        )
                                        .fill(p.accent),
                                    )
                                    .clicked()
                                {
                                    open_waha_settings = true;
                                }
                            });
                        });
                    ui.add_space(8.0);
                }

                ui.label(
                    RichText::new("Daftar Resit Siap Dikirim")
                        .strong()
                        .size(13.0)
                        .color(p.ink),
                );
                ui.add_space(4.0);

                let sending = self.waha_modal.sending_in_progress;
                if self.waha_modal.active_entry_idx >= self.waha_modal.entries.len()
                    && !self.waha_modal.entries.is_empty()
                {
                    self.waha_modal.active_entry_idx = 0;
                }

                egui::ScrollArea::vertical()
                    .id_salt("waha_entries_scroll")
                    .max_height(entries_max_h)
                    .show(ui, |ui| {
                        for (idx, entry) in self.waha_modal.entries.iter_mut().enumerate() {
                            let is_active = self.waha_modal.active_entry_idx == idx;
                            let card_bg = if is_active { p.subtle } else { p.surface };
                            let card_stroke = if is_active { p.accent } else { p.border };

                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0_f32, card_stroke))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let can_toggle = !sending
                                            && !matches!(entry.send_state, WahaItemSendState::Sent(_));
                                        ui.add_enabled(
                                            can_toggle,
                                            egui::Checkbox::without_text(&mut entry.selected),
                                        );
                                        if ui
                                            .selectable_label(
                                                is_active,
                                                RichText::new(&entry.filename)
                                                    .strong()
                                                    .monospace()
                                                    .size(12.0)
                                                    .color(p.ink),
                                            )
                                            .clicked()
                                        {
                                            self.waha_modal.active_entry_idx = idx;
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| match &entry.send_state {
                                                WahaItemSendState::Pending => {}
                                                WahaItemSendState::Sending => {
                                                    ui.label(
                                                        RichText::new("Mengirim...")
                                                            .size(11.5)
                                                            .color(p.done_fg),
                                                    );
                                                }
                                                WahaItemSendState::Sent(info) => {
                                                    egui::Frame::new()
                                                        .fill(p.ready_bg)
                                                        .corner_radius(CornerRadius::same(8))
                                                        .inner_margin(Margin::symmetric(6, 2))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new("Terkirim")
                                                                    .strong()
                                                                    .size(11.0)
                                                                    .color(p.ready_fg),
                                                            )
                                                            .on_hover_text(info);
                                                        });
                                                }
                                                WahaItemSendState::Failed(err) => {
                                                    egui::Frame::new()
                                                        .fill(p.err_bg)
                                                        .corner_radius(CornerRadius::same(8))
                                                        .inner_margin(Margin::symmetric(6, 2))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new("Gagal")
                                                                    .strong()
                                                                    .size(11.0)
                                                                    .color(p.err_fg),
                                                            )
                                                            .on_hover_text(err);
                                                        });
                                                }
                                            },
                                        );
                                    });

                                    ui.add_space(4.0);
                                    let student_disp = if entry.parsed.student_name.trim().is_empty()
                                    {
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
                                        ui.label(
                                            RichText::new(format!(
                                                "Siswa: {student_disp}  |  Jumlah: {amount_disp}"
                                            ))
                                            .size(11.5)
                                            .color(p.muted),
                                        );
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new("Guru Penerima:")
                                                .size(12.0)
                                                .color(p.muted),
                                        );
                                        let selected_text = match entry.teacher_idx {
                                            Some(t_idx) => teachers_snapshot
                                                .get(t_idx)
                                                .map(|t| format!("{} ({})", t.name, t.phone))
                                                .unwrap_or_else(|| {
                                                    "Input Nomor Manual...".to_string()
                                                }),
                                            None => "Input Nomor Manual...".to_string(),
                                        };

                                        let mut teacher_changed = false;
                                        ui.add_enabled_ui(!sending, |ui| {
                                            egui::ComboBox::from_id_salt(format!(
                                                "waha_teacher_combo_{}",
                                                entry.item_id
                                            ))
                                            .selected_text(selected_text)
                                            .width(280.0)
                                            .show_ui(ui, |ui| {
                                                for (t_idx, teacher) in
                                                    teachers_snapshot.iter().enumerate()
                                                {
                                                    let lbl = format!(
                                                        "{} ({})",
                                                        teacher.name, teacher.phone
                                                    );
                                                    if ui
                                                        .selectable_label(
                                                            entry.teacher_idx == Some(t_idx),
                                                            lbl,
                                                        )
                                                        .clicked()
                                                    {
                                                        entry.teacher_idx = Some(t_idx);
                                                        self.waha_modal.active_entry_idx = idx;
                                                        teacher_changed = true;
                                                    }
                                                }
                                                if ui
                                                    .selectable_label(
                                                        entry.teacher_idx.is_none(),
                                                        "Input Nomor Manual...",
                                                    )
                                                    .clicked()
                                                {
                                                    entry.teacher_idx = None;
                                                    self.waha_modal.active_entry_idx = idx;
                                                    teacher_changed = true;
                                                }
                                            });
                                        });

                                        if teacher_changed && !entry.caption_edited {
                                            let guru_name = match entry.teacher_idx {
                                                Some(t_idx) => teachers_snapshot
                                                    .get(t_idx)
                                                    .map(|t| t.name.as_str())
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
                                    });

                                    if entry.teacher_idx.is_none() {
                                        ui.add_space(4.0);
                                        let phone_valid =
                                            normalize_wa_chat_id(&entry.manual_phone).is_ok();
                                        let can_save_teacher = !sending
                                            && !entry.manual_name.trim().is_empty()
                                            && phone_valid;
                                        ui.horizontal_wrapped(|ui| {
                                            let name_resp = ui.add_enabled(
                                                !sending,
                                                egui::TextEdit::singleline(&mut entry.manual_name)
                                                    .desired_width(155.0)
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
                                                    .desired_width(195.0)
                                                    .hint_text("No. WA / Chat ID (0812... / 6012...)"),
                                            );
                                            if ui
                                                .add_enabled(
                                                    can_save_teacher,
                                                    egui::Button::new("Simpan Guru").small(),
                                                )
                                                .on_hover_text(
                                                    "Simpan nama dan nomor ini ke Daftar Guru",
                                                )
                                                .clicked()
                                            {
                                                save_manual_teacher_for_entry = Some((
                                                    idx,
                                                    TeacherContact {
                                                        name: entry.manual_name.trim().to_string(),
                                                        phone: entry
                                                            .manual_phone
                                                            .trim()
                                                            .to_string(),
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
                                            match normalize_wa_chat_id(&entry.manual_phone) {
                                                Ok((_, jid)) => {
                                                    ui.label(
                                                        RichText::new(format!("Tujuan WAHA: {jid}"))
                                                            .size(11.0)
                                                            .color(p.ready_fg),
                                                    );
                                                }
                                                Err(err) => {
                                                    ui.label(
                                                        RichText::new(err)
                                                            .size(11.0)
                                                            .color(p.err_fg),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                });
                            ui.add_space(6.0);
                        }
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                if let Some(active) = self
                    .waha_modal
                    .entries
                    .get_mut(self.waha_modal.active_entry_idx)
                {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Preview Pesan WhatsApp: {}", active.filename))
                                .strong()
                                .size(12.5)
                                .color(p.ink),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(!sending, egui::Button::new("Reset Pesan").small())
                                .clicked()
                            {
                                let guru_name = match active.teacher_idx {
                                    Some(t_idx) => teachers_snapshot
                                        .get(t_idx)
                                        .map(|t| t.name.as_str())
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
                    ui.add_space(4.0);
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
                        (self.waha_modal.sending_done as f32
                            / self.waha_modal.sending_total as f32)
                            .clamp(0.0, 1.0)
                    };
                    ui.label(
                        RichText::new(&self.waha_modal.sending_label)
                            .size(12.0)
                            .color(p.ink),
                    );
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .fill(p.accent)
                            .desired_height(6.0),
                    );
                } else if let Some((is_ok, msg)) = &self.waha_modal.summary_msg {
                    ui.add_space(8.0);
                    let (fg, bg) = if *is_ok {
                        (p.ready_fg, p.ready_bg)
                    } else {
                        (p.err_fg, p.err_bg)
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).size(12.0).color(fg));
                        });
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                let selected_count = self
                    .waha_modal
                    .entries
                    .iter()
                    .filter(|e| e.selected)
                    .count();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let send_label = format!("Kirim via WAHA ({selected_count} Resit)");
                    let send_btn =
                        egui::Button::new(RichText::new(send_label).strong().color(p.accent_fg))
                            .fill(p.accent)
                            .min_size(Vec2::new(175.0, 30.0));
                    if ui
                        .add_enabled(waha_configured && !sending && selected_count > 0, send_btn)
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
                    if ui
                        .add_enabled(
                            !sending,
                            egui::Button::new(RichText::new(close_label).color(p.ink))
                                .min_size(Vec2::new(100.0, 30.0)),
                        )
                        .clicked()
                    {
                        close_clicked = true;
                    }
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
        if !self.waha_modal.sending_in_progress {
            self.waha_modal.open = open && !close_clicked;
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
        if self.watch_enabled
            || self.scan_progress.is_some()
            || self.waha_modal.sending_in_progress
            || matches!(self.waha_test_state, WahaTestState::Testing)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

fn paint_brand_icon(painter: &egui::Painter, rect: egui::Rect, p: Palette) {
    let radius = (rect.width() * 0.22).round() as u8;
    painter.rect_filled(rect, CornerRadius::same(radius), p.accent);

    let inner = rect.shrink(rect.width() * 0.22);
    painter.rect_filled(inner, CornerRadius::same(2), p.accent_fg);

    let line_h = (rect.height() * 0.08).max(1.5);
    for (idx, width_ratio) in [(0, 0.55_f32), (1, 0.72_f32), (2, 0.45_f32)] {
        let y = inner.top() + inner.height() * (0.26 + idx as f32 * 0.24);
        let x1 = inner.left() + inner.width() * 0.14;
        let x2 = x1 + inner.width() * width_ratio;
        painter.line_segment(
            [egui::pos2(x1, y), egui::pos2(x2, y)],
            Stroke::new(line_h, p.accent),
        );
    }
}

fn shorten_path(path: &Path, max_chars: usize) -> String {
    let s = path.display().to_string();
    let count = s.chars().count();
    if count <= max_chars {
        return s;
    }
    let tail: String = s
        .chars()
        .skip(count.saturating_sub(max_chars - 3))
        .collect();
    format!("...{tail}")
}
