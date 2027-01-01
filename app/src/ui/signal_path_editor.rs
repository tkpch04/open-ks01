use crate::app::OpenKs01App;
use crate::audio_win::{set_endpoint_mute, set_endpoint_volume};
use crate::peq::{BandType, PeqBand, DEF_FREQS, NUM_BANDS};
use crate::theme;
use crate::ui::controls::{
    precision_slider, precision_slider_ex, preamp_raise_confirm_reason,
    preamp_transition_confirm_reason, vertical_fader, LevelJumpConfirm, SliderOpts,
};
use crate::ui::eq_graph::draw_eq_graph;
use crate::ui::knobs::rotary_knob_ex;
use crate::ui::signal_path_tab::{DspAction, StationId, DAC_FILTERS, XF_LABELS};
use crate::ui::signal_path_visuals::{
    draw_crossfeed_visual_ex, draw_dynamics_visual, draw_gr_history_visual, draw_loudness_visual,
    draw_os_peak_meter, draw_width_visual,
};
use eframe::egui::{self, Rounding, Sense, Stroke, Vec2};

fn fmt_rate(hz: u32) -> String {
    if hz == 0 {
        "unknown".to_string()
    } else if hz % 1000 == 0 {
        format!("{} kHz", hz / 1000)
    } else {
        format!("{:.1} kHz", hz as f32 / 1000.0)
    }
}

pub fn show_editor(
    app: &mut OpenKs01App,
    ui: &mut egui::Ui,
    station: StationId,
    panel_h: f32,
    pending_action: &mut Option<DspAction>,
    close_requested: &mut bool,
) {
    let connected = app.hid.is_connected();
    let hw = if connected { app.hw_status.clone() } else { None };
    let is_dsd = hw.as_ref().map(|s| s.is_dsd).unwrap_or(false);

    let frame = egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(3.0))
        .inner_margin(egui::Margin::same(12.0));

    frame.show(ui, |ui| {
        ui.set_min_height((panel_h - 24.0).max(200.0));
        ui.set_width(ui.available_width());

        // Editor header bar
        ui.horizontal(|ui| {
            let (title, subtitle) = match station {
                StationId::OsOutput => ("OS Output", "Windows endpoint volume & mute"),
                StationId::Usb => ("USB UAC2", "Read-only stream telemetry"),
                StationId::Width => ("Stereo Width", "M/S stereo spread (0% Mono - 100% Off - 200% Wide)"),
                StationId::PreampBal => ("Preamp + Bal", "Shared PEQ On switch | Double-click or type >= +1.5 dB asks confirmation"),
                StationId::Peq => ("Parametric EQ", "Drag nodes | 2x-click = 0 dB | Scroll = Q | Click value to type exact"),
                StationId::Loudness => ("Loudness", "ISO 226 dynamic 90 Hz / 8 kHz shelves"),
                StationId::Crossfeed => ("Spatial", "Settings: BS2B crossfeed, Mono-Maker, polarity & micro delay"),
                StationId::SoftClip => ("Dynamics", "Compressor, Brickwall Limiter, Soft Clip, Analog Color & Dynamic EQ"),
                StationId::Dac => ("ES9038Q2M DAC", "Digital filter & DPLL bandwidth"),
                StationId::Output => ("Output", "Read-only analog output summary"),
            };
            ui.label(egui::RichText::new(title).size(15.0).strong().color(theme::text_on_surface()));
            ui.separator();
            ui.label(egui::RichText::new(subtitle).size(12.0).color(theme::dim_on_surface()));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let _ = close_requested;
                // Stage power toggle inside header where applicable
                let toggle_info = match station {
                    StationId::Width => Some(("Width", app.stereo_width_pct != 100 && !is_dsd, DspAction::ToggleWidth)),
                    StationId::PreampBal | StationId::Peq => Some(("PEQ On", app.peq_enabled && !is_dsd, DspAction::TogglePeqShared)),
                    StationId::Loudness => Some(("Loudness", app.loudness_pct > 0 && !is_dsd, DspAction::ToggleLoudness)),
                    StationId::Crossfeed => Some(("Crossfeed", app.crossfeed > 0 && !is_dsd, DspAction::ToggleCrossfeed)),
                    StationId::SoftClip => Some(("Soft Clip", app.slots[app.active_slot].soft_clip && !is_dsd, DspAction::ToggleSoftClip)),
                    _ => None,
                };
                if let Some((lbl, is_on, act)) = toggle_info {
                    let txt = format!("{lbl}: {}", if is_on { "ON" } else { "OFF" });
                    let btn = egui::Button::new(
                        egui::RichText::new(txt)
                            .size(12.0)
                            .strong()
                            .color(if is_on { theme::accent_on_fill_surface() } else { theme::text_on_surface() }),
                    )
                    .fill(if is_on { theme::accent_fill() } else { theme::surface() })
                    .stroke(Stroke::new(1.0_f32, if is_on { theme::accent() } else { theme::hairline() }))
                    .rounding(Rounding::same(2.0));
                    if ui.add_enabled(!is_dsd, btn).clicked() {
                        *pending_action = Some(act);
                    }
                }
            });
        });

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(8.0);

        match station {
            StationId::Peq => show_peq_editor(app, ui, panel_h),
            StationId::PreampBal => show_preamp_bal_editor(app, ui, hw.as_ref().and_then(|s| s.auto_trim_db), panel_h),
            StationId::Width => show_width_editor(app, ui, is_dsd),
            StationId::Loudness => show_loudness_editor(app, ui, hw.as_ref().map(|s| s.last_atten), is_dsd),
            StationId::Crossfeed => show_crossfeed_editor(app, ui, is_dsd),
            StationId::SoftClip => show_softclip_editor(app, ui, is_dsd),
            StationId::Dac => show_dac_editor(app, ui, hw.as_ref()),
            StationId::OsOutput => show_os_output_editor(app, ui),
            StationId::Usb => show_usb_readonly(app, ui, hw.as_ref()),
            StationId::Output => show_output_readonly(app, ui, hw.as_ref()),
        }
    });
}

