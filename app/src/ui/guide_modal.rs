// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use eframe::egui::{self, Rounding, Stroke};

#[derive(Clone, Copy, PartialEq, Eq)]
enum GuideTab {
    Keys,
    AudioPeq,
    DacSafety,
    SystemFw,
}

fn draw_rows(ui: &mut egui::Ui, id: &str, heading: &str, rows: &[(&str, &str)]) {
    ui.label(egui::RichText::new(heading).strong().color(crate::theme::accent_on_surface()));
    ui.add_space(3.0);
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(175.0)
        .max_col_width(470.0)
        .spacing([12.0, 5.0])
        .show(ui, |ui| {
            for (k, v) in rows {
                ui.monospace(egui::RichText::new(*k).size(12.0).color(crate::theme::text_on_surface()));
                ui.label(egui::RichText::new(*v).size(12.0).color(crate::theme::dim_on_surface()));
                ui.end_row();
            }
        });
    ui.add_space(10.0);
}

pub fn show(app: &mut OpenKs01App, ctx: &egui::Context) {
    if !app.show_keybinds_modal {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.show_keybinds_modal = false;
        return;
    }

    let tab_id = egui::Id::new("guide_modal_tab");
    let mut tab = ctx.data(|d| d.get_temp::<GuideTab>(tab_id).unwrap_or(GuideTab::Keys));

    let mut open = true;
    egui::Window::new("OpenKS01 Handbook - Keys, Audio & App Guide")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(690.0)
        .max_width(690.0)
        .frame(
            egui::Frame::none()
                .fill(crate::theme::surface())
                .stroke(Stroke::new(1.0_f32, crate::theme::hairline()))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::same(16.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (t, label) in [
                    (GuideTab::Keys, "Keys & Navigation"),
                    (GuideTab::AudioPeq, "Audio & PEQ Glossary"),
                    (GuideTab::DacSafety, "DAC & Volume Safety"),
                    (GuideTab::SystemFw, "OLED, Backup & FW"),
                ] {
                    if ui.selectable_label(tab == t, label).clicked() {
                        tab = t;
                    }
                }
            });
            ui.separator();
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .max_height(430.0)
                .show(ui, |ui| match tab {
                    GuideTab::Keys => {
                        draw_rows(ui, "g_peq_k", "PEQ Knobs (Spreadsheet Mode)", &[
                            ("Click value", "Type exact number (supports 1.5k, 1500, -2.5, 1.41)"),
                            ("Tab / Shift+Tab", "Move Hz -> dB -> Q -> next/prev band (auto-saves)"),
                            ("Ctrl+Left / Right", "Jump to previous / next band on the same row"),
                            ("Ctrl+Up / Down", "Move vertically between Hz / dB / Q rows"),
                            ("Up / Down", "Adjust current value (hold Shift for fine step)"),
                            ("Enter / Esc", "Save edit / cancel and keep previous value"),
                            ("Drag / Scroll / 2x-click", "Turn knob / nudge / reset to band default"),
                        ]);
                        draw_rows(ui, "g_graph", "PEQ Graph", &[
                            ("Drag node", "Move frequency & gain live (hold Shift for fine)"),
                            ("Scroll on node", "Adjust Q bandwidth (wider vs narrower)"),
                            ("Double-click node", "Reset band gain to 0.0 dB"),
                            ("RTA toggle", "Show input spectrum behind curve (off by default)"),
                        ]);
                        draw_rows(ui, "g_sliders", "Sliders & Faders", &[
                            ("Drag / Shift+Drag", "Smooth slide / precision fine adjustment"),
                            ("Scroll / Shift+Scroll", "1x step per notch (mouse wheel & trackpad friendly)"),
                            ("Double-click", "Reset to center/default (disabled on Volume for safety)"),
                        ]);
                        draw_rows(ui, "g_sp", "Signal Path & System", &[
                            ("Click station", "Open live editor below the rack"),
                            ("Click switch", "Bypass / enable stage (remembers previous value)"),
                            ("Esc", "Close active editor or this guide"),
                            ("Close (X) / Tray click", "Hide to system tray / restore window"),
                        ]);
                    }
                    GuideTab::AudioPeq => {
                        draw_rows(ui, "g_peq_core", "Parametric EQ Basics", &[
                            ("PEQ", "Adjusts specific frequency bands to tune IEM/headphone sound."),
                            ("Freq (Hz)", "Which pitch you change: 20-250 Hz bass, 250-4k mids, 4k-20k treble."),
                            ("Gain (dB)", "How much louder (+) or quieter (-) that frequency becomes."),
                            ("Q (Quality)", "Width of the bell. Low Q (0.5-1) = wide gentle curve. High Q (3-10) = sharp surgical notch."),
                            ("Peak (PK)", "Boosts or cuts around Freq. Most common filter type."),
                            ("LShf / HShf", "Low/High Shelf: lifts or lowers everything below/above Freq."),
                            ("LPF / HPF", "Low/High Pass: rolls off everything above/below Freq."),
                            ("ST / L / R", "Apply band to Stereo (both), Left ear only, or Right ear only."),
                            ("Flatten vs Default", "Flatten zeroes all gains to 0 dB. D resets one band to its home Freq."),
                        ]);
                        draw_rows(ui, "g_dsp_core", "Preamp & DSP Effects", &[
                            ("Preamp (dB)", "Global gain BEFORE EQ. Lower it (e.g. -6 dB) to match your biggest boost so audio never clips."),
                            ("Auto-Headroom", "Automatically lowers preamp by your peak EQ boost to prevent digital distortion."),
                            ("Soft Clip", "Gentle analog-style limiter that softens peaks instead of harsh digital clipping."),
                            ("L/R Balance", "Shifts sound slightly left or right (great for channel imbalance or ear differences)."),
                            ("Stereo Width", "0% = mono, 100% = natural bypass, 200% = wider soundstage."),
                            ("ISO Loudness", "Adds gentle bass/treble contour so quiet listening still sounds full (ISO 226)."),
                            ("Crossfeed", "Mixes a tiny bit of L into R (and vice versa) to reduce IEM fatigue and feel more speaker-like."),
                        ]);
                    }
                    GuideTab::DacSafety => {
                        draw_rows(ui, "g_dac", "ES9038Q2M DAC Settings", &[
                            ("Digital Filter", "Controls tiny time/frequency trade-offs in DAC reconstruction. Subtle differences: try Fast Linear or Apodizing Fast first."),
                            ("DPLL Bandwidth", "Jitter tracking tightness. Lower = cleaner clock lock (if stable); higher = safer with noisy USB sources."),
                            ("THD C2 / C3 Comp", "Fine compensation for 2nd/3rd harmonic distortion. Leave at 0 unless measuring."),
                            ("Anti-Standby", "Prevents DAC auto-mute sleep to reduce wake-up clicks/pops between tracks."),
                            ("Rate Profile", "Auto-switches DAC Filter & DPLL by sample-rate tier (<=48k, 88.2-192k, >=352.8k)."),
                        ]);
                        draw_rows(ui, "g_vol", "Volume Modes & Ear Safety", &[
                            ("Synced OS Volume", "Windows/phone volume slider stays synced 1:1 with the DAC."),
                            ("Independent HW", "DAC ignores OS volume. Best for Tidal Exclusive Mode (which forces Windows volume to 100%)."),
                            ("Standard (-50 dB)", "Windows-like perceptual taper down to -50 dB."),
                            ("Logarithmic (x^3 IEM)", "FW v60+: perceptual x^3 curve (60 * log10(x)) for smooth IEM & headphone control."),
                            ("Soft Ramp", "Smoothly fades volume changes to avoid abrupt clicks."),
                            ("Max / Startup Vol", "Hard ceiling and safe plug-in starting volume to protect your hearing."),
                            ("AVSG", "Active Volume Safety Guard: enforces startup/max caps on the Windows KS01 endpoint."),
                            ("PEQ Off Guard", "Asks confirmation whenever turning off PEQ or raising preamp would jump volume by >= 1.5 dB."),
                        ]);
                    }
                    GuideTab::SystemFw => {
                        draw_rows(ui, "g_sys", "USB Audio, Formats & Exclusive Mode", &[
                            ("No Driver Needed", "OpenKS01 is standard UAC2 (VID:PID 1209:4B53) and uses built-in Windows usbaudio2.sys."),
                            ("16 / 24 / 32-bit", "Supported across 44.1 kHz to 768 kHz (FW v51+). 16/24-bit is lossless inside 32-bit too."),
                            ("WASAPI Exclusive", "Best bit-perfect mode on Windows (bypasses Windows mixer). Use FlexASIO if an app requires ASIO."),
                            ("DSD / DoP", "Native DSD (RAW_DATA) for Android/Linux; DoP for Windows. Always lower volume before testing DSD."),
                        ]);
                        draw_rows(ui, "g_fw", "Save Flash, Backup, Tray & Recovery", &[
                            ("Save Flash", "Changes apply live in RAM. Always click Save Flash to keep settings after unplugging."),
                            ("Export / Import", "Saves all 5 PEQ slots, DSP, DAC, OLED, buttons & theme as .oksbak before firmware updates."),
                            ("System Tray", "Close (X) hides to tray; click tray icon to restore. Auto-open brings window up on plug-in."),
                            ("Start with Windows", "Runs silently in tray (--minimized) via HKCU Run key, no admin required."),
                            ("Recovery Mode", "Remove IEMs, hold the + button (near the USB-C port) while plugging in USB, then re-flash a working .ekf."),
                        ]);
                        draw_rows(ui, "g_oled", "Hardware Buttons & OLED", &[
                            ("8 Gestures", "Customize Single/Double/Long on Left (-), Right (+), and Both buttons."),
                            ("OLED Modes", "Dashboard, VU Meter, Spectrum, EQ Curve, Scope, and Minimal."),
                            ("Live Bit Depth", "FW v51+ shows real active format: 16B / 24B / 32B (PCM) or 1B (DSD)."),
                        ]);
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Tip: Press Esc anytime to close this handbook.")
                        .small()
                        .color(crate::theme::dim_on_surface()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        app.show_keybinds_modal = false;
                    }
                });
            });
        });

    ctx.data_mut(|d| d.insert_temp(tab_id, tab));
    if !open {
        app.show_keybinds_modal = false;
    }
}
