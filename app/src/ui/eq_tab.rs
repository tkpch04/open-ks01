use crate::app::{OpenKs01App, PRESETS_DIR};
use crate::audio_win::{set_endpoint_mute, set_endpoint_volume};
use crate::peq::{
    export_equalizer_apo, export_wavelet_graphic_eq, flat_bands, parse_preset, serialize_preset,
    BandType, PeqBand, BAND_COUNT_CHOICES, NUM_BANDS, NUM_SLOTS,
};

fn browse_apo_file() -> Option<String> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Squiglink / Equalizer APO (*.txt)|*.txt|All (*.*)|*.*'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() { None } else { Some(path) }
}

fn read_clipboard_text() -> Option<String> {
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", "Get-Clipboard -Raw"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if text.trim().is_empty() { None } else { Some(text) }
}
use crate::theme::{ACCENT, DANGER_RED, HAIRLINE, OK_GREEN, SURFACE, TEXT_DIM, TEXT_PRIMARY};
use crate::ui::eq_graph::draw_eq_graph;
use crate::ui::knobs::rotary_knob;
use eframe::egui::{self, Rounding, Stroke};

pub fn show(app: &mut OpenKs01App, ui: &mut egui::Ui) {
    let mut pre = app.slots[app.active_slot].preamp_db;
    let mut bal = app.slots[app.active_slot].balance_db;
    let mut clip = app.slots[app.active_slot].soft_clip;
    let mut peq_toggle_changed = false;
    let mut slot_dsp_changed = false;
    let mut global_dsp_changed = false;
    let mut ext_dsp_changed = false;

    // Row 1: [Slot / PEQ] | [Output: Vol, Preamp, L/R Bal]
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Slot").color(TEXT_DIM));
        let cur_name = app.slots[app.active_slot].name.clone();
        egui::ComboBox::from_id_salt("slot_combo")
            .width(132.0)
            .selected_text(cur_name)
            .show_ui(ui, |ui| {
                for i in 0..NUM_SLOTS {
                    let name = app.slots[i].name.clone();
                    if ui.selectable_value(&mut app.active_slot, i, name).changed() {
                        app.slot_rename_buf = app.slots[i].name.clone();
                        app.hid.switch_preset_slot(i);
                        app.sync_active_slot();
                    }
                }
            });
        ui.add(egui::TextEdit::singleline(&mut app.slot_rename_buf).hint_text("Slot name").desired_width(92.0));
        if ui.small_button("Set").on_hover_text("Rename active slot on KS01 (15 chars max)").clicked() {
            let clean: String = app.slot_rename_buf.trim().chars().take(15).collect();
            if !clean.is_empty() {
                app.slots[app.active_slot].name = clean.clone();
                app.hid.set_slot_name(app.active_slot, &clean);
                app.flash_dirty = true;
            }
        }
        peq_toggle_changed = ui.checkbox(&mut app.peq_enabled, "PEQ On").changed();
        ui.checkbox(&mut app.lock_factory_slots, "Protect Slots")
            .on_hover_text("Auto-copies edits from factory slots into Slot 4 (User Custom).");
        if !app.peq_enabled
            && app.crossfeed == 0
            && app.stereo_width_pct == 100
            && app.loudness_pct == 0
        {
            ui.colored_label(OK_GREEN, "BIT-PERFECT");
        }

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        let guard_on = app.safety_guard_active;
        let max_cap = app.max_vol_pct as f32;
        if let Some(ep) = app.endpoints.iter_mut().find(|e| e.is_ks01) {
            ui.label(egui::RichText::new("Vol").color(TEXT_DIM));
            let mut vol = ep.volume_pct.round();
            let hi = if guard_on { max_cap } else { 100.0 };
            if ui
                .add_sized([110.0, 18.0], egui::Slider::new(&mut vol, 0.0..=hi).fixed_decimals(0).suffix("%"))
                .changed()
            {
                ep.volume_pct = vol;
                let _ = set_endpoint_volume(&ep.id, vol);
            }
            let mute_txt = egui::RichText::new(if ep.muted { "Muted" } else { "Mute" })
                .color(if ep.muted { DANGER_RED } else { TEXT_PRIMARY });
            if ui.button(mute_txt).clicked() {
                ep.muted = !ep.muted;
                let _ = set_endpoint_mute(&ep.id, ep.muted);
            }
            ui.add_space(4.0);
        }

        ui.label(egui::RichText::new("Preamp").color(TEXT_DIM));
        slot_dsp_changed |= ui
            .add_sized([110.0, 18.0], egui::Slider::new(&mut pre, -12.0..=6.0).step_by(0.5).suffix(" dB"))
            .changed();

        ui.label(egui::RichText::new("L/R Bal").color(TEXT_DIM));
        let bal_suffix = if bal <= -29.5 {
            " (L)"
        } else if bal >= 29.5 {
            " (R)"
        } else {
            " dB"
        };
        slot_dsp_changed |= ui
            .add_sized([110.0, 18.0], egui::Slider::new(&mut bal, -30.0..=30.0).step_by(0.5).suffix(bal_suffix))
            .changed();
        if bal.abs() > 0.01 && ui.small_button("C").on_hover_text("Center L/R (0 dB)").clicked() {
            bal = 0.0;
            slot_dsp_changed = true;
        }
    });

    ui.add_space(4.0);
    // Row 2: [DSP]
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("DSP").color(TEXT_DIM));
        slot_dsp_changed |= ui.checkbox(&mut clip, "Soft Clip").changed();
        global_dsp_changed |= ui.checkbox(&mut app.auto_headroom, "Auto-HR").changed();

        const XF_LABELS: [&str; 4] = ["Off", "Low (25%)", "Med (40%)", "High (55%)"];
        let mut xf = (app.crossfeed as usize).min(3);
        ui.label(egui::RichText::new("Crossfeed").color(TEXT_DIM));
        egui::ComboBox::from_id_salt("xfeed_combo")
            .width(92.0)
            .selected_text(XF_LABELS[xf])
            .show_ui(ui, |ui| {
                for (i, lbl) in XF_LABELS.iter().enumerate() {
                    if ui.selectable_value(&mut xf, i, *lbl).changed() {
                        app.crossfeed = xf as u8;
                        global_dsp_changed = true;
                    }
                }
            });

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Width").color(TEXT_DIM))
            .on_hover_text("M/S Stereo Width (0%=Mono, 100%=Bypass, 200%=Wide)");
        let w_resp = ui.add_sized([82.0, 18.0], egui::Slider::new(&mut app.stereo_width_pct, 0..=200).suffix("%"));
        ui.label(egui::RichText::new("Loudness").color(TEXT_DIM))
            .on_hover_text("ISO 226 dynamic loudness follows ES9038Q2M volume attenuation");
        let l_resp = ui.add_sized([74.0, 18.0], egui::Slider::new(&mut app.loudness_pct, 0..=100).suffix("%"));
        if w_resp.drag_stopped() || l_resp.drag_stopped() {
            ext_dsp_changed = true;
        } else if (w_resp.changed() || l_resp.changed())
            && app.last_drag_send.elapsed() >= std::time::Duration::from_millis(35)
        {
            app.last_drag_send = std::time::Instant::now();
            ext_dsp_changed = true;
        }

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Bands").color(TEXT_DIM));
        for n in BAND_COUNT_CHOICES {
            let sel = app.visible_bands == n;
            if ui.selectable_label(sel, format!("{n}")).clicked() && !sel {
                app.set_visible_bands(n);
            }
        }
    });

    if ext_dsp_changed {
        app.hid.set_ext_dsp(
            app.stereo_width_pct,
            app.loudness_pct,
            app.rate_profile_en,
            app.prof_filter,
            app.prof_dpll,
        );
        app.flash_dirty = true;
    }

    if slot_dsp_changed {
        app.ensure_editable_slot();
        let s = &mut app.slots[app.active_slot];
        s.preamp_db = pre;
        s.balance_db = bal;
        s.soft_clip = clip;
    }
    if peq_toggle_changed || slot_dsp_changed || global_dsp_changed {
        let s = &app.slots[app.active_slot];
        app.hid.set_preamp_dsp(s.preamp_db, app.peq_enabled, s.balance_db, s.soft_clip, app.auto_headroom, app.crossfeed);
        app.flash_dirty = true;
    }

    ui.add_space(8.0);
    draw_eq_graph(app, ui);
    ui.add_space(8.0);

    // Dynamic horizontal knob strip (adapts cleanly to 3 / 5 / 7 / 10 active bands)
    let vis = app.visible_bands.clamp(1, NUM_BANDS);
    let avail_w = ui.available_width();
    let card_w = ((avail_w - (vis.saturating_sub(1) as f32) * 8.0) / (vis as f32) - 12.0).clamp(72.0, 168.0);

    egui::ScrollArea::horizontal().id_salt("eq_strip_scroll").show(ui, |ui| {
        let mut updates: Vec<(usize, PeqBand)> = Vec::new();
        let mut bands_copy = app.slots[app.active_slot].bands;
        ui.horizontal_top(|ui| {
            for (i, b) in bands_copy.iter_mut().enumerate().take(vis) {
                let mut changed = false;
                let active = app.peq_enabled && b.kind != BandType::Bypass;
                let is_focused = app.dragging_band == Some(i);

                egui::Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, if is_focused { ACCENT } else { HAIRLINE }))
                    .rounding(Rounding::same(2.0))
                    .inner_margin(egui::Margin::symmetric(5.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.vertical_centered(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("B{}", i + 1))
                                        .strong()
                                        .color(if is_focused { ACCENT } else { TEXT_PRIMARY }),
                                );
                                let ch_lbl = match b.ch { 1 => "L", 2 => "R", _ => "ST" };
                                if ui.small_button(ch_lbl).on_hover_text("Cycle channel: ST (Both) / L / R").clicked() {
                                    b.ch = (b.ch + 1) % 3;
                                    changed = true;
                                }
                            });

                            let short_lbl = match b.kind {
                                BandType::Bypass => "Off",
                                BandType::Peak => "Peak",
                                BandType::LowShelf => "LShf",
                                BandType::HighShelf => "HShf",
                                BandType::LowPass => "LPF",
                                BandType::HighPass => "HPF",
                            };
                            egui::ComboBox::from_id_salt(("bt", i))
                                .width((card_w - 6.0).max(62.0))
                                .selected_text(short_lbl)
                                .show_ui(ui, |ui| {
                                    for k in BandType::ALL {
                                        if ui.selectable_value(&mut b.kind, k, k.label()).changed() {
                                            changed = true;
                                        }
                                    }
                                });

                            let mut log_f = b.freq_hz.clamp(20.0, 20_000.0).log10();
                            let f_txt = if b.freq_hz >= 1000.0 {
                                format!("{:.1}k", b.freq_hz / 1000.0)
                            } else {
                                format!("{:.0}", b.freq_hz)
                            };
                            let default_f = crate::peq::DEF_FREQS[i];
                            if rotary_knob(
                                ui,
                                &mut log_f,
                                20.0_f32.log10()..=20_000.0_f32.log10(),
                                default_f.log10(),
                                38.0,
                                "Hz",
                                &f_txt,
                                active,
                            )
                            .changed()
                            {
                                b.freq_hz = 10.0_f32.powf(log_f).round().clamp(20.0, 20_000.0);
                                changed = true;
                            }

                            let g_txt = format!("{:+.1}", b.gain_db);
                            if rotary_knob(ui, &mut b.gain_db, -15.0..=15.0, 0.0, 46.0, "dB", &g_txt, active)
                                .changed()
                            {
                                b.gain_db = (b.gain_db * 10.0).round() / 10.0;
                                changed = true;
                            }

                            let q_txt = format!("{:.2}", b.q);
                            if rotary_knob(ui, &mut b.q, 0.2..=12.0, 1.41, 36.0, "Q", &q_txt, active)
                                .changed()
                            {
                                b.q = (b.q * 100.0).round() / 100.0;
                                changed = true;
                            }
                        });
                    });

                if changed {
                    updates.push((i, *b));
                }
            }
        });

        if !updates.is_empty() {
            app.ensure_editable_slot();
            for (i, band) in updates {
                app.slots[app.active_slot].bands[i] = band;
                app.hid.set_peq_band(i, band);
            }
            app.flash_dirty = true;
        }
    });

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Preset File").color(TEXT_DIM));
        ui.add(egui::TextEdit::singleline(&mut app.preset_name_input).desired_width(136.0));
        if ui.button("Save").clicked() {
            let path = OpenKs01App::preset_file_path(&app.preset_name_input);
            let _ = std::fs::create_dir_all(PRESETS_DIR);
            let mut to_save = app.slots[app.active_slot].clone();
            let trimmed = app.preset_name_input.trim();
            if !trimmed.is_empty() {
                to_save.name = trimmed.to_string();
            }
            match std::fs::write(&path, serialize_preset(&to_save)) {
                Ok(_) => {
                    app.export_notice = format!("Saved {}", path.display());
                    app.selected_saved_preset = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string());
                    app.refresh_saved_presets();
                }
                Err(e) => app.export_notice = format!("Save failed: {e}"),
            }
        }

        let load_lbl = app.selected_saved_preset.as_deref().unwrap_or("Load...");
        let mut to_load = None;
        egui::ComboBox::from_id_salt("load_preset_combo")
            .width(136.0)
            .selected_text(load_lbl)
            .show_ui(ui, |ui| {
                for name in &app.saved_presets {
                    if ui.selectable_label(app.selected_saved_preset.as_deref() == Some(name.as_str()), name).clicked() {
                        to_load = Some(name.clone());
                    }
                }
            });
        if let Some(name) = to_load {
            let path = OpenKs01App::preset_file_path(&name);
            match std::fs::read_to_string(&path).ok().and_then(|t| parse_preset(&t)) {
                Some(loaded) => {
                    app.ensure_editable_slot();
                    app.slots[app.active_slot] = loaded;
                    app.preset_name_input = name.clone();
                    app.selected_saved_preset = Some(name);
                    app.sync_active_slot();
                    app.export_notice = format!("Loaded into Slot {} ({})", app.active_slot + 1, path.display());
                }
                None => app.export_notice = format!("Parse failed: {}", path.display()),
            }
        }

        if ui.button("Flatten").clicked() {
            app.ensure_editable_slot();
            let s = &mut app.slots[app.active_slot];
            s.preamp_db = 0.0;
            s.bands = flat_bands();
            app.sync_active_slot();
            app.export_notice = format!("Reset Slot {} to Flat 0 dB.", app.active_slot + 1);
        }

        ui.separator();
        if ui
            .button("Import APO...")
            .on_hover_text("Load Equalizer APO / Squiglink / AutoEQ .txt file")
            .clicked()
        {
            if let Some(p) = browse_apo_file() {
                match std::fs::read_to_string(&p) {
                    Ok(txt) => {
                        let name = std::path::Path::new(&p)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("APO");
                        app.apply_apo_import(&txt, name);
                    }
                    Err(e) => app.export_notice = format!("Read failed: {e}"),
                }
            }
        }
        if ui
            .button("Paste APO")
            .on_hover_text("Paste Squiglink / AutoEQ filter text from clipboard")
            .clicked()
        {
            match read_clipboard_text() {
                Some(txt) => app.apply_apo_import(&txt, "clipboard"),
                None => app.export_notice = "Clipboard is empty.".to_string(),
            }
        }
        let slot = &app.slots[app.active_slot];
        if ui.button("Copy APO").clicked() {
            ui.ctx().copy_text(export_equalizer_apo(&slot.bands, slot.preamp_db));
            app.export_notice = "Copied Equalizer APO config.".to_string();
        }
        if ui.button("Save APO").clicked() {
            let txt = export_equalizer_apo(&slot.bands, slot.preamp_db);
            app.export_notice = match std::fs::write("openks01_apo.txt", txt) {
                Ok(_) => "Saved openks01_apo.txt".to_string(),
                Err(e) => format!("Save failed: {e}"),
            };
        }
        if ui.button("Save Wavelet").clicked() {
            let txt = export_wavelet_graphic_eq(&slot.bands, slot.preamp_db);
            app.export_notice = match std::fs::write("openks01_wavelet.txt", txt) {
                Ok(_) => "Saved openks01_wavelet.txt".to_string(),
                Err(e) => format!("Save failed: {e}"),
            };
        }
        if !app.export_notice.is_empty() {
            ui.colored_label(OK_GREEN, &app.export_notice);
        }
    });
}
