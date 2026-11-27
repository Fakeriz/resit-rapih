use eframe::egui;
use std::path::{Path, PathBuf};
use std::process::Command;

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
