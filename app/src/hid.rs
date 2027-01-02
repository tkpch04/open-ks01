// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::peq::PeqBand;
use hidapi::{HidApi, HidDevice};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const HID_REPORT_ID: u8 = 0x01;

pub const CMD_GET_STATUS: u8 = 0x01;
pub const CMD_SET_PEQ_BAND: u8 = 0x02;
pub const CMD_GET_PEQ_BAND: u8 = 0x03;
pub const CMD_SET_PREAMP_DSP: u8 = 0x04;
pub const CMD_SET_DAC_ADVANCED: u8 = 0x05;
pub const CMD_SET_VOLUME_CFG: u8 = 0x06;
pub const CMD_SET_OLED_CFG: u8 = 0x07;
pub const CMD_SAVE_TO_FLASH: u8 = 0x08;
pub const CMD_SWITCH_PRESET_SLOT: u8 = 0x09;
pub const CMD_SET_BUTTON_MAP: u8 = 0x0A;
pub const CMD_FACTORY_RESET: u8 = 0x0B;
pub const CMD_SET_NOW_PLAYING: u8 = 0x0C;
pub const CMD_SET_HW_VOLUME: u8 = 0x0D;
pub const CMD_GET_EXT_STATUS: u8 = 0x0E;
pub const CMD_SET_EXT_DSP: u8 = 0x0F;
pub const CMD_SET_SLOT_NAME: u8 = 0x10;
pub const CMD_GET_LIVE_METERS: u8 = 0x11;
pub const CMD_SET_CUSTOM_ART_CHUNK: u8 = 0x12;
pub const CMD_COMMIT_CUSTOM_ART: u8 = 0x13;
pub const CMD_SET_TIME: u8 = 0x14;
pub const CMD_SET_WIDGETS: u8 = 0x15;
pub const CMD_SET_SPATIAL_DSP: u8 = 0x16;
pub const CMD_GET_SPATIAL_DSP: u8 = 0x17;
pub const CMD_SET_COMP_DSP: u8 = 0x18;
pub const CMD_GET_COMP_DSP: u8 = 0x19;
pub const CMD_SET_FX_DSP: u8 = 0x1A;
pub const CMD_GET_FX_DSP: u8 = 0x1B;
pub const CMD_REBOOT_BOOTLOADER: u8 = 0x7F;

pub fn local_hms() -> (u8, u8, u8) {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            dow: u16,
            day: u16,
            hour: u16,
            min: u16,
            sec: u16,
            ms: u16,
        }
        extern "system" {
            fn GetLocalTime(lp: *mut SystemTime);
        }
        let mut st = SystemTime::default();
        unsafe { GetLocalTime(&mut st) };
        (st.hour as u8, st.min as u8, st.sec as u8)
    }
    #[cfg(not(windows))]
    {
        (12, 0, 0)
    }
}

#[derive(Debug, Clone)]
pub struct LiveMeters {
    pub level_valid: bool,
    pub level_dsd: bool,
    pub level_clip: bool,
    pub peak_lr: Option<(f32, f32)>,
    pub spec_valid: bool,
    pub spec_db: [f32; 48],
    pub usb_rx_frames: u32,
    pub comp_gr_db: f32,
    pub stereo_corr: f32,
    pub deess_gr_db: f32,
}

#[derive(Debug, Clone)]
pub struct ExtStatus {
    pub fw_version: u8,
    pub stereo_width_pct: u8,
    pub loudness_pct: u8,
    pub rate_profile_en: bool,
    pub prof_filter: [u8; 3],
    pub prof_dpll: [u8; 3],
    pub active_slot_name: String,
    pub dsp_load_avg_pct: Option<f32>,
    pub dsp_load_peak_pct: Option<f32>,
    pub dsp_load_peak_frames: Option<u16>,
    pub timing_us: Option<[u16; 4]>,
    pub thermal_flags: u8,
    pub bit_depth: u8,
    pub level_valid: bool,
    pub level_dsd: bool,
    pub level_clip: bool,
    pub level_peak_lr: Option<(f32, f32)>,
}

