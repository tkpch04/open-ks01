// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use crate::audio_win::get_endpoint_peak_lr;
use crate::peq::{BandType, NUM_BANDS};
use crate::theme::{self, section_heading};
use crate::ui::controls::{peq_off_confirm_reason, show_level_jump_banner, LevelJumpConfirm};
use crate::ui::signal_path_editor;
use crate::ui::signal_path_visuals::{
    draw_crossfeed_visual_ex, draw_dynamics_visual, draw_loudness_visual, draw_os_peak_meter_ex,
    draw_peq_visual, draw_preamp_bal_visual, draw_width_visual,
};
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::time::{Duration, Instant};

const NUM_DSP: usize = 6;
const MIN_FONT: f32 = 12.0;
const ANIM_DURATION_S: f32 = 0.20;
const DOT_SPEED_PX_S: f32 = 36.0;
const DOT_SPACING_PX: f32 = 76.0;

pub const DAC_FILTERS: [&str; 7] = [
    "Apodizing Fast",
    "Fast Linear",
    "Slow Linear",
    "Fast Min Phase",
    "Slow Min Phase",
    "Corrected Min",
    "Brick Wall",
];

pub const XF_LABELS: [&str; 4] = ["Off", "Low 25%", "Med 40%", "High 55%"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StationId {
    OsOutput,
    Usb,
    Width,
    PreampBal,
    Peq,
    Loudness,
    Crossfeed,
    SoftClip,
    Dac,
    Output,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LrMode {
    Stereo,
    Split(bool, bool),
    Mix,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PathMode {
    DsdDirect,
    DspBypass,
    DspActive,
}

#[derive(Clone, Copy)]
pub enum DspAction {
    ToggleWidth,
    TogglePeqShared,
    ToggleLoudness,
    ToggleCrossfeed,
    ToggleSoftClip,
}

pub struct SignalPathState {
    bypass_t: [f32; NUM_DSP],
    initialized: bool,
    dot_phase: f32,
    reduced_motion: bool,
    last_rm_check: Instant,
    pub os_peak_lr: Option<(f32, f32)>,
    last_meter_poll: Instant,
    meter_disp_db: [f32; 2],
    meter_hold_db: [f32; 2],
    meter_hold_at: [Instant; 2],
    last_meter_anim: Instant,
    last_width_pct: Option<u8>,
    last_loudness_pct: Option<u8>,
    last_crossfeed: Option<u8>,
    pub selected_station: Option<StationId>,
    pub dyn_bypass_saved: Option<(bool, u8, bool, bool)>,
    last_page_top: Option<f32>,
    last_page_scroll_at: Instant,
}

impl SignalPathState {
    pub fn new() -> Self {
        Self {
            bypass_t: [0.0; NUM_DSP],
            initialized: false,
            dot_phase: 0.0,
            reduced_motion: query_os_reduced_motion(),
            last_rm_check: Instant::now(),
            os_peak_lr: None,
            last_meter_poll: Instant::now() - Duration::from_secs(1),
            meter_disp_db: [-60.0; 2],
            meter_hold_db: [-60.0; 2],
            meter_hold_at: [Instant::now(); 2],
            last_meter_anim: Instant::now(),
            last_width_pct: None,
            last_loudness_pct: None,
            last_crossfeed: None,
            selected_station: None,
            dyn_bypass_saved: None,
            last_page_top: None,
            last_page_scroll_at: Instant::now() - Duration::from_secs(5),
        }
    }
}

#[cfg(windows)]
fn query_os_reduced_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut anim: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut anim as *mut i32 as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    ok && anim == 0
}

#[cfg(not(windows))]
fn query_os_reduced_motion() -> bool {
    false
}

fn evaluate_dsp_flags(
    is_dsd: bool,
    peq_enabled: bool,
    preamp_db: f32,
    balance_db: f32,
    auto_headroom: bool,
    soft_clip: bool,
    crossfeed: u8,
    stereo_width_pct: u8,
    loudness_pct: u8,
    active_peq_bands: usize,
    has_lr_peq: bool,
) -> (PathMode, [bool; NUM_DSP], [LrMode; NUM_DSP]) {
    let width_on = !is_dsd && stereo_width_pct != 100;
    let pre_bal_on = !is_dsd
        && peq_enabled
        && (preamp_db.abs() >= 0.05 || balance_db.abs() >= 0.05 || auto_headroom);
    let peq_on = !is_dsd && peq_enabled && active_peq_bands > 0;
    let loud_on = !is_dsd && loudness_pct > 0;
    let xfeed_on = !is_dsd && crossfeed > 0;
    let clip_on = !is_dsd && soft_clip && (peq_enabled || loudness_pct > 0);

    let true_bypass = !peq_enabled && crossfeed == 0 && loudness_pct == 0 && stereo_width_pct == 100;
    let mode = if is_dsd {
        PathMode::DsdDirect
    } else if true_bypass {
        PathMode::DspBypass
    } else {
        PathMode::DspActive
    };

    let bypassed = [!width_on, !pre_bal_on, !peq_on, !loud_on, !xfeed_on, !clip_on];

    let bal_lr = if pre_bal_on && balance_db.abs() >= 0.05 {
        LrMode::Split(balance_db < 29.5, balance_db > -29.5)
    } else {
        LrMode::Stereo
    };
    let lr = [
        if width_on { LrMode::Mix } else { LrMode::Stereo },
        bal_lr,
        if peq_on && has_lr_peq { LrMode::Split(true, true) } else { LrMode::Stereo },
        LrMode::Stereo,
        if xfeed_on { LrMode::Mix } else { LrMode::Stereo },
        LrMode::Stereo,
    ];

    (mode, bypassed, lr)
}

fn fmt_rate_short(hz: u32) -> String {
    if hz == 0 {
        "unknown".to_string()
    } else if hz % 1000 == 0 {
        format!("{} kHz", hz / 1000)
    } else {
        format!("{:.1} kHz", hz as f32 / 1000.0)
    }
}

fn truncate_ascii(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push_str("...");
    }
    out
}

fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn draw_arrow(p: &egui::Painter, tip: Pos2, dir: Vec2, col: Color32) {
    let len = dir.length().max(1e-4);
    let d = dir / len;
    let n = Vec2::new(-d.y, d.x);
    let back = tip - d * 6.0;
    p.add(egui::Shape::convex_polygon(vec![tip, back + n * 3.2, back - n * 3.2], col, Stroke::NONE));
}

fn build_bypass_arch(x0: f32, x1: f32, cy: f32, y_top: f32) -> Vec<Pos2> {
    let lift = (cy - y_top).max(0.0);
    let rad = (lift * 0.45).min(12.0).min((x1 - x0) * 0.25);
    let mut pts = Vec::with_capacity(20);
    pts.push(Pos2::new(x0, cy));
    if lift < 1.0 {
        pts.push(Pos2::new(x1, cy));
        return pts;
    }
    pts.push(Pos2::new(x0, y_top + rad));
    for k in 1..=5 {
        let a = std::f32::consts::PI + (k as f32 / 5.0) * std::f32::consts::FRAC_PI_2;
        pts.push(Pos2::new(x0 + rad + a.cos() * rad, y_top + rad + a.sin() * rad));
    }
    for k in 0..=5 {
        let a = -std::f32::consts::FRAC_PI_2 + (k as f32 / 5.0) * std::f32::consts::FRAC_PI_2;
        pts.push(Pos2::new(x1 - rad + a.cos() * rad, y_top + rad + a.sin() * rad));
    }
    pts.push(Pos2::new(x1, cy));
    pts
}

fn draw_dots_on_polylines(p: &egui::Painter, paths: &[Vec<Pos2>], phase_px: f32, col: Color32) {
    let mut dist = 0.0_f32;
    let mut next_dot = phase_px.rem_euclid(DOT_SPACING_PX);
    if next_dot < 4.0 {
        next_dot += DOT_SPACING_PX;
    }
    for pts in paths {
        if pts.len() < 2 {
            continue;
        }
        for seg in pts.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let seg_len = a.distance(b);
            if seg_len < 1e-3 {
                continue;
            }
            while next_dot <= dist + seg_len {
                let local_t = ((next_dot - dist) / seg_len).clamp(0.0, 1.0);
                let pos = Pos2::new(a.x + (b.x - a.x) * local_t, a.y + (b.y - a.y) * local_t);
                p.circle_filled(pos, 1.8, col);
                next_dot += DOT_SPACING_PX;
            }
            dist += seg_len;
        }
    }
}

fn draw_backed_badge(p: &egui::Painter, pos: Pos2, txt: &str, fg: Color32, bg: Color32) {
    let galley = p.layout_no_wrap(txt.to_string(), FontId::proportional(MIN_FONT), fg);
    let r = Align2::CENTER_CENTER.anchor_size(pos, galley.size()).expand2(Vec2::new(3.0, 1.0));
    p.rect_filled(r, Rounding::same(2.0), bg);
    p.rect_stroke(r, Rounding::same(2.0), Stroke::new(1.0_f32, theme::hairline()));
    p.galley(Align2::CENTER_CENTER.anchor_size(pos, galley.size()).min, galley, fg);
}

fn draw_switch(
    ui: &mut egui::Ui,
    p: &egui::Painter,
    rect: Rect,
    id_salt: &str,
    is_on: bool,
    disabled: bool,
    tip: &str,
) -> (bool, bool) {
    let resp = ui.interact(
        rect,
        ui.id().with(("sp_sw", id_salt)),
        if disabled { Sense::hover() } else { Sense::click() },
    );
    if !disabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let acc = theme::accent();
    let line = theme::hairline();
    let fill = if disabled {
        theme::bg()
    } else if is_on {
        acc
    } else {
        theme::blend(theme::bg(), theme::text(), 0.10)
    };
    let stroke_col = if (resp.hovered() || is_on) && !disabled { acc } else { line };
    p.rect_filled(rect, Rounding::same(2.0), fill);
    p.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, stroke_col));

    let thumb_w = rect.width() * 0.44;
    let thumb_x = if is_on { rect.right() - thumb_w - 2.0 } else { rect.left() + 2.0 };
    let thumb = Rect::from_min_max(
        Pos2::new(thumb_x, rect.top() + 2.0),
        Pos2::new(thumb_x + thumb_w, rect.bottom() - 2.0),
    );
    let thumb_fill = if is_on && !disabled {
        theme::surface()
    } else if disabled {
        line
    } else {
        theme::text_on_surface()
    };
    p.rect_filled(thumb, Rounding::same(1.5), thumb_fill);
    let clicked = !disabled && resp.clicked();
    let hovered = resp.hovered();
    resp.on_hover_text(tip);
    (clicked, hovered)
}

fn draw_row_header(p: &egui::Painter, pos: Pos2, label: &str, right_note: Option<&str>, right_x: f32) {
    p.text(pos, Align2::LEFT_TOP, label, FontId::proportional(13.0), theme::text());
    if let Some(note) = right_note {
        p.text(Pos2::new(right_x, pos.y + 0.5), Align2::RIGHT_TOP, note, FontId::proportional(MIN_FONT), theme::dim());
    }
}

