// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use std::f64::consts::PI;

pub const NUM_BANDS: usize = 16;
pub const NUM_SLOTS: usize = 8;

pub const DEF_FREQS: [f32; NUM_BANDS] = [
    32.0, 50.0, 80.0, 125.0, 200.0, 315.0, 500.0, 800.0,
    1250.0, 2000.0, 3150.0, 5000.0, 7000.0, 9000.0, 12000.0, 16000.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BandType {
    Bypass = 0,
    Peak = 1,
    LowShelf = 2,
    HighShelf = 3,
    LowPass = 4,
    HighPass = 5,
}

impl BandType {
    pub const ALL: [Self; 6] = [
        Self::Bypass,
        Self::Peak,
        Self::LowShelf,
        Self::HighShelf,
        Self::LowPass,
        Self::HighPass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bypass => "Bypass",
            Self::Peak => "Peak",
            Self::LowShelf => "LowShelf",
            Self::HighShelf => "HighShelf",
            Self::LowPass => "LowPass",
            Self::HighPass => "HighPass",
        }
    }

    pub fn from_label(s: &str) -> Self {
        match s.trim() {
            "Bypass" => Self::Bypass,
            "LowShelf" => Self::LowShelf,
            "HighShelf" => Self::HighShelf,
            "LowPass" => Self::LowPass,
            "HighPass" => Self::HighPass,
            _ => Self::Peak,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PeqBand {
    pub kind: BandType,
    pub ch: u8, // 0=Both, 1=Left, 2=Right
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone)]
pub struct PresetSlot {
    pub name: String,
    pub preamp_db: f32,
    pub balance_db: f32,
    pub soft_clip: bool,
    pub bands: [PeqBand; NUM_BANDS],
}

pub fn flat_bands() -> [PeqBand; NUM_BANDS] {
    DEF_FREQS.map(|freq_hz| PeqBand {
        kind: BandType::Peak,
        ch: 0,
        freq_hz,
        gain_db: 0.0,
        q: 1.41,
    })
}

pub fn default_slots() -> [PresetSlot; NUM_SLOTS] {
    let mut warm = flat_bands();
    warm[0] = PeqBand { kind: BandType::LowShelf, ch: 0, freq_hz: 85.0, gain_db: 2.5, q: 0.71 };
    warm[3] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 200.0, gain_db: 0.8, q: 0.90 };
    warm[7] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 3200.0, gain_db: -1.0, q: 1.40 };
    warm[9] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 10000.0, gain_db: 0.6, q: 1.00 };

    let mut vocal = flat_bands();
    vocal[3] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 220.0, gain_db: -1.0, q: 0.90 };
    vocal[6] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 1800.0, gain_db: 1.5, q: 1.20 };
    vocal[7] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 3500.0, gain_db: 1.8, q: 1.50 };
    vocal[9] = PeqBand { kind: BandType::HighShelf, ch: 0, freq_hz: 10000.0, gain_db: 1.5, q: 0.71 };

    let mut bass = flat_bands();
    bass[0] = PeqBand { kind: BandType::LowShelf, ch: 0, freq_hz: 95.0, gain_db: 4.0, q: 0.71 };
    bass[4] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 250.0, gain_db: -0.8, q: 1.00 };

    let mut air = flat_bands();
    air[11] = PeqBand { kind: BandType::Peak, ch: 0, freq_hz: 5500.0, gain_db: 1.0, q: 1.50 };
    air[14] = PeqBand { kind: BandType::HighShelf, ch: 0, freq_hz: 11000.0, gain_db: 2.5, q: 0.71 };

    [
        PresetSlot { name: "Slot 1: Flat Ref".into(), preamp_db: 0.0, balance_db: 0.0, soft_clip: true, bands: flat_bands() },
        PresetSlot { name: "Slot 2: Warm Harman".into(), preamp_db: -2.5, balance_db: 0.0, soft_clip: true, bands: warm },
        PresetSlot { name: "Slot 3: Vocal Detail".into(), preamp_db: -2.0, balance_db: 0.0, soft_clip: true, bands: vocal },
        PresetSlot { name: "Slot 4: User Custom".into(), preamp_db: 0.0, balance_db: 0.0, soft_clip: true, bands: flat_bands() },
        PresetSlot { name: "Slot 5: Bass Lift".into(), preamp_db: -4.0, balance_db: 0.0, soft_clip: true, bands: bass },
        PresetSlot { name: "Slot 6: Air Detail".into(), preamp_db: -2.5, balance_db: 0.0, soft_clip: true, bands: air },
        PresetSlot { name: "Slot 7: Studio Neutral".into(), preamp_db: 0.0, balance_db: 0.0, soft_clip: true, bands: flat_bands() },
        PresetSlot { name: "Slot 8: User 2".into(), preamp_db: 0.0, balance_db: 0.0, soft_clip: true, bands: flat_bands() },
    ]
}