fn show_peq_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, panel_h: f32) {
    let vis = app.visible_bands.clamp(1, NUM_BANDS);
    if app.selected_eq_band >= vis {
        app.selected_eq_band = 0;
    }

    // Cap EQ graph at ~55% of editor panel height so band controls get a clean bordered block below
    let graph_h = (panel_h * 0.55).clamp(160.0, 440.0);
    draw_eq_graph(app, ui, graph_h);
    ui.add_space(8.0);

    // Compact band selector row
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Band").size(12.0).color(theme::dim_on_surface()));
        let slot = &app.slots[app.active_slot];
        for i in 0..vis {
            let b = slot.bands[i];
            let sel = app.selected_eq_band == i;
            let ch_tag = match b.ch { 1 => "L", 2 => "R", _ => "" };
            let lbl = if ch_tag.is_empty() { format!("B{}", i + 1) } else { format!("B{}{ch_tag}", i + 1) };
            let active = b.kind != BandType::Bypass && (matches!(b.kind, BandType::LowPass | BandType::HighPass) || b.gain_db.abs() >= 0.05);
            let txt_col = if sel {
                theme::accent_on_fill_surface()
            } else if active {
                theme::text_on_surface()
            } else {
                theme::dim_on_surface()
            };
            let btn = egui::Button::new(egui::RichText::new(lbl).size(12.0).color(txt_col))
                .fill(if sel { theme::accent_fill() } else { theme::surface() })
                .stroke(Stroke::new(1.0_f32, if sel { theme::accent() } else { theme::hairline() }))
                .rounding(Rounding::same(2.0));
            if ui.add(btn).clicked() {
                app.selected_eq_band = i;
            }
        }
        ui.separator();
        ui.checkbox(&mut app.rta_enabled, "RTA")
            .on_hover_text("Real-time WASAPI loopback input spectrum (before KS01 DSP)");
        if app.rta_enabled {
            ui.checkbox(&mut app.rta_show_predicted, "Predicted")
                .on_hover_text("Overlay input spectrum + computed EQ and preamp response");
        }
        ui.separator();
        let cur_slot = app.active_slot;
        let mut pick_slot = cur_slot;
        egui::ComboBox::from_id_salt("sp_peq_slot_sel")
            .selected_text(format!("Slot {}: {}", cur_slot + 1, app.slots[cur_slot].name))
            .width(170.0)
            .show_ui(ui, |ui| {
                for s in 0..app.slots.len() {
                    let lbl = format!("Slot {}: {}", s + 1, app.slots[s].name);
                    ui.selectable_value(&mut pick_slot, s, lbl);
                }
            });
        if pick_slot != cur_slot {
            let cur = &app.slots[cur_slot];
            let target = &app.slots[pick_slot];
            let trim = app.hw_status.as_ref().and_then(|st| st.auto_trim_db);
            if let Some(reason) = preamp_transition_confirm_reason(
                &format!("Switching to Slot {}", pick_slot + 1),
                app.peq_enabled,
                cur.preamp_db,
                app.auto_headroom,
                trim,
                target.preamp_db,
            ) {
                app.confirm_level_jump = Some(LevelJumpConfirm::SwitchSlot {
                    slot: pick_slot,
                    reason,
                });
            } else {
                app.confirm_level_jump = None;
                app.active_slot = pick_slot;
                app.slot_rename_buf = app.slots[pick_slot].name.clone();
                app.hid.switch_preset_slot(pick_slot);
                app.sync_active_slot();
            }
        }
    });

    ui.add_space(8.0);

    // Selected band controls reusing rotary_knob + click-to-type exact values
    let idx = app.selected_eq_band;
    let mut b = app.slots[app.active_slot].bands[idx];
    let mut changed = false;
    let mut knob_dragged = false;
    let mut knob_drag_stopped = false;
    let active = app.peq_enabled && b.kind != BandType::Bypass;

    egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            let bw = ui.available_width();
            let group_w = 240.0 + 24.0 + 3.0 * 96.0 + 24.0;
            let left_pad = ((bw - group_w) * 0.5).max(0.0);
            ui.set_min_height((ui.available_height() - 4.0).max(118.0));
            ui.horizontal(|ui| {
                if left_pad > 0.0 {
                    ui.add_space(left_pad);
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;

        // Type, Channel, Reset to default
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(format!("Band B{}", idx + 1)).size(13.0).strong().color(theme::text_on_surface()));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Type").size(12.0).color(theme::dim_on_surface()));
                egui::ComboBox::from_id_salt(("sp_ed_bt", idx))
                    .width(104.0)
                    .selected_text(b.kind.label())
                    .show_ui(ui, |ui| {
                        for k in BandType::ALL {
                            if ui.selectable_value(&mut b.kind, k, k.label()).changed() {
                                changed = true;
                            }
                        }
                    });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Channel").size(12.0).color(theme::dim_on_surface()));
                for (ch_id, lbl) in [(0u8, "ST"), (1u8, "L"), (2u8, "R"), (3u8, "M"), (4u8, "S")] {
                    let sel = b.ch == ch_id;
                    let btn = egui::Button::new(
                        egui::RichText::new(lbl)
                            .size(12.0)
                            .color(if sel { theme::accent_on_fill_surface() } else { theme::text_on_surface() }),
                    )
                    .fill(if sel { theme::accent_fill() } else { theme::surface() })
                    .stroke(Stroke::new(1.0_f32, if sel { theme::accent() } else { theme::hairline() }))
                    .rounding(Rounding::same(2.0));
                    if ui.add(btn).clicked() && !sel {
                        b.ch = ch_id;
                        changed = true;
                    }
                }
                if ui
                    .button(egui::RichText::new("Default").size(12.0))
                    .on_hover_text(format!("Reset B{} to {:.0} Hz, 0.0 dB, Q 1.41, ST", idx + 1, DEF_FREQS[idx]))
                    .clicked()
                {
                    b = PeqBand {
                        kind: BandType::Peak,
                        ch: 0,
                        freq_hz: DEF_FREQS[idx],
                        gain_db: 0.0,
                        q: 1.41,
                    };
                    changed = true;
                }
            });
        });

        ui.separator();

        // All three primary knobs (72 px): Freq, Gain, Q — single click-to-type value
        ui.allocate_ui(Vec2::new(96.0, 114.0), |ui| {
            ui.vertical_centered(|ui| {
                let mut log_f = b.freq_hz.clamp(20.0, 20_000.0).log10();
                let f_txt = if b.freq_hz >= 1000.0 {
                    format!("{:.2} kHz", b.freq_hz / 1000.0)
                } else {
                    format!("{:.0} Hz", b.freq_hz)
                };
                let (f_resp, _) = rotary_knob_ex(
                    ui,
                    &mut log_f,
                    20.0_f32.log10()..=20_000.0_f32.log10(),
                    DEF_FREQS[idx].log10(),
                    72.0,
                    "Freq",
                    &f_txt,
                    active,
                    true,
                    1.0,
                    false,
                );
                if f_resp.changed() {
                    b.freq_hz = 10.0_f32.powf(log_f).round().clamp(20.0, 20_000.0);
                    changed = true;
                }
                if f_resp.dragged() { knob_dragged = true; }
                if f_resp.drag_stopped() { knob_drag_stopped = true; }
            });
        });

        ui.allocate_ui(Vec2::new(96.0, 114.0), |ui| {
            ui.vertical_centered(|ui| {
                let g_txt = format!("{:+.1} dB", b.gain_db);
                let (g_resp, _) = rotary_knob_ex(
                    ui,
                    &mut b.gain_db,
                    -15.0..=15.0,
                    0.0,
                    72.0,
                    "Gain",
                    &g_txt,
                    active,
                    false,
                    0.1,
                    false,
                );
                if g_resp.changed() {
                    b.gain_db = (b.gain_db * 10.0).round() / 10.0;
                    changed = true;
                }
                if g_resp.dragged() { knob_dragged = true; }
                if g_resp.drag_stopped() { knob_drag_stopped = true; }
            });
        });

        ui.allocate_ui(Vec2::new(96.0, 114.0), |ui| {
            ui.vertical_centered(|ui| {
                let q_txt = format!("{:.2}", b.q);
                let (q_resp, _) = rotary_knob_ex(
                    ui,
                    &mut b.q,
                    0.2..=12.0,
                    1.41,
                    72.0,
                    "Q",
                    &q_txt,
                    active,
                    false,
                    0.01,
                    false,
                );
                if q_resp.changed() {
                    b.q = (b.q * 100.0).round() / 100.0;
                    changed = true;
                }
                if q_resp.dragged() { knob_dragged = true; }
                if q_resp.drag_stopped() { knob_drag_stopped = true; }
            });
        });
                });
            });
        });

    if changed {
        app.ensure_editable_slot();
        app.slots[app.active_slot].bands[idx] = b;
        app.send_peq_band_throttled(idx, b, !knob_dragged);
    }
    if knob_drag_stopped {
        app.flush_pending_drag_band();
    }
}

