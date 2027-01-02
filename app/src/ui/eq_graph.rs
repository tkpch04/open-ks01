// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use crate::peq::{total_response_db, BandType, PeqBand, NUM_BANDS};
use crate::rta::{rta_curve_freq_hz, RTA_CURVE_PTS, RTA_MAX_DB, RTA_MIN_DB};

use eframe::egui::{self, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

pub struct EqGraphCache {
    key: u64,
    eq_db: Vec<f32>,
    pred_eq_db: [f32; RTA_CURVE_PTS],
}

impl Default for EqGraphCache {
    fn default() -> Self {
        Self {
            key: 0,
            eq_db: Vec::new(),
            pred_eq_db: [0.0; RTA_CURVE_PTS],
        }
    }
}

fn eq_cache_key(bands: &[PeqBand; NUM_BANDS], preamp_db: f32, peq_enabled: bool, steps: usize) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(0x100000001b3);
    };
    mix(&mut h, steps as u64);
    mix(&mut h, u64::from(peq_enabled));
    mix(&mut h, preamp_db.to_bits() as u64);
    for b in bands {
        mix(&mut h, b.kind as u64);
        mix(&mut h, b.ch as u64);
        mix(&mut h, b.freq_hz.to_bits() as u64);
        mix(&mut h, b.gain_db.to_bits() as u64);
        mix(&mut h, b.q.to_bits() as u64);
    }
    h
}

fn draw_backed_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: egui::Align2,
    text: &str,
    font: egui::FontId,
    fg: egui::Color32,
    bg: egui::Color32,
) {
    let galley = painter.layout_no_wrap(text.to_string(), font, fg);
    let r = align.anchor_size(pos, galley.size()).expand2(Vec2::new(2.0, 0.5));
    painter.rect_filled(r, Rounding::same(1.0), bg);
    painter.galley(align.anchor_size(pos, galley.size()).min, galley, fg);
}

