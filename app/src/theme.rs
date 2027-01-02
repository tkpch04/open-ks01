// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use eframe::egui::{self, Color32, Margin, Rounding, Shadow, Stroke, Vec2};
use std::sync::atomic::{AtomicU32, Ordering};

pub const THEME_MODES: [&str; 4] = ["OLED Black", "Charcoal", "Slate", "Paper Light"];
pub const ACCENT_NAMES: [&str; 6] = ["Amber", "Cyan", "Emerald", "Coral", "Violet", "Silver"];
pub const ACCENT_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xFF, 0xB0, 0x00),
    Color32::from_rgb(0x38, 0xBD, 0xF8),
    Color32::from_rgb(0x34, 0xD3, 0x99),
    Color32::from_rgb(0xF8, 0x71, 0x71),
    Color32::from_rgb(0xA7, 0x8B, 0xFA),
    Color32::from_rgb(0xD4, 0xD4, 0xD8),
];

const BASE_OK: Color32 = Color32::from_rgb(0x4D, 0xB8, 0x7A);
const BASE_WARN: Color32 = Color32::from_rgb(0xD4, 0x7A, 0xA6);
const BASE_DANGER: Color32 = Color32::from_rgb(0xE0, 0x48, 0x48);

const MIN_CONTRAST: f32 = 4.5;

const fn pack(c: Color32) -> u32 {
    let [r, g, b, a] = c.to_array();
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)
}

#[inline]
fn unpack(v: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8)
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub hairline: Color32,
    pub text: Color32,
    pub text_on_surface: Color32,
    pub text_on_hover: Color32,
    pub text_on_active: Color32,
    pub dim: Color32,
    pub dim_on_surface: Color32,
    pub accent: Color32,
    pub accent_fill: Color32,
    pub accent_text: Color32,
    pub accent_on_surface: Color32,
    pub accent_on_fill: Color32,
    pub accent_on_fill_surface: Color32,
    pub accent_on_active: Color32,
    pub ok: Color32,
    pub ok_on_surface: Color32,
    pub warn: Color32,
    pub warn_on_surface: Color32,
    pub danger: Color32,
    pub danger_on_surface: Color32,
    pub light: bool,
}

static P_BG: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x00, 0x00, 0x00)));
static P_SURFACE: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x14, 0x14, 0x14)));
static P_HOVER: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x1E, 0x1E, 0x1E)));
static P_ACTIVE: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x26, 0x26, 0x26)));
static P_LINE: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x2A, 0x2A, 0x2A)));
static P_TEXT: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xED, 0xED, 0xED)));
static P_TEXT_SURF: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xED, 0xED, 0xED)));
static P_DIM: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x8E, 0x8E, 0x8E)));
static P_DIM_SURF: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x8E, 0x8E, 0x8E)));
static P_ACCENT: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xFF, 0xB0, 0x00)));
static P_ACCENT_FILL: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0x33, 0x23, 0x00)));
static P_ACCENT_TXT: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xFF, 0xB0, 0x00)));
static P_ACCENT_SURF: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xFF, 0xB0, 0x00)));
static P_ACCENT_ON_FILL: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xFF, 0xB0, 0x00)));
static P_ACCENT_ON_FILL_SURF: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xFF, 0xB0, 0x00)));
static P_OK: AtomicU32 = AtomicU32::new(pack(BASE_OK));
static P_OK_SURF: AtomicU32 = AtomicU32::new(pack(BASE_OK));
static P_WARN: AtomicU32 = AtomicU32::new(pack(BASE_WARN));
static P_WARN_SURF: AtomicU32 = AtomicU32::new(pack(BASE_WARN));
static P_DANGER: AtomicU32 = AtomicU32::new(pack(BASE_DANGER));
static P_DANGER_SURF: AtomicU32 = AtomicU32::new(pack(BASE_DANGER));

