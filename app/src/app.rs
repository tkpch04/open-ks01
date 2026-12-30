use crate::audio_win::{list_render_endpoints, set_endpoint_volume, AudioEndpointInfo};
use crate::flasher::FlashProgress;
use crate::hid::{DeviceStatus, Ks01HidClient};
use crate::media_win;
use crate::peq::{default_slots, flat_bands, min_bands_for_slot, parse_equalizer_apo, PresetSlot, NUM_BANDS, NUM_SLOTS};
use crate::theme::{ACCENT, ACCENT_FILL, BG_BLACK, HAIRLINE, OK_GREEN, SURFACE, TEXT_DIM, TEXT_PRIMARY};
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
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PRESETS_DIR: &str = "presets";
pub const DEFAULT_EKF_PATH: &str = "open_ks01.ekf";

#[derive(PartialEq, Eq)]
pub enum Tab {
    Eq,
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
    pub show_update_modal: bool,
    pub available_release: Option<ReleaseInfo>,
    pub update_state: Arc<Mutex<UpdateWorkerState>>,
    pub update_banner_msg: String,
    pub visible_bands: usize,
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
    pub known_ks01_ids: HashSet<String>,
    pub safety_guard_active: bool,
    pub last_poll: Instant,

    // Firmware flasher & status
    pub ekf_path: String,
    pub ekf_check_output: String,
    pub flash_state: Arc<Mutex<FlashProgress>>,
    pub export_notice: String,
    pub now_playing_shared: Arc<Mutex<String>>,
    pub last_sent_now_playing: String,
    pub oled_now_playing_en: bool,
}