fn show_preamp_bal_editor(
    app: &mut OpenKs01App,
    ui: &mut egui::Ui,
    auto_trim_db: Option<f32>,
    panel_h: f32,
) {
    let mut pre = app.slots[app.active_slot].preamp_db;
    let mut bal = app.slots[app.active_slot].balance_db;
    let mut slot_changed = false;
    let mut global_changed = false;

    egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::symmetric(18.0, 14.0))
        .show(ui, |ui| {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 28.0;

        // Left: Vertical studio console fader for Preamp (fixed width column so Balance sits cleanly beside it)
        let fader_h = (panel_h - 160.0).clamp(150.0, 250.0);
        ui.allocate_ui(Vec2::new(118.0, fader_h + 64.0), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Preamp (dB)").size(13.0).strong().color(theme::text_on_surface()));
                ui.add_space(6.0);
                let marker = if app.auto_headroom { auto_trim_db } else { None };
                let (drag_changed, direct_jump) = vertical_fader(
                    ui,
                    ui.id().with("sp_preamp_vfader"),
                    &mut pre,
                    -15.0..=6.0,
                    0.0,
                    0.1,
                    fader_h,
                    0.4,
                    marker,
                    |v| format!("{v:+.1} dB"),
                );
                if drag_changed {
                    slot_changed = true;
                    app.confirm_level_jump = None;
                }
                if let Some(target_db) = direct_jump {
                    if let Some(reason) = preamp_raise_confirm_reason(pre, target_db) {
                        app.confirm_level_jump = Some(LevelJumpConfirm::PreampRaise {
                            target_db,
                            reason,
                        });
                    } else {
                        pre = target_db;
                        slot_changed = true;
                        app.confirm_level_jump = None;
                    }
                }
            });
        });

        ui.separator();

        // Right: Balance slider + Auto-Headroom telemetry
        ui.vertical(|ui| {
            ui.label(egui::RichText::new("L / R Balance").size(13.0).strong().color(theme::text_on_surface()));
            ui.add_space(8.0);
            let bal_w = (ui.available_width() - 120.0).clamp(220.0, 420.0);
            let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
            if precision_slider_ex(ui, &mut bal, -30.0..=30.0, 0.0, 0.5, bal_w, 1.5, true, opts, |v| {
                if v <= -29.5 {
                    "L only".to_string()
                } else if v >= 29.5 {
                    "R only".to_string()
                } else {
                    format!("{v:+.1} dB")
                }
            })
            .changed()
            {
                slot_changed = true;
            }

            ui.add_space(16.0);
            ui.label(egui::RichText::new("Auto-Headroom").size(13.0).strong().color(theme::text_on_surface()));
            ui.add_space(6.0);
            if ui.checkbox(&mut app.auto_headroom, "Auto-Headroom (trims peak PEQ boost)").changed() {
                global_changed = true;
            }
            let trim_txt = if !app.auto_headroom {
                "Auto-HR: Off".to_string()
            } else if let Some(t) = auto_trim_db {
                format!("Live firmware trim: {t:+.1} dB (from GET_STATUS)")
            } else {
                "Live firmware trim: unknown".to_string()
            };
            ui.label(egui::RichText::new(trim_txt).size(12.0).color(theme::dim_on_surface()));
        });
    });
    });

    if slot_changed {
        app.ensure_editable_slot();
        let s = &mut app.slots[app.active_slot];
        s.preamp_db = pre;
        s.balance_db = bal;
    }
    if slot_changed || global_changed {
        let s = &app.slots[app.active_slot];
        app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
        app.flash_dirty = true;
    }
}

fn show_width_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, is_dsd: bool) {
    let avail_w = ui.available_width().max(320.0);
    let avail_h = ui.available_height().max(260.0);
    let vis_h = (avail_h * 0.50).clamp(150.0, 280.0);
    let vis_w = (vis_h * 1.78).min(avail_w.min(960.0));
    let pad = ((avail_w - vis_w) * 0.5).max(0.0);

    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if pad > 0.0 { ui.add_space(pad); }
            let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, vis_h), Sense::hover());
            draw_width_visual(&ui.painter_at(rect), rect, app.stereo_width_pct, is_dsd || app.stereo_width_pct == 100);
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if pad > 0.0 { ui.add_space(pad); }
            egui::Frame::none()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0_f32, theme::hairline()))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                .show(ui, |ui| {
                    ui.set_width((vis_w - 30.0).max(240.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Stereo Width (Settings)").size(12.0).strong().color(theme::text_on_surface()));
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("0% Mono | 100% Bypass | 200% Wide M/S").size(11.0).color(theme::dim_on_surface()));
                    });
                    ui.add_space(8.0);
                    let mut wf = app.stereo_width_pct as f32;
                    let txt = format!("{:.0}%", wf);
                    let mut changed = false;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        let r = rotary_knob_ex(ui, &mut wf, 0.0..=200.0, 100.0, 72.0, "Width", &txt, !is_dsd && app.stereo_width_pct != 100, false, 1.0, false).0;
                        if r.changed() {
                            app.stereo_width_pct = wf.round().clamp(0.0, 200.0) as u8;
                            changed = true;
                        }
                        ui.vertical(|ui| {
                            ui.add_space(24.0);
                            let sw = (ui.available_width() - 90.0).clamp(160.0, 380.0);
                            let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
                            let sr = precision_slider_ex(ui, &mut wf, 0.0..=200.0, 100.0, 1.0, sw, 7.0, true, opts, |v| format!("{v:.0}%"));
                            if sr.changed() {
                                app.stereo_width_pct = wf.round().clamp(0.0, 200.0) as u8;
                                changed = true;
                            }
                        });
                    });
                    if changed && app.last_drag_send.elapsed() >= std::time::Duration::from_millis(35) {
                        app.last_drag_send = std::time::Instant::now();
                        app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                        app.flash_dirty = true;
                    }
                });
        });
    });
}

