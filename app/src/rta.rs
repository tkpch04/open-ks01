// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const RTA_FFT_SIZE: usize = 4096;
pub const RTA_POINTS: usize = 120;
pub const RTA_CURVE_PTS: usize = 240;
pub const RTA_MIN_DB: f32 = -96.0;
pub const RTA_MAX_DB: f32 = 0.0;
pub const RTA_MIN_HZ: f32 = 20.0;
pub const RTA_MAX_HZ: f32 = 20_000.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RtaStatus {
    Stopped,
    Running,
    Unavailable(String),
}

#[derive(Clone, Debug)]
pub struct RtaSnapshot {
    pub status: RtaStatus,
    pub sample_rate_hz: u32,
    pub effective_rate_hz: u32,
    pub bins_db: [f32; RTA_POINTS],
    pub curve_db: [f32; RTA_CURVE_PTS],
    pub silent_ms: u32,
    pub frame_seq: u64,
}

impl Default for RtaSnapshot {
    fn default() -> Self {
        Self {
            status: RtaStatus::Stopped,
            sample_rate_hz: 0,
            effective_rate_hz: 0,
            bins_db: [RTA_MIN_DB; RTA_POINTS],
            curve_db: [RTA_MIN_DB; RTA_CURVE_PTS],
            silent_ms: 0,
            frame_seq: 0,
        }
    }
}

pub struct RtaEngine {
    shared: Arc<Mutex<RtaSnapshot>>,
    stop_flag: Option<Arc<AtomicBool>>,
    worker: Option<JoinHandle<()>>,
    active_endpoint_id: Option<String>,
}

impl RtaEngine {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(RtaSnapshot::default())),
            stop_flag: None,
            worker: None,
            active_endpoint_id: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    pub fn snapshot(&self) -> RtaSnapshot {
        self.shared
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn sync_lifecycle(&mut self, want_run: bool, ks01_endpoint_id: Option<&str>) {
        if !want_run {
            self.stop();
            return;
        }
        let target = ks01_endpoint_id.map(|s| s.to_string());
        if self.worker.is_some() && self.active_endpoint_id == target {
            return;
        }
        self.stop();
        self.active_endpoint_id = target.clone();
        let Some(ep_id) = target else {
            if let Ok(mut g) = self.shared.lock() {
                g.status = RtaStatus::Unavailable("KS01 endpoint not found".to_string());
                g.bins_db = [RTA_MIN_DB; RTA_POINTS];
                g.silent_ms = 0;
            }
            return;
        };

        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let shared_bg = Arc::clone(&self.shared);
        let handle = thread::Builder::new()
            .name("openks01-rta".to_string())
            .spawn(move || {
                #[cfg(windows)]
                win_loopback::run_worker(ep_id, stop_bg, shared_bg);
                #[cfg(not(windows))]
                {
                    let _ = (ep_id, stop_bg);
                    if let Ok(mut g) = shared_bg.lock() {
                        g.status = RtaStatus::Unavailable("Windows WASAPI required".to_string());
                    }
                }
            })
            .ok();
        if let Some(h) = handle {
            self.stop_flag = Some(stop);
            self.worker = Some(h);
        }
    }

    pub fn stop(&mut self) {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        self.active_endpoint_id = None;
        if let Ok(mut g) = self.shared.lock() {
            g.status = RtaStatus::Stopped;
            g.bins_db = [RTA_MIN_DB; RTA_POINTS];
            g.silent_ms = 0;
        }
    }
}

impl Drop for RtaEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Zeroth-order modified Bessel function I0(x) for Kaiser window design.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half_x = 0.5 * x;
    for k in 1..=25 {
        term *= (half_x / (k as f64)).powi(2);
        sum += term;
        if term < 1e-12 * sum {
            break;
        }
    }
    sum
}

