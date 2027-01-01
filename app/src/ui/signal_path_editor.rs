use crate::app::OpenKs01App;
use crate::audio_win::{set_endpoint_mute, set_endpoint_volume};
use crate::peq::{BandType, PeqBand, DEF_FREQS, NUM_BANDS};
use crate::theme;
use crate::ui::controls::{
    editable_value_box, precision_slider_ex, preamp_raise_confirm_reason, vertical_fader,
    LevelJumpConfirm, SliderOpts,
};
use crate::ui::eq_graph::draw_eq_graph;
use crate::ui::knobs::rotary_knob;
use crate::ui::signal_path_tab::{DspAction, StationId, DAC_FILTERS, XF_LABELS};
use crate::ui::signal_path_visuals::{
    draw_crossfeed_visual, draw_loudness_visual, draw_os_peak_meter, draw_softclip_visual,
    draw_width_visual,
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
                StationId::Crossfeed => ("Crossfeed", "700 Hz L/R low-pass cross-mix"),
                StationId::SoftClip => ("Soft Clip", "Asymptotic knee 0.95 vs hard 1.0 clamp"),
                StationId::Dac => ("ES9038Q2M DAC", "Digital filter & DPLL bandwidth"),
                StationId::Output => ("Output", "Read-only analog output summary"),
            };
            ui.label(egui::RichText::new(title).size(15.0).strong().color(theme::text_on_surface()));
            ui.separator();
            ui.label(egui::RichText::new(subtitle).size(12.0).color(theme::dim_on_surface()));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(egui::RichText::new("Close [Esc]").size(12.0)).clicked() {
                    *close_requested = true;
                }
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

    // Reuse the exact existing draggable EQ graph (zero duplication!)
    let graph_h = (panel_h - 235.0).clamp(150.0, 340.0);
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
        ui.label(
            egui::RichText::new(format!("Slot {}: {}", app.active_slot + 1, app.slots[app.active_slot].name))
                .size(12.0)
                .color(theme::dim_on_surface()),
        );
    });

    ui.add_space(8.0);

    // Selected band controls reusing rotary_knob + click-to-type exact values
    let idx = app.selected_eq_band;
    let mut b = app.slots[app.active_slot].bands[idx];
    let mut changed = false;
    let mut knob_dragged = false;
    let mut knob_drag_stopped = false;
    let active = app.peq_enabled && b.kind != BandType::Bypass;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;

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
                for (ch_id, lbl) in [(0u8, "ST"), (1u8, "L"), (2u8, "R")] {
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

        // Frequency knob + click-to-type exact Hz
        ui.allocate_ui(Vec2::new(112.0, 118.0), |ui| {
            ui.vertical_centered(|ui| {
                let mut log_f = b.freq_hz.clamp(20.0, 20_000.0).log10();
                let f_txt = if b.freq_hz >= 1000.0 {
                    format!("{:.1}k", b.freq_hz / 1000.0)
                } else {
                    format!("{:.0}", b.freq_hz)
                };
                let f_resp = rotary_knob(ui, &mut log_f, 20.0_f32.log10()..=20_000.0_f32.log10(), DEF_FREQS[idx].log10(), 52.0, "Hz", &f_txt, active);
                if f_resp.changed() {
                    b.freq_hz = 10.0_f32.powf(log_f).round().clamp(20.0, 20_000.0);
                    changed = true;
                }
                if f_resp.dragged() {
                    knob_dragged = true;
                }
                if f_resp.drag_stopped() {
                    knob_drag_stopped = true;
                }
                if let Some(typed_hz) = editable_value_box(
                    ui,
                    ui.id().with(("sp_ed_freq", idx)),
                    b.freq_hz,
                    20.0..=20_000.0,
                    1.0,
                    82.0,
                    22.0,
                    format!("{:.0} Hz", b.freq_hz),
                    format!("{:.0}", b.freq_hz),
                ) {
                    b.freq_hz = typed_hz;
                    changed = true;
                }
            });
        });

        // Gain knob + click-to-type exact dB
        ui.allocate_ui(Vec2::new(112.0, 118.0), |ui| {
            ui.vertical_centered(|ui| {
                let g_txt = format!("{:+.1}", b.gain_db);
                let g_resp = rotary_knob(ui, &mut b.gain_db, -15.0..=15.0, 0.0, 52.0, "dB", &g_txt, active);
                if g_resp.changed() {
                    b.gain_db = (b.gain_db * 10.0).round() / 10.0;
                    changed = true;
                }
                if g_resp.dragged() {
                    knob_dragged = true;
                }
                if g_resp.drag_stopped() {
                    knob_drag_stopped = true;
                }
                if let Some(typed_db) = editable_value_box(
                    ui,
                    ui.id().with(("sp_ed_gain", idx)),
                    b.gain_db,
                    -15.0..=15.0,
                    0.1,
                    82.0,
                    22.0,
                    format!("{:+.1} dB", b.gain_db),
                    format!("{:.1}", b.gain_db),
                ) {
                    b.gain_db = typed_db;
                    changed = true;
                }
            });
        });

        // Q knob + click-to-type exact Q
        ui.allocate_ui(Vec2::new(112.0, 118.0), |ui| {
            ui.vertical_centered(|ui| {
                let q_txt = format!("{:.2}", b.q);
                let q_resp = rotary_knob(ui, &mut b.q, 0.2..=12.0, 1.41, 52.0, "Q", &q_txt, active);
                if q_resp.changed() {
                    b.q = (b.q * 100.0).round() / 100.0;
                    changed = true;
                }
                if q_resp.dragged() {
                    knob_dragged = true;
                }
                if q_resp.drag_stopped() {
                    knob_drag_stopped = true;
                }
                if let Some(typed_q) = editable_value_box(
                    ui,
                    ui.id().with(("sp_ed_q", idx)),
                    b.q,
                    0.2..=12.0,
                    0.01,
                    82.0,
                    22.0,
                    format!("Q {:.2}", b.q),
                    format!("{:.2}", b.q),
                ) {
                    b.q = typed_q;
                    changed = true;
                }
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
                    -12.0..=6.0,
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
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        let vis_w = (ui.available_width() * 0.42).clamp(220.0, 360.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, (vis_w * 0.65).clamp(150.0, 210.0)), Sense::hover());
        draw_width_visual(&ui.painter_at(rect), rect, app.stereo_width_pct, is_dsd || app.stereo_width_pct == 100);

        ui.vertical(|ui| {
            ui.label(egui::RichText::new(format!("{}%", app.stereo_width_pct)).size(22.0).strong().color(theme::text_on_surface()));
            ui.add_space(8.0);
            let mut wf = app.stereo_width_pct as f32;
            let sw = (ui.available_width() - 90.0).clamp(180.0, 360.0);
            let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
            let resp = precision_slider_ex(ui, &mut wf, 0.0..=200.0, 100.0, 1.0, sw, 7.0, true, opts, |v| format!("{v:.0}%"));
            if resp.changed() {
                app.stereo_width_pct = wf.round().clamp(0.0, 200.0) as u8;
            }
            let send_now = resp.drag_stopped()
                || (resp.changed()
                    && (!resp.dragged()
                        || app.last_drag_send.elapsed() >= std::time::Duration::from_millis(35)));
            if send_now {
                app.last_drag_send = std::time::Instant::now();
                app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                app.flash_dirty = true;
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("0% = Mono | 100% = Bypass | 200% = Wide M/S").size(12.0).color(theme::dim_on_surface()));
        });
    });
}

fn show_loudness_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, last_atten: Option<u8>, is_dsd: bool) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        let vis_w = (ui.available_width() * 0.44).clamp(240.0, 400.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, (vis_w * 0.65).clamp(150.0, 220.0)), Sense::hover());
        draw_loudness_visual(&ui.painter_at(rect), rect, app.loudness_pct, last_atten, is_dsd || app.loudness_pct == 0);

        ui.vertical(|ui| {
            ui.label(egui::RichText::new(format!("{}%", app.loudness_pct)).size(22.0).strong().color(theme::text_on_surface()));
            ui.add_space(8.0);
            let mut lf = app.loudness_pct as f32;
            let sw = (ui.available_width() - 90.0).clamp(180.0, 360.0);
            let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
            let resp = precision_slider_ex(ui, &mut lf, 0.0..=100.0, 0.0, 1.0, sw, 0.0, false, opts, |v| format!("{v:.0}%"));
            if resp.changed() {
                app.loudness_pct = lf.round().clamp(0.0, 100.0) as u8;
            }
            let send_now = resp.drag_stopped()
                || (resp.changed()
                    && (!resp.dragged()
                        || app.last_drag_send.elapsed() >= std::time::Duration::from_millis(35)));
            if send_now {
                app.last_drag_send = std::time::Instant::now();
                app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                app.flash_dirty = true;
            }
            ui.add_space(8.0);
            let att_txt = match last_atten {
                Some(0) => "Hardware atten: 0.0 dB (boost scales to 0 dB at max volume)".to_string(),
                Some(0xFF) => "Hardware atten: -INF (Muted)".to_string(),
                Some(a) => format!("Hardware atten: -{:.1} dB (drives shelf boost)", a as f32 * 0.5),
                None => "Hardware atten: unknown".to_string(),
            };
            ui.label(egui::RichText::new(att_txt).size(12.0).color(theme::dim_on_surface()));
        });
    });
}