fn show_loudness_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, last_atten: Option<u8>, is_dsd: bool) {
    let avail_w = ui.available_width().max(320.0);
    let avail_h = ui.available_height().max(260.0);
    let vis_h = (avail_h * 0.50).clamp(150.0, 280.0);
    let vis_w = (vis_h * 1.78).min(avail_w.min(960.0));
    let pad = ((avail_w - vis_w) * 0.5).max(0.0);

    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if pad > 0.0 { ui.add_space(pad); }
            let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, vis_h), Sense::hover());
            draw_loudness_visual(&ui.painter_at(rect), rect, app.loudness_pct, last_atten, is_dsd || app.loudness_pct == 0);
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if pad > 0.0 { ui.add_space(pad); }
            egui::Frame::none()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0_f32, theme::hairline()))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                .show(ui, |ui| {
                    ui.set_width((vis_w - 30.0).max(240.0));
                    let att_txt = match last_atten {
                        Some(0) => "HW atten: 0.0 dB (boost scales to 0 dB at max)".to_string(),
                        Some(0xFF) => "HW atten: -INF (Muted)".to_string(),
                        Some(a) => format!("HW atten: -{:.1} dB (drives shelf boost)", a as f32 * 0.5),
                        None => "HW atten: unknown".to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("ISO 226 Loudness (Settings)").size(12.0).strong().color(theme::text_on_surface()));
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(att_txt).size(11.0).color(theme::dim_on_surface()));
                    });
                    ui.add_space(8.0);
                    let mut lf = app.loudness_pct as f32;
                    let txt = format!("{:.0}%", lf);
                    let mut changed = false;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        let r = rotary_knob_ex(ui, &mut lf, 0.0..=100.0, 0.0, 72.0, "Amount", &txt, !is_dsd && app.loudness_pct > 0, false, 1.0, false).0;
                        if r.changed() {
                            app.loudness_pct = lf.round().clamp(0.0, 100.0) as u8;
                            changed = true;
                        }
                        ui.vertical(|ui| {
                            ui.add_space(24.0);
                            let sw = (ui.available_width() - 90.0).clamp(160.0, 380.0);
                            let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
                            let sr = precision_slider_ex(ui, &mut lf, 0.0..=100.0, 0.0, 1.0, sw, 0.0, false, opts, |v| format!("{v:.0}%"));
                            if sr.changed() {
                                app.loudness_pct = lf.round().clamp(0.0, 100.0) as u8;
                                changed = true;
                            }
                        });
                    });
                    if changed && app.last_drag_send.elapsed() >= std::time::Duration::from_millis(35) {
                        app.last_drag_send = std::time::Instant::now();
                        app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                        app.flash_dirty = true;
                    }
                });
        });
    });
}

