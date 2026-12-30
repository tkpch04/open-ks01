use crate::app::{OpenKs01App, Tab};
use crate::flasher;
use crate::theme::{danger_col, ok_col};
use crate::updater::{self, APP_VERSION};
use eframe::egui::{self, Rounding, Stroke};

pub fn show(app: &mut OpenKs01App, ctx: &egui::Context) {
    show_welcome_modal(app, ctx);
    show_keybinds_modal(app, ctx);
    show_update_modal(app, ctx);
}

fn show_keybinds_modal(app: &mut OpenKs01App, ctx: &egui::Context) {
    if !app.show_keybinds_modal {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.show_keybinds_modal = false;
        return;
    }
    let mut open = true;
    egui::Window::new("Keyboard & Navigation Guide")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(520.0)
        .max_width(520.0)
        .frame(
            egui::Frame::none()
                .fill(crate::theme::surface())
                .stroke(Stroke::new(1.0_f32, crate::theme::hairline()))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::same(16.0)),
        )
        .show(ctx, |ui| {
            let sections: &[(&str, &[(&str, &str)])] = &[
                (
                    "PEQ Knobs (Spreadsheet Mode)",
                    &[
                        ("Click value", "Type exact number (supports 1.5k, -2.5, 1.41)"),
                        ("Tab / Shift+Tab", "Move Hz -> dB -> Q -> next/prev band"),
                        ("Ctrl+Left / Right", "Jump to previous / next band (same row)"),
                        ("Ctrl+Up / Down", "Move between Hz / dB / Q rows"),
                        ("Up / Down", "Adjust value (hold Shift for fine step)"),
                        ("Enter / Esc", "Save edit / Cancel edit"),
                        ("Drag / Scroll / 2x-click", "Turn knob / nudge / reset to default"),
                    ],
                ),
                (
                    "PEQ Graph",
                    &[
                        ("Drag node", "Move frequency & gain (hold Shift for fine)"),
                        ("Scroll on node", "Adjust Q bandwidth"),
                        ("Double-click node", "Reset band gain to 0.0 dB"),
                    ],
                ),
                (
                    "Sliders & Faders",
                    &[
                        ("Drag / Shift+Drag", "Smooth slide / fine adjustment"),
                        ("Scroll / Shift+Scroll", "1x step per notch / fine nudge"),
                        ("Double-click", "Reset to center / default (not volume)"),
                    ],
                ),
                (
                    "Signal Path & System",
                    &[
                        ("Click station / switch", "Open editor / bypass stage"),
                        ("Esc", "Close active editor or guide"),
                        ("Close (X) / Tray click", "Hide to tray / restore window"),
                        ("Hold + (near USB-C)", "Enter NXP SDP recovery while plugging in"),
                    ],
                ),
            ];
            for (heading, rows) in sections {
                ui.label(egui::RichText::new(*heading).strong().color(crate::theme::accent_on_surface()));
                ui.add_space(3.0);
                egui::Grid::new(("kb_grid", *heading))
                    .num_columns(2)
                    .min_col_width(155.0)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for (key, desc) in *rows {
                            ui.monospace(egui::RichText::new(*key).size(12.0).color(crate::theme::text_on_surface()));
                            ui.label(egui::RichText::new(*desc).size(12.0).color(crate::theme::dim_on_surface()));
                            ui.end_row();
                        }
                    });
                ui.add_space(10.0);
            }
            ui.separator();
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    app.show_keybinds_modal = false;
                }
            });
        });
    if !open {
        app.show_keybinds_modal = false;
    }
}