/// Designs a symmetric linear-phase Kaiser-windowed sinc low-pass FIR filter.
fn design_kaiser_lpf(taps: usize, fc_norm: f64, beta: f64) -> Vec<f32> {
    let mid = (taps - 1) as f64 * 0.5;
    let inv_i0 = 1.0 / bessel_i0(beta);
    let mut h = vec![0.0_f64; taps];
    let mut sum = 0.0;
    for (i, coeff) in h.iter_mut().enumerate() {
        let n = i as f64 - mid;
        let sinc = if n.abs() < 1e-12 {
            2.0 * fc_norm
        } else {
            let arg = 2.0 * std::f64::consts::PI * fc_norm * n;
            arg.sin() / (std::f64::consts::PI * n)
        };
        let r = (2.0 * i as f64 / (taps - 1) as f64) - 1.0;
        let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) * inv_i0;
        *coeff = sinc * w;
        sum += *coeff;
    }
    h.into_iter().map(|v| (v / sum) as f32).collect()
}

/// Single decimate-by-2 FIR stage (evaluates the FIR only on every 2nd input sample).
struct Decim2Stage {
    taps: Vec<f32>,
    ring: Vec<f32>,
    pos: usize,
    odd: bool,
}

impl Decim2Stage {
    fn new(taps: Vec<f32>) -> Self {
        let n = taps.len();
        Self {
            taps,
            ring: vec![0.0; n],
            pos: 0,
            odd: false,
        }
    }

    #[inline]
    fn push(&mut self, x: f32) -> Option<f32> {
        let n = self.taps.len();
        self.ring[self.pos] = x;
        self.pos = (self.pos + 1) % n;
        self.odd = !self.odd;
        if self.odd {
            return None;
        }
        let mut acc = 0.0_f32;
        let mut idx = self.pos;
        for &c in &self.taps {
            acc += c * self.ring[idx];
            idx += 1;
            if idx == n {
                idx = 0;
            }
        }
        Some(acc)
    }
}

/// Cascaded power-of-2 anti-alias decimator bringing any rate (44.1..384 kHz)
/// cleanly into 44.1 kHz (for 44.1k family) or 48.0 kHz (for 48k family).
pub struct AntiAliasDecimator {
    stages: Vec<Decim2Stage>,
    pub output_fs: u32,
}

impl AntiAliasDecimator {
    pub fn new(input_fs: u32) -> Self {
        let mut fs = input_fs.max(8000);
        let mut stages = Vec::new();
        while fs > 50_000 {
            let next_fs = fs / 2;
            let (taps, fc_hz, beta) = if next_fs <= 50_000 {
                // Final stage (88.2->44.1 or 96->48): steep, flat to 20 kHz, >60 dB stopband
                let fc = if next_fs < 46_000 { 21_100.0 } else { 21_600.0 };
                (143usize, fc, 6.5)
            } else {
                // Upper stages (176.4->88.2, 352.8->176.4, etc.): wide transition, <0.02 dB at 20 kHz
                (31usize, 0.22 * (fs as f64), 6.5)
            };
            let h = design_kaiser_lpf(taps, fc_hz / (fs as f64), beta);
            stages.push(Decim2Stage::new(h));
            fs = next_fs;
        }
        Self {
            stages,
            output_fs: fs,
        }
    }

    #[inline]
    pub fn push(&mut self, mut x: f32) -> Option<f32> {
        for st in &mut self.stages {
            match st.push(x) {
                Some(y) => x = y,
                None => return None,
            }
        }
        Some(x)
    }
}