#[derive(Debug, Clone)]
pub struct DeviceStatus {
    pub sample_rate_hz: u32,
    pub is_dsd: bool,
    pub is_muted: bool,
    pub peq_enabled: bool,
    pub preamp_db: f32,
    pub balance_db: f32,
    pub soft_clip: bool,
    pub vol_pct: u8,
    pub dac_filter: u8,
    pub vol_mode: u8,
    pub max_vol_pct: u8,
    pub startup_vol_pct: u8,
    pub oled_enabled: bool,
    pub oled_timeout_sec: u8,
    pub oled_brightness: u8,
    pub oled_flip_180: bool,
    pub active_slot: usize,
    pub dpll_bw: u8,
    pub anti_standby: bool,
    pub soft_ramp: bool,
    pub dac_chip_id: u8,
    pub temp_c: Option<i8>,
    pub usb_rx_frames: u32,
    pub last_atten: u8,
    pub overrun_count: u32,
    pub underrun_count: u32,
    pub oled_mode: u8,
    pub oled_marquee_speed: u8,
    pub btn_map: [u8; 8],
    pub auto_headroom: bool,
    pub crossfeed: u8,
    pub auto_trim_db: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct HidEntry {
    pub path: CString,
    pub vid: u16,
    pub pid: u16,
    pub manufacturer: String,
    pub product: String,
    pub usage_page: u16,
    pub is_ks01_candidate: bool,
    pub is_nxp_sdp: bool,
}

pub struct Ks01HidClient {
    api: Option<HidApi>,
    device: Option<Arc<Mutex<HidDevice>>>,
    live_stop: Option<Arc<AtomicBool>>,
    live_want: Arc<AtomicBool>,
    live_latest: Arc<Mutex<Option<LiveMeters>>>,
    pub connected_label: Option<String>,
    pub scanned_devices: Vec<HidEntry>,
    pub last_status: String,
}

fn drain_dev(dev: &HidDevice) {
    let mut junk = [0u8; 64];
    for _ in 0..32 {
        match dev.read_timeout(&mut junk, 0) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
}

fn read_matching_dev(
    dev: &HidDevice,
    expected_cmd: u8,
    min_payload: usize,
    timeout_ms: i32,
) -> Option<([u8; 64], usize, usize)> {
    let mut resp = [0u8; 64];
    for _ in 0..8 {
        let n = dev.read_timeout(&mut resp, timeout_ms).ok()?;
        if n == 0 {
            return None;
        }
        let off = if resp[0] == HID_REPORT_ID { 1 } else { 0 };
        if n >= off + min_payload && resp[off] == expected_cmd {
            if resp[off + 1] != 0 {
                return None;
            }
            return Some((resp, off, n));
        }
    }
    None
}

fn query_live_meters_dev(dev: &HidDevice) -> Option<LiveMeters> {
    let mut pkt = [0u8; 64];
    pkt[0] = HID_REPORT_ID;
    pkt[1] = CMD_GET_LIVE_METERS;
    drain_dev(dev);
    dev.write(&pkt).ok()?;
    let (resp, off, n) = read_matching_dev(dev, CMD_GET_LIVE_METERS, 60, 20)?;
    let r = &resp[off..];
    if n < off + 60 {
        return None;
    }
    let flags = r[6];
    let level_valid = (flags & 0x01) != 0;
    let level_dsd = level_valid && (flags & 0x02) != 0;
    let level_clip = level_valid && (flags & 0x04) != 0;
    let spec_valid = level_valid && !level_dsd && (flags & 0x08) != 0 && r[7] == 48;
    let peak_lr = if level_valid && !level_dsd {
        let pl = u16::from_le_bytes([r[2], r[3]]) as f32 / 65535.0;
        let pr = u16::from_le_bytes([r[4], r[5]]) as f32 / 65535.0;
        Some((pl, pr))
    } else {
        None
    };
    let mut spec_db = [-96.0_f32; 48];
    if spec_valid {
        for i in 0..48 {
            spec_db[i] = -96.0 + (r[8 + i] as f32) * (96.0 / 255.0);
        }
    }
    let usb_rx_frames = u32::from_le_bytes([r[56], r[57], r[58], r[59]]);
    let comp_gr_db = if n >= off + 61 { r[60] as f32 / 10.0 } else { 0.0 };
    let stereo_corr = if n >= off + 62 { ((r[61] as i8) as f32 / 100.0).clamp(-1.0, 1.0) } else { 1.0 };
    let deess_gr_db = if n >= off + 63 { r[62] as f32 / 10.0 } else { 0.0 };
    Some(LiveMeters {
        level_valid,
        level_dsd,
        level_clip,
        peak_lr,
        spec_valid,
        spec_db,
        usb_rx_frames,
        comp_gr_db,
        stereo_corr,
        deess_gr_db,
    })
}

impl Ks01HidClient {
    pub fn new() -> Self {
        let mut client = Self {
            api: HidApi::new().ok(),
            device: None,
            live_stop: None,
            live_want: Arc::new(AtomicBool::new(false)),
            live_latest: Arc::new(Mutex::new(None)),
            connected_label: None,
            scanned_devices: Vec::new(),
            last_status: "Demo Mode (no OpenKS01 HID device open)".to_string(),
        };
        client.scan_devices();
        // Auto-connect to OpenKS01 Vendor Control HID (1209:4B53 UsagePage 0xFF00) if present
        if let Some(d) = client
            .scanned_devices
            .iter()
            .find(|d| d.vid == 0x1209 && d.pid == 0x4B53 && d.usage_page == 0xFF00)
            .cloned()
        {
            client.connect_entry(&d);
        }
        client
    }

    pub fn is_connected(&self) -> bool {
        self.device.is_some()
    }

    pub fn scan_devices(&mut self) {
        self.scanned_devices.clear();
        let Some(api) = &mut self.api else {
            self.last_status = "HID subsystem unavailable".to_string();
            return;
        };
        let _ = api.refresh_devices();
        for info in api.device_list() {
            let mfg = info.manufacturer_string().unwrap_or("").to_string();
            let prod = info.product_string().unwrap_or("").to_string();
            let hay = format!("{mfg} {prod}").to_ascii_lowercase();
            let is_nxp_sdp =
                info.vendor_id() == 0x1FC9 && matches!(info.product_id(), 0x0130 | 0x0135);
            let is_ks01_vid = info.vendor_id() == 0x20B1 && info.product_id() == 0x0008;
            let is_openks01 = (is_ks01_vid
                || (info.vendor_id() == 0x1209 && info.product_id() == 0x4B53))
                && info.usage_page() == 0xFF00;
            let is_ks01 = is_nxp_sdp
                || is_ks01_vid
                || is_openks01
                || hay.contains("ks01")
                || hay.contains("openks01")
                || hay.contains("hifi dsd")
                || hay.contains("xmos")
                || hay.contains("faudio")
                || hay.contains("eros");
            self.scanned_devices.push(HidEntry {
                path: info.path().to_owned(),
                vid: info.vendor_id(),
                pid: info.product_id(),
                manufacturer: mfg,
                product: prod,
                usage_page: info.usage_page(),
                is_ks01_candidate: is_ks01,
                is_nxp_sdp,
            });
        }
        self.scanned_devices.sort_by_key(|d| {
            (
                !(d.is_ks01_candidate && d.usage_page == 0xFF00),
                !d.is_ks01_candidate,
                d.vid,
                d.pid,
            )
        });
    }

    pub fn connect_entry(&mut self, entry: &HidEntry) {
        self.stop_live_thread();
        let Some(api) = &self.api else { return };
        let label = if entry.product.is_empty() {
            "HID"
        } else {
            &entry.product
        };
        match api.open_path(&entry.path) {
            Ok(dev) => {
                let dev_arc = Arc::new(Mutex::new(dev));
                let stop = Arc::new(AtomicBool::new(false));
                let stop_bg = Arc::clone(&stop);
                let want_bg = Arc::clone(&self.live_want);
                let latest_bg = Arc::clone(&self.live_latest);
                let dev_bg = Arc::clone(&dev_arc);
                let _ = thread::Builder::new()
                    .name("openks01-live-hid".to_string())
                    .spawn(move || {
                        while !stop_bg.load(Ordering::Relaxed) {
                            if !want_bg.load(Ordering::Relaxed) {
                                thread::sleep(Duration::from_millis(40));
                                continue;
                            }
                            if let Ok(guard) = dev_bg.try_lock() {
                                if let Some(lm) = query_live_meters_dev(&guard) {
                                    if let Ok(mut slot) = latest_bg.lock() {
                                        *slot = Some(lm);
                                    }
                                }
                            }
                            thread::sleep(Duration::from_millis(8));
                        }
                    });
                self.device = Some(dev_arc);
                self.live_stop = Some(stop);
                self.connected_label = Some(format!(
                    "{label} ({:04X}:{:04X} 0x{:04X})",
                    entry.vid, entry.pid, entry.usage_page
                ));
                self.last_status = format!(
                    "Connected to {label} ({:04X}:{:04X} UsagePg 0x{:04X})",
                    entry.vid, entry.pid, entry.usage_page
                );
            }
            Err(e) => {
                self.last_status =
                    format!("Open failed ({:04X}:{:04X}): {e}", entry.vid, entry.pid);
            }
        }
    }

    fn stop_live_thread(&mut self) {
        if let Some(stop) = self.live_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Ok(mut slot) = self.live_latest.lock() {
            *slot = None;
        }
    }

    pub fn set_live_poll_wanted(&self, wanted: bool) {
        self.live_want.store(wanted, Ordering::Relaxed);
    }

    pub fn take_latest_live_meters(&self) -> Option<LiveMeters> {
        self.live_latest.lock().ok()?.take()
    }

    pub fn try_auto_reconnect(&mut self) -> bool {
        if self.device.is_some() {
            return false;
        }
        self.scan_devices();
        if let Some(d) = self
            .scanned_devices
            .iter()
            .find(|d| d.vid == 0x1209 && d.pid == 0x4B53 && d.usage_page == 0xFF00)
            .cloned()
        {
            self.connect_entry(&d);
            return self.device.is_some();
        }
        false
    }

    pub fn disconnect(&mut self) {
        self.stop_live_thread();
        self.device = None;
        self.connected_label = None;
        self.last_status = "Disconnected (waiting for KS01...)".to_string();
    }

    fn send_packet(&mut self, payload: &[u8; 63]) {
        let mut failed = false;
        if let Some(dev_arc) = &self.device {
            if let Ok(dev) = dev_arc.lock() {
                let mut pkt = [0u8; 64];
                pkt[0] = HID_REPORT_ID;
                pkt[1..].copy_from_slice(payload);
                match dev.write(&pkt) {
                    Ok(_) => self.last_status = format!("TX cmd 0x{:02X} OK", payload[0]),
                    Err(e) => {
                        self.last_status =
                            format!("Disconnected (TX 0x{:02X} err: {e})", payload[0]);
                        failed = true;
                    }
                }
            }
        }
        if failed {
            self.stop_live_thread();
            self.device = None;
            self.connected_label = None;
        }
    }

    pub fn set_peq_band(&mut self, idx: usize, band: PeqBand) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_PEQ_BAND;
        p[1] = idx as u8;
        p[2] = band.kind as u8;
        p[3..5].copy_from_slice(&(band.freq_hz.round() as u16).to_le_bytes());
        p[5..7].copy_from_slice(&((band.gain_db * 10.0).round() as i16).to_le_bytes());
        p[7..9].copy_from_slice(&((band.q * 100.0).round() as u16).to_le_bytes());
        p[9] = band.ch.min(4);
        self.send_packet(&p);
    }

    pub fn set_spatial_dsp(
        &mut self,
        xfeed_feed_pct: u8,
        xfeed_cutoff_hz: u16,
        phase_flags: u8,
        mono_maker_hz: u8,
        delay_l_x10: u8,
        delay_r_x10: u8,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_SPATIAL_DSP;
        p[1] = xfeed_feed_pct.min(100);
        p[2..4].copy_from_slice(&xfeed_cutoff_hz.clamp(300, 1200).to_le_bytes());
        p[4] = phase_flags & 0x03;
        p[5] = if mono_maker_hz == 0 { 0 } else { mono_maker_hz.clamp(40, 250) };
        p[6] = delay_l_x10.min(20);
        p[7] = delay_r_x10.min(20);
        self.send_packet(&p);
    }

    pub fn get_spatial_dsp(&mut self) -> Option<(u8, u16, u8, u8, u8, u8)> {
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_GET_SPATIAL_DSP;
        let (resp, off, _n) = {
            let dev = self.device.as_ref()?.lock().ok()?;
            drain_dev(&dev);
            dev.write(&pkt).ok()?;
            read_matching_dev(&dev, CMD_GET_SPATIAL_DSP, 9, 120)?
        };
        let r = &resp[off..];
        let feed = r[2].min(100);
        let fc = u16::from_le_bytes([r[3], r[4]]).clamp(300, 1200);
        let ph = r[5] & 0x03;
        let mm = if r[6] == 0 { 0 } else { r[6].clamp(40, 250) };
        let dl = r[7].min(20);
        let dr = r[8].min(20);
        Some((feed, fc, ph, mm, dl, dr))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_comp_dsp(
        &mut self,
        enabled: bool,
        thresh_x10: i16,
        ratio_x10: u8,
        attack_ms: u8,
        release_ms: u16,
        knee_db: u8,
        makeup_x10: u8,
        limiter_ceil_x10: i8,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_COMP_DSP;
        p[1] = u8::from(enabled);
        p[2..4].copy_from_slice(&thresh_x10.clamp(-400, 0).to_le_bytes());
        p[4] = ratio_x10.clamp(10, 200);
        p[5] = attack_ms.clamp(1, 100);
        p[6..8].copy_from_slice(&release_ms.clamp(20, 500).to_le_bytes());
        p[8] = knee_db.min(12);
        p[9] = makeup_x10.min(180);
        p[10] = limiter_ceil_x10.clamp(-60, 0) as u8;
        self.send_packet(&p);
    }

    pub fn get_comp_dsp(&mut self) -> Option<(bool, i16, u8, u8, u16, u8, u8, i8, f32)> {
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_GET_COMP_DSP;
        let (resp, off, _n) = {
            let dev = self.device.as_ref()?.lock().ok()?;
            drain_dev(&dev);
            dev.write(&pkt).ok()?;
            read_matching_dev(&dev, CMD_GET_COMP_DSP, 13, 120)?
        };
        let r = &resp[off..];
        let en = r[2] != 0;
        let th = i16::from_le_bytes([r[3], r[4]]).clamp(-400, 0);
        let rat = r[5].clamp(10, 200);
        let atk = r[6].clamp(1, 100);
        let rel = u16::from_le_bytes([r[7], r[8]]).clamp(20, 500);
        let knee = r[9].min(12);
        let mk = r[10].min(180);
        let ceil = (r[11] as i8).clamp(-60, 0);
        let gr_db = r[12] as f32 / 10.0;
        Some((en, th, rat, atk, rel, knee, mk, ceil, gr_db))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_fx_dsp(
        &mut self,
        color_mode: u8,
        color_drive_pct: u8,
        color_mix_pct: u8,
        deess_enabled: bool,
        deess_freq_hz: u16,
        deess_thresh_x10: i16,
        deess_max_cut_x10: u8,
        deess_q_x100: u16,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_FX_DSP;
        p[1] = color_mode.min(2);
        p[2] = color_drive_pct.min(100);
        p[3] = color_mix_pct.min(100);
        p[4] = u8::from(deess_enabled);
        p[5..7].copy_from_slice(&deess_freq_hz.clamp(100, 16000).to_le_bytes());
        p[7..9].copy_from_slice(&deess_thresh_x10.clamp(-400, 0).to_le_bytes());
        p[9] = deess_max_cut_x10.min(120);
        p[10..12].copy_from_slice(&deess_q_x100.clamp(50, 600).to_le_bytes());
        self.send_packet(&p);
    }

    pub fn get_fx_dsp(&mut self) -> Option<(u8, u8, u8, bool, u16, i16, u8, u16)> {
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_GET_FX_DSP;
        let (resp, off, _n) = {
            let dev = self.device.as_ref()?.lock().ok()?;
            drain_dev(&dev);
            dev.write(&pkt).ok()?;
            read_matching_dev(&dev, CMD_GET_FX_DSP, 13, 120)?
        };
        let r = &resp[off..];
        let cm = r[2].min(2);
        let cd = r[3].min(100);
        let cx = r[4].min(100);
        let de = r[5] != 0;
        let df = u16::from_le_bytes([r[6], r[7]]).clamp(100, 16000);
        let dt = i16::from_le_bytes([r[8], r[9]]).clamp(-400, 0);
        let dc = r[10].min(120);
        let dq = u16::from_le_bytes([r[11], r[12]]).clamp(50, 600);
        Some((cm, cd, cx, de, df, dt, dc, dq))
    }

    pub fn set_ext_dsp(
        &mut self,
        stereo_width_pct: u8,
        loudness_pct: u8,
        rate_profile_en: bool,
        prof_filter: [u8; 3],
        prof_dpll: [u8; 3],
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_EXT_DSP;
        p[1] = stereo_width_pct.min(200);
        p[2] = loudness_pct.min(100);
        p[3] = u8::from(rate_profile_en);
        for t in 0..3 {
            p[4 + t] = prof_filter[t].min(6);
            p[7 + t] = prof_dpll[t].min(15);
        }
        self.send_packet(&p);
    }

    pub fn set_slot_name(&mut self, slot: usize, name: &str) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_SLOT_NAME;
        p[1] = slot as u8;
        let bytes = name.as_bytes();
        let n = bytes.len().min(15);
        p[2..2 + n].copy_from_slice(&bytes[..n]);
        self.send_packet(&p);
    }

    pub fn get_ext_status(&mut self) -> Option<ExtStatus> {
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_GET_EXT_STATUS;
        let (resp, off, n) = {
            let dev = self.device.as_ref()?.lock().ok()?;
            drain_dev(&dev);
            dev.write(&pkt).ok()?;
            read_matching_dev(&dev, CMD_GET_EXT_STATUS, 32, 120)?
        };
        let r = &resp[off..];
        let name_end = r[16..32].iter().position(|&b| b == 0).unwrap_or(16);
        let active_slot_name = String::from_utf8_lossy(&r[16..16 + name_end])
            .trim()
            .to_string();
        let has_dsp_load = (r[5] & 0x40) != 0 && n >= off + 36;
        let (dsp_load_avg_pct, dsp_load_peak_pct) = if has_dsp_load {
            let avg_pm = u16::from_le_bytes([r[32], r[33]]);
            let peak_pm = u16::from_le_bytes([r[34], r[35]]);
            (Some(avg_pm as f32 / 10.0), Some(peak_pm as f32 / 10.0))
        } else {
            (None, None)
        };
        let has_timing = (r[5] & 0x80) != 0 && n >= off + 44;
        let timing_us = if has_timing {
            Some([
                u16::from_le_bytes([r[36], r[37]]),
                u16::from_le_bytes([r[38], r[39]]),
                u16::from_le_bytes([r[40], r[41]]),
                u16::from_le_bytes([r[42], r[43]]),
            ])
        } else {
            None
        };
        let dsp_load_peak_frames = if (r[5] & 0x80) != 0 && n >= off + 46 {
            Some(u16::from_le_bytes([r[44], r[45]]))
        } else {
            None
        };
        let thermal_flags = if r[2] >= 49 && n >= off + 47 {
            r[46]
        } else {
            0
        };
        let bit_depth = if r[2] >= 51 && n >= off + 53 {
            match r[52] {
                1 | 16 | 24 | 32 => r[52],
                _ => 32,
            }
        } else {
            32
        };
        let level_flags = if n >= off + 52 { r[51] } else { 0 };
        let level_valid = (level_flags & 0x01) != 0;
        let level_dsd = level_valid && (level_flags & 0x02) != 0;
        let level_clip = level_valid && (level_flags & 0x04) != 0;
        let level_peak_lr = if level_valid && !level_dsd {
            let pl = u16::from_le_bytes([r[47], r[48]]) as f32 / 65535.0;
            let pr = u16::from_le_bytes([r[49], r[50]]) as f32 / 65535.0;
            Some((pl, pr))
        } else {
            None
        };
        Some(ExtStatus {
            fw_version: r[2],
            stereo_width_pct: r[6].min(200),
            loudness_pct: r[7].min(100),
            rate_profile_en: r[8] != 0,
            prof_filter: [r[9].min(6), r[10].min(6), r[11].min(6)],
            prof_dpll: [r[12].min(15), r[13].min(15), r[14].min(15)],
            active_slot_name,
            dsp_load_avg_pct,
            dsp_load_peak_pct,
            dsp_load_peak_frames,
            timing_us,
            thermal_flags,
            bit_depth,
            level_valid,
            level_dsd,
            level_clip,
            level_peak_lr,
        })
    }

    pub fn set_preamp_dsp(
        &mut self,
        preamp_db: f32,
        enabled: bool,
        balance_db: f32,
        soft_clip: bool,
        auto_headroom: bool,
        crossfeed: u8,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_PREAMP_DSP;
        p[1..3].copy_from_slice(&((preamp_db * 10.0).round() as i16).to_le_bytes());
        p[3] = u8::from(enabled);
        p[4..6].copy_from_slice(&((balance_db * 10.0).round() as i16).to_le_bytes());
        p[6] = u8::from(soft_clip);
        p[7] = u8::from(auto_headroom);
        p[8] = crossfeed.min(3);
        self.send_packet(&p);
    }

    pub fn set_dac_advanced(
        &mut self,
        filter_idx: u8,
        thd_c2: i16,
        thd_c3: i16,
        dpll_bw: u8,
        anti_standby: bool,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_DAC_ADVANCED;
        p[1] = filter_idx;
        p[2..4].copy_from_slice(&thd_c2.to_le_bytes());
        p[4..6].copy_from_slice(&thd_c3.to_le_bytes());
        p[6] = dpll_bw.min(15);
        p[7] = u8::from(anti_standby);
        self.send_packet(&p);
    }

    pub fn set_volume_cfg(
        &mut self,
        vol_mode: u8,
        max_vol_pct: u8,
        startup_vol_pct: u8,
        soft_ramp: bool,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_VOLUME_CFG;
        p[1] = vol_mode;
        p[2] = max_vol_pct;
        p[3] = startup_vol_pct;
        p[4] = u8::from(soft_ramp);
        self.send_packet(&p);
    }

    pub fn set_oled_cfg(
        &mut self,
        enabled: bool,
        timeout_sec: u8,
        brightness: u8,
        flip_180: bool,
        mode: u8,
        marquee_speed: u8,
    ) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_OLED_CFG;
        p[1] = u8::from(enabled);
        p[2] = timeout_sec;
        p[3] = brightness;
        p[4] = u8::from(flip_180);
        p[5] = mode.min(8);
        p[6] = marquee_speed.min(4);
        self.send_packet(&p);
    }

    pub fn upload_custom_art(
        &mut self,
        frames: &[[u8; 512]],
        fps: u8,
        screensaver_sec: u8,
    ) -> Result<(), String> {
        if frames.is_empty() || frames.len() > 15 {
            return Err("Frame count must be 1..15".to_string());
        }
        for (fi, frame) in frames.iter().enumerate() {
            for (ci, chunk) in frame.chunks(58).enumerate() {
                let mut p = [0u8; 63];
                p[0] = CMD_SET_CUSTOM_ART_CHUNK;
                p[1] = fi as u8;
                p[2] = ci as u8;
                p[3] = chunk.len() as u8;
                p[4..4 + chunk.len()].copy_from_slice(chunk);
                self.send_packet(&p);
            }
        }
        let mut commit = [0u8; 63];
        commit[0] = CMD_COMMIT_CUSTOM_ART;
        commit[1] = frames.len() as u8;
        commit[2] = fps.clamp(1, 15);
        commit[3] = screensaver_sec.min(120);
        self.send_packet(&commit);
        Ok(())
    }

    pub fn clear_custom_art(&mut self) {
        let mut commit = [0u8; 63];
        commit[0] = CMD_COMMIT_CUSTOM_ART;
        commit[1] = 0;
        commit[2] = 6;
        self.send_packet(&commit);
    }

    pub fn set_time(&mut self, hour: u8, min: u8, sec: u8) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_TIME;
        p[1] = hour.min(23);
        p[2] = min.min(59);
        p[3] = sec.min(59);
        self.send_packet(&p);
    }

