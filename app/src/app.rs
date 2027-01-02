// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::audio_win::{list_render_endpoints, set_endpoint_volume, AudioEndpointInfo};
use crate::flasher::FlashProgress;
use crate::hid::{DeviceStatus, Ks01HidClient};
use crate::media_win;
use crate::peq::{default_slots, flat_bands, min_bands_for_slot, parse_equalizer_apo, PeqBand, PresetSlot, NUM_BANDS, NUM_SLOTS};
use crate::theme::ok_col;
use crate::ui;
use crate::updater::{self, AppPrefs, ReleaseInfo, APP_VERSION};
use eframe::egui;

#[derive(Default)]
pub struct UpdateWorkerState {
    pub checking: bool,
    pub busy: bool,
    pub ok: bool,
    pub message: String,
    pub latest_result: Option<Result<ReleaseInfo, String>>,
    pub downloaded_ekf: Option<String>,
    pub should_exit: bool,
    pub manual_check: bool,
}
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PRESETS_DIR: &str = "presets";
pub const DEFAULT_EKF_PATH: &str = "open_ks01.ekf";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Eq,
    SignalPath,
    Hardware,
    ButtonsAndOled,
    UsbAndFirmware,
}

pub struct OpenKs01App {
    pub tab: Tab,
    pub hid: Ks01HidClient,
    pub active_slot: usize,
    pub peq_enabled: bool,
    pub auto_headroom: bool,
    pub crossfeed: u8,
    pub xfeed_feed_pct: u8,
    pub xfeed_cutoff_hz: u16,
    pub phase_flags: u8,
    pub mono_maker_hz: u8,
    pub delay_l_x10: u8,
    pub delay_r_x10: u8,
    pub comp_enabled: bool,
    pub comp_thresh_x10: i16,
    pub comp_ratio_x10: u8,
    pub comp_attack_ms: u8,
    pub comp_release_ms: u16,
    pub comp_knee_db: u8,
    pub comp_makeup_x10: u8,
    pub limiter_ceil_x10: i8,
    pub comp_gr_db: f32,
    pub color_mode: u8,
    pub color_drive_pct: u8,
    pub color_mix_pct: u8,
    pub deess_enabled: bool,
    pub deess_freq_hz: u16,
    pub deess_thresh_x10: i16,
    pub deess_max_cut_x10: u8,
    pub deess_q_x100: u16,
    pub deess_gr_db: f32,
    pub stereo_corr: f32,
    pub gr_history: std::collections::VecDeque<(f64, f32, f32)>,
    pub gr_history_t0: Instant,
    pub stereo_width_pct: u8,
    pub loudness_pct: u8,
    pub rate_profile_en: bool,
    pub prof_filter: [u8; 3],
    pub prof_dpll: [u8; 3],
    pub fw_version: u8,
    pub slot_rename_buf: String,
    pub slots: [PresetSlot; NUM_SLOTS],
    pub prefs: AppPrefs,
    pub show_welcome_modal: bool,
    pub show_keybinds_modal: bool,
    pub show_update_modal: bool,
    pub available_release: Option<ReleaseInfo>,
    pub update_state: Arc<Mutex<UpdateWorkerState>>,
    pub update_banner_msg: String,
    pub visible_bands: usize,
    pub selected_eq_band: usize,
    pub dragging_band: Option<usize>,
    pub last_drag_send: Instant,
    pub preset_name_input: String,
    pub saved_presets: Vec<String>,
    pub selected_saved_preset: Option<String>,
    pub flash_dirty: bool,
    pub lock_factory_slots: bool,
    pub show_all_audio_devices: bool,
    pub show_all_usb_devices: bool,
    pub confirm_bootloader: bool,
    pub confirm_flatten: bool,
    pub confirm_level_jump: Option<ui::controls::LevelJumpConfirm>,
    pub hw_status: Option<DeviceStatus>,
    pub last_reconnect_try: Instant,

    // ES9038Q2M DAC state
    pub dac_filter: u8,
    pub dpll_bw: u8,
    pub thd_c2: i16,
    pub thd_c3: i16,
    pub anti_standby: bool,
    pub vol_mode: u8,
    pub max_vol_pct: u8,
    pub startup_vol_pct: u8,
    pub soft_ramp: bool,

    // OLED & buttons
    pub oled_enabled: bool,
    pub oled_timeout_sec: u8,
    pub oled_brightness: u8,
    pub oled_flip_180: bool,
    pub oled_mode: u8,
    pub oled_marquee_speed: u8,
    pub btn_map: [u8; 8],

    // Audio monitor & AVSG
    pub endpoints: Vec<AudioEndpointInfo>,
    pub endpoints_shared: Arc<Mutex<Vec<AudioEndpointInfo>>>,
    pub known_ks01_ids: HashSet<String>,
    pub safety_guard_active: bool,
    pub last_poll: Instant,
    pub vol_hold_until: Option<Instant>,
    pub auto_save_flash: bool,
    pub dirty_since: Option<Instant>,

    // Firmware flasher & status
    pub ekf_path: String,
    pub ekf_check_output: String,
    pub flash_state: Arc<Mutex<FlashProgress>>,
    pub export_notice: String,
    pub now_playing_shared: Arc<Mutex<String>>,
    pub now_playing_ctx: Arc<Mutex<Option<egui::Context>>>,
    pub now_playing_dev: Arc<Mutex<Option<Arc<Mutex<hidapi::HidDevice>>>>>,
    pub now_playing_en_flag: Arc<std::sync::atomic::AtomicBool>,
    pub last_sent_now_playing: String,
    pub oled_now_playing_en: bool,
    pub did_auto_size: bool,
    pub prev_rx_frames: Option<u32>,
    pub usb_streaming: bool,
    pub last_ext_poll: Instant,
    pub dsp_load_avg_pct: Option<f32>,
    pub dsp_load_peak_pct: Option<f32>,
    pub dsp_load_peak_hold_pct: Option<f32>,
    pub dsp_load_peak_hold_frames: Option<u16>,
    pub dsp_load_peak_hold_at: Option<Instant>,
    pub timing_max_us: Option<[u16; 4]>,
    pub thermal_flags: u8,
    pub stream_bit_depth: u8,
    pub dev_level_valid: bool,
    pub dev_level_dsd: bool,
    pub dev_level_clip: bool,
    pub dev_peak_lr: Option<(f32, f32)>,
    pub dev_spec_valid: bool,
    pub dev_spec_db: [f32; 48],
    pub dev_spec_smooth_db: [f32; 48],
    pub last_live_meter_anim: Instant,
    pub live_meters_supported: Option<bool>,
    pub show_diagnostics: bool,
    pub pending_hid_bands: VecDeque<(usize, PeqBand)>,
    pub last_paced_send: Instant,
    pub pending_drag_band: Option<(usize, PeqBand)>,
    pub last_sent_band: Option<(usize, PeqBand)>,
    pub rta_enabled: bool,
    pub rta_show_predicted: bool,
    pub rta: crate::rta::RtaEngine,
    pub eq_graph_cache: ui::eq_graph::EqGraphCache,
    pub signal_path_state: ui::signal_path_tab::SignalPathState,
    pub tray_action: Arc<Mutex<Option<crate::tray_win::TrayAction>>>,
    pub hidden_to_tray: bool,
    pub force_quit: bool,
    pub backup_status: String,
    pub backup_ok: bool,
    pub custom_art: crate::oled_art::CustomArtState,
}