impl OpenKs01App {
    pub fn new() -> Self {
        let slots = default_slots();
        let endpoints = list_render_endpoints();
        let known_ks01_ids = endpoints
            .iter()
            .filter(|e| e.is_ks01)
            .map(|e| e.id.clone())
            .collect();

        let now_playing_shared = Arc::new(Mutex::new(String::new()));
        let bg_np = Arc::clone(&now_playing_shared);
        std::thread::spawn(move || loop {
            let txt = media_win::get_now_playing_text().unwrap_or_default();
            if let Ok(mut guard) = bg_np.lock() {
                if *guard != txt {
                    *guard = txt;
                }
            }
            std::thread::sleep(Duration::from_millis(1200));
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
            show_update_modal: false,
            available_release: None,
            update_state: Arc::new(Mutex::new(UpdateWorkerState::default())),
            update_banner_msg: String::new(),
            visible_bands,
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
            known_ks01_ids,
            safety_guard_active: false,
            last_poll: Instant::now(),
            ekf_path: DEFAULT_EKF_PATH.to_string(),
            ekf_check_output: String::new(),
            flash_state: Arc::new(Mutex::new(FlashProgress::default())),
            export_notice: String::new(),
            now_playing_shared,
            last_sent_now_playing: String::from("\x01"),
            oled_now_playing_en: true,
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
            self.hw_status = Some(st);
            if let Some(ext) = self.hid.get_ext_status() {
                self.fw_version = ext.fw_version;
                self.stereo_width_pct = ext.stereo_width_pct;
                self.loudness_pct = ext.loudness_pct;
                self.rate_profile_en = ext.rate_profile_en;
                self.prof_filter = ext.prof_filter;
                self.prof_dpll = ext.prof_dpll;
                if !ext.active_slot_name.is_empty() && self.active_slot < NUM_SLOTS {
                    self.slots[self.active_slot].name = ext.active_slot_name.clone();
                    self.slot_rename_buf = ext.active_slot_name;
                }
            }
            self.flash_dirty = false;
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
        for (i, &b) in s.bands.iter().enumerate() {
            self.hid.set_peq_band(i, b);
        }
        self.flash_dirty = true;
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

    fn poll_audio_and_guard(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_poll = Instant::now();
        self.endpoints = list_render_endpoints();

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
            if !is_flashing && self.last_reconnect_try.elapsed() >= Duration::from_secs(1) {
                self.last_reconnect_try = Instant::now();
                if self.hid.try_auto_reconnect() {
                    self.sync_from_device();
                }
            }
        } else {
            if self.last_reconnect_try.elapsed() >= Duration::from_secs(2) {
                self.last_reconnect_try = Instant::now();
                if let Some(st) = self.hid.get_status() {
                    self.hw_status = Some(st);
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
        self.poll_audio_and_guard();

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
                        if updater::is_newer_version(&rel.tag, APP_VERSION) {
                            self.update_banner_msg = format!("Update {} available", rel.tag);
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
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        ctx.request_repaint_after(Duration::from_millis(500));

        let top_frame = egui::Frame::none()
            .fill(BG_BLACK)
            .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
            .inner_margin(egui::Margin::symmetric(12.0, 6.0));
        egui::TopBottomPanel::top("top_bar").frame(top_frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("OpenKS01").strong().color(TEXT_PRIMARY));
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                for (t, label) in [
                    (Tab::Eq, "Parametric EQ"),
                    (Tab::Hardware, "DAC & Safety"),
                    (Tab::ButtonsAndOled, "OLED & Buttons"),
                    (Tab::UsbAndFirmware, "Firmware & USB"),
                ] {
                    let active = self.tab == t;
                    let text = egui::RichText::new(label)
                        .color(if active { ACCENT } else { TEXT_DIM });
                    let btn = egui::Button::new(text)
                        .fill(if active { SURFACE } else { BG_BLACK })
                        .stroke(egui::Stroke::new(1.0_f32, if active { ACCENT } else { egui::Color32::TRANSPARENT }))
                        .rounding(egui::Rounding::same(2.0));
                    if ui.add(btn).clicked() {
                        self.tab = t;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(egui::RichText::new("Guide").color(TEXT_DIM))
                        .on_hover_text("Open Quick Guide (README)")
                        .clicked()
                    {
                        self.show_welcome_modal = true;
                    }
                    if let Some(rel) = self.available_release.clone() {
                        let upd_btn = egui::Button::new(
                            egui::RichText::new(format!("Update {}", rel.tag)).strong().color(ACCENT),
                        )
                        .fill(ACCENT_FILL)
                        .stroke(egui::Stroke::new(1.0_f32, ACCENT))
                        .rounding(egui::Rounding::same(2.0));
                        if ui.add(upd_btn).clicked() {
                            self.show_update_modal = true;
                        }
                    }
                    if self.flash_dirty {
                        let save_btn = egui::Button::new(
                            egui::RichText::new("Save Flash").strong().color(ACCENT),
                        )
                        .fill(ACCENT_FILL)
                        .stroke(egui::Stroke::new(1.0_f32, ACCENT))
                        .rounding(egui::Rounding::same(2.0));
                        if ui.add(save_btn).clicked() {
                            self.hid.save_to_flash();
                            self.flash_dirty = false;
                        }
                    } else {
                        ui.label(egui::RichText::new("Saved").color(TEXT_DIM));
                    }
                    ui.separator();
                    if let Some(lbl) = &self.hid.connected_label {
                        ui.colored_label(OK_GREEN, format!("HID: {lbl}"));
                    } else {
                        ui.colored_label(TEXT_DIM, "Demo Mode");
                    }
                });
            });
        });

        let bot_frame = egui::Frame::none()
            .fill(BG_BLACK)
            .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
            .inner_margin(egui::Margin::symmetric(12.0, 4.0));
        egui::TopBottomPanel::bottom("status_bar").frame(bot_frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.hid.last_status).small().color(TEXT_DIM));
                if let Ok(np) = self.now_playing_shared.lock() {
                    if !np.is_empty() {
                        ui.separator();
                        ui.label(egui::RichText::new(format!("Now Playing: {np}")).small().color(TEXT_PRIMARY));
                    }
                }
            });
        });

        let center_frame = egui::Frame::none()
            .fill(BG_BLACK)
            .inner_margin(egui::Margin::symmetric(12.0, 12.0));
        egui::CentralPanel::default().frame(center_frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::Eq => ui::eq_tab::show(self, ui),
                Tab::Hardware => ui::hardware_tab::show(self, ui),
                Tab::ButtonsAndOled => ui::oled_tab::show(self, ui),
                Tab::UsbAndFirmware => ui::firmware_tab::show(self, ui),
            });
        });

        ui::modals::show(self, ctx);
    }
}
