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

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG_BLACK;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG_BLACK;
    visuals.faint_bg_color = SURFACE;
    visuals.code_bg_color = SURFACE;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.window_rounding = Rounding::same(2.0);
    visuals.menu_rounding = Rounding::same(2.0);
    visuals.window_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;

    visuals.selection.bg_fill = ACCENT_FILL;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.warn_fg_color = WARN_COL;
    visuals.error_fg_color = DANGER_RED;

    visuals.widgets.noninteractive.bg_fill = BG_BLACK;
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(2.0);

    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = Rounding::same(2.0);

    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEXT_DIM);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = Rounding::same(2.0);

    visuals.widgets.active.bg_fill = SURFACE_ACTIVE;
    visuals.widgets.active.weak_bg_fill = SURFACE_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.rounding = Rounding::same(2.0);

    visuals.widgets.open.bg_fill = SURFACE_ACTIVE;
    visuals.widgets.open.weak_bg_fill = SURFACE_ACTIVE;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.open.rounding = Rounding::same(2.0);

    ctx.set_visuals(visuals);

    // Consistent 4px-based spacing scale
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.window_margin = Margin::same(12.0);
    style.spacing.indent = 12.0;
    style.spacing.slider_width = 120.0;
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