fn show_welcome_modal(app: &mut OpenKs01App, ctx: &egui::Context) {
    if !app.show_welcome_modal {
        return;
    }
    let mut open = true;
    egui::Window::new(format!("OpenKS01 v{APP_VERSION} - Quick Guide"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(540.0)
        .max_width(540.0)
        .frame(
            egui::Frame::none()
                .fill(crate::theme::surface())
                .stroke(Stroke::new(1.0_f32, crate::theme::hairline()))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::same(16.0)),
        )
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new("Hardware DSP, ES9038Q2M DAC & Firmware Control for F.Audio KS01")
                    .strong()
                    .color(crate::theme::text_on_surface()),
            );
            ui.add_space(10.0);

            let items = [
                ("Parametric EQ", "Drag nodes for Freq/Gain, double-click to zero, scroll for Q. Choose 3/5/7/10 active bands, or import Squiglink / AutoEQ (.txt) via Import APO or Paste APO."),
                ("DAC & Safety", "Configure ES9038Q2M digital filters, DPLL bandwidth, THD C2/C3, Independent HW vs Synced OS volume, and Active Volume Safety Guard."),
                ("OLED & Buttons", "Switch 6 live OLED display modes, mirror Now Playing track titles, and remap all 8 physical button gestures."),
                ("Firmware Flasher", "Flash open_ks01.ekf directly from Stock KS01 (20B1:0008) or OpenKS01 with zero external tools. Hold the + button (near USB-C) while plugging USB-C anytime for NXP SDP recovery."),
                ("Save to Flash", "Changes apply live in RAM. Click Save Flash in the top bar to persist presets and settings across power cycles."),
            ];
            for (title, body) in items {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(title).strong().color(crate::theme::accent_on_surface()));
                    ui.label(egui::RichText::new("-").color(crate::theme::dim_on_surface()));
                    ui.label(egui::RichText::new(body).color(crate::theme::text_on_surface()));
                });
                ui.add_space(6.0);
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut app.prefs.hide_welcome, "Don't show again").changed() {
                    app.prefs.save();
                }
                ui.separator();
                ui.label(
                    egui::RichText::new("By Timothy Kenneth (tkpch04)")
                        .small()
                        .color(crate::theme::dim_on_surface()),
                )
                .on_hover_text("https://github.com/tkpch04/open-ks01");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_btn = egui::Button::new(egui::RichText::new("Start").strong().color(crate::theme::accent_on_fill_surface()))
                        .fill(crate::theme::accent_fill())
                        .stroke(Stroke::new(1.0_f32, crate::theme::accent()))
                        .rounding(Rounding::same(2.0));
                    if ui.add(close_btn).clicked() {
                        app.prefs.save();
                        app.show_welcome_modal = false;
                    }
                });
            });
        });
    if !open {
        app.prefs.save();
        app.show_welcome_modal = false;
    }
}

