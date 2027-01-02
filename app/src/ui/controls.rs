// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use eframe::egui::{self, Pos2, Rect, Response, Rounding, Sense, Stroke, Vec2};

#[derive(Clone, Copy)]
pub struct SliderOpts {
    pub allow_scroll: bool,
    pub allow_double_click_reset: bool,
    pub allow_type: bool,
}

impl Default for SliderOpts {
    fn default() -> Self {
        Self {
            allow_scroll: true,
            allow_double_click_reset: true,
            allow_type: false,
        }
    }
}

#[derive(Clone, Copy)]
struct SliderRamp {
    start_val: f32,
    target_val: f32,
    last_applied: f32,
    start_time: f64,
    duration: f64,
}

fn is_page_scrolling(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new("sp_page_scrolling")).unwrap_or(false))
}

fn parse_number(s: &str) -> Option<f32> {
    let cleaned: String = s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | ','))
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Click-to-type numeric pill. Clicking turns the label into a single-line TextEdit.
/// Enter or focus loss commits the clamped value; Esc cancels cleanly without closing parent panels.
pub fn editable_value_box(
    ui: &mut egui::Ui,
    id: egui::Id,
    current_val: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    width: f32,
    height: f32,
    display_text: String,
    seed_text: String,
) -> Option<f32> {
    let (lo, hi) = (*range.start(), *range.end());
    let edit_id = id.with("typing_buf");
    let editing = ui.ctx().data(|d| d.get_temp::<String>(edit_id));
    let mut committed = None;

    if let Some(mut buf) = editing {
        let te = ui.add_sized(
            [width, height],
            egui::TextEdit::singleline(&mut buf)
                .id(id.with("typing_te"))
                .desired_width(width),
        );
        if !te.has_focus() && !te.lost_focus() {
            te.request_focus();
        }
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        if esc {
            ui.ctx().data_mut(|d| {
                d.remove::<String>(edit_id);
                d.insert_temp(egui::Id::new("sp_esc_consumed"), true);
            });
        } else if enter || te.lost_focus() {
            if let Some(mut v) = parse_number(&buf) {
                v = v.clamp(lo, hi);
                if step > 0.0 {
                    v = ((v / step).round() * step).clamp(lo, hi);
                }
                if (v - current_val).abs() > 1e-4 {
                    committed = Some(v);
                }
            }
            ui.ctx().data_mut(|d| d.remove::<String>(edit_id));
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(edit_id, buf));
        }
    } else {
        let btn = egui::Button::new(
            egui::RichText::new(display_text)
                .size(12.0)
                .color(crate::theme::text_on_surface()),
        )
        .fill(crate::theme::surface())
        .stroke(Stroke::new(1.0_f32, crate::theme::hairline()))
        .rounding(Rounding::same(2.0));
        let resp = ui.add_sized([width, height], btn).on_hover_text("Click to type exact value");
        if resp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(edit_id, seed_text));
        }
    }
    committed
}

/// Hardware-style flat fader with centered notch detent, bipolar fill,
/// sticky magnetic snap, Shift-fine drag, scroll nudge, and double-click reset.
/// Normalize mouse wheel & precision touchpad deltas into discrete ±1 steps per notch,
/// completely independent of Windows "Lines to scroll" mouse settings.
pub fn normalized_scroll_steps(ui: &egui::Ui, id: egui::Id, raw_y: f32) -> i32 {
    if raw_y.abs() <= 0.1 {
        return 0;
    }
    let acc_id = id.with("scroll_acc");
    // Discrete mouse wheel notch (Windows sends 1..100+ px scaled by SPI_GETWHEELSCROLLLINES):
    // always emit exactly 1 step per notch so every user gets identical, predictable feel.
    if raw_y.abs() >= 8.0 {
        ui.ctx().data_mut(|d| d.insert_temp(acc_id, 0.0_f32));
        return raw_y.signum() as i32;
    }
    // Continuous precision touchpad stream: accumulate small deltas and emit 1 step per 24 px.
    let mut acc = ui.ctx().data(|d| d.get_temp::<f32>(acc_id)).unwrap_or(0.0);
    if acc * raw_y < 0.0 {
        acc = 0.0;
    }
    acc += raw_y;
    const TOUCHPAD_PX_PER_STEP: f32 = 24.0;
    let ticks = (acc / TOUCHPAD_PX_PER_STEP).trunc() as i32;
    if ticks != 0 {
        acc -= ticks as f32 * TOUCHPAD_PX_PER_STEP;
    }
    ui.ctx().data_mut(|d| d.insert_temp(acc_id, acc));
    ticks
}

