#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio_win;
mod backup;
mod ekf;
mod flasher;
mod hid;
mod media_win;
mod oled_art;
mod peq;
mod rta;
mod theme;
mod tray_win;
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
    if !tray_win::ensure_single_instance() {
        return Ok(());
    }
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size([1240.0, 680.0])
        .with_min_inner_size([960.0, 540.0])
        .with_visible(!start_minimized)
        .with_icon(load_window_icon());
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
        let mut wa = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut wa as *mut RECT as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        if ok.is_ok() {
            let ww = (wa.right - wa.left) as f32;
            let wh = (wa.bottom - wa.top) as f32;
            let win_w = 1240.0_f32.min((ww - 24.0).max(960.0));
            let win_h = 680.0_f32.min((wh - 40.0).max(540.0));
            let pos_x = wa.left as f32 + ((ww - win_w) * 0.5).max(0.0);
            let pos_y = wa.top as f32 + ((wh - win_h) * 0.5).max(0.0);
            vb = vb.with_inner_size([win_w, win_h]).with_position([pos_x, pos_y]);
        }
    }
    let options = eframe::NativeOptions {
        viewport: vb,
        ..Default::default()
    };
    eframe::run_native(
        "OpenKS01 - DSP, DAC & Firmware Control",
        options,
        Box::new(move |cc| {
            let mut app = OpenKs01App::new();
            app.prefs.start_with_windows = tray_win::is_start_with_windows();
            app.hidden_to_tray = start_minimized;
            let ctx_wake = cc.egui_ctx.clone();
            tray_win::spawn_tray(
                std::sync::Arc::clone(&app.tray_action),
                std::sync::Arc::new(move || ctx_wake.request_repaint()),
            );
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
