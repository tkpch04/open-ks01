// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use crate::audio_win::{list_render_endpoints, set_endpoint_mute, set_endpoint_volume};
use crate::theme::{danger_on_surface, flat_surface_frame, ok_col, ok_on_surface, section_heading, warn_col, warn_on_surface};
use crate::ui::controls::precision_slider;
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
    section_heading(ui, "KS01 audio endpoint & volume safety");

    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut app.safety_guard_active, "Active Volume Safety Guard (AVSG)").changed()
            && app.safety_guard_active
        {
            app.enforce_volume_guard(false);
        }
        if app.safety_guard_active {
            ui.colored_label(
                ok_col(),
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

    let indep_hw = (app.vol_mode & 0x01) != 0;
    let hw_snapshot = app.hw_status.as_ref().map(|s| (s.vol_pct, s.is_muted));
    let mut hw_vol_set: Option<(u8, u8)> = None;
    let mut vol_touched = false;
    for ep in &mut app.endpoints {
        if !show_all && !ep.is_ks01 {
            continue;
        }
        shown += 1;
        flat_surface_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(crate::theme::text_on_surface(), &ep.name);
                if ep.is_ks01 {
                    ui.colored_label(ok_on_surface(), "[KS01 DAC]");
                }
                ui.colored_label(
                    crate::theme::dim_on_surface(),
                    format!("{} Hz / {}-bit / {}ch", ep.sample_rate_hz, ep.bits_per_sample, ep.channels),
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let use_hw = indep_hw && ep.is_ks01;
                let (mut vol, is_muted) = if use_hw {
                    if let Some((hv, hm)) = hw_snapshot {
                        (hv as f32, hm)
                    } else {
                        (ep.volume_pct.round(), ep.muted)
                    }
                } else {
                    (ep.volume_pct.round(), ep.muted)
                };
                let hi = if guard_on && ep.is_ks01 { max_cap } else { 100.0 };
                let def_v = (app.startup_vol_pct as f32).clamp(0.0, hi);
                ui.label(egui::RichText::new(if use_hw { "HW Volume" } else { "Volume" }).color(crate::theme::dim_on_surface()));
                let sw = (ui.available_width() - 180.0).clamp(160.0, 520.0);
                if precision_slider(ui, &mut vol, 0.0..=hi, def_v, 1.0, sw, 2.5, false, |v| format!("{v:.0}%")).changed() {
                    if use_hw {
                        hw_vol_set = Some((vol.round().clamp(0.0, 100.0) as u8, 2));
                    } else {
                        ep.volume_pct = vol;
                        let _ = set_endpoint_volume(&ep.id, vol);
                    }
                    vol_touched = true;
                }
                if ui.button(if is_muted { "Unmute" } else { "Mute" }).clicked() {
                    let next_muted = !is_muted;
                    if use_hw {
                        hw_vol_set = Some((vol.round().clamp(0.0, 100.0) as u8, u8::from(next_muted)));
                    } else {
                        ep.muted = next_muted;
                        let _ = set_endpoint_mute(&ep.id, next_muted);
                    }
                    vol_touched = true;
                }
                if is_muted {
                    ui.colored_label(danger_on_surface(), "MUTED");
                }
            });
        });
        ui.add_space(4.0);
    }
    if let Some((v, m)) = hw_vol_set {
        app.hid.set_hw_volume(v, m);
        if let Some(ref mut st) = app.hw_status {
            st.vol_pct = v;
            if m <= 1 {
                st.is_muted = m == 1;
            }
        }
    }
    if vol_touched {
        app.vol_hold_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1200));
    }
    if shown == 0 {
        ui.colored_label(
            warn_col(),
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
                    format!("PCM {:.1} kHz / {}-bit", st.sample_rate_hz as f32 / 1000.0, app.stream_bit_depth)
                } else {
                    format!("PCM {} Hz / {}-bit", st.sample_rate_hz, app.stream_bit_depth)
                };
                let prefix = if is_live { "Live HW" } else { "Last HW (Demo Mode)" };
                ui.label(egui::RichText::new(prefix).color(crate::theme::dim_on_surface()));
                ui.colored_label(if is_live { crate::theme::text_on_surface() } else { crate::theme::dim_on_surface() }, fmt_str);
                ui.separator();
                ui.label(egui::RichText::new("DAC Atten").color(crate::theme::dim_on_surface()));
                ui.label(egui::RichText::new(atten_str).color(crate::theme::text_on_surface()));
                ui.separator();
                ui.label(egui::RichText::new("Chip ID").color(crate::theme::dim_on_surface()))
                    .on_hover_text("ES9038Q2M Reg 0x40");
                ui.monospace(egui::RichText::new(format!("0x{:02X}", st.dac_chip_id)).color(crate::theme::text_on_surface()))
                    .on_hover_text("ES9038Q2M Reg 0x40");
                ui.separator();
                if st.overrun_count == 0 && st.underrun_count == 0 {
                    ui.colored_label(ok_on_surface(), "Overrun 0 | Underrun 0");
                } else {
                    ui.colored_label(
                        warn_on_surface(),
                        format!("Warning: Overrun {} | Underrun {}", st.overrun_count, st.underrun_count),
                    );
                }
            });
        });
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "ES9038Q2M hardware DAC");

    let mut dac_changed = false;
    let mut vol_changed = false;
    egui::Grid::new("hw_grid")
        .num_columns(2)
        .min_col_width(164.0)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Digital Filter").color(crate::theme::dim()))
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

            ui.label(egui::RichText::new("DPLL Bandwidth").color(crate::theme::dim()))
                .on_hover_text("ES9038Q2M Reg 0x0C (1..15; 0 disables DPLL lock and mutes audio)");
            let mut dpll_f = app.dpll_bw.max(1) as f32;
            if precision_slider(ui, &mut dpll_f, 1.0..=15.0, 5.0, 1.0, 156.0, 0.0, false, |v| format!("{v:.0}")).changed() {
                app.dpll_bw = dpll_f.round().clamp(1.0, 15.0) as u8;
                dac_changed = true;
            }
            ui.end_row();

            ui.label(egui::RichText::new("THD C2 / C3 Comp").color(crate::theme::dim()))
                .on_hover_text("ES9038Q2M Reg 0x16..0x19 (2nd and 3rd harmonic compensation)");
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("C2").color(crate::theme::dim()));
                dac_changed |= ui.add(egui::DragValue::new(&mut app.thd_c2).range(-1000..=1000)).changed();
                ui.add_space(8.0);
                ui.label(egui::RichText::new("C3").color(crate::theme::dim()));
                dac_changed |= ui.add(egui::DragValue::new(&mut app.thd_c3).range(-1000..=1000)).changed();
            });
            ui.end_row();

            ui.label(egui::RichText::new("Anti-Standby").color(crate::theme::dim()))
                .on_hover_text("ES9038Q2M Reg 0x04 = 0x00 (disables automute standby to prevent resume pop)");
            dac_changed |= ui.checkbox(&mut app.anti_standby, "Keep DAC awake (no resume pop)").changed();
            ui.end_row();

            ui.label(egui::RichText::new("Volume Mode").color(crate::theme::dim()));
            ui.horizontal_wrapped(|ui| {
                let mut is_indep = (app.vol_mode & 0x01) != 0;
                let mut is_log = (app.vol_mode & 0x80) != 0;
                if ui.radio_value(&mut is_indep, false, "Synced OS Volume").changed() {
                    app.vol_mode = u8::from(is_log) * 0x80;
                    vol_changed = true;
                }
                if ui.radio_value(&mut is_indep, true, "Independent HW").changed() {
                    app.vol_mode = 0x01 | (u8::from(is_log) * 0x80);
                    vol_changed = true;
                }
                ui.add_space(8.0);
                if ui
                    .checkbox(&mut is_log, "Logarithmic (x^3 IEM)")
                    .on_hover_text("FW v60+: perceptual x^3 curve (60 * log10(x)) for smooth IEM & headphone control")
                    .changed()
                {
                    app.vol_mode = u8::from(is_indep) | (u8::from(is_log) * 0x80);
                    vol_changed = true;
                }
                ui.add_space(8.0);
                vol_changed |= ui.checkbox(&mut app.soft_ramp, "Soft Ramp").changed();
            });
            ui.end_row();

            ui.label(egui::RichText::new("Max Volume").color(crate::theme::dim()));
            let mut max_vf = app.max_vol_pct as f32;
            if precision_slider(ui, &mut max_vf, 10.0..=100.0, 100.0, 1.0, 156.0, 0.0, false, |v| format!("{v:.0}%")).changed() {
                app.max_vol_pct = max_vf.round().clamp(10.0, 100.0) as u8;
                if app.startup_vol_pct > app.max_vol_pct {
                    app.startup_vol_pct = app.max_vol_pct;
                }
                vol_changed = true;
            }
            ui.end_row();

            ui.label(egui::RichText::new("Startup Volume").color(crate::theme::dim()));
            let max_s = app.max_vol_pct as f32;
            let mut start_vf = (app.startup_vol_pct as f32).min(max_s);
            if precision_slider(ui, &mut start_vf, 0.0..=max_s, 25.0_f32.min(max_s), 1.0, 156.0, 0.0, false, |v| format!("{v:.0}%")).changed() {
                app.startup_vol_pct = start_vf.round().clamp(0.0, max_s) as u8;
                vol_changed = true;
            }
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
    section_heading(ui, "Sample-rate auto-profile");
    let mut prof_changed = ui
        .checkbox(&mut app.rate_profile_en, "Auto-switch ES9038Q2M Filter & DPLL by sample-rate tier")
        .changed();
    if app.rate_profile_en {
        ui.add_space(4.0);
        const TIERS: [&str; 3] = ["<= 48 kHz", "88.2 - 192 kHz", ">= 352.8 kHz"];
        egui::Grid::new("prof_grid").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            for t in 0..3 {
                ui.label(egui::RichText::new(TIERS[t]).color(crate::theme::dim()));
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
                let mut pd_f = app.prof_dpll[t] as f32;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("DPLL").color(crate::theme::dim()));
                    if precision_slider(ui, &mut pd_f, 0.0..=15.0, 5.0, 1.0, 112.0, 0.0, false, |v| format!("{v:.0}")).changed() {
                        app.prof_dpll[t] = pd_f.round().clamp(0.0, 15.0) as u8;
                        prof_changed = true;
                    }
                });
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