fn show_crossfeed_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, is_dsd: bool) {
    let mut changed = false;
    let avail_w = ui.available_width().max(320.0);
    let avail_h = ui.available_height().max(260.0);
    let vis_h = (avail_h * 0.50).clamp(150.0, 260.0);
    let vis_w = (vis_h * 2.4).min(avail_w.min(960.0));
    let pad = ((avail_w - vis_w) * 0.5).max(0.0);

    // Top row: capped & centered BS2B frequency response graph
    ui.horizontal(|ui| {
        if pad > 0.0 { ui.add_space(pad); }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, vis_h), Sense::hover());
        draw_crossfeed_visual_ex(
            &ui.painter_at(rect),
            rect,
            app.xfeed_feed_pct,
            app.xfeed_cutoff_hz,
            app.phase_flags,
            app.mono_maker_hz,
            app.delay_l_x10,
            app.delay_r_x10,
            is_dsd || (app.xfeed_feed_pct == 0 && app.phase_flags == 0 && app.mono_maker_hz == 0 && app.delay_l_x10 == 0 && app.delay_r_x10 == 0),
        );
    });

    ui.add_space(10.0);

    // Bottom row: bordered console strip controls (Crossfeed presets + rotary knobs + polarity toggles)
    ui.horizontal(|ui| {
        if pad > 0.0 { ui.add_space(pad); }
        egui::Frame::none()
            .fill(theme::surface())
            .stroke(Stroke::new(1.0_f32, theme::hairline()))
            .rounding(Rounding::same(4.0))
            .inner_margin(egui::Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.set_width((vis_w - 30.0).max(240.0));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;

        // Preset group
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(if app.xfeed_feed_pct == 0 {
                    "Crossfeed Off".to_string()
                } else {
                    format!("BS2B {}% @ {} Hz", app.xfeed_feed_pct, app.xfeed_cutoff_hz)
                })
                .size(16.0)
                .strong()
                .color(theme::text_on_surface()),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (i, lbl) in XF_LABELS.iter().enumerate() {
                    let preset_pct = [0u8, 25, 40, 55][i];
                    let sel = app.xfeed_feed_pct == preset_pct;
                    let btn = egui::Button::new(
                        egui::RichText::new(*lbl)
                            .size(12.0)
                            .color(if sel { theme::accent_on_fill_surface() } else { theme::text_on_surface() }),
                    )
                    .fill(if sel { theme::accent_fill() } else { theme::surface() })
                    .stroke(Stroke::new(1.0_f32, if sel { theme::accent() } else { theme::hairline() }))
                    .rounding(Rounding::same(2.0));
                    if ui.add(btn).clicked() && !sel {
                        app.xfeed_feed_pct = preset_pct;
                        app.crossfeed = i as u8;
                        changed = true;
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let mut inv_l = (app.phase_flags & 0x01) != 0;
                let mut inv_r = (app.phase_flags & 0x02) != 0;
                if ui.checkbox(&mut inv_l, "Invert L (180 deg)").changed() {
                    app.phase_flags = (app.phase_flags & !0x01) | u8::from(inv_l);
                    changed = true;
                }
                if ui.checkbox(&mut inv_r, "Invert R (180 deg)").changed() {
                    app.phase_flags = (app.phase_flags & !0x02) | (u8::from(inv_r) << 1);
                    changed = true;
                }
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("BS2B L<->R bleed, sub-bass Mono-Maker, polarity & 0.1 ms L/R align.")
                    .size(11.0)
                    .color(theme::dim_on_surface()),
            );
        });

        ui.separator();

        // Rotary knob bank
        let knob_sz = 54.0_f32;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;

            let mut feed = app.xfeed_feed_pct as f32;
            let txt = format!("{:.0}%", feed);
            if rotary_knob_ex(ui, &mut feed, 0.0..=100.0, 0.0, knob_sz, "Feed", &txt, app.xfeed_feed_pct > 0 && !is_dsd, false, 1.0, false).0.changed() {
                app.xfeed_feed_pct = feed.round() as u8;
                app.crossfeed = match app.xfeed_feed_pct {
                    0 => 0,
                    1..=30 => 1,
                    31..=48 => 2,
                    _ => 3,
                };
                changed = true;
            }

            let mut fc = app.xfeed_cutoff_hz as f32;
            let txt = format!("{:.0} Hz", fc);
            if rotary_knob_ex(ui, &mut fc, 300.0..=1200.0, 700.0, knob_sz, "Cutoff", &txt, app.xfeed_feed_pct > 0 && !is_dsd, false, 10.0, false).0.changed() {
                app.xfeed_cutoff_hz = fc.round() as u16;
                changed = true;
            }

            let mut mm = app.mono_maker_hz as f32;
            let txt = if app.mono_maker_hz < 40 { "Off".to_string() } else { format!("{} Hz", app.mono_maker_hz) };
            if rotary_knob_ex(ui, &mut mm, 0.0..=250.0, 0.0, knob_sz, "Mono-Maker", &txt, app.mono_maker_hz >= 40 && !is_dsd, false, 5.0, false).0.changed() {
                let v = mm.round() as u8;
                app.mono_maker_hz = if v < 40 { 0 } else { v };
                changed = true;
            }

            let mut dl = app.delay_l_x10 as f32 / 10.0;
            let txt = format!("{:.1} ms", dl);
            if rotary_knob_ex(ui, &mut dl, 0.0..=2.0, 0.0, knob_sz, "Delay L", &txt, app.delay_l_x10 > 0 && !is_dsd, false, 0.1, false).0.changed() {
                app.delay_l_x10 = (dl * 10.0).round() as u8;
                changed = true;
            }

            let mut dr = app.delay_r_x10 as f32 / 10.0;
            let txt = format!("{:.1} ms", dr);
            if rotary_knob_ex(ui, &mut dr, 0.0..=2.0, 0.0, knob_sz, "Delay R", &txt, app.delay_r_x10 > 0 && !is_dsd, false, 0.1, false).0.changed() {
                app.delay_r_x10 = (dr * 10.0).round() as u8;
                changed = true;
            }
        });
    });
            });
    });

    if changed {
        app.hid.set_spatial_dsp(
            app.xfeed_feed_pct,
            app.xfeed_cutoff_hz,
            app.phase_flags,
            app.mono_maker_hz,
            app.delay_l_x10,
            app.delay_r_x10,
        );
        app.flash_dirty = true;
    }
}