    pub fn set_time_now(&mut self) {
        let (h, m, s) = local_hms();
        self.set_time(h, m, s);
    }

    pub fn set_widgets(&mut self, widgets: &[(u8, u8, u8, u8)]) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_WIDGETS;
        let cnt = widgets.len().min(8);
        p[1] = cnt as u8;
        for (i, &(t, x, y, fl)) in widgets.iter().take(8).enumerate() {
            let off = 2 + i * 4;
            p[off] = t.min(13);
            p[off + 1] = x.min(127);
            p[off + 2] = y.min(31);
            p[off + 3] = fl;
        }
        self.send_packet(&p);
        thread::sleep(Duration::from_millis(25));
    }

    pub fn set_hw_volume(&mut self, vol_pct: u8, mute_arg: u8) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_HW_VOLUME;
        p[1] = vol_pct.min(100);
        p[2] = mute_arg; // 0 = unmute, 1 = mute, 2 = keep
        self.send_packet(&p);
    }

    pub fn get_peq_band(&mut self, idx: usize) -> Option<PeqBand> {
        if idx >= crate::peq::NUM_BANDS {
            return None;
        }
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_GET_PEQ_BAND;
        pkt[2] = idx as u8;
        let write_ok = self
            .device
            .as_ref()
            .and_then(|a| a.lock().ok())
            .map(|d| {
                drain_dev(&d);
                d.write(&pkt).is_ok()
            })
            .unwrap_or(false);
        if !write_ok {
            return None;
        }
        let (resp, off, _n) = {
            let dev = self.device.as_ref()?.lock().ok()?;
            read_matching_dev(&dev, CMD_GET_PEQ_BAND, 10, 180)?
        };
        let r = &resp[off..];
        let kind = match r[3] {
            1 => crate::peq::BandType::Peak,
            2 => crate::peq::BandType::LowShelf,
            3 => crate::peq::BandType::HighShelf,
            4 => crate::peq::BandType::LowPass,
            5 => crate::peq::BandType::HighPass,
            _ => crate::peq::BandType::Bypass,
        };
        let freq_hz = (u16::from_le_bytes([r[4], r[5]]) as f32).clamp(20.0, 20000.0);
        let gain_db = (i16::from_le_bytes([r[6], r[7]]) as f32 / 10.0).clamp(-15.0, 15.0);
        let q = (u16::from_le_bytes([r[8], r[9]]) as f32 / 100.0).clamp(0.2, 12.0);
        let ch = if r.len() >= 11 { r[10].min(4) } else { 0 };
        Some(PeqBand {
            kind,
            freq_hz,
            gain_db,
            q,
            ch,
        })
    }

    pub fn switch_preset_slot(&mut self, slot: usize) {
        let mut p = [0u8; 63];
        p[0] = CMD_SWITCH_PRESET_SLOT;
        p[1] = slot as u8;
        self.send_packet(&p);
    }

    pub fn get_status(&mut self) -> Option<DeviceStatus> {
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_GET_STATUS;
        let write_ok = self
            .device
            .as_ref()
            .and_then(|a| a.lock().ok())
            .map(|d| {
                drain_dev(&d);
                d.write(&pkt).is_ok()
            })
            .unwrap_or(false);
        if !write_ok {
            self.stop_live_thread();
            self.device = None;
            self.connected_label = None;
            return None;
        }
        let (resp, off, n) = {
            let dev = self.device.as_ref()?.lock().ok()?;
            read_matching_dev(&dev, CMD_GET_STATUS, 52, 150)?
        };
        let r = &resp[off..];
        let mut btn_map = [1, 4, 6, 2, 5, 3, 9, 10];
        if n >= off + 60 {
            btn_map.copy_from_slice(&r[52..60]);
        }
        let (auto_headroom, crossfeed, is_dsd, flag_muted) = if n >= off + 62 {
            (r[60] != 0, (r[61] & 0x03).min(3), (r[61] & 0x80) != 0, (r[61] & 0x40) != 0)
        } else {
            (false, 0, false, false)
        };
        let auto_trim_db = if n >= off + 63 {
            Some(-(r[62] as f32) / 10.0)
        } else {
            None
        };
        let preamp_db = (i16::from_le_bytes([r[7], r[8]]) as f32 / 10.0).clamp(-15.0, 6.0);
        let balance_db = (i16::from_le_bytes([r[20], r[21]]) as f32 / 10.0).clamp(-30.0, 30.0);
        let soft_clip = r[22] != 0;
        let vol_pct = r[27].min(100);
        let last_atten = r[40];
        let is_muted = flag_muted || last_atten == 0xFF;
        Some(DeviceStatus {
            sample_rate_hz: u32::from_le_bytes([r[2], r[3], r[4], r[5]]),
            is_dsd,
            is_muted,
            peq_enabled: r[6] != 0,
            preamp_db,
            balance_db,
            soft_clip,
            vol_pct,
            dac_filter: r[9].min(6),
            vol_mode: r[10] & 0x81,
            max_vol_pct: r[11].clamp(10, 100),
            startup_vol_pct: r[12].min(100),
            oled_enabled: r[13] != 0,
            oled_timeout_sec: r[14].min(120),
            oled_brightness: r[15].max(10),
            oled_flip_180: r[16] != 0,
            active_slot: (r[17] as usize).min(crate::peq::NUM_SLOTS - 1),
            dpll_bw: r[18].min(15),
            anti_standby: r[19] != 0,
            soft_ramp: r[23] != 0,
            dac_chip_id: r[24],
            temp_c: (r[26] > 0 && r[26] <= 120).then_some(r[26] as i8),
            usb_rx_frames: u32::from_le_bytes([r[28], r[29], r[30], r[31]]),
            last_atten: r[40],
            overrun_count: u32::from_le_bytes([r[41], r[42], r[43], r[44]]),
            underrun_count: u32::from_le_bytes([r[45], r[46], r[47], r[48]]),
            oled_mode: (r[51] & 0x0F).min(8),
            oled_marquee_speed: ((r[51] >> 4) & 0x07).min(4),
            btn_map,
            auto_headroom,
            crossfeed,
            auto_trim_db,
        })
    }

    pub fn set_button_map(&mut self, map: [u8; 8]) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_BUTTON_MAP;
        p[1..9].copy_from_slice(&map);
        self.send_packet(&p);
    }

    pub fn save_to_flash(&mut self) {
        let mut p = [0u8; 63];
        p[0] = CMD_SAVE_TO_FLASH;
        self.send_packet(&p);
        if self.device.is_none() {
            self.last_status =
                "Saved in Demo Mode (connect OpenKS01 HID to seal & write flash)".to_string();
        }
    }

    pub fn factory_reset(&mut self) {
        let mut p = [0u8; 63];
        p[0] = CMD_FACTORY_RESET;
        self.send_packet(&p);
        if self.device.is_none() {
            self.last_status = "Factory defaults restored (Demo Mode)".to_string();
        }
    }

    pub fn device_handle(&self) -> Option<Arc<Mutex<HidDevice>>> {
        self.device.clone()
    }

    pub fn send_now_playing_raw(dev_arc: &Arc<Mutex<HidDevice>>, text: &str) -> bool {
        let mut pkt = [0u8; 64];
        pkt[0] = HID_REPORT_ID;
        pkt[1] = CMD_SET_NOW_PLAYING;
        let bytes = text.as_bytes();
        let n = bytes.len().min(61);
        pkt[2..2 + n].copy_from_slice(&bytes[..n]);
        if let Ok(dev) = dev_arc.lock() {
            return dev.write(&pkt).is_ok();
        }
        false
    }

    pub fn set_now_playing(&mut self, text: &str) {
        let mut p = [0u8; 63];
        p[0] = CMD_SET_NOW_PLAYING;
        let bytes = text.as_bytes();
        let n = bytes.len().min(61);
        p[1..1 + n].copy_from_slice(&bytes[..n]);
        self.send_packet(&p);
    }

    pub fn reboot_bootloader(&mut self) {
        let mut p = [0u8; 63];
        p[0] = CMD_REBOOT_BOOTLOADER;
        p[1..5].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        self.send_packet(&p);
        if self.device.is_none() {
            self.last_status = "Bootloader command queued (Demo Mode)".to_string();
        }
    }
}
