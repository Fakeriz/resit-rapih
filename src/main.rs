#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use resit_rapih::platform::generate_app_icon;
use resit_rapih::ui::ResitRapihApp;

fn main() -> eframe::Result<()> {
    let icon = generate_app_icon();
    let viewport = egui::ViewportBuilder::default()
        .with_title("ResitRapih - Pengatur Nama Struk & Tagihan")
        .with_inner_size([1140.0, 720.0])
        .with_min_inner_size([920.0, 600.0])
        .with_drag_and_drop(true)
        .with_icon(icon);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ResitRapih",
        options,
        Box::new(|cc| Ok(Box::new(ResitRapihApp::new(cc)))),
    )
}
