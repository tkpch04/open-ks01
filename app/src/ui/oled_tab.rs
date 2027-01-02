// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use crate::peq::{default_slots, total_response_db};
use crate::theme::{section_heading};
use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

const OLED_MODES: [&str; 9] = [
    "Dashboard",
    "Stereo VU",
    "16-Band Spectrum",
    "PEQ Curve",
    "Oscilloscope",
    "Minimal Rate",
    "Custom Art",
    "Signal Path",
    "Widgets",
];

const BTN_ACTIONS: [&str; 15] = [
    "None",
    "Vol +",
    "Vol -",
    "Play/Pause",
    "Next Track",
    "Prev Track",
    "Cycle Preset",
    "Mute Toggle",
    "Toggle OLED",
    "Cycle OLED Mode",
    "Toggle PEQ",
    "Next Filter",
    "Flip OLED 180",
    "Toggle Vol Mode",
    "Open Menu",
];

const BTN_PRESETS: [(&str, [u8; 8]); 4] = [
    ("Default", [1, 4, 6, 2, 5, 3, 9, 14]),
    ("Media", [1, 4, 1, 2, 5, 2, 3, 7]),
    ("Pure Audio", [1, 6, 8, 2, 11, 12, 9, 13]),
    ("DSP Control", [1, 6, 10, 2, 11, 9, 7, 14]),
];

fn draw_oled_bitmap_text(
    p: &egui::Painter,
    screen: Rect,
    ox: f32,
    oy: f32,
    text: &str,
    big: bool,
    col: Color32,
) {
    let sx = screen.width() / 128.0;
    let sy = screen.height() / 32.0;
    let mult = if big { 2.0 } else { 1.0 };
    let step = if big { 12.0 } else { 6.0 };
    let mut cur = ox;
    for ch in text.chars() {
        if cur + (5.0 * mult) > 128.0 {
            break;
        }
        let glyph = crate::oled_art::glyph_5x7(ch);
        for (gc, &bits) in glyph.iter().enumerate() {
            for gr in 0..7u8 {
                if (bits & (1u8 << gr)) != 0 {
                    let px = cur + gc as f32 * mult;
                    let py = oy + gr as f32 * mult;
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(screen.left() + px * sx, screen.top() + py * sy),
                            Vec2::new((mult * sx).max(1.0), (mult * sy).max(1.0)),
                        ),
                        0.0,
                        col,
                    );
                }
            }
        }
        cur += step;
    }
}

fn draw_oled_widget_item(
    p: &egui::Painter,
    screen: Rect,
    wd: &crate::oled_art::WidgetItem,
    app: &OpenKs01App,
    clock_hm: &str,
    clock_hms: &str,
    col: Color32,
) -> (f32, f32, f32, f32) {
    let sx = screen.width() / 128.0;
    let sy = screen.height() / 32.0;
    let wx = wd.x.min(127) as f32;
    let big = (wd.flags & 1) != 0;
    let raw_y = wd.y.min(31) as f32;
    let wy = match wd.wtype {
        9 | 10 | 13 => raw_y,
        _ => {
            if big { raw_y.min(18.0) } else { raw_y.min(25.0) }
        }
    };
    let slot_name = &app.slots[app.active_slot].name;
    let preset_up: String = slot_name.chars().take(10).collect::<String>().to_uppercase();
    let vol_pct = app
        .endpoints
        .iter()
        .find(|e| e.is_ks01)
        .map(|e| e.volume_pct.round() as u32)
        .unwrap_or(app.startup_vol_pct as u32);
    let is_dsd = app.hw_status.as_ref().map(|s| s.is_dsd).unwrap_or(false);
    let mode_tag = if is_dsd { "DSD" } else { "PCM" };
    let bit_tag = if is_dsd { "1B" } else { "32B" };
    let rate_str = app
        .endpoints
        .iter()
        .find(|e| e.is_ks01)
        .map(|e| format!("{}K", e.sample_rate_hz / 1000))
        .unwrap_or_else(|| "48K".to_string());
    let temp_s = app
        .hw_status
        .as_ref()
        .and_then(|s| s.temp_c)
        .map(|t| format!("{t}C"))
        .unwrap_or_else(|| "--C".into());
    const FILT: [&str; 7] = ["APOD", "FLIN", "SLIN", "FMIN", "SMIN", "HYBR", "BRIK"];
    let flt_s = FILT[(app.dac_filter as usize).min(6)];
    let curve_s = if (app.vol_mode & 0x80) != 0 { "LOG" } else { "STD" };

    match wd.wtype {
        9 => {
            for dy in [1.0_f32, 5.0] {
                let wpx = if dy < 3.0 { 36.0 } else { 28.0 };
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(screen.left() + wx * sx, screen.top() + (wy + dy) * sy),
                        Vec2::new(wpx * sx, 2.0 * sy),
                    ),
                    0.0,
                    col,
                );
            }
            (wx, wy, 46.0, 8.0)
        }
        10 => {
            let pg_y = ((wy as u8 / 8).min(3) * 8) as f32;
            draw_oled_bitmap_text(p, screen, wx, pg_y, "NOW PLAYING", false, col);
            (wx, pg_y, (128.0 - wx).min(66.0), 7.0)
        }
        13 => {
            let dyn_on = app.comp_enabled || app.color_mode != 0 || app.deess_enabled;
            let sp_on = app.xfeed_feed_pct > 0 || app.phase_flags != 0 || app.mono_maker_hz >= 40 || app.delay_l_x10 > 0 || app.delay_r_x10 > 0;
            let on6 = [
                app.usb_streaming,
                !is_dsd && app.stereo_width_pct != 100,
                !is_dsd && app.peq_enabled,
                !is_dsd && sp_on,
                !is_dsd && (app.slots[app.active_slot].soft_clip || dyn_on),
                true,
            ];
            let labels = ['I', 'W', 'E', 'C', if dyn_on { 'Y' } else { 'S' }, 'D'];
            let bg = Color32::from_rgb(0x05, 0x05, 0x05);
            for k in 0..6 {
                let bx = wx + k as f32 * 12.0;
                if bx + 10.0 > 128.0 {
                    break;
                }
                let br = Rect::from_min_size(
                    Pos2::new(screen.left() + bx * sx, screen.top() + wy * sy),
                    Vec2::new(9.0 * sx, 8.0 * sy),
                );
                if on6[k] {
                    p.rect_filled(br, 0.0, col);
                } else {
                    p.rect_stroke(br, 0.0, Stroke::new(1.0_f32, col));
                }
                let mut tmp = [0u8; 4];
                let s = labels[k].encode_utf8(&mut tmp);
                draw_oled_bitmap_text(p, screen, bx + 2.0, wy, s, false, if on6[k] { bg } else { col });
                if k < 5 && bx + 11.0 < 128.0 {
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(screen.left() + (bx + 10.0) * sx, screen.top() + (wy + 3.0) * sy),
                            Vec2::new(sx.max(1.0), sy.max(1.0)),
                        ),
                        0.0,
                        col,
                    );
                }
            }
            (wx, wy, 70.0, 8.0)
        }
        _ => {
            let txt: String = match wd.wtype {
                1 => {
                    if (wd.flags & 2) != 0 {
                        clock_hms.to_string()
                    } else {
                        clock_hm.to_string()
                    }
                }
                2 => rate_str,
                3 => bit_tag.to_string(),
                4 => format!("{vol_pct}%"),
                5 => temp_s,
                6 => if preset_up.is_empty() { "FLAT".to_string() } else { preset_up },
                7 => flt_s.to_string(),
                8 => curve_s.to_string(),
                11 => if app.peq_enabled { "EQ:ON".to_string() } else { "EQ:OFF".to_string() },
                12 => mode_tag.to_string(),
                _ => "NONE".to_string(),
            };
            draw_oled_bitmap_text(p, screen, wx, wy, &txt, big, col);
            let n = txt.chars().count() as f32;
            let cw = if big { 12.0 } else { 6.0 };
            let gap = if big { 2.0 } else { 1.0 };
            let w = (n * cw - gap).max(cw - gap).min(128.0 - wx);
            let h = if big { 14.0 } else { 7.0 };
            (wx, wy, w, h)
        }
    }
}

