#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use resit_rapih::platform::generate_app_icon;
use resit_rapih::ui::ResitRapihApp;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let startup_paths: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    // Transparent GL window (Frosted Glass) fails on some GPUs/drivers/VMs/RDP; retry opaque.
    let result = run(startup_paths.clone(), true).or_else(|_| run(startup_paths, false));
    if let Err(e) = &result {
        show_fatal_error(&e.to_string());
    }
    result
}

fn run(startup_paths: Vec<PathBuf>, transparent: bool) -> eframe::Result<()> {
    let icon = generate_app_icon();
    let viewport = egui::ViewportBuilder::default()
        .with_title("ResitRapih - Pengatur Nama Struk & Tagihan")
        .with_inner_size([1240.0, 760.0])
        .with_min_inner_size([960.0, 600.0])
        .with_drag_and_drop(true)
        .with_transparent(transparent)
        .with_icon(icon);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ResitRapih",
        options,
        Box::new(move |cc| Ok(Box::new(ResitRapihApp::new_with_paths(cc, startup_paths)))),
    )
}

// GUI subsystem has no console, so a startup failure would otherwise exit silently.
#[cfg(windows)]
fn show_fatal_error(msg: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("ResitRapih gagal dibuka")
        .set_description(format!(
            "{msg}\n\nPastikan driver kartu grafis (OpenGL 2.0+) sudah terpasang/terbaru."
        ))
        .show();
}

#[cfg(not(windows))]
fn show_fatal_error(msg: &str) {
    eprintln!("ResitRapih gagal dibuka: {msg}");
}