/// In-place radix-2 Cooley-Tukey FFT (`re.len() == im.len() == power of 2`).
pub fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = -2.0 * PI / (len as f32);
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let mut i = 0usize;
        while i < n {
            let mut w_re = 1.0_f32;
            let mut w_im = 0.0_f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

pub fn rta_point_freq_hz(idx: usize) -> f32 {
    let t = idx as f32 / (RTA_POINTS.saturating_sub(1).max(1)) as f32;
    RTA_MIN_HZ * (RTA_MAX_HZ / RTA_MIN_HZ).powf(t)
}

pub fn rta_curve_freq_hz(idx: usize) -> f32 {
    let t = idx as f32 / (RTA_CURVE_PTS.saturating_sub(1).max(1)) as f32;
    RTA_MIN_HZ * (RTA_MAX_HZ / RTA_MIN_HZ).powf(t)
}

/// Fritsch-Carlson monotone cubic interpolation (PCHIP) on uniform x = 0..N-1.
/// Guarantees zero overshoot between control points.
pub fn monotone_cubic_resample(ys: &[f32; RTA_POINTS]) -> [f32; RTA_CURVE_PTS] {
    let n = RTA_POINTS;
    let mut d = [0.0_f32; RTA_POINTS - 1];
    for i in 0..(n - 1) {
        d[i] = ys[i + 1] - ys[i];
    }
    let mut m = [0.0_f32; RTA_POINTS];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..(n - 1) {
        if d[i - 1] * d[i] <= 0.0 {
            m[i] = 0.0;
        } else {
            m[i] = 2.0 * d[i - 1] * d[i] / (d[i - 1] + d[i]);
        }
    }
    for i in 0..(n - 1) {
        if d[i].abs() < 1e-9 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let a = m[i] / d[i];
            let b = m[i + 1] / d[i];
            let r2 = a * a + b * b;
            if r2 > 9.0 {
                let tau = 3.0 / r2.sqrt();
                m[i] = tau * a * d[i];
                m[i + 1] = tau * b * d[i];
            }
        }
    }

    let mut out = [RTA_MIN_DB; RTA_CURVE_PTS];
    let scale = (n - 1) as f32 / (RTA_CURVE_PTS - 1) as f32;
    for k in 0..RTA_CURVE_PTS {
        let x = k as f32 * scale;
        let i = (x.floor() as usize).min(n - 2);
        let t = (x - i as f32).clamp(0.0, 1.0);
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        let y = h00 * ys[i] + h10 * m[i] + h01 * ys[i + 1] + h11 * m[i + 1];
        out[k] = y.clamp(RTA_MIN_DB, RTA_MAX_DB);
    }
    out
}

pub struct RtaAnalyzer {
    decim: AntiAliasDecimator,
    ring: [f32; RTA_FFT_SIZE],
    ring_pos: usize,
    window: Vec<f32>,
    win_norm: f32,
    re: Vec<f32>,
    im: Vec<f32>,
    pub smooth_db: [f32; RTA_POINTS],
    new_samples: usize,
}

impl RtaAnalyzer {
    pub fn new(input_fs: u32) -> Self {
        let decim = AntiAliasDecimator::new(input_fs);
        let mut window = vec![0.0_f32; RTA_FFT_SIZE];
        let mut sum = 0.0_f32;
        for (i, w) in window.iter_mut().enumerate() {
            let v = 0.5 * (1.0 - (2.0 * PI * i as f32 / (RTA_FFT_SIZE - 1) as f32).cos());
            *w = v;
            sum += v;
        }
        // Coherent gain normalization: a 0 dBFS full-scale sine reads 0.0 dBFS.
        let win_norm = 2.0 / sum.max(1.0);
        Self {
            decim,
            ring: [0.0; RTA_FFT_SIZE],
            ring_pos: 0,
            window,
            win_norm,
            re: vec![0.0; RTA_FFT_SIZE],
            im: vec![0.0; RTA_FFT_SIZE],
            smooth_db: [RTA_MIN_DB; RTA_POINTS],
            new_samples: 0,
        }
    }

    pub fn effective_fs(&self) -> u32 {
        self.decim.output_fs
    }

    pub fn push_input_sample(&mut self, x: f32) {
        if let Some(y) = self.decim.push(x) {
            self.ring[self.ring_pos] = y;
            self.ring_pos = (self.ring_pos + 1) & (RTA_FFT_SIZE - 1);
            self.new_samples += 1;
        }
    }

