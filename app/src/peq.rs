use std::f64::consts::PI;

pub const NUM_BANDS: usize = 10;
pub const NUM_SLOTS: usize = 4;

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
    let freqs = [32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 12000.0];
    freqs.map(|freq_hz| PeqBand {
        kind: BandType::Peak,
        freq_hz,
        gain_db: 0.0,
        q: 1.41,
    })
}

pub fn default_slots() -> [PresetSlot; NUM_SLOTS] {
    let mut s0 = flat_bands();
    s0[0] = PeqBand { kind: BandType::LowShelf, freq_hz: 65.0, gain_db: 2.5, q: 0.71 };
    s0[2] = PeqBand { kind: BandType::Peak, freq_hz: 250.0, gain_db: -0.5, q: 1.20 };
    s0[5] = PeqBand { kind: BandType::Peak, freq_hz: 2200.0, gain_db: 1.5, q: 1.40 };
    s0[6] = PeqBand { kind: BandType::Peak, freq_hz: 4500.0, gain_db: -1.0, q: 2.00 };
    s0[7] = PeqBand { kind: BandType::Peak, freq_hz: 6400.0, gain_db: -1.5, q: 2.50 };
    s0[8] = PeqBand { kind: BandType::Peak, freq_hz: 8000.0, gain_db: -4.5, q: 2.80 };
    s0[9] = PeqBand { kind: BandType::Peak, freq_hz: 10500.0, gain_db: -2.5, q: 3.50 };

    let mut s1 = flat_bands();
    s1[0] = PeqBand { kind: BandType::LowShelf, freq_hz: 80.0, gain_db: 3.5, q: 0.71 };
    s1[2] = PeqBand { kind: BandType::Peak, freq_hz: 250.0, gain_db: -1.5, q: 1.10 };
    s1[5] = PeqBand { kind: BandType::Peak, freq_hz: 2500.0, gain_db: 1.5, q: 1.50 };
    s1[8] = PeqBand { kind: BandType::Peak, freq_hz: 8000.0, gain_db: -5.5, q: 2.50 };
    s1[9] = PeqBand { kind: BandType::Peak, freq_hz: 11500.0, gain_db: -3.0, q: 3.00 };

    [
        PresetSlot {
            name: "Slot 1: KZ PR2 Tame 8kHz".to_string(),
            preamp_db: -3.0,
            balance_db: 0.0,
            soft_clip: true,
            bands: s0,
        },
        PresetSlot {
            name: "Slot 2: KZ PR2 Warm Harman".to_string(),
            preamp_db: -4.0,
            balance_db: 0.0,
            soft_clip: true,
            bands: s1,
        },
        PresetSlot {
            name: "Slot 3: User Custom".to_string(),
            preamp_db: 0.0,
            balance_db: 0.0,
            soft_clip: true,
            bands: flat_bands(),
        },
        PresetSlot {
            name: "Slot 4: Flat Reference".to_string(),
            preamp_db: 0.0,
            balance_db: 0.0,
            soft_clip: false,
            bands: flat_bands(),
        },
    ]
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
            "band={},{},{:.1},{:.2},{:.2}\n",
            i,
            b.kind.label(),
            b.freq_hz,
            b.gain_db,
            b.q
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
                    slot.preamp_db = x.clamp(-12.0, 6.0);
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
                if parts.len() == 5 {
                    if let (Ok(idx), Ok(freq), Ok(gain), Ok(q)) = (
                        parts[0].trim().parse::<usize>(),
                        parts[2].trim().parse::<f32>(),
                        parts[3].trim().parse::<f32>(),
                        parts[4].trim().parse::<f32>(),
                    ) {
                        if idx < NUM_BANDS {
                            slot.bands[idx] = PeqBand {
                                kind: BandType::from_label(parts[1]),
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
    fn kz_pr2_tames_8khz_peak() {
        let slots = default_slots();
        let g8k = total_response_db(&slots[0].bands, slots[0].preamp_db, true, 8000.0);
        let g1k = total_response_db(&slots[0].bands, slots[0].preamp_db, true, 1000.0);
        assert!(g8k < g1k - 4.0, "expected 8kHz attenuation: g8k={g8k}, g1k={g1k}");
    }

    #[test]
    fn exports_are_valid() {
        let slots = default_slots();
        let apo = export_equalizer_apo(&slots[0].bands, slots[0].preamp_db);
        assert!(apo.starts_with("Preamp: -3.0 dB"));
        assert!(apo.contains("Fc 8000 Hz Gain -4.5 dB"));
        let wav = export_wavelet_graphic_eq(&slots[0].bands, slots[0].preamp_db);
        assert!(wav.starts_with("GraphicEQ: 20.0 "));
        assert_eq!(wav.split(';').count(), 127);

        let text = serialize_preset(&slots[0]);
        let parsed = parse_preset(&text).expect("round-trip preset parse");
        assert_eq!(parsed.name, slots[0].name);
        assert!((parsed.preamp_db - slots[0].preamp_db).abs() < 0.01);
        assert!((parsed.bands[8].freq_hz - 8000.0).abs() < 0.5);
        assert!((parsed.bands[8].gain_db - (-4.5)).abs() < 0.05);
    }
}