pub const BAND_COUNT_CHOICES: [usize; 5] = [3, 5, 7, 10, 16];

pub fn min_bands_for_slot(bands: &[PeqBand; NUM_BANDS]) -> usize {
    let highest = bands
        .iter()
        .enumerate()
        .rev()
        .find(|(_, b)| b.kind != BandType::Bypass && b.gain_db.abs() >= 0.05)
        .map(|(i, _)| i + 1)
        .unwrap_or(1);
    BAND_COUNT_CHOICES
        .into_iter()
        .find(|&n| n >= highest)
        .unwrap_or(NUM_BANDS)
}

fn parse_f32_loose(tok: &str) -> Option<f32> {
    let clean = tok.trim().replace(',', ".");
    clean.parse::<f32>().ok()
}

pub fn parse_equalizer_apo(text: &str) -> Result<(f32, [PeqBand; NUM_BANDS], usize), String> {
    let mut preamp_db = 0.0f32;
    let mut bands = flat_bands();
    let mut idx = 0usize;
    let mut saw_preamp = false;

    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("preamp:") {
            let rest = line[7..].trim();
            if let Some(val) = rest.split_whitespace().next().and_then(parse_f32_loose) {
                preamp_db = val.clamp(-15.0, 6.0);
                saw_preamp = true;
            }
            continue;
        }
        if !lower.starts_with("filter") {
            continue;
        }
        let Some((_, after_colon)) = line.split_once(':') else {
            continue;
        };
        let toks: Vec<&str> = after_colon.split_whitespace().collect();
        if toks.len() < 4 {
            continue;
        }
        if toks[0].eq_ignore_ascii_case("off") {
            continue;
        }
        let start = if toks[0].eq_ignore_ascii_case("on") { 1 } else { 0 };
        if start >= toks.len() {
            continue;
        }
        let kind = match toks[start].to_ascii_uppercase().as_str() {
            "PK" | "PEQ" | "PEAK" => BandType::Peak,
            "LSC" | "LS" | "LSQ" | "LOWSHELF" => BandType::LowShelf,
            "HSC" | "HS" | "HSQ" | "HIGHSHELF" => BandType::HighShelf,
            "LP" | "LPQ" | "LOWPASS" => BandType::LowPass,
            "HP" | "HPQ" | "HIGHPASS" => BandType::HighPass,
            _ => continue,
        };
        let mut freq = None;
        let mut gain = 0.0f32;
        let mut q = 1.41f32;
        let mut t = start + 1;
        while t < toks.len() {
            if toks[t].eq_ignore_ascii_case("fc") && t + 1 < toks.len() {
                freq = parse_f32_loose(toks[t + 1]);
                t += 2;
            } else if toks[t].eq_ignore_ascii_case("gain") && t + 1 < toks.len() {
                if let Some(g) = parse_f32_loose(toks[t + 1]) {
                    gain = g;
                }
                t += 2;
            } else if toks[t].eq_ignore_ascii_case("q") && t + 1 < toks.len() {
                if let Some(qv) = parse_f32_loose(toks[t + 1]) {
                    q = qv;
                }
                t += 2;
            } else {
                t += 1;
            }
        }
        if let Some(f) = freq {
            if idx < NUM_BANDS {
                bands[idx] = PeqBand {
                    kind,
                    ch: 0,
                    freq_hz: f.clamp(20.0, 20_000.0),
                    gain_db: gain.clamp(-15.0, 15.0),
                    q: q.clamp(0.2, 12.0),
                };
                idx += 1;
            }
        }
    }

    if idx == 0 && !saw_preamp {
        return Err("No Equalizer APO / Squiglink filters found.".to_string());
    }
    Ok((preamp_db, bands, idx))
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

