use crate::config::AppConfig;
use crate::watcher::is_supported_receipt_file;
use chrono::Local;
use eframe::egui;
use image::RgbaImage;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
fn silent_command(program: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(windows)]
pub fn pick_folder(initial: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title("Pilih Folder Struk & Tagihan");
    if let Some(dir) = initial.filter(|d| d.exists()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder()
}

#[cfg(not(windows))]
pub fn pick_folder(_initial: Option<&Path>) -> Option<PathBuf> {
    let output = Command::new("zenity")
        .args(["--file-selection", "--directory", "--title=Pilih Folder"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(windows)]
pub fn pick_files(initial: Option<&Path>) -> Vec<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Pilih File Struk / Tagihan")
        .add_filter(
            "Struk & Tagihan (PDF, JPG, PNG)",
            &["pdf", "jpg", "jpeg", "png"],
        );
    if let Some(dir) = initial.filter(|d| d.exists()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_files().unwrap_or_default()
}

#[cfg(not(windows))]
pub fn pick_files(_initial: Option<&Path>) -> Vec<PathBuf> {
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--multiple",
            "--separator=\n",
            "--file-filter=PDF & Gambar | *.pdf *.jpg *.jpeg *.png",
        ])
        .output()
        .ok();
    let Some(out) = output else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

#[cfg(windows)]
pub fn pick_save_rekap_file(initial: Option<&Path>, default_name: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Simpan Rekap Excel / CSV")
        .set_file_name(default_name)
        .add_filter("Excel Workbook (*.xlsx)", &["xlsx"])
        .add_filter("CSV UTF-8 (*.csv)", &["csv"]);
    if let Some(dir) = initial.filter(|d| d.exists()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.save_file()
}

#[cfg(not(windows))]
pub fn pick_save_rekap_file(initial: Option<&Path>, default_name: &str) -> Option<PathBuf> {
    let suggested = match initial.filter(|d| d.exists()) {
        Some(dir) => dir.join(default_name),
        None => PathBuf::from(default_name),
    };
    let filename_arg = format!("--filename={}", suggested.display());
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
            "--title=Simpan Rekap Excel / CSV",
            &filename_arg,
            "--file-filter=Excel & CSV | *.xlsx *.csv",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

pub fn reveal_in_file_manager(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let arg = format!("/select,{}", path.display());
        Command::new("explorer")
            .arg(arg)
            .spawn()
            .map_err(|e| format!("Gagal membuka Windows Explorer: {e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let dir = path.parent().unwrap_or(path);
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Gagal membuka folder: {e}"))?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub enum ClipboardPayload {
    Files(Vec<PathBuf>),
    ImageRgba {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    Empty,
}

fn parse_clipboard_text_paths(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim().trim_matches('"').trim_matches('\'').trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = trimmed.strip_prefix("file://").unwrap_or(trimmed);
        let p = PathBuf::from(cleaned);
        if p.is_dir() || (p.is_file() && is_supported_receipt_file(&p)) {
            paths.push(p);
        }
    }
    paths
}

#[cfg(windows)]
pub fn read_clipboard_payload() -> Result<ClipboardPayload, String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Gagal membuka clipboard Windows: {e}"))?;

    if let Ok(text) = clipboard.get_text() {
        let paths = parse_clipboard_text_paths(&text);
        if !paths.is_empty() {
            return Ok(ClipboardPayload::Files(paths));
        }
    }

    if let Ok(img) = clipboard.get_image() {
        if img.width > 0 && img.height > 0 && !img.bytes.is_empty() {
            return Ok(ClipboardPayload::ImageRgba {
                width: img.width,
                height: img.height,
                rgba: img.bytes.into_owned(),
            });
        }
    }

    Ok(ClipboardPayload::Empty)
}

#[cfg(not(windows))]
pub fn read_clipboard_payload() -> Result<ClipboardPayload, String> {
    // 1. Try reading PNG image bytes from Wayland or X11 clipboard utilities
    let img_cmds: &[(&str, &[&str])] = &[
        ("wl-paste", &["--type", "image/png"]),
        (
            "xclip",
            &["-selection", "clipboard", "-t", "image/png", "-o"],
        ),
    ];
    for &(prog, args) in img_cmds {
        if let Ok(out) = Command::new(prog).args(args).output() {
            if out.status.success() && !out.stdout.is_empty() {
                if let Ok(dyn_img) = image::load_from_memory(&out.stdout) {
                    let rgba = dyn_img.to_rgba8();
                    return Ok(ClipboardPayload::ImageRgba {
                        width: rgba.width() as usize,
                        height: rgba.height() as usize,
                        rgba: rgba.into_raw(),
                    });
                }
            }
        }
    }

    // 2. Fallback to text file paths from clipboard
    let txt_cmds: &[(&str, &[&str])] = &[
        ("wl-paste", &["--no-newline"]),
        ("xclip", &["-selection", "clipboard", "-o"]),
    ];
    for &(prog, args) in txt_cmds {
        if let Ok(out) = Command::new(prog).args(args).output() {
            if out.status.success() && !out.stdout.is_empty() {
                let text = String::from_utf8_lossy(&out.stdout);
                let paths = parse_clipboard_text_paths(&text);
                if !paths.is_empty() {
                    return Ok(ClipboardPayload::Files(paths));
                }
            }
        }
    }

    Ok(ClipboardPayload::Empty)
}

pub fn save_clipboard_image_to_inbox(
    width: usize,
    height: usize,
    rgba: Vec<u8>,
    target_folder: Option<&Path>,
) -> Result<PathBuf, String> {
    let dir = target_folder
        .filter(|d| d.is_dir())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| AppConfig::config_dir().join("inbox"));
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Gagal membuat folder penyimpanan clipboard: {e}"))?;

    let w = u32::try_from(width).map_err(|_| "Lebar gambar clipboard tidak valid.".to_string())?;
    let h =
        u32::try_from(height).map_err(|_| "Tinggi gambar clipboard tidak valid.".to_string())?;
    let img = RgbaImage::from_raw(w, h, rgba)
        .ok_or_else(|| "Data piksel gambar clipboard tidak sesuai ukuran.".to_string())?;

    let stamp = Local::now().format("%Y%m%d_%H%M%S").to_string();
    let mut dest = dir.join(format!("Tempel_{stamp}.png"));
    let mut counter = 2u32;
    while dest.exists() {
        dest = dir.join(format!("Tempel_{stamp}_{counter}.png"));
        counter += 1;
    }

    img.save(&dest)
        .map_err(|e| format!("Gagal menyimpan gambar clipboard ke PNG: {e}"))?;
    Ok(dest)
}

#[cfg(windows)]
const EXPLORER_SHELL_KEYS: &[(&str, &str)] = &[
    (r"HKCU\Software\Classes\Directory\shell\ResitRapih", "%1"),
    (
        r"HKCU\Software\Classes\Directory\Background\shell\ResitRapih",
        "%V",
    ),
    (
        r"HKCU\Software\Classes\SystemFileAssociations\.pdf\shell\ResitRapih",
        "%1",
    ),
    (
        r"HKCU\Software\Classes\SystemFileAssociations\.jpg\shell\ResitRapih",
        "%1",
    ),
    (
        r"HKCU\Software\Classes\SystemFileAssociations\.jpeg\shell\ResitRapih",
        "%1",
    ),
    (
        r"HKCU\Software\Classes\SystemFileAssociations\.png\shell\ResitRapih",
        "%1",
    ),
];

pub fn is_explorer_menu_registered() -> bool {
    #[cfg(windows)]
    {
        silent_command("reg")
            .args(["query", r"HKCU\Software\Classes\Directory\shell\ResitRapih"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[cfg(not(windows))]
    {
        false
    }
}

pub fn register_explorer_menu() -> Result<String, String> {
    #[cfg(windows)]
    {
        let exe_path = std::env::current_exe()
            .map_err(|e| format!("Gagal membaca lokasi ResitRapih.exe: {e}"))?;
        let exe_str = exe_path.to_string_lossy().to_string();

        for &(base_key, target_arg) in EXPLORER_SHELL_KEYS {
            let add_label = silent_command("reg")
                .args([
                    "add",
                    base_key,
                    "/ve",
                    "/t",
                    "REG_SZ",
                    "/d",
                    "Rapikan Struk dgn ResitRapih",
                    "/f",
                ])
                .output()
                .map_err(|e| format!("Gagal menjalankan reg.exe: {e}"))?;
            if !add_label.status.success() {
                return Err(format!(
                    "Gagal mendaftarkan menu klik kanan: {}",
                    String::from_utf8_lossy(&add_label.stderr).trim()
                ));
            }

            let _ = silent_command("reg")
                .args([
                    "add", base_key, "/v", "Icon", "/t", "REG_SZ", "/d", &exe_str, "/f",
                ])
                .output();

            let cmd_key = format!(r"{base_key}\command");
            let cmd_val = format!("\"{exe_str}\" \"{target_arg}\"");
            let add_cmd = silent_command("reg")
                .args(["add", &cmd_key, "/ve", "/t", "REG_SZ", "/d", &cmd_val, "/f"])
                .output()
                .map_err(|e| format!("Gagal mendaftarkan perintah Explorer: {e}"))?;
            if !add_cmd.status.success() {
                return Err(format!(
                    "Gagal mendaftarkan perintah klik kanan: {}",
                    String::from_utf8_lossy(&add_cmd.stderr).trim()
                ));
            }
        }

        Ok("Menu klik kanan 'Rapikan Struk dgn ResitRapih' berhasil dipasang di Windows Explorer (tanpa perlu Admin).".to_string())
    }

    #[cfg(not(windows))]
    {
        Err(
            "Integrasi menu klik kanan Windows Explorer hanya aktif saat dijalankan di Windows."
                .to_string(),
        )
    }
}

pub fn unregister_explorer_menu() -> Result<String, String> {
    #[cfg(windows)]
    {
        for &(base_key, _) in EXPLORER_SHELL_KEYS {
            let _ = silent_command("reg")
                .args(["delete", base_key, "/f"])
                .output();
        }
        Ok("Menu klik kanan ResitRapih berhasil dihapus dari Windows Explorer.".to_string())
    }

    #[cfg(not(windows))]
    {
        Err(
            "Integrasi menu klik kanan Windows Explorer hanya aktif saat dijalankan di Windows."
                .to_string(),
        )
    }
}

/// Generates a crisp 64x64 procedural Warm Paper & Forest Jade receipt emblem icon.
pub fn generate_app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let set_px = |buf: &mut [u8], x: u32, y: u32, color: [u8; 4]| {
        if x < size && y < size {
            let i = ((y * size + x) * 4) as usize;
            buf[i..i + 4].copy_from_slice(&color);
        }
    };

    let bg = [0x16, 0x65, 0x34, 0xFF]; // Forest Jade
    let paper = [0xF6, 0xF4, 0xEF, 0xFF]; // Warm Paper
    let ink = [0x1C, 0x1B, 0x18, 0xFF]; // Ink
    let accent = [0x22, 0xC5, 0x5E, 0xFF]; // Emerald check accent

    // Rounded square background (radius 13)
    let r = 13.0_f32;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let cx = fx.clamp(r, size as f32 - r);
            let cy = fy.clamp(r, size as f32 - r);
            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if dist <= r {
                set_px(&mut rgba, x, y, bg);
            }
        }
    }

    // Crisp receipt sheet in center (x: 16..48, y: 11..53 with serrated zig-zag bottom)
    for y in 11..53 {
        for x in 16..48 {
            let in_zigzag = if y >= 48 {
                let phase = ((x - 16) % 8) as i32;
                let peak = if phase < 4 { phase } else { 7 - phase };
                (y as i32) <= 48 + peak
            } else {
                true
            };
            if in_zigzag {
                set_px(&mut rgba, x, y, paper);
            }
        }
    }

    // Ledger text lines on the receipt
    for &(y_start, x_end, color) in &[
        (19u32, 36u32, ink),
        (26u32, 43u32, ink),
        (33u32, 40u32, ink),
        (41u32, 43u32, accent),
    ] {
        for y in y_start..y_start + 3 {
            for x in 21..x_end {
                set_px(&mut rgba, x, y, color);
            }
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}