pub fn precision_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    step: f32,
    width: f32,
    snap_radius: f32,
    bipolar: bool,
    fmt: impl Fn(f32) -> String,
) -> Response {
    precision_slider_ex(
        ui,
        value,
        range,
        default_val,
        step,
        width,
        snap_radius,
        bipolar,
        SliderOpts::default(),
        fmt,
    )
}

pub fn precision_slider_ex(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    step: f32,
    width: f32,
    snap_radius: f32,
    bipolar: bool,
    opts: SliderOpts,
    fmt: impl Fn(f32) -> String,
) -> Response {
    let (lo, hi) = (*range.start(), *range.end());
    let span = (hi - lo).max(1e-6);
    let pad_x = 5.0_f32;
    let total_h = 22.0_f32;

    let mut changed = false;
    let mut final_resp = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::click_and_drag());
        let x0 = rect.left() + pad_x;
        let x1 = rect.right() - pad_x;
        let track_w = (x1 - x0).max(1.0);
        let shift = ui.input(|i| i.modifiers.shift);

        let snap_round = |mut v: f32| -> f32 {
            v = v.clamp(lo, hi);
            if snap_radius > 0.0 && (v - default_val).abs() <= snap_radius {
                return default_val;
            }
            if step > 0.0 {
                v = ((v / step).round() * step).clamp(lo, hi);
            }
            v
        };

        let ramp_id = resp.id.with("click_ramp");
        let now = ui.input(|i| i.time);
        let mut visual_val = *value;

        let start_ramp = |ctx: &egui::Context, from: f32, target: f32| {
            let jump_frac = ((target - from).abs() / span).clamp(0.0, 1.0);
            let duration = (0.08 + 0.14 * jump_frac.sqrt() as f64).clamp(0.09, 0.22);
            ctx.data_mut(|d| {
                d.insert_temp(
                    ramp_id,
                    SliderRamp {
                        start_val: from,
                        target_val: target,
                        last_applied: from,
                        start_time: now,
                        duration,
                    },
                );
            });
            ctx.request_repaint();
        };

        if opts.allow_double_click_reset && resp.double_clicked() {
            if (*value - default_val).abs() > 1e-4 {
                if (default_val - *value).abs() > step.max(span * 0.02) {
                    start_ramp(ui.ctx(), *value, default_val);
                } else {
                    ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
                    *value = default_val;
                    visual_val = default_val;
                    changed = true;
                }
            }
        } else if resp.dragged() {
            ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
            let id = resp.id.with("raw_drag_val");
            let prev_raw = if resp.drag_started() {
                *value
            } else {
                ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(*value)
            };
            let sens = if shift { 0.25 } else { 0.85 };
            let raw_next = (prev_raw + (resp.drag_delta().x / track_w) * span * sens).clamp(lo, hi);
            ui.ctx().data_mut(|d| d.insert_temp(id, raw_next));
            let next = snap_round(raw_next);
            if (next - *value).abs() > 1e-4 {
                *value = next;
                visual_val = next;
                changed = true;
            }
        } else if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let frac = ((pos.x - x0) / track_w).clamp(0.0, 1.0);
                let next = snap_round(lo + frac * span);
                if (next - *value).abs() > 1e-4 {
                    if (next - *value).abs() > step.max(span * 0.02) {
                        start_ramp(ui.ctx(), *value, next);
                    } else {
                        ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
                        *value = next;
                        visual_val = next;
                        changed = true;
                    }
                }
            }
        } else if opts.allow_scroll
            && !is_page_scrolling(ui.ctx())
            && ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .map(|p| rect.expand2(Vec2::new(6.0, 6.0)).contains(p))
                    .unwrap_or(false)
            })
        {
            let scroll = ui.input(|i| {
                if i.raw_scroll_delta.y.abs() > 0.1 {
                    i.raw_scroll_delta.y
                } else {
                    i.smooth_scroll_delta.y
                }
            });
            if scroll.abs() > 0.1 {
                ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
                let eff_ticks = normalized_scroll_steps(ui, resp.id, scroll);
                if eff_ticks != 0 {
                    let d_step = if step > 0.0 { step } else { span * if shift { 0.005 } else { 0.01 } };
                    let raw = (*value + eff_ticks as f32 * d_step).clamp(lo, hi);
                    // Scroll wheel steps cleanly without magnetic snap_radius so it never traps at default_val
                    let next = if step > 0.0 {
                        ((raw / step).round() * step).clamp(lo, hi)
                    } else {
                        raw
                    };
                    if (next - *value).abs() > 1e-4 {
                        *value = next;
                        visual_val = next;
                        changed = true;
                    }
                }
                ui.ctx().input_mut(|i| {
                    i.raw_scroll_delta.y = 0.0;
                    i.smooth_scroll_delta.y = 0.0;
                });
            }
        }

        // Advance active click/double-click soft ramp (cubic ease-out)
        if let Some(mut ramp) = ui.ctx().data(|d| d.get_temp::<SliderRamp>(ramp_id)) {
            let ext_tol = step.max(span * 0.005) * 1.5;
            if (*value - ramp.last_applied).abs() > ext_tol {
                ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
            } else {
                let t = ((now - ramp.start_time) / ramp.duration).clamp(0.0, 1.0);
                if t >= 1.0 {
                    visual_val = ramp.target_val;
                    if (ramp.target_val - *value).abs() > 1e-4 {
                        *value = ramp.target_val;
                        changed = true;
                    }
                    ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
                } else {
                    let ease = (1.0 - (1.0 - t).powi(3)) as f32;
                    let raw = (ramp.start_val + (ramp.target_val - ramp.start_val) * ease).clamp(lo, hi);
                    visual_val = raw;
                    let q = if step > 0.0 {
                        ((raw / step).round() * step).clamp(lo, hi)
                    } else {
                        raw
                    };
                    if (q - *value).abs() > 1e-4 {
                        *value = q;
                        changed = true;
                    }
                    ramp.last_applied = *value;
                    ui.ctx().data_mut(|d| d.insert_temp(ramp_id, ramp));
                    ui.ctx().request_repaint();
                }
            }
        }

        if ui.is_rect_visible(rect) {
            let vis = ui.visuals();
            let p = ui.painter_at(rect);
            let cy = rect.center().y;
            let acc = crate::theme::accent();
            let line = crate::theme::hairline();
            let track_bg = crate::theme::blend(crate::theme::bg(), crate::theme::text(), 0.10);
            let txt_col = crate::theme::text();

            let frac_of = |v: f32| ((v - lo) / span).clamp(0.0, 1.0);
            let x_val = x0 + frac_of(visual_val) * track_w;
            let x_def = x0 + frac_of(default_val) * track_w;
            let at_def = (*value - default_val).abs() <= (step.max(0.01) * 0.6);

            let rail = Rect::from_min_max(Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy + 2.0));
            p.rect_filled(rail, Rounding::same(2.0), track_bg);
            p.rect_stroke(rail, Rounding::same(2.0), Stroke::new(1.0_f32, line));

            if default_val > lo + span * 0.02 && default_val < hi - span * 0.02 {
                let tick_col = if at_def { txt_col } else { crate::theme::dim() };
                p.line_segment(
                    [Pos2::new(x_def, cy - 7.0), Pos2::new(x_def, cy + 7.0)],
                    Stroke::new(if at_def { 1.5_f32 } else { 1.0_f32 }, tick_col),
                );
            }

            let x_origin = if bipolar { x_def } else { x0 };
            if (x_val - x_origin).abs() > 0.5 {
                let f_lo = x_origin.min(x_val);
                let f_hi = x_origin.max(x_val);
                let fill = Rect::from_min_max(Pos2::new(f_lo, cy - 2.0), Pos2::new(f_hi, cy + 2.0));
                p.rect_filled(fill, Rounding::same(2.0), acc);
            }

            let active = resp.hovered() || resp.dragged();
            let cap = Rect::from_center_size(Pos2::new(x_val, cy), Vec2::new(8.0, 14.0));
            p.rect_filled(cap, Rounding::same(2.0), vis.widgets.inactive.bg_fill);
            p.rect_stroke(
                cap,
                Rounding::same(2.0),
                Stroke::new(1.0_f32, if active { acc } else { txt_col }),
            );
            p.line_segment(
                [Pos2::new(x_val, cy - 4.0), Pos2::new(x_val, cy + 4.0)],
                Stroke::new(1.0_f32, if active { acc } else { txt_col }),
            );
        }

        let txt = fmt(*value);
        if opts.allow_type {
            let readout_w = if bipolar { 68.0 } else { 58.0 };
            let seed = if step >= 1.0 { format!("{:.0}", *value) } else { format!("{:.1}", *value) };
            if let Some(typed) = editable_value_box(ui, resp.id, *value, lo..=hi, step, readout_w, total_h, txt, seed) {
                ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
                *value = typed;
                changed = true;
            }
        } else {
            let readout_w = if bipolar { 44.0 } else { 38.0 };
            let readout = ui.add_sized(
                [readout_w, total_h],
                egui::Label::new(
                    egui::RichText::new(txt)
                        .size(12.0)
                        .color(crate::theme::text()),
                ),
            );
            if opts.allow_double_click_reset && readout.double_clicked() && (*value - default_val).abs() > 1e-4 {
                if (default_val - *value).abs() > step.max(span * 0.02) {
                    start_ramp(ui.ctx(), *value, default_val);
                } else {
                    ui.ctx().data_mut(|d| d.remove::<SliderRamp>(ramp_id));
                    *value = default_val;
                    changed = true;
                }
            }
        }

        if changed {
            resp.mark_changed();
        }
        final_resp = Some(resp);
    });

    final_resp.unwrap()
}