fn compute_biquad(b: PeqBand, fs: f64) -> Biquad {
    let gain_noop = matches!(b.kind, BandType::Peak | BandType::LowShelf | BandType::HighShelf)
        && (b.gain_db as f64).abs() < 1e-4;
    if b.kind == BandType::Bypass || gain_noop || (b.freq_hz as f64) >= 0.49 * fs {
        return Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };
    }
    let a = 10.0f64.powf(b.gain_db as f64 / 40.0);
    let w0 = 2.0 * PI * (b.freq_hz as f64) / fs;
    let (sinw, cosw) = w0.sin_cos();
    let alpha = sinw / (2.0 * (b.q as f64).max(0.1));

    let (b0, b1, b2, a0, a1, a2) = match b.kind {
        BandType::Peak => (
            1.0 + alpha * a,
            -2.0 * cosw,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cosw,
            1.0 - alpha / a,
        ),
        BandType::LowShelf => {
            let t = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) - (a - 1.0) * cosw + t),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cosw),
                a * ((a + 1.0) - (a - 1.0) * cosw - t),
                (a + 1.0) + (a - 1.0) * cosw + t,
                -2.0 * ((a - 1.0) + (a + 1.0) * cosw),
                (a + 1.0) + (a - 1.0) * cosw - t,
            )
        }
        BandType::HighShelf => {
            let t = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) + (a - 1.0) * cosw + t),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cosw),
                a * ((a + 1.0) + (a - 1.0) * cosw - t),
                (a + 1.0) - (a - 1.0) * cosw + t,
                2.0 * ((a - 1.0) - (a + 1.0) * cosw),
                (a + 1.0) - (a - 1.0) * cosw - t,
            )
        }
        BandType::LowPass => (
            (1.0 - cosw) * 0.5,
            1.0 - cosw,
            (1.0 - cosw) * 0.5,
            1.0 + alpha,
            -2.0 * cosw,
            1.0 - alpha,
        ),
        BandType::HighPass => (
            (1.0 + cosw) * 0.5,
            -(1.0 + cosw),
            (1.0 + cosw) * 0.5,
            1.0 + alpha,
            -2.0 * cosw,
            1.0 - alpha,
        ),
        BandType::Bypass => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
    };
    Biquad {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

fn biquad_mag_db(bq: Biquad, freq: f64, fs: f64) -> f64 {
    let w = 2.0 * PI * freq / fs;
    let (s1, c1) = w.sin_cos();
    let (s2, c2) = (2.0 * w).sin_cos();
    let num_re = bq.b0 + bq.b1 * c1 + bq.b2 * c2;
    let num_im = -(bq.b1 * s1 + bq.b2 * s2);
    let den_re = 1.0 + bq.a1 * c1 + bq.a2 * c2;
    let den_im = -(bq.a1 * s1 + bq.a2 * s2);
    let mag2 = (num_re * num_re + num_im * num_im) / (den_re * den_re + den_im * den_im).max(1e-18);
    10.0 * mag2.max(1e-18).log10()
}

pub fn total_response_db(bands: &[PeqBand; NUM_BANDS], preamp_db: f32, enabled: bool, freq_hz: f64) -> f64 {
    if !enabled {
        return 0.0;
    }
    let fs = 48_000.0;
    bands
        .iter()
        .fold(preamp_db as f64, |acc, &b| acc + biquad_mag_db(compute_biquad(b, fs), freq_hz, fs))
}

pub fn export_equalizer_apo(bands: &[PeqBand; NUM_BANDS], preamp_db: f32) -> String {
    let mut out = format!("Preamp: {:.1} dB\n", preamp_db);
    for (i, b) in bands.iter().enumerate() {
        let line = match b.kind {
            BandType::Peak if b.gain_db.abs() >= 0.05 => Some(format!(
                "Filter {}: ON PK Fc {} Hz Gain {:.1} dB Q {:.2}\n",
                i + 1, b.freq_hz.round() as u32, b.gain_db, b.q
            )),
            BandType::LowShelf if b.gain_db.abs() >= 0.05 => Some(format!(
                "Filter {}: ON LSC Fc {} Hz Gain {:.1} dB Q {:.2}\n",
                i + 1, b.freq_hz.round() as u32, b.gain_db, b.q
            )),
            BandType::HighShelf if b.gain_db.abs() >= 0.05 => Some(format!(
                "Filter {}: ON HSC Fc {} Hz Gain {:.1} dB Q {:.2}\n",
                i + 1, b.freq_hz.round() as u32, b.gain_db, b.q
            )),
            BandType::LowPass => Some(format!(
                "Filter {}: ON LPQ Fc {} Hz Q {:.2}\n",
                i + 1, b.freq_hz.round() as u32, b.q
            )),
            BandType::HighPass => Some(format!(
                "Filter {}: ON HPQ Fc {} Hz Q {:.2}\n",
                i + 1, b.freq_hz.round() as u32, b.q
            )),
            _ => None,
        };
        if let Some(l) = line {
            out.push_str(&l);
        }
    }
    out
}

pub fn serialize_preset(slot: &PresetSlot) -> String {
    let mut out = format!(
        "name={}\npreamp={:.2}\nbalance={:.2}\nsoft_clip={}\n",
        slot.name.replace('\n', " "),
        slot.preamp_db,
        slot.balance_db,
        if slot.soft_clip { 1 } else { 0 }
    );
    for (i, b) in slot.bands.iter().enumerate() {
        out.push_str(&format!(
            "band={},{},{:.1},{:.2},{:.2},{}\n",
            i,
            b.kind.label(),
            b.freq_hz,
            b.gain_db,
            b.q,
            b.ch.min(2)
        ));
    }
    out
}

pub fn parse_preset(text: &str) -> Option<PresetSlot> {
    let mut slot = PresetSlot {
        name: "Loaded Preset".to_string(),
        preamp_db: 0.0,
        balance_db: 0.0,
        soft_clip: true,
        bands: flat_bands(),
    };
    let mut saw_any = false;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim() {
            "name" => {
                let n = v.trim();
                if !n.is_empty() {
                    slot.name = n.to_string();
                }
                saw_any = true;
            }
            "preamp" => {
                if let Ok(x) = v.trim().parse::<f32>() {
                    slot.preamp_db = x.clamp(-15.0, 6.0);
                    saw_any = true;
                }
            }
            "balance" => {
                if let Ok(x) = v.trim().parse::<f32>() {
                    slot.balance_db = x.clamp(-6.0, 6.0);
                }
            }
            "soft_clip" => {
                slot.soft_clip = v.trim() != "0";
            }
            "band" => {
                let parts: Vec<&str> = v.split(',').collect();
                if parts.len() == 5 || parts.len() == 6 {
                    if let (Ok(idx), Ok(freq), Ok(gain), Ok(q)) = (
                        parts[0].trim().parse::<usize>(),
                        parts[2].trim().parse::<f32>(),
                        parts[3].trim().parse::<f32>(),
                        parts[4].trim().parse::<f32>(),
                    ) {
                        let ch = if parts.len() == 6 {
                            parts[5].trim().parse::<u8>().unwrap_or(0).min(2)
                        } else {
                            0
                        };
                        if idx < NUM_BANDS {
                            slot.bands[idx] = PeqBand {
                                kind: BandType::from_label(parts[1]),
                                ch,
                                freq_hz: freq.clamp(20.0, 20_000.0),
                                gain_db: gain.clamp(-15.0, 15.0),
                                q: q.clamp(0.2, 12.0),
                            };
                            saw_any = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    saw_any.then_some(slot)
}

pub fn export_wavelet_graphic_eq(bands: &[PeqBand; NUM_BANDS], preamp_db: f32) -> String {
    let pairs: Vec<String> = (0..127)
        .map(|i| {
            let f = 20.0 * 1000.0f64.powf(i as f64 / 126.0);
            let g = total_response_db(bands, preamp_db, true, f);
            format!("{:.1} {:.1}", f, g)
        })
        .collect();
    format!("GraphicEQ: {}\n", pairs.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_slots_are_universal() {
        let slots = default_slots();
        let flat_1k = total_response_db(&slots[0].bands, slots[0].preamp_db, true, 1000.0);
        assert!(flat_1k.abs() < 0.01);
        let warm_60 = total_response_db(&slots[1].bands, slots[1].preamp_db, true, 60.0);
        let warm_1k = total_response_db(&slots[1].bands, slots[1].preamp_db, true, 1000.0);
        assert!(warm_60 > warm_1k + 1.5, "expected warm bass lift: warm_60={warm_60}, warm_1k={warm_1k}");
    }

    #[test]
    fn squiglink_apo_import_works() {
        let sample = "\
Preamp: -4.2 dB
Filter 1: ON LSC Fc 105 Hz Gain 3.5 dB Q 0.71
Filter 2: ON PK Fc 250 Hz Gain -1.2 dB Q 1.40
Filter 3: OFF PK Fc 500 Hz Gain 5.0 dB Q 1.00
Filter 4: ON HSC Fc 8000 Hz Gain -2.5 dB Q 0.70
";
        let (pre, bands, count) = parse_equalizer_apo(sample).expect("parse squiglink");
        assert_eq!(count, 3);
        assert!((pre - (-4.2)).abs() < 0.01);
        assert_eq!(bands[0].kind, BandType::LowShelf);
        assert!((bands[0].freq_hz - 105.0).abs() < 0.1);
        assert_eq!(bands[1].kind, BandType::Peak);
        assert_eq!(bands[2].kind, BandType::HighShelf);
        assert_eq!(min_bands_for_slot(&bands), 3);
    }

    #[test]
    fn exports_are_valid() {
        let slots = default_slots();
        let apo = export_equalizer_apo(&slots[1].bands, slots[1].preamp_db);
        assert!(apo.starts_with("Preamp: -2.5 dB"));
        assert!(apo.contains("LSC Fc 85 Hz Gain 2.5 dB"));
        let wav = export_wavelet_graphic_eq(&slots[1].bands, slots[1].preamp_db);
        assert!(wav.starts_with("GraphicEQ: 20.0 "));
        assert_eq!(wav.split(';').count(), 127);

        let text = serialize_preset(&slots[1]);
        let parsed = parse_preset(&text).expect("round-trip preset parse");
        assert_eq!(parsed.name, slots[1].name);
        assert!((parsed.preamp_db - slots[1].preamp_db).abs() < 0.01);
        assert!((parsed.bands[0].freq_hz - 85.0).abs() < 0.5);
    }
}