fn draw_oled_preview(app: &OpenKs01App, ui: &mut egui::Ui) {
    ui.vertical(|ui| {
        let desired = Vec2::new(280.0, 74.0);
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, Rounding::same(2.0), crate::theme::surface());
        p.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, crate::theme::hairline()));
        let screen = rect.shrink(5.0);
        // Physical SSD1306 OLED panel is always deep black regardless of app theme
        p.rect_filled(screen, Rounding::same(1.0), Color32::from_rgb(0x05, 0x05, 0x05));

        if !app.oled_enabled {
            p.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "OLED SLEEP",
                egui::FontId::proportional(11.5),
                Color32::from_rgb(0x8E, 0x8E, 0x8E),
            );
        } else {
            let alpha = ((app.oled_brightness as f32 / 255.0).clamp(0.28, 1.0) * 255.0) as u8;
            let ink = Color32::from_rgba_unmultiplied(0xED, 0xED, 0xED, alpha);
            let dim = Color32::from_rgba_unmultiplied(0x8E, 0x8E, 0x8E, alpha);
            let slot_name = &app.slots[app.active_slot].name;
            let vol_pct = app
                .endpoints
                .iter()
                .find(|e| e.is_ks01)
                .map(|e| e.volume_pct.round() as u32)
                .unwrap_or(app.startup_vol_pct as u32);
            let is_dsd = app.hw_status.as_ref().map(|s| s.is_dsd).unwrap_or(false);
            let mode_tag = if is_dsd { "DSD" } else { "PCM" };
            let bit_tag = if is_dsd { "1B" } else { "32B" };
            let rate_str = app
                .endpoints
                .iter()
                .find(|e| e.is_ks01)
                .map(|e| format!("{}K", e.sample_rate_hz / 1000))
                .unwrap_or_else(|| "48K".to_string());
            let fmt_full = if is_dsd {
                "DSD128 1B".to_string()
            } else {
                format!("PCM {rate_str} 32B")
            };

            match app.oled_mode {
                0 => {
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 6.0), egui::Align2::LEFT_TOP, &rate_str, egui::FontId::proportional(16.0), ink);
                    p.text(Pos2::new(screen.center().x - 8.0, screen.top() + 6.0), egui::Align2::CENTER_TOP, mode_tag, egui::FontId::proportional(9.5), dim);
                    p.text(Pos2::new(screen.center().x - 8.0, screen.top() + 17.0), egui::Align2::CENTER_TOP, bit_tag, egui::FontId::proportional(9.5), dim);
                    p.text(Pos2::new(screen.right() - 6.0, screen.top() + 6.0), egui::Align2::RIGHT_TOP, format!("{vol_pct}%"), egui::FontId::proportional(16.0), ink);
                    p.text(Pos2::new(screen.left() + 6.0, screen.bottom() - 6.0), egui::Align2::LEFT_BOTTOM, format!("{:.12} {bit_tag}", slot_name.to_uppercase()), egui::FontId::proportional(10.0), dim);
                    p.rect_filled(Rect::from_min_size(Pos2::new(screen.left() + 6.0, screen.top() + 33.0), Vec2::new(164.0, 4.0)), 0.0, ink);
                    p.rect_filled(Rect::from_min_size(Pos2::new(screen.left() + 6.0, screen.top() + 40.0), Vec2::new(138.0, 4.0)), 0.0, ink);
                }
                1 => {
                    let hdr = match app.hw_status.as_ref().and_then(|s| s.temp_c) {
                        Some(tc) if tc > -40 && tc < 125 => format!("{fmt_full:<13} {tc:>2}C {vol_pct:>3}%"),
                        _ => format!("{fmt_full:<14} {vol_pct:>3}%"),
                    };
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, hdr, egui::FontId::proportional(10.0), dim);
                    for (row, bars) in [(22.0, 18), (35.0, 16)] {
                        for i in 0..bars {
                            p.rect_filled(Rect::from_min_size(Pos2::new(screen.left() + 18.0 + i as f32 * 8.0, screen.top() + row), Vec2::new(6.0, 7.0)), 0.0, ink);
                        }
                        p.rect_filled(Rect::from_min_size(Pos2::new(screen.left() + 206.0, screen.top() + row), Vec2::new(3.0, 7.0)), 0.0, ink);
                    }
                    p.text(Pos2::new(screen.center().x, screen.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, "-36   -18    -6    0DB", egui::FontId::proportional(9.5), dim);
                }
                2 => {
                    let hdr = match app.hw_status.as_ref().and_then(|s| s.temp_c) {
                        Some(tc) if tc > -40 && tc < 125 => format!("{fmt_full:<13} {tc:>2}C {vol_pct:>3}%"),
                        _ => format!("{fmt_full:<14} {vol_pct:>3}%"),
                    };
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, hdr, egui::FontId::proportional(10.0), dim);
                    let heights = [16, 22, 28, 24, 18, 26, 30, 20, 14, 22, 16, 12, 18, 10, 8, 6];
                    for (i, h) in heights.iter().enumerate() {
                        let bx = screen.left() + 10.0 + i as f32 * 15.6;
                        p.rect_filled(Rect::from_min_size(Pos2::new(bx, screen.bottom() - 4.0 - *h as f32), Vec2::new(10.5, *h as f32)), 0.0, ink);
                    }
                }
                3 => {
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, format!("{fmt_full:<14} F{}", app.dac_filter), egui::FontId::proportional(10.0), dim);
                    let pts: Vec<Pos2> = (0..=48)
                        .map(|s| {
                            let t = s as f32 / 48.0;
                            let f = 20.0f64 * (1000.0f64).powf(t as f64);
                            let db = total_response_db(&app.slots[app.active_slot].bands, app.slots[app.active_slot].preamp_db, app.peq_enabled, f);
                            let x = screen.left() + 6.0 + t * (screen.width() - 12.0);
                            let y = (screen.top() + 40.0 - db as f32 * 1.5).clamp(screen.top() + 18.0, screen.bottom() - 4.0);
                            Pos2::new(x, y)
                        })
                        .collect();
                    p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, ink)));
                }
                4 => {
                    let hdr = match app.hw_status.as_ref().and_then(|s| s.temp_c) {
                        Some(tc) if tc > -40 && tc < 125 => format!("{fmt_full:<13} {tc:>2}C {vol_pct:>3}%"),
                        _ => format!("{fmt_full:<14} {vol_pct:>3}%"),
                    };
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, hdr, egui::FontId::proportional(10.0), dim);
                    let pts: Vec<Pos2> = (0..=64)
                        .map(|i| {
                            let t = i as f32 / 64.0;
                            let w = (t * std::f32::consts::TAU * 2.5).sin() * 14.0
                                + (t * std::f32::consts::TAU * 5.0).sin() * 4.5;
                            Pos2::new(screen.left() + 6.0 + t * (screen.width() - 12.0), screen.top() + 40.0 - w)
                        })
                        .collect();
                    p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, ink)));
                }
                6 => {
                    if let Some(frame) = app.custom_art.frames.get(
                        if app.custom_art.preview_play && !app.custom_art.frames.is_empty() {
                            ((ui.input(|i| i.time) * app.custom_art.fps.max(1) as f64) as usize)
                                % app.custom_art.frames.len()
                        } else {
                            app.custom_art.active_frame.min(app.custom_art.frames.len().saturating_sub(1))
                        },
                    ) {
                        let pw = screen.width() / 128.0;
                        let ph = screen.height() / 32.0;
                        for y in 0..32 {
                            for x in 0..128 {
                                if crate::oled_art::get_px(frame, x, y) {
                                    p.rect_filled(
                                        Rect::from_min_size(
                                            Pos2::new(screen.left() + x as f32 * pw, screen.top() + y as f32 * ph),
                                            Vec2::new(pw.ceil(), ph.ceil()),
                                        ),
                                        0.0,
                                        ink,
                                    );
                                }
                            }
                        }
                    } else {
                        p.text(screen.center(), egui::Align2::CENTER_CENTER, "CUSTOM ART", egui::FontId::proportional(11.5), dim);
                    }
                }
                7 => {
                    let hdr = match app.hw_status.as_ref().and_then(|s| s.temp_c) {
                        Some(tc) if tc > -40 && tc < 125 => format!("{fmt_full:<13} {tc:>2}C {vol_pct:>3}%"),
                        _ => format!("{fmt_full:<14} {vol_pct:>3}%"),
                    };
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, hdr, egui::FontId::proportional(10.0), dim);
                    let dyn_on = app.comp_enabled || app.color_mode != 0 || app.deess_enabled;
                    let sp_on = app.xfeed_feed_pct > 0 || app.phase_flags != 0 || app.mono_maker_hz >= 40 || app.delay_l_x10 > 0 || app.delay_r_x10 > 0;
                    let active = [
                        app.usb_streaming,
                        !is_dsd && app.stereo_width_pct != 100,
                        !is_dsd && app.peq_enabled,
                        !is_dsd && sp_on,
                        !is_dsd && (app.slots[app.active_slot].soft_clip || dyn_on),
                        true,
                    ];
                    let labels = ["IN", "WD", "EQ", "CF", if dyn_on { "DY" } else { "SC" }, "DA"];
                    let bw = 37.0_f32;
                    let bh = 22.0_f32;
                    let y0 = screen.top() + 20.0;
                    for i in 0..6 {
                        let bx = screen.left() + 6.0 + i as f32 * 44.0;
                        let r = Rect::from_min_size(Pos2::new(bx, y0), Vec2::new(bw, bh));
                        if active[i] {
                            p.rect_filled(r, Rounding::same(2.0), ink);
                            p.text(r.center(), egui::Align2::CENTER_CENTER, labels[i], egui::FontId::proportional(10.5), Color32::from_rgb(0x05, 0x05, 0x05));
                        } else {
                            p.rect_stroke(r, Rounding::same(2.0), Stroke::new(1.0_f32, dim));
                            p.text(r.center(), egui::Align2::CENTER_CENTER, labels[i], egui::FontId::proportional(10.5), dim);
                        }
                        if i < 5 {
                            p.text(Pos2::new(bx + bw + 3.5, y0 + bh * 0.5), egui::Align2::CENTER_CENTER, ">", egui::FontId::proportional(9.5), dim);
                        }
                    }
                    let curve = if (app.vol_mode & 0x80) != 0 { "LOG" } else { "STD" };
                    p.text(Pos2::new(screen.left() + 6.0, screen.bottom() - 4.0), egui::Align2::LEFT_BOTTOM, format!("{:.6} F{} {}", slot_name.to_uppercase(), app.dac_filter, curve), egui::FontId::proportional(9.5), dim);
                }
                8 => {
                    let (ch, cm, cs) = crate::hid::local_hms();
                    let clock_hm = format!("{ch:02}:{cm:02}");
                    let clock_hms = format!("{ch:02}:{cm:02}:{cs:02}");
                    for wd in &app.custom_art.widgets {
                        if wd.wtype == 0 { continue; }
                        draw_oled_widget_item(&p, screen, wd, app, &clock_hm, &clock_hms, ink);
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                }
                _ => {
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 6.0), egui::Align2::LEFT_TOP, &rate_str, egui::FontId::proportional(18.0), ink);
                    p.text(Pos2::new(screen.center().x - 6.0, screen.top() + 7.0), egui::Align2::CENTER_TOP, mode_tag, egui::FontId::proportional(9.5), dim);
                    p.text(Pos2::new(screen.center().x - 6.0, screen.top() + 18.0), egui::Align2::CENTER_TOP, bit_tag, egui::FontId::proportional(9.5), dim);
                    p.text(Pos2::new(screen.right() - 6.0, screen.top() + 6.0), egui::Align2::RIGHT_TOP, format!("{vol_pct}%"), egui::FontId::proportional(18.0), ink);
                    p.line_segment(
                        [Pos2::new(screen.left() + 4.0, screen.top() + 38.0), Pos2::new(screen.right() - 4.0, screen.top() + 38.0)],
                        Stroke::new(1.0_f32, dim),
                    );
                    p.text(Pos2::new(screen.left() + 8.0, screen.bottom() - 6.0), egui::Align2::LEFT_BOTTOM, &fmt_full, egui::FontId::proportional(10.5), ink);
                }
            }

            if app.oled_mode != 8 {
                p.text(
                    Pos2::new(screen.right() - 4.0, screen.bottom() - 3.0),
                    egui::Align2::RIGHT_BOTTOM,
                    if app.oled_flip_180 { "180deg" } else { "0deg" },
                    egui::FontId::proportional(8.5),
                    dim,
                );
            }
        }

        let cap = if app.hid.is_connected() {
            "SSD1306 128x32 Preview"
        } else {
            "SSD1306 128x32 Preview (Demo Mode - Static)"
        };
        ui.label(egui::RichText::new(cap).small().color(crate::theme::dim()));
    });
}

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    section_heading(ui, "OLED display");
    let mut oled_changed = false;
    ui.horizontal_top(|ui| {
        draw_oled_preview(app, ui);
        ui.add_space(16.0);
        ui.vertical(|ui| {
            egui::Grid::new("oled_grid")
                .num_columns(2)
                .min_col_width(136.0)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Display Mode").color(crate::theme::dim()));
                    let mut m_idx = (app.oled_mode as usize).min(OLED_MODES.len() - 1);
                    egui::ComboBox::from_id_salt("oled_mode_combo")
                        .width(180.0)
                        .selected_text(OLED_MODES[m_idx])
                        .show_ui(ui, |ui| {
                            for (i, label) in OLED_MODES.iter().enumerate() {
                                if ui.selectable_value(&mut m_idx, i, *label).changed() {
                                    app.oled_mode = m_idx as u8;
                                    oled_changed = true;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(egui::RichText::new("Auto-Off Timeout").color(crate::theme::dim()));
                    let mut to_f = app.oled_timeout_sec as f32;
                    if crate::ui::controls::precision_slider(ui, &mut to_f, 0.0..=120.0, 15.0, 1.0, 132.0, 0.0, false, |v| format!("{v:.0} s")).changed() {
                        app.oled_timeout_sec = to_f.round().clamp(0.0, 120.0) as u8;
                        oled_changed = true;
                    }
                    ui.end_row();

                    ui.label(egui::RichText::new("Brightness").color(crate::theme::dim()));
                    let mut br_f = app.oled_brightness as f32;
                    if crate::ui::controls::precision_slider(ui, &mut br_f, 10.0..=255.0, 128.0, 1.0, 132.0, 0.0, false, |v| format!("{v:.0}")).changed() {
                        app.oled_brightness = br_f.round().clamp(10.0, 255.0) as u8;
                        oled_changed = true;
                    }
                    ui.end_row();

                    ui.label(egui::RichText::new("Scroll Speed").color(crate::theme::dim()));
                    const SPEED_LABELS: [&str; 5] = ["Static", "Very Slow", "Slow (Smooth)", "Normal", "Fast"];
                    let mut sp = (app.oled_marquee_speed as usize).min(4);
                    egui::ComboBox::from_id_salt("oled_scroll_speed")
                        .width(180.0)
                        .selected_text(SPEED_LABELS[sp])
                        .show_ui(ui, |ui| {
                            for (i, lbl) in SPEED_LABELS.iter().enumerate() {
                                if ui.selectable_value(&mut sp, i, *lbl).changed() {
                                    app.oled_marquee_speed = sp as u8;
                                    oled_changed = true;
                                }
                            }
                        });
                    ui.end_row();
                });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                oled_changed |= ui.checkbox(&mut app.oled_enabled, "Enabled").changed();
                oled_changed |= ui.checkbox(&mut app.oled_flip_180, "Flip 180").changed();
                if ui.checkbox(&mut app.oled_now_playing_en, "Now Playing").changed() {
                    app.last_sent_now_playing = String::from("\x01");
                }
            });
        });
    });

    if oled_changed {
        app.hid.set_oled_cfg(
            app.oled_enabled,
            app.oled_timeout_sec,
            app.oled_brightness,
            app.oled_flip_180,
            app.oled_mode,
            app.oled_marquee_speed,
        );
        app.flash_dirty = true;
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Custom Animated Art (128x32, max 15 frames)");
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Blank").clicked() {
            app.custom_art.frames = vec![[0u8; crate::oled_art::ART_FRAME_BYTES]];
            app.custom_art.active_frame = 0;
            app.custom_art.preview_play = false;
            app.custom_art.status = "Started blank canvas (1 frame)".to_string();
        }
        if ui.small_button("Demo: Wave").clicked() {
            app.custom_art.frames = crate::oled_art::demo_wave();
            app.custom_art.active_frame = 0;
            app.custom_art.status = "Loaded Wave (6 frames)".to_string();
        }
        if ui.small_button("Demo: Heart").clicked() {
            app.custom_art.frames = crate::oled_art::demo_heart();
            app.custom_art.active_frame = 0;
            app.custom_art.status = "Loaded Heart (4 frames)".to_string();
        }
        if ui.small_button("Demo: Bounce").clicked() {
            app.custom_art.frames = crate::oled_art::demo_bounce();
            app.custom_art.active_frame = 0;
            app.custom_art.status = format!("Loaded Bounce ({} frames)", app.custom_art.frames.len());
        }
        if ui.small_button("Import BMP/PBM").clicked() {
            if let Some(path) = crate::ui::controls::pick_open_file("Import 128x32 BMP/PBM", &[("Images (*.bmp;*.pbm)", "*.bmp;*.pbm"), ("All Files (*.*)", "*.*")]) {
                match std::fs::read(&path).and_then(|b| crate::oled_art::import_frame_bytes(&b, app.custom_art.invert_import).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))) {
                    Ok(frame) => {
                        if let Some(dst) = app.custom_art.frames.get_mut(app.custom_art.active_frame) {
                            *dst = frame;
                        } else {
                            app.custom_art.frames.push(frame);
                        }
                        app.custom_art.status = format!("Imported frame {}", app.custom_art.active_frame + 1);
                    }
                    Err(e) => {
                        app.custom_art.status = format!("Import failed: {e}");
                    }
                }
            }
        }
        ui.checkbox(&mut app.custom_art.invert_import, "Invert");
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("FPS").color(crate::theme::dim()));
        let mut fps_f = app.custom_art.fps as f32;
        if crate::ui::controls::precision_slider(ui, &mut fps_f, 1.0..=15.0, 6.0, 1.0, 88.0, 0.0, false, |v| format!("{v:.0}")).changed() {
            app.custom_art.fps = fps_f.round().clamp(1.0, 15.0) as u8;
        }
        ui.checkbox(&mut app.custom_art.preview_play, "Play Preview");
        ui.separator();
        ui.label(egui::RichText::new("Screensaver").color(crate::theme::dim()));
        let mut ss_f = app.custom_art.screensaver_sec as f32;
        if crate::ui::controls::precision_slider(ui, &mut ss_f, 0.0..=120.0, 0.0, 1.0, 96.0, 0.0, false, |v| {
            let s = v.round() as u8;
            if s == 0 { "Off".to_string() } else { format!("{s} s") }
        }).changed() {
            app.custom_art.screensaver_sec = ss_f.round().clamp(0.0, 120.0) as u8;
        }
        ui.separator();
        if ui.button("Upload Art to DAC").clicked() {
            match app.hid.upload_custom_art(&app.custom_art.frames, app.custom_art.fps, app.custom_art.screensaver_sec) {
                Ok(()) => {
                    if app.custom_art.screensaver_sec == 0 {
                        app.oled_mode = 6;
                        app.hid.set_oled_cfg(app.oled_enabled, app.oled_timeout_sec, app.oled_brightness, app.oled_flip_180, 6, app.oled_marquee_speed);
                        app.flash_dirty = true;
                        app.custom_art.status = format!("Uploaded {} frame(s) @ {} FPS (Custom Art mode, FW v57+)", app.custom_art.frames.len(), app.custom_art.fps);
                    } else {
                        app.custom_art.status = format!("Uploaded {} frame(s) @ {} FPS (Screensaver after {}s idle, FW v57+)", app.custom_art.frames.len(), app.custom_art.fps, app.custom_art.screensaver_sec);
                    }
                }
                Err(e) => app.custom_art.status = format!("Upload failed: {e}"),
            }
        }
        if ui.small_button("Clear on DAC").clicked() {
            app.hid.clear_custom_art();
            app.custom_art.status = "Cleared custom art on DAC".to_string();
        }
    });
    if !app.custom_art.status.is_empty() {
        ui.label(egui::RichText::new(&app.custom_art.status).color(crate::theme::dim()));
    }
    ui.add_space(6.0);
    // Timeline toolbar + draggable filmstrip
    let cnt = app.custom_art.frames.len();
    app.custom_art.active_frame = app.custom_art.active_frame.min(cnt.saturating_sub(1));
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("Timeline ({}/{})", app.custom_art.active_frame + 1, cnt)).strong().color(crate::theme::text()));
        if ui.small_button("<").on_hover_text("Move frame left").clicked() && app.custom_art.active_frame > 0 {
            let i = app.custom_art.active_frame;
            app.custom_art.frames.swap(i, i - 1);
            app.custom_art.active_frame = i - 1;
        }
        if ui.small_button(">").on_hover_text("Move frame right").clicked() && app.custom_art.active_frame + 1 < cnt {
            let i = app.custom_art.active_frame;
            app.custom_art.frames.swap(i, i + 1);
            app.custom_art.active_frame = i + 1;
        }
        if ui.small_button("+ Frame").clicked() && cnt < crate::oled_art::ART_MAX_FRAMES {
            let ins = (app.custom_art.active_frame + 1).min(cnt);
            app.custom_art.frames.insert(ins, [0u8; crate::oled_art::ART_FRAME_BYTES]);
            app.custom_art.active_frame = ins;
            app.custom_art.preview_play = false;
        }
        if ui.small_button("Duplicate").clicked() && cnt < crate::oled_art::ART_MAX_FRAMES && cnt > 0 {
            let cur = app.custom_art.frames[app.custom_art.active_frame];
            let ins = (app.custom_art.active_frame + 1).min(cnt);
            app.custom_art.frames.insert(ins, cur);
            app.custom_art.active_frame = ins;
            app.custom_art.preview_play = false;
        }
        if ui.small_button("Delete").clicked() && cnt > 1 {
            let idx = app.custom_art.active_frame;
            app.custom_art.frames.remove(idx);
            app.custom_art.active_frame = idx.min(app.custom_art.frames.len() - 1);
        }
        ui.separator();
        if ui.selectable_label(!app.custom_art.eraser, "Draw").clicked() {
            app.custom_art.eraser = false;
        }
        if ui.selectable_label(app.custom_art.eraser, "Erase").clicked() {
            app.custom_art.eraser = true;
        }
        ui.label(egui::RichText::new("Brush").color(crate::theme::dim()));
        let mut br_sz = app.custom_art.brush_px.clamp(1, 8) as f32;
        if crate::ui::controls::precision_slider(ui, &mut br_sz, 1.0..=8.0, 1.0, 1.0, 76.0, 0.0, false, |v| format!("{v:.0} px")).changed() {
            app.custom_art.brush_px = br_sz.round().clamp(1.0, 8.0) as usize;
        }
        if ui.small_button("Clear Frame").clicked() {
            if let Some(f) = app.custom_art.frames.get_mut(app.custom_art.active_frame) {
                *f = [0u8; crate::oled_art::ART_FRAME_BYTES];
            }
        }
        if ui.small_button("Invert").clicked() {
            if let Some(f) = app.custom_art.frames.get_mut(app.custom_art.active_frame) {
                for b in f.iter_mut() {
                    *b = !*b;
                }
            }
        }
    });
    ui.add_space(4.0);
    // Horizontal draggable thumbnail filmstrip
    let mut swap_req: Option<(usize, usize)> = None;
    egui::ScrollArea::horizontal().id_salt("oled_art_timeline").auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            let tw = 64.0_f32;
            let th = 16.0_f32;
            for i in 0..app.custom_art.frames.len() {
                let is_sel = i == app.custom_art.active_frame;
                let border = if is_sel { crate::theme::accent() } else { crate::theme::hairline() };
                let (card_rect, resp) = ui.allocate_exact_size(Vec2::new(tw + 6.0, th + 18.0), Sense::click_and_drag());
                let p = ui.painter_at(card_rect);
                p.rect_filled(card_rect, Rounding::same(3.0), crate::theme::surface());
                let thumb = Rect::from_min_size(Pos2::new(card_rect.left() + 3.0, card_rect.top() + 3.0), Vec2::new(tw, th));
                p.rect_filled(thumb, Rounding::same(1.0), Color32::from_rgb(0x05, 0x05, 0x05));
                let frame = &app.custom_art.frames[i];
                let pw = tw / 128.0;
                let ph = th / 32.0;
                for y in (0..32).step_by(2) {
                    for x in (0..128).step_by(2) {
                        if crate::oled_art::get_px(frame, x, y) {
                            p.rect_filled(
                                Rect::from_min_size(Pos2::new(thumb.left() + x as f32 * pw, thumb.top() + y as f32 * ph), Vec2::new(pw * 2.0, ph * 2.0)),
                                0.0,
                                Color32::from_rgb(0xED, 0xED, 0xED),
                            );
                        }
                    }
                }
                p.text(
                    Pos2::new(card_rect.center().x, card_rect.bottom() - 2.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("#{}", i + 1),
                    egui::FontId::proportional(9.5),
                    if is_sel { crate::theme::accent() } else { crate::theme::dim() },
                );
                p.rect_stroke(card_rect, Rounding::same(3.0), Stroke::new(if is_sel { 1.6_f32 } else { 1.0_f32 }, border));
                if resp.clicked() {
                    app.custom_art.active_frame = i;
                    app.custom_art.preview_play = false;
                }
                if resp.drag_started() {
                    app.custom_art.drag_frame = Some(i);
                    app.custom_art.active_frame = i;
                    app.custom_art.preview_play = false;
                }
                if let Some(from) = app.custom_art.drag_frame {
                    if resp.hovered() && from != i {
                        swap_req = Some((from, i));
                    }
                }
            }
        });
    });
    if let Some((from, to)) = swap_req {
        let moved = app.custom_art.frames.remove(from);
        app.custom_art.frames.insert(to, moved);
        app.custom_art.active_frame = to;
        app.custom_art.drag_frame = Some(to);
    }
    if ui.input(|i| !i.pointer.primary_down()) {
        app.custom_art.drag_frame = None;
    }
    ui.add_space(4.0);
    if !app.custom_art.frames.is_empty() {
        let idx = app.custom_art.active_frame.min(app.custom_art.frames.len() - 1);
        app.custom_art.active_frame = idx;
        let cell = 4.0_f32;
        let desired = Vec2::new(128.0 * cell, 32.0 * cell);
        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, Rounding::same(2.0), Color32::from_rgb(0x05, 0x05, 0x05));
        if resp.hovered() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let draw_on = if ui.input(|i| i.pointer.secondary_down()) {
                    Some(false)
                } else if ui.input(|i| i.pointer.primary_down()) {
                    Some(!app.custom_art.eraser)
                } else {
                    None
                };
                if let Some(on) = draw_on {
                    app.custom_art.preview_play = false;
                    let gx = ((pos.x - rect.left()) / cell).floor() as i32;
                    let gy = ((pos.y - rect.top()) / cell).floor() as i32;
                    let r = (app.custom_art.brush_px.saturating_sub(1)) as i32;
                    for dy in 0..=r {
                        for dx in 0..=r {
                            let px = gx + dx;
                            let py = gy + dy;
                            if (0..128).contains(&px) && (0..32).contains(&py) {
                                crate::oled_art::set_px(&mut app.custom_art.frames[idx], px as usize, py as usize, on);
                            }
                        }
                    }
                }
            }
        }
        let frame = &app.custom_art.frames[idx];
        let grid_col = Color32::from_rgb(0x18, 0x1A, 0x1F);
        for y in 0..32 {
            for x in 0..128 {
                let r = Rect::from_min_size(
                    Pos2::new(rect.left() + x as f32 * cell, rect.top() + y as f32 * cell),
                    Vec2::new(cell - 0.5, cell - 0.5),
                );
                if crate::oled_art::get_px(frame, x, y) {
                    p.rect_filled(r, 0.0, Color32::from_rgb(0xED, 0xED, 0xED));
                } else if (x % 8 == 0) || (y % 8 == 0) {
                    p.rect_filled(r, 0.0, grid_col);
                }
            }
        }
        p.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, crate::theme::hairline()));
    }
    if !app.custom_art.status.is_empty() {
        ui.label(egui::RichText::new(&app.custom_art.status).color(crate::theme::dim()));
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Customizable Widgets & Clock Sync (FW v59+)");
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Preset: Clock + Rate").clicked() {
            app.custom_art.widgets = crate::oled_art::widgets_clock_rate();
            app.custom_art.active_widget = 0;
        }
        if ui.small_button("Preset: Mini Studio").clicked() {
            app.custom_art.widgets = crate::oled_art::widgets_mini_studio();
            app.custom_art.active_widget = 0;
        }
        if ui.small_button("Preset: Full Telemetry").clicked() {
            app.custom_art.widgets = crate::oled_art::widgets_full_telemetry();
            app.custom_art.active_widget = 0;
        }
        if ui.small_button("+ Widget").clicked() && app.custom_art.widgets.len() < 8 {
            app.custom_art.widgets.push(crate::oled_art::WidgetItem { wtype: 1, x: 4, y: 0, flags: 0 });
            app.custom_art.active_widget = app.custom_art.widgets.len() - 1;
        }
        if ui.small_button("Delete").clicked() && !app.custom_art.widgets.is_empty() {
            let idx = app.custom_art.active_widget.min(app.custom_art.widgets.len() - 1);
            app.custom_art.widgets.remove(idx);
            app.custom_art.active_widget = idx.min(app.custom_art.widgets.len().saturating_sub(1));
        }
        if ui.small_button("Sync Time Now").clicked() {
            app.hid.set_time_now();
            app.custom_art.widget_status = "Synced PC local time to DAC".to_string();
        }
        if ui.button("Upload Widgets to DAC").clicked() {
            let packed: Vec<(u8, u8, u8, u8)> = app.custom_art.widgets.iter().map(|w| (w.wtype, w.x, w.y, w.flags)).collect();
            app.hid.set_widgets(&packed);
            app.hid.set_time_now();
            std::thread::sleep(std::time::Duration::from_millis(20));
            app.oled_mode = 8;
            app.hid.set_oled_cfg(app.oled_enabled, app.oled_timeout_sec, app.oled_brightness, app.oled_flip_180, 8, app.oled_marquee_speed);
            app.flash_dirty = true;
            app.custom_art.widget_status = format!("Uploaded {} widget(s) + synced time (FW v59+)", packed.len());
        }
    });
    if !app.custom_art.widget_status.is_empty() {
        ui.label(egui::RichText::new(&app.custom_art.widget_status).color(crate::theme::dim()));
    }
    ui.add_space(4.0);
    // Fine grid snap selector
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Snap").color(crate::theme::dim()));
        for (s, lbl) in [(1u8, "Free (1px)"), (2, "2px"), (4, "4px"), (8, "8px")] {
            if ui.selectable_label(app.custom_art.widget_snap == s, lbl).clicked() {
                app.custom_art.widget_snap = s;
            }
        }
    });
    ui.add_space(4.0);
    // Drag-and-drop full-pixel 128x32 widget layout canvas
    let wc = Vec2::new(512.0, 128.0);
    let (wrect, wresp) = ui.allocate_exact_size(wc, Sense::click_and_drag());
    let wp = ui.painter_at(wrect);
    wp.rect_filled(wrect, Rounding::same(2.0), Color32::from_rgb(0x05, 0x05, 0x05));
    let snap = app.custom_art.widget_snap.max(1) as f32;
    let gstep = if snap >= 4.0 { snap } else { 8.0 };
    let grid_c = Color32::from_rgb(0x16, 0x19, 0x20);
    let mut gx = gstep;
    while gx < 128.0 {
        let xx = wrect.left() + (gx / 128.0) * wc.x;
        wp.line_segment([Pos2::new(xx, wrect.top()), Pos2::new(xx, wrect.bottom())], Stroke::new(1.0_f32, grid_c));
        gx += gstep;
    }
    let mut gy = gstep;
    while gy < 32.0 {
        let yy = wrect.top() + (gy / 32.0) * wc.y;
        wp.line_segment([Pos2::new(wrect.left(), yy), Pos2::new(wrect.right(), yy)], Stroke::new(1.0_f32, grid_c));
        gy += gstep;
    }
    let act_idx = app.custom_art.active_widget.min(app.custom_art.widgets.len().saturating_sub(1));
    app.custom_art.active_widget = act_idx;
    if (wresp.clicked() || wresp.dragged()) && !app.custom_art.widgets.is_empty() {
        if let Some(pos) = wresp.interact_pointer_pos() {
            if wresp.clicked() || wresp.drag_started() {
                let mut best = act_idx;
                let mut best_d = f32::MAX;
                for (i, wd) in app.custom_art.widgets.iter().enumerate() {
                    let wx = wrect.left() + (wd.x as f32 / 128.0) * wc.x;
                    let wy = wrect.top() + (wd.y as f32 / 32.0) * wc.y + 8.0;
                    let d = (pos.x - wx).abs() + (pos.y - wy).abs() * 1.4;
                    if d < best_d {
                        best_d = d;
                        best = i;
                    }
                }
                app.custom_art.active_widget = best;
            }
            if wresp.dragged() {
                let sel = app.custom_art.active_widget;
                if let Some(wd) = app.custom_art.widgets.get_mut(sel) {
                    let raw_x = ((pos.x - wrect.left()) / wc.x) * 128.0;
                    let raw_y = ((pos.y - wrect.top()) / wc.y) * 32.0;
                    let (ww, wh) = crate::oled_art::widget_size_px(wd.wtype, wd.flags);
                    let max_x = (128u8.saturating_sub(ww)) as f32;
                    let max_y = (32u8.saturating_sub(wh)) as f32;
                    wd.x = ((raw_x / snap).round() * snap).clamp(0.0, max_x) as u8;
                    wd.y = ((raw_y / snap).round() * snap).clamp(0.0, max_y) as u8;
                }
            }
        }
    }
    let (ch, cm, cs) = crate::hid::local_hms();
    let clock_hm = format!("{ch:02}:{cm:02}");
    let clock_hms = format!("{ch:02}:{cm:02}:{cs:02}");
    let mut boxes: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(app.custom_art.widgets.len());
    for (i, wd) in app.custom_art.widgets.iter().enumerate() {
        let is_sel = i == app.custom_art.active_widget;
        let col = if is_sel { crate::theme::accent() } else { Color32::from_rgb(0xED, 0xED, 0xED) };
        boxes.push(draw_oled_widget_item(&wp, wrect, wd, app, &clock_hm, &clock_hms, col));
    }
    let sx = wrect.width() / 128.0;
    let sy = wrect.height() / 32.0;
    let mut any_overlap = false;
    for (i, &(x, y, w, h)) in boxes.iter().enumerate() {
        let overlap = boxes.iter().enumerate().any(|(j, &(ox, oy, ow, oh))| {
            i != j
                && app.custom_art.widgets[i].wtype != 0
                && app.custom_art.widgets[j].wtype != 0
                && x < ox + ow
                && x + w > ox
                && y < oy + oh
                && y + h > oy
        });
        any_overlap |= overlap;
        let is_sel = i == app.custom_art.active_widget;
        let br = Rect::from_min_size(
            Pos2::new(wrect.left() + x * sx, wrect.top() + y * sy),
            Vec2::new(w * sx, h * sy),
        );
        let stroke_col = if overlap {
            Color32::from_rgb(0xFF, 0x55, 0x55)
        } else if is_sel {
            crate::theme::accent()
        } else {
            Color32::from_rgb(0x38, 0x3D, 0x48)
        };
        wp.rect_stroke(br, Rounding::same(1.0), Stroke::new(if is_sel || overlap { 1.5_f32 } else { 0.8_f32 }, stroke_col));
    }
    wp.rect_stroke(wrect, Rounding::same(2.0), Stroke::new(1.0_f32, crate::theme::hairline()));
    if any_overlap {
        ui.label(egui::RichText::new("Warning: widgets overlap on the 128x32 OLED (red outline)").small().color(Color32::from_rgb(0xFF, 0x6B, 0x6B)));
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    if let Some(wd) = app.custom_art.widgets.get_mut(app.custom_art.active_widget) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("Widget #{}", app.custom_art.active_widget + 1)).strong().color(crate::theme::text()));
            let mut wt = (wd.wtype as usize).min(crate::oled_art::WIDGET_TYPES.len() - 1);
            egui::ComboBox::from_id_salt("wd_type_cb").width(120.0).selected_text(crate::oled_art::WIDGET_TYPES[wt]).show_ui(ui, |ui| {
                for (i, nm) in crate::oled_art::WIDGET_TYPES.iter().enumerate() {
                    if ui.selectable_value(&mut wt, i, *nm).changed() {
                        wd.wtype = wt as u8;
                        crate::oled_art::clamp_widget(wd);
                    }
                }
            });
            let mut big = (wd.flags & 1) != 0;
            if ui.checkbox(&mut big, "2x Size").changed() {
                wd.flags = if big { wd.flags | 1 } else { wd.flags & !1 };
                crate::oled_art::clamp_widget(wd);
            }
            if wd.wtype == 1 {
                let mut sec = (wd.flags & 2) != 0;
                if ui.checkbox(&mut sec, "Seconds").changed() {
                    wd.flags = if sec { wd.flags | 2 } else { wd.flags & !2 };
                    crate::oled_art::clamp_widget(wd);
                }
            }
            ui.label(egui::RichText::new(format!("X:{} px  Y:{} px  (Drag on canvas)", wd.x, wd.y)).color(crate::theme::dim()));
        });
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Appearance");
    let mut theme_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Theme").color(crate::theme::dim()));
        let mut tm = (app.prefs.theme_mode as usize).min(crate::theme::THEME_MODES.len() - 1);
        egui::ComboBox::from_id_salt("ui_theme_mode")
            .width(120.0)
            .selected_text(crate::theme::THEME_MODES[tm])
            .show_ui(ui, |ui| {
                for (i, lbl) in crate::theme::THEME_MODES.iter().enumerate() {
                    if ui.selectable_value(&mut tm, i, *lbl).changed() {
                        app.prefs.theme_mode = tm as u8;
                        app.prefs.custom_bg = None;
                        app.prefs.custom_surface = None;
                        app.prefs.custom_text = None;
                        theme_changed = true;
                    }
                }
            });

        ui.label(egui::RichText::new("Accent").color(crate::theme::dim()));
        for (i, name) in crate::theme::ACCENT_NAMES.iter().enumerate() {
            let sel = app.prefs.custom_accent.is_none() && app.prefs.theme_accent as usize == i;
            let col = if sel { crate::theme::accent_on_fill() } else { crate::theme::text() };
            if ui
                .selectable_label(sel, egui::RichText::new(*name).color(col))
                .clicked()
            {
                app.prefs.theme_accent = i as u8;
                app.prefs.custom_accent = None;
                theme_changed = true;
            }
        }
        theme_changed |= ui.checkbox(&mut app.prefs.high_contrast, "High Contrast").changed();
    });
    ui.add_space(4.0);
    let swatch_stroke = Stroke::new(1.0_f32, crate::theme::blend(crate::theme::bg(), crate::theme::text(), 0.65));
    let swatch = |ui: &mut egui::Ui, lbl: &str, rgb: &mut [u8; 3]| -> bool {
        ui.label(egui::RichText::new(lbl).color(crate::theme::dim()));
        let mut ch = false;
        egui::Frame::none()
            .stroke(swatch_stroke)
            .rounding(Rounding::same(2.0))
            .inner_margin(egui::Margin::same(1.0))
            .show(ui, |ui| {
                ch = ui.color_edit_button_srgb(rgb).changed();
            });
        ch
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Custom").color(crate::theme::dim()));
        let mut c_bg = app.prefs.custom_bg.unwrap_or_else(|| { let c = crate::theme::bg(); [c.r(), c.g(), c.b()] });
        if swatch(ui, "BG", &mut c_bg) {
            app.prefs.custom_bg = Some(c_bg);
            theme_changed = true;
        }
        let mut c_sf = app.prefs.custom_surface.unwrap_or_else(|| { let c = crate::theme::surface(); [c.r(), c.g(), c.b()] });
        if swatch(ui, "Surface", &mut c_sf) {
            app.prefs.custom_surface = Some(c_sf);
            theme_changed = true;
        }
        let mut c_tx = app.prefs.custom_text.unwrap_or_else(|| { let c = crate::theme::text(); [c.r(), c.g(), c.b()] });
        if swatch(ui, "Text", &mut c_tx) {
            app.prefs.custom_text = Some(c_tx);
            theme_changed = true;
        }
        let mut c_ac = app.prefs.custom_accent.unwrap_or_else(|| { let c = crate::theme::accent(); [c.r(), c.g(), c.b()] });
        if swatch(ui, "Accent", &mut c_ac) {
            app.prefs.custom_accent = Some(c_ac);
            theme_changed = true;
        }
        if ui.small_button("Reset Theme").clicked() {
            app.prefs.theme_mode = 0;
            app.prefs.theme_accent = 0;
            app.prefs.high_contrast = false;
            app.prefs.custom_bg = None;
            app.prefs.custom_surface = None;
            app.prefs.custom_text = None;
            app.prefs.custom_accent = None;
            theme_changed = true;
        }
    });
    if theme_changed {
        app.prefs.save();
        crate::theme::apply_theme_cfg(
            ui.ctx(),
            app.prefs.theme_mode,
            app.prefs.theme_accent,
            app.prefs.high_contrast,
            app.prefs.custom_bg,
            app.prefs.custom_surface,
            app.prefs.custom_text,
            app.prefs.custom_accent,
        );
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Hardware buttons (8 gestures)");

    let mut map_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Presets").color(crate::theme::dim()));
        for (name, map) in BTN_PRESETS {
            let active = app.btn_map == map;
            let btn = egui::Button::new(
                egui::RichText::new(name).color(if active { crate::theme::accent_on_surface() } else { crate::theme::text_on_surface() }),
            )
            .stroke(Stroke::new(1.0_f32, if active { crate::theme::accent() } else { crate::theme::hairline() }));
            if ui.add(btn).clicked() {
                app.btn_map = map;
                map_changed = true;
            }
        }
    });
    ui.add_space(8.0);

    let labels = [
        "Right Single (Vol+)",
        "Right Double",
        "Right Long",
        "Left Single (Vol-)",
        "Left Double",
        "Left Long",
        "Both Short",
        "Both Long",
    ];
    egui::Grid::new("btn_grid")
        .num_columns(2)
        .min_col_width(164.0)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            for (i, lbl) in labels.iter().enumerate() {
                ui.label(egui::RichText::new(*lbl).color(crate::theme::dim()));
                let mut act = (app.btn_map[i] as usize).min(BTN_ACTIONS.len() - 1);
                egui::ComboBox::from_id_salt(("btn_act", i))
                    .width(180.0)
                    .selected_text(BTN_ACTIONS[act])
                    .show_ui(ui, |ui| {
                        for (ai, name) in BTN_ACTIONS.iter().enumerate() {
                            if ui.selectable_value(&mut act, ai, *name).changed() {
                                app.btn_map[i] = act as u8;
                                map_changed = true;
                            }
                        }
                    });
                ui.end_row();
            }
        });
    if map_changed {
        app.hid.set_button_map(app.btn_map);
        app.flash_dirty = true;
    }

    ui.add_space(16.0);
    if ui.button("Factory Reset Defaults").clicked() {
        app.slots = default_slots();
        app.active_slot = 0;
        app.dac_filter = 1;
        app.dpll_bw = 5;
        app.anti_standby = true;
        app.vol_mode = 0;
        app.btn_map = [1, 4, 6, 2, 5, 3, 9, 10];
        app.hid.factory_reset();
        app.flash_dirty = true;
    }
}
