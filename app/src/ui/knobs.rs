
use eframe::egui::{self, Pos2, Response, Sense, Stroke, Vec2};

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
    let (lo, hi) = (*range.start(), *range.end());
    let span = (hi - lo).max(1e-6);
    let desired = Vec2::new(size.max(40.0), size + 28.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());

    if resp.double_clicked() {
        *value = default_val;
        resp.mark_changed();
    }
    if resp.dragged() {
        let delta = -resp.drag_delta().y;
        let sens = if ui.input(|i| i.modifiers.shift) { 0.0005 } else { 0.0022 };
        let next = (*value + delta * span * sens).clamp(lo, hi);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            resp.mark_changed();
        }
    }
    let page_scrolling = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("sp_page_scrolling")).unwrap_or(false));
    let ptr_over = resp.hovered() && ui.input(|i| i.pointer.hover_pos().map(|p| rect.contains(p)).unwrap_or(false));
    if ptr_over && !page_scrolling {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let step = span * if ui.input(|i| i.modifiers.shift) { 0.002 } else { 0.008 };
            let next = (*value + scroll.signum() * step).clamp(lo, hi);
            if (next - *value).abs() > 1e-4 {
                *value = next;
                resp.mark_changed();
            }
            ui.ctx().input_mut(|i| {
                i.raw_scroll_delta.y = 0.0;
                i.smooth_scroll_delta.y = 0.0;
            });
        }
    }

    if ui.is_rect_visible(rect) {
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

        let focused = resp.hovered() || resp.dragged();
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

        // Numeric values always use primary text color (or dim when bypassed).
        // Clicking the numeric text opens an inline TextEdit for exact keyboard entry.
        let edit_id = resp.id.with("knob_edit_active");
        let buf_id = resp.id.with("knob_edit_buf");
        let val_rect = egui::Rect::from_min_max(
            Pos2::new(rect.left() - 4.0, center.y + r + 3.0),
            Pos2::new(rect.right() + 4.0, center.y + r + 18.0),
        );
        let editing = ui.ctx().data(|d| d.get_temp::<bool>(edit_id).unwrap_or(false));
        if editing {
            let mut buf = ui.ctx().data(|d| d.get_temp::<String>(buf_id)).unwrap_or_else(|| format!("{:.2}", *value));
            let te_resp = ui.put(
                val_rect,
                egui::TextEdit::singleline(&mut buf)
                    .horizontal_align(egui::Align::Center)
                    .font(egui::FontId::proportional(11.0))
                    .margin(egui::Margin::symmetric(1.0, 0.0)),
            );
            if !te_resp.has_focus() {
                te_resp.request_focus();
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if esc {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_id, false);
                    d.remove::<String>(buf_id);
                });
            } else if enter || te_resp.lost_focus() {
                let s = buf.trim().to_ascii_lowercase();
                let (num_str, mult) = if let Some(prefix) = s.strip_suffix("khz").or_else(|| s.strip_suffix('k')) {
                    (prefix.trim(), 1000.0_f32)
                } else {
                    (s.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-'), 1.0_f32)
                };
                if let Ok(parsed) = num_str.parse::<f32>() {
                    let next = (parsed * mult).clamp(lo, hi);
                    if (next - *value).abs() > 1e-4 {
                        *value = next;
                        resp.mark_changed();
                    }
                }
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_id, false);
                    d.remove::<String>(buf_id);
                });
            } else {
                ui.ctx().data_mut(|d| d.insert_temp(buf_id, buf));
            }
        } else {
            let val_resp = ui.interact(val_rect, resp.id.with("knob_val_hit"), Sense::click());
            if val_resp.clicked() {
                let init_txt = if *value >= 1000.0 && hi > 500.0 {
                    format!("{:.0}", *value)
                } else if span > 100.0 {
                    format!("{:.1}", *value)
                } else {
                    format!("{:.2}", *value)
                };
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_id, true);
                    d.insert_temp(buf_id, init_txt);
                });
            }
            if val_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
            }
            p.text(
                Pos2::new(rect.center().x, center.y + r + 5.0),
                egui::Align2::CENTER_TOP,
                val_text,
                egui::FontId::proportional(11.0),
                if active { crate::theme::text_on_surface() } else { crate::theme::dim_on_surface() },
            );
        }
        p.text(
            Pos2::new(rect.center().x, center.y + r + 17.0),
            egui::Align2::CENTER_TOP,
            label,
            egui::FontId::proportional(9.5),
            crate::theme::dim_on_surface(),
        );
    }

    resp
}