fn show_crossfeed_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, is_dsd: bool) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        let vis_w = (ui.available_width() * 0.42).clamp(220.0, 360.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, (vis_w * 0.65).clamp(150.0, 210.0)), Sense::hover());
        draw_crossfeed_visual(&ui.painter_at(rect), rect, app.crossfeed, is_dsd || app.crossfeed == 0);

        ui.vertical(|ui| {
            let cur = (app.crossfeed as usize).min(3);
            ui.label(egui::RichText::new(XF_LABELS[cur]).size(22.0).strong().color(theme::text_on_surface()));
            ui.add_space(10.0);
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for (i, lbl) in XF_LABELS.iter().enumerate() {
                    let sel = cur == i;
                    let btn = egui::Button::new(
                        egui::RichText::new(*lbl)
                            .size(12.0)
                            .color(if sel { theme::accent_on_fill_surface() } else { theme::text_on_surface() }),
                    )
                    .fill(if sel { theme::accent_fill() } else { theme::surface() })
                    .stroke(Stroke::new(1.0_f32, if sel { theme::accent() } else { theme::hairline() }))
                    .rounding(Rounding::same(2.0));
                    if ui.add(btn).clicked() && !sel {
                        app.crossfeed = i as u8;
                        changed = true;
                    }
                }
            });
            if changed {
                let s = &app.slots[app.active_slot];
                app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                app.flash_dirty = true;
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("700 Hz 1st-order low-pass L<->R bleed with energy normalization.").size(12.0).color(theme::dim_on_surface()));
        });
    });
}

