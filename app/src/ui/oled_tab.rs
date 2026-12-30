use crate::app::OpenKs01App;
use crate::peq::{default_slots, total_response_db};
use crate::theme::{section_heading, ACCENT, BG_BLACK, HAIRLINE, SURFACE, TEXT_DIM, TEXT_PRIMARY};
use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

const OLED_MODES: [&str; 6] = [
    "Dashboard",
    "Stereo VU",
    "16-Band Spectrum",
    "PEQ Curve",
    "Oscilloscope",
    "Minimal Rate",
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

fn draw_oled_preview(app: &OpenKs01App, ui: &mut egui::Ui) {
    ui.vertical(|ui| {
        let desired = Vec2::new(280.0, 74.0);
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, Rounding::same(2.0), SURFACE);
        p.rect_stroke(rect, Rounding::same(2.0), Stroke::new(1.0_f32, HAIRLINE));
        let screen = rect.shrink(5.0);
        p.rect_filled(screen, Rounding::same(1.0), BG_BLACK);

        if !app.oled_enabled {
            p.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "OLED SLEEP",
                egui::FontId::proportional(11.5),
                TEXT_DIM,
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
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, format!("{fmt_full:<14} {vol_pct:>3}%"), egui::FontId::proportional(10.0), dim);
                    for (row, bars) in [(22.0, 18), (35.0, 16)] {
                        for i in 0..bars {
                            p.rect_filled(Rect::from_min_size(Pos2::new(screen.left() + 18.0 + i as f32 * 8.0, screen.top() + row), Vec2::new(6.0, 7.0)), 0.0, ink);
                        }
                        p.rect_filled(Rect::from_min_size(Pos2::new(screen.left() + 206.0, screen.top() + row), Vec2::new(3.0, 7.0)), 0.0, ink);
                    }
                    p.text(Pos2::new(screen.center().x, screen.bottom() - 3.0), egui::Align2::CENTER_BOTTOM, "-36   -18    -6    0DB", egui::FontId::proportional(9.5), dim);
                }
                2 => {
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, format!("{fmt_full:<14} {vol_pct:>3}%"), egui::FontId::proportional(10.0), dim);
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
                    p.text(Pos2::new(screen.left() + 6.0, screen.top() + 4.0), egui::Align2::LEFT_TOP, format!("{fmt_full:<14} {vol_pct:>3}%"), egui::FontId::proportional(10.0), dim);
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

            p.text(
                Pos2::new(screen.right() - 4.0, screen.bottom() - 3.0),
                egui::Align2::RIGHT_BOTTOM,
                if app.oled_flip_180 { "180deg" } else { "0deg" },
                egui::FontId::proportional(8.5),
                TEXT_DIM,
            );
        }

        let cap = if app.hid.is_connected() {
            "SSD1306 128x32 Preview"
        } else {
            "SSD1306 128x32 Preview (Demo Mode - Static)"
        };
        ui.label(egui::RichText::new(cap).small().color(TEXT_DIM));
    });
}

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    section_heading(ui, "OLED Display");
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
                    ui.label(egui::RichText::new("Display Mode").color(TEXT_DIM));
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

                    ui.label(egui::RichText::new("Auto-Off Timeout").color(TEXT_DIM));
                    oled_changed |= ui.add(egui::Slider::new(&mut app.oled_timeout_sec, 0..=120).suffix(" s")).changed();
                    ui.end_row();

                    ui.label(egui::RichText::new("Brightness").color(TEXT_DIM));
                    oled_changed |= ui.add(egui::Slider::new(&mut app.oled_brightness, 10..=255)).changed();
                    ui.end_row();

                    ui.label(egui::RichText::new("Scroll Speed").color(TEXT_DIM));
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

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Appearance");
    let mut theme_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Theme").color(TEXT_DIM));
        let mut tm = (app.prefs.theme_mode as usize).min(crate::theme::THEME_MODES.len() - 1);
        egui::ComboBox::from_id_salt("ui_theme_mode")
            .width(120.0)
            .selected_text(crate::theme::THEME_MODES[tm])
            .show_ui(ui, |ui| {
                for (i, lbl) in crate::theme::THEME_MODES.iter().enumerate() {
                    if ui.selectable_value(&mut tm, i, *lbl).changed() {
                        app.prefs.theme_mode = tm as u8;
                        theme_changed = true;
                    }
                }
            });

        ui.label(egui::RichText::new("Accent").color(TEXT_DIM));
        for (i, name) in crate::theme::ACCENT_NAMES.iter().enumerate() {
            let col = crate::theme::ACCENT_COLORS[i];
            let sel = app.prefs.theme_accent as usize == i;
            if ui
                .selectable_label(sel, egui::RichText::new(*name).color(if sel { col } else { TEXT_PRIMARY }))
                .clicked()
            {
                app.prefs.theme_accent = i as u8;
                theme_changed = true;
            }
        }
        theme_changed |= ui.checkbox(&mut app.prefs.high_contrast, "High Contrast").changed();
    });
    if theme_changed {
        app.prefs.save();
        crate::theme::apply_theme_cfg(
            ui.ctx(),
            app.prefs.theme_mode,
            app.prefs.theme_accent,
            app.prefs.high_contrast,
        );
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    section_heading(ui, "Hardware Buttons (8 Gestures)");

    let mut map_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Presets").color(TEXT_DIM));
        for (name, map) in BTN_PRESETS {
            let active = app.btn_map == map;
            let btn = egui::Button::new(
                egui::RichText::new(name).color(if active { ACCENT } else { TEXT_PRIMARY }),
            )
            .stroke(Stroke::new(1.0_f32, if active { ACCENT } else { HAIRLINE }));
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
                ui.label(egui::RichText::new(*lbl).color(TEXT_DIM));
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