#[inline] pub fn bg() -> Color32 { unpack(P_BG.load(Ordering::Relaxed)) }
#[inline] pub fn surface() -> Color32 { unpack(P_SURFACE.load(Ordering::Relaxed)) }
#[inline] pub fn surface_hover() -> Color32 { unpack(P_HOVER.load(Ordering::Relaxed)) }
#[inline] pub fn surface_active() -> Color32 { unpack(P_ACTIVE.load(Ordering::Relaxed)) }
#[inline] pub fn hairline() -> Color32 { unpack(P_LINE.load(Ordering::Relaxed)) }
#[inline] pub fn text() -> Color32 { unpack(P_TEXT.load(Ordering::Relaxed)) }
#[inline] pub fn text_on_surface() -> Color32 { unpack(P_TEXT_SURF.load(Ordering::Relaxed)) }
#[inline] pub fn dim() -> Color32 { unpack(P_DIM.load(Ordering::Relaxed)) }
#[inline] pub fn dim_on_surface() -> Color32 { unpack(P_DIM_SURF.load(Ordering::Relaxed)) }
#[inline] pub fn accent() -> Color32 { unpack(P_ACCENT.load(Ordering::Relaxed)) }
#[inline] pub fn accent_fill() -> Color32 { unpack(P_ACCENT_FILL.load(Ordering::Relaxed)) }
#[inline] pub fn accent_text() -> Color32 { unpack(P_ACCENT_TXT.load(Ordering::Relaxed)) }
#[inline] pub fn accent_on_surface() -> Color32 { unpack(P_ACCENT_SURF.load(Ordering::Relaxed)) }
#[inline] pub fn accent_on_fill() -> Color32 { unpack(P_ACCENT_ON_FILL.load(Ordering::Relaxed)) }
#[inline] pub fn accent_on_fill_surface() -> Color32 { unpack(P_ACCENT_ON_FILL_SURF.load(Ordering::Relaxed)) }
#[inline] pub fn ok_col() -> Color32 { unpack(P_OK.load(Ordering::Relaxed)) }
#[inline] pub fn ok_on_surface() -> Color32 { unpack(P_OK_SURF.load(Ordering::Relaxed)) }
#[inline] pub fn warn_col() -> Color32 { unpack(P_WARN.load(Ordering::Relaxed)) }
#[inline] pub fn warn_on_surface() -> Color32 { unpack(P_WARN_SURF.load(Ordering::Relaxed)) }
#[inline] pub fn danger_col() -> Color32 { unpack(P_DANGER.load(Ordering::Relaxed)) }
#[inline] pub fn danger_on_surface() -> Color32 { unpack(P_DANGER_SURF.load(Ordering::Relaxed)) }

pub fn is_light_color(c: Color32) -> bool {
    relative_luminance(c) >= 0.35
}