/// Studio console vertical fader (e.g. Preamp -12..+6 dB).
/// Drag / scroll updates `value` directly (returns `drag_changed = true`).
/// Double-click reset and typed exact entry return `direct_jump = Some(target)` so callers
/// can run safety confirmation (e.g. Preamp raise >= 1.5 dB) before applying.
pub fn vertical_fader(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    step: f32,
    height: f32,
    snap_radius: f32,
    marker_val: Option<f32>,
    fmt: impl Fn(f32) -> String,
) -> (bool, Option<f32>) {
    let (lo, hi) = (*range.start(), *range.end());
    let span = (hi - lo).max(1e-6);
    let pad_y = 10.0_f32;
    let total_w = 78.0_f32;
    let mut drag_changed = false;
    let mut direct_jump: Option<f32> = None;

    ui.vertical_centered(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::click_and_drag());
        let y_top = rect.top() + pad_y;
        let y_bot = rect.bottom() - pad_y;
        let track_h = (y_bot - y_top).max(1.0);
        let shift = ui.input(|i| i.modifiers.shift);

        let snap_round = |mut v: f32| -> f32 {
            v = v.clamp(lo, hi);
            if snap_radius > 0.0 && (v - default_val).abs() <= snap_radius {
                return default_val;
            }
            if step > 0.0 {
                v = ((v / step).round() * step).clamp(lo, hi);
            }
            v
        };

        if resp.double_clicked() {
            if (*value - default_val).abs() > 1e-4 {
                direct_jump = Some(default_val);
            }
        } else if resp.dragged() {
            let drag_id = id.with("vdrag_raw");
            let prev_raw = if resp.drag_started() {
                *value
            } else {
                ui.ctx().data(|d| d.get_temp::<f32>(drag_id)).unwrap_or(*value)
            };
            let sens = if shift { 0.20 } else { 0.72 };
            let raw_next = (prev_raw - (resp.drag_delta().y / track_h) * span * sens).clamp(lo, hi);
            ui.ctx().data_mut(|d| d.insert_temp(drag_id, raw_next));
            let next = snap_round(raw_next);
            if (next - *value).abs() > 1e-4 {
                *value = next;
                drag_changed = true;
            }
        } else if !is_page_scrolling(ui.ctx())
            && ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .map(|p| rect.expand2(Vec2::new(6.0, 4.0)).contains(p))
                    .unwrap_or(false)
            })
        {
            let scroll = ui.input(|i| {
                if i.raw_scroll_delta.y.abs() > 0.1 {
                    i.raw_scroll_delta.y
                } else {
                    i.smooth_scroll_delta.y
                }
            });
            if scroll.abs() > 0.1 {
                let eff_ticks = normalized_scroll_steps(ui, resp.id, scroll);
                if eff_ticks != 0 {
                    let d_step = if step > 0.0 { step } else { span * 0.01 };
                    let raw = (*value + eff_ticks as f32 * d_step).clamp(lo, hi);
                    let crossed_zero = (*value - default_val).abs() > 1e-4
                        && ((*value - default_val) * (raw - default_val) <= 0.0);
                    let next = if crossed_zero {
                        default_val
                    } else if step > 0.0 {
                        ((raw / step).round() * step).clamp(lo, hi)
                    } else {
                        raw
                    };
                    if (next - *value).abs() > 1e-4 {
                        *value = next;
                        drag_changed = true;
                    }
                }
                ui.ctx().input_mut(|i| {
                    i.raw_scroll_delta.y = 0.0;
                    i.smooth_scroll_delta.y = 0.0;
                });
            }
        }

        if ui.is_rect_visible(rect) {
            let p = ui.painter_at(rect);
            let cx = rect.center().x + 20.0;
            let acc = crate::theme::accent();
            let line = crate::theme::hairline();
            let txt = crate::theme::text();
            let dim = crate::theme::dim();
            let track_bg = crate::theme::blend(crate::theme::bg(), txt, 0.10);

            let val_to_y = |v: f32| y_bot - ((v - lo) / span).clamp(0.0, 1.0) * track_h;
            let y_val = val_to_y(*value);
            let y_def = val_to_y(default_val);

            // Scale ticks on the left
            for &tick_db in &[6.0_f32, 0.0, -6.0, -12.0, -15.0] {
                if tick_db >= lo - 0.01 && tick_db <= hi + 0.01 {
                    let ty = val_to_y(tick_db);
                    p.line_segment([Pos2::new(cx - 12.0, ty), Pos2::new(cx - 5.0, ty)], Stroke::new(1.0_f32, if tick_db == 0.0 { txt } else { line }));
                    let label = if (tick_db - (-15.0)).abs() < 0.01 {
                        "-15 dB".to_string()
                    } else {
                        format!("{tick_db:+.0}")
                    };
                    p.text(
                        Pos2::new(cx - 15.0, ty),
                        egui::Align2::RIGHT_CENTER,
                        label,
                        egui::FontId::proportional(11.0),
                        dim,
                    );
                }
            }

            // Recessed vertical rail
            let rail = Rect::from_min_max(Pos2::new(cx - 2.5, y_top), Pos2::new(cx + 2.5, y_bot));
            p.rect_filled(rail, Rounding::same(2.0), track_bg);
            p.rect_stroke(rail, Rounding::same(2.0), Stroke::new(1.0_f32, line));

            // Fill between 0 dB detent and current value
            if (y_val - y_def).abs() > 0.5 {
                let fill = Rect::from_min_max(
                    Pos2::new(cx - 2.5, y_val.min(y_def)),
                    Pos2::new(cx + 2.5, y_val.max(y_def)),
                );
                p.rect_filled(fill, Rounding::same(2.0), acc);
            }

            // Optional Auto-HR trim marker
            if let Some(m) = marker_val {
                if m < -0.05 {
                    let ym = val_to_y(m);
                    p.line_segment([Pos2::new(cx - 10.0, ym), Pos2::new(cx + 10.0, ym)], Stroke::new(1.8_f32, crate::theme::warn_col()));
                }
            }

            // Console fader cap (26 x 12 px) with center groove
            let active = resp.hovered() || resp.dragged();
            let cap = Rect::from_center_size(Pos2::new(cx, y_val), Vec2::new(26.0, 12.0));
            p.rect_filled(cap, Rounding::same(2.0), crate::theme::surface());
            p.rect_stroke(cap, Rounding::same(2.0), Stroke::new(1.2_f32, if active { acc } else { txt }));
            p.line_segment([Pos2::new(cx - 8.0, y_val), Pos2::new(cx + 8.0, y_val)], Stroke::new(1.2_f32, if active { acc } else { txt }));
        }

        ui.add_space(4.0);
        if let Some(typed) = editable_value_box(
            ui,
            id.with("vreadout"),
            *value,
            lo..=hi,
            step,
            72.0,
            22.0,
            fmt(*value),
            format!("{:.1}", *value),
        ) {
            direct_jump = Some(typed);
        }
    });

    (drag_changed, direct_jump)
}

