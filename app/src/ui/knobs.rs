// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)

use eframe::egui::{self, Pos2, Response, Sense, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnobNavEvent {
    None,
    NextField,
    PrevField,
    NextBand,
    PrevBand,
}

fn parse_knob_input(raw: &str, is_log_freq: bool) -> Option<f32> {
    let s = raw.trim().to_ascii_lowercase();
    let (num_str, mult) = if let Some(prefix) = s.strip_suffix("khz").or_else(|| s.strip_suffix('k')) {
        (prefix.trim(), 1000.0_f32)
    } else {
        (s.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-'), 1.0_f32)
    };
    let parsed = num_str.parse::<f32>().ok()? * mult;
    if !parsed.is_finite() {
        return None;
    }
    if is_log_freq {
        Some(parsed.clamp(20.0, 20_000.0).log10())
    } else {
        Some(parsed)
    }
}

fn format_knob_edit(val: f32, is_log_freq: bool, span: f32) -> String {
    if is_log_freq {
        format!("{:.0}", 10.0_f32.powf(val).clamp(20.0, 20_000.0))
    } else if span > 100.0 {
        format!("{:.1}", val)
    } else {
        format!("{:.2}", val)
    }
}

/// Clean flat rotary knob: drag vertically to turn, scroll to nudge, double-click to reset.
pub fn rotary_knob(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    size: f32,
    label: &str,
    val_text: &str,
    active: bool,
) -> Response {
    rotary_knob_ex(ui, value, range, default_val, size, label, val_text, active, false, 0.0, false).0
}

/// Extended rotary knob supporting log10-Hz keyboard parsing, spreadsheet Tab/Arrow nav, and focus request.
#[allow(clippy::too_many_arguments)]
pub fn rotary_knob_ex(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    size: f32,
    label: &str,
    val_text: &str,
    active: bool,
    is_log_freq: bool,
    arrow_step: f32,
    request_edit: bool,
) -> (Response, KnobNavEvent) {
    let (lo, hi) = (*range.start(), *range.end());
    let span = (hi - lo).max(1e-6);
    let desired = Vec2::new(size.max(40.0), size + 34.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let mut nav = KnobNavEvent::None;

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if resp.double_clicked() {
        *value = default_val;
        resp.mark_changed();
    }
    if resp.dragged() {
        let delta = -resp.drag_delta().y;
        // Desktop mouse feel: ~180 px full sweep (Shift = fine precision).
        let sens = if ui.input(|i| i.modifiers.shift) { 0.0012 } else { 0.0055 };
        let next = (*value + delta * span * sens).clamp(lo, hi);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            resp.mark_changed();
        }
    }
    let page_scrolling = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("sp_page_scrolling")).unwrap_or(false));
    let ptr_over = ui.input(|i| i.pointer.hover_pos().map(|p| rect.expand(4.0).contains(p)).unwrap_or(false));
    if ptr_over && !page_scrolling {
        let scroll = ui.input(|i| {
            if i.raw_scroll_delta.y.abs() > 0.1 {
                i.raw_scroll_delta.y
            } else {
                i.smooth_scroll_delta.y
            }
        });
        if scroll.abs() > 0.1 {
            let eff_ticks = crate::ui::controls::normalized_scroll_steps(ui, resp.id, scroll);
            if eff_ticks != 0 {
                let shift = ui.input(|i| i.modifiers.shift);
                let next = if is_log_freq {
                    let hz = 10.0_f32.powf(*value).clamp(20.0, 20_000.0);
                    let st = if shift { 1.0 } else { (hz * 0.02).max(1.0) };
                    (hz + eff_ticks as f32 * st).round().clamp(20.0, 20_000.0).log10()
                } else {
                    // Use caller's exact arrow_step so integer-rounded knobs never get stuck.
                    let step = if arrow_step > 0.0 {
                        if shift { arrow_step * 0.25 } else { arrow_step }
                    } else if shift {
                        span * 0.005
                    } else {
                        span * 0.02
                    };
                    (*value + eff_ticks as f32 * step).clamp(lo, hi)
                };
                if (next - *value).abs() > 1e-4 {
                    *value = next;
                    resp.mark_changed();
                }
            }
            ui.ctx().input_mut(|i| {
                i.raw_scroll_delta.y = 0.0;
                i.smooth_scroll_delta.y = 0.0;
            });
        }
    }

    if ui.is_rect_visible(rect) || request_edit {
        let p = ui.painter_at(rect);
        // Leave room for the outer arc (r + 3.0) plus half-stroke (1.0) + 1 px AA margin inside rect.
        let center = Pos2::new(rect.center().x, rect.top() + size * 0.5);
        let r = (size * 0.5 - 5.0).max(8.0);
        let norm = ((*value - lo) / span).clamp(0.0, 1.0);

        let a_start = 135.0_f32.to_radians();
        let a_sweep = 270.0_f32.to_radians();
        let a_cur = a_start + norm * a_sweep;

        let arc_pts = |a0: f32, a1: f32, radius: f32| -> Vec<Pos2> {
            let segs = 20;
            (0..=segs)
                .map(|i| {
                    let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
                    Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
                })
                .collect()
        };

        let edit_id = resp.id.with("knob_edit_active");
        let buf_id = resp.id.with("knob_edit_buf");
        if request_edit {
            let init_txt = format_knob_edit(*value, is_log_freq, span);
            ui.ctx().data_mut(|d| {
                d.insert_temp(edit_id, true);
                d.insert_temp(buf_id, init_txt);
            });
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
        }
        let editing = ui.ctx().data(|d| d.get_temp::<bool>(edit_id).unwrap_or(false));
        let focused = resp.hovered() || resp.dragged() || editing;
        let non_default = (*value - default_val).abs() > span * 0.005;

        p.add(egui::Shape::line(
            arc_pts(a_start, a_start + a_sweep, r + 3.0),
            Stroke::new(2.0_f32, crate::theme::hairline()),
        ));
        let arc_col = if focused {
            crate::theme::accent()
        } else if active && non_default {
            crate::theme::text_on_surface()
        } else if active {
            crate::theme::dim_on_surface()
        } else {
            crate::theme::hairline()
        };
        p.add(egui::Shape::line(
            arc_pts(a_start, a_cur, r + 3.0),
            Stroke::new(2.0_f32, arc_col),
        ));

        let fill = if resp.dragged() {
            crate::theme::surface_active()
        } else if resp.hovered() {
            crate::theme::surface_hover()
        } else {
            crate::theme::surface()
        };
        p.circle_filled(center, r, fill);
        p.circle_stroke(center, r, Stroke::new(1.0_f32, if focused { crate::theme::accent() } else { crate::theme::hairline() }));

        let ptr_end = Pos2::new(center.x + a_cur.cos() * (r - 2.0), center.y + a_cur.sin() * (r - 2.0));
        let ptr_start = Pos2::new(center.x + a_cur.cos() * (r * 0.35), center.y + a_cur.sin() * (r * 0.35));
        let ptr_col = if focused {
            crate::theme::accent()
        } else if active {
            crate::theme::text_on_surface()
        } else {
            crate::theme::dim_on_surface()
        };
        p.line_segment([ptr_start, ptr_end], Stroke::new(1.8_f32, ptr_col));

        let val_font_sz = if size >= 68.0 { 13.0 } else { 11.5 };
        let lbl_font_sz = if size >= 68.0 { 10.0 } else { 9.5 };
        let val_rect = egui::Rect::from_min_max(
            Pos2::new(rect.left() - 6.0, center.y + r + 3.0),
            Pos2::new(rect.right() + 6.0, center.y + r + 3.0 + val_font_sz + 5.0),
        );
        if editing {
            let mut buf = ui
                .ctx()
                .data(|d| d.get_temp::<String>(buf_id))
                .unwrap_or_else(|| format_knob_edit(*value, is_log_freq, span));

            // Consume Tab / Shift+Tab / Ctrl+Arrow / Up / Down before TextEdit eats them
            let (tab, shift, ctrl, enter, esc, up, down, left, right, c_up, c_down) = ui.input_mut(|i| {
                let sh = i.modifiers.shift;
                let ct = i.modifiers.ctrl || i.modifiers.command;
                let t = i.consume_key(if sh { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE }, egui::Key::Tab);
                let l = ct && i.consume_key(i.modifiers, egui::Key::ArrowLeft);
                let r_key = ct && i.consume_key(i.modifiers, egui::Key::ArrowRight);
                let cu = ct && i.consume_key(i.modifiers, egui::Key::ArrowUp);
                let cd = ct && i.consume_key(i.modifiers, egui::Key::ArrowDown);
                let u = !ct && i.consume_key(if sh { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE }, egui::Key::ArrowUp);
                let d_key = !ct && i.consume_key(if sh { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE }, egui::Key::ArrowDown);
                (
                    t,
                    sh,
                    ct,
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                    u,
                    d_key,
                    l,
                    r_key,
                    cu,
                    cd,
                )
            });

            if (up || down) && arrow_step > 0.0 {
                let dir = if up { 1.0_f32 } else { -1.0_f32 };
                let base = parse_knob_input(&buf, is_log_freq).unwrap_or(*value);
                let next = if is_log_freq {
                    let hz = 10.0_f32.powf(base).clamp(20.0, 20_000.0);
                    let st = if shift { 1.0 } else { (hz * 0.01).max(arrow_step) };
                    (hz + dir * st).round().clamp(20.0, 20_000.0).log10()
                } else {
                    let st = if shift { arrow_step * 0.2 } else { arrow_step };
                    (base + dir * st).clamp(lo, hi)
                };
                if (next - *value).abs() > 1e-4 {
                    *value = next;
                    resp.mark_changed();
                }
                buf = format_knob_edit(*value, is_log_freq, span);
                ui.ctx().data_mut(|d| d.insert_temp(buf_id, buf.clone()));
            }

            let te_resp = ui.put(
                val_rect,
                egui::TextEdit::singleline(&mut buf)
                    .horizontal_align(egui::Align::Center)
                    .font(egui::FontId::proportional(11.0))
                    .margin(egui::Margin::symmetric(1.0, 0.0)),
            );
            if request_edit || (!te_resp.has_focus() && !enter && !esc && !tab && !left && !right && !c_up && !c_down) {
                te_resp.request_focus();
            }
            if esc {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_id, false);
                    d.remove::<String>(buf_id);
                });
            } else if tab || left || right || c_up || c_down || enter || (te_resp.lost_focus() && !up && !down) {
                if let Some(parsed) = parse_knob_input(&buf, is_log_freq) {
                    let next = parsed.clamp(lo, hi);
                    if (next - *value).abs() > 1e-4 {
                        *value = next;
                        resp.mark_changed();
                    }
                }
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_id, false);
                    d.remove::<String>(buf_id);
                });
                nav = if (tab && shift) || (ctrl && c_up) {
                    KnobNavEvent::PrevField
                } else if tab || (ctrl && c_down) {
                    KnobNavEvent::NextField
                } else if ctrl && right {
                    KnobNavEvent::NextBand
                } else if ctrl && left {
                    KnobNavEvent::PrevBand
                } else {
                    KnobNavEvent::None
                };
            } else {
                ui.ctx().data_mut(|d| d.insert_temp(buf_id, buf));
            }
        } else {
            let val_resp = ui
                .interact(val_rect, resp.id.with("knob_val_hit"), Sense::click())
                .on_hover_text("Click to type | Up/Down: adjust (Shift=fine) | Ctrl+Arrows: navigate | Tab/Shift+Tab: next/prev");
            if val_resp.clicked() {
                let init_txt = format_knob_edit(*value, is_log_freq, span);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_id, true);
                    d.insert_temp(buf_id, init_txt);
                });
            }
            if val_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                p.line_segment(
                    [Pos2::new(val_rect.left() + 8.0, val_rect.bottom() - 1.0), Pos2::new(val_rect.right() - 8.0, val_rect.bottom() - 1.0)],
                    Stroke::new(1.0_f32, crate::theme::accent()),
                );
            }
            p.text(
                Pos2::new(rect.center().x, center.y + r + 4.0),
                egui::Align2::CENTER_TOP,
                val_text,
                egui::FontId::proportional(val_font_sz),
                if active { crate::theme::text_on_surface() } else { crate::theme::dim_on_surface() },
            );
        }
        p.text(
            Pos2::new(rect.center().x, center.y + r + 6.0 + val_font_sz),
            egui::Align2::CENTER_TOP,
            label,
            egui::FontId::proportional(lbl_font_sz),
            crate::theme::dim_on_surface(),
        );
    }

    (resp, nav)
}
