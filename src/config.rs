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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Light => "Kertas Struk (Terang)",
            ThemeMode::Dark => "Meja Malam (Gelap)",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        }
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

fn default_true() -> bool {
    true
}

fn default_subfolder_template() -> String {
    DEFAULT_SUBFOLDER_TEMPLATE.to_string()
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
    pub theme: ThemeMode,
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
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            template: DEFAULT_TEMPLATE.to_string(),
            organize_into_folders: true,
            subfolder_template: DEFAULT_SUBFOLDER_TEMPLATE.to_string(),
            output_root_folder: None,
            scan_subfolders: false,
            theme: ThemeMode::Light,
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

    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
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