#[derive(Clone, Debug)]
pub enum LevelJumpConfirm {
    PeqOff { reason: String },
    PreampRaise { target_db: f32, reason: String },
    SwitchSlot { slot: usize, reason: String },
    LoadPreset {
        name: String,
        loaded: crate::peq::PresetSlot,
        path_display: String,
        reason: String,
    },
    ImportApo {
        text: String,
        label: String,
        reason: String,
    },
}

impl LevelJumpConfirm {
    pub fn reason(&self) -> &str {
        match self {
            Self::PeqOff { reason }
            | Self::PreampRaise { reason, .. }
            | Self::SwitchSlot { reason, .. }
            | Self::LoadPreset { reason, .. }
            | Self::ImportApo { reason, .. } => reason,
        }
    }

    pub fn confirm_label(&self) -> &'static str {
        match self {
            Self::PeqOff { .. } => "Confirm PEQ Off",
            Self::PreampRaise { .. } => "Confirm Preamp",
            Self::SwitchSlot { .. } => "Confirm Slot Switch",
            Self::LoadPreset { .. } => "Confirm Load",
            Self::ImportApo { .. } => "Confirm Import",
        }
    }
}

/// Returns confirmation text when turning PEQ off would raise output >= 1.5 dB
/// (or when Auto-HR is on and firmware auto_trim_db is unavailable).
pub fn peq_off_confirm_reason(
    preamp_db: f32,
    auto_headroom: bool,
    auto_trim_db: Option<f32>,
) -> Option<String> {
    if auto_headroom {
        match auto_trim_db {
            Some(trim) => {
                let eff = preamp_db.min(trim);
                let jump = -eff;
                if jump >= 1.5 {
                    Some(format!(
                        "Turning PEQ off raises level +{jump:.1} dB ({eff:+.1} dB preamp/trim)."
                    ))
                } else {
                    None
                }
            }
            None => Some("Auto-HR trim is unknown; turning PEQ off may raise level.".to_string()),
        }
    } else {
        let jump = -preamp_db;
        if jump >= 1.5 {
            Some(format!(
                "Turning PEQ off raises level +{jump:.1} dB ({preamp_db:+.1} dB preamp)."
            ))
        } else {
            None
        }
    }
}