    pub fn compute_spectrum(&mut self, dt_sec: f32) -> [f32; RTA_POINTS] {
        self.new_samples = 0;
        let mut idx = self.ring_pos;
        for i in 0..RTA_FFT_SIZE {
            self.re[i] = self.ring[idx] * self.window[i];
            self.im[i] = 0.0;
            idx = (idx + 1) & (RTA_FFT_SIZE - 1);
        }
        fft_in_place(&mut self.re, &mut self.im);

        let fs = self.decim.output_fs as f32;
        let bin_hz = fs / (RTA_FFT_SIZE as f32);
        let max_bin = RTA_FFT_SIZE / 2 - 1;
        let scale_sq = self.win_norm * self.win_norm;

        // Fast attack (~15 ms), slower release (~20 dB/s)
        let attack_alpha = 1.0 - (-dt_sec / 0.015).exp();
        let release_drop = 20.0 * dt_sec.max(0.001);

        // 1. Sample FFT power on the log-frequency grid with linear interpolation between
        //    adjacent FFT bins at low frequencies (eliminates flat staircase steps).
        let mut raw_pow = [0.0_f32; RTA_POINTS];
        for i in 0..RTA_POINTS {
            let f_c = rta_point_freq_hz(i);
            let f_lo = if i == 0 {
                RTA_MIN_HZ
            } else {
                (rta_point_freq_hz(i - 1) * f_c).sqrt()
            };
            let f_hi = if i + 1 == RTA_POINTS {
                RTA_MAX_HZ
            } else {
                (f_c * rta_point_freq_hz(i + 1)).sqrt()
            };

            let bf_lo = f_lo / bin_hz;
            let bf_hi = f_hi / bin_hz;
            if (bf_hi - bf_lo) < 1.25 {
                let bf = (f_c / bin_hz).clamp(1.0, (max_bin - 1) as f32);
                let b0 = bf.floor() as usize;
                let frac = bf - b0 as f32;
                let p0 = (self.re[b0] * self.re[b0] + self.im[b0] * self.im[b0]) * scale_sq;
                let p1 = (self.re[b0 + 1] * self.re[b0 + 1] + self.im[b0 + 1] * self.im[b0 + 1]) * scale_sq;
                raw_pow[i] = p0 + (p1 - p0) * frac;
            } else {
                let b_lo = (bf_lo.floor() as usize).clamp(1, max_bin);
                let b_hi = (bf_hi.ceil() as usize).clamp(b_lo, max_bin);
                let mut max_p = 0.0_f32;
                for b in b_lo..=b_hi {
                    let p = (self.re[b] * self.re[b] + self.im[b] * self.im[b]) * scale_sq;
                    if p > max_p {
                        max_p = p;
                    }
                }
                raw_pow[i] = max_p;
            }
        }

        // 2. Apply ~1/12-octave smoothing on linear power values.
        //    120 points over ~9.97 octaves -> ~12 pts/oct -> [0.15, 0.70, 0.15] kernel.
        let mut smooth_pow = [0.0_f32; RTA_POINTS];
        for i in 0..RTA_POINTS {
            let mut wsum = 0.0_f32;
            let mut psum = 0.0_f32;
            let lo = i.saturating_sub(1);
            let hi = (i + 1).min(RTA_POINTS - 1);
            for j in lo..=hi {
                let w = if j == i { 0.70_f32 } else { 0.15_f32 };
                psum += raw_pow[j] * w;
                wsum += w;
            }
            smooth_pow[i] = psum / wsum;
        }

        // 3. Convert to dBFS and apply fast-attack / slower-release ballistics.
        for i in 0..RTA_POINTS {
            let db = if smooth_pow[i] > 1e-12 {
                (10.0 * smooth_pow[i].log10()).clamp(RTA_MIN_DB, RTA_MAX_DB)
            } else {
                RTA_MIN_DB
            };
            let cur = self.smooth_db[i];
            self.smooth_db[i] = if db >= cur {
                cur + (db - cur) * attack_alpha
            } else {
                (cur - release_drop).max(db)
            };
        }
        self.smooth_db
    }
}

#[cfg(windows)]
mod win_loopback {
    use super::*;
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Media::Audio::{
        IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
        WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    };
    use windows::Win32::Media::KernelStreaming::{
        KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE,
    };
    const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: GUID =
        GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    const WAVE_FORMAT_PCM_TAG: u16 = 1;
    const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 3;

    #[derive(Clone, Copy)]
    enum SampleFmt {
        F32,
        I16,
        I24,
        I32,
    }