impl OpenKs01App {
    pub fn new() -> Self {
        let slots = default_slots();
        let endpoints = list_render_endpoints();
        let endpoints_shared = Arc::new(Mutex::new(endpoints.clone()));
        let bg_ep = Arc::clone(&endpoints_shared);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(500));
            let fresh = list_render_endpoints();
            if let Ok(mut guard) = bg_ep.lock() {
                *guard = fresh;
            }
        });
        let known_ks01_ids = endpoints
            .iter()
            .filter(|e| e.is_ks01)
            .map(|e| e.id.clone())
            .collect();

        let now_playing_shared = Arc::new(Mutex::new(String::new()));
        let now_playing_ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let now_playing_dev: Arc<Mutex<Option<Arc<Mutex<hidapi::HidDevice>>>>> = Arc::new(Mutex::new(None));
        let now_playing_en_flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let bg_np = Arc::clone(&now_playing_shared);
        let bg_ctx = Arc::clone(&now_playing_ctx);
        let bg_dev = Arc::clone(&now_playing_dev);
        let bg_en = Arc::clone(&now_playing_en_flag);
        std::thread::spawn(move || {
            let mut poller = media_win::NowPlayingPoller::new();
            let mut last_pushed = String::from("\x01");
            loop {
                let txt = poller.poll().unwrap_or_default();
                let mut changed = false;
                if let Ok(mut guard) = bg_np.lock() {
                    if *guard != txt {
                        *guard = txt.clone();
                        changed = true;
                    }
                }
                let en = bg_en.load(std::sync::atomic::Ordering::Relaxed);
                let target = if en { txt } else { String::new() };
                if target != last_pushed {
                    let dev_opt = bg_dev.lock().ok().and_then(|g| g.clone());
                    if let Some(ref dev_arc) = dev_opt {
                        if Ks01HidClient::send_now_playing_raw(dev_arc, &target) {
                            last_pushed = target;
                        }
                    }
                }
                if changed {
                    if let Ok(c) = bg_ctx.lock() {
                        if let Some(ref ctx) = *c {
                            ctx.request_repaint();
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });

        let prefs = AppPrefs::load();
        let show_welcome_modal = !prefs.hide_welcome;
        let visible_bands = prefs.visible_bands;
        let mut app = Self {
            tab: Tab::Eq,
            hid: Ks01HidClient::new(),
            active_slot: 0,
            peq_enabled: true,
            auto_headroom: true,
            crossfeed: 0,
            xfeed_feed_pct: 0,
            xfeed_cutoff_hz: 700,
            phase_flags: 0,
            mono_maker_hz: 0,
            delay_l_x10: 0,
            delay_r_x10: 0,
            comp_enabled: false,
            comp_thresh_x10: -180,
            comp_ratio_x10: 30,
            comp_attack_ms: 10,
            comp_release_ms: 120,
            comp_knee_db: 6,
            comp_makeup_x10: 0,
            limiter_ceil_x10: -3,
            comp_gr_db: 0.0,
            color_mode: 0,
            color_drive_pct: 25,
            color_mix_pct: 50,
            deess_enabled: false,
            deess_freq_hz: 6500,
            deess_thresh_x10: -180,
            deess_max_cut_x10: 60,
            deess_q_x100: 200,
            deess_gr_db: 0.0,
            stereo_corr: 1.0,
            gr_history: std::collections::VecDeque::with_capacity(256),
            gr_history_t0: Instant::now(),
            stereo_width_pct: 100,
            loudness_pct: 0,
            rate_profile_en: false,
            prof_filter: [0, 1, 2],
            prof_dpll: [5, 4, 3],
            fw_version: 0,
            slot_rename_buf: String::new(),
            slots,
            prefs,
            show_welcome_modal,
            show_keybinds_modal: false,
            show_update_modal: false,
            available_release: None,
            update_state: Arc::new(Mutex::new(UpdateWorkerState::default())),
            update_banner_msg: String::new(),
            visible_bands,
            selected_eq_band: 0,
            dragging_band: None,
            last_drag_send: Instant::now(),
            preset_name_input: "My_Preset".to_string(),
            saved_presets: Vec::new(),
            selected_saved_preset: None,
            flash_dirty: false,
            lock_factory_slots: true,
            show_all_audio_devices: false,
            show_all_usb_devices: false,
            confirm_bootloader: false,
            confirm_flatten: false,
            confirm_level_jump: None,
            hw_status: None,
            last_reconnect_try: Instant::now(),
            dac_filter: 1,
            dpll_bw: 5,
            thd_c2: 0,
            thd_c3: 0,
            anti_standby: true,
            vol_mode: 0,
            max_vol_pct: 100,
            startup_vol_pct: 25,
            soft_ramp: true,
            oled_enabled: true,
            oled_timeout_sec: 15,
            oled_brightness: 128,
            oled_flip_180: false,
            oled_mode: 0,
            oled_marquee_speed: 2,
            btn_map: [1, 4, 6, 2, 5, 3, 9, 10],
            endpoints,
            endpoints_shared,
            known_ks01_ids,
            safety_guard_active: false,
            last_poll: Instant::now(),
            vol_hold_until: None,
            auto_save_flash: false,
            dirty_since: None,
            ekf_path: DEFAULT_EKF_PATH.to_string(),
            ekf_check_output: String::new(),
            flash_state: Arc::new(Mutex::new(FlashProgress::default())),
            export_notice: String::new(),
            now_playing_shared,
            now_playing_ctx,
            now_playing_dev,
            now_playing_en_flag,
            last_sent_now_playing: String::from("\x01"),
            oled_now_playing_en: true,
            did_auto_size: false,
            prev_rx_frames: None,
            usb_streaming: false,
            last_ext_poll: Instant::now() - Duration::from_secs(1),
            dsp_load_avg_pct: None,
            dsp_load_peak_pct: None,
            dsp_load_peak_hold_pct: None,
            dsp_load_peak_hold_frames: None,
            dsp_load_peak_hold_at: None,
            timing_max_us: None,
            thermal_flags: 0,
            stream_bit_depth: 32,
            dev_level_valid: false,
            dev_level_dsd: false,
            dev_level_clip: false,
            dev_peak_lr: None,
            dev_spec_valid: false,
            dev_spec_db: [-96.0; 48],
            dev_spec_smooth_db: [-96.0; 48],
            last_live_meter_anim: Instant::now(),
            live_meters_supported: None,
            show_diagnostics: false,
            pending_hid_bands: VecDeque::new(),
            last_paced_send: Instant::now(),
            pending_drag_band: None,
            last_sent_band: None,
            rta_enabled: false,
            rta_show_predicted: false,
            rta: crate::rta::RtaEngine::new(),
            eq_graph_cache: ui::eq_graph::EqGraphCache::default(),
            signal_path_state: ui::signal_path_tab::SignalPathState::new(),
            tray_action: Arc::new(Mutex::new(None)),
            hidden_to_tray: false,
            force_quit: false,
            backup_status: String::new(),
            backup_ok: true,
            custom_art: crate::oled_art::CustomArtState::default(),
        };
        app.refresh_saved_presets();
        app.sync_from_device();
        app.trigger_update_check(false);
        app
    }

    pub fn trigger_update_check(&mut self, manual: bool) {
        let state = Arc::clone(&self.update_state);
        {
            let mut s = state.lock().unwrap();
            if s.checking || s.busy {
                return;
            }
            s.checking = true;
            s.manual_check = manual;
            if manual {
                self.update_banner_msg = "Checking GitHub releases...".to_string();
            }
        }
        std::thread::spawn(move || {
            let res = updater::check_latest_release();
            if let Ok(mut s) = state.lock() {
                s.checking = false;
                s.latest_result = Some(res);
            }
        });
    }

    pub fn start_app_self_update(&mut self, tag: String, url: String) {
        let state = Arc::clone(&self.update_state);
        {
            let mut s = state.lock().unwrap();
            if s.busy {
                return;
            }
            s.busy = true;
            s.ok = false;
            s.message = format!("Downloading open-ks01-app.exe ({tag})...");
        }
        std::thread::spawn(move || {
            let res = updater::download_and_launch_app_update(&tag, &url);
            if let Ok(mut s) = state.lock() {
                s.busy = false;
                match res {
                    Ok(()) => {
                        s.ok = true;
                        s.message = "Update staged! Restarting OpenKS01...".to_string();
                        s.should_exit = true;
                    }
                    Err(e) => {
                        s.ok = false;
                        s.message = e;
                    }
                }
            }
        });
    }

    pub fn start_firmware_download(&mut self, tag: String, url: String) {
        let state = Arc::clone(&self.update_state);
        {
            let mut s = state.lock().unwrap();
            if s.busy {
                return;
            }
            s.busy = true;
            s.ok = false;
            s.message = format!("Downloading open_ks01.ekf ({tag})...");
        }
        std::thread::spawn(move || {
            let res = updater::download_firmware_ekf(&tag, &url);
            if let Ok(mut s) = state.lock() {
                s.busy = false;
                match res {
                    Ok(path) => {
                        s.ok = true;
                        s.message = format!("Verified firmware: {}", path.display());
                        s.downloaded_ekf = Some(path.to_string_lossy().into_owned());
                    }
                    Err(e) => {
                        s.ok = false;
                        s.message = e;
                    }
                }
            }
        });
    }

    pub fn sync_from_device(&mut self) {
        if let Some(st) = self.hid.get_status() {
            self.hid.set_time_now();
            self.peq_enabled = st.peq_enabled;
            self.dac_filter = st.dac_filter;
            self.vol_mode = st.vol_mode;
            self.max_vol_pct = st.max_vol_pct;
            self.startup_vol_pct = st.startup_vol_pct;
            self.oled_enabled = st.oled_enabled;
            self.oled_timeout_sec = st.oled_timeout_sec;
            self.oled_brightness = st.oled_brightness;
            self.oled_flip_180 = st.oled_flip_180;
            self.active_slot = st.active_slot;
            self.dpll_bw = st.dpll_bw;
            self.anti_standby = st.anti_standby;
            self.soft_ramp = st.soft_ramp;
            self.oled_mode = st.oled_mode;
            self.oled_marquee_speed = st.oled_marquee_speed;
            self.btn_map = st.btn_map;
            self.auto_headroom = st.auto_headroom;
            self.crossfeed = st.crossfeed;
            self.prev_rx_frames = Some(st.usb_rx_frames);
            self.usb_streaming = false;
            self.hw_status = Some(st);
            if let Some(ext) = self.hid.get_ext_status() {
                self.fw_version = ext.fw_version;
                self.stereo_width_pct = ext.stereo_width_pct;
                self.loudness_pct = ext.loudness_pct;
                self.rate_profile_en = ext.rate_profile_en;
                self.prof_filter = ext.prof_filter;
                self.prof_dpll = ext.prof_dpll;
                self.dsp_load_avg_pct = ext.dsp_load_avg_pct;
                self.dsp_load_peak_pct = ext.dsp_load_peak_pct;
                if let Some((feed, fc, ph, mm, dl, dr)) = self.hid.get_spatial_dsp() {
                    self.xfeed_feed_pct = feed;
                    self.xfeed_cutoff_hz = fc;
                    self.phase_flags = ph;
                    self.mono_maker_hz = mm;
                    self.delay_l_x10 = dl;
                    self.delay_r_x10 = dr;
                }
                if let Some((en, th, rat, atk, rel, knee, mk, ceil, gr)) = self.hid.get_comp_dsp() {
                    self.comp_enabled = en;
                    self.comp_thresh_x10 = th;
                    self.comp_ratio_x10 = rat;
                    self.comp_attack_ms = atk;
                    self.comp_release_ms = rel;
                    self.comp_knee_db = knee;
                    self.comp_makeup_x10 = mk;
                    self.limiter_ceil_x10 = ceil;
                    self.comp_gr_db = gr;
                }
                if let Some((cm, cd, cx, de, df, dt, dc, dq)) = self.hid.get_fx_dsp() {
                    self.color_mode = cm;
                    self.color_drive_pct = cd;
                    self.color_mix_pct = cx;
                    self.deess_enabled = de;
                    self.deess_freq_hz = df;
                    self.deess_thresh_x10 = dt;
                    self.deess_max_cut_x10 = dc;
                    self.deess_q_x100 = dq;
                }
                update_dsp_load_peak_hold(
                    &mut self.dsp_load_peak_hold_pct,
                    &mut self.dsp_load_peak_hold_frames,
                    &mut self.dsp_load_peak_hold_at,
                    ext.dsp_load_peak_pct,
                    ext.dsp_load_peak_frames,
                    Instant::now(),
                );
                update_timing_max_us(&mut self.timing_max_us, ext.timing_us);
                self.thermal_flags = ext.thermal_flags;
                self.stream_bit_depth = ext.bit_depth;
                self.dev_level_valid = ext.level_valid;
                self.dev_level_dsd = ext.level_dsd;
                self.dev_level_clip = ext.level_clip;
                self.dev_peak_lr = ext.level_peak_lr;
                self.live_meters_supported = if ext.level_valid { None } else { Some(false) };
                if !ext.active_slot_name.is_empty() && self.active_slot < NUM_SLOTS {
                    self.slots[self.active_slot].name = ext.active_slot_name.clone();
                    self.slot_rename_buf = ext.active_slot_name;
                }
            }
            self.pull_active_slot_from_device();
            self.flash_dirty = false;
        }
    }

    /// Pull the real PEQ bands, per-slot preamp/balance/soft_clip & slot name stored on the KS01
    /// (prevents overwriting saved flash presets with Desktop defaults on connect/slot switch).
    pub fn pull_active_slot_from_device(&mut self) {
        if !self.hid.is_connected() || self.active_slot >= NUM_SLOTS {
            return;
        }
        if let Some(st) = self.hid.get_status() {
            let s = &mut self.slots[self.active_slot];
            s.preamp_db = st.preamp_db;
            s.balance_db = st.balance_db;
            s.soft_clip = st.soft_clip;
            self.auto_headroom = st.auto_headroom;
            self.crossfeed = st.crossfeed;
            self.hw_status = Some(st);
        }
        for i in 0..crate::peq::NUM_BANDS {
            if let Some(b) = self.hid.get_peq_band(i) {
                self.slots[self.active_slot].bands[i] = b;
            }
        }
        if let Some(ext) = self.hid.get_ext_status() {
            if !ext.active_slot_name.is_empty() {
                self.slots[self.active_slot].name = ext.active_slot_name.clone();
                self.slot_rename_buf = ext.active_slot_name;
            }
        }
    }

    /// If editing a protected factory slot (0, 1, 2) while lock_factory_slots is ON,
    /// seamlessly clone the current curve into Slot 4 (User Custom) and switch to it.
    pub fn ensure_editable_slot(&mut self) {
        if self.lock_factory_slots && self.active_slot != 3 && self.active_slot != 7 {
            let mut cloned = self.slots[self.active_slot].clone();
            cloned.name = "User Custom".to_string();
            self.slots[3] = cloned;
            self.active_slot = 3;
            self.hid.switch_preset_slot(3);
            self.sync_active_slot();
        }
    }

    pub fn set_visible_bands(&mut self, count: usize) {
        let clamped = match count {
            0..=3 => 3,
            4..=5 => 5,
            6..=7 => 7,
            8..=10 => 10,
            _ => NUM_BANDS,
        };
        self.visible_bands = clamped;
        self.prefs.visible_bands = clamped;
        self.prefs.save();
        if let Some(d) = self.dragging_band {
            if d >= clamped {
                self.dragging_band = None;
            }
        }
        let has_hidden_active = self.slots[self.active_slot].bands[clamped..]
            .iter()
            .any(|b| b.gain_db.abs() >= 0.05);
        if has_hidden_active {
            self.ensure_editable_slot();
            let defaults = flat_bands();
            for i in clamped..NUM_BANDS {
                self.slots[self.active_slot].bands[i] = defaults[i];
                self.hid.set_peq_band(i, defaults[i]);
            }
            self.flash_dirty = true;
        }
    }

    pub fn apply_apo_import(&mut self, text: &str, label: &str) {
        match parse_equalizer_apo(text) {
            Ok((preamp_db, bands, count)) => {
                self.ensure_editable_slot();
                let s = &mut self.slots[self.active_slot];
                s.preamp_db = preamp_db;
                s.bands = bands;
                self.visible_bands = min_bands_for_slot(&bands).max(self.visible_bands);
                self.sync_active_slot();
                self.export_notice = format!("Imported {count} filters ({label}) into Slot {}", self.active_slot + 1);
            }
            Err(e) => self.export_notice = format!("Import failed: {e}"),
        }
    }

    pub fn refresh_saved_presets(&mut self) {
        let _ = std::fs::create_dir_all(PRESETS_DIR);
        let mut names = Vec::new();
        if let Ok(entries) = std::fs::read_dir(PRESETS_DIR) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("ks01eq") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        names.push(stem.to_string());
                    }
                }
            }
        }
        names.sort();
        self.saved_presets = names;
    }

    pub fn preset_file_path(name: &str) -> PathBuf {
        let clean: String = name
            .trim()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let stem = if clean.is_empty() { "preset".to_string() } else { clean };
        PathBuf::from(PRESETS_DIR).join(format!("{stem}.ks01eq"))
    }

    pub fn sync_active_slot(&mut self) {
        let s = &self.slots[self.active_slot];
        self.hid.set_preamp_dsp(
            s.preamp_db,
            self.peq_enabled,
            s.balance_db,
            s.soft_clip,
            self.auto_headroom,
            self.crossfeed,
        );
        self.pending_hid_bands.clear();
        for (i, &b) in s.bands.iter().enumerate() {
            self.pending_hid_bands.push_back((i, b));
        }
        self.last_paced_send = Instant::now();
        self.flash_dirty = true;
    }

    pub fn pump_paced_hid(&mut self, ctx: &egui::Context) {
        if self.pending_hid_bands.is_empty() {
            return;
        }
        if !self.hid.is_connected() {
            self.pending_hid_bands.clear();
            return;
        }
        if self.last_paced_send.elapsed() >= Duration::from_millis(20) {
            if let Some((idx, band)) = self.pending_hid_bands.pop_front() {
                self.hid.set_peq_band(idx, band);
                self.last_sent_band = Some((idx, band));
                self.last_paced_send = Instant::now();
            }
        }
        if !self.pending_hid_bands.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(20));
        }
    }

    pub fn send_peq_band_throttled(&mut self, idx: usize, band: PeqBand, immediate: bool) {
        self.pending_hid_bands.retain(|&(i, _)| i != idx);
        let unchanged = self
            .last_sent_band
            .map(|(li, lb)| li == idx && bands_eq_wire(lb, band))
            .unwrap_or(false);
        if immediate {
            self.pending_drag_band = None;
            if !unchanged {
                self.hid.set_peq_band(idx, band);
                self.last_sent_band = Some((idx, band));
                self.last_drag_send = Instant::now();
            }
            self.flash_dirty = true;
            return;
        }
        if unchanged {
            return;
        }
        if self.last_drag_send.elapsed() >= Duration::from_millis(50) {
            self.hid.set_peq_band(idx, band);
            self.last_sent_band = Some((idx, band));
            self.last_drag_send = Instant::now();
            self.pending_drag_band = None;
        } else {
            self.pending_drag_band = Some((idx, band));
        }
        self.flash_dirty = true;
    }

    pub fn flush_pending_drag_band(&mut self) {
        if let Some((idx, band)) = self.pending_drag_band.take() {
            self.send_peq_band_throttled(idx, band, true);
        }
    }

    pub fn enforce_volume_guard(&mut self, check_new_plug: bool) {
        if !self.safety_guard_active {
            return;
        }
        for ep in &mut self.endpoints {
            if !ep.is_ks01 {
                continue;
            }
            let newly_plugged = check_new_plug && !self.known_ks01_ids.contains(&ep.id);
            if newly_plugged && ep.volume_pct > self.startup_vol_pct as f32 + 0.5 {
                let target = self.startup_vol_pct as f32;
                if set_endpoint_volume(&ep.id, target).is_ok() {
                    ep.volume_pct = target;
                    self.hid.last_status = format!("AVSG: set {} to {}%", ep.name, self.startup_vol_pct);
                }
            } else if ep.volume_pct > self.max_vol_pct as f32 + 0.5 {
                let cap = self.max_vol_pct as f32;
                if set_endpoint_volume(&ep.id, cap).is_ok() {
                    ep.volume_pct = cap;
                    self.hid.last_status = format!("AVSG: capped {} at {}%", ep.name, self.max_vol_pct);
                }
            }
        }
    }

    fn poll_audio_and_guard(&mut self, ctx: &egui::Context) {
        if self.last_poll.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_poll = Instant::now();
        if let Ok(guard) = self.endpoints_shared.try_lock() {
            let hold = self.vol_hold_until.map(|t| Instant::now() < t).unwrap_or(false);
            let mut next = guard.clone();
            if hold {
                for ep in &mut next {
                    if let Some(prev) = self.endpoints.iter().find(|p| p.id == ep.id) {
                        ep.volume_pct = prev.volume_pct;
                        ep.muted = prev.muted;
                    }
                }
            }
            self.endpoints = next;
        }

        let current_ks01: HashSet<String> = self
            .endpoints
            .iter()
            .filter(|e| e.is_ks01)
            .map(|e| e.id.clone())
            .collect();

        self.enforce_volume_guard(!self.known_ks01_ids.is_empty());

        let is_flashing = self.flash_state.lock().map(|s| s.running).unwrap_or(false);
        if !self.hid.is_connected() {
            self.last_sent_now_playing = String::from("\x01");
            self.prev_rx_frames = None;
            self.usb_streaming = false;
            self.dsp_load_avg_pct = None;
            self.dsp_load_peak_pct = None;
            self.dsp_load_peak_hold_pct = None;
            self.dsp_load_peak_hold_frames = None;
            self.dsp_load_peak_hold_at = None;
            self.timing_max_us = None;
            self.pending_hid_bands.clear();
            if !is_flashing && self.last_reconnect_try.elapsed() >= Duration::from_secs(1) {
                self.last_reconnect_try = Instant::now();
                if self.hid.try_auto_reconnect() {
                    self.sync_from_device();
                    if self.prefs.auto_open_on_connect {
                        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
                        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
                        if self.hidden_to_tray || minimized || !focused {
                            self.hidden_to_tray = false;
                            crate::tray_win::show_main_window();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        }
                    }
                }
            }
        } else {
            if self.last_reconnect_try.elapsed() >= Duration::from_secs(2) {
                self.last_reconnect_try = Instant::now();
                if let Some(st) = self.hid.get_status() {
                    self.usb_streaming = self
                        .prev_rx_frames
                        .map(|prev| st.usb_rx_frames != prev)
                        .unwrap_or(false);
                    self.prev_rx_frames = Some(st.usb_rx_frames);
                    // Reconcile Synced OS volume if Windows usbaudio2.sys dropped SET_CUR after switching outputs
                    let hold = self.vol_hold_until.map(|t| Instant::now() < t).unwrap_or(false);
                    if !hold && (self.vol_mode & 0x01) == 0 {
                        if let Some(ep) = self.endpoints.iter().find(|e| e.is_ks01) {
                            let target_pct = ep.volume_pct.round().clamp(0.0, self.max_vol_pct as f32) as u8;
                            let diff = target_pct.abs_diff(st.vol_pct);
                            if diff >= 1 || ep.muted != st.is_muted {
                                self.hid.set_hw_volume(target_pct, u8::from(ep.muted));
                            }
                        }
                    }
                    self.hw_status = Some(st);
                    ctx.request_repaint();
                }
            }
            if self.tab == Tab::SignalPath && self.last_ext_poll.elapsed() >= Duration::from_millis(500) {
                self.last_ext_poll = Instant::now();
                if let Some(ext) = self.hid.get_ext_status() {
                    let prev_avg = self.dsp_load_avg_pct;
                    let prev_hold = self.dsp_load_peak_hold_pct;
                    let prev_tm = self.timing_max_us;
                    let prev_tf = self.thermal_flags;
                    let prev_bd = self.stream_bit_depth;
                    self.dsp_load_avg_pct = ext.dsp_load_avg_pct;
                    self.dsp_load_peak_pct = ext.dsp_load_peak_pct;
                if let Some((feed, fc, ph, mm, dl, dr)) = self.hid.get_spatial_dsp() {
                    self.xfeed_feed_pct = feed;
                    self.xfeed_cutoff_hz = fc;
                    self.phase_flags = ph;
                    self.mono_maker_hz = mm;
                    self.delay_l_x10 = dl;
                    self.delay_r_x10 = dr;
                }
                if let Some((en, th, rat, atk, rel, knee, mk, ceil, gr)) = self.hid.get_comp_dsp() {
                    self.comp_enabled = en;
                    self.comp_thresh_x10 = th;
                    self.comp_ratio_x10 = rat;
                    self.comp_attack_ms = atk;
                    self.comp_release_ms = rel;
                    self.comp_knee_db = knee;
                    self.comp_makeup_x10 = mk;
                    self.limiter_ceil_x10 = ceil;
                    self.comp_gr_db = gr;
                }
                if let Some((cm, cd, cx, de, df, dt, dc, dq)) = self.hid.get_fx_dsp() {
                    self.color_mode = cm;
                    self.color_drive_pct = cd;
                    self.color_mix_pct = cx;
                    self.deess_enabled = de;
                    self.deess_freq_hz = df;
                    self.deess_thresh_x10 = dt;
                    self.deess_max_cut_x10 = dc;
                    self.deess_q_x100 = dq;
                }
                    self.thermal_flags = ext.thermal_flags;
                    self.stream_bit_depth = ext.bit_depth;
                    if self.live_meters_supported == Some(false) {
                        self.dev_level_valid = ext.level_valid;
                        self.dev_level_dsd = ext.level_dsd;
                        self.dev_level_clip = ext.level_clip;
                        self.dev_peak_lr = ext.level_peak_lr;
                    }
                    update_dsp_load_peak_hold(
                        &mut self.dsp_load_peak_hold_pct,
                        &mut self.dsp_load_peak_hold_frames,
                        &mut self.dsp_load_peak_hold_at,
                        ext.dsp_load_peak_pct,
                        ext.dsp_load_peak_frames,
                        Instant::now(),
                    );
                    update_timing_max_us(&mut self.timing_max_us, ext.timing_us);
                    if self.dsp_load_avg_pct != prev_avg
                        || self.dsp_load_peak_hold_pct != prev_hold
                        || self.timing_max_us != prev_tm
                        || self.thermal_flags != prev_tf
                        || self.stream_bit_depth != prev_bd
                    {
                        ctx.request_repaint();
                    }
                }
            }
            if let Ok(cur) = self.now_playing_shared.lock() {
                let target = if self.oled_now_playing_en { cur.clone() } else { String::new() };
                drop(cur);
                if target != self.last_sent_now_playing {
                    self.last_sent_now_playing = target.clone();
                    self.hid.set_now_playing(&target);
                }
            }
        }
        self.known_ks01_ids = current_ks01;
    }
}