fn srgb_to_linear(u: u8) -> f32 {
    let s = u as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(c: Color32) -> f32 {
    0.2126 * srgb_to_linear(c.r()) + 0.7152 * srgb_to_linear(c.g()) + 0.0722 * srgb_to_linear(c.b())
}

pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Source-over composite of a translucent foreground onto an opaque background.
pub fn composite(fg: Color32, bg: Color32) -> Color32 {
    let a = fg.a() as f32 / 255.0;
    let inv = 1.0 - a;
    let ch = |f: u8, b: u8| (f as f32 * a + b as f32 * inv).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(ch(fg.r(), bg.r()), ch(fg.g(), bg.g()), ch(fg.b(), bg.b()))
}

fn shift(c: Color32, delta: i16) -> Color32 {
    let ch = |v: u8| (v as i16 + delta).clamp(0, 255) as u8;
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| ((x as f32) * (1.0 - t) + (y as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Ensure fg reaches at least 4.5:1 WCAG contrast against bg by blending fg
/// toward black or white (whichever contrasts more with bg).
pub fn readable(fg: Color32, bg: Color32) -> Color32 {
    let fg_rgb = Color32::from_rgb(fg.r(), fg.g(), fg.b());
    let bg_rgb = Color32::from_rgb(bg.r(), bg.g(), bg.b());
    if contrast_ratio(fg_rgb, bg_rgb) >= MIN_CONTRAST {
        return fg_rgb;
    }
    let target = if contrast_ratio(Color32::BLACK, bg_rgb) >= contrast_ratio(Color32::WHITE, bg_rgb) {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    for step in 1..=100 {
        let cand = blend(fg_rgb, target, step as f32 / 100.0);
        if contrast_ratio(cand, bg_rgb) >= MIN_CONTRAST {
            return cand;
        }
    }
    target
}

pub fn compute_palette(
    mode: u8,
    accent_idx: u8,
    high_contrast: bool,
    custom_bg: Option<[u8; 3]>,
    custom_surface: Option<[u8; 3]>,
    custom_text: Option<[u8; 3]>,
    custom_accent: Option<[u8; 3]>,
) -> Palette {
    let (mut c_bg, mut c_surf, mut c_text, preset_dim, preset_line) = match mode {
        1 => (
            Color32::from_rgb(0x10, 0x12, 0x16),
            Color32::from_rgb(0x1A, 0x1D, 0x24),
            Color32::from_rgb(0xEE, 0xF0, 0xF4),
            None,
            None,
        ),
        2 => (
            Color32::from_rgb(0x1A, 0x1D, 0x24),
            Color32::from_rgb(0x24, 0x28, 0x32),
            Color32::from_rgb(0xF2, 0xF4, 0xF8),
            None,
            None,
        ),
        3 => (
            Color32::from_rgb(0xEC, 0xEB, 0xE7),
            Color32::from_rgb(0xFA, 0xFA, 0xF8),
            Color32::from_rgb(0x1A, 0x1A, 0x1A),
            Some(Color32::from_rgb(0x5F, 0x5E, 0x5A)),
            Some(Color32::from_rgb(0xD5, 0xD3, 0xCD)),
        ),
        _ => (
            Color32::from_rgb(0x00, 0x00, 0x00),
            Color32::from_rgb(0x14, 0x14, 0x14),
            Color32::from_rgb(0xED, 0xED, 0xED),
            Some(Color32::from_rgb(0x8E, 0x8E, 0x8E)),
            Some(Color32::from_rgb(0x2A, 0x2A, 0x2A)),
        ),
    };

    if let Some([r, g, b]) = custom_bg {
        c_bg = Color32::from_rgb(r, g, b);
    }
    if let Some([r, g, b]) = custom_surface {
        c_surf = Color32::from_rgb(r, g, b);
    } else if custom_bg.is_some() {
        c_surf = if is_light_color(c_bg) { shift(c_bg, 14) } else { shift(c_bg, 18) };
    }
    let light = is_light_color(c_bg);
    if let Some([r, g, b]) = custom_text {
        c_text = Color32::from_rgb(r, g, b);
    } else if custom_bg.is_some() {
        c_text = if light {
            Color32::from_rgb(0x1A, 0x1A, 0x1A)
        } else {
            Color32::from_rgb(0xED, 0xED, 0xED)
        };
    }

    let custom_any = custom_bg.is_some() || custom_surface.is_some() || custom_text.is_some();
    let c_dim = if !custom_any && !high_contrast {
        preset_dim.unwrap_or_else(|| blend(c_bg, c_text, 0.58))
    } else {
        blend(c_bg, c_text, if high_contrast { 0.78 } else { 0.62 })
    };
    let c_line = if !custom_any && !high_contrast {
        preset_line.unwrap_or_else(|| blend(c_surf, c_text, 0.22))
    } else if light {
        blend(c_surf, c_text, if high_contrast { 0.58 } else { 0.26 })
    } else {
        blend(c_surf, c_text, if high_contrast { 0.52 } else { 0.22 })
    };

    let c_hover = if is_light_color(c_surf) { shift(c_surf, -14) } else { shift(c_surf, 14) };
    let c_active = if is_light_color(c_surf) { shift(c_surf, -24) } else { shift(c_surf, 24) };

    let c_acc = match custom_accent {
        Some([r, g, b]) => Color32::from_rgb(r, g, b),
        None => ACCENT_COLORS[(accent_idx as usize).min(ACCENT_COLORS.len() - 1)],
    };
    let c_acc_fill = Color32::from_rgba_unmultiplied(c_acc.r(), c_acc.g(), c_acc.b(), if light { 38 } else { 38 });
    let fill_on_bg = composite(c_acc_fill, c_bg);
    let fill_on_surf = composite(c_acc_fill, c_surf);

    let ok_base = if light { Color32::from_rgb(0x1B, 0x7A, 0x43) } else { BASE_OK };
    let warn_base = if light { Color32::from_rgb(0x9A, 0x3B, 0x6E) } else { BASE_WARN };
    let danger_base = if light { Color32::from_rgb(0xB9, 0x1C, 0x1C) } else { BASE_DANGER };

    Palette {
        bg: c_bg,
        surface: c_surf,
        surface_hover: c_hover,
        surface_active: c_active,
        hairline: c_line,
        text: readable(c_text, c_bg),
        text_on_surface: readable(c_text, c_surf),
        text_on_hover: readable(c_text, c_hover),
        text_on_active: readable(c_text, c_active),
        dim: readable(c_dim, c_bg),
        dim_on_surface: readable(c_dim, c_surf),
        accent: c_acc,
        accent_fill: c_acc_fill,
        accent_text: readable(c_acc, c_bg),
        accent_on_surface: readable(c_acc, c_surf),
        accent_on_fill: readable(c_acc, fill_on_bg),
        accent_on_fill_surface: readable(c_acc, fill_on_surf),
        accent_on_active: readable(c_acc, c_active),
        ok: readable(ok_base, c_bg),
        ok_on_surface: readable(ok_base, c_surf),
        warn: readable(warn_base, c_bg),
        warn_on_surface: readable(warn_base, c_surf),
        danger: readable(danger_base, c_bg),
        danger_on_surface: readable(danger_base, c_surf),
        light,
    }
}

pub fn apply_theme_cfg(
    ctx: &egui::Context,
    mode: u8,
    accent_idx: u8,
    high_contrast: bool,
    custom_bg: Option<[u8; 3]>,
    custom_surface: Option<[u8; 3]>,
    custom_text: Option<[u8; 3]>,
    custom_accent: Option<[u8; 3]>,
) {
    let pal = compute_palette(mode, accent_idx, high_contrast, custom_bg, custom_surface, custom_text, custom_accent);
    let stroke_w = if high_contrast { 1.5_f32 } else { 1.0_f32 };

    P_BG.store(pack(pal.bg), Ordering::Relaxed);
    P_SURFACE.store(pack(pal.surface), Ordering::Relaxed);
    P_HOVER.store(pack(pal.surface_hover), Ordering::Relaxed);
    P_ACTIVE.store(pack(pal.surface_active), Ordering::Relaxed);
    P_LINE.store(pack(pal.hairline), Ordering::Relaxed);
    P_TEXT.store(pack(pal.text), Ordering::Relaxed);
    P_TEXT_SURF.store(pack(pal.text_on_surface), Ordering::Relaxed);
    P_DIM.store(pack(pal.dim), Ordering::Relaxed);
    P_DIM_SURF.store(pack(pal.dim_on_surface), Ordering::Relaxed);
    P_ACCENT.store(pack(pal.accent), Ordering::Relaxed);
    P_ACCENT_FILL.store(pack(pal.accent_fill), Ordering::Relaxed);
    P_ACCENT_TXT.store(pack(pal.accent_text), Ordering::Relaxed);
    P_ACCENT_SURF.store(pack(pal.accent_on_surface), Ordering::Relaxed);
    P_ACCENT_ON_FILL.store(pack(pal.accent_on_fill), Ordering::Relaxed);
    P_ACCENT_ON_FILL_SURF.store(pack(pal.accent_on_fill_surface), Ordering::Relaxed);
    P_OK.store(pack(pal.ok), Ordering::Relaxed);
    P_OK_SURF.store(pack(pal.ok_on_surface), Ordering::Relaxed);
    P_WARN.store(pack(pal.warn), Ordering::Relaxed);
    P_WARN_SURF.store(pack(pal.warn_on_surface), Ordering::Relaxed);
    P_DANGER.store(pack(pal.danger), Ordering::Relaxed);
    P_DANGER_SURF.store(pack(pal.danger_on_surface), Ordering::Relaxed);

    let mut visuals = if pal.light { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.dark_mode = !pal.light;
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.surface;
    visuals.extreme_bg_color = pal.bg;
    visuals.faint_bg_color = pal.surface;
    visuals.code_bg_color = pal.surface;
    visuals.override_text_color = Some(pal.text_on_surface);
    visuals.window_rounding = Rounding::same(2.0);
    visuals.menu_rounding = Rounding::same(2.0);
    visuals.window_stroke = Stroke::new(stroke_w, pal.hairline);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;

    visuals.selection.bg_fill = pal.accent_fill;
    visuals.selection.stroke = Stroke::new(stroke_w, pal.accent_on_fill);
    visuals.warn_fg_color = pal.warn;
    visuals.error_fg_color = pal.danger;

    visuals.widgets.noninteractive.bg_fill = pal.bg;
    visuals.widgets.noninteractive.weak_bg_fill = pal.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(stroke_w, pal.hairline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.noninteractive.rounding = Rounding::same(2.0);

    visuals.widgets.inactive.bg_fill = pal.surface;
    visuals.widgets.inactive.weak_bg_fill = pal.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(stroke_w, pal.hairline);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_on_surface);
    visuals.widgets.inactive.rounding = Rounding::same(2.0);

    visuals.widgets.hovered.bg_fill = pal.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(stroke_w, pal.dim_on_surface);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text_on_hover);
    visuals.widgets.hovered.rounding = Rounding::same(2.0);

    visuals.widgets.active.bg_fill = pal.surface_active;
    visuals.widgets.active.weak_bg_fill = pal.surface_active;
    visuals.widgets.active.bg_stroke = Stroke::new(stroke_w, pal.accent_on_active);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.accent_on_active);
    visuals.widgets.active.rounding = Rounding::same(2.0);

    visuals.widgets.open.bg_fill = pal.surface_active;
    visuals.widgets.open.weak_bg_fill = pal.surface_active;
    visuals.widgets.open.bg_stroke = Stroke::new(stroke_w, pal.accent_on_active);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.text_on_active);
    visuals.widgets.open.rounding = Rounding::same(2.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.window_margin = Margin::same(12.0);
    style.spacing.indent = 12.0;
    style.spacing.slider_width = 120.0;
    style.interaction.selectable_labels = false;
    ctx.set_style(style);

    sync_native_titlebar(pal.bg, pal.text, pal.hairline, !pal.light);
}

#[cfg(windows)]
pub fn sync_native_titlebar(bg: Color32, text: Color32, border: Color32, dark: bool) {
    use windows::core::w;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    let colorref = |c: Color32| -> u32 {
        (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
    };
    unsafe {
        let Ok(hwnd) = FindWindowW(None, w!("OpenKS01 - DSP, DAC & Firmware Control")) else {
            return;
        };
        if hwnd.0.is_null() {
            return;
        }
        let dark_val: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let cap = colorref(bg);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &cap as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let txt = colorref(text);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &txt as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let brd = colorref(border);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &brd as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn sync_native_titlebar(_bg: Color32, _text: Color32, _border: Color32, _dark: bool) {}

pub fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(13.5)
            .strong()
            .color(text()),
    );
    ui.add_space(4.0);
}

pub fn flat_surface_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(surface())
        .stroke(Stroke::new(1.0_f32, hairline()))
        .rounding(Rounding::same(2.0))
        .inner_margin(Margin::symmetric(8.0, 6.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_pal_contrast(label: &str, p: &Palette) {
        let fill_on_bg = composite(p.accent_fill, p.bg);
        let fill_on_surf = composite(p.accent_fill, p.surface);
        let checks = [
            ("text/bg", p.text, p.bg),
            ("text_on_surface/surface", p.text_on_surface, p.surface),
            ("text_on_hover/hover", p.text_on_hover, p.surface_hover),
            ("text_on_active/active", p.text_on_active, p.surface_active),
            ("dim/bg", p.dim, p.bg),
            ("dim_on_surface/surface", p.dim_on_surface, p.surface),
            ("accent_text/bg", p.accent_text, p.bg),
            ("accent_on_surface/surface", p.accent_on_surface, p.surface),
            ("accent_on_fill/fill_bg", p.accent_on_fill, fill_on_bg),
            ("accent_on_fill_surface/fill_surf", p.accent_on_fill_surface, fill_on_surf),
            ("accent_on_active/active", p.accent_on_active, p.surface_active),
            ("ok/bg", p.ok, p.bg),
            ("ok_on_surface/surface", p.ok_on_surface, p.surface),
            ("warn/bg", p.warn, p.bg),
            ("warn_on_surface/surface", p.warn_on_surface, p.surface),
            ("danger/bg", p.danger, p.bg),
            ("danger_on_surface/surface", p.danger_on_surface, p.surface),
        ];
        for (pair, fg, bg) in checks {
            let cr = contrast_ratio(fg, bg);
            assert!(cr >= MIN_CONTRAST, "{label} {pair}: contrast {cr:.2} < {MIN_CONTRAST} (fg={fg:?}, bg={bg:?})");
        }
    }

    #[test]
    fn paper_light_exact_tokens() {
        let p = compute_palette(3, 0, false, None, None, None, None);
        assert_eq!(p.bg, Color32::from_rgb(0xEC, 0xEB, 0xE7));
        assert_eq!(p.surface, Color32::from_rgb(0xFA, 0xFA, 0xF8));
        assert_eq!(p.hairline, Color32::from_rgb(0xD5, 0xD3, 0xCD));
        assert_eq!(p.text, Color32::from_rgb(0x1A, 0x1A, 0x1A));
        assert_eq!(p.dim, Color32::from_rgb(0x5F, 0x5E, 0x5A));
    }

    #[test]
    fn readable_leaves_passing_color_unchanged() {
        let fg = Color32::from_rgb(0x5F, 0x5E, 0x5A);
        let bg = Color32::from_rgb(0xEC, 0xEB, 0xE7);
        assert_eq!(readable(fg, bg), fg);
    }

    #[test]
    fn all_themes_and_accents_meet_wcag_aa() {
        for mode in 0..THEME_MODES.len() as u8 {
            for acc in 0..ACCENT_NAMES.len() as u8 {
                for hc in [false, true] {
                    let p = compute_palette(mode, acc, hc, None, None, None, None);
                    assert_pal_contrast(&format!("mode={mode} acc={acc} hc={hc}"), &p);
                }
            }
        }
    }

    #[test]
    fn custom_mid_gray_and_low_contrast_meet_wcag_aa() {
        let grays = [
            [0x55, 0x55, 0x55],
            [0x66, 0x66, 0x66],
            [0x76, 0x76, 0x76],
            [0x80, 0x80, 0x80],
            [0x8C, 0x8C, 0x8C],
            [0x99, 0x99, 0x99],
        ];
        let bad_accents = [
            [0x80, 0x80, 0x80],
            [0xFF, 0xB0, 0x00],
            [0x38, 0xBD, 0xF8],
            [0xF0, 0xF0, 0xF0],
            [0x20, 0x20, 0x20],
        ];
        for g in grays {
            for a in bad_accents {
                let p = compute_palette(0, 0, false, Some(g), Some([0x77, 0x77, 0x77]), Some(g), Some(a));
                assert_pal_contrast(&format!("custom bg={g:?} acc={a:?}"), &p);
            }
        }
    }
}