/// Returns confirmation text when a non-drag jump (double-click reset or typed entry)
/// raises preamp by >= 1.5 dB.
pub fn preamp_raise_confirm_reason(current_db: f32, target_db: f32) -> Option<String> {
    let delta = target_db - current_db;
    if delta >= 1.5 {
        Some(format!(
            "Raising preamp from {current_db:+.1} dB to {target_db:+.1} dB increases level by +{delta:.1} dB."
        ))
    } else {
        None
    }
}

/// Returns confirmation text when switching slots, loading a preset, or importing APO
/// would raise effective preamp by >= 1.5 dB (or when Auto-HR trim is unavailable).
pub fn preamp_transition_confirm_reason(
    action: &str,
    peq_enabled: bool,
    cur_preamp_db: f32,
    cur_auto_hr: bool,
    cur_auto_trim_db: Option<f32>,
    target_preamp_db: f32,
) -> Option<String> {
    if !peq_enabled {
        return None;
    }
    if cur_auto_hr {
        match cur_auto_trim_db {
            Some(trim) => {
                let eff = cur_preamp_db.min(trim);
                let delta = target_preamp_db - eff;
                if delta >= 1.5 {
                    Some(format!(
                        "{action} raises preamp from {eff:+.1} dB to {target_preamp_db:+.1} dB (+{delta:.1} dB)."
                    ))
                } else {
                    None
                }
            }
            None => Some(format!("Auto-HR trim is unknown; {action} may raise level.")),
        }
    } else {
        let delta = target_preamp_db - cur_preamp_db;
        if delta >= 1.5 {
            Some(format!(
                "{action} raises preamp from {cur_preamp_db:+.1} dB to {target_preamp_db:+.1} dB (+{delta:.1} dB)."
            ))
        } else {
            None
        }
    }
}