impl eframe::App for OpenKs01App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Ok(mut slot) = self.now_playing_ctx.lock() {
            if slot.is_none() {
                *slot = Some(ctx.clone());
            }
        }
        self.now_playing_en_flag
            .store(self.oled_now_playing_en, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut d) = self.now_playing_dev.lock() {
            *d = self.hid.device_handle();
        }
        if let Ok(mut slot) = self.tray_action.lock() {
            if let Some(act) = slot.take() {
                match act {
                    crate::tray_win::TrayAction::Show => {
                        self.hidden_to_tray = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    crate::tray_win::TrayAction::Quit => {
                        self.force_quit = true;
                        crate::tray_win::remove_tray();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.prefs.minimize_to_tray && !self.force_quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden_to_tray = true;
            self.hid.set_live_poll_wanted(false);
        }
        if !self.did_auto_size {
            if let Some(mon) = ctx.input(|i| i.viewport().monitor_size) {
                self.did_auto_size = true;
                let max_w = (mon.x - 40.0).max(960.0);
                let max_h = (mon.y - 84.0).max(540.0);
                let target_w = (mon.x * 0.80).clamp(1240.0, 1760.0).min(max_w);
                let target_h = (mon.y * 0.82).clamp(660.0, 960.0).min(max_h);
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::Vec2::new(target_w, target_h)));
                let pos = egui::Pos2::new(
                    ((mon.x - target_w) * 0.5).max(8.0),
                    ((mon.y - target_h - 40.0) * 0.5).max(8.0),
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                crate::theme::sync_native_titlebar(
                    crate::theme::bg(),
                    crate::theme::text(),
                    crate::theme::hairline(),
                    !crate::theme::is_light_color(crate::theme::bg()),
                );
            }
        }

        self.poll_audio_and_guard(ctx);
        self.pump_paced_hid(ctx);

        // Consume background HID live meters & animate at true 60 FPS (outside 250ms poll_audio_and_guard!)
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let want_live = !minimized
            && self.hid.is_connected()
            && (self.tab == Tab::SignalPath || (self.tab == Tab::Eq && self.rta_enabled));
        self.hid.set_live_poll_wanted(want_live && self.live_meters_supported != Some(false));
        if want_live && self.live_meters_supported != Some(false) {
            if let Some(lm) = self.hid.take_latest_live_meters() {
                self.live_meters_supported = Some(true);
                self.dev_level_valid = lm.level_valid;
                self.dev_level_dsd = lm.level_dsd;
                self.dev_level_clip = lm.level_clip;
                self.dev_peak_lr = lm.peak_lr;
        self.comp_gr_db = self.comp_gr_db * 0.65 + lm.comp_gr_db * 0.35;
        if lm.comp_gr_db > self.comp_gr_db {
            self.comp_gr_db = lm.comp_gr_db;
        }
        self.deess_gr_db = self.deess_gr_db * 0.65 + lm.deess_gr_db * 0.35;
        if lm.deess_gr_db > self.deess_gr_db {
            self.deess_gr_db = lm.deess_gr_db;
        }
        self.stereo_corr = self.stereo_corr * 0.80 + lm.stereo_corr * 0.20;
        let t_now = self.gr_history_t0.elapsed().as_secs_f64();
        self.gr_history.push_back((t_now, self.comp_gr_db, self.deess_gr_db));
        while let Some(&(t0, _, _)) = self.gr_history.front() {
            if t_now - t0 > 4.2 {
                self.gr_history.pop_front();
            } else {
                break;
            }
        }
                self.dev_spec_valid = lm.spec_valid;
                if lm.spec_valid {
                    self.dev_spec_db = lm.spec_db;
                }
                self.usb_streaming = self
                    .prev_rx_frames
                    .map(|prev| lm.usb_rx_frames != prev)
                    .unwrap_or(self.usb_streaming);
                self.prev_rx_frames = Some(lm.usb_rx_frames);
            }
            let dt = self.last_live_meter_anim.elapsed().as_secs_f32().clamp(0.001, 0.05);
            self.last_live_meter_anim = Instant::now();
            let atk = 1.0 - (-dt / 0.015).exp();
            let rel_drop = 20.0 * dt;
            for i in 0..48 {
                let tgt = if self.dev_spec_valid && !self.dev_level_dsd {
                    self.dev_spec_db[i]
                } else {
                    -96.0
                };
                let cur = self.dev_spec_smooth_db[i];
                self.dev_spec_smooth_db[i] = if tgt >= cur {
                    (cur + (tgt - cur) * atk).clamp(-96.0, 0.0)
                } else {
                    (cur - rel_drop).max(tgt).clamp(-96.0, 0.0)
                };
            }
            if ctx.input(|i| i.focused) {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
        let eq_graph_visible = !minimized
            && (self.tab == Tab::Eq
                || (self.tab == Tab::SignalPath
                    && self.signal_path_state.selected_station
                        == Some(ui::signal_path_tab::StationId::Peq)));
        let ks01_ep_id = self
            .endpoints
            .iter()
            .find(|e| e.is_ks01)
            .map(|e| e.id.clone());
        self.rta
            .sync_lifecycle(self.rta_enabled && eq_graph_visible, ks01_ep_id.as_deref());
        if self.rta_enabled && eq_graph_visible && self.rta.is_running() {
            let focused = ctx.input(|i| i.focused);
            let interval_ms = if focused { 33 } else { 66 };
            ctx.request_repaint_after(Duration::from_millis(interval_ms));
        }

        // Poll background GitHub release check + self-update exit signal
        let mut exit_now = false;
        if let Ok(mut s) = self.update_state.lock() {
            if s.should_exit {
                exit_now = true;
            }
            if let Some(res) = s.latest_result.take() {
                let manual = s.manual_check;
                match res {
                    Ok(rel) => {
                        let app_newer = updater::is_newer_version(&rel.tag, APP_VERSION);
                        let remote_fw = rel
                            .ekf_url
                            .as_deref()
                            .and_then(updater::parse_fw_ver_from_ekf_url);
                        let fw_newer = self.hid.is_connected()
                            && self.fw_version > 0
                            && remote_fw.map(|rv| rv > self.fw_version).unwrap_or(false);
                        if app_newer || fw_newer {
                            self.update_banner_msg = if app_newer {
                                format!("Update {} available", rel.tag)
                            } else {
                                format!(
                                    "Firmware update v{} -> v{} available",
                                    self.fw_version,
                                    remote_fw.unwrap_or(0)
                                )
                            };
                            self.available_release = Some(rel);
                            self.show_update_modal = true;
                        } else if manual {
                            self.update_banner_msg = format!("Up to date (v{APP_VERSION})");
                        }
                    }
                    Err(e) => {
                        if manual {
                            self.update_banner_msg = e;
                        }
                    }
                }
            }
        }
        if exit_now {
            self.force_quit = true;
            crate::tray_win::remove_tray();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        ctx.request_repaint_after(Duration::from_millis(500));

        let top_frame = egui::Frame::none()
            .fill(crate::theme::bg())
            .stroke(egui::Stroke::new(1.0_f32, crate::theme::hairline()))
            .inner_margin(egui::Margin::symmetric(12.0, 6.0));
        egui::TopBottomPanel::top("top_bar").frame(top_frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("OpenKS01").strong().color(crate::theme::text()));
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                for (t, label) in [
                    (Tab::Eq, "Parametric EQ"),
                    (Tab::SignalPath, "Signal Path"),
                    (Tab::Hardware, "DAC & Safety"),
                    (Tab::ButtonsAndOled, "OLED & Buttons"),
                    (Tab::UsbAndFirmware, "Firmware & USB"),
                ] {
                    let active = self.tab == t;
                    let text = egui::RichText::new(label)
                        .color(if active { crate::theme::accent_on_surface() } else { crate::theme::dim() });
                    let btn = egui::Button::new(text)
                        .fill(if active { crate::theme::surface() } else { crate::theme::bg() })
                        .stroke(egui::Stroke::new(1.0_f32, if active { crate::theme::accent() } else { egui::Color32::TRANSPARENT }))
                        .rounding(egui::Rounding::same(2.0));
                    if ui.add(btn).clicked() {
                        self.tab = t;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(egui::RichText::new("Guide").color(crate::theme::dim_on_surface()))
                        .on_hover_text("Open Quick Guide (README)")
                        .clicked()
                    {
                        self.show_welcome_modal = true;
                    }
                    if ui
                        .button(egui::RichText::new("Telegram").color(crate::theme::accent_on_surface()))
                        .on_hover_text("Join OpenAudio Community on Telegram")
                        .clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://t.me/+m1FEYT45oIA4Zjg1"));
                    }
                    if ui
                        .button(egui::RichText::new("Keys").color(crate::theme::dim_on_surface()))
                        .on_hover_text("Keyboard & Navigation Guide")
                        .clicked()
                    {
                        self.show_keybinds_modal = !self.show_keybinds_modal;
                    }
                    if let Some(rel) = self.available_release.clone() {
                        let upd_btn = egui::Button::new(
                            egui::RichText::new(format!("Update {}", rel.tag)).strong().color(crate::theme::accent_on_fill()),
                        )
                        .fill(crate::theme::accent_fill())
                        .stroke(egui::Stroke::new(1.0_f32, crate::theme::accent()))
                        .rounding(egui::Rounding::same(2.0));
                        if ui.add(upd_btn).clicked() {
                            self.show_update_modal = true;
                        }
                    }
                    if self.auto_save_flash && self.flash_dirty && self.hid.connected_label.is_some() {
                        let now = Instant::now();
                        match self.dirty_since {
                            None => self.dirty_since = Some(now),
                            Some(t) if now.duration_since(t) >= Duration::from_secs(3) => {
                                self.hid.save_to_flash();
                                self.flash_dirty = false;
                                self.dirty_since = None;
                            }
                            _ => {}
                        }
                    } else if !self.flash_dirty {
                        self.dirty_since = None;
                    }
                    if self.flash_dirty {
                        let save_btn = egui::Button::new(
                            egui::RichText::new("Save Flash").strong().color(crate::theme::accent_on_fill()),
                        )
                        .fill(crate::theme::accent_fill())
                        .stroke(egui::Stroke::new(1.0_f32, crate::theme::accent()))
                        .rounding(egui::Rounding::same(2.0));
                        if ui.add(save_btn).clicked() {
                            self.hid.save_to_flash();
                            self.flash_dirty = false;
                            self.dirty_since = None;
                        }
                    } else {
                        ui.label(egui::RichText::new("Saved").color(crate::theme::dim()));
                    }
                    ui.checkbox(&mut self.auto_save_flash, "Auto 3s")
                        .on_hover_text("Optional: automatically save to NOR Flash 3 seconds after last change (default OFF for flash longevity)");
                    ui.separator();
                    let (status_txt, status_col) = if let Some(lbl) = &self.hid.connected_label {
                        (format!("HID: {lbl}"), ok_col())
                    } else {
                        ("Demo Mode".to_string(), crate::theme::dim())
                    };
                    if ui.available_width() > 28.0 {
                        ui.add(
                            egui::Label::new(egui::RichText::new(&status_txt).color(status_col))
                                .truncate(),
                        )
                        .on_hover_text(&status_txt);
                    }
                });
            });
        });

        let bot_frame = egui::Frame::none()
            .fill(crate::theme::bg())
            .stroke(egui::Stroke::new(1.0_f32, crate::theme::hairline()))
            .inner_margin(egui::Margin::symmetric(12.0, 4.0));
        egui::TopBottomPanel::bottom("status_bar").frame(bot_frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.hid.last_status).small().color(crate::theme::dim()));
                if let Ok(np) = self.now_playing_shared.lock() {
                    if !np.is_empty() {
                        ui.separator();
                        let np_txt = format!("Now Playing: {np}");
                        ui.add(
                            egui::Label::new(egui::RichText::new(&np_txt).small().color(crate::theme::text()))
                                .truncate(),
                        )
                        .on_hover_text(&np_txt);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("OpenKS01 v{APP_VERSION} - Timothy Kenneth (tkpch04)"))
                            .small()
                            .color(crate::theme::dim()),
                    )
                    .on_hover_text("https://github.com/tkpch04/open-ks01");
                });
            });
        });

        let center_frame = egui::Frame::none()
            .fill(crate::theme::bg())
            .inner_margin(egui::Margin::symmetric(12.0, 8.0));
        egui::CentralPanel::default().frame(center_frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::Eq => ui::eq_tab::show(self, ui),
                Tab::SignalPath => ui::signal_path_tab::show(self, ui),
                Tab::Hardware => ui::hardware_tab::show(self, ui),
                Tab::ButtonsAndOled => ui::oled_tab::show(self, ui),
                Tab::UsbAndFirmware => ui::firmware_tab::show(self, ui),
            });
        });

        ui::modals::show(self, ctx);
    }
}

