// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use crate::flasher;
use crate::theme::{danger_col, danger_on_surface, flat_surface_frame, ok_col, section_heading, warn_col, warn_on_surface};
use eframe::egui;

fn browse_ekf_file() -> Option<String> {
    crate::ui::controls::pick_open_file(
        "Select OpenKS01 Firmware (.ekf)",
        &[("EKF Firmware (*.ekf)", "*.ekf"), ("All Files (*.*)", "*.*")],
    )
}

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    section_heading(ui, "Firmware flasher (.ekf)");

    let (is_running, prog, stage, ok, done, logs) = {
        let s = app.flash_state.lock().unwrap();
        (s.running, s.progress, s.stage.clone(), s.ok, s.done, s.logs.clone())
    };
    if is_running {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("File").color(crate::theme::dim()));
        ui.add_enabled(
            !is_running,
            egui::TextEdit::singleline(&mut app.ekf_path).desired_width(360.0),
        );
        if ui.add_enabled(!is_running, egui::Button::new("Browse...")).clicked() {
            if let Some(p) = browse_ekf_file() {
                app.ekf_path = p;
                app.ekf_check_output.clear();
            }
        }
        if ui.add_enabled(!is_running, egui::Button::new("Verify")).clicked() {
            match flasher::load_ekf_file(&app.ekf_path) {
                Ok((info, _)) => {
                    let mut file_fw = (info.version & 0xFFFF) as u16;
                    if file_fw == 0 {
                        // Fallback: parse v<N> from .ekf label or filename when header version is 0.
                        let hay = format!("{} {}", info.label, app.ekf_path).to_ascii_lowercase();
                        for tok in hay.split(|c: char| !c.is_ascii_alphanumeric()) {
                            if let Some(num) = tok.strip_prefix('v') {
                                if let Ok(v) = num.parse::<u16>() {
                                    if v > 0 && v < 1000 {
                                        file_fw = v;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    let ver_tag = if file_fw > 0 {
                        if app.hid.is_connected() && app.fw_version > 0 {
                            let cur = app.fw_version as u16;
                            let rel = if file_fw > cur {
                                "Upgrade"
                            } else if file_fw == cur {
                                "Same"
                            } else {
                                "Downgrade"
                            };
                            format!("FW v{cur} > v{file_fw} ({rel})")
                        } else {
                            format!("FW v{file_fw}")
                        }
                    } else {
                        format!("v0x{:08X}", info.version)
                    };
                    app.ekf_check_output = format!(
                        "{} | {} | {} B raw ({} B packed) | CRC 0x{:08X} ({}) | SP=0x{:08X} Reset=0x{:08X} | {:04}-{:02}-{:02}",
                        info.label,
                        ver_tag,
                        info.uncompressed_size,
                        info.compressed_size,
                        info.stored_crc,
                        if info.crc_valid { "OK" } else { "BAD" },
                        info.initial_sp,
                        info.reset_handler,
                        info.year,
                        info.month,
                        info.day
                    );
                }
                Err(e) => app.ekf_check_output = format!("Verify failed: {e}"),
            }
        }
        let flash_btn = egui::Button::new(if is_running { "Flashing..." } else { "Flash Firmware" });
        if ui.add_enabled(!is_running, flash_btn).clicked() {
            let mut waited_reboot = false;
            if app.hid.is_connected() {
                app.hid.reboot_bootloader();
                app.hid.disconnect();
                waited_reboot = true;
            }
            flasher::start_flash_job(
                app.ekf_path.clone(),
                std::sync::Arc::clone(&app.flash_state),
                waited_reboot,
            );
        }

        ui.separator();
        if ui
            .add_enabled(!is_running && app.hid.is_connected(), egui::Button::new("Bootloader"))
            .on_hover_text("Reboot KS01 into NXP SDP Bootloader (1FC9:0130)")
            .clicked()
        {
            app.confirm_bootloader = true;
        }
        if ui
            .add_enabled(!is_running, egui::Button::new("Check Updates"))
            .on_hover_text("Check GitHub Releases for newer desktop app or firmware")
            .clicked()
        {
            app.trigger_update_check(true);
        }
        if !app.update_banner_msg.is_empty() {
            ui.label(egui::RichText::new(&app.update_banner_msg).small().color(crate::theme::dim()));
        }
    });

    if app.confirm_bootloader {
        ui.add_space(8.0);
        flat_surface_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    warn_on_surface(),
                    "Warning: Rebooting into NXP SDP Bootloader (1FC9:0130) stops audio until flashed or replugged.",
                );
                if ui
                    .button(egui::RichText::new("Confirm Reboot").strong().color(danger_on_surface()))
                    .clicked()
                {
                    app.hid.reboot_bootloader();
                    app.hid.disconnect();
                    app.confirm_bootloader = false;
                }
                if ui.button("Cancel").clicked() {
                    app.confirm_bootloader = false;
                }
            });
        });
    }

    if !app.ekf_check_output.is_empty() {
        ui.add_space(8.0);
        flat_surface_frame().show(ui, |ui| {
            ui.monospace(&app.ekf_check_output);
        });
    }

    if is_running || done {
        ui.add_space(8.0);
        ui.add(egui::ProgressBar::new(prog).show_percentage().animate(is_running));
        let col = if is_running {
            crate::theme::accent_text()
        } else if ok {
            ok_col()
        } else {
            danger_col()
        };
        ui.colored_label(col, &stage);
        if !logs.is_empty() {
            ui.add_space(4.0);
            flat_surface_frame().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("flash_log_scroll")
                    .max_height(124.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &logs {
                            ui.monospace(line);
                        }
                    });
            });
        }
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        section_heading(ui, "USB HID devices");
        ui.add_space(8.0);
        if ui.button("Rescan").clicked() {
            app.hid.scan_devices();
        }
        if app.hid.is_connected() && ui.button("Disconnect").clicked() {
            app.hid.disconnect();
        }
        ui.checkbox(&mut app.show_all_usb_devices, "Show all devices");
    });

    ui.add_space(4.0);
    let devices = app.hid.scanned_devices.clone();
    let show_all = app.show_all_usb_devices;
    let filtered: Vec<_> = devices
        .iter()
        .filter(|d| show_all || d.is_ks01_candidate || d.is_nxp_sdp)
        .collect();

    if filtered.is_empty() {
        ui.colored_label(
            crate::theme::dim(),
            "No KS01 or Bootloader HID devices found (tick 'Show all devices' to inspect other USB HIDs).",
        );
    } else {
    egui::Grid::new("hid_grid")
        .num_columns(6)
        .striped(true)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            for h in ["VID:PID", "UsagePg", "Product", "Manufacturer", "Tag", "Action"] {
                ui.label(egui::RichText::new(h).strong().color(crate::theme::dim()));
            }
            ui.end_row();

            for d in filtered {
                ui.monospace(format!("{:04X}:{:04X}", d.vid, d.pid));
                ui.monospace(format!("0x{:04X}", d.usage_page));
                ui.label(if d.product.is_empty() { "-" } else { &d.product });
                ui.label(if d.manufacturer.is_empty() { "-" } else { &d.manufacturer });
                if d.is_nxp_sdp {
                    ui.colored_label(warn_col(), "Warning: NXP SDP Bootloader");
                } else if d.vid == 0x20B1 && d.pid == 0x0008 {
                    ui.colored_label(crate::theme::accent_text(), "Stock KS01 (Ready to Flash)");
                } else if d.is_ks01_candidate && d.usage_page == 0xFF00 {
                    ui.colored_label(ok_col(), "OpenKS01 Control");
                } else if d.is_ks01_candidate {
                    ui.colored_label(crate::theme::text(), "Media HID");
                } else {
                    ui.colored_label(crate::theme::dim(), "-");
                }
                if ui.button("Open").clicked() {
                    app.hid.connect_entry(d);
                    app.sync_from_device();
                }
                ui.end_row();
            }
        });
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Settings backup (for firmware updates)");
    let active_dir = crate::backup::resolved_backup_dir(&app.prefs.backup_dir);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Folder").color(crate::theme::dim()));
        ui.monospace(egui::RichText::new(active_dir.display().to_string()).size(12.0));
        if ui.button("Choose Folder...").clicked() {
            if let Some(dir) = crate::tray_win::pick_folder("Select OpenKS01 Backup Folder") {
                app.prefs.backup_dir = dir;
                app.prefs.save();
            }
        }
        if ui.button("Open Folder").clicked() {
            let _ = std::fs::create_dir_all(&active_dir);
            let _ = std::process::Command::new("explorer").arg(&active_dir).spawn();
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export All Settings").clicked() {
            match crate::backup::export_all_settings(app, &active_dir) {
                Ok(p) => {
                    app.backup_ok = true;
                    app.backup_status = format!("Saved backup: {}", p.display());
                }
                Err(e) => {
                    app.backup_ok = false;
                    app.backup_status = format!("Export failed: {e}");
                }
            }
        }
        if ui.button("Import Settings...").clicked() {
            if let Some(p) = crate::ui::controls::pick_open_file(
                "Import OpenKS01 Backup (.oksbak)",
                &[("OpenKS01 Backup (*.oksbak)", "*.oksbak"), ("All Files (*.*)", "*.*")],
            ) {
                match crate::backup::import_all_settings(app, std::path::Path::new(&p)) {
                    Ok(n) => {
                        app.backup_ok = true;
                        let tail = if app.hid.is_connected() { " Click Save Flash to store on DAC." } else { "" };
                        app.backup_status = format!("Restored {n} settings from {p}.{tail}");
                        crate::theme::apply_theme_cfg(
                            ui.ctx(),
                            app.prefs.theme_mode,
                            app.prefs.theme_accent,
                            app.prefs.high_contrast,
                            app.prefs.custom_bg,
                            app.prefs.custom_surface,
                            app.prefs.custom_text,
                            app.prefs.custom_accent,
                        );
                    }
                    Err(e) => {
                        app.backup_ok = false;
                        app.backup_status = format!("Import failed: {e}");
                    }
                }
            }
        }
    });
    if !app.backup_status.is_empty() {
        let col = if app.backup_ok { ok_col() } else { danger_col() };
        ui.colored_label(col, &app.backup_status);
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Desktop integration");
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut app.prefs.minimize_to_tray, "Minimize to tray when closing").changed() {
            app.prefs.save();
        }
        if ui.checkbox(&mut app.prefs.start_with_windows, "Start with Windows").changed() {
            match crate::tray_win::set_start_with_windows(app.prefs.start_with_windows) {
                Ok(()) => app.prefs.save(),
                Err(e) => {
                    app.prefs.start_with_windows = crate::tray_win::is_start_with_windows();
                    app.backup_ok = false;
                    app.backup_status = format!("Autostart error: {e}");
                }
            }
        }
        if ui.checkbox(&mut app.prefs.auto_open_on_connect, "Auto-open when KS01 connects").changed() {
            app.prefs.save();
        }
        if ui.button("Hide to Tray").clicked() {
            app.hidden_to_tray = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    });
}
