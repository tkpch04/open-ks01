use crate::app::{OpenKs01App, PRESETS_DIR};
use crate::audio_win::{set_endpoint_mute, set_endpoint_volume};
use crate::peq::{
    export_equalizer_apo, export_wavelet_graphic_eq, flat_bands, parse_preset, serialize_preset,
    total_response_db, BandType, PeqBand, NUM_BANDS, NUM_SLOTS,
};
use crate::theme::{ACCENT, BG_BLACK, DANGER_RED, HAIRLINE, OK_GREEN, SURFACE, TEXT_DIM, TEXT_PRIMARY};
use crate::ui::knobs::rotary_knob;
use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::time::{Duration, Instant};

fn draw_eq_graph(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    let desired = Vec2::new(ui.available_width(), 220.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(2.0), BG_BLACK);
    painter.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, HAIRLINE));

    let f_min = 20.0f64.log10();
    let f_max = 20_000.0f64.log10();
    let db_min = -15.0f64;
    let db_max = 15.0f64;

    let freq_to_x = |f: f64| -> f32 {
        let t = ((f.log10() - f_min) / (f_max - f_min)).clamp(0.0, 1.0) as f32;
        rect.left() + t * rect.width()
    };
    let x_to_freq = |x: f32| -> f32 {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
        10.0f64.powf(f_min + t * (f_max - f_min)) as f32
    };
    let db_to_y = |db: f64| -> f32 {
        let t = ((db_max - db) / (db_max - db_min)).clamp(0.0, 1.0) as f32;
        rect.top() + t * rect.height()
    };
    let y_to_db = |y: f32| -> f32 {
        let t = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64;
        (db_max - t * (db_max - db_min)) as f32
    };

    let grid_col = Color32::from_rgb(0x1B, 0x1B, 0x1B);
    for &f in &[20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0] {
        let x = freq_to_x(f);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, grid_col));
        let lbl = if f >= 1000.0 { format!("{}k", (f / 1000.0) as u32) } else { format!("{}", f as u32) };
        painter.text(Pos2::new(x + 4.0, rect.bottom() - 14.0), egui::Align2::LEFT_TOP, lbl, egui::FontId::proportional(10.5), TEXT_DIM);
    }
    for &db in &[-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = db_to_y(db);
        let col = if db == 0.0 { Color32::from_rgb(0x3A, 0x3A, 0x3A) } else { grid_col };
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, col));
        painter.text(Pos2::new(rect.left() + 4.0, y - 13.0), egui::Align2::LEFT_TOP, format!("{:+.0}", db), egui::FontId::proportional(10.5), TEXT_DIM);
    }

    let hovered_band = response.hover_pos().and_then(|pos| {
        app.slots[app.active_slot]
            .bands
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let node = Pos2::new(freq_to_x(b.freq_hz as f64), db_to_y(b.gain_db as f64));
                (i, node.distance(pos))
            })
            .filter(|&(_, d)| d < 18.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    });

    let mut live_send: Option<(usize, PeqBand)> = None;

    if response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some((idx, _)) = app.slots[app.active_slot]
                .bands
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let node = Pos2::new(freq_to_x(b.freq_hz as f64), db_to_y(b.gain_db as f64));
                    (i, node.distance(pos))
                })
                .filter(|&(_, d)| d < 20.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                app.ensure_editable_slot();
                let b = &mut app.slots[app.active_slot].bands[idx];
                b.gain_db = 0.0;
                live_send = Some((idx, *b));
                app.dragging_band = None;
            }
        }
    }

    if let Some(idx) = app.dragging_band.or(hovered_band) {
        let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            app.ensure_editable_slot();
            let factor = if scroll_y > 0.0 { 1.06 } else { 1.0 / 1.06 };
            let b = &mut app.slots[app.active_slot].bands[idx];
            b.q = ((b.q * factor) * 100.0).round() / 100.0;
            b.q = b.q.clamp(0.2, 12.0);
            live_send = Some((idx, *b));
        }
    }

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            app.dragging_band = app.slots[app.active_slot]
                .bands
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    let node = Pos2::new(freq_to_x(b.freq_hz as f64), db_to_y(b.gain_db as f64));
                    (i, node.distance(pos))
                })
                .filter(|&(_, d)| d < 20.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i);
            if app.dragging_band.is_some() {
                app.ensure_editable_slot();
            }
        }
    }
    if response.dragged() {
        if let (Some(idx), Some(pos)) = (app.dragging_band, response.interact_pointer_pos()) {
            let b = &mut app.slots[app.active_slot].bands[idx];
            b.freq_hz = x_to_freq(pos.x).round().clamp(20.0, 20_000.0);
            b.gain_db = ((y_to_db(pos.y) * 10.0).round() / 10.0).clamp(-15.0, 15.0);
            if app.last_drag_send.elapsed() >= Duration::from_millis(20) {
                app.last_drag_send = Instant::now();
                live_send = Some((idx, *b));
            }
            ui.ctx().request_repaint();
        }
    }
    if response.drag_stopped() {
        if let Some(idx) = app.dragging_band.take() {
            live_send = Some((idx, app.slots[app.active_slot].bands[idx]));
        }
    }

    let slot = &app.slots[app.active_slot];

    // Preamp reference baseline so preamp shift vs band gain is unmistakable
    if app.peq_enabled && slot.preamp_db.abs() >= 0.05 {
        let y_pre = db_to_y(slot.preamp_db as f64);
        let dash = 6.0_f32;
        let mut x = rect.left();
        while x < rect.right() {
            let x2 = (x + dash).min(rect.right());
            painter.line_segment([Pos2::new(x, y_pre), Pos2::new(x2, y_pre)], Stroke::new(1.0_f32, Color32::from_rgb(0x5A, 0x5A, 0x5A)));
            x += dash * 1.8;
        }
        painter.text(
            Pos2::new(rect.right() - 8.0, y_pre - 12.0),
            egui::Align2::RIGHT_TOP,
            format!("PRE {:+.1} dB", slot.preamp_db),
            egui::FontId::proportional(10.0),
            TEXT_DIM,
        );
    }

    let steps = (rect.width() as usize / 2).max(160);
    let pts: Vec<Pos2> = (0..=steps)
        .map(|s| {
            let x = rect.left() + (s as f32 / steps as f32) * rect.width();
            let f = x_to_freq(x) as f64;
            let db = total_response_db(&slot.bands, slot.preamp_db, app.peq_enabled, f);
            Pos2::new(x, db_to_y(db))
        })
        .collect();

    let curve_col = if app.peq_enabled { TEXT_PRIMARY } else { Color32::from_rgb(0x55, 0x55, 0x55) };
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, curve_col)));

    // Pass 1: draw all band nodes
    let focus = app.dragging_band.or(hovered_band);
    let node_positions: Vec<Pos2> = slot
        .bands
        .iter()
        .map(|b| Pos2::new(freq_to_x(b.freq_hz as f64), db_to_y(b.gain_db as f64)))
        .collect();

    for (i, b) in slot.bands.iter().enumerate() {
        let p = node_positions[i];
        let is_focus = focus == Some(i);
        let is_active = app.peq_enabled && b.kind != BandType::Bypass && b.gain_db.abs() >= 0.05;
        let col = if is_focus {
            ACCENT
        } else if is_active {
            TEXT_PRIMARY
        } else {
            Color32::from_rgb(0x52, 0x52, 0x52)
        };
        if is_focus {
            painter.circle_stroke(p, 9.0, Stroke::new(1.5_f32, ACCENT));
        }
        painter.circle_filled(p, if is_focus { 5.0 } else { 4.2 }, col);
    }

    // Pass 2: draw node numbers with collision avoidance + dark backing so overlapping bands stay readable
    let mut placed_labels: Vec<Rect> = Vec::with_capacity(NUM_BANDS);
    for (i, &p) in node_positions.iter().enumerate() {
        let is_focus = focus == Some(i);
        let lbl = format!("{}", i + 1);
        let w = if i + 1 >= 10 { 16.0 } else { 11.0 };
        let h = 13.0;

        let candidates = [
            Pos2::new(p.x, p.y - 14.0),
            Pos2::new(p.x, p.y + 14.0),
            Pos2::new(p.x + 13.0, p.y - 10.0),
            Pos2::new(p.x - 13.0, p.y - 10.0),
            Pos2::new(p.x + 13.0, p.y + 10.0),
            Pos2::new(p.x - 13.0, p.y + 10.0),
            Pos2::new(p.x, p.y - 26.0),
            Pos2::new(p.x, p.y + 26.0),
        ];

        let mut chosen = candidates[0];
        for cand in candidates {
            let cx = cand.x.clamp(rect.left() + w * 0.5 + 2.0, rect.right() - w * 0.5 - 2.0);
            let cy = cand.y.clamp(rect.top() + h * 0.5 + 2.0, rect.bottom() - h * 0.5 - 14.0);
            let r = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(w, h));
            let overlaps_label = placed_labels.iter().any(|other| other.intersects(r));
            let overlaps_node = node_positions
                .iter()
                .enumerate()
                .any(|(j, &np)| j != i && r.expand(3.0).contains(np));
            if !overlaps_label && !overlaps_node {
                chosen = Pos2::new(cx, cy);
                break;
            }
        }
        let label_rect = Rect::from_center_size(chosen, Vec2::new(w, h));
        placed_labels.push(label_rect);

        painter.rect_filled(label_rect, Rounding::same(2.0), Color32::from_rgba_unmultiplied(0, 0, 0, 210));
        painter.text(
            chosen,
            egui::Align2::CENTER_CENTER,
            lbl,
            egui::FontId::proportional(10.0),
            if is_focus { ACCENT } else { TEXT_PRIMARY },
        );
    }

    if let Some(idx) = focus {
        let b = slot.bands[idx];
        painter.text(
            Pos2::new(rect.right() - 8.0, rect.top() + 6.0),
            egui::Align2::RIGHT_TOP,
            format!("B{} {}  {:.0} Hz  {:+.1} dB  Q {:.2}", idx + 1, b.kind.label(), b.freq_hz, b.gain_db, b.q),
            egui::FontId::proportional(11.0),
            ACCENT,
        );
    } else {
        painter.text(
            Pos2::new(rect.right() - 8.0, rect.top() + 6.0),
            egui::Align2::RIGHT_TOP,
            "Drag node | 2x click = 0 dB | Scroll = Q | Shift = Fine",
            egui::FontId::proportional(10.5),
            TEXT_DIM,
        );
    }

    if let Some((idx, band)) = live_send {
        app.hid.set_peq_band(idx, band);
        app.flash_dirty = true;
    }
}

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    // Grouped top controls: [Slot / PEQ] | [Output: Vol, Preamp, Bal] | [DSP]
    let mut pre = app.slots[app.active_slot].preamp_db;
    let mut bal = app.slots[app.active_slot].balance_db;
    let mut clip = app.slots[app.active_slot].soft_clip;
    let mut peq_toggle_changed = false;
    let mut slot_dsp_changed = false;
    let mut global_dsp_changed = false;

    ui.horizontal_wrapped(|ui| {
        // Group 1: Slot / PEQ
        ui.label(egui::RichText::new("Slot").color(TEXT_DIM));
        let cur_name = app.slots[app.active_slot].name.clone();
        egui::ComboBox::from_id_salt("slot_combo")
            .width(132.0)
            .selected_text(cur_name)
            .show_ui(ui, |ui| {
                for i in 0..NUM_SLOTS {
                    let name = app.slots[i].name.clone();
                    if ui.selectable_value(&mut app.active_slot, i, name).changed() {
                        app.hid.switch_preset_slot(i);
                        app.sync_active_slot();
                    }
                }
            });
        peq_toggle_changed = ui.checkbox(&mut app.peq_enabled, "PEQ On").changed();
        ui.checkbox(&mut app.lock_factory_slots, "Protect Slots")
            .on_hover_text("Auto-copies edits from factory slots into Slot 3 (User Custom).");
        if !app.peq_enabled && app.crossfeed == 0 {
            ui.colored_label(OK_GREEN, "BIT-PERFECT");
        }

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        // Group 2: Output (Volume, Preamp, Balance)
        let guard_on = app.safety_guard_active;
        let max_cap = app.max_vol_pct as f32;
        if let Some(ep) = app.endpoints.iter_mut().find(|e| e.is_ks01) {
            ui.label(egui::RichText::new("Vol").color(TEXT_DIM));
            let mut vol = ep.volume_pct.round();
            let hi = if guard_on { max_cap } else { 100.0 };
            if ui
                .add_sized([110.0, 18.0], egui::Slider::new(&mut vol, 0.0..=hi).fixed_decimals(0).suffix("%"))
                .changed()
            {
                ep.volume_pct = vol;
                let _ = set_endpoint_volume(&ep.id, vol);
            }
            let mute_txt = egui::RichText::new(if ep.muted { "Muted" } else { "Mute" })
                .color(if ep.muted { DANGER_RED } else { TEXT_PRIMARY });
            if ui.button(mute_txt).clicked() {
                ep.muted = !ep.muted;
                let _ = set_endpoint_mute(&ep.id, ep.muted);
            }
            ui.add_space(4.0);
        }

        ui.label(egui::RichText::new("Preamp").color(TEXT_DIM));
        slot_dsp_changed |= ui
            .add_sized([110.0, 18.0], egui::Slider::new(&mut pre, -12.0..=6.0).step_by(0.5).suffix(" dB"))
            .changed();

        ui.label(egui::RichText::new("L/R Bal").color(TEXT_DIM));
        let bal_suffix = if bal <= -29.5 {
            " (L)"
        } else if bal >= 29.5 {
            " (R)"
        } else {
            " dB"
        };
        slot_dsp_changed |= ui
            .add_sized([110.0, 18.0], egui::Slider::new(&mut bal, -30.0..=30.0).step_by(0.5).suffix(bal_suffix))
            .changed();
        if bal.abs() > 0.01 && ui.small_button("C").on_hover_text("Center L/R (0 dB)").clicked() {
            bal = 0.0;
            slot_dsp_changed = true;
        }
    });

    ui.add_space(4.0);
    // Group 3: DSP
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("DSP").color(TEXT_DIM));
        slot_dsp_changed |= ui.checkbox(&mut clip, "Soft Clip").changed();
        global_dsp_changed |= ui.checkbox(&mut app.auto_headroom, "Auto-HR").changed();

        const XF_LABELS: [&str; 4] = ["Off", "Low (25%)", "Med (40%)", "High (55%)"];
        let mut xf = (app.crossfeed as usize).min(3);
        ui.label(egui::RichText::new("Crossfeed").color(TEXT_DIM));
        egui::ComboBox::from_id_salt("xfeed_combo")
            .width(92.0)
            .selected_text(XF_LABELS[xf])
            .show_ui(ui, |ui| {
                for (i, lbl) in XF_LABELS.iter().enumerate() {
                    if ui.selectable_value(&mut xf, i, *lbl).changed() {
                        app.crossfeed = xf as u8;
                        global_dsp_changed = true;
                    }
                }
            });
    });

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

    ui.add_space(8.0);
    draw_eq_graph(app, ui);
    ui.add_space(8.0);

    // 10-band horizontal knob strip (all 10 bands visible)
    let avail_w = ui.available_width();
    let card_w = ((avail_w - 9.0 * 8.0) / 10.0 - 12.0).clamp(72.0, 118.0);

    egui::ScrollArea::horizontal().id_salt("eq_strip_scroll").show(ui, |ui| {
        let mut updates: Vec<(usize, PeqBand)> = Vec::new();
        let mut bands_copy = app.slots[app.active_slot].bands;
        ui.horizontal_top(|ui| {
            for (i, b) in bands_copy.iter_mut().enumerate().take(NUM_BANDS) {
                let mut changed = false;
                let active = app.peq_enabled && b.kind != BandType::Bypass;
                let is_focused = app.dragging_band == Some(i);

                egui::Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, if is_focused { ACCENT } else { HAIRLINE }))
                    .rounding(Rounding::same(2.0))
                    .inner_margin(egui::Margin::symmetric(5.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new(format!("B{}", i + 1))
                                    .strong()
                                    .color(if is_focused { ACCENT } else { TEXT_PRIMARY }),
                            );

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
                            let default_f = [32.0f32, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12000.0][i];
                            if rotary_knob(
                                ui,
                                &mut log_f,
                                20.0_f32.log10()..=20_000.0_f32.log10(),
                                default_f.log10(),
                                38.0,
                                "Hz",
                                &f_txt,
                                active,
                            )
                            .changed()
                            {
                                b.freq_hz = 10.0_f32.powf(log_f).round().clamp(20.0, 20_000.0);
                                changed = true;
                            }

                            let g_txt = format!("{:+.1}", b.gain_db);
                            if rotary_knob(ui, &mut b.gain_db, -15.0..=15.0, 0.0, 46.0, "dB", &g_txt, active)
                                .changed()
                            {
                                b.gain_db = (b.gain_db * 10.0).round() / 10.0;
                                changed = true;
                            }

                            let q_txt = format!("{:.2}", b.q);
                            if rotary_knob(ui, &mut b.q, 0.2..=12.0, 1.41, 36.0, "Q", &q_txt, active)
                                .changed()
                            {
                                b.q = (b.q * 100.0).round() / 100.0;
                                changed = true;
                            }
                        });
                    });

                if changed {
                    updates.push((i, *b));
                }
            }
        });

        if !updates.is_empty() {
            app.ensure_editable_slot();
            for (i, band) in updates {
                app.slots[app.active_slot].bands[i] = band;
                app.hid.set_peq_band(i, band);
            }
            app.flash_dirty = true;
        }
    });

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Preset File").color(TEXT_DIM));
        ui.add(egui::TextEdit::singleline(&mut app.preset_name_input).desired_width(136.0));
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
                    app.ensure_editable_slot();
                    app.slots[app.active_slot] = loaded;
                    app.preset_name_input = name.clone();
                    app.selected_saved_preset = Some(name);
                    app.sync_active_slot();
                    app.export_notice = format!("Loaded into Slot {} ({})", app.active_slot + 1, path.display());
                }
                None => app.export_notice = format!("Parse failed: {}", path.display()),
            }
        }

        if ui.button("Flatten").clicked() {
            app.ensure_editable_slot();
            let s = &mut app.slots[app.active_slot];
            s.preamp_db = 0.0;
            s.bands = flat_bands();
            app.sync_active_slot();
            app.export_notice = format!("Reset Slot {} to Flat 0 dB.", app.active_slot + 1);
        }

        ui.separator();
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
            ui.colored_label(OK_GREEN, &app.export_notice);
        }
    });
}