fn show_softclip_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, is_dsd: bool) {
    let mut clip = app.slots[app.active_slot].soft_clip;
    let softclip_gate_active = app.peq_enabled || app.loudness_pct > 0;
    let mut comp_changed = false;
    let mut fx_changed = false;
    let avail_w = ui.available_width().max(320.0);
    let avail_h = ui.available_height().max(260.0);

    // Exact block widths (no right_to_left inside knob rows!):
    // - 3-col single row fits when avail_w >= 1160 px (e.g. 1920x1080)
    // - 2-row compact layout at 1366x768 (shrink graph first, 56 px knobs)
    let gap = 10.0_f32;
    let three_col = avail_w >= 1160.0;
    let content_w = avail_w.min(1480.0);
    let sq_h = if three_col {
        (avail_h * 0.44).clamp(180.0, 290.0)
    } else {
        (avail_h * 0.30).clamp(132.0, 172.0)
    };
    let hist_w = (content_w - sq_h - gap).max(200.0);
    let knob_pri = if three_col { 72.0_f32 } else { 56.0_f32 };
    let knob_sec = 56.0_f32;

    let blk_frame = || {
        egui::Frame::none()
            .fill(theme::surface())
            .stroke(Stroke::new(1.0_f32, theme::hairline()))
            .rounding(Rounding::same(4.0))
            .inner_margin(egui::Margin::same(10.0))
    };
    let comp_act = app.comp_enabled && !is_dsd;
    let fx_act = app.color_mode != 0 && !is_dsd;
    let de_act = app.deess_enabled && !is_dsd;

    let draw_comp = |ui: &mut egui::Ui, bw: f32, app: &mut OpenKs01App, clip: &mut bool, comp_changed: &mut bool| {
        let iw = (bw - 22.0).max(220.0);
        blk_frame().show(ui, |ui| {
            ui.set_max_width(iw);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Compressor").size(12.0).strong().color(theme::text_on_surface()));
                ui.add_space(10.0);
                if ui.checkbox(&mut app.comp_enabled, "On").changed() {
                    *comp_changed = true;
                }
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut th = app.comp_thresh_x10 as f32 / 10.0;
                let txt = format!("{th:.1} dB");
                if rotary_knob_ex(ui, &mut th, -40.0..=0.0, -18.0, knob_pri, "Thresh", &txt, comp_act, false, 0.5, false).0.changed() {
                    app.comp_thresh_x10 = (th * 10.0).round() as i16;
                    *comp_changed = true;
                }
                let mut rat = app.comp_ratio_x10 as f32 / 10.0;
                let rtxt = if rat >= 19.9 { "inf:1".to_string() } else { format!("{rat:.1}:1") };
                if rotary_knob_ex(ui, &mut rat, 1.0..=20.0, 3.0, knob_pri, "Ratio", &rtxt, comp_act, false, 0.5, false).0.changed() {
                    app.comp_ratio_x10 = (rat * 10.0).round() as u8;
                    *comp_changed = true;
                }
                let mut atk = app.comp_attack_ms as f32;
                let txt = format!("{atk:.0} ms");
                if rotary_knob_ex(ui, &mut atk, 1.0..=100.0, 10.0, knob_sec, "Attack", &txt, comp_act, false, 1.0, false).0.changed() {
                    app.comp_attack_ms = atk.round() as u8;
                    *comp_changed = true;
                }
                let mut rel = app.comp_release_ms as f32;
                let txt = format!("{rel:.0} ms");
                if rotary_knob_ex(ui, &mut rel, 20.0..=500.0, 120.0, knob_sec, "Release", &txt, comp_act, false, 5.0, false).0.changed() {
                    app.comp_release_ms = rel.round() as u16;
                    *comp_changed = true;
                }
                let mut knee = app.comp_knee_db as f32;
                let txt = format!("{knee:.0} dB");
                if rotary_knob_ex(ui, &mut knee, 0.0..=12.0, 6.0, knob_sec, "Knee", &txt, comp_act, false, 1.0, false).0.changed() {
                    app.comp_knee_db = knee.round() as u8;
                    *comp_changed = true;
                }
                let mut mk = app.comp_makeup_x10 as f32 / 10.0;
                let txt = format!("+{mk:.1} dB");
                if rotary_knob_ex(ui, &mut mk, 0.0..=18.0, 0.0, knob_sec, "Makeup", &txt, comp_act, false, 0.5, false).0.changed() {
                    app.comp_makeup_x10 = (mk * 10.0).round() as u8;
                    *comp_changed = true;
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Brickwall Ceil").size(11.0).color(theme::dim_on_surface()));
                let mut ceil = app.limiter_ceil_x10 as f32 / 10.0;
                if precision_slider(ui, &mut ceil, -6.0..=0.0, -0.3, 0.1, 120.0, 0.0, false, |v| {
                    if v >= -0.05 { "Off".to_string() } else { format!("{v:.1}dB") }
                }).changed() {
                    app.limiter_ceil_x10 = (ceil * 10.0).round() as i8;
                    *comp_changed = true;
                }
                ui.add_space(8.0);
                let sc_lbl = if *clip && !softclip_gate_active {
                    "Soft Clip: On (idle - PEQ & Loudness off)"
                } else {
                    "Soft Clip (knee 0.95)"
                };
                if ui.checkbox(clip, sc_lbl).changed() {
                    app.ensure_editable_slot();
                    app.slots[app.active_slot].soft_clip = *clip;
                    let s = &app.slots[app.active_slot];
                    app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                    app.flash_dirty = true;
                }
            });
        });
    };

    let draw_color = |ui: &mut egui::Ui, bw: f32, app: &mut OpenKs01App, fx_changed: &mut bool| {
        let iw = (bw - 22.0).max(150.0);
        blk_frame().show(ui, |ui| {
            ui.set_max_width(iw);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Analog Color").size(12.0).strong().color(theme::text_on_surface()));
                ui.add_space(6.0);
                for (m, lbl) in [(0u8, "Off"), (1u8, "Tube"), (2u8, "Tape")] {
                    let sel = app.color_mode == m;
                    let btn = egui::Button::new(
                        egui::RichText::new(lbl)
                            .size(11.0)
                            .color(if sel { theme::accent_on_fill_surface() } else { theme::text_on_surface() }),
                    )
                    .fill(if sel { theme::accent_fill() } else { theme::surface() })
                    .stroke(Stroke::new(1.0_f32, if sel { theme::accent() } else { theme::hairline() }))
                    .rounding(Rounding::same(2.0));
                    if ui.add(btn).clicked() && !sel {
                        app.color_mode = m;
                        *fx_changed = true;
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut drv = app.color_drive_pct as f32;
                let txt = format!("{drv:.0}%");
                if rotary_knob_ex(ui, &mut drv, 0.0..=100.0, 25.0, knob_sec, "Drive", &txt, fx_act, false, 1.0, false).0.changed() {
                    app.color_drive_pct = drv.round() as u8;
                    *fx_changed = true;
                }
                let mut mix = app.color_mix_pct as f32;
                let txt = format!("{mix:.0}%");
                if rotary_knob_ex(ui, &mut mix, 0.0..=100.0, 50.0, knob_sec, "Mix", &txt, fx_act, false, 1.0, false).0.changed() {
                    app.color_mix_pct = mix.round() as u8;
                    *fx_changed = true;
                }
            });
        });
    };

    let draw_deess = |ui: &mut egui::Ui, bw: f32, app: &mut OpenKs01App, fx_changed: &mut bool| {
        let iw = (bw - 22.0).max(200.0);
        blk_frame().show(ui, |ui| {
            ui.set_max_width(iw);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Dynamic EQ").size(12.0).strong().color(theme::text_on_surface()));
                ui.add_space(10.0);
                if ui.checkbox(&mut app.deess_enabled, "On").changed() {
                    *fx_changed = true;
                }
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut df = app.deess_freq_hz as f32;
                let txt = format!("{df:.0} Hz");
                if rotary_knob_ex(ui, &mut df, 100.0..=16000.0, 6500.0, knob_sec, "Freq", &txt, de_act, false, 100.0, false).0.changed() {
                    app.deess_freq_hz = df.round() as u16;
                    *fx_changed = true;
                }
                let mut dt = app.deess_thresh_x10 as f32 / 10.0;
                let txt = format!("{dt:.1} dB");
                if rotary_knob_ex(ui, &mut dt, -40.0..=0.0, -18.0, knob_sec, "Thresh", &txt, de_act, false, 0.5, false).0.changed() {
                    app.deess_thresh_x10 = (dt * 10.0).round() as i16;
                    *fx_changed = true;
                }
                let mut dc = app.deess_max_cut_x10 as f32 / 10.0;
                let txt = format!("-{dc:.1} dB");
                if rotary_knob_ex(ui, &mut dc, 0.0..=12.0, 6.0, knob_sec, "Max Cut", &txt, de_act, false, 0.5, false).0.changed() {
                    app.deess_max_cut_x10 = (dc * 10.0).round() as u8;
                    *fx_changed = true;
                }
                let mut dq = app.deess_q_x100 as f32 / 100.0;
                let txt = format!("{dq:.2}");
                if rotary_knob_ex(ui, &mut dq, 0.5..=6.0, 2.0, knob_sec, "Q", &txt, de_act, false, 0.1, false).0.changed() {
                    app.deess_q_x100 = (dq * 100.0).round() as u16;
                    *fx_changed = true;
                }
            });
        });
    };

    egui::ScrollArea::vertical()
        .id_salt("sp_dyn_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(content_w);
            ui.vertical(|ui| {
                // Top row: square Compressor curve (Settings) + 4s GR History sharing exact left/right edges
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let (sq_rect, _) = ui.allocate_exact_size(Vec2::new(sq_h, sq_h), Sense::hover());
                    draw_dynamics_visual(
                        &ui.painter_at(sq_rect),
                        sq_rect,
                        clip,
                        app.comp_enabled,
                        app.comp_thresh_x10 as f32 / 10.0,
                        app.comp_ratio_x10 as f32 / 10.0,
                        app.comp_knee_db as f32,
                        app.comp_makeup_x10 as f32 / 10.0,
                        app.limiter_ceil_x10 as f32 / 10.0,
                        app.comp_gr_db,
                        is_dsd || (!clip && !app.comp_enabled),
                    );
                    let (h_rect, _) = ui.allocate_exact_size(Vec2::new(hist_w, sq_h), Sense::hover());
                    let now_s = app.gr_history_t0.elapsed().as_secs_f64();
                    draw_gr_history_visual(&ui.painter_at(h_rect), h_rect, &app.gr_history, now_s, app.comp_enabled, app.deess_enabled);
                });

                ui.add_space(10.0);

                if three_col {
                    let w_color = 230.0_f32;
                    let w_deess = 330.0_f32;
                    let w_comp = (content_w - w_color - w_deess - gap * 2.0).max(520.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        draw_comp(ui, w_comp, app, &mut clip, &mut comp_changed);
                        draw_color(ui, w_color, app, &mut fx_changed);
                        draw_deess(ui, w_deess, app, &mut fx_changed);
                    });
                } else {
                    draw_comp(ui, content_w, app, &mut clip, &mut comp_changed);
                    ui.add_space(8.0);
                    let w_color = ((content_w - gap) * 0.36).max(200.0);
                    let w_deess = (content_w - gap - w_color).max(260.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        draw_color(ui, w_color, app, &mut fx_changed);
                        draw_deess(ui, w_deess, app, &mut fx_changed);
                    });
                }
            });
        });

    if comp_changed {
        app.hid.set_comp_dsp(
            app.comp_enabled,
            app.comp_thresh_x10,
            app.comp_ratio_x10,
            app.comp_attack_ms,
            app.comp_release_ms,
            app.comp_knee_db,
            app.comp_makeup_x10,
            app.limiter_ceil_x10,
        );
        app.flash_dirty = true;
    }
    if fx_changed {
        app.hid.set_fx_dsp(
            app.color_mode,
            app.color_drive_pct,
            app.color_mix_pct,
            app.deess_enabled,
            app.deess_freq_hz,
            app.deess_thresh_x10,
            app.deess_max_cut_x10,
            app.deess_q_x100,
        );
        app.flash_dirty = true;
    }
}

