// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::app::OpenKs01App;
use crate::peq::{BandType, PeqBand, NUM_BANDS, NUM_SLOTS};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn default_backup_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("OpenKS01").join("backups");
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    let dir = PathBuf::from("backups");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn resolved_backup_dir(configured: &str) -> PathBuf {
    let t = configured.trim();
    let dir = if t.is_empty() {
        default_backup_dir()
    } else {
        PathBuf::from(t)
    };
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn kind_to_u8(k: BandType) -> u8 {
    match k {
        BandType::Bypass => 0,
        BandType::Peak => 1,
        BandType::LowShelf => 2,
        BandType::HighShelf => 3,
        BandType::LowPass => 4,
        BandType::HighPass => 5,
    }
}

fn u8_to_kind(v: u8) -> BandType {
    match v {
        0 => BandType::Bypass,
        2 => BandType::LowShelf,
        3 => BandType::HighShelf,
        4 => BandType::LowPass,
        5 => BandType::HighPass,
        _ => BandType::Peak,
    }
}

fn parse_rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ])
}

fn fmt_rgb(c: [u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn serialize_settings(app: &OpenKs01App) -> String {
    let mut s = String::with_capacity(4096);
    s.push_str("# OpenKS01 full settings backup v1\n");
    s.push_str(&format!("backup_version=1\n"));
    s.push_str(&format!("active_slot={}\n", app.active_slot.min(NUM_SLOTS - 1)));
    s.push_str(&format!("peq_enabled={}\n", if app.peq_enabled { 1 } else { 0 }));
    s.push_str(&format!("auto_headroom={}\n", if app.auto_headroom { 1 } else { 0 }));
    s.push_str(&format!("crossfeed={}\n", app.crossfeed.min(3)));
    s.push_str(&format!("stereo_width_pct={}\n", app.stereo_width_pct.min(200)));
    s.push_str(&format!("loudness_pct={}\n", app.loudness_pct.min(100)));
    s.push_str(&format!("lock_factory_slots={}\n", if app.lock_factory_slots { 1 } else { 0 }));

    s.push_str(&format!("dac_filter={}\n", app.dac_filter.min(6)));
    s.push_str(&format!("dpll_bw={}\n", app.dpll_bw.min(15)));
    s.push_str(&format!("thd_c2={}\n", app.thd_c2));
    s.push_str(&format!("thd_c3={}\n", app.thd_c3));
    s.push_str(&format!("anti_standby={}\n", if app.anti_standby { 1 } else { 0 }));
    s.push_str(&format!("vol_mode={}\n", app.vol_mode & 0x81));
    s.push_str(&format!("max_vol_pct={}\n", app.max_vol_pct.min(100)));
    s.push_str(&format!("startup_vol_pct={}\n", app.startup_vol_pct.min(100)));
    s.push_str(&format!("soft_ramp={}\n", if app.soft_ramp { 1 } else { 0 }));
    s.push_str(&format!("rate_profile_en={}\n", if app.rate_profile_en { 1 } else { 0 }));
    for i in 0..3 {
        s.push_str(&format!("prof_filter_{i}={}\n", app.prof_filter[i].min(6)));
        s.push_str(&format!("prof_dpll_{i}={}\n", app.prof_dpll[i].min(15)));
    }

    s.push_str(&format!("oled_enabled={}\n", if app.oled_enabled { 1 } else { 0 }));
    s.push_str(&format!("oled_timeout_sec={}\n", app.oled_timeout_sec.min(120)));
    s.push_str(&format!("oled_brightness={}\n", app.oled_brightness.clamp(10, 255)));
    s.push_str(&format!("oled_flip_180={}\n", if app.oled_flip_180 { 1 } else { 0 }));
    s.push_str(&format!("oled_mode={}\n", app.oled_mode.min(8)));
    s.push_str(&format!("oled_marquee_speed={}\n", app.oled_marquee_speed.min(4)));
    s.push_str(&format!("oled_now_playing_en={}\n", if app.oled_now_playing_en { 1 } else { 0 }));
    for i in 0..8 {
        s.push_str(&format!("btn_{i}={}\n", app.btn_map[i]));
    }

    s.push_str(&format!("prefs.visible_bands={}\n", app.prefs.visible_bands));
    s.push_str(&format!("prefs.theme_mode={}\n", app.prefs.theme_mode));
    s.push_str(&format!("prefs.theme_accent={}\n", app.prefs.theme_accent));
    s.push_str(&format!("prefs.high_contrast={}\n", if app.prefs.high_contrast { 1 } else { 0 }));
    if let Some(c) = app.prefs.custom_bg {
        s.push_str(&format!("prefs.custom_bg={}\n", fmt_rgb(c)));
    }
    if let Some(c) = app.prefs.custom_surface {
        s.push_str(&format!("prefs.custom_surface={}\n", fmt_rgb(c)));
    }
    if let Some(c) = app.prefs.custom_text {
        s.push_str(&format!("prefs.custom_text={}\n", fmt_rgb(c)));
    }
    if let Some(c) = app.prefs.custom_accent {
        s.push_str(&format!("prefs.custom_accent={}\n", fmt_rgb(c)));
    }

    for si in 0..NUM_SLOTS {
        let sl = &app.slots[si];
        let clean_name = sl.name.replace(['\r', '\n'], " ");
        s.push_str(&format!("slot.{si}.name={clean_name}\n"));
        s.push_str(&format!("slot.{si}.preamp_db={:.2}\n", sl.preamp_db));
        s.push_str(&format!("slot.{si}.balance_db={:.2}\n", sl.balance_db));
        s.push_str(&format!("slot.{si}.soft_clip={}\n", if sl.soft_clip { 1 } else { 0 }));
        for bi in 0..NUM_BANDS {
            let b = &sl.bands[bi];
            s.push_str(&format!(
                "slot.{si}.b{bi}={},{},{:.1},{:.2},{:.3}\n",
                kind_to_u8(b.kind),
                b.ch.min(2),
                b.freq_hz,
                b.gain_db,
                b.q
            ));
        }
    }
    s
}

fn apply_settings_text(app: &mut OpenKs01App, txt: &str) -> Result<usize, String> {
    if !txt.contains("backup_version=") {
        return Err("Not a valid OpenKS01 backup file.".to_string());
    }
    let mut keys = 0usize;
    for line in txt.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let k = k.trim();
        let v = v.trim();
        let as_bool = v == "1" || v.eq_ignore_ascii_case("true");
        match k {
            "active_slot" => if let Ok(n) = v.parse::<usize>() { app.active_slot = n.min(NUM_SLOTS - 1); },
            "peq_enabled" => app.peq_enabled = as_bool,
            "auto_headroom" => app.auto_headroom = as_bool,
            "crossfeed" => if let Ok(n) = v.parse::<u8>() { app.crossfeed = n.min(3); },
            "stereo_width_pct" => if let Ok(n) = v.parse::<u8>() { app.stereo_width_pct = n.min(200); },
            "loudness_pct" => if let Ok(n) = v.parse::<u8>() { app.loudness_pct = n.min(100); },
            "lock_factory_slots" => app.lock_factory_slots = as_bool,
            "dac_filter" => if let Ok(n) = v.parse::<u8>() { app.dac_filter = n.min(6); },
            "dpll_bw" => if let Ok(n) = v.parse::<u8>() { app.dpll_bw = n.min(15); },
            "thd_c2" => if let Ok(n) = v.parse::<i16>() { app.thd_c2 = n; },
            "thd_c3" => if let Ok(n) = v.parse::<i16>() { app.thd_c3 = n; },
            "anti_standby" => app.anti_standby = as_bool,
            "vol_mode" => if let Ok(n) = v.parse::<u8>() { app.vol_mode = n & 0x81; },
            "max_vol_pct" => if let Ok(n) = v.parse::<u8>() { app.max_vol_pct = n.min(100); },
            "startup_vol_pct" => if let Ok(n) = v.parse::<u8>() { app.startup_vol_pct = n.min(100); },
            "soft_ramp" => app.soft_ramp = as_bool,
            "rate_profile_en" => app.rate_profile_en = as_bool,
            "oled_enabled" => app.oled_enabled = as_bool,
            "oled_timeout_sec" => if let Ok(n) = v.parse::<u8>() { app.oled_timeout_sec = n.min(120); },
            "oled_brightness" => if let Ok(n) = v.parse::<u8>() { app.oled_brightness = n.clamp(10, 255); },
            "oled_flip_180" => app.oled_flip_180 = as_bool,
            "oled_mode" => if let Ok(n) = v.parse::<u8>() { app.oled_mode = n.min(8); },
            "oled_marquee_speed" => if let Ok(n) = v.parse::<u8>() { app.oled_marquee_speed = n.min(4); },
            "oled_now_playing_en" => app.oled_now_playing_en = as_bool,
            "prefs.visible_bands" => if let Ok(n) = v.parse::<usize>() { if matches!(n, 3 | 5 | 7 | 10 | 16) { app.prefs.visible_bands = n; app.visible_bands = n; } },
            "prefs.theme_mode" => if let Ok(n) = v.parse::<u8>() { app.prefs.theme_mode = n.min(3); },
            "prefs.theme_accent" => if let Ok(n) = v.parse::<u8>() { app.prefs.theme_accent = n.min(5); },
            "prefs.high_contrast" => app.prefs.high_contrast = as_bool,
            "prefs.custom_bg" => app.prefs.custom_bg = parse_rgb(v),
            "prefs.custom_surface" => app.prefs.custom_surface = parse_rgb(v),
            "prefs.custom_text" => app.prefs.custom_text = parse_rgb(v),
            "prefs.custom_accent" => app.prefs.custom_accent = parse_rgb(v),
            _ => {
                if let Some(rest) = k.strip_prefix("prof_filter_") {
                    if let (Ok(i), Ok(n)) = (rest.parse::<usize>(), v.parse::<u8>()) {
                        if i < 3 { app.prof_filter[i] = n.min(6); }
                    }
                } else if let Some(rest) = k.strip_prefix("prof_dpll_") {
                    if let (Ok(i), Ok(n)) = (rest.parse::<usize>(), v.parse::<u8>()) {
                        if i < 3 { app.prof_dpll[i] = n.min(15); }
                    }
                } else if let Some(rest) = k.strip_prefix("btn_") {
                    if let (Ok(i), Ok(n)) = (rest.parse::<usize>(), v.parse::<u8>()) {
                        if i < 8 { app.btn_map[i] = n; }
                    }
                } else if let Some(rest) = k.strip_prefix("slot.") {
                    let Some((si_s, field)) = rest.split_once('.') else { continue };
                    let Ok(si) = si_s.parse::<usize>() else { continue };
                    if si >= NUM_SLOTS { continue; }
                    match field {
                        "name" => app.slots[si].name = v.chars().take(16).collect(),
                        "preamp_db" => if let Ok(x) = v.parse::<f32>() { app.slots[si].preamp_db = x.clamp(-24.0, 12.0); },
                        "balance_db" => if let Ok(x) = v.parse::<f32>() { app.slots[si].balance_db = x.clamp(-12.0, 12.0); },
                        "soft_clip" => app.slots[si].soft_clip = as_bool,
                        _ => {
                            if let Some(bi_s) = field.strip_prefix('b') {
                                let Ok(bi) = bi_s.parse::<usize>() else { continue };
                                if bi >= NUM_BANDS { continue; }
                                let parts: Vec<&str> = v.split(',').collect();
                                if parts.len() == 5 {
                                    if let (Ok(kd), Ok(ch), Ok(fr), Ok(gn), Ok(q)) = (
                                        parts[0].parse::<u8>(),
                                        parts[1].parse::<u8>(),
                                        parts[2].parse::<f32>(),
                                        parts[3].parse::<f32>(),
                                        parts[4].parse::<f32>(),
                                    ) {
                                        app.slots[si].bands[bi] = PeqBand {
                                            kind: u8_to_kind(kd),
                                            ch: ch.min(2),
                                            freq_hz: fr.clamp(20.0, 20000.0),
                                            gain_db: gn.clamp(-18.0, 18.0),
                                            q: q.clamp(0.1, 20.0),
                                        };
                                    }
                                }
                            }
                        }
                    }
                } else {
                    continue;
                }
            }
        }
        keys += 1;
    }
    app.slot_rename_buf = app.slots[app.active_slot].name.clone();
    app.prefs.save();
    Ok(keys)
}

pub fn export_all_settings(app: &OpenKs01App, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create folder: {e}"))?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("openks01_backup_{ts}.oksbak"));
    std::fs::write(&path, serialize_settings(app)).map_err(|e| format!("Write failed: {e}"))?;
    Ok(path)
}

pub fn import_all_settings(app: &mut OpenKs01App, path: &Path) -> Result<usize, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("Read failed: {e}"))?;
    let count = apply_settings_text(app, &txt)?;
    if app.hid.is_connected() {
        app.hid.switch_preset_slot(app.active_slot);
        let sl = app.slots[app.active_slot].clone();
        app.hid.set_preamp_dsp(
            sl.preamp_db,
            app.peq_enabled,
            sl.balance_db,
            sl.soft_clip,
            app.auto_headroom,
            app.crossfeed,
        );
        app.hid.set_ext_dsp(
            app.stereo_width_pct,
            app.loudness_pct,
            app.rate_profile_en,
            app.prof_filter,
            app.prof_dpll,
        );
        app.hid.set_slot_name(app.active_slot, &sl.name);
        for (bi, b) in sl.bands.iter().enumerate() {
            app.hid.set_peq_band(bi, *b);
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
        app.hid.set_dac_advanced(
            app.dac_filter,
            app.thd_c2,
            app.thd_c3,
            app.dpll_bw,
            app.anti_standby,
        );
        app.hid.set_volume_cfg(
            app.vol_mode,
            app.max_vol_pct,
            app.startup_vol_pct,
            app.soft_ramp,
        );
        app.hid.set_oled_cfg(
            app.oled_enabled,
            app.oled_timeout_sec,
            app.oled_brightness,
            app.oled_flip_180,
            app.oled_mode,
            app.oled_marquee_speed,
        );
        app.hid.set_button_map(app.btn_map);
        app.flash_dirty = true;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_roundtrip_preserves_settings() {
        let mut app = OpenKs01App::new();
        app.stereo_width_pct = 142;
        app.loudness_pct = 37;
        app.dac_filter = 5;
        app.oled_brightness = 188;
        app.btn_map[2] = 9;
        app.slots[0].name = "TestSlot".to_string();
        app.slots[0].preamp_db = -3.5;
        app.slots[0].bands[0].freq_hz = 123.0;
        app.slots[0].bands[0].gain_db = 4.2;

        let txt = serialize_settings(&app);

        let mut restored = OpenKs01App::new();
        let n = apply_settings_text(&mut restored, &txt).unwrap();
        assert!(n > 80);
        assert_eq!(restored.stereo_width_pct, 142);
        assert_eq!(restored.loudness_pct, 37);
        assert_eq!(restored.dac_filter, 5);
        assert_eq!(restored.oled_brightness, 188);
        assert_eq!(restored.btn_map[2], 9);
        assert_eq!(restored.slots[0].name, "TestSlot");
        assert!((restored.slots[0].preamp_db - (-3.5)).abs() < 0.05);
        assert!((restored.slots[0].bands[0].freq_hz - 123.0).abs() < 0.5);
        assert!((restored.slots[0].bands[0].gain_db - 4.2).abs() < 0.05);
    }
}
