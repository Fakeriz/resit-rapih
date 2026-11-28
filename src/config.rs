use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_TEMPLATE: &str = "{date}_{vendor}_{amount}";
pub const DEFAULT_SUBFOLDER_TEMPLATE: &str = "{category}/{year}-{month}";
pub const DEFAULT_GEMINI_ENDPOINT: &str = "https://generativelanguage.googleapis.com";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
pub const DEFAULT_OPENAI_ENDPOINT: &str = "https://api.openai.com/v1/chat/completions";
pub const DEFAULT_OPENAI_MODEL: &str = "gpt-4o-mini";
pub const DEFAULT_WAHA_SESSION: &str = "default";
pub const DEFAULT_WAHA_CAPTION_TEMPLATE: &str = "Assalamualaikum {guru},\nBerikut konfirmasi resit yuran siswa:\nNama Siswa: {student}\nTanggal: {date}\nJumlah: {amount}\nNo. Resit: {invoice}\nFile: {filename}\nTerima kasih.";
pub const DEFAULT_MALI_BASE_URL: &str = "https://mali.makeapp.biz.id";
pub const DEFAULT_GLASS_OPACITY_PCT: u8 = 82;
pub const MIN_GLASS_OPACITY_PCT: u8 = 72;
pub const MAX_GLASS_OPACITY_PCT: u8 = 94;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    LightBlur,
    DarkBlur,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Light => "Kertas Struk (Terang)",
            ThemeMode::Dark => "Meja Malam (Gelap)",
            ThemeMode::LightBlur => "Kaca Es (Terang Blur)",
            ThemeMode::DarkBlur => "Kaca Malam (Gelap Blur)",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::DarkBlur)
    }

    pub fn is_blur(self) -> bool {
        matches!(self, Self::LightBlur | Self::DarkBlur)
    }

    pub fn with_dark(self, dark: bool) -> Self {
        match (dark, self.is_blur()) {
            (false, false) => Self::Light,
            (true, false) => Self::Dark,
            (false, true) => Self::LightBlur,
            (true, true) => Self::DarkBlur,
        }
    }

    pub fn with_blur(self, blur: bool) -> Self {
        match (self.is_dark(), blur) {
            (false, false) => Self::Light,
            (true, false) => Self::Dark,
            (false, true) => Self::LightBlur,
            (true, true) => Self::DarkBlur,
        }
    }

    pub fn toggle(self) -> Self {
        self.with_dark(!self.is_dark())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OcrMode {
    #[default]
    OfflineOnly,
    HybridAiFallback,
    AiVisionAlways,
}

impl OcrMode {
    pub fn label(self) -> &'static str {
        match self {
            OcrMode::OfflineOnly => "Offline Saja (Bawaan Windows / PDF)",
            OcrMode::HybridAiFallback => "Hibrida (Offline dulu, AI jika belum lengkap)",
            OcrMode::AiVisionAlways => "Selalu AI Vision (Gemini / OpenAI)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AiProvider {
    #[default]
    Gemini,
    OpenAiCompatible,
}

impl AiProvider {
    pub fn label(self) -> &'static str {
        match self {
            AiProvider::Gemini => "Google Gemini",
            AiProvider::OpenAiCompatible => "OpenAI Compatible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AntiBanPreset {
    #[default]
    StandardSafe,
    StrictWarmup,
    Custom,
}

impl AntiBanPreset {
    pub fn label(self) -> &'static str {
        match self {
            AntiBanPreset::StandardSafe => "Standar Aman (Rekomendasi)",
            AntiBanPreset::StrictWarmup => "Ekstra Ketat (Nomor WA Baru)",
            AntiBanPreset::Custom => "Kustom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WahaAntiBanConfig {
    pub preset: AntiBanPreset,
    pub verify_contact_exists: bool,
    pub send_seen_and_typing: bool,
    pub randomize_delays: bool,
    pub enforce_rate_limits: bool,
    pub vary_greeting_closing: bool,
    pub sanitize_urls_anti_spam: bool,
    pub prevent_duplicate_send: bool,
    pub circuit_breaker_enabled: bool,
    pub max_per_minute: u32,
    pub max_per_hour: u32,
    pub max_per_day: u32,
    pub same_chat_min_secs: u64,
    pub same_chat_max_secs: u64,
    pub diff_chat_min_secs: u64,
    pub diff_chat_max_secs: u64,
}

impl Default for WahaAntiBanConfig {
    fn default() -> Self {
        Self {
            preset: AntiBanPreset::StandardSafe,
            verify_contact_exists: true,
            send_seen_and_typing: true,
            randomize_delays: true,
            enforce_rate_limits: true,
            vary_greeting_closing: true,
            sanitize_urls_anti_spam: true,
            prevent_duplicate_send: true,
            circuit_breaker_enabled: true,
            max_per_minute: 6,
            max_per_hour: 35,
            max_per_day: 150,
            same_chat_min_secs: 4,
            same_chat_max_secs: 8,
            diff_chat_min_secs: 12,
            diff_chat_max_secs: 24,
        }
    }
}

impl WahaAntiBanConfig {
    pub fn apply_preset(&mut self, preset: AntiBanPreset) {
        self.preset = preset;
        match preset {
            AntiBanPreset::StandardSafe => {
                self.max_per_minute = 6;
                self.max_per_hour = 35;
                self.max_per_day = 150;
                self.same_chat_min_secs = 4;
                self.same_chat_max_secs = 8;
                self.diff_chat_min_secs = 12;
                self.diff_chat_max_secs = 24;
            }
            AntiBanPreset::StrictWarmup => {
                self.max_per_minute = 3;
                self.max_per_hour = 18;
                self.max_per_day = 70;
                self.same_chat_min_secs = 6;
                self.same_chat_max_secs = 12;
                self.diff_chat_min_secs = 20;
                self.diff_chat_max_secs = 38;
            }
            AntiBanPreset::Custom => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WahaConfig {
    pub base_url: String,
    pub api_key: String,
    pub session: String,
    pub send_all_as_document: bool,
    pub humanize_typing: bool,
    pub auto_prompt_after_rename: bool,
    pub caption_template: String,
    #[serde(default)]
    pub anti_ban: WahaAntiBanConfig,
}

impl Default for WahaConfig {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            api_key: String::new(),
            session: DEFAULT_WAHA_SESSION.to_string(),
            send_all_as_document: false,
            humanize_typing: true,
            auto_prompt_after_rename: true,
            caption_template: DEFAULT_WAHA_CAPTION_TEMPLATE.to_string(),
            anti_ban: WahaAntiBanConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TeacherContact {
    pub name: String,
    pub phone: String,
    pub student_keywords: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuardianMapping {
    pub sender_keyword: String,
    pub student_name: String,
    pub class_or_note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MaliPostMode {
    #[default]
    CreateFis,
    DraftOnly,
}

impl MaliPostMode {
    pub fn label(self) -> &'static str {
        match self {
            MaliPostMode::CreateFis => "Buat Fiş Otomatis (Yuran Murid Teridentifikasi)",
            MaliPostMode::DraftOnly => "Simpan sebagai Draft Fiş Saja",
        }
    }

    pub fn api_value(self) -> &'static str {
        match self {
            MaliPostMode::CreateFis => "fis",
            MaliPostMode::DraftOnly => "draft",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MaliWaMode {
    #[default]
    ViaMaliServer,
    ViaLocalWaha,
    Disabled,
}

impl MaliWaMode {
    pub fn label(self) -> &'static str {
        match self {
            MaliWaMode::ViaMaliServer => "Teruskan via Antrean Anti-Ban Server Mali (Rekomendasi)",
            MaliWaMode::ViaLocalWaha => "Kirim via WAHA Lokal Desktop",
            MaliWaMode::Disabled => "Jangan Kirim WA Otomatis saat Push ke Mali",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliStudentCache {
    pub id: i64,
    pub name: String,
    pub guardian: String,
    pub teacher_id: Option<i64>,
    pub monthly_fee_sen: i64,
    pub egitim_fee_sen: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliCashAccount {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaliConfig {
    pub enabled: bool,
    pub base_url: String,
    pub api_token: String,
    pub auto_push_after_rename: bool,
    pub push_bills_as_draft: bool,
    pub post_mode: MaliPostMode,
    pub wa_mode: MaliWaMode,
    pub default_cash_code: String,
    pub backup_gdrive: bool,
    pub last_sync_summary: String,
    pub cached_students: Vec<MaliStudentCache>,
    pub cached_cash_accounts: Vec<MaliCashAccount>,
}

impl Default for MaliConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: DEFAULT_MALI_BASE_URL.to_string(),
            api_token: String::new(),
            auto_push_after_rename: true,
            push_bills_as_draft: true,
            post_mode: MaliPostMode::CreateFis,
            wa_mode: MaliWaMode::ViaMaliServer,
            default_cash_code: String::new(),
            backup_gdrive: true,
            last_sync_summary: String::new(),
            cached_students: Vec::new(),
            cached_cash_accounts: Vec::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_subfolder_template() -> String {
    DEFAULT_SUBFOLDER_TEMPLATE.to_string()
}

fn default_glass_opacity_pct() -> u8 {
    DEFAULT_GLASS_OPACITY_PCT
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub template: String,
    #[serde(default = "default_true")]
    pub organize_into_folders: bool,
    #[serde(default = "default_subfolder_template")]
    pub subfolder_template: String,
    #[serde(default)]
    pub output_root_folder: Option<PathBuf>,
    #[serde(default)]
    pub scan_subfolders: bool,
    #[serde(default = "default_true")]
    pub auto_export_recap: bool,
    pub theme: ThemeMode,
    #[serde(default = "default_glass_opacity_pct")]
    pub glass_opacity_pct: u8,
    pub reduced_motion: bool,
    pub ocr_mode: OcrMode,
    pub ai_provider: AiProvider,
    pub ai_endpoint: String,
    pub ai_model: String,
    pub ai_api_key: String,
    pub auto_rename_on_watch: bool,
    pub custom_vendor_aliases: Vec<(String, String)>,
    pub last_folder: Option<PathBuf>,
    pub waha: WahaConfig,
    pub teachers: Vec<TeacherContact>,
    #[serde(default)]
    pub guardian_mappings: Vec<GuardianMapping>,
    #[serde(default)]
    pub mali: MaliConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            template: DEFAULT_TEMPLATE.to_string(),
            organize_into_folders: true,
            subfolder_template: DEFAULT_SUBFOLDER_TEMPLATE.to_string(),
            output_root_folder: None,
            scan_subfolders: false,
            auto_export_recap: true,
            theme: ThemeMode::Light,
            glass_opacity_pct: DEFAULT_GLASS_OPACITY_PCT,
            reduced_motion: false,
            ocr_mode: OcrMode::OfflineOnly,
            ai_provider: AiProvider::Gemini,
            ai_endpoint: DEFAULT_GEMINI_ENDPOINT.to_string(),
            ai_model: DEFAULT_GEMINI_MODEL.to_string(),
            ai_api_key: String::new(),
            auto_rename_on_watch: false,
            custom_vendor_aliases: Vec::new(),
            last_folder: None,
            waha: WahaConfig::default(),
            teachers: Vec::new(),
            guardian_mappings: Vec::new(),
            mali: MaliConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        if cfg!(windows) {
            base.join("ResitRapih")
        } else {
            base.join("resit-rapih")
        }
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn undo_history_path() -> PathBuf {
        Self::config_dir().join("undo_history.json")
    }

    pub fn waha_ledger_path() -> PathBuf {
        Self::config_dir().join("waha_ledger.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn clamped_glass_opacity_pct(&self) -> u8 {
        self.glass_opacity_pct
            .clamp(MIN_GLASS_OPACITY_PCT, MAX_GLASS_OPACITY_PCT)
    }

    pub fn load_from(path: &Path) -> Self {
        let mut cfg: Self = match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        cfg.glass_opacity_pct = cfg.clamped_glass_opacity_pct();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder konfigurasi: {e}"))?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Gagal serialisasi konfigurasi: {e}"))?;
        fs::write(path, body).map_err(|e| format!("Gagal menyimpan konfigurasi: {e}"))
    }

    pub fn apply_provider_defaults(&mut self, provider: AiProvider) {
        if self.ai_provider == provider {
            return;
        }
        self.ai_provider = provider;
        match provider {
            AiProvider::Gemini => {
                if self.ai_endpoint.trim().is_empty() || self.ai_endpoint == DEFAULT_OPENAI_ENDPOINT
                {
                    self.ai_endpoint = DEFAULT_GEMINI_ENDPOINT.to_string();
                }
                if self.ai_model.trim().is_empty() || self.ai_model == DEFAULT_OPENAI_MODEL {
                    self.ai_model = DEFAULT_GEMINI_MODEL.to_string();
                }
            }
            AiProvider::OpenAiCompatible => {
                if self.ai_endpoint.trim().is_empty() || self.ai_endpoint == DEFAULT_GEMINI_ENDPOINT
                {
                    self.ai_endpoint = DEFAULT_OPENAI_ENDPOINT.to_string();
                }
                if self.ai_model.trim().is_empty() || self.ai_model == DEFAULT_GEMINI_MODEL {
                    self.ai_model = DEFAULT_OPENAI_MODEL.to_string();
                }
            }
        }
    }
}
