use crate::app::OpenKs01App;
use crate::audio_win::{list_render_endpoints, set_endpoint_mute, set_endpoint_volume};
use crate::theme::{flat_surface_frame, section_heading, ACCENT, DANGER_RED, OK_GREEN, TEXT_DIM, TEXT_PRIMARY, WARN_COL};
use eframe::egui;

const DAC_FILTERS: [&str; 7] = [
    "Apodizing Fast",
    "Fast Linear",
    "Slow Linear",
    "Fast Min Phase",
    "Slow Min Phase (Warm)",
    "Corrected Min Fast",
    "Brick Wall",
];

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    section_heading(ui, "KS01 Audio Endpoint & Volume Safety");

    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut app.safety_guard_active, "Active Volume Safety Guard (AVSG)").changed()
            && app.safety_guard_active
        {
            app.enforce_volume_guard(false);
        }
        if app.safety_guard_active {
            ui.colored_label(
                OK_GREEN,
                format!("ACTIVE (Cap {}% / Start {}%)", app.max_vol_pct, app.startup_vol_pct),
            );
        }
        ui.separator();
        ui.checkbox(&mut app.show_all_audio_devices, "Show other Windows devices");
        if ui.button("Windows Format / Sample Rate...").clicked() {
            let _ = std::process::Command::new("control").args(["mmsys.cpl", "sounds"]).spawn();
        }
        if ui.button("Refresh").clicked() {
            app.endpoints = list_render_endpoints();
            app.enforce_volume_guard(false);
        }
    });

    ui.add_space(8.0);
    let guard_on = app.safety_guard_active;
    let max_cap = app.max_vol_pct as f32;
    let show_all = app.show_all_audio_devices;
    let mut shown = 0usize;

    for ep in &mut app.endpoints {
        if !show_all && !ep.is_ks01 {
            continue;
        }
        shown += 1;
        flat_surface_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                let col = if ep.is_ks01 { ACCENT } else { TEXT_PRIMARY };
                ui.colored_label(col, &ep.name);
                if ep.is_ks01 {
                    ui.colored_label(OK_GREEN, "[KS01 DAC]");
                }
                ui.colored_label(
                    TEXT_DIM,
                    format!("{} Hz / {}-bit / {}ch", ep.sample_rate_hz, ep.bits_per_sample, ep.channels),
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let mut vol = ep.volume_pct.round();
                let hi = if guard_on && ep.is_ks01 { max_cap } else { 100.0 };
                ui.label(egui::RichText::new("Volume").color(TEXT_DIM));
                let slider = egui::Slider::new(&mut vol, 0.0..=hi).fixed_decimals(0).suffix("%");
                if ui.add_sized([(ui.available_width() - 160.0).max(160.0), 18.0], slider).changed() {
                    ep.volume_pct = vol;
                    let _ = set_endpoint_volume(&ep.id, vol);
                }
                if ui.button(if ep.muted { "Unmute" } else { "Mute" }).clicked() {
                    ep.muted = !ep.muted;
                    let _ = set_endpoint_mute(&ep.id, ep.muted);
                }
                if ep.muted {
                    ui.colored_label(DANGER_RED, "MUTED");
                }
            });
        });
        ui.add_space(4.0);
    }
    if shown == 0 {
        ui.colored_label(
            WARN_COL,
            "Warning: KS01 audio endpoint not detected (check USB-C or tick 'Show other Windows devices').",
        );
    }

    // Hardware telemetry strip: never label stale/Demo Mode data as "Live"
    if let Some(st) = &app.hw_status {
        ui.add_space(8.0);
        let is_live = app.hid.is_connected();
        flat_surface_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let atten_str = if st.last_atten == 0xFF {
                    "-INF dB (Mute)".to_string()
                } else {
                    format!("-{:.1} dB", st.last_atten as f32 * 0.5)
                };
                let fmt_str = if st.is_dsd {
                    let mult = if st.sample_rate_hz >= 705_600 {
                        256
                    } else if st.sample_rate_hz >= 352_800 {
                        128
                    } else {
                        64
                    };
                    format!("DSD{mult} (DoP) / 1-bit")
                } else if st.sample_rate_hz >= 1000 {
                    format!("PCM {:.1} kHz / 32-bit", st.sample_rate_hz as f32 / 1000.0)
                } else {
                    format!("PCM {} Hz / 32-bit", st.sample_rate_hz)
                };
                let prefix = if is_live { "Live HW" } else { "Last HW (Demo Mode)" };
                ui.label(egui::RichText::new(prefix).color(TEXT_DIM));
                ui.colored_label(if is_live { ACCENT } else { TEXT_DIM }, fmt_str);
                ui.separator();
                ui.label(egui::RichText::new("DAC Atten").color(TEXT_DIM));
                ui.label(atten_str);
                ui.separator();
                ui.label(egui::RichText::new("Chip ID").color(TEXT_DIM))
                    .on_hover_text("ES9038Q2M Reg 0x40");
                ui.monospace(format!("0x{:02X}", st.dac_chip_id))
                    .on_hover_text("ES9038Q2M Reg 0x40");
                ui.separator();
                if st.overrun_count == 0 && st.underrun_count == 0 {
                    ui.colored_label(OK_GREEN, "Overrun 0 | Underrun 0");
                } else {
                    ui.colored_label(
                        WARN_COL,
                        format!("Warning: Overrun {} | Underrun {}", st.overrun_count, st.underrun_count),
                    );
                }
            });
        });
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "ES9038Q2M Hardware DAC");

    let mut dac_changed = false;
    let mut vol_changed = false;
    egui::Grid::new("hw_grid")
        .num_columns(2)
        .min_col_width(164.0)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Digital Filter").color(TEXT_DIM))
                .on_hover_text("ES9038Q2M Reg 0x07[7:5]");
            let mut f_idx = app.dac_filter as usize;
            egui::ComboBox::from_id_salt("dac_filt")
                .width(210.0)
                .selected_text(DAC_FILTERS[f_idx.min(6)])
                .show_ui(ui, |ui| {
                    for (i, label) in DAC_FILTERS.iter().enumerate() {
                        if ui.selectable_value(&mut f_idx, i, *label).changed() {
                            app.dac_filter = f_idx as u8;
                            dac_changed = true;
                        }
                    }
                });
            ui.end_row();

            ui.label(egui::RichText::new("DPLL Bandwidth").color(TEXT_DIM))
                .on_hover_text("ES9038Q2M Reg 0x0C (I2S & DSD DPLL bandwidth, 0..15)");
            dac_changed |= ui.add(egui::Slider::new(&mut app.dpll_bw, 0..=15)).changed();
            ui.end_row();

            ui.label(egui::RichText::new("THD C2 / C3 Comp").color(TEXT_DIM))
                .on_hover_text("ES9038Q2M Reg 0x16..0x19 (2nd and 3rd harmonic compensation)");
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("C2").color(TEXT_DIM));
                dac_changed |= ui.add(egui::DragValue::new(&mut app.thd_c2).range(-1000..=1000)).changed();
                ui.add_space(8.0);
                ui.label(egui::RichText::new("C3").color(TEXT_DIM));
                dac_changed |= ui.add(egui::DragValue::new(&mut app.thd_c3).range(-1000..=1000)).changed();
            });
            ui.end_row();

            ui.label(egui::RichText::new("Anti-Standby").color(TEXT_DIM))
                .on_hover_text("ES9038Q2M Reg 0x04 = 0x00 (disables automute standby to prevent resume pop)");
            dac_changed |= ui.checkbox(&mut app.anti_standby, "Keep DAC awake (no resume pop)").changed();
            ui.end_row();

            ui.label(egui::RichText::new("Volume Mode").color(TEXT_DIM));
            ui.horizontal(|ui| {
                vol_changed |= ui.radio_value(&mut app.vol_mode, 0, "Synced OS Volume").changed();
                vol_changed |= ui.radio_value(&mut app.vol_mode, 1, "Independent HW").changed();
                ui.add_space(8.0);
                vol_changed |= ui.checkbox(&mut app.soft_ramp, "Soft Ramp").changed();
            });
            ui.end_row();

            ui.label(egui::RichText::new("Max Volume").color(TEXT_DIM));
            if ui.add(egui::Slider::new(&mut app.max_vol_pct, 10..=100).suffix("%")).changed() {
                if app.startup_vol_pct > app.max_vol_pct {
                    app.startup_vol_pct = app.max_vol_pct;
                }
                vol_changed = true;
            }
            ui.end_row();

            ui.label(egui::RichText::new("Startup Volume").color(TEXT_DIM));
            let max_s = app.max_vol_pct;
            vol_changed |= ui.add(egui::Slider::new(&mut app.startup_vol_pct, 0..=max_s).suffix("%")).changed();
            ui.end_row();
        });

    if dac_changed {
        app.hid.set_dac_advanced(app.dac_filter, app.thd_c2, app.thd_c3, app.dpll_bw, app.anti_standby);
        app.flash_dirty = true;
    }
    if vol_changed {
        app.hid.set_volume_cfg(app.vol_mode, app.max_vol_pct, app.startup_vol_pct, app.soft_ramp);
        app.flash_dirty = true;
        app.enforce_volume_guard(false);
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Sample-Rate Auto-Profile");
    let mut prof_changed = ui
        .checkbox(&mut app.rate_profile_en, "Auto-switch ES9038Q2M Filter & DPLL by sample-rate tier")
        .changed();
    if app.rate_profile_en {
        ui.add_space(4.0);
        const TIERS: [&str; 3] = ["<= 48 kHz", "88.2 - 192 kHz", ">= 352.8 kHz"];
        egui::Grid::new("prof_grid").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            for t in 0..3 {
                ui.label(egui::RichText::new(TIERS[t]).color(TEXT_DIM));
                let mut f = (app.prof_filter[t] as usize).min(6);
                egui::ComboBox::from_id_salt(("pf", t))
                    .width(190.0)
                    .selected_text(DAC_FILTERS[f])
                    .show_ui(ui, |ui| {
                        for (i, lbl) in DAC_FILTERS.iter().enumerate() {
                            if ui.selectable_value(&mut f, i, *lbl).changed() {
                                app.prof_filter[t] = f as u8;
                                prof_changed = true;
                            }
                        }
                    });
                prof_changed |= ui
                    .add(egui::Slider::new(&mut app.prof_dpll[t], 0..=15).prefix("DPLL "))
                    .changed();
                ui.end_row();
            }
        });
    }
    if prof_changed {
        app.hid.set_ext_dsp(
            app.stereo_width_pct,
            app.loudness_pct,
            app.rate_profile_en,
            app.prof_filter,
            app.prof_dpll,
        );
        app.flash_dirty = true;
    }
}