fn show_dac_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, hw: Option<&crate::hid::DeviceStatus>) {
    let mut dac_changed = false;
    egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.label(egui::RichText::new("ES9038Q2M DAC").size(12.0).strong().color(theme::text_on_surface()));
            ui.add_space(8.0);
            egui::Grid::new("sp_dac_ed_grid")
                .num_columns(2)
                .min_col_width(150.0)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Digital Filter").size(12.0).color(theme::dim_on_surface()))
                        .on_hover_text("ES9038Q2M Reg 0x07[7:5]");
                    let mut f_idx = (app.dac_filter as usize).min(6);
                    egui::ComboBox::from_id_salt("sp_ed_dac_filt")
                        .width(220.0)
                        .selected_text(DAC_FILTERS[f_idx])
                        .show_ui(ui, |ui| {
                            for (i, label) in DAC_FILTERS.iter().enumerate() {
                                if ui.selectable_value(&mut f_idx, i, *label).changed() {
                                    app.dac_filter = f_idx as u8;
                                    dac_changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(egui::RichText::new("DPLL Bandwidth").size(12.0).color(theme::dim_on_surface()))
                        .on_hover_text("ES9038Q2M Reg 0x0C (1..15; 0 disables DPLL lock and mutes audio)");
                    let mut dpll_f = app.dpll_bw.max(1) as f32;
                    let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
                    if precision_slider_ex(ui, &mut dpll_f, 1.0..=15.0, 5.0, 1.0, 200.0, 0.0, false, opts, |v| format!("{v:.0}")).changed() {
                        app.dpll_bw = dpll_f.round().clamp(1.0, 15.0) as u8;
                        dac_changed = true;
                    }
                    ui.end_row();

                    ui.label(egui::RichText::new("Hardware Atten").size(12.0).color(theme::dim_on_surface()));
                    let atten_str = match hw {
                        Some(st) if st.last_atten == 0xFF => "-INF dB (Mute)".to_string(),
                        Some(st) => format!("-{:.1} dB", st.last_atten as f32 * 0.5),
                        None => "unknown".to_string(),
                    };
                    ui.label(egui::RichText::new(atten_str).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Chip ID").size(12.0).color(theme::dim_on_surface()))
                        .on_hover_text("ES9038Q2M Reg 0x40");
                    let id_str = hw.map(|st| format!("0x{:02X}", st.dac_chip_id)).unwrap_or_else(|| "unknown".to_string());
                    ui.monospace(egui::RichText::new(id_str).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Sample-Rate Profile").size(12.0).color(theme::dim_on_surface()));
                    ui.label(
                        egui::RichText::new(if app.rate_profile_en { "Auto (changes filter & DPLL by sample rate)" } else { "Manual" })
                            .size(12.0)
                            .color(theme::dim_on_surface()),
                    );
                    ui.end_row();
                });
        });

    if dac_changed {
        app.hid.set_dac_advanced(app.dac_filter, app.thd_c2, app.thd_c3, app.dpll_bw, app.anti_standby);
        app.flash_dirty = true;
    }
}

fn show_os_output_editor(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    let guard_on = app.safety_guard_active;
    let max_cap = app.max_vol_pct as f32;
    let start_vol = app.startup_vol_pct as f32;
    let peak_lr = if app.hid.is_connected() && app.dev_level_valid && !app.dev_level_dsd {
        app.dev_peak_lr
    } else {
        app.signal_path_state.os_peak_lr
    };

    egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_max_width(820.0);
            if let Some(ep) = app.endpoints.iter_mut().find(|e| e.is_ks01) {
                let hi = if guard_on { max_cap } else { 100.0 };
                let def_v = start_vol.clamp(0.0, hi);
                let mut vol = ep.volume_pct.round().clamp(0.0, hi);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&ep.name).size(13.0).strong().color(theme::text_on_surface()));
                        ui.label(
                            egui::RichText::new(if ep.sample_rate_hz > 0 {
                                format!("Windows format: {} / {}-bit / {}ch", fmt_rate(ep.sample_rate_hz), ep.bits_per_sample, ep.channels)
                            } else {
                                "Windows format: unknown".to_string()
                            })
                            .size(12.0)
                            .color(theme::dim_on_surface()),
                        );
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Volume").size(12.0).color(theme::dim_on_surface()));
                            let vol_opts = SliderOpts {
                                allow_scroll: true,
                                allow_double_click_reset: false,
                                allow_type: true,
                            };
                            if precision_slider_ex(ui, &mut vol, 0.0..=hi, def_v, 1.0, 240.0, 2.5, false, vol_opts, |v| format!("{v:.0}%")).changed() {
                                ep.volume_pct = vol.clamp(0.0, hi);
                                if (app.vol_mode & 0x01) != 0 {
                                    app.hid.set_hw_volume(ep.volume_pct.round() as u8, 2);
                                } else {
                                    let _ = set_endpoint_volume(&ep.id, ep.volume_pct);
                                }
                                app.vol_hold_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1200));
                            }
                            let mute_btn = egui::Button::new(
                                egui::RichText::new(if ep.muted { "Muted" } else { "Mute" })
                                    .size(12.0)
                                    .color(if ep.muted { theme::danger_on_surface() } else { theme::text_on_surface() }),
                            );
                            if ui.add(mute_btn).clicked() {
                                ep.muted = !ep.muted;
                                if (app.vol_mode & 0x01) != 0 {
                                    app.hid.set_hw_volume(ep.volume_pct.round() as u8, u8::from(ep.muted));
                                } else {
                                    let _ = set_endpoint_mute(&ep.id, ep.muted);
                                }
                                app.vol_hold_until = Some(std::time::Instant::now() + std::time::Duration::from_millis(1200));
                            }
                        });
                        ui.add_space(6.0);
                        let cap_txt = if guard_on {
                            format!("AVSG active: capped at {}% (scroll enabled; 2x-click reset disabled for safety)", app.max_vol_pct)
                        } else {
                            "Drag, scroll, or click value to type (2x-click reset disabled for safety)".to_string()
                        };
                        ui.label(egui::RichText::new(cap_txt).size(11.0).color(theme::dim_on_surface()));
                    });

                    let m_w = ui.available_width().clamp(200.0, 320.0);
                    let (m_rect, _) = ui.allocate_exact_size(Vec2::new(m_w, 86.0), Sense::hover());
                    draw_os_peak_meter(&ui.painter_at(m_rect), m_rect, peak_lr);
                });
            } else {
                ui.label(egui::RichText::new("KS01 Windows audio endpoint: unknown (not detected).").size(12.0).color(theme::warn_on_surface()));
            }
        });
}