/// Shared inline confirmation banner used by both Parametric EQ and Signal Path tabs.
pub fn show_level_jump_banner(app: &mut crate::app::OpenKs01App, ui: &mut egui::Ui) {
    if !app.peq_enabled && matches!(app.confirm_level_jump, Some(LevelJumpConfirm::PeqOff { .. })) {
        app.confirm_level_jump = None;
    }
    let Some(confirm) = app.confirm_level_jump.clone() else {
        return;
    };
    let mut confirmed = false;
    let mut cancelled = false;
    ui.add_space(4.0);
    crate::theme::flat_surface_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(crate::theme::warn_on_surface(), format!("Warning: {}", confirm.reason()));
            if ui
                .button(
                    egui::RichText::new(confirm.confirm_label())
                        .strong()
                        .color(crate::theme::danger_on_surface()),
                )
                .clicked()
            {
                confirmed = true;
            }
            if ui.button("Cancel").clicked() {
                cancelled = true;
            }
        });
    });

    if cancelled {
        app.confirm_level_jump = None;
    } else if confirmed {
        app.confirm_level_jump = None;
        match confirm {
            LevelJumpConfirm::PeqOff { .. } => {
                app.peq_enabled = false;
                let s = &app.slots[app.active_slot];
                app.hid.set_preamp_dsp(
                    s.preamp_db,
                    false,
                    s.balance_db,
                    s.soft_clip,
                    app.auto_headroom,
                    app.crossfeed,
                );
                app.flash_dirty = true;
            }
            LevelJumpConfirm::PreampRaise { target_db, .. } => {
                app.ensure_editable_slot();
                app.slots[app.active_slot].preamp_db = target_db;
                let s = &app.slots[app.active_slot];
                app.hid.set_preamp_dsp(
                    s.preamp_db,
                    app.peq_enabled,
                    s.balance_db,
                    s.soft_clip,
                    app.auto_headroom,
                    app.crossfeed,
                );
                app.flash_dirty = true;
            }
            LevelJumpConfirm::SwitchSlot { slot, .. } => {
                app.active_slot = slot;
                app.slot_rename_buf = app.slots[slot].name.clone();
                app.hid.switch_preset_slot(slot);
                app.sync_active_slot();
            }
            LevelJumpConfirm::LoadPreset {
                name,
                loaded,
                path_display,
                ..
            } => {
                app.ensure_editable_slot();
                app.slots[app.active_slot] = loaded;
                app.preset_name_input = name.clone();
                app.selected_saved_preset = Some(name);
                app.sync_active_slot();
                app.export_notice = format!("Loaded into Slot {} ({path_display})", app.active_slot + 1);
            }
            LevelJumpConfirm::ImportApo { text, label, .. } => {
                app.apply_apo_import(&text, &label);
            }
        }
    }
}

