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

    let icon = generate_app_icon();
    let viewport = egui::ViewportBuilder::default()
        .with_title("ResitRapih - Pengatur Nama Struk & Tagihan")
        .with_inner_size([1240.0, 760.0])
        .with_min_inner_size([960.0, 600.0])
        .with_drag_and_drop(true)
        .with_transparent(true)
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