fn toggle_selection(selected: &mut Option<StationId>, clicked: StationId) {
    if *selected == Some(clicked) {
        *selected = None;
    } else {
        *selected = Some(clicked);
    }
}

/// Compact top console strip shown when a station is selected in the detail editor.
fn draw_compact_rack_strip(
    app: &OpenKs01App,
    ui: &mut egui::Ui,
    hw: Option<&crate::hid::DeviceStatus>,
    is_dsd: bool,
    dsp_bypassed: &[bool; NUM_DSP],
    bypass_t: &[f32; NUM_DSP],
    dots_moving: bool,
    dot_phase: f32,
    selected: StationId,
    clicked_station: &mut Option<StationId>,
    pending_action: &mut Option<DspAction>,
) {
    let slot = &app.slots[app.active_slot];
    let vis = app.visible_bands.clamp(1, NUM_BANDS);
    let active_bands = slot
        .bands
        .iter()
        .take(vis)
        .filter(|b| match b.kind {
            BandType::Bypass => false,
            BandType::LowPass | BandType::HighPass => true,
            _ => b.gain_db.abs() >= 0.05,
        })
        .count();
    let ep = app.endpoints.iter().find(|e| e.is_ks01);

    struct CompactItem {
        title: &'static str,
        val: String,
        id: Option<StationId>,
        dsp_idx: Option<usize>,
    }

    let items = [
        CompactItem {
            title: "Source",
            val: app
                .now_playing_shared
                .lock()
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(|t| truncate_ascii(&t, 10))
                .unwrap_or_else(|| "unknown".to_string()),
            id: None,
            dsp_idx: None,
        },
        CompactItem {
            title: "OS Out",
            val: ep
                .map(|e| if e.muted { "Muted".to_string() } else { format!("{:.0}%", e.volume_pct.round()) })
                .unwrap_or_else(|| "unknown".to_string()),
            id: Some(StationId::OsOutput),
            dsp_idx: None,
        },
        CompactItem {
            title: "USB",
            val: hw
                .map(|st| if st.is_dsd { "DSD".to_string() } else { fmt_rate_short(st.sample_rate_hz) })
                .unwrap_or_else(|| "unknown".to_string()),
            id: Some(StationId::Usb),
            dsp_idx: None,
        },
        CompactItem {
            title: "Width",
            val: format!("{}%", app.stereo_width_pct),
            id: Some(StationId::Width),
            dsp_idx: Some(0),
        },
        CompactItem {
            title: "Pre+Bal",
            val: format!("{:+.1} dB", slot.preamp_db),
            id: Some(StationId::PreampBal),
            dsp_idx: Some(1),
        },
        CompactItem {
            title: "PEQ",
            val: format!("{active_bands}/{vis}"),
            id: Some(StationId::Peq),
            dsp_idx: Some(2),
        },
        CompactItem {
            title: "Loud",
            val: format!("{}%", app.loudness_pct),
            id: Some(StationId::Loudness),
            dsp_idx: Some(3),
        },
        CompactItem {
            title: "Spatial",
            val: if app.xfeed_feed_pct > 0 {
                format!("{}% {}Hz", app.xfeed_feed_pct, app.xfeed_cutoff_hz)
            } else if app.mono_maker_hz >= 40 || app.phase_flags != 0 || app.delay_l_x10 > 0 || app.delay_r_x10 > 0 {
                "Phase/Dly".to_string()
            } else {
                "Off".to_string()
            },
            id: Some(StationId::Crossfeed),
            dsp_idx: Some(4),
        },
        CompactItem {
            title: "Dynamics",
            val: if app.comp_enabled && !is_dsd {
                if app.comp_gr_db > 0.2 {
                    format!("-{:.1} dB", app.comp_gr_db)
                } else {
                    "Comp On".to_string()
                }
            } else if app.color_mode != 0 || app.deess_enabled {
                "FX On".to_string()
            } else if slot.soft_clip && !(app.peq_enabled || app.loudness_pct > 0) {
                "On (idle)".to_string()
            } else if !dsp_bypassed[5] {
                "Clip On".to_string()
            } else {
                "Off".to_string()
            },
            id: Some(StationId::SoftClip),
            dsp_idx: Some(5),
        },
        CompactItem {
            title: "DAC",
            val: format!("F{} D{}", app.dac_filter + 1, app.dpll_bw),
            id: Some(StationId::Dac),
            dsp_idx: None,
        },
        CompactItem {
            title: "Output",
            val: "3.5mm".to_string(),
            id: Some(StationId::Output),
            dsp_idx: None,
        },
    ];

    let avail_w = ui.available_width().max(520.0);
    let gap = 16.0_f32;
    let pad = 8.0_f32;
    let min_tile_w = 96.0_f32;
    let two_rows = avail_w < items.len() as f32 * min_tile_w + (items.len() - 1) as f32 * gap + pad * 2.0;
    let rows: Vec<std::ops::Range<usize>> = if two_rows { vec![0..6, 6..11] } else { vec![0..11] };
    let arc_h = 20.0_f32;
    let tile_h = 54.0_f32;
    let row_gap = 14.0_f32;
    let total_h = if two_rows {
        arc_h + tile_h + row_gap + arc_h + tile_h + 6.0
    } else {
        arc_h + tile_h + 6.0
    };

    let (strip_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::hover());
    let p = ui.painter_at(strip_rect);
    let bg_col = theme::bg();
    let surf_col = theme::surface();
    let line_col = theme::hairline();
    let track_col = theme::text();
    let dim_col = theme::dim();
    let acc_col = theme::accent();

    p.rect_filled(strip_rect, Rounding::same(2.0), bg_col);
    p.rect_stroke(strip_rect, Rounding::same(2.0), Stroke::new(1.0_f32, line_col));

    let mut rects = [Rect::NOTHING; 11];
    for (ri, range) in rows.iter().enumerate() {
        let count = range.len();
        let w = (strip_rect.width() - pad * 2.0 - (count - 1) as f32 * gap) / count as f32;
        let y = strip_rect.top() + arc_h + (ri as f32) * (tile_h + row_gap + arc_h);
        for (k, idx) in range.clone().enumerate() {
            rects[idx] = Rect::from_min_size(Pos2::new(strip_rect.left() + pad + k as f32 * (w + gap), y), Vec2::new(w, tile_h));
        }
    }

    let mut dot_paths: Vec<Vec<Pos2>> = Vec::new();
    let mut arches: Vec<(Vec<Pos2>, Pos2, Pos2, Pos2, Color32, f32)> = Vec::new();

    for i in 0..items.len() {
        let r = rects[i];
        let cy = r.center().y;
        let u = items[i].dsp_idx.map(|di| smoothstep(bypass_t[di])).unwrap_or(0.0);
        let row_start = i == 0 || (two_rows && i == 6);
        let row_end = i == items.len() - 1 || (two_rows && i == 5);

        if !row_start {
            let prev = rects[i - 1];
            let seg = vec![Pos2::new(prev.right(), cy), Pos2::new(r.left(), cy)];
            let col = if u > 0.5 { theme::blend(track_col, line_col, 0.5) } else { track_col };
            p.line_segment([seg[0], seg[1]], Stroke::new(1.6_f32, col));
            if u < 0.5 {
                draw_arrow(&p, Pos2::new(r.left() - 1.0, cy), Vec2::new(1.0, 0.0), track_col);
                if dots_moving {
                    dot_paths.push(seg);
                }
            }
        }

        if u > 0.01 {
            let x0 = if row_start { r.left() - 5.0 } else { r.left() - gap * 0.42 };
            let x1 = if row_end { r.right() + 5.0 } else { r.right() + gap * 0.42 };
            let arch_y = cy + ((r.top() - 12.0) - cy) * u;
            let pts = build_bypass_arch(x0, x1, cy, arch_y);
            let arc_col = theme::blend(line_col, track_col, u);
            arches.push((pts, Pos2::new(x0, cy), Pos2::new(x1, cy), Pos2::new((x0 + x1) * 0.5 + 2.0, arch_y), arc_col, u));
        }
    }

    if dots_moving {
        draw_dots_on_polylines(&p, &dot_paths, dot_phase, acc_col);
    }

    for (i, item) in items.iter().enumerate() {
        let r = rects[i];
        let u = item.dsp_idx.map(|di| smoothstep(bypass_t[di])).unwrap_or(0.0);
        let is_dimmed = u > 0.5;
        let is_sel = item.id == Some(selected);
        let clickable = item.id.is_some();

        let resp = ui.interact(r, ui.id().with(("sp_cmp", i)), if clickable { Sense::click() } else { Sense::hover() });
        let hovered = clickable && resp.hovered();

        let fill = if is_sel {
            theme::surface_hover()
        } else if is_dimmed {
            bg_col
        } else {
            surf_col
        };
        let border = if is_sel || hovered { acc_col } else { line_col };
        p.rect_filled(r, Rounding::same(2.0), fill);
        p.rect_stroke(r, Rounding::same(2.0), Stroke::new(if is_sel || hovered { 1.5_f32 } else { 1.0_f32 }, border));

        let title_col = if is_sel {
            theme::accent_on_surface()
        } else if is_dimmed {
            dim_col
        } else {
            theme::text_on_surface()
        };
        let val_col = if is_dimmed { dim_col } else { theme::text_on_surface() };

        p.text(Pos2::new(r.left() + 6.0, r.top() + 5.0), Align2::LEFT_TOP, item.title, FontId::proportional(MIN_FONT), title_col);
        p.text(Pos2::new(r.left() + 6.0, r.bottom() - 6.0), Align2::LEFT_BOTTOM, &item.val, FontId::proportional(MIN_FONT), val_col);

        // Tiny real-setting thumbnail strip inside each DSP tile
        if let Some(di) = item.dsp_idx {
            let tr = Rect::from_min_max(
                Pos2::new(r.left() + 6.0, r.top() + 20.0),
                Pos2::new(r.right() - 6.0, r.bottom() - 19.0),
            );
            if tr.width() > 16.0 && tr.height() > 6.0 {
                let ink_t = if is_dimmed { dim_col } else { acc_col };
                let mid_y = tr.center().y;
                p.line_segment([Pos2::new(tr.left(), mid_y), Pos2::new(tr.right(), mid_y)], Stroke::new(1.0_f32, line_col));
                match di {
                    0 => {
                        let frac = (app.stereo_width_pct as f32 / 200.0).clamp(0.0, 1.0);
                        let hw = tr.width() * 0.45 * frac;
                        p.line_segment([Pos2::new(tr.center().x - hw, mid_y), Pos2::new(tr.center().x + hw, mid_y)], Stroke::new(2.0_f32, ink_t));
                    }
                    1 => {
                        let pf = ((slot.preamp_db + 15.0) / 21.0).clamp(0.0, 1.0);
                        let px = tr.left() + pf * tr.width();
                        p.circle_filled(Pos2::new(px, mid_y), 2.5, ink_t);
                    }
                    2 => {
                        let pts: Vec<Pos2> = (0..=16)
                            .map(|k| {
                                let t = k as f32 / 16.0;
                                let f = 10.0_f64.powf(20.0_f64.log10() + t as f64 * (20_000.0_f64.log10() - 20.0_f64.log10()));
                                let db = crate::peq::total_response_db(&slot.bands, 0.0, app.peq_enabled, f) as f32;
                                let y = tr.bottom() - ((db + 12.0) / 24.0).clamp(0.0, 1.0) * tr.height();
                                Pos2::new(tr.left() + t * tr.width(), y)
                            })
                            .collect();
                        p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, ink_t)));
                    }
                    3 => {
                        let lf = (app.loudness_pct as f32 / 100.0).clamp(0.0, 1.0);
                        let h = tr.height() * 0.45 * lf;
                        let pts = vec![
                            Pos2::new(tr.left(), mid_y - h),
                            Pos2::new(tr.left() + tr.width() * 0.3, mid_y),
                            Pos2::new(tr.left() + tr.width() * 0.7, mid_y),
                            Pos2::new(tr.right(), mid_y - h * 0.5),
                        ];
                        p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, ink_t)));
                    }
                    4 => {
                        let mf = (app.xfeed_feed_pct as f32 / 100.0).clamp(0.0, 1.0);
                        let x_fc = tr.left() + ((app.xfeed_cutoff_hz as f32 - 300.0) / 900.0).clamp(0.0, 1.0) * tr.width();
                        let pts = vec![
                            Pos2::new(tr.left(), tr.bottom() - mf * tr.height()),
                            Pos2::new(x_fc, mid_y),
                            Pos2::new(tr.right(), tr.bottom()),
                        ];
                        p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, ink_t)));
                    }
                    _ => {
                        let th_x = tr.left() + ((app.comp_thresh_x10 as f32 / 10.0 + 40.0) / 40.0).clamp(0.0, 1.0) * tr.width();
                        let slope = if app.comp_enabled { 1.0 / (app.comp_ratio_x10 as f32 / 10.0).max(1.0) } else { 1.0 };
                        let knee_y = tr.bottom() - ((th_x - tr.left()) / tr.width()) * tr.height();
                        let end_y = knee_y - slope * (tr.right() - th_x) / tr.width() * tr.height();
                        let pts = vec![Pos2::new(tr.left(), tr.bottom()), Pos2::new(th_x, knee_y), Pos2::new(tr.right(), end_y.clamp(tr.top(), tr.bottom()))];
                        p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, ink_t)));
                    }
                }
            }
        }

        // Compact switch on DSP tiles (except Pre+Bal which shares PEQ's switch)
        let mut sw_clicked = false;
        let mut sw_hovered = false;
        if let Some(di) = item.dsp_idx {
            if di != 1 {
                let sw_r = Rect::from_min_size(Pos2::new(r.right() - 30.0, r.top() + 6.0), Vec2::new(24.0, 12.0));
                let (is_on, tip, act) = match di {
                    0 => (app.stereo_width_pct != 100, "Toggle Width", DspAction::ToggleWidth),
                    2 => (app.peq_enabled, "Toggle shared PEQ On", DspAction::TogglePeqShared),
                    3 => (app.loudness_pct > 0, "Toggle Loudness", DspAction::ToggleLoudness),
                    4 => (
                        app.xfeed_feed_pct > 0 || app.phase_flags != 0 || app.mono_maker_hz >= 40 || app.delay_l_x10 > 0 || app.delay_r_x10 > 0,
                        "Toggle Crossfeed",
                        DspAction::ToggleCrossfeed,
                    ),
                    _ => (
                        slot.soft_clip || app.comp_enabled || app.color_mode != 0 || app.deess_enabled,
                        "Master Dynamics bypass (preserves sub-module settings)",
                        DspAction::ToggleSoftClip,
                    ),
                };
                let (c, h) = draw_switch(ui, &p, sw_r, item.title, is_on && !is_dsd, is_dsd, tip);
                sw_clicked = c;
                sw_hovered = h;
                if c {
                    *pending_action = Some(act);
                }
            }
        }

        if hovered && !sw_hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if clickable && resp.clicked() && !sw_clicked && !sw_hovered {
            *clicked_station = item.id;
        }
    }

    let mut arch_dots: Vec<Vec<Pos2>> = Vec::new();
    for (pts, p0, p3, apex, col, u) in arches {
        p.add(egui::Shape::line(pts.clone(), Stroke::new(1.6_f32, col)));
        if u > 0.35 {
            draw_arrow(&p, apex, Vec2::new(1.0, 0.0), col);
        }
        p.circle_filled(p0, 2.2, col);
        p.circle_filled(p3, 2.2, col);
        if u > 0.5 && dots_moving {
            arch_dots.push(pts);
        }
    }
    if dots_moving && !arch_dots.is_empty() {
        draw_dots_on_polylines(&p, &arch_dots, dot_phase, acc_col);
    }
}

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    // Detect outer ScrollArea motion so scrolling the page never tweaks knobs or faders
    let cur_top = ui.min_rect().top();
    if let Some(prev_top) = app.signal_path_state.last_page_top {
        if (cur_top - prev_top).abs() > 0.5 {
            app.signal_path_state.last_page_scroll_at = Instant::now();
        }
    }
    app.signal_path_state.last_page_top = Some(cur_top);
    let page_scrolling = app.signal_path_state.last_page_scroll_at.elapsed() < Duration::from_millis(180);
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::new("sp_page_scrolling"), page_scrolling);
        d.remove::<bool>(egui::Id::new("sp_esc_consumed"));
    });

    // Sync switch memory from live app state (changes from other tabs or hardware buttons)
    if app.stereo_width_pct != 100 {
        app.signal_path_state.last_width_pct = Some(app.stereo_width_pct);
    }
    if app.loudness_pct > 0 {
        app.signal_path_state.last_loudness_pct = Some(app.loudness_pct);
    }
    if app.crossfeed > 0 {
        app.signal_path_state.last_crossfeed = Some(app.crossfeed);
    }

    if app.signal_path_state.last_rm_check.elapsed() >= Duration::from_secs(5) {
        app.signal_path_state.reduced_motion = query_os_reduced_motion();
        app.signal_path_state.last_rm_check = Instant::now();
    }
    let reduced_motion = app.signal_path_state.reduced_motion;

    if app.signal_path_state.last_meter_poll.elapsed() >= Duration::from_millis(16) {
        app.signal_path_state.last_meter_poll = Instant::now();
        app.signal_path_state.os_peak_lr = app
            .endpoints
            .iter()
            .find(|e| e.is_ks01)
            .and_then(|ep| get_endpoint_peak_lr(&ep.id));
    }
    if ui.ctx().input(|i| i.focused) && !ui.ctx().input(|i| i.viewport().minimized.unwrap_or(false)) {
        ui.ctx().request_repaint();
    }

    let connected = app.hid.is_connected();
    let hw = if connected { app.hw_status.clone() } else { None };
    let is_dsd = hw.as_ref().map(|s| s.is_dsd).unwrap_or(false);
    let slot = app.slots[app.active_slot].clone();
    let vis = app.visible_bands.clamp(1, NUM_BANDS);

    let mut active_bands = 0usize;
    let mut l_bands = 0usize;
    let mut r_bands = 0usize;
    for b in slot.bands.iter().take(vis) {
        let active = match b.kind {
            BandType::Bypass => false,
            BandType::LowPass | BandType::HighPass => true,
            _ => b.gain_db.abs() >= 0.05,
        };
        if active {
            active_bands += 1;
            if b.ch == 1 {
                l_bands += 1;
            } else if b.ch == 2 {
                r_bands += 1;
            }
        }
    }
    let has_lr_peq = l_bands > 0 || r_bands > 0;

    let spatial_any = app.xfeed_feed_pct > 0
        || app.phase_flags != 0
        || app.mono_maker_hz >= 40
        || app.delay_l_x10 > 0
        || app.delay_r_x10 > 0;
    let (mode, mut dsp_bypassed, dsp_lr) = evaluate_dsp_flags(
        is_dsd,
        app.peq_enabled,
        slot.preamp_db,
        slot.balance_db,
        app.auto_headroom,
        slot.soft_clip,
        app.crossfeed,
        app.stereo_width_pct,
        app.loudness_pct,
        active_bands,
        has_lr_peq,
    );
    if !is_dsd && spatial_any {
        dsp_bypassed[4] = false;
    }
    if !is_dsd && (app.comp_enabled || app.color_mode != 0 || app.deess_enabled) {
        dsp_bypassed[5] = false;
    }
    let mode = if is_dsd {
        mode
    } else if dsp_bypassed.iter().any(|&b| !b) {
        PathMode::DspActive
    } else {
        PathMode::DspBypass
    };

    let dt = ui.ctx().input(|i| i.stable_dt).clamp(0.0, 0.05);
    let mut any_animating = false;
    for i in 0..NUM_DSP {
        let target = if dsp_bypassed[i] { 1.0_f32 } else { 0.0_f32 };
        if !app.signal_path_state.initialized || reduced_motion {
            app.signal_path_state.bypass_t[i] = target;
        } else {
            let cur = app.signal_path_state.bypass_t[i];
            let diff = target - cur;
            if diff.abs() > 1e-3 {
                let step = (dt / ANIM_DURATION_S).max(0.01);
                app.signal_path_state.bypass_t[i] = if diff.abs() <= step {
                    target
                } else {
                    cur + diff.signum() * step
                };
                any_animating = true;
            } else {
                app.signal_path_state.bypass_t[i] = target;
            }
        }
    }
    app.signal_path_state.initialized = true;

    let dots_moving = app.usb_streaming && !reduced_motion;
    if dots_moving {
        app.signal_path_state.dot_phase =
            (app.signal_path_state.dot_phase + dt * DOT_SPEED_PX_S).rem_euclid(DOT_SPACING_PX);
    }

    let os_meter_moving = app
        .signal_path_state
        .os_peak_lr
        .map(|(l, r)| l > 0.001 || r > 0.001)
        .unwrap_or(false);

    if any_animating || dots_moving {
        ui.ctx().request_repaint();
    } else if os_meter_moving {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }

    let mut pending_action: Option<DspAction> = None;
    let mut clicked_station: Option<StationId> = None;
    let mut close_editor = false;

    // Header row
    ui.horizontal_wrapped(|ui| {
        section_heading(ui, "Signal path");
        ui.add_space(6.0);
        let (mode_lbl, mode_col) = match mode {
            PathMode::DsdDirect => ("DSD direct", theme::accent_text()),
            PathMode::DspBypass => ("DSP bypass", theme::ok_col()),
            PathMode::DspActive => ("DSP active", theme::text()),
        };
        ui.label(egui::RichText::new(mode_lbl).strong().color(mode_col));
        ui.separator();
        let (stream_lbl, stream_col) = if !connected || app.prev_rx_frames.is_none() {
            ("Stream: unknown", theme::dim())
        } else if app.usb_streaming {
            ("Stream: active", theme::ok_col())
        } else {
            ("Stream: idle", theme::dim())
        };
        ui.label(egui::RichText::new(stream_lbl).color(stream_col));
        ui.separator();

        // Thermal alert badges only when active (Temp, DSP load, and Underruns live in the right telemetry column)
        if (app.thermal_flags & 0x02) != 0 {
            ui.label(egui::RichText::new("THERMAL MUTE").strong().color(theme::warn_col()));
            ui.separator();
        } else if (app.thermal_flags & 0x01) != 0 {
            ui.label(egui::RichText::new("THERMAL WARN").strong().color(theme::warn_col()));
            ui.separator();
        } else if (app.thermal_flags & 0x04) != 0 {
            ui.label(egui::RichText::new("TEMP SENSOR ERR").strong().color(theme::warn_col()));
            ui.separator();
        }

        ui.checkbox(&mut app.show_diagnostics, "Diagnostics");
        if app.show_diagnostics {
            if let Some([gap, tud, hid, other]) = app.timing_max_us {
                let tm_col = if gap >= 2000 { theme::warn_col() } else { theme::text() };
                ui.label(
                    egui::RichText::new(format!("Max us: gap {gap} | usb {tud} | hid {hid} | loop {other}"))
                        .color(tm_col),
                )
                .on_hover_text("Peak microseconds since last Reset: audio read gap, tud_task, HID callback, main loop outside USB");
                if ui.small_button("Reset").clicked() {
                    app.timing_max_us = Some([0, 0, 0, 0]);
                }
            } else {
                ui.label(egui::RichText::new("Timing: unknown").color(theme::dim()))
                    .on_hover_text("Requires firmware with GET_EXT_STATUS timing counters (cap 0x80)");
            }
        }

        if let Some(st) = &hw {
            if app.usb_streaming && !st.is_dsd && st.sample_rate_hz >= 705_600 && app.peq_enabled {
                ui.separator();
                ui.colored_label(theme::warn_col(), "Warning: 768 kHz with many bands may crackle");
            }
        }

        if reduced_motion {
            ui.separator();
            ui.label(egui::RichText::new("Reduced motion").color(theme::dim()));
        }
        ui.separator();
        ui.label(egui::RichText::new("Click a station to edit; switch toggles bypass").color(theme::dim()));
    });

    show_level_jump_banner(app, ui);

    ui.add_space(4.0);

    // =========================================================================
    // CONSOLE SCREEN (when a station is selected) or FULL CHAIN OVERVIEW (rack)
    // =========================================================================
    let show_console = app.signal_path_state.selected_station.is_some();
    if show_console {
        let sel_station = app.signal_path_state.selected_station.unwrap_or(StationId::Peq);
        let bypass_t = app.signal_path_state.bypass_t;
        let dot_phase = app.signal_path_state.dot_phase;
        draw_compact_rack_strip(
            app,
            ui,
            hw.as_ref(),
            is_dsd,
            &dsp_bypassed,
            &bypass_t,
            dots_moving,
            dot_phase,
            sel_station,
            &mut clicked_station,
            &mut pending_action,
        );
        ui.add_space(8.0);

        let console_h = ui.available_height().max(260.0);
        let side_w = 220.0_f32;
        let gap_x = 10.0_f32;

        // 1. Reserve the fixed 220 px right telemetry column FIRST using SidePanel::show_inside
        //    so the center editor can NEVER push it off-screen and items always stack vertically.
        egui::SidePanel::right("sp_telemetry_col")
            .resizable(false)
            .exact_width(side_w)
            .frame(
                egui::Frame::none()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0_f32, theme::hairline()))
                    .rounding(Rounding::same(4.0))
                    .inner_margin(egui::Margin::same(10.0)),
            )
            .show_inside(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new("TELEMETRY").size(10.5).strong().color(theme::dim_on_surface()));
                ui.add_space(6.0);

                let (pl, pr) = app.dev_peak_lr.unwrap_or((0.0, 0.0));
                let draw_bar = |ui: &mut egui::Ui, label: &str, frac: f32, col: Color32, txt: String| {
                    let w = ui.available_width();
                    let (br, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::hover());
                    let bp = ui.painter_at(br);
                    bp.rect_filled(br, Rounding::same(2.0), theme::bg());
                    bp.rect_stroke(br, Rounding::same(2.0), Stroke::new(1.0_f32, theme::hairline()));
                    let fw = (br.width() - 2.0) * frac.clamp(0.0, 1.0);
                    if fw > 1.0 {
                        bp.rect_filled(
                            Rect::from_min_size(Pos2::new(br.left() + 1.0, br.top() + 1.0), Vec2::new(fw, br.height() - 2.0)),
                            Rounding::same(1.0),
                            col,
                        );
                    }
                    let bg_lbl = Color32::from_rgba_unmultiplied(10, 12, 16, 175);
                    let lr = bp.layout_no_wrap(label.to_string(), FontId::proportional(10.0), theme::text_on_surface());
                    let vr = bp.layout_no_wrap(txt, FontId::proportional(10.0), theme::text_on_surface());
                    let lp = Pos2::new(br.left() + 5.0, br.center().y - lr.size().y * 0.5);
                    let vp = Pos2::new(br.right() - 5.0 - vr.size().x, br.center().y - vr.size().y * 0.5);
                    bp.rect_filled(Rect::from_min_size(lp, lr.size()).expand(1.5), Rounding::same(1.0), bg_lbl);
                    bp.rect_filled(Rect::from_min_size(vp, vr.size()).expand(1.5), Rounding::same(1.0), bg_lbl);
                    bp.galley(lp, lr, theme::text_on_surface());
                    bp.galley(vp, vr, theme::text_on_surface());
                };
                let to_db_f = |v: f32| -> (f32, String) {
                    if v < 0.0001 {
                        (0.0, "-inf".to_string())
                    } else {
                        let db = (20.0 * v.log10()).clamp(-48.0, 0.0);
                        (((db + 48.0) / 48.0).clamp(0.0, 1.0), format!("{db:.1} dB"))
                    }
                };
                let (fl, tl) = to_db_f(pl);
                let (fr, tr) = to_db_f(pr);
                ui.label(egui::RichText::new("USB Input (pre-DSP)").size(10.5).color(theme::dim_on_surface()));
                ui.add_space(2.0);
                draw_bar(ui, "L", fl, if pl >= 0.99 { theme::danger_col() } else { theme::accent() }, tl);
                ui.add_space(2.0);
                draw_bar(ui, "R", fr, if pr >= 0.99 { theme::danger_col() } else { theme::accent() }, tr);
                ui.add_space(8.0);

                ui.label(egui::RichText::new("Gain Reduction").size(10.5).color(theme::dim_on_surface()));
                ui.add_space(2.0);
                draw_bar(ui, "Comp", (app.comp_gr_db / 24.0).clamp(0.0, 1.0), theme::warn_col(), format!("-{:.1} dB", app.comp_gr_db));
                ui.add_space(2.0);
                draw_bar(ui, "DynEQ", (app.deess_gr_db / 12.0).clamp(0.0, 1.0), theme::accent(), format!("-{:.1} dB", app.deess_gr_db));
                ui.add_space(8.0);

                let corr = if is_dsd { 0.0 } else { app.stereo_corr.clamp(-1.0, 1.0) };
                ui.label(egui::RichText::new("Correlation").size(10.5).color(theme::dim_on_surface()));
                ui.add_space(2.0);
                let (cr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
                let cp = ui.painter_at(cr);
                cp.rect_filled(cr, Rounding::same(2.0), theme::bg());
                cp.rect_stroke(cr, Rounding::same(2.0), Stroke::new(1.0_f32, theme::hairline()));
                let mx = cr.center().x;
                cp.line_segment([Pos2::new(mx, cr.top()), Pos2::new(mx, cr.bottom())], Stroke::new(1.0_f32, theme::hairline()));
                let dx = mx + corr * (cr.width() * 0.48);
                let c_col = if corr < -0.2 { theme::danger_col() } else if corr < 0.2 { theme::warn_col() } else { theme::ok_col() };
                cp.rect_filled(Rect::from_min_max(Pos2::new(dx.min(mx), cr.top() + 2.0), Pos2::new(dx.max(mx), cr.bottom() - 2.0)), Rounding::same(1.0), c_col);
                cp.text(Pos2::new(cr.left() + 5.0, cr.center().y), Align2::LEFT_CENTER, format!("{corr:+.2}"), FontId::proportional(10.0), theme::text_on_surface());
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                let kv = |ui: &mut egui::Ui, k: &str, v: String, col: Color32| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(k).size(11.0).color(theme::dim_on_surface()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(v).size(11.0).strong().color(col));
                        });
                    });
                    ui.add_space(2.0);
                };
                let dsp_txt = match (app.dsp_load_avg_pct, app.dsp_load_peak_pct) {
                    (Some(a), Some(pk)) => format!("{a:.1}% / {pk:.1}%"),
                    _ => "unknown".to_string(),
                };
                kv(ui, "DSP Load", dsp_txt, theme::text_on_surface());
                let temp_txt = hw.as_ref().and_then(|s| s.temp_c).map(|t| format!("{t} C")).unwrap_or_else(|| "unknown".to_string());
                kv(ui, "Temp", temp_txt, theme::text_on_surface());
                let ur_val = hw.as_ref().map(|s| s.underrun_count);
                let ur_col = if ur_val.unwrap_or(0) > 0 { theme::danger_col() } else { theme::ok_col() };
                kv(ui, "Underruns", ur_val.map(|u| u.to_string()).unwrap_or_else(|| "unknown".to_string()), ur_col);
                let (tg_txt, tg_col) = if (app.thermal_flags & 0x02) != 0 {
                    ("MUTED >=85C", theme::danger_col())
                } else if (app.thermal_flags & 0x01) != 0 {
                    ("WARN >=78C", theme::warn_col())
                } else if (app.thermal_flags & 0x04) != 0 {
                    ("SENSOR ERR", theme::warn_col())
                } else {
                    ("OK", theme::ok_col())
                };
                kv(ui, "Thermal Guard", tg_txt.to_string(), tg_col);
            });
        });

    // 2. Center editor uses strictly the remaining width
    let center_w = (ui.available_width() - gap_x).max(320.0);
    ui.allocate_ui_with_layout(
        Vec2::new(center_w, console_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            signal_path_editor::show_editor(app, ui, sel_station, console_h, &mut pending_action, &mut close_editor);
        },
    );
    } else {
        let avail_w = ui.available_width().max(640.0);
        let avail_h = ui.available_height().max(420.0);

        let row_lbl_h = 20.0_f32;
        let inter_row_h = 22.0_f32;
        let input_h = 90.0_f32;
        let output_h = 74.0_f32;

        let dsp_pad = 16.0_f32;
        let dsp_gap_single = 38.0_f32;
        let min_single_dsp_w = 6.0 * 176.0 + 5.0 * dsp_gap_single + dsp_pad * 2.0;
        let dsp_two_rows = avail_w < min_single_dsp_w;
        let dsp_gap = if dsp_two_rows { 64.0_f32 } else { dsp_gap_single };
        let wide_lr_tracks = dsp_gap >= 56.0;

        let weights = [0.95_f32, 0.98, 1.24, 0.95, 0.95, 0.93];
        let avg_card_w = if dsp_two_rows {
            (avail_w - dsp_pad * 2.0 - 2.0 * dsp_gap) / 3.0
        } else {
            (avail_w - dsp_pad * 2.0 - 5.0 * dsp_gap) / 6.0
        };
        let vis_w_est = (avg_card_w - 14.0).max(120.0);
        let vis_h = (vis_w_est * 0.80).clamp(142.0, 214.0);
        let dsp_header_h = 30.0_f32;
        let dsp_footer_h = 50.0_f32;
        let dsp_card_h = dsp_header_h + 6.0 + vis_h + 6.0 + dsp_footer_h;

        let arc_head = 32.0_f32;
        let subrow_gap = 28.0_f32;
        let dsp_section_h = if dsp_two_rows {
            arc_head + dsp_card_h + subrow_gap + arc_head + dsp_card_h + 12.0
        } else {
            arc_head + dsp_card_h + 12.0
        };

        let rack_h = row_lbl_h + input_h + inter_row_h + row_lbl_h + dsp_section_h + inter_row_h + row_lbl_h + output_h;
        let top_pad = ((avail_h - rack_h) * 0.5).max(2.0);
        let total_canvas_h = (top_pad + rack_h + 4.0).max(avail_h.min(rack_h + top_pad * 2.0));

        let bypass_t = app.signal_path_state.bypass_t;
        let dot_phase = app.signal_path_state.dot_phase;
        let os_peak_lr = app.signal_path_state.os_peak_lr;
        let ep = app.endpoints.iter().find(|e| e.is_ks01).cloned();
        let track = app
            .now_playing_shared
            .lock()
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let (canvas_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, total_canvas_h), Sense::hover());
        let p = ui.painter_at(canvas_rect);

        let bg_col = theme::bg();
        let surf_col = theme::surface();
        let line_col = theme::hairline();
        let track_col = theme::text();
        let dim_col = theme::dim();
        let acc_col = theme::accent();
        let quiet_conn = theme::blend(line_col, track_col, 0.35);

        let mut dot_paths: Vec<Vec<Pos2>> = Vec::new();

        // ROW 1: INPUT
        let y_in_hdr = canvas_rect.top() + top_pad;
        draw_row_header(&p, Pos2::new(canvas_rect.left(), y_in_hdr), "Input", None, canvas_rect.right());
        let y_in_top = y_in_hdr + row_lbl_h;
        let in_gap = 26.0_f32;
        let in_avail = canvas_rect.width() - in_gap * 2.0;
        let w_src = in_avail * 0.27;
        let w_os = in_avail * 0.44;
        let w_usb = in_avail * 0.29;

        let r_src = Rect::from_min_size(Pos2::new(canvas_rect.left(), y_in_top), Vec2::new(w_src, input_h));
        let r_os = Rect::from_min_size(Pos2::new(r_src.right() + in_gap, y_in_top), Vec2::new(w_os, input_h));
        let r_usb = Rect::from_min_size(Pos2::new(r_os.right() + in_gap, y_in_top), Vec2::new(w_usb, input_h));

        for (a, b) in [(r_src, r_os), (r_os, r_usb)] {
            let cy = a.center().y;
            let seg = vec![Pos2::new(a.right(), cy), Pos2::new(b.left(), cy)];
            p.line_segment([seg[0], seg[1]], Stroke::new(1.6_f32, quiet_conn));
            draw_arrow(&p, Pos2::new(b.left() - 1.0, cy), Vec2::new(1.0, 0.0), quiet_conn);
            if dots_moving {
                dot_paths.push(seg);
            }
        }

        // Source (non-clickable)
        p.rect_filled(r_src, Rounding::same(2.0), surf_col);
        p.rect_stroke(r_src, Rounding::same(2.0), Stroke::new(1.0_f32, line_col));
        p.text(Pos2::new(r_src.left() + 10.0, r_src.top() + 8.0), Align2::LEFT_TOP, "Source", FontId::proportional(13.0), theme::text_on_surface());
        let src_track = track.map(|t| truncate_ascii(&t, 30)).unwrap_or_else(|| "Track: unknown".to_string());
        p.text(Pos2::new(r_src.left() + 10.0, r_src.top() + 30.0), Align2::LEFT_TOP, src_track, FontId::proportional(MIN_FONT), theme::text_on_surface());
        p.text(Pos2::new(r_src.left() + 10.0, r_src.top() + 50.0), Align2::LEFT_TOP, "Format: unknown", FontId::proportional(MIN_FONT), theme::dim_on_surface());

        // OS Output
        {
            let resp = ui.interact(r_os, ui.id().with("sp_os"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                clicked_station = Some(StationId::OsOutput);
            }
            p.rect_filled(r_os, Rounding::same(2.0), surf_col);
            p.rect_stroke(r_os, Rounding::same(2.0), Stroke::new(if resp.hovered() { 1.5_f32 } else { 1.0_f32 }, if resp.hovered() { acc_col } else { line_col }));
            let left_w = r_os.width() * 0.54;
            p.text(Pos2::new(r_os.left() + 10.0, r_os.top() + 8.0), Align2::LEFT_TOP, "OS Output", FontId::proportional(13.0), theme::text_on_surface());
            let likely_exclusive = connected
                && app.usb_streaming
                && (ep.as_ref().zip(hw.as_ref()).map(|(e, s)| e.sample_rate_hz > 0 && s.sample_rate_hz > 0 && e.sample_rate_hz != s.sample_rate_hz).unwrap_or(false)
                    || (app.dev_level_valid
                        && app.dev_peak_lr.map(|(l, r)| l > 0.002 || r > 0.002).unwrap_or(false)
                        && os_peak_lr.map(|(l, r)| l <= 1e-4 && r <= 1e-4).unwrap_or(true)));
            let (fmt_txt, vol_txt) = if let Some(ref ep) = ep {
                let f = if likely_exclusive {
                    "Exclusive mode (OS mixer bypassed)".to_string()
                } else if ep.sample_rate_hz > 0 {
                    format!("Windows format: {} / {}b", fmt_rate_short(ep.sample_rate_hz), ep.bits_per_sample)
                } else {
                    "Windows format: unknown".to_string()
                };
                let v = if (app.vol_mode & 0x01) != 0 {
                    if let Some(ref st) = hw {
                        if st.is_muted {
                            "Muted".to_string()
                        } else {
                            format!("HW {}% | AVSG {}", st.vol_pct, if app.safety_guard_active { "On" } else { "Off" })
                        }
                    } else {
                        "HW vol: unknown".to_string()
                    }
                } else if ep.muted {
                    "Muted".to_string()
                } else {
                    format!("Vol {:.0}% | AVSG {}", ep.volume_pct.round(), if app.safety_guard_active { "On" } else { "Off" })
                };
                (f, v)
            } else {
                ("Windows format: unknown".to_string(), "Endpoint: unknown".to_string())
            };
            p.text(Pos2::new(r_os.left() + 10.0, r_os.top() + 30.0), Align2::LEFT_TOP, fmt_txt, FontId::proportional(MIN_FONT), theme::text_on_surface());
            p.text(Pos2::new(r_os.left() + 10.0, r_os.top() + 50.0), Align2::LEFT_TOP, vol_txt, FontId::proportional(MIN_FONT), theme::dim_on_surface());

            let meter_rect = Rect::from_min_max(
                Pos2::new(r_os.left() + left_w, r_os.top() + 8.0),
                Pos2::new(r_os.right() - 8.0, r_os.bottom() - 8.0),
            );
            let (raw_peaks, m_cap, m_note) = if connected && app.dev_level_valid {
                if app.dev_level_dsd {
                    (None, "USB input (before DSP)", Some("no meter (DSD)"))
                } else if app.dev_level_clip {
                    (app.dev_peak_lr, "USB input (before DSP) [CLIP]", None)
                } else {
                    (app.dev_peak_lr, "USB input (before DSP)", None)
                }
            } else if os_peak_lr.is_some() {
                (os_peak_lr, "Meter: Windows output", None)
            } else {
                (None, "Meter: unknown", None)
            };
            let (smooth_peaks, hold_peaks) = if let Some((rl, rr)) = raw_peaks {
                let dt = app.signal_path_state.last_meter_anim.elapsed().as_secs_f32().clamp(0.001, 0.05);
                app.signal_path_state.last_meter_anim = Instant::now();
                let now = Instant::now();
                let lin_to_db = |v: f32| if v <= 1e-4 { -60.0 } else { (20.0 * v.log10()).clamp(-60.0, 0.0) };
                let db_to_lin = |db: f32| if db <= -59.5 { 0.0 } else { 10.0_f32.powf(db / 20.0) };
                let raw_db = [lin_to_db(rl), lin_to_db(rr)];
                for i in 0..2 {
                    let cur = app.signal_path_state.meter_disp_db[i];
                    if raw_db[i] >= cur {
                        app.signal_path_state.meter_disp_db[i] = raw_db[i];
                    } else {
                        app.signal_path_state.meter_disp_db[i] = (cur - 28.0 * dt).max(raw_db[i]).max(-60.0);
                    }
                    if raw_db[i] >= app.signal_path_state.meter_hold_db[i] {
                        app.signal_path_state.meter_hold_db[i] = raw_db[i];
                        app.signal_path_state.meter_hold_at[i] = now;
                    } else if app.signal_path_state.meter_hold_at[i].elapsed() >= Duration::from_millis(500) {
                        app.signal_path_state.meter_hold_db[i] = (app.signal_path_state.meter_hold_db[i] - 20.0 * dt).max(-60.0);
                    }
                }
                (
                    Some((
                        db_to_lin(app.signal_path_state.meter_disp_db[0]),
                        db_to_lin(app.signal_path_state.meter_disp_db[1]),
                    )),
                    Some((
                        db_to_lin(app.signal_path_state.meter_hold_db[0]),
                        db_to_lin(app.signal_path_state.meter_hold_db[1]),
                    )),
                )
            } else {
                app.signal_path_state.meter_disp_db = [-60.0; 2];
                app.signal_path_state.meter_hold_db = [-60.0; 2];
                (None, None)
            };
            draw_os_peak_meter_ex(&p, meter_rect, smooth_peaks, hold_peaks, m_cap, m_note);
            resp.on_hover_text("Open OS Output volume & mute");
        }

        // USB UAC2 (read-only inspector)
        {
            let resp = ui.interact(r_usb, ui.id().with("sp_usb"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                clicked_station = Some(StationId::Usb);
            }
            p.rect_filled(r_usb, Rounding::same(2.0), surf_col);
            p.rect_stroke(r_usb, Rounding::same(2.0), Stroke::new(if resp.hovered() { 1.5_f32 } else { 1.0_f32 }, if resp.hovered() { acc_col } else { line_col }));
            p.text(Pos2::new(r_usb.left() + 10.0, r_usb.top() + 8.0), Align2::LEFT_TOP, "USB UAC2", FontId::proportional(13.0), theme::text_on_surface());
            let (usb_fmt, usb_err) = if let Some(ref st) = hw {
                let fmt = if st.is_dsd {
                    let mult = if st.sample_rate_hz >= 705_600 { 256 } else if st.sample_rate_hz >= 352_800 { 128 } else { 64 };
                    format!("DSD{mult} (DoP) / 1-bit")
                } else {
                    format!("PCM {} / {}-bit", fmt_rate_short(st.sample_rate_hz), app.stream_bit_depth)
                };
                (fmt, format!("Overrun {} | Underrun {}", st.overrun_count, st.underrun_count))
            } else {
                ("Stream: unknown".to_string(), "Overrun/Underrun: unknown".to_string())
            };
            p.text(Pos2::new(r_usb.left() + 10.0, r_usb.top() + 30.0), Align2::LEFT_TOP, usb_fmt, FontId::proportional(MIN_FONT), theme::text_on_surface());
            p.text(Pos2::new(r_usb.left() + 10.0, r_usb.top() + 50.0), Align2::LEFT_TOP, usb_err, FontId::proportional(MIN_FONT), theme::dim_on_surface());
            let fw_txt = if app.fw_version > 0 { format!("FW v{}", app.fw_version) } else { "FW: unknown".to_string() };
            p.text(Pos2::new(r_usb.right() - 10.0, r_usb.top() + 8.0), Align2::RIGHT_TOP, fw_txt, FontId::proportional(MIN_FONT), theme::dim_on_surface());
            resp.on_hover_text("Inspect USB telemetry (read-only)");
        }

        // ROW 2: DSP RACK
        let y_dsp_hdr = y_in_top + input_h + inter_row_h;
        let dsp_note = match mode {
            PathMode::DsdDirect => "DSD direct - all DSP bypassed",
            PathMode::DspBypass => "DSP bypass - bit-perfect PCM",
            PathMode::DspActive => "Width > Preamp/Bal > PEQ > Loudness > Crossfeed > Soft Clip",
        };
        draw_row_header(&p, Pos2::new(canvas_rect.left(), y_dsp_hdr), "DSP", Some(dsp_note), canvas_rect.right());

        let dsp_box = Rect::from_min_size(
            Pos2::new(canvas_rect.left(), y_dsp_hdr + row_lbl_h),
            Vec2::new(canvas_rect.width(), dsp_section_h),
        );
        p.rect_filled(dsp_box, Rounding::same(2.0), bg_col);
        p.rect_stroke(dsp_box, Rounding::same(2.0), Stroke::new(1.0_f32, line_col));

        {
            let mid_y = y_in_top + input_h + inter_row_h * 0.5;
            let x_from = r_usb.center().x;
            let x_to = dsp_box.left() + 48.0;
            let pts = vec![
                Pos2::new(x_from, r_usb.bottom()),
                Pos2::new(x_from, mid_y),
                Pos2::new(x_to, mid_y),
                Pos2::new(x_to, dsp_box.top()),
            ];
            p.add(egui::Shape::line(pts.clone(), Stroke::new(1.5_f32, quiet_conn)));
            draw_arrow(&p, Pos2::new(x_to, dsp_box.top() - 1.0), Vec2::new(0.0, 1.0), quiet_conn);
            if dots_moving {
                dot_paths.push(pts);
            }
        }

        let mut dsp_rects = [Rect::NOTHING; NUM_DSP];
        let subrows: Vec<std::ops::Range<usize>> = if dsp_two_rows { vec![0..3, 3..6] } else { vec![0..6] };
        for (sri, range) in subrows.iter().enumerate() {
            let count = range.len();
            let w_sum: f32 = range.clone().map(|k| weights[k]).sum();
            let inner_w = dsp_box.width() - dsp_pad * 2.0 - (count.saturating_sub(1) as f32) * dsp_gap;
            let y_top = dsp_box.top() + arc_head + (sri as f32) * (dsp_card_h + subrow_gap + arc_head);
            let mut x = dsp_box.left() + dsp_pad;
            for i in range.clone() {
                let w = inner_w * (weights[i] / w_sum);
                dsp_rects[i] = Rect::from_min_size(Pos2::new(x, y_top), Vec2::new(w, dsp_card_h));
                x += w + dsp_gap;
            }
        }

        let peq_bay_bracket = Rect::from_min_max(
            Pos2::new(dsp_rects[1].left() - 3.0, dsp_rects[1].top() - 3.0),
            Pos2::new(dsp_rects[2].right() + 3.0, dsp_rects[2].bottom() + 3.0),
        );
        p.rect_stroke(
            peq_bay_bracket,
            Rounding::same(3.0),
            Stroke::new(1.0_f32, theme::blend(line_col, if app.peq_enabled && !is_dsd { acc_col } else { line_col }, 0.45)),
        );

        let mut bypass_arches: Vec<(Vec<Pos2>, Pos2, Pos2, Pos2, Color32, f32)> = Vec::new();
        for i in 0..NUM_DSP {
            let r = dsp_rects[i];
            let cy = r.center().y;
            let u = smoothstep(bypass_t[i]);
            let jx_l = r.left() - dsp_gap * 0.40;
            let jx_r = r.right() + dsp_gap * 0.40;
            let is_subrow_start = i == 0 || (dsp_two_rows && i == 3);
            let is_subrow_end = i == NUM_DSP - 1 || (dsp_two_rows && i == 2);

            if !is_subrow_start {
                let prev = i - 1;
                let prev_r = dsp_rects[prev];
                let prev_u = smoothstep(bypass_t[prev]);
                let prev_split = prev_u < 0.5 && dsp_lr[prev] != LrMode::Stereo;
                let cur_split = u < 0.5 && dsp_lr[i] != LrMode::Stereo;
                let x_start = prev_r.right();
                let x_end = r.left();

                if (prev_split || cur_split) && wide_lr_tracks {
                    let yl = cy - 14.0;
                    let yr = cy + 14.0;
                    let (l_on, r_on) = match dsp_lr[i] {
                        LrMode::Split(l, r) => (l, r),
                        _ => match dsp_lr[prev] {
                            LrMode::Split(l, r) => (l, r),
                            _ => (true, true),
                        },
                    };
                    let col_l = if l_on { track_col } else { line_col };
                    let col_r = if r_on { track_col } else { line_col };
                    let seg_l = vec![Pos2::new(x_start, yl), Pos2::new(x_end, yl)];
                    let seg_r = vec![Pos2::new(x_start, yr), Pos2::new(x_end, yr)];
                    p.line_segment([seg_l[0], seg_l[1]], Stroke::new(2.0_f32, col_l));
                    p.line_segment([seg_r[0], seg_r[1]], Stroke::new(2.0_f32, col_r));
                    if l_on {
                        draw_arrow(&p, Pos2::new(x_end - 1.0, yl), Vec2::new(1.0, 0.0), col_l);
                        if dots_moving { dot_paths.push(seg_l); }
                    }
                    if r_on {
                        draw_arrow(&p, Pos2::new(x_end - 1.0, yr), Vec2::new(1.0, 0.0), col_r);
                        if dots_moving { dot_paths.push(seg_r); }
                    }
                    let mid_x = (x_start + x_end) * 0.5;
                    draw_backed_badge(&p, Pos2::new(mid_x, yl - 12.0), "L", dim_col, bg_col);
                    draw_backed_badge(&p, Pos2::new(mid_x, yr + 12.0), "R", dim_col, bg_col);
                } else {
                    let seg = vec![Pos2::new(x_start, cy), Pos2::new(x_end, cy)];
                    let seg_col = if u > 0.5 { theme::blend(track_col, line_col, 0.5) } else { track_col };
                    p.line_segment([seg[0], seg[1]], Stroke::new(2.0_f32, seg_col));
                    if u < 0.5 {
                        draw_arrow(&p, Pos2::new(x_end - 1.0, cy), Vec2::new(1.0, 0.0), track_col);
                        if dots_moving {
                            dot_paths.push(seg);
                        }
                    }
                    if prev_split || cur_split {
                        let mid_x = (x_start + x_end) * 0.5;
                        draw_backed_badge(&p, Pos2::new(mid_x, cy - 16.0), "L/R", dim_col, bg_col);
                    }
                }
            }

            if u > 0.01 {
                let p0_x = if is_subrow_start { r.left() - 9.0 } else { jx_l };
                let p3_x = if is_subrow_end { r.right() + 9.0 } else { jx_r };
                let target_y = r.top() - 18.0;
                let arch_y = cy + (target_y - cy) * u;
                let arch_pts = build_bypass_arch(p0_x, p3_x, cy, arch_y);
                let arc_col = theme::blend(line_col, track_col, u);
                let apex = Pos2::new((p0_x + p3_x) * 0.5 + 3.0, arch_y);
                bypass_arches.push((arch_pts, Pos2::new(p0_x, cy), Pos2::new(p3_x, cy), apex, arc_col, u));
            }
        }

        if dsp_two_rows {
            let r_end = dsp_rects[2];
            let r_next = dsp_rects[3];
            let xr = r_end.right() + 10.0;
            let xl = r_next.left() - 10.0;
            let y_mid = r_end.bottom() + subrow_gap * 0.5;
            let wrap = vec![
                Pos2::new(r_end.right(), r_end.center().y),
                Pos2::new(xr, r_end.center().y),
                Pos2::new(xr, y_mid),
                Pos2::new(xl, y_mid),
                Pos2::new(xl, r_next.center().y),
                Pos2::new(r_next.left(), r_next.center().y),
            ];
            p.add(egui::Shape::line(wrap.clone(), Stroke::new(2.0_f32, track_col)));
            draw_arrow(&p, Pos2::new((xr + xl) * 0.5, y_mid), Vec2::new(-1.0, 0.0), track_col);
            if dots_moving {
                dot_paths.push(wrap);
            }
        }

        // ROW 3: OUTPUT
        let y_out_hdr = dsp_box.bottom() + inter_row_h;
        draw_row_header(&p, Pos2::new(canvas_rect.left(), y_out_hdr), "Output", None, canvas_rect.right());
        let y_out_top = y_out_hdr + row_lbl_h;
        let out_gap = 28.0_f32;
        let out_w = (canvas_rect.width() - out_gap) * 0.5;
        let r_dac = Rect::from_min_size(Pos2::new(canvas_rect.left(), y_out_top), Vec2::new(out_w, output_h));
        let r_out = Rect::from_min_size(Pos2::new(r_dac.right() + out_gap, y_out_top), Vec2::new(out_w, output_h));

        {
            let mid_y = dsp_box.bottom() + inter_row_h * 0.5;
            let x_from = dsp_rects[5].center().x;
            let x_to = r_dac.left() + 48.0;
            let pts = vec![
                Pos2::new(x_from, dsp_box.bottom()),
                Pos2::new(x_from, mid_y),
                Pos2::new(x_to, mid_y),
                Pos2::new(x_to, r_dac.top()),
            ];
            p.add(egui::Shape::line(pts.clone(), Stroke::new(1.5_f32, quiet_conn)));
            draw_arrow(&p, Pos2::new(x_to, r_dac.top() - 1.0), Vec2::new(0.0, 1.0), quiet_conn);
            if dots_moving {
                dot_paths.push(pts);
            }
        }
        {
            let cy = r_dac.center().y;
            let seg = vec![Pos2::new(r_dac.right(), cy), Pos2::new(r_out.left(), cy)];
            p.line_segment([seg[0], seg[1]], Stroke::new(1.6_f32, quiet_conn));
            draw_arrow(&p, Pos2::new(r_out.left() - 1.0, cy), Vec2::new(1.0, 0.0), quiet_conn);
            if dots_moving {
                dot_paths.push(seg);
            }
        }

        if dots_moving {
            draw_dots_on_polylines(&p, &dot_paths, dot_phase, acc_col);
        }

        let dsp_titles = ["Stereo Width", "Preamp + Bal", "Parametric EQ", "Loudness", "Crossfeed", "Soft Clip"];
        let dsp_ids = [
            StationId::Width,
            StationId::PreampBal,
            StationId::Peq,
            StationId::Loudness,
            StationId::Crossfeed,
            StationId::SoftClip,
        ];
        for i in 0..NUM_DSP {
            let r = dsp_rects[i];
            let u = smoothstep(bypass_t[i]);
            let is_dimmed = u > 0.5;
            let card_fill = if is_dimmed { bg_col } else { surf_col };

            let sw_rect = Rect::from_min_size(Pos2::new(r.right() - 42.0, r.top() + 7.0), Vec2::new(34.0, 16.0));
            let mut sw_hovered = false;
            let mut sw_clicked = false;
            let has_switch = i != 1;

            let card_resp = ui.interact(r, ui.id().with(("sp_dsp_card", i)), Sense::click());
            let hovered = card_resp.hovered();
            let border_col = if hovered {
                acc_col
            } else if is_dimmed {
                line_col
            } else {
                theme::blend(line_col, track_col, 0.25)
            };

            p.rect_filled(r, Rounding::same(3.0), card_fill);
            p.rect_stroke(r, Rounding::same(3.0), Stroke::new(if hovered { 1.5_f32 } else { 1.0_f32 }, border_col));

            let title_col = if is_dimmed { dim_col } else { theme::text_on_surface() };
            let val_col = if is_dimmed { dim_col } else { theme::text_on_surface() };
            let sub_col = if is_dimmed { dim_col } else { theme::dim_on_surface() };

            p.text(Pos2::new(r.left() + 8.0, r.top() + 7.0), Align2::LEFT_TOP, dsp_titles[i], FontId::proportional(13.0), title_col);

            if has_switch {
                let (is_on, tip, act) = match i {
                    0 => (app.stereo_width_pct != 100, "Toggle Stereo Width (Off = 100%)", DspAction::ToggleWidth),
                    2 => (app.peq_enabled, "Shared PEQ On switch (controls Preamp + Bal & PEQ)", DspAction::TogglePeqShared),
                    3 => (app.loudness_pct > 0, "Toggle ISO 226 Loudness (Off = 0%)", DspAction::ToggleLoudness),
                    4 => (
                        app.xfeed_feed_pct > 0 || app.phase_flags != 0 || app.mono_maker_hz >= 40 || app.delay_l_x10 > 0 || app.delay_r_x10 > 0,
                        "Toggle Crossfeed (Off = 0)",
                        DspAction::ToggleCrossfeed,
                    ),
                    _ => (slot.soft_clip || app.comp_enabled, "Toggle Soft Clip limiter", DspAction::ToggleSoftClip),
                };
                let (c, h) = draw_switch(ui, &p, sw_rect, dsp_titles[i], is_on && !is_dsd, is_dsd, tip);
                sw_clicked = c;
                sw_hovered = h;
                if c {
                    pending_action = Some(act);
                }
                if i == 2 {
                    p.text(
                        Pos2::new(sw_rect.left() - 6.0, sw_rect.center().y),
                        Align2::RIGHT_CENTER,
                        "PEQ On",
                        FontId::proportional(MIN_FONT),
                        sub_col,
                    );
                }
            } else {
                p.text(
                    Pos2::new(r.right() - 8.0, r.top() + 8.0),
                    Align2::RIGHT_TOP,
                    "via PEQ",
                    FontId::proportional(MIN_FONT),
                    sub_col,
                );
            }

            if hovered && !sw_hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if card_resp.clicked() && !sw_clicked && !sw_hovered {
                clicked_station = Some(dsp_ids[i]);
            }

            p.line_segment(
                [Pos2::new(r.left() + 6.0, r.top() + dsp_header_h), Pos2::new(r.right() - 6.0, r.top() + dsp_header_h)],
                Stroke::new(1.0_f32, line_col),
            );

            let vis_rect = Rect::from_min_max(
                Pos2::new(r.left() + 7.0, r.top() + dsp_header_h + 6.0),
                Pos2::new(r.right() - 7.0, r.bottom() - dsp_footer_h - 4.0),
            );

            match i {
                0 => draw_width_visual(&p, vis_rect, app.stereo_width_pct, is_dimmed),
                1 => draw_preamp_bal_visual(
                    &p,
                    vis_rect,
                    slot.preamp_db,
                    hw.as_ref().and_then(|s| s.auto_trim_db),
                    app.auto_headroom,
                    slot.balance_db,
                    is_dimmed,
                ),
                2 => draw_peq_visual(&p, vis_rect, &slot.bands, slot.preamp_db, app.peq_enabled, has_lr_peq, is_dimmed),
                3 => draw_loudness_visual(&p, vis_rect, app.loudness_pct, hw.as_ref().map(|s| s.last_atten), is_dimmed),
                4 => draw_crossfeed_visual_ex(
                    &p,
                    vis_rect,
                    app.xfeed_feed_pct,
                    app.xfeed_cutoff_hz,
                    app.phase_flags,
                    app.mono_maker_hz,
                    app.delay_l_x10,
                    app.delay_r_x10,
                    is_dimmed,
                ),
                _ => draw_dynamics_visual(
                    &p,
                    vis_rect,
                    slot.soft_clip,
                    app.comp_enabled,
                    app.comp_thresh_x10 as f32 / 10.0,
                    app.comp_ratio_x10 as f32 / 10.0,
                    app.comp_knee_db as f32,
                    app.comp_makeup_x10 as f32 / 10.0,
                    app.limiter_ceil_x10 as f32 / 10.0,
                    app.comp_gr_db,
                    is_dimmed,
                ),
            }

            let foot_y = r.bottom() - dsp_footer_h + 2.0;
            let (big_val, sub_line) = match i {
                0 => {
                    let big = format!("{}%", app.stereo_width_pct);
                    let sub = if is_dsd {
                        "DSD direct"
                    } else if app.stereo_width_pct == 0 {
                        "Mono (M/S)"
                    } else if app.stereo_width_pct == 100 {
                        "Off (1:1 stereo)"
                    } else {
                        "M/S spread"
                    }
                    .to_string();
                    (big, sub)
                }
                1 => {
                    let big = format!("{:+.1} dB", slot.preamp_db);
                    let bal_s = if slot.balance_db <= -29.5 {
                        "Bal L only".to_string()
                    } else if slot.balance_db >= 29.5 {
                        "Bal R only".to_string()
                    } else if slot.balance_db.abs() >= 0.05 {
                        format!("Bal {:+.1} dB", slot.balance_db)
                    } else if app.auto_headroom {
                        match hw.as_ref().and_then(|s| s.auto_trim_db) {
                            Some(t) => format!("Auto-HR {t:+.1} dB"),
                            None => "Auto-HR: unknown".to_string(),
                        }
                    } else {
                        "Bal center".to_string()
                    };
                    (big, bal_s)
                }
                2 => {
                    let big = format!("{active_bands}/{vis} bands");
                    let sub = if has_lr_peq {
                        format!("L:{l_bands} R:{r_bands} | {}", truncate_ascii(&slot.name, 14))
                    } else {
                        truncate_ascii(&slot.name, 20)
                    };
                    (big, sub)
                }
                3 => {
                    let big = format!("{}%", app.loudness_pct);
                    let sub = if is_dsd {
                        "DSD direct".to_string()
                    } else if app.loudness_pct == 0 {
                        "Off".to_string()
                    } else if hw.as_ref().map(|s| s.last_atten == 0).unwrap_or(false) {
                        "0 dB at max vol".to_string()
                    } else if hw.is_none() {
                        "Atten: unknown".to_string()
                    } else {
                        "ISO 226 shelves".to_string()
                    };
                    (big, sub)
                }
                4 => {
                    let big = XF_LABELS[(app.crossfeed as usize).min(3)].to_string();
                    let sub = if is_dsd { "DSD direct" } else if app.crossfeed > 0 { "700 Hz L/R" } else { "Bypassed" }.to_string();
                    (big, sub)
                }
                _ => {
                    let big = if is_dsd || mode == PathMode::DspBypass {
                        "Bypass".to_string()
                    } else if !dsp_bypassed[5] {
                        "On".to_string()
                    } else {
                        "Off".to_string()
                    };
                    let sub = if slot.soft_clip { "Knee -0.45 dBFS" } else { "Hard clamp 0 dB" }.to_string();
                    (big, sub)
                }
            };

            p.text(Pos2::new(r.left() + 8.0, foot_y), Align2::LEFT_TOP, big_val, FontId::proportional(18.0), val_col);
            p.text(Pos2::new(r.left() + 8.0, foot_y + 24.0), Align2::LEFT_TOP, sub_line, FontId::proportional(MIN_FONT), sub_col);

            if !sw_hovered {
                card_resp.on_hover_text(format!("Open {} detail editor", dsp_titles[i]));
            }
        }

        let mut arch_dot_paths: Vec<Vec<Pos2>> = Vec::new();
        for (arch_pts, p0, p3, apex, arc_col, u) in bypass_arches {
            p.add(egui::Shape::line(arch_pts.clone(), Stroke::new(2.0_f32, arc_col)));
            if u > 0.35 {
                draw_arrow(&p, apex, Vec2::new(1.0, 0.0), arc_col);
            }
            p.circle_filled(p0, 3.0, arc_col);
            p.circle_filled(p3, 3.0, arc_col);
            if u > 0.5 && dots_moving {
                arch_dot_paths.push(arch_pts);
            }
        }
        if dots_moving && !arch_dot_paths.is_empty() {
            draw_dots_on_polylines(&p, &arch_dot_paths, dot_phase, acc_col);
        }

        // Output row cards
        {
            let resp = ui.interact(r_dac, ui.id().with("sp_dac"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                clicked_station = Some(StationId::Dac);
            }
            p.rect_filled(r_dac, Rounding::same(2.0), surf_col);
            p.rect_stroke(r_dac, Rounding::same(2.0), Stroke::new(if resp.hovered() { 1.5_f32 } else { 1.0_f32 }, if resp.hovered() { acc_col } else { line_col }));
            let filt_name = DAC_FILTERS[(app.dac_filter as usize).min(6)];
            let filt_line = if app.rate_profile_en {
                format!("Filter: {filt_name} (Auto)")
            } else {
                format!("Filter: {filt_name}")
            };
            let atten_str = match &hw {
                Some(st) if st.last_atten == 0xFF => "Atten: -INF (Mute)".to_string(),
                Some(st) => format!("Atten: -{:.1} dB", st.last_atten as f32 * 0.5),
                None => "Atten: unknown".to_string(),
            };
            let chip_str = match &hw {
                Some(st) => format!("DPLL {} | Chip 0x{:02X} | THD C2 {} C3 {}", app.dpll_bw, st.dac_chip_id, app.thd_c2, app.thd_c3),
                None => format!("DPLL {} | Chip: unknown | THD C2 {} C3 {}", app.dpll_bw, app.thd_c2, app.thd_c3),
            };
            p.text(Pos2::new(r_dac.left() + 10.0, r_dac.top() + 8.0), Align2::LEFT_TOP, "ES9038Q2M DAC", FontId::proportional(13.0), theme::text_on_surface());
            p.text(Pos2::new(r_dac.left() + 10.0, r_dac.top() + 28.0), Align2::LEFT_TOP, filt_line, FontId::proportional(MIN_FONT), theme::text_on_surface());
            p.text(Pos2::new(r_dac.left() + 10.0, r_dac.top() + 48.0), Align2::LEFT_TOP, chip_str, FontId::proportional(MIN_FONT), theme::dim_on_surface());
            p.text(Pos2::new(r_dac.right() - 10.0, r_dac.top() + 28.0), Align2::RIGHT_TOP, atten_str, FontId::proportional(MIN_FONT), theme::text_on_surface());
            resp.on_hover_text("Open ES9038Q2M DAC editor");
        }
        {
            let resp = ui.interact(r_out, ui.id().with("sp_out"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                clicked_station = Some(StationId::Output);
            }
            p.rect_filled(r_out, Rounding::same(2.0), surf_col);
            p.rect_stroke(r_out, Rounding::same(2.0), Stroke::new(if resp.hovered() { 1.5_f32 } else { 1.0_f32 }, if resp.hovered() { acc_col } else { line_col }));
            let indep_hw = (app.vol_mode & 0x01) != 0;
            let muted = if indep_hw {
                hw.as_ref().map(|s| s.is_muted || s.last_atten == 0xFF).unwrap_or(false)
            } else {
                ep.as_ref().map(|e| e.muted).unwrap_or(false)
                    || hw.as_ref().map(|s| s.last_atten == 0xFF).unwrap_or(false)
            };
            let vol_mode_lbl = if indep_hw { "Independent HW" } else { "Synced OS Volume" };
            let vol_str = if muted {
                "Muted".to_string()
            } else if indep_hw {
                if let Some(ref st) = hw {
                    format!("{vol_mode_lbl} ({}%)", st.vol_pct)
                } else {
                    format!("{vol_mode_lbl} (vol: unknown)")
                }
            } else if let Some(ref ep) = ep {
                format!("{vol_mode_lbl} ({:.0}%)", ep.volume_pct.round())
            } else {
                format!("{vol_mode_lbl} (vol: unknown)")
            };
            p.text(Pos2::new(r_out.left() + 10.0, r_out.top() + 8.0), Align2::LEFT_TOP, "Output", FontId::proportional(13.0), theme::text_on_surface());
            p.text(Pos2::new(r_out.left() + 10.0, r_out.top() + 28.0), Align2::LEFT_TOP, format!("3.5mm SE | {vol_str}"), FontId::proportional(MIN_FONT), theme::text_on_surface());
            p.text(Pos2::new(r_out.left() + 10.0, r_out.top() + 48.0), Align2::LEFT_TOP, "Load: unknown", FontId::proportional(MIN_FONT), theme::dim_on_surface());
            resp.on_hover_text("Inspect Output summary (read-only)");
        }
    }

    // Apply switch & confirmation actions (reusing existing HID commands & Protect Slots)
    if let Some(action) = pending_action {
        match action {
            DspAction::ToggleWidth => {
                if app.stereo_width_pct != 100 {
                    app.signal_path_state.last_width_pct = Some(app.stereo_width_pct);
                    app.stereo_width_pct = 100;
                    app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                    app.flash_dirty = true;
                } else if let Some(prev) = app.signal_path_state.last_width_pct.filter(|&v| v != 100) {
                    app.stereo_width_pct = prev;
                    app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                    app.flash_dirty = true;
                } else {
                    app.signal_path_state.selected_station = Some(StationId::Width);
                }
            }
            DspAction::TogglePeqShared => {
                if !app.peq_enabled {
                    app.peq_enabled = true;
                    app.confirm_level_jump = None;
                    let s = &app.slots[app.active_slot];
                    app.hid.set_preamp_dsp(s.preamp_db, true, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                    app.flash_dirty = true;
                } else {
                    let trim = hw.as_ref().and_then(|s| s.auto_trim_db);
                    if let Some(reason) = peq_off_confirm_reason(slot.preamp_db, app.auto_headroom, trim) {
                        app.confirm_level_jump = Some(LevelJumpConfirm::PeqOff { reason });
                    } else {
                        app.peq_enabled = false;
                        app.confirm_level_jump = None;
                        let s = &app.slots[app.active_slot];
                        app.hid.set_preamp_dsp(s.preamp_db, false, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                        app.flash_dirty = true;
                    }
                }
            }
            DspAction::ToggleLoudness => {
                if app.loudness_pct > 0 {
                    app.signal_path_state.last_loudness_pct = Some(app.loudness_pct);
                    app.loudness_pct = 0;
                    app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                    app.flash_dirty = true;
                } else if let Some(prev) = app.signal_path_state.last_loudness_pct.filter(|&v| v > 0) {
                    app.loudness_pct = prev;
                    app.hid.set_ext_dsp(app.stereo_width_pct, app.loudness_pct, app.rate_profile_en, app.prof_filter, app.prof_dpll);
                    app.flash_dirty = true;
                } else {
                    app.signal_path_state.selected_station = Some(StationId::Loudness);
                }
            }
            DspAction::ToggleCrossfeed => {
                if app.crossfeed > 0 {
                    app.signal_path_state.last_crossfeed = Some(app.crossfeed);
                    app.crossfeed = 0;
                    let s = &app.slots[app.active_slot];
                    app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                    app.flash_dirty = true;
                } else if let Some(prev) = app.signal_path_state.last_crossfeed.filter(|&v| v > 0) {
                    app.crossfeed = prev;
                    let s = &app.slots[app.active_slot];
                    app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                    app.flash_dirty = true;
                } else {
                    app.signal_path_state.selected_station = Some(StationId::Crossfeed);
                }
            }
            DspAction::ToggleSoftClip => {
                // Non-destructive master Dynamics bypass: saves/restores Comp, Color, Dyn EQ, and Soft Clip.
                let any_on = app.comp_enabled || app.color_mode != 0 || app.deess_enabled || app.slots[app.active_slot].soft_clip;
                app.ensure_editable_slot();
                if any_on {
                    let saved = (app.comp_enabled, app.color_mode, app.deess_enabled, app.slots[app.active_slot].soft_clip);
                    app.signal_path_state.dyn_bypass_saved = Some(saved);
                    app.comp_enabled = false;
                    app.color_mode = 0;
                    app.deess_enabled = false;
                    app.slots[app.active_slot].soft_clip = false;
                } else {
                    let (ce, cm, de, sc) = app.signal_path_state.dyn_bypass_saved.take().unwrap_or((false, 0, false, true));
                    app.comp_enabled = ce;
                    app.color_mode = cm;
                    app.deess_enabled = de;
                    app.slots[app.active_slot].soft_clip = sc;
                }
                let s = &app.slots[app.active_slot];
                app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
                app.hid.set_comp_dsp(app.comp_enabled, app.comp_thresh_x10, app.comp_ratio_x10, app.comp_attack_ms, app.comp_release_ms, app.comp_knee_db, app.comp_makeup_x10, app.limiter_ceil_x10);
                app.hid.set_fx_dsp(app.color_mode, app.color_drive_pct, app.color_mix_pct, app.deess_enabled, app.deess_freq_hz, app.deess_thresh_x10, app.deess_max_cut_x10, app.deess_q_x100);
                app.flash_dirty = true;
            }
        }
    }

    if let Some(st) = clicked_station {
        app.signal_path_state.selected_station = Some(st);
    }
    let esc_consumed = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("sp_esc_consumed")).unwrap_or(false));
    if esc_consumed {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("sp_esc_consumed"), false));
    } else if app.signal_path_state.selected_station.is_some()
        && (close_editor || ui.input(|i| i.key_pressed(egui::Key::Escape)))
    {
        app.signal_path_state.selected_station = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::signal_path_visuals::soft_limit_transfer;

    #[test]
    fn soft_limit_transfer_matches_knee_and_asymptote() {
        assert!((soft_limit_transfer(0.5) - 0.5).abs() < 1e-6);
        assert!((soft_limit_transfer(0.95) - 0.95).abs() < 1e-6);
        assert!(soft_limit_transfer(1.4) > 0.95 && soft_limit_transfer(1.4) < 1.0);
        assert!(soft_limit_transfer(-1.4) < -0.95 && soft_limit_transfer(-1.4) > -1.0);
    }

    #[test]
    fn dsd_bypasses_all_dsp_stages() {
        let (mode, byp, lr) = evaluate_dsp_flags(true, true, -3.0, 4.0, true, true, 2, 140, 50, 5, true);
        assert_eq!(mode, PathMode::DsdDirect);
        assert_eq!(byp, [true; 6]);
        assert_eq!(lr, [LrMode::Stereo; 6]);
    }

    #[test]
    fn full_bypass_reports_dsp_bypass_and_bypasses_all_stages() {
        let (mode, byp, _) = evaluate_dsp_flags(false, false, -3.0, 2.0, true, true, 0, 100, 0, 4, true);
        assert_eq!(mode, PathMode::DspBypass);
        assert_eq!(byp, [true; 6]);
    }

    #[test]
    fn lr_splits_only_where_firmware_splits_or_mixes() {
        let (mode, byp, lr) = evaluate_dsp_flags(false, true, -2.0, 0.0, false, true, 1, 130, 40, 3, false);
        assert_eq!(mode, PathMode::DspActive);
        assert_eq!(byp, [false; 6]);
        assert_eq!(
            lr,
            [LrMode::Mix, LrMode::Stereo, LrMode::Stereo, LrMode::Stereo, LrMode::Mix, LrMode::Stereo]
        );

        let (_, _, lr2) = evaluate_dsp_flags(false, true, 0.0, -30.0, false, true, 0, 100, 0, 2, true);
        assert_eq!(lr2[1], LrMode::Split(true, false));
        assert_eq!(lr2[2], LrMode::Split(true, true));
    }

    #[test]
    fn soft_clip_follows_firmware_peq_or_loudness_gate() {
        let (_, byp, _) = evaluate_dsp_flags(false, false, 0.0, 0.0, false, true, 1, 100, 0, 0, false);
        assert!(byp[5]);
        let (_, byp2, _) = evaluate_dsp_flags(false, false, 0.0, 0.0, false, true, 0, 100, 25, 0, false);
        assert!(!byp2[5]);
    }
}