    pub fn run_worker(
        endpoint_id: String,
        stop: Arc<AtomicBool>,
        shared: Arc<Mutex<RtaSnapshot>>,
    ) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let res = capture_loop(&endpoint_id, &stop, &shared);
            if let Err(msg) = res {
                if !stop.load(Ordering::Relaxed) {
                    if let Ok(mut g) = shared.lock() {
                        g.status = RtaStatus::Unavailable(msg);
                        g.bins_db = [RTA_MIN_DB; RTA_POINTS];
                    }
                }
            }
            CoUninitialize();
        }
    }

    unsafe fn capture_loop(
        endpoint_id: &str,
        stop: &Arc<AtomicBool>,
        shared: &Arc<Mutex<RtaSnapshot>>,
    ) -> Result<(), String> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("IMMDeviceEnumerator failed: {e}"))?;
        let wide: Vec<u16> = endpoint_id.encode_utf16().chain(std::iter::once(0)).collect();
        let dev = enumerator
            .GetDevice(PCWSTR(wide.as_ptr()))
            .map_err(|e| format!("KS01 endpoint unavailable: {e}"))?;
        let client: IAudioClient = dev
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("IAudioClient activate failed: {e}"))?;

        let mix_ptr = client
            .GetMixFormat()
            .map_err(|e| format!("GetMixFormat failed: {e}"))?;
        if mix_ptr.is_null() {
            return Err("Mix format null".to_string());
        }
        let wfx = *mix_ptr;
        let fs = wfx.nSamplesPerSec;
        let channels = (wfx.nChannels as usize).max(1);
        let bits = wfx.wBitsPerSample;
        let fmt = detect_format(mix_ptr, &wfx)?;

        // 40 ms shared-mode loopback buffer (400_000 * 100 ns)
        let init_res = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            400_000,
            0,
            mix_ptr,
            None,
        );
        CoTaskMemFree(Some(mix_ptr as *const _));
        init_res.map_err(|e| format!("Loopback init failed (exclusive mode?): {e}"))?;

        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| format!("IAudioCaptureClient failed: {e}"))?;
        client
            .Start()
            .map_err(|e| format!("Loopback start failed: {e}"))?;

        let mut analyzer = RtaAnalyzer::new(fs);
        if let Ok(mut g) = shared.lock() {
            g.status = RtaStatus::Running;
            g.sample_rate_hz = fs;
            g.effective_rate_hz = analyzer.effective_fs();
            g.silent_ms = 0;
        }

        let mut last_fft = Instant::now();
        let mut last_nonzero = Instant::now();
        let mut frame_seq = 0u64;

        while !stop.load(Ordering::Relaxed) {
            let mut got_any = false;
            loop {
                let pkt_len = match capture.GetNextPacketSize() {
                    Ok(n) => n,
                    Err(e) => {
                        let _ = client.Stop();
                        return Err(format!("Loopback lost: {e}"));
                    }
                };
                if pkt_len == 0 {
                    break;
                }
                let mut data_ptr = std::ptr::null_mut();
                let mut num_frames = 0u32;
                let mut flags = 0u32;
                if let Err(e) = capture.GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None) {
                    let _ = client.Stop();
                    return Err(format!("GetBuffer failed: {e}"));
                }
                got_any = true;
                let is_silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0 || data_ptr.is_null();
                let mut peak = 0.0_f32;
                if is_silent {
                    for _ in 0..num_frames {
                        analyzer.push_input_sample(0.0);
                    }
                } else {
                    let bytes_per_sample = (bits as usize / 8).max(1);
                    let stride = channels * bytes_per_sample;
                    let total_bytes = (num_frames as usize) * stride;
                    let raw = std::slice::from_raw_parts(data_ptr, total_bytes);
                    for f in 0..(num_frames as usize) {
                        let base = f * stride;
                        let mono = decode_mono_frame(raw, base, channels, bytes_per_sample, fmt);
                        let a = mono.abs();
                        if a > peak {
                            peak = a;
                        }
                        analyzer.push_input_sample(mono);
                    }
                }
                let _ = capture.ReleaseBuffer(num_frames);
                if peak > 1e-6 {
                    last_nonzero = Instant::now();
                }
            }

            let now = Instant::now();
            let dt = now.duration_since(last_fft);
            if dt >= Duration::from_millis(33) {
                last_fft = now;
                let bins = analyzer.compute_spectrum(dt.as_secs_f32());
                let curve = monotone_cubic_resample(&bins);
                frame_seq += 1;
                let silent_ms = now.duration_since(last_nonzero).as_millis().min(u32::MAX as u128) as u32;
                if let Ok(mut g) = shared.lock() {
                    g.status = RtaStatus::Running;
                    g.sample_rate_hz = fs;
                    g.effective_rate_hz = analyzer.effective_fs();
                    g.bins_db = bins;
                    g.curve_db = curve;
                    g.silent_ms = silent_ms;
                    g.frame_seq = frame_seq;
                }
            }
            if !got_any {
                thread::sleep(Duration::from_millis(8));
            }
        }

        let _ = client.Stop();
        Ok(())
    }

    unsafe fn detect_format(mix_ptr: *const WAVEFORMATEX, wfx: &WAVEFORMATEX) -> Result<SampleFmt, String> {
        let tag = wfx.wFormatTag;
        let bits = wfx.wBitsPerSample;
        if tag == WAVE_FORMAT_IEEE_FLOAT_TAG && bits == 32 {
            return Ok(SampleFmt::F32);
        }
        if tag == WAVE_FORMAT_PCM_TAG {
            return match bits {
                16 => Ok(SampleFmt::I16),
                24 => Ok(SampleFmt::I24),
                32 => Ok(SampleFmt::I32),
                _ => Err(format!("Unsupported PCM bit depth: {bits}")),
            };
        }
        if tag as u32 == WAVE_FORMAT_EXTENSIBLE {
            let ext = &*(mix_ptr as *const WAVEFORMATEXTENSIBLE);
            let sub = ext.SubFormat;
            if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && bits == 32 {
                return Ok(SampleFmt::F32);
            }
            if sub == KSDATAFORMAT_SUBTYPE_PCM {
                return match bits {
                    16 => Ok(SampleFmt::I16),
                    24 => Ok(SampleFmt::I24),
                    32 => Ok(SampleFmt::I32),
                    _ => Err(format!("Unsupported extensible PCM bit depth: {bits}")),
                };
            }
        }
        Err(format!("Unsupported WASAPI format tag {tag} / {bits}-bit"))
    }

    #[inline]
    fn decode_sample(raw: &[u8], off: usize, fmt: SampleFmt) -> f32 {
        match fmt {
            SampleFmt::F32 => f32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]),
            SampleFmt::I16 => i16::from_le_bytes([raw[off], raw[off + 1]]) as f32 / 32768.0,
            SampleFmt::I24 => {
                let b0 = raw[off] as i32;
                let b1 = (raw[off + 1] as i32) << 8;
                let b2 = ((raw[off + 2] as i8) as i32) << 16;
                (b0 | b1 | b2) as f32 / 8_388_608.0
            }
            SampleFmt::I32 => {
                i32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]) as f32
                    / 2_147_483_648.0
            }
        }
    }

    #[inline]
    fn decode_mono_frame(
        raw: &[u8],
        base: usize,
        channels: usize,
        bytes_per_sample: usize,
        fmt: SampleFmt,
    ) -> f32 {
        if channels >= 2 {
            let l = decode_sample(raw, base, fmt);
            let r = decode_sample(raw, base + bytes_per_sample, fmt);
            0.5 * (l + r)
        } else {
            decode_sample(raw, base, fmt)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_tone_db(input_fs: u32, tone_hz: f32) -> (f32, [f32; RTA_POINTS]) {
        let mut a = RtaAnalyzer::new(input_fs);
        // Feed ~180 ms of pure sine so FIR + 4096-pt ring settle completely
        let total_samples = ((input_fs as f64) * 0.18) as usize;
        let w = 2.0 * std::f64::consts::PI * (tone_hz as f64) / (input_fs as f64);
        for n in 0..total_samples {
            a.push_input_sample((w * n as f64).sin() as f32);
        }
        // Multiple steps so attack reaches steady state
        let mut bins = [RTA_MIN_DB; RTA_POINTS];
        for _ in 0..8 {
            bins = a.compute_spectrum(0.05);
        }
        let peak = bins.iter().copied().fold(RTA_MIN_DB, f32::max);
        (peak, bins)
    }

    #[test]
    fn resolution_is_consistent_across_all_rates() {
        for &fs in &[44_100u32, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000] {
            let a = RtaAnalyzer::new(fs);
            let bin_hz = a.effective_fs() as f32 / RTA_FFT_SIZE as f32;
            assert!(
                (10.5..=12.0).contains(&bin_hz),
                "fs={fs} gave inconsistent bin_hz={bin_hz}"
            );
        }
    }

    fn measure_decimator_rms_db(input_fs: u32, tone_hz: f32) -> f32 {
        let mut d = AntiAliasDecimator::new(input_fs);
        let total = ((input_fs as f64) * 0.08) as usize;
        let skip = total / 2;
        let w = 2.0 * std::f64::consts::PI * (tone_hz as f64) / (input_fs as f64);
        let mut sum_sq = 0.0_f64;
        let mut count = 0usize;
        for n in 0..total {
            if let Some(y) = d.push((w * n as f64).sin() as f32) {
                if n >= skip {
                    sum_sq += (y as f64) * (y as f64);
                    count += 1;
                }
            }
        }
        // Full-scale sine has RMS = 1/sqrt(2), so 2 * mean(y^2) == 1.0 (0 dBFS)
        let p = (2.0 * sum_sq / (count.max(1) as f64)).max(1e-12);
        (10.0 * p.log10()) as f32
    }

    #[test]
    fn anti_alias_is_flat_up_to_20khz() {
        for &fs in &[44_100u32, 88_200, 176_400, 384_000] {
            let ref_db = measure_decimator_rms_db(fs, 1000.0);
            assert!(
                ref_db.abs() < 0.2,
                "1 kHz ref at {fs} Hz should be near 0 dBFS, got {ref_db:.2}"
            );
            for &tone in &[100.0_f32, 10_000.0, 18_000.0, 19_500.0, 20_000.0] {
                let db = measure_decimator_rms_db(fs, tone);
                let diff = (db - ref_db).abs();
                assert!(
                    diff < 0.5,
                    "flatness failed at fs={fs} Hz, tone={tone} Hz: {db:.2} vs ref {ref_db:.2} dB (diff={diff:.2})"
                );
            }
        }
    }

    #[test]
    fn anti_alias_rejects_out_of_band_signals() {
        // Frequencies above fs_eff/2 that would alias into 20 Hz..20 kHz without filtering
        let cases = [
            (88_200u32, 30_000.0_f32),
            (88_200, 38_000.0),
            (96_000, 32_000.0),
            (176_400, 30_000.0),
            (176_400, 75_000.0),
            (384_000, 30_000.0),
            (384_000, 120_000.0),
        ];
        for (fs, oob_hz) in cases {
            let (peak_db, _) = measure_tone_db(fs, oob_hz);
            assert!(
                peak_db < -55.0,
                "aliasing leak at fs={fs} Hz, tone={oob_hz} Hz: peak={peak_db:.1} dBFS (expected < -55 dBFS)"
            );
        }
    }

    #[test]
    fn ballistics_have_fast_attack_and_slower_release() {
        let mut a = RtaAnalyzer::new(48_000);
        let w = 2.0 * std::f64::consts::PI * 1000.0 / 48_000.0;
        for n in 0..8192 {
            a.push_input_sample((w * n as f64).sin() as f32);
        }
        let after_attack = a.compute_spectrum(0.033);
        let pk_idx = after_attack
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!(after_attack[pk_idx] > -15.0, "fast attack should rise quickly");

        // Feed silence
        for _ in 0..8192 {
            a.push_input_sample(0.0);
        }
        let after_rel = a.compute_spectrum(0.033);
        let drop = after_attack[pk_idx] - after_rel[pk_idx];
        assert!(
            drop > 0.2 && drop < 2.0,
            "slower release over 33 ms should drop ~0.66 dB, got {drop:.2} dB"
        );
    }

    #[test]
    fn single_tone_peaks_at_right_frequency_after_smoothing() {
        for &tone in &[100.0_f32, 1000.0, 10_000.0] {
            let (_, bins) = measure_tone_db(48_000, tone);
            let curve = monotone_cubic_resample(&bins);
            let (pk_idx, &pk_val) = curve
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            let pk_hz = rta_curve_freq_hz(pk_idx);
            let ratio = (pk_hz / tone).max(tone / pk_hz);
            assert!(
                ratio < 1.07,
                "tone={tone} Hz peaked at {pk_hz:.1} Hz (ratio={ratio:.3}, val={pk_val:.1} dBFS)"
            );
            // Monotone cubic must not overshoot the max control point
            let max_bin = bins.iter().copied().fold(RTA_MIN_DB, f32::max);
            assert!(pk_val <= max_bin + 1e-4, "monotone cubic overshot: {pk_val} > {max_bin}");
        }
    }
}