fn show_usb_readonly(app: &OpenKs01App, ui: &mut egui::Ui, hw: Option<&crate::hid::DeviceStatus>) {
    egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_max_width(480.0);
            ui.label(egui::RichText::new("USB UAC2").size(12.0).strong().color(theme::text_on_surface()));
            ui.add_space(8.0);
            egui::Grid::new("sp_usb_ro_grid")
                .num_columns(2)
                .min_col_width(150.0)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    let conn = app.hid.connected_label.as_deref().unwrap_or("Disconnected (Demo Mode)");
                    ui.label(egui::RichText::new("HID Device").size(12.0).color(theme::dim_on_surface()));
                    ui.label(egui::RichText::new(conn).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Stream Format").size(12.0).color(theme::dim_on_surface()));
                    let fmt = match hw {
                        Some(st) if st.is_dsd => {
                            let mult = if st.sample_rate_hz >= 705_600 { 256 } else if st.sample_rate_hz >= 352_800 { 128 } else { 64 };
                            format!("DSD{mult} (DoP) / 1-bit")
                        }
                        Some(st) => format!("PCM {} / {}-bit", fmt_rate(st.sample_rate_hz), app.stream_bit_depth),
                        None => "unknown".to_string(),
                    };
                    ui.label(egui::RichText::new(fmt).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("DMA Counters").size(12.0).color(theme::dim_on_surface()));
                    let cnt = hw
                        .map(|st| format!("Overrun {} | Underrun {}", st.overrun_count, st.underrun_count))
                        .unwrap_or_else(|| "unknown".to_string());
                    ui.label(egui::RichText::new(cnt).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Firmware").size(12.0).color(theme::dim_on_surface()));
                    let fw = if app.fw_version > 0 { format!("v{}", app.fw_version) } else { "unknown".to_string() };
                    ui.label(egui::RichText::new(fw).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();
                });
        });
}

fn show_output_readonly(app: &OpenKs01App, ui: &mut egui::Ui, hw: Option<&crate::hid::DeviceStatus>) {
    let ep = app.endpoints.iter().find(|e| e.is_ks01);
    egui::Frame::none()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0_f32, theme::hairline()))
        .rounding(Rounding::same(4.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.label(egui::RichText::new("Output").size(12.0).strong().color(theme::text_on_surface()));
            ui.add_space(8.0);
            egui::Grid::new("sp_out_ro_grid")
                .num_columns(2)
                .min_col_width(150.0)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Analog Stage").size(12.0).color(theme::dim_on_surface()));
                    ui.label(egui::RichText::new("3.5mm Single-Ended (ES9603Q)").size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Volume Mode").size(12.0).color(theme::dim_on_surface()));
                    let curve = if (app.vol_mode & 0x80) != 0 { "Log x^3" } else { "Linear" };
                    let vm = if (app.vol_mode & 0x01) != 0 {
                        format!("Independent HW ({curve})")
                    } else {
                        format!("Synced OS Volume ({curve})")
                    };
                    ui.label(egui::RichText::new(vm).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Output Level").size(12.0).color(theme::dim_on_surface()));
                    let muted = ep.map(|e| e.muted).unwrap_or(false) || hw.map(|s| s.last_atten == 0xFF).unwrap_or(false);
                    let lvl = if muted {
                        "Muted".to_string()
                    } else if let Some(ep) = ep {
                        format!("{:.0}%", ep.volume_pct.round())
                    } else {
                        "unknown".to_string()
                    };
                    ui.label(egui::RichText::new(lvl).size(12.0).color(theme::text_on_surface()));
                    ui.end_row();

                    ui.label(egui::RichText::new("Connected Load").size(12.0).color(theme::dim_on_surface()));
                    ui.label(egui::RichText::new("unknown (no hardware jack-sense / impedance sensor)").size(12.0).color(theme::dim_on_surface()));
                    ui.end_row();
                });
        });
}
