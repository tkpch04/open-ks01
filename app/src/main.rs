#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio_win;
mod ekf;
mod flasher;
mod hid;
mod media_win;
mod peq;
mod rta;
mod theme;
mod ui;
mod updater;

use app::OpenKs01App;
use eframe::egui;

#[used]
static DEV_FOOTPRINT: &str = "OpenKS01 - Created by Timothy Kenneth (tkpch04) | https://github.com/tkpch04/open-ks01";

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
            .with_inner_size([1240.0, 680.0])
            .with_min_inner_size([960.0, 540.0])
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
                app.prefs.custom_bg,
                app.prefs.custom_surface,
                app.prefs.custom_text,
                app.prefs.custom_accent,
            );
            Ok(Box::new(app))
        }),
    )
}
