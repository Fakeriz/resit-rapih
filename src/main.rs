#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use resit_rapih::config::AppConfig;
use resit_rapih::platform::generate_app_icon;
use resit_rapih::ui::ResitRapihApp;
use std::io::Write;
use std::path::PathBuf;

// GUI subsystem has no console: log every startup step and panic to %APPDATA%\ResitRapih\startup.log.
fn log_line(msg: &str) {
    let dir = AppConfig::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("startup.log"))
    {
        let _ = writeln!(f, "[{}] {msg}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

fn main() -> eframe::Result<()> {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {info}\n{}", std::backtrace::Backtrace::force_capture());
        log_line(&msg);
        show_fatal_error(&msg);
    }));
    log_line(&format!(
        "start v{} args={:?}",
        env!("CARGO_PKG_VERSION"),
        std::env::args_os().collect::<Vec<_>>()
    ));
    let startup_paths: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    // wgpu (DX12/Vulkan, incl. WARP software adapter) first: eframe's glow path panics
    // instead of erroring on PCs without a proper OpenGL driver. glow (transparent, for
    // native Frosted Glass) is only the fallback when wgpu returns an error.
    let result = run(startup_paths.clone(), eframe::Renderer::Wgpu).or_else(|e| {
        log_line(&format!("wgpu failed: {e}; retrying glow"));
        run(startup_paths, eframe::Renderer::Glow)
    });
    match &result {
        Ok(()) => log_line("exit ok"),
        Err(e) => {
            log_line(&format!("glow failed: {e}"));
            show_fatal_error(&e.to_string());
        }
    }
    result
}

fn run(startup_paths: Vec<PathBuf>, renderer: eframe::Renderer) -> eframe::Result<()> {
    log_line(&format!("run_native renderer={renderer}"));
    let transparent = renderer == eframe::Renderer::Glow;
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
        renderer,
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
            "{msg}\n\nLog: {}\n\nPastikan driver kartu grafis (DirectX 12/Vulkan/OpenGL 2.0+) sudah terpasang/terbaru.",
            AppConfig::config_dir().join("startup.log").display()
        ))
        .show();
}

#[cfg(not(windows))]
fn show_fatal_error(msg: &str) {
    eprintln!("ResitRapih gagal dibuka: {msg}");
}
