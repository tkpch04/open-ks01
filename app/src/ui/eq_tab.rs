// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::{OpenKs01App, PRESETS_DIR};
use crate::audio_win::{set_endpoint_mute, set_endpoint_volume};
use crate::peq::{
    export_equalizer_apo, export_wavelet_graphic_eq, flat_bands, parse_preset, serialize_preset,
    BandType, PeqBand, BAND_COUNT_CHOICES, NUM_BANDS, NUM_SLOTS,
};

fn browse_apo_file() -> Option<String> {
    crate::ui::controls::pick_open_file(
        "Import Squiglink / Equalizer APO (.txt)",
        &[
            ("Squiglink / Equalizer APO (*.txt)", "*.txt"),
            ("All Files (*.*)", "*.*"),
        ],
    )
}

fn read_clipboard_text() -> Option<String> {
    crate::ui::controls::read_clipboard_text()
}
use crate::theme::{danger_on_surface, ok_col, warn_col};
use crate::ui::controls::{
    peq_off_confirm_reason, precision_slider, precision_slider_ex, preamp_raise_confirm_reason,
    preamp_transition_confirm_reason, show_level_jump_banner, LevelJumpConfirm, SliderOpts,
};
use crate::ui::eq_graph::draw_eq_graph;
use crate::ui::knobs::{rotary_knob_ex, KnobNavEvent};
use eframe::egui::{self, Rounding, Stroke};

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    let mut pre = app.slots[app.active_slot].preamp_db;
    let mut bal = app.slots[app.active_slot].balance_db;
    let mut clip = app.slots[app.active_slot].soft_clip;
    let mut peq_toggle_changed = false;
    let mut slot_dsp_changed = false;
    let mut global_dsp_changed = false;
    let mut ext_dsp_changed = false;

    // Row 1: [Slot / PEQ] | [Output: Vol, Preamp, L/R Bal]
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(egui::RichText::new("Slot").color(crate::theme::dim()));
        let cur_name = app.slots[app.active_slot].name.clone();
        let mut req_slot = None;
        egui::ComboBox::from_id_salt("slot_combo")
            .width(118.0)
            .selected_text(cur_name)
            .show_ui(ui, |ui| {
                for i in 0..NUM_SLOTS {
                    let name = app.slots[i].name.clone();
                    if ui.selectable_label(app.active_slot == i, name).clicked() && app.active_slot != i {
                        req_slot = Some(i);
                    }
                }
            });
        if let Some(next_slot) = req_slot {
            let trim = if app.hid.is_connected() {
                app.hw_status.as_ref().and_then(|s| s.auto_trim_db)
            } else {
                None
            };
            let cur_pre = app.slots[app.active_slot].preamp_db;
            let next_pre = app.slots[next_slot].preamp_db;
            let act = format!("Switching to Slot {}", next_slot + 1);
            if let Some(reason) = preamp_transition_confirm_reason(
                &act,
                app.peq_enabled,
                cur_pre,
                app.auto_headroom,
                trim,
                next_pre,
            ) {
                app.confirm_level_jump = Some(LevelJumpConfirm::SwitchSlot {
                    slot: next_slot,
                    reason,
                });
            } else {
                app.active_slot = next_slot;
                app.slot_rename_buf = app.slots[next_slot].name.clone();
                app.confirm_level_jump = None;
                app.hid.switch_preset_slot(next_slot);
                app.pull_active_slot_from_device();
            }
        }
        ui.add(egui::TextEdit::singleline(&mut app.slot_rename_buf).hint_text("Slot name").desired_width(78.0));
        if ui.small_button("Set").on_hover_text("Rename active slot on KS01 (15 chars max)").clicked() {
            let clean: String = app.slot_rename_buf.trim().chars().take(15).collect();
            if !clean.is_empty() {
                app.slots[app.active_slot].name = clean.clone();
                app.hid.set_slot_name(app.active_slot, &clean);
                app.flash_dirty = true;
            }
        }
        let mut peq_ui = app.peq_enabled;
        if ui.checkbox(&mut peq_ui, "PEQ On").changed() {
            if peq_ui {
                app.peq_enabled = true;
                app.confirm_level_jump = None;
                peq_toggle_changed = true;
            } else {
                let trim = if app.hid.is_connected() {
                    app.hw_status.as_ref().and_then(|s| s.auto_trim_db)
                } else {
                    None
                };
                if let Some(reason) = peq_off_confirm_reason(pre, app.auto_headroom, trim) {
                    app.confirm_level_jump = Some(LevelJumpConfirm::PeqOff { reason });
                } else {
                    app.peq_enabled = false;
                    app.confirm_level_jump = None;
                    peq_toggle_changed = true;
                }
            }
        }
        ui.checkbox(&mut app.lock_factory_slots, "Protect Slots")
            .on_hover_text("Auto-copies edits from factory slots into Slot 4 (User Custom).");
        if !app.peq_enabled
            && app.crossfeed == 0
            && app.stereo_width_pct == 100
            && app.loudness_pct == 0
        {
            ui.colored_label(ok_col(), "BIT-PERFECT");
        }

        ui.separator();

        let guard_on = app.safety_guard_active;
        let max_cap = app.max_vol_pct as f32;
        let start_vol = app.startup_vol_pct as f32;
        let mut vol_touched = false;
        let indep_hw = (app.vol_mode & 0x01) != 0;
        let mut hw_vol_set: Option<(u8, u8)> = None;
        let hw_snapshot = app.hw_status.as_ref().map(|s| (s.vol_pct, s.is_muted));
        if let Some(ep) = app.endpoints.iter_mut().find(|e| e.is_ks01) {
            ui.label(egui::RichText::new(if indep_hw { "HW Vol" } else { "Vol" }).color(crate::theme::dim()))
                .on_hover_text(format!("Notch & snap at Startup Vol ({start_vol:.0}%), capped at Max ({max_cap:.0}%) when AVSG is on"));
            let (mut vol, is_muted) = if indep_hw {
                if let Some((hv, hm)) = hw_snapshot {
                    (hv as f32, hm)
                } else {
                    (ep.volume_pct.round(), ep.muted)
                }
            } else {
                (ep.volume_pct.round(), ep.muted)
            };
            let hi = if guard_on { max_cap } else { 100.0 };
            let def_v = start_vol.clamp(0.0, hi);
            let vresp = precision_slider(ui, &mut vol, 0.0..=hi, def_v, 1.0, 80.0, 2.5, false, |v| format!("{v:.0}%"));
            if vresp.changed() {
                if indep_hw {
                    hw_vol_set = Some((vol.round().clamp(0.0, 100.0) as u8, 2));
                } else {
                    ep.volume_pct = vol;
                    let _ = set_endpoint_volume(&ep.id, vol);
                }
                vol_touched = true;
            }
            if vresp.dragged() {
                vol_touched = true;
            }
            let mute_txt = egui::RichText::new(if is_muted { "Muted" } else { "Mute" })
                .color(if is_muted { danger_on_surface() } else { crate::theme::text_on_surface() });
            if ui.button(mute_txt).clicked() {
                let next_muted = !is_muted;
                if indep_hw {
                    hw_vol_set = Some((vol.round().clamp(0.0, 100.0) as u8, u8::from(next_muted)));
                } else {
                    ep.muted = next_muted;
                    let _ = set_endpoint_mute(&ep.id, next_muted);
                }
                vol_touched = true;
            }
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

        ui.label(egui::RichText::new("Preamp").color(crate::theme::dim()))
            .on_hover_text("Drag (Shift=fine), scroll, or double-click to reset 0.0 dB (confirms raises >= 1.5 dB)");
        let pre_opts = SliderOpts {
            allow_scroll: true,
            allow_double_click_reset: false,
            allow_type: false,
        };
        let pre_resp = precision_slider_ex(ui, &mut pre, -15.0..=6.0, 0.0, 0.1, 84.0, 0.5, true, pre_opts, |v| format!("{v:+.1} dB"));
        if pre_resp.double_clicked() && pre.abs() > 1e-4 {
            if let Some(reason) = preamp_raise_confirm_reason(pre, 0.0) {
                app.confirm_level_jump = Some(LevelJumpConfirm::PreampRaise { target_db: 0.0, reason });
            } else {
                pre = 0.0;
                slot_dsp_changed = true;
                app.confirm_level_jump = None;
            }
        } else if pre_resp.changed() {
            slot_dsp_changed = true;
            app.confirm_level_jump = None;
        }

        ui.label(egui::RichText::new("L/R Bal").color(crate::theme::dim()))
            .on_hover_text("Drag (Shift=fine), scroll, or double-click to center 0.0 dB");
        if precision_slider(ui, &mut bal, -30.0..=30.0, 0.0, 0.5, 84.0, 1.5, true, |v| {
            if v <= -29.5 { "L only".to_string() }
            else if v >= 29.5 { "R only".to_string() }
            else { format!("{v:+.1} dB") }
        }).changed() {
            slot_dsp_changed = true;
        }
    });

    ui.add_space(3.0);
    // Row 2: [DSP]
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(egui::RichText::new("DSP").color(crate::theme::dim()));
        slot_dsp_changed |= ui.checkbox(&mut clip, "Soft Clip").changed();
        global_dsp_changed |= ui.checkbox(&mut app.auto_headroom, "Auto-HR").changed();

        const XF_LABELS: [&str; 4] = ["Off", "Low (25%)", "Med (40%)", "High (55%)"];
        let mut xf = (app.crossfeed as usize).min(3);
        ui.label(egui::RichText::new("Crossfeed").color(crate::theme::dim()));
        egui::ComboBox::from_id_salt("xfeed_combo")
            .width(88.0)
            .selected_text(XF_LABELS[xf])
            .show_ui(ui, |ui| {
                for (i, lbl) in XF_LABELS.iter().enumerate() {
                    if ui.selectable_value(&mut xf, i, *lbl).changed() {
                        app.crossfeed = xf as u8;
                        global_dsp_changed = true;
                    }
                }
            });

        ui.separator();
        ui.label(egui::RichText::new("Width").color(crate::theme::dim()))
            .on_hover_text("M/S Stereo Width: 0% Mono | 100% Normal (default) | 200% Wide. Drag (Shift=fine), scroll, or double-click.");
        let mut wf = app.stereo_width_pct as f32;
        let w_resp = precision_slider(ui, &mut wf, 0.0..=200.0, 100.0, 1.0, 88.0, 7.0, true, |v| format!("{v:.0}%"));
        if w_resp.changed() {
            app.stereo_width_pct = wf.round().clamp(0.0, 200.0) as u8;
        }
        ui.label(egui::RichText::new("Loudness").color(crate::theme::dim()))
            .on_hover_text("ISO 226 dynamic loudness (0% Off). Drag (Shift=fine), scroll, or double-click.");
        let mut lf = app.loudness_pct as f32;
        let l_resp = precision_slider(ui, &mut lf, 0.0..=100.0, 0.0, 1.0, 78.0, 0.0, false, |v| format!("{v:.0}%"));
        if l_resp.changed() {
            app.loudness_pct = lf.round().clamp(0.0, 100.0) as u8;
        }
        if (app.stereo_width_pct != 100 || app.loudness_pct != 0 || app.crossfeed != 0 || bal.abs() > 0.01)
            && ui.small_button("Reset DSP").on_hover_text("Reset Width 100%, Loudness 0%, Crossfeed Off, Balance 0 dB").clicked()
        {
            app.stereo_width_pct = 100;
            app.loudness_pct = 0;
            app.crossfeed = 0;
            bal = 0.0;
            slot_dsp_changed = true;
            global_dsp_changed = true;
            ext_dsp_changed = true;
        }
        if w_resp.drag_stopped() || l_resp.drag_stopped() {
            ext_dsp_changed = true;
        } else if (w_resp.changed() || l_resp.changed())
            && ((!w_resp.dragged() && !l_resp.dragged())
                || app.last_drag_send.elapsed() >= std::time::Duration::from_millis(35))
        {
            app.last_drag_send = std::time::Instant::now();
            ext_dsp_changed = true;
        }

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Bands").color(crate::theme::dim()));
        for n in BAND_COUNT_CHOICES {
            let sel = app.visible_bands == n;
            if ui.selectable_label(sel, format!("{n}")).clicked() && !sel {
                app.set_visible_bands(n);
            }
        }
        ui.separator();
        ui.checkbox(&mut app.rta_enabled, "RTA")
            .on_hover_text("Real-time WASAPI loopback input spectrum (before KS01 DSP)");
        if app.rta_enabled {
            ui.checkbox(&mut app.rta_show_predicted, "Predicted")
                .on_hover_text("Overlay input spectrum + computed EQ and preamp response");
        }
    });

    if ext_dsp_changed {
        app.hid.set_ext_dsp(
            app.stereo_width_pct,
            app.loudness_pct,
            app.rate_profile_en,
            app.prof_filter,
            app.prof_dpll,
        );
        app.flash_dirty = true;
    }

    if slot_dsp_changed {
        app.ensure_editable_slot();
        let s = &mut app.slots[app.active_slot];
        s.preamp_db = pre;
        s.balance_db = bal;
        s.soft_clip = clip;
    }
    if peq_toggle_changed || slot_dsp_changed || global_dsp_changed {
        let s = &app.slots[app.active_slot];
        app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
        app.flash_dirty = true;
    }

    show_level_jump_banner(app, ui);

    if let Some(st) = &app.hw_status {
        if app.usb_streaming && !st.is_dsd && st.sample_rate_hz >= 705_600 && app.peq_enabled {
            ui.colored_label(warn_col(), "Warning: 768 kHz with many bands may crackle");
        }
    }

    // Dynamic vertical scaling across 720p / 768p / 1080p / 2K / 4K / 21:9
    let rem_h = ui.available_height();
    let (knob_hz, knob_db, knob_q, strip_gap_y, strip_pad_y, below_graph_h) = if rem_h < 540.0 {
        (30.0_f32, 36.0_f32, 28.0_f32, 3.0_f32, 4.0_f32, 308.0_f32)
    } else if rem_h < 760.0 {
        (36.0_f32, 44.0_f32, 34.0_f32, 4.0_f32, 5.0_f32, 346.0_f32)
    } else {
        (40.0_f32, 48.0_f32, 38.0_f32, 6.0_f32, 6.0_f32, 378.0_f32)
    };
    let graph_h = (rem_h - below_graph_h).clamp(135.0, 500.0);

    ui.add_space(6.0);
    draw_eq_graph(app, ui, graph_h);
    ui.add_space(6.0);

    // Dynamic horizontal knob strip (adapts cleanly to 3 / 5 / 7 / 10 active bands & ultrawide)
    let vis = app.visible_bands.clamp(1, NUM_BANDS);
    let avail_w = ui.available_width();
    let card_w = ((avail_w - (vis.saturating_sub(1) as f32) * 8.0) / (vis as f32) - 12.0).clamp(74.0, 220.0);

    egui::ScrollArea::horizontal().id_salt("eq_strip_scroll").show(ui, |ui| {
        let mut updates: Vec<(usize, PeqBand, bool)> = Vec::new();
        let mut any_knob_drag_stopped = false;
        let mut bands_copy = app.slots[app.active_slot].bands;
        ui.horizontal_top(|ui| {
            let nav_id = egui::Id::new("peq_kbd_req");
            let req_nav: Option<(usize, u8)> = ui.ctx().data_mut(|d| d.remove_temp::<(usize, u8)>(nav_id));
            let mut next_nav: Option<(usize, u8)> = None;

            for (i, b) in bands_copy.iter_mut().enumerate().take(vis) {
                let mut changed = false;
                let mut dragging = false;
                let active = app.peq_enabled && b.kind != BandType::Bypass;
                let is_focused = app.dragging_band == Some(i) || req_nav.map(|(bi, _)| bi == i).unwrap_or(false);

                egui::Frame::none()
                    .fill(crate::theme::surface())
                    .stroke(Stroke::new(1.0_f32, if is_focused { crate::theme::accent() } else { crate::theme::hairline() }))
                    .rounding(Rounding::same(2.0))
                    .inner_margin(egui::Margin::symmetric(5.0, strip_pad_y))
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.spacing_mut().item_spacing.y = strip_gap_y;
                        ui.vertical_centered(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("B{}", i + 1))
                                        .strong()
                                        .color(if is_focused { crate::theme::accent_on_surface() } else { crate::theme::text_on_surface() }),
                                );
                                let ch_lbl = match b.ch { 1 => "L", 2 => "R", 3 => "M", 4 => "S", _ => "ST" };
                                if ui.small_button(ch_lbl).on_hover_text("Cycle channel: ST (Both) / L / R / M (Mid) / S (Side)").clicked() {
                                    b.ch = (b.ch + 1) % 5;
                                    changed = true;
                                }
                                if ui.small_button("D").on_hover_text(format!("Reset B{} to default ({:.0} Hz, 0.0 dB, Q 1.41, ST)", i + 1, crate::peq::DEF_FREQS[i])).clicked() {
                                    *b = PeqBand {
                                        kind: BandType::Peak,
                                        ch: 0,
                                        freq_hz: crate::peq::DEF_FREQS[i],
                                        gain_db: 0.0,
                                        q: 1.41,
                                    };
                                    changed = true;
                                }
                            });

                            let short_lbl = match b.kind {
                                BandType::Bypass => "Off",
                                BandType::Peak => "Peak",
                                BandType::LowShelf => "LShf",
                                BandType::HighShelf => "HShf",
                                BandType::LowPass => "LPF",
                                BandType::HighPass => "HPF",
                            };
                            egui::ComboBox::from_id_salt(("bt", i))
                                .width((card_w - 6.0).max(62.0))
                                .selected_text(short_lbl)
                                .show_ui(ui, |ui| {
                                    for k in BandType::ALL {
                                        if ui.selectable_value(&mut b.kind, k, k.label()).changed() {
                                            changed = true;
                                        }
                                    }
                                });

                            let mut log_f = b.freq_hz.clamp(20.0, 20_000.0).log10();
                            let f_txt = if b.freq_hz >= 1000.0 {
                                format!("{:.1}k", b.freq_hz / 1000.0)
                            } else {
                                format!("{:.0}", b.freq_hz)
                            };
                            let default_f = crate::peq::DEF_FREQS[i];
                            let (f_resp, f_nav) = rotary_knob_ex(
                                ui,
                                &mut log_f,
                                20.0_f32.log10()..=20_000.0_f32.log10(),
                                default_f.log10(),
                                knob_hz,
                                "Hz",
                                &f_txt,
                                active,
                                true,
                                10.0,
                                req_nav == Some((i, 0)),
                            );
                            if f_resp.changed() {
                                b.freq_hz = 10.0_f32.powf(log_f).round().clamp(20.0, 20_000.0);
                                changed = true;
                            }
                            if f_resp.dragged() {
                                dragging = true;
                            }
                            if f_resp.drag_stopped() {
                                any_knob_drag_stopped = true;
                            }
                            match f_nav {
                                KnobNavEvent::NextField => next_nav = Some((i, 1)),
                                KnobNavEvent::PrevField => next_nav = Some(((i + vis - 1) % vis, 2)),
                                KnobNavEvent::NextBand => next_nav = Some(((i + 1) % vis, 0)),
                                KnobNavEvent::PrevBand => next_nav = Some(((i + vis - 1) % vis, 0)),
                                KnobNavEvent::None => {}
                            }

                            let g_txt = format!("{:+.1}", b.gain_db);
                            let (g_resp, g_nav) = rotary_knob_ex(
                                ui,
                                &mut b.gain_db,
                                -15.0..=15.0,
                                0.0,
                                knob_db,
                                "dB",
                                &g_txt,
                                active,
                                false,
                                0.5,
                                req_nav == Some((i, 1)),
                            );
                            if g_resp.changed() {
                                b.gain_db = (b.gain_db * 10.0).round() / 10.0;
                                changed = true;
                            }
                            if g_resp.dragged() {
                                dragging = true;
                            }
                            if g_resp.drag_stopped() {
                                any_knob_drag_stopped = true;
                            }
                            match g_nav {
                                KnobNavEvent::NextField => next_nav = Some((i, 2)),
                                KnobNavEvent::PrevField => next_nav = Some((i, 0)),
                                KnobNavEvent::NextBand => next_nav = Some(((i + 1) % vis, 1)),
                                KnobNavEvent::PrevBand => next_nav = Some(((i + vis - 1) % vis, 1)),
                                KnobNavEvent::None => {}
                            }

                            let q_txt = format!("{:.2}", b.q);
                            let (q_resp, q_nav) = rotary_knob_ex(
                                ui,
                                &mut b.q,
                                0.2..=12.0,
                                1.41,
                                knob_q,
                                "Q",
                                &q_txt,
                                active,
                                false,
                                0.1,
                                req_nav == Some((i, 2)),
                            );
                            if q_resp.changed() {
                                b.q = (b.q * 100.0).round() / 100.0;
                                changed = true;
                            }
                            if q_resp.dragged() {
                                dragging = true;
                            }
                            if q_resp.drag_stopped() {
                                any_knob_drag_stopped = true;
                            }
                            match q_nav {
                                KnobNavEvent::NextField => next_nav = Some(((i + 1) % vis, 0)),
                                KnobNavEvent::PrevField => next_nav = Some((i, 1)),
                                KnobNavEvent::NextBand => next_nav = Some(((i + 1) % vis, 2)),
                                KnobNavEvent::PrevBand => next_nav = Some(((i + vis - 1) % vis, 2)),
                                KnobNavEvent::None => {}
                            }
                        });
                    });

                if changed {
                    updates.push((i, *b, !dragging));
                }
            }
            if let Some(target) = next_nav {
                ui.ctx().data_mut(|d| d.insert_temp(nav_id, target));
                ui.ctx().request_repaint();
            }
        });

        if !updates.is_empty() {
            app.ensure_editable_slot();
            for (i, band, immediate) in updates {
                app.slots[app.active_slot].bands[i] = band;
                app.send_peq_band_throttled(i, band, immediate);
            }
        }
        if any_knob_drag_stopped {
            app.flush_pending_drag_band();
        }
    });

    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(egui::RichText::new("Preset File").color(crate::theme::dim()));
        ui.add(egui::TextEdit::singleline(&mut app.preset_name_input).desired_width(120.0));
        if ui.button("Save").clicked() {
            let path = OpenKs01App::preset_file_path(&app.preset_name_input);
            let _ = std::fs::create_dir_all(PRESETS_DIR);
            let mut to_save = app.slots[app.active_slot].clone();
            let trimmed = app.preset_name_input.trim();
            if !trimmed.is_empty() {
                to_save.name = trimmed.to_string();
            }
            match std::fs::write(&path, serialize_preset(&to_save)) {
                Ok(_) => {
                    app.export_notice = format!("Saved {}", path.display());
                    app.selected_saved_preset = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string());
                    app.refresh_saved_presets();
                }
                Err(e) => app.export_notice = format!("Save failed: {e}"),
            }
        }

        let load_lbl = app.selected_saved_preset.as_deref().unwrap_or("Load...");
        let mut to_load = None;
        egui::ComboBox::from_id_salt("load_preset_combo")
            .width(136.0)
            .selected_text(load_lbl)
            .show_ui(ui, |ui| {
                for name in &app.saved_presets {
                    if ui.selectable_label(app.selected_saved_preset.as_deref() == Some(name.as_str()), name).clicked() {
                        to_load = Some(name.clone());
                    }
                }
            });
        if let Some(name) = to_load {
            let path = OpenKs01App::preset_file_path(&name);
            match std::fs::read_to_string(&path).ok().and_then(|t| parse_preset(&t)) {
                Some(loaded) => {
                    let trim = if app.hid.is_connected() {
                        app.hw_status.as_ref().and_then(|s| s.auto_trim_db)
                    } else {
                        None
                    };
                    let cur_pre = app.slots[app.active_slot].preamp_db;
                    let act = format!("Loading preset '{name}'");
                    if let Some(reason) = preamp_transition_confirm_reason(
                        &act,
                        app.peq_enabled,
                        cur_pre,
                        app.auto_headroom,
                        trim,
                        loaded.preamp_db,
                    ) {
                        app.confirm_level_jump = Some(LevelJumpConfirm::LoadPreset {
                            name,
                            loaded,
                            path_display: path.display().to_string(),
                            reason,
                        });
                    } else {
                        app.ensure_editable_slot();
                        app.slots[app.active_slot] = loaded;
                        app.preset_name_input = name.clone();
                        app.selected_saved_preset = Some(name);
                        app.confirm_level_jump = None;
                        app.sync_active_slot();
                        app.export_notice = format!("Loaded into Slot {} ({})", app.active_slot + 1, path.display());
                    }
                }
                None => app.export_notice = format!("Parse failed: {}", path.display()),
            }
        }

        if app.confirm_flatten {
            ui.colored_label(warn_col(), "Reset all bands to 0 dB?");
            if ui.button(egui::RichText::new("Yes, Flatten").color(danger_on_surface())).clicked() {
                app.confirm_flatten = false;
                app.ensure_editable_slot();
                let s = &mut app.slots[app.active_slot];
                s.preamp_db = 0.0;
                s.bands = flat_bands();
                app.sync_active_slot();
                app.export_notice = format!("Reset Slot {} to Flat 0 dB.", app.active_slot + 1);
            }
            if ui.button("Cancel").clicked() {
                app.confirm_flatten = false;
            }
        } else if ui.button("Flatten").on_hover_text("Zero all bands & preamp to 0.0 dB (asks confirmation)").clicked() {
            app.confirm_flatten = true;
        }

        ui.separator();
        if ui
            .button("Import APO...")
            .on_hover_text("Load Equalizer APO / Squiglink / AutoEQ .txt file")
            .clicked()
        {
            if let Some(p) = browse_apo_file() {
                match std::fs::read_to_string(&p) {
                    Ok(txt) => {
                        let name = std::path::Path::new(&p)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("APO")
                            .to_string();
                        match crate::peq::parse_equalizer_apo(&txt) {
                            Ok((preamp_db, _, _)) => {
                                let trim = if app.hid.is_connected() {
                                    app.hw_status.as_ref().and_then(|s| s.auto_trim_db)
                                } else {
                                    None
                                };
                                let cur_pre = app.slots[app.active_slot].preamp_db;
                                let act = format!("Importing APO '{name}'");
                                if let Some(reason) = preamp_transition_confirm_reason(
                                    &act,
                                    app.peq_enabled,
                                    cur_pre,
                                    app.auto_headroom,
                                    trim,
                                    preamp_db,
                                ) {
                                    app.confirm_level_jump = Some(LevelJumpConfirm::ImportApo {
                                        text: txt,
                                        label: name,
                                        reason,
                                    });
                                } else {
                                    app.apply_apo_import(&txt, &name);
                                }
                            }
                            Err(e) => app.export_notice = format!("Import failed: {e}"),
                        }
                    }
                    Err(e) => app.export_notice = format!("Read failed: {e}"),
                }
            }
        }
        if ui
            .button("Paste APO")
            .on_hover_text("Paste Squiglink / AutoEQ filter text from clipboard")
            .clicked()
        {
            match read_clipboard_text() {
                Some(txt) => match crate::peq::parse_equalizer_apo(&txt) {
                    Ok((preamp_db, _, _)) => {
                        let trim = if app.hid.is_connected() {
                            app.hw_status.as_ref().and_then(|s| s.auto_trim_db)
                        } else {
                            None
                        };
                        let cur_pre = app.slots[app.active_slot].preamp_db;
                        if let Some(reason) = preamp_transition_confirm_reason(
                            "Pasting APO",
                            app.peq_enabled,
                            cur_pre,
                            app.auto_headroom,
                            trim,
                            preamp_db,
                        ) {
                            app.confirm_level_jump = Some(LevelJumpConfirm::ImportApo {
                                text: txt,
                                label: "clipboard".to_string(),
                                reason,
                            });
                        } else {
                            app.apply_apo_import(&txt, "clipboard");
                        }
                    }
                    Err(e) => app.export_notice = format!("Import failed: {e}"),
                },
                None => app.export_notice = "Clipboard is empty.".to_string(),
            }
        }
        let slot = &app.slots[app.active_slot];
        if ui.button("Copy APO").clicked() {
            ui.ctx().copy_text(export_equalizer_apo(&slot.bands, slot.preamp_db));
            app.export_notice = "Copied Equalizer APO config.".to_string();
        }
        if ui.button("Save APO").clicked() {
            let txt = export_equalizer_apo(&slot.bands, slot.preamp_db);
            app.export_notice = match std::fs::write("openks01_apo.txt", txt) {
                Ok(_) => "Saved openks01_apo.txt".to_string(),
                Err(e) => format!("Save failed: {e}"),
            };
        }
        if ui.button("Save Wavelet").clicked() {
            let txt = export_wavelet_graphic_eq(&slot.bands, slot.preamp_db);
            app.export_notice = match std::fs::write("openks01_wavelet.txt", txt) {
                Ok(_) => "Saved openks01_wavelet.txt".to_string(),
                Err(e) => format!("Save failed: {e}"),
            };
        }
        if !app.export_notice.is_empty() {
            ui.colored_label(ok_col(), &app.export_notice);
        }
    });
}
