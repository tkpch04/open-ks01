use eframe::egui::{self, Color32, Margin, Rounding, Shadow, Stroke, Vec2};

pub const BG_BLACK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const SURFACE: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
pub const SURFACE_ACTIVE: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
pub const HAIRLINE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2A);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xED, 0xED, 0xED);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x8E);

/// Single accent: active / selected / dirty states only.
pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0xB0, 0x00);
pub const ACCENT_FILL: Color32 = Color32::from_rgb(0x33, 0x23, 0x00);

/// Status colors clearly distinct from #FFB000 accent.
pub const OK_GREEN: Color32 = Color32::from_rgb(0x4D, 0xB8, 0x7A);
pub const WARN_COL: Color32 = Color32::from_rgb(0xD4, 0x7A, 0xA6);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xE0, 0x48, 0x48);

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

pub fn apply_theme_cfg(ctx: &egui::Context, mode: u8, accent_idx: u8, high_contrast: bool) {
    let is_light = mode == 3;
    let (bg, surf, hover, active, mut line, text, mut dim) = match mode {
        1 => (
            Color32::from_rgb(0x10, 0x12, 0x16),
            Color32::from_rgb(0x1A, 0x1D, 0x24),
            Color32::from_rgb(0x25, 0x29, 0x33),
            Color32::from_rgb(0x2E, 0x34, 0x40),
            Color32::from_rgb(0x30, 0x36, 0x42),
            Color32::from_rgb(0xEE, 0xF0, 0xF4),
            Color32::from_rgb(0x98, 0xA2, 0xB3),
        ),
        2 => (
            Color32::from_rgb(0x1A, 0x1D, 0x24),
            Color32::from_rgb(0x24, 0x28, 0x32),
            Color32::from_rgb(0x2F, 0x35, 0x42),
            Color32::from_rgb(0x3A, 0x41, 0x52),
            Color32::from_rgb(0x3B, 0x42, 0x52),
            Color32::from_rgb(0xF2, 0xF4, 0xF8),
            Color32::from_rgb(0xA6, 0xB0, 0xC2),
        ),
        3 => (
            Color32::from_rgb(0xF4, 0xF4, 0xF2),
            Color32::from_rgb(0xFF, 0xFF, 0xFF),
            Color32::from_rgb(0xE8, 0xE8, 0xE4),
            Color32::from_rgb(0xDC, 0xDC, 0xD6),
            Color32::from_rgb(0xC8, 0xC8, 0xC0),
            Color32::from_rgb(0x16, 0x16, 0x18),
            Color32::from_rgb(0x5A, 0x5A, 0x62),
        ),
        _ => (BG_BLACK, SURFACE, SURFACE_HOVER, SURFACE_ACTIVE, HAIRLINE, TEXT_PRIMARY, TEXT_DIM),
    };
    if high_contrast {
        line = if is_light { Color32::from_rgb(0x40, 0x40, 0x44) } else { Color32::from_rgb(0x6E, 0x6E, 0x76) };
        dim = if is_light { Color32::from_rgb(0x22, 0x22, 0x26) } else { Color32::from_rgb(0xC8, 0xC8, 0xCE) };
    }
    let acc = ACCENT_COLORS[(accent_idx as usize).min(ACCENT_COLORS.len() - 1)];
    let acc_fill = Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), if is_light { 42 } else { 38 });
    let stroke_w = if high_contrast { 1.5_f32 } else { 1.0_f32 };

    let mut visuals = if is_light { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.dark_mode = !is_light;
    visuals.panel_fill = bg;
    visuals.window_fill = surf;
    visuals.extreme_bg_color = bg;
    visuals.faint_bg_color = surf;
    visuals.code_bg_color = surf;
    visuals.override_text_color = Some(text);
    visuals.window_rounding = Rounding::same(2.0);
    visuals.menu_rounding = Rounding::same(2.0);
    visuals.window_stroke = Stroke::new(stroke_w, line);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;

    visuals.selection.bg_fill = acc_fill;
    visuals.selection.stroke = Stroke::new(stroke_w, acc);
    visuals.warn_fg_color = WARN_COL;
    visuals.error_fg_color = DANGER_RED;

    visuals.widgets.noninteractive.bg_fill = bg;
    visuals.widgets.noninteractive.weak_bg_fill = surf;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(stroke_w, line);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text);
    visuals.widgets.noninteractive.rounding = Rounding::same(2.0);

    visuals.widgets.inactive.bg_fill = surf;
    visuals.widgets.inactive.weak_bg_fill = surf;
    visuals.widgets.inactive.bg_stroke = Stroke::new(stroke_w, line);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text);
    visuals.widgets.inactive.rounding = Rounding::same(2.0);

    visuals.widgets.hovered.bg_fill = hover;
    visuals.widgets.hovered.weak_bg_fill = hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(stroke_w, dim);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, text);
    visuals.widgets.hovered.rounding = Rounding::same(2.0);

    visuals.widgets.active.bg_fill = active;
    visuals.widgets.active.weak_bg_fill = active;
    visuals.widgets.active.bg_stroke = Stroke::new(stroke_w, acc);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, acc);
    visuals.widgets.active.rounding = Rounding::same(2.0);

    visuals.widgets.open.bg_fill = active;
    visuals.widgets.open.weak_bg_fill = active;
    visuals.widgets.open.bg_stroke = Stroke::new(stroke_w, acc);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, text);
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
}

pub fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(11.5)
            .strong()
            .color(TEXT_DIM),
    );
    ui.add_space(4.0);
}

pub fn flat_surface_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, HAIRLINE))
        .rounding(Rounding::same(2.0))
        .inner_margin(Margin::symmetric(8.0, 6.0))
}