fn show_update_modal(app: &mut OpenKs01App, ctx: &egui::Context) {
    if !app.show_update_modal {
        return;
    }
    let Some(rel) = app.available_release.clone() else {
        app.show_update_modal = false;
        return;
    };

    let (busy, status_ok, status_msg, downloaded_ekf) = {
        let s = app.update_state.lock().unwrap();
        (s.busy, s.ok, s.message.clone(), s.downloaded_ekf.clone())
    };
    if busy {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }

    if let Some(ekf_path) = downloaded_ekf {
        if let Ok(mut s) = app.update_state.lock() {
            s.downloaded_ekf = None;
        }
        app.ekf_path = ekf_path;
        app.ekf_check_output.clear();
        app.tab = Tab::UsbAndFirmware;
        app.show_update_modal = false;
        if app.hid.is_connected() {
            app.hid.reboot_bootloader();
            app.hid.disconnect();
            flasher::start_flash_job(app.ekf_path.clone(), std::sync::Arc::clone(&app.flash_state), true);
        } else {
            flasher::start_flash_job(app.ekf_path.clone(), std::sync::Arc::clone(&app.flash_state), false);
        }
        return;
    }

    let app_newer = updater::is_newer_version(&rel.tag, APP_VERSION);
    let remote_fw = rel
        .ekf_url
        .as_deref()
        .and_then(updater::parse_fw_ver_from_ekf_url);
    let fw_connected = app.hid.is_connected() && app.fw_version > 0;
    let fw_newer = fw_connected && remote_fw.map(|rv| rv > app.fw_version).unwrap_or(false);
    let modal_title = match (app_newer, fw_newer) {
        (true, true) => format!("Update Available: App + Firmware ({})", rel.tag),
        (true, false) => format!("App Update Only: {}", rel.tag),
        (false, true) => format!("Firmware Update Only: v{} -> v{}", app.fw_version, remote_fw.unwrap_or(0)),
        (false, false) => format!("Update Available: {}", rel.tag),
    };

    let mut open = true;
    egui::Window::new(modal_title)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(480.0)
        .max_width(480.0)
        .frame(
            egui::Frame::none()
                .fill(crate::theme::surface())
                .stroke(Stroke::new(1.0_f32, crate::theme::accent()))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::same(16.0)),
        )
        .show(ctx, |ui| {
            let app_line = if app_newer {
                format!("Desktop App: v{APP_VERSION} -> {}  (UPDATE NEEDED)", rel.tag)
            } else {
                format!("Desktop App: v{APP_VERSION}  (up to date)")
            };
            let fw_line = match (fw_connected, remote_fw, fw_newer) {
                (true, Some(rv), true) => format!("KS01 Firmware: v{} -> v{}  (UPDATE NEEDED)", app.fw_version, rv),
                (true, Some(rv), false) => format!("KS01 Firmware: v{}  (up to date, latest v{rv})", app.fw_version),
                (true, None, _) => format!("KS01 Firmware: v{}  (no .ekf in release)", app.fw_version),
                (false, Some(rv), _) => format!("KS01 Firmware: not connected  (release has v{rv})"),
                (false, None, _) => "KS01 Firmware: not connected".to_string(),
            };
            ui.label(egui::RichText::new(app_line).strong().color(if app_newer {
                crate::theme::accent_on_surface()
            } else {
                crate::theme::text_on_surface()
            }));
            ui.label(egui::RichText::new(fw_line).strong().color(if fw_newer {
                crate::theme::accent_on_surface()
            } else {
                crate::theme::dim_on_surface()
            }));
            ui.add_space(6.0);
            let sub_line = match (app_newer, fw_newer) {
                (true, true) => "Both the desktop app and KS01 firmware have updates. Update the app first, then flash the firmware.",
                (true, false) => "Only the desktop app needs updating. No firmware flash required.",
                (false, true) => "Only the KS01 firmware needs updating. Your desktop app is already up to date.",
                (false, false) => "Check the release details below.",
            };
            ui.label(egui::RichText::new(sub_line).color(crate::theme::dim_on_surface()));

            if !rel.notes.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("What's New").strong().color(crate::theme::text_on_surface()));
                ui.add_space(2.0);
                egui::Frame::none()
                    .fill(crate::theme::bg())
                    .stroke(Stroke::new(1.0_f32, crate::theme::hairline()))
                    .rounding(Rounding::same(2.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(200.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&rel.notes)
                                            .size(12.0)
                                            .color(crate::theme::text_on_surface()),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            }

            if !status_msg.is_empty() {
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(crate::theme::bg())
                    .stroke(Stroke::new(1.0_f32, crate::theme::hairline()))
                    .rounding(Rounding::same(2.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        let col = if busy {
                            crate::theme::accent_text()
                        } else if status_ok {
                            ok_col()
                        } else {
                            danger_col()
                        };
                        ui.colored_label(col, &status_msg);
                    });
            }

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if app_newer {
                    if let Some(exe_url) = rel.exe_url.clone() {
                        let btn = egui::Button::new(
                            egui::RichText::new(if busy { "Downloading..." } else { "Update & Relaunch App" })
                                .strong()
                                .color(crate::theme::accent_on_fill_surface()),
                        )
                        .fill(crate::theme::accent_fill())
                        .stroke(Stroke::new(1.0_f32, crate::theme::accent()))
                        .rounding(Rounding::same(2.0));
                        if ui.add_enabled(!busy, btn).clicked() {
                            app.start_app_self_update(rel.tag.clone(), exe_url);
                        }
                    }
                }

                if let Some(ekf_url) = rel.ekf_url.clone() {
                    if ui.add_enabled(!busy, egui::Button::new("Download & Flash Firmware")).clicked() {
                        app.start_firmware_download(rel.tag.clone(), ekf_url);
                    }
                }

                if ui.add_enabled(!busy, egui::Button::new("Release Notes")).clicked() {
                    updater::open_url_in_browser(&rel.html_url);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!busy, egui::Button::new("Later")).clicked() {
                        app.show_update_modal = false;
                    }
                });
            });
        });

    if !open && !busy {
        app.show_update_modal = false;
    }
}
