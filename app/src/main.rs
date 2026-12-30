#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio_win;
mod ekf;
mod flasher;
mod hid;
mod media_win;
mod peq;
mod theme;
mod ui;
mod updater;

use app::OpenKs01App;
use eframe::egui;

fn load_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([820.0, 560.0])
            .with_icon(load_window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "OpenKS01 - DSP, DAC & Firmware Control",
        options,
        Box::new(|cc| {
            let app = OpenKs01App::new();
            theme::apply_theme_cfg(
                &cc.egui_ctx,
                app.prefs.theme_mode,
                app.prefs.theme_accent,
                app.prefs.high_contrast,
            );
            Ok(Box::new(app))
        }),
    )
}