pub fn bands_eq_wire(a: PeqBand, b: PeqBand) -> bool {
    a.kind == b.kind
        && a.ch == b.ch
        && (a.freq_hz.round() as u16) == (b.freq_hz.round() as u16)
        && ((a.gain_db * 10.0).round() as i16) == ((b.gain_db * 10.0).round() as i16)
        && ((a.q * 100.0).round() as u16) == ((b.q * 100.0).round() as u16)
}

pub fn update_dsp_load_peak_hold(
    hold: &mut Option<f32>,
    hold_frames: &mut Option<u16>,
    hold_at: &mut Option<Instant>,
    sample: Option<f32>,
    sample_frames: Option<u16>,
    now: Instant,
) {
    let Some(pk) = sample else {
        *hold = None;
        *hold_frames = None;
        *hold_at = None;
        return;
    };
    let expired = hold_at
        .map(|t| now.saturating_duration_since(t) >= Duration::from_secs(3))
        .unwrap_or(true);
    if expired || hold.map(|h| pk >= h).unwrap_or(true) {
        *hold = Some(pk);
        *hold_frames = sample_frames;
        *hold_at = Some(now);
    }
}

pub fn update_timing_max_us(latched: &mut Option<[u16; 4]>, sample: Option<[u16; 4]>) {
    let Some(s) = sample else {
        *latched = None;
        return;
    };
    *latched = Some(match *latched {
        Some(prev) => [
            prev[0].max(s[0]),
            prev[1].max(s[1]),
            prev[2].max(s[2]),
            prev[3].max(s[3]),
        ],
        None => s,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_max_latches_and_clears_on_older_fw() {
        let mut latched = None;
        update_timing_max_us(&mut latched, Some([400, 120, 45, 200]));
        assert_eq!(latched, Some([400, 120, 45, 200]));
        update_timing_max_us(&mut latched, Some([250, 300, 10, 150]));
        assert_eq!(latched, Some([400, 300, 45, 200]));
        update_timing_max_us(&mut latched, None);
        assert_eq!(latched, None);
    }

    #[test]
    fn peak_hold_keeps_spike_for_3s_then_drops() {
        let t0 = Instant::now();
        let mut hold = None;
        let mut hold_fr = None;
        let mut hold_at = None;
        update_dsp_load_peak_hold(&mut hold, &mut hold_fr, &mut hold_at, Some(42.5), Some(48), t0);
        assert_eq!(hold, Some(42.5));
        assert_eq!(hold_fr, Some(48));

        update_dsp_load_peak_hold(&mut hold, &mut hold_fr, &mut hold_at, Some(20.0), Some(48), t0 + Duration::from_secs(2));
        assert_eq!(hold, Some(42.5));
        assert_eq!(hold_fr, Some(48));

        update_dsp_load_peak_hold(&mut hold, &mut hold_fr, &mut hold_at, Some(55.0), Some(2), t0 + Duration::from_millis(2500));
        assert_eq!(hold, Some(55.0));
        assert_eq!(hold_fr, Some(2));

        update_dsp_load_peak_hold(&mut hold, &mut hold_fr, &mut hold_at, Some(18.0), Some(48), t0 + Duration::from_millis(5600));
        assert_eq!(hold, Some(18.0));
        assert_eq!(hold_fr, Some(48));

        update_dsp_load_peak_hold(&mut hold, &mut hold_fr, &mut hold_at, None, None, t0 + Duration::from_secs(6));
        assert_eq!(hold, None);
        assert_eq!(hold_fr, None);
    }
}
