use crate::app::OpenKs01App;
use crate::flasher;
use crate::theme::{flat_surface_frame, section_heading, ACCENT, DANGER_RED, OK_GREEN, TEXT_DIM, TEXT_PRIMARY, WARN_COL};
use eframe::egui;

fn browse_ekf_file() -> Option<String> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'EKF Firmware (*.ekf)|*.ekf|All (*.*)|*.*'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() { None } else { Some(path) }
}

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    section_heading(ui, "Firmware Flasher (.ekf)");

    let (is_running, prog, stage, ok, done, logs) = {
        let s = app.flash_state.lock().unwrap();
        (s.running, s.progress, s.stage.clone(), s.ok, s.done, s.logs.clone())
    };
    if is_running {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("File").color(TEXT_DIM));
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
                    app.ekf_check_output = format!(
                        "{} | {} B raw ({} B packed) | CRC 0x{:08X} ({}) | SP=0x{:08X} Reset=0x{:08X} | {:04}-{:02}-{:02} | v0x{:08X}",
                        info.label,
                        info.uncompressed_size,
                        info.compressed_size,
                        info.stored_crc,
                        if info.crc_valid { "OK" } else { "BAD" },
                        info.initial_sp,
                        info.reset_handler,
                        info.year,
                        info.month,
                        info.day,
                        info.version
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
            ui.label(egui::RichText::new(&app.update_banner_msg).small().color(TEXT_DIM));
        }
    });

    if app.confirm_bootloader {
        ui.add_space(8.0);
        flat_surface_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    WARN_COL,
                    "Warning: Rebooting into NXP SDP Bootloader (1FC9:0130) stops audio until flashed or replugged.",
                );
                if ui
                    .button(egui::RichText::new("Confirm Reboot").strong().color(DANGER_RED))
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
            ACCENT
        } else if ok {
            OK_GREEN
        } else {
            DANGER_RED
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
        section_heading(ui, "USB HID Devices");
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
            TEXT_DIM,
            "No KS01 or Bootloader HID devices found (tick 'Show all devices' to inspect other USB HIDs).",
        );
        return;
    }

    egui::Grid::new("hid_grid")
        .num_columns(6)
        .striped(true)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            for h in ["VID:PID", "UsagePg", "Product", "Manufacturer", "Tag", "Action"] {
                ui.label(egui::RichText::new(h).strong().color(TEXT_DIM));
            }
            ui.end_row();

            for d in filtered {
                ui.monospace(format!("{:04X}:{:04X}", d.vid, d.pid));
                ui.monospace(format!("0x{:04X}", d.usage_page));
                ui.label(if d.product.is_empty() { "-" } else { &d.product });
                ui.label(if d.manufacturer.is_empty() { "-" } else { &d.manufacturer });
                if d.is_nxp_sdp {
                    ui.colored_label(WARN_COL, "Warning: NXP SDP Bootloader");
                } else if d.vid == 0x20B1 && d.pid == 0x0008 {
                    ui.colored_label(ACCENT, "Stock KS01 (Ready to Flash)");
                } else if d.is_ks01_candidate && d.usage_page == 0xFF00 {
                    ui.colored_label(OK_GREEN, "OpenKS01 Control");
                } else if d.is_ks01_candidate {
                    ui.colored_label(TEXT_PRIMARY, "Media HID");
                } else {
                    ui.colored_label(TEXT_DIM, "-");
                }
                if ui.button("Open").clicked() {
                    app.hid.connect_entry(d);
                    app.sync_from_device();
                }
                ui.end_row();
            }
        });
}