pub fn draw_eq_graph(app: &mut OpenKs01App, ui: &mut egui::Ui, height: f32) {
    let desired = Vec2::new(ui.available_width(), height.max(120.0));
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(2.0), crate::theme::bg());
    painter.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, crate::theme::hairline()));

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

    let bg_col = crate::theme::bg();
    let grid_col = crate::theme::blend(bg_col, crate::theme::hairline(), 0.55);
    let zero_col = crate::theme::blend(crate::theme::hairline(), crate::theme::text(), 0.30);
    for &f in &[20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0] {
        let x = freq_to_x(f);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, grid_col));
        let lbl = if f >= 1000.0 { format!("{}k", (f / 1000.0) as u32) } else { format!("{}", f as u32) };
        draw_backed_text(
            &painter,
            Pos2::new(x + 4.0, rect.bottom() - 14.0),
            egui::Align2::LEFT_TOP,
            &lbl,
            egui::FontId::proportional(10.5),
            crate::theme::dim(),
            bg_col,
        );
    }
    for &db in &[-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = db_to_y(db);
        let col = if db == 0.0 { zero_col } else { grid_col };
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0_f32, col));
        draw_backed_text(
            &painter,
            Pos2::new(rect.left() + 4.0, y - 13.0),
            egui::Align2::LEFT_TOP,
            &format!("{:+.0}", db),
            egui::FontId::proportional(10.5),
            crate::theme::dim(),
            bg_col,
        );
    }

    let vis = app.visible_bands.clamp(1, NUM_BANDS);
    let nearest_band = |bands: &[PeqBand], pos: Pos2, max_d: f32| -> Option<usize> {
        bands
            .iter()
            .take(vis)
            .enumerate()
            .map(|(i, b)| (i, Pos2::new(freq_to_x(b.freq_hz as f64), db_to_y(b.gain_db as f64)).distance(pos)))
            .filter(|&(_, d)| d < max_d)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };

    let hovered_band = response.hover_pos().and_then(|p| nearest_band(&app.slots[app.active_slot].bands, p, 18.0));
    let mut live_send: Option<(usize, PeqBand, bool)> = None;

    if response.double_clicked() {
        if let Some(idx) = response
            .interact_pointer_pos()
            .and_then(|p| nearest_band(&app.slots[app.active_slot].bands, p, 20.0))
        {
            app.ensure_editable_slot();
            let b = &mut app.slots[app.active_slot].bands[idx];
            b.gain_db = 0.0;
            live_send = Some((idx, *b, true));
            app.dragging_band = None;
        }
    }

    let page_scrolling = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("sp_page_scrolling")).unwrap_or(false));
    if !page_scrolling {
        if let Some(idx) = app.dragging_band.or(hovered_band) {
            let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
            if scroll_y.abs() > 0.1 {
                app.ensure_editable_slot();
                let factor = if scroll_y > 0.0 { 1.06 } else { 1.0 / 1.06 };
                let b = &mut app.slots[app.active_slot].bands[idx];
                b.q = (((b.q * factor) * 100.0).round() / 100.0).clamp(0.2, 12.0);
                live_send = Some((idx, *b, true));
                ui.ctx().input_mut(|i| {
                    i.raw_scroll_delta.y = 0.0;
                    i.smooth_scroll_delta.y = 0.0;
                });
            }
        }
    }

    if response.clicked() {
        if let Some(idx) = response
            .interact_pointer_pos()
            .and_then(|p| nearest_band(&app.slots[app.active_slot].bands, p, 20.0))
        {
            app.selected_eq_band = idx;
        }
    }

    if response.drag_started() {
        app.dragging_band = response
            .interact_pointer_pos()
            .and_then(|p| nearest_band(&app.slots[app.active_slot].bands, p, 20.0));
        if let Some(idx) = app.dragging_band {
            app.selected_eq_band = idx;
            app.ensure_editable_slot();
        }
    }
    if response.dragged() {
        if let (Some(idx), Some(pos)) = (app.dragging_band, response.interact_pointer_pos()) {
            let b = &mut app.slots[app.active_slot].bands[idx];
            b.freq_hz = x_to_freq(pos.x).round().clamp(20.0, 20_000.0);
            b.gain_db = ((y_to_db(pos.y) * 10.0).round() / 10.0).clamp(-15.0, 15.0);
            live_send = Some((idx, *b, false));
            ui.ctx().request_repaint();
        }
    }
    if response.drag_stopped() {
        if let Some(idx) = app.dragging_band.take() {
            live_send = Some((idx, app.slots[app.active_slot].bands[idx], true));
        }
    }

    let slot = &app.slots[app.active_slot];
    let steps = (rect.width() as usize / 2).max(160);
    let cache_key = eq_cache_key(&slot.bands, slot.preamp_db, app.peq_enabled, steps);
    if app.eq_graph_cache.key != cache_key || app.eq_graph_cache.eq_db.len() != steps + 1 {
        app.eq_graph_cache.eq_db.clear();
        app.eq_graph_cache.eq_db.reserve(steps + 1);
        for s in 0..=steps {
            let x = rect.left() + (s as f32 / steps as f32) * rect.width();
            let f = x_to_freq(x) as f64;
            app.eq_graph_cache
                .eq_db
                .push(total_response_db(&slot.bands, slot.preamp_db, app.peq_enabled, f) as f32);
        }
        for i in 0..RTA_CURVE_PTS {
            let f = rta_curve_freq_hz(i) as f64;
            app.eq_graph_cache.pred_eq_db[i] =
                total_response_db(&slot.bands, slot.preamp_db, app.peq_enabled, f) as f32;
        }
        app.eq_graph_cache.key = cache_key;
    }

    // Real-time WASAPI loopback RTA (drawn behind EQ curve and nodes)
    if app.rta_enabled {
        let snap = app.rta.snapshot();
        let rta_db_to_y = |db: f32| -> f32 {
            let norm = ((db - RTA_MIN_DB) / (RTA_MAX_DB - RTA_MIN_DB)).clamp(0.0, 1.0);
            rect.bottom() - norm * rect.height()
        };

        // Separate RTA dBFS scale on right edge (0 dBFS inset from top border so it never clips)
        for &rta_db in &[0.0_f32, -24.0, -48.0, -72.0] {
            let (pos, align, lbl) = if rta_db == 0.0 {
                (
                    Pos2::new(rect.right() - 6.0, rect.top() + 4.0),
                    egui::Align2::RIGHT_TOP,
                    "0 dBFS".to_string(),
                )
            } else {
                (
                    Pos2::new(rect.right() - 6.0, rta_db_to_y(rta_db)),
                    egui::Align2::RIGHT_CENTER,
                    format!("{rta_db:.0}"),
                )
            };
            draw_backed_text(
                &painter,
                pos,
                align,
                &lbl,
                egui::FontId::proportional(9.5),
                crate::theme::dim(),
                bg_col,
            );
        }

        let silent_while_streaming = app.usb_streaming && snap.silent_ms >= 1500;
        let win_rta_dead = matches!(snap.status, crate::rta::RtaStatus::Unavailable(_)) || silent_while_streaming;
        if win_rta_dead && app.hid.is_connected() && app.dev_spec_valid && !app.dev_level_dsd {
            let inv_n = 1.0 / (RTA_CURVE_PTS - 1) as f32;
            let mut rta_pts: Vec<Pos2> = Vec::with_capacity(RTA_CURVE_PTS);
            for i in 0..RTA_CURVE_PTS {
                let frac = i as f32 * inv_n;
                let pos = frac * 47.0;
                let idx = (pos.floor() as usize).min(46);
                let t = pos - idx as f32;
                let p0 = app.dev_spec_smooth_db[idx.saturating_sub(1)];
                let p1 = app.dev_spec_smooth_db[idx];
                let p2 = app.dev_spec_smooth_db[idx + 1];
                let p3 = app.dev_spec_smooth_db[(idx + 2).min(47)];
                let t2 = t * t;
                let t3 = t2 * t;
                let db = 0.5
                    * ((2.0 * p1)
                        + (-p0 + p2) * t
                        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
                let x = rect.left() + frac * rect.width();
                rta_pts.push(Pos2::new(x, rta_db_to_y(db.clamp(RTA_MIN_DB, RTA_MAX_DB))));
            }
            if rta_pts.len() >= 2 {
                let txt_c = crate::theme::text();
                let fill_top = egui::Color32::from_rgba_unmultiplied(txt_c.r(), txt_c.g(), txt_c.b(), 18);
                let fill_bot = egui::Color32::from_rgba_unmultiplied(txt_c.r(), txt_c.g(), txt_c.b(), 0);
                let stroke_c = egui::Color32::from_rgba_unmultiplied(txt_c.r(), txt_c.g(), txt_c.b(), 54);
                let mut mesh = egui::Mesh::default();
                let y_bot = rect.bottom();
                for w in rta_pts.windows(2) {
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(w[0], fill_top);
                    mesh.colored_vertex(w[1], fill_top);
                    mesh.colored_vertex(Pos2::new(w[1].x, y_bot), fill_bot);
                    mesh.colored_vertex(Pos2::new(w[0].x, y_bot), fill_bot);
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base, base + 2, base + 3);
                }
                painter.add(egui::Shape::mesh(mesh));
                painter.add(egui::Shape::line(rta_pts, Stroke::new(1.0_f32, stroke_c)));

                if app.rta_show_predicted {
                    let pred_pts: Vec<Pos2> = (0..RTA_CURVE_PTS)
                        .map(|i| {
                            let frac = i as f32 * inv_n;
                            let pos = frac * 47.0;
                            let idx = (pos.floor() as usize).min(46);
                            let t = pos - idx as f32;
                            let p0 = app.dev_spec_smooth_db[idx.saturating_sub(1)];
                            let p1 = app.dev_spec_smooth_db[idx];
                            let p2 = app.dev_spec_smooth_db[idx + 1];
                            let p3 = app.dev_spec_smooth_db[(idx + 2).min(47)];
                            let t2 = t * t;
                            let t3 = t2 * t;
                            let base_db = 0.5
                                * ((2.0 * p1)
                                    + (-p0 + p2) * t
                                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
                            let pred = (base_db + app.eq_graph_cache.pred_eq_db[i])
                                .clamp(RTA_MIN_DB, RTA_MAX_DB);
                            let x = rect.left() + frac * rect.width();
                            Pos2::new(x, rta_db_to_y(pred))
                        })
                        .collect();
                    let acc = crate::theme::accent();
                    let pred_c = egui::Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 125);
                    painter.add(egui::Shape::line(pred_pts, Stroke::new(1.0_f32, pred_c)));
                }
            }
            let legend = if app.rta_show_predicted {
                "Input spectrum (before KS01 DSP, device) | Predicted"
            } else {
                "Input spectrum (before KS01 DSP, device)"
            };
            draw_backed_text(
                &painter,
                Pos2::new(rect.left() + 34.0, rect.top() + 6.0),
                egui::Align2::LEFT_TOP,
                legend,
                egui::FontId::proportional(10.5),
                crate::theme::dim(),
                bg_col,
            );
        } else if win_rta_dead {
            let msg = if app.hid.is_connected() && app.dev_level_dsd {
                "RTA unavailable (DSD direct)"
            } else {
                "RTA unavailable (exclusive mode?)"
            };
            draw_backed_text(
                &painter,
                Pos2::new(rect.left() + 34.0, rect.top() + 6.0),
                egui::Align2::LEFT_TOP,
                msg,
                egui::FontId::proportional(10.5),
                crate::theme::warn_col(),
                bg_col,
            );
        } else if snap.status == crate::rta::RtaStatus::Running {
            let inv_n = 1.0 / (RTA_CURVE_PTS - 1) as f32;
            let mut rta_pts: Vec<Pos2> = Vec::with_capacity(RTA_CURVE_PTS);
            for i in 0..RTA_CURVE_PTS {
                let x = rect.left() + (i as f32 * inv_n) * rect.width();
                rta_pts.push(Pos2::new(x, rta_db_to_y(snap.curve_db[i])));
            }
            if rta_pts.len() >= 2 {
                let txt_c = crate::theme::text();
                let fill_top = egui::Color32::from_rgba_unmultiplied(txt_c.r(), txt_c.g(), txt_c.b(), 18);
                let fill_bot = egui::Color32::from_rgba_unmultiplied(txt_c.r(), txt_c.g(), txt_c.b(), 0);
                let stroke_c = egui::Color32::from_rgba_unmultiplied(txt_c.r(), txt_c.g(), txt_c.b(), 54);
                let mut mesh = egui::Mesh::default();
                let y_bot = rect.bottom();
                for w in rta_pts.windows(2) {
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(w[0], fill_top);
                    mesh.colored_vertex(w[1], fill_top);
                    mesh.colored_vertex(Pos2::new(w[1].x, y_bot), fill_bot);
                    mesh.colored_vertex(Pos2::new(w[0].x, y_bot), fill_bot);
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base, base + 2, base + 3);
                }
                painter.add(egui::Shape::mesh(mesh));
                painter.add(egui::Shape::line(rta_pts, Stroke::new(1.0_f32, stroke_c)));

                if app.rta_show_predicted {
                    let pred_pts: Vec<Pos2> = (0..RTA_CURVE_PTS)
                        .map(|i| {
                            let x = rect.left() + (i as f32 * inv_n) * rect.width();
                            let pred = (snap.curve_db[i] + app.eq_graph_cache.pred_eq_db[i])
                                .clamp(RTA_MIN_DB, RTA_MAX_DB);
                            Pos2::new(x, rta_db_to_y(pred))
                        })
                        .collect();
                    let acc = crate::theme::accent();
                    let pred_c = egui::Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 125);
                    painter.add(egui::Shape::line(pred_pts, Stroke::new(1.0_f32, pred_c)));
                }
            }

            let legend = if app.rta_show_predicted {
                "Input spectrum (before KS01 DSP) | Predicted"
            } else {
                "Input spectrum (before KS01 DSP)"
            };
            draw_backed_text(
                &painter,
                Pos2::new(rect.left() + 34.0, rect.top() + 6.0),
                egui::Align2::LEFT_TOP,
                legend,
                egui::FontId::proportional(10.0),
                crate::theme::dim(),
                bg_col,
            );
        }
    }

    if app.peq_enabled && slot.preamp_db.abs() >= 0.05 {
        let y_pre = db_to_y(slot.preamp_db as f64);
        let dash = 6.0_f32;
        let mut x = rect.left();
        while x < rect.right() {
            let x2 = (x + dash).min(rect.right());
            painter.line_segment([Pos2::new(x, y_pre), Pos2::new(x2, y_pre)], Stroke::new(1.0_f32, crate::theme::dim()));
            x += dash * 1.8;
        }
        draw_backed_text(
            &painter,
            Pos2::new(rect.right() - 8.0, y_pre - 12.0),
            egui::Align2::RIGHT_TOP,
            &format!("PRE {:+.1} dB", slot.preamp_db),
            egui::FontId::proportional(10.0),
            crate::theme::text(),
            bg_col,
        );
    }

    let pts: Vec<Pos2> = app
        .eq_graph_cache
        .eq_db
        .iter()
        .enumerate()
        .map(|(s, &db)| {
            let x = rect.left() + (s as f32 / steps as f32) * rect.width();
            Pos2::new(x, db_to_y(db as f64))
        })
        .collect();

    let curve_col = if app.peq_enabled { crate::theme::text() } else { crate::theme::dim() };
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, curve_col)));

    let focus = app.dragging_band.or(hovered_band);
    let node_positions: Vec<Pos2> = slot
        .bands
        .iter()
        .take(vis)
        .map(|b| Pos2::new(freq_to_x(b.freq_hz as f64), db_to_y(b.gain_db as f64)))
        .collect();

    for (i, b) in slot.bands.iter().take(vis).enumerate() {
        let p = node_positions[i];
        let is_focus = focus == Some(i);
        let is_bypassed = !app.peq_enabled || b.kind == BandType::Bypass;
        if is_focus {
            painter.circle_stroke(p, 9.0, Stroke::new(1.5_f32, crate::theme::accent()));
            painter.circle_filled(p, 5.0, crate::theme::accent());
        } else if is_bypassed {
            painter.circle_filled(p, 4.2, bg_col);
            painter.circle_stroke(p, 4.2, Stroke::new(1.4_f32, crate::theme::text()));
        } else {
            painter.circle_filled(p, 4.2, crate::theme::text());
        }
    }

    // Pass 2: node numbers with overlap avoidance + dark backing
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

        painter.rect_filled(label_rect, Rounding::same(2.0), bg_col);
        painter.text(
            chosen,
            egui::Align2::CENTER_CENTER,
            lbl,
            egui::FontId::proportional(10.0),
            if is_focus { crate::theme::accent_text() } else { crate::theme::text() },
        );
    }

    if let Some(idx) = focus {
        let b = slot.bands[idx];
        draw_backed_text(
            &painter,
            Pos2::new(rect.right() - 8.0, rect.top() + 6.0),
            egui::Align2::RIGHT_TOP,
            &format!("B{} {}  {:.0} Hz  {:+.1} dB  Q {:.2}", idx + 1, b.kind.label(), b.freq_hz, b.gain_db, b.q),
            egui::FontId::proportional(11.0),
            crate::theme::text(),
            bg_col,
        );
    } else {
        draw_backed_text(
            &painter,
            Pos2::new(rect.right() - 8.0, rect.top() + 6.0),
            egui::Align2::RIGHT_TOP,
            "Drag node | 2x click = 0 dB | Scroll = Q | Shift = Fine",
            egui::FontId::proportional(10.5),
            crate::theme::dim(),
            bg_col,
        );
    }

    if let Some((idx, band, immediate)) = live_send {
        app.send_peq_band_throttled(idx, band, immediate);
    }
}