fn show_softclip_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, is_dsd: bool) {
    let mut clip = app.slots[app.active_slot].soft_clip;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        let vis_w = (ui.available_width() * 0.40).clamp(210.0, 320.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(vis_w, (vis_w * 0.80).clamp(160.0, 220.0)), Sense::hover());
        draw_softclip_visual(&ui.painter_at(rect), rect, clip, is_dsd || !clip);

        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(if clip { "Soft Clip On" } else { "Soft Clip Off" })
                    .size(20.0)
                    .strong()
                    .color(theme::text_on_surface()),
            );
            ui.add_space(8.0);
            if ui.checkbox(&mut clip, "Enable asymptotic limiter above 0.95 (-0.45 dBFS)").changed() {
                app.ensure_editable_slot();
                app.slots[app.active_slot].soft_clip = clip;
                let s = &app.slots[app.active_slot];
                app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                app.flash_dirty = true;
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Firmware activates soft-clip whenever PEQ or Loudness is active; otherwise hard-clamps at +/-1.0.")
                    .size(12.0)
                    .color(theme::dim_on_surface()),
            );
        });
    });
}

fn show_dac_editor(app: &mut OpenKs01App, ui: &mut egui::Ui, hw: Option<&crate::hid::DeviceStatus>) {
    let mut dac_changed = false;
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
                .on_hover_text("ES9038Q2M Reg 0x0C (I2S & DSD DPLL bandwidth, 0..15)");
            let mut dpll_f = app.dpll_bw as f32;
            let opts = SliderOpts { allow_scroll: true, allow_double_click_reset: true, allow_type: true };
            if precision_slider_ex(ui, &mut dpll_f, 0.0..=15.0, 5.0, 1.0, 200.0, 0.0, false, opts, |v| format!("{v:.0}")).changed() {
                app.dpll_bw = dpll_f.round().clamp(0.0, 15.0) as u8;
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

    if dac_changed {
        app.hid.set_dac_advanced(app.dac_filter, app.thd_c2, app.thd_c3, app.dpll_bw, app.anti_standby);
        app.flash_dirty = true;
    }
}

fn show_os_output_editor(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    let guard_on = app.safety_guard_active;
    let max_cap = app.max_vol_pct as f32;
    let start_vol = app.startup_vol_pct as f32;
    let peak_lr = app.signal_path_state.os_peak_lr;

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

                // Volume: NO double-click reset, NO scroll-wheel; drag or type only, capped by safety guard
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Volume").size(12.0).color(theme::dim_on_surface()));
                    let vol_opts = SliderOpts {
                        allow_scroll: false,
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
                    format!("AVSG active: capped at {}% (drag or click value to type; scroll/2x-click disabled)", app.max_vol_pct)
                } else {
                    "Drag or click value to type (scroll & 2x-click reset disabled for safety)".to_string()
                };
                ui.label(egui::RichText::new(cap_txt).size(12.0).color(theme::dim_on_surface()));
            });

            let m_w = (ui.available_width()).clamp(200.0, 320.0);
            let (m_rect, _) = ui.allocate_exact_size(Vec2::new(m_w, 86.0), Sense::hover());
            draw_os_peak_meter(&ui.painter_at(m_rect), m_rect, peak_lr);
        });
    } else {
        ui.label(egui::RichText::new("KS01 Windows audio endpoint: unknown (not detected).").size(12.0).color(theme::warn_on_surface()));
    }
}

fn show_usb_readonly(app: &OpenKs01App, ui: &mut egui::Ui, hw: Option<&crate::hid::DeviceStatus>) {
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
}

fn show_output_readonly(app: &OpenKs01App, ui: &mut egui::Ui, hw: Option<&crate::hid::DeviceStatus>) {
    let ep = app.endpoints.iter().find(|e| e.is_ks01);
    egui::Grid::new("sp_out_ro_grid")
        .num_columns(2)
        .min_col_width(150.0)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Analog Stage").size(12.0).color(theme::dim_on_surface()));
            ui.label(egui::RichText::new("3.5mm Single-Ended (ES9603Q)").size(12.0).color(theme::text_on_surface()));
            ui.end_row();

            ui.label(egui::RichText::new("Volume Mode").size(12.0).color(theme::dim_on_surface()));
            let vm = if app.vol_mode == 1 { "Independent HW" } else { "Synced OS Volume" };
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
}