#[cfg(windows)]
pub fn pick_open_file(title: &str, filter_pairs: &[(&str, &str)]) -> Option<String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let mut filter_w: Vec<u16> = Vec::new();
    for (desc, pat) in filter_pairs {
        filter_w.extend(desc.encode_utf16());
        filter_w.push(0);
        filter_w.extend(pat.encode_utf16());
        filter_w.push(0);
    }
    filter_w.push(0);

    let mut title_w: Vec<u16> = title.encode_utf16().collect();
    title_w.push(0);

    let mut file_buf = vec![0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetForegroundWindow() },
        lpstrFilter: PCWSTR(filter_w.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    if unsafe { GetOpenFileNameW(&mut ofn).as_bool() } {
        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
        let s = String::from_utf16_lossy(&file_buf[..len]);
        (!s.is_empty()).then_some(s)
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn pick_open_file(_title: &str, _filter_pairs: &[(&str, &str)]) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn read_clipboard_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let res = (|| -> Option<String> {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let ptr = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 1_048_576 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(HGLOBAL(h.0));
            (!s.trim().is_empty()).then_some(s)
        })();
        let _ = CloseClipboard();
        res
    }
}

#[cfg(not(windows))]
pub fn read_clipboard_text() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peq_off_guard_checks_preamp_and_auto_hr_trim() {
        assert!(peq_off_confirm_reason(0.0, false, None).is_none());
        assert!(peq_off_confirm_reason(-1.4, false, None).is_none());
        assert!(peq_off_confirm_reason(-1.5, false, None).is_some());
        assert!(peq_off_confirm_reason(-4.5, false, None).is_some());
        assert!(peq_off_confirm_reason(0.0, true, None).is_some());
        assert!(peq_off_confirm_reason(0.0, true, Some(-0.5)).is_none());
        assert!(peq_off_confirm_reason(0.0, true, Some(-2.0)).is_some());
        assert!(peq_off_confirm_reason(-3.0, true, Some(-0.5)).is_some());
    }

    #[test]
    fn preamp_raise_guard_triggers_at_1_5_db_or_more() {
        assert!(preamp_raise_confirm_reason(-4.5, -5.0).is_none());
        assert!(preamp_raise_confirm_reason(-1.4, 0.0).is_none());
        assert!(preamp_raise_confirm_reason(-1.5, 0.0).is_some());
        assert!(preamp_raise_confirm_reason(-4.5, 0.0).is_some());
        assert!(preamp_raise_confirm_reason(0.0, 2.0).is_some());
    }
}
