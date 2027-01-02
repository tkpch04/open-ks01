// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "hid_protocol.h"
#include "safety_boot.h"
#include <math.h>
#include <string.h>

static uint16_t rd_u16(const uint8_t *p) { return (uint16_t)(p[0] | ((uint16_t)p[1] << 8)); }
static int16_t  rd_i16(const uint8_t *p) { return (int16_t)rd_u16(p); }
static void wr_u16(uint8_t *p, uint16_t v) { p[0] = (uint8_t)(v & 0xFFu); p[1] = (uint8_t)(v >> 8); }
static void wr_i16(uint8_t *p, int16_t v)  { wr_u16(p, (uint16_t)v); }
static void wr_u32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)(v & 0xFFu);
    p[1] = (uint8_t)((v >> 8) & 0xFFu);
    p[2] = (uint8_t)((v >> 16) & 0xFFu);
    p[3] = (uint8_t)((v >> 24) & 0xFFu);
}

static void load_active_slot_into_peq(ks01_device_state_t *dev, bool reset_state) {
    uint8_t slot_idx = (dev->cfg.active_slot < KS01_PRESET_SLOTS) ? dev->cfg.active_slot : 0u;
    const ks01_preset_slot_t *slot = &dev->cfg.slots[slot_idx];
    peq_band_cfg_t unpacked[PEQ_NUM_BANDS];
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        unpacked[i] = ks01_band_unpack(slot->bands[i]);
    }
    float preamp = (float)slot->preamp_x10 / 10.0f;
    float balance = (float)slot->balance_x10 / 10.0f;

    peq_set_width_and_loudness(&dev->peq, dev->cfg.stereo_width_pct, dev->cfg.loudness_pct);
    peq_update_loudness_atten(&dev->peq, dev->last_atten);

    if (reset_state) {
        peq_set_preamp(&dev->peq, preamp, dev->cfg.peq_enabled != 0u);
        peq_set_balance_and_limiter(&dev->peq, balance, slot->soft_clip != 0u);
        peq_set_extras(&dev->peq, slot->auto_headroom != 0u, slot->crossfeed);
        for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
            peq_set_band(&dev->peq, i, unpacked[i]);
        }
        peq_reset_state(&dev->peq);
    } else {
        peq_stage_slot_swap(
            &dev->peq,
            unpacked,
            preamp,
            dev->cfg.peq_enabled != 0u,
            balance,
            slot->soft_clip != 0u,
            slot->auto_headroom != 0u,
            slot->crossfeed
        );
    }
    peq_set_spatial(
        &dev->peq,
        dev->cfg.xfeed_feed_pct,
        dev->cfg.xfeed_cutoff_hz,
        dev->cfg.phase_flags,
        dev->cfg.mono_maker_hz,
        dev->cfg.delay_l_x10,
        dev->cfg.delay_r_x10
    );
    peq_set_comp(
        &dev->peq,
        dev->cfg.comp_enabled != 0u,
        dev->cfg.comp_thresh_x10,
        dev->cfg.comp_ratio_x10,
        dev->cfg.comp_attack_ms,
        dev->cfg.comp_release_ms,
        dev->cfg.comp_knee_db,
        dev->cfg.comp_makeup_x10,
        dev->cfg.limiter_ceil_x10
    );
    peq_set_fx(
        &dev->peq,
        dev->cfg.color_mode,
        dev->cfg.color_drive_pct,
        dev->cfg.color_mix_pct,
        dev->cfg.deess_enabled != 0u,
        dev->cfg.deess_freq_hz,
        dev->cfg.deess_thresh_x10,
        dev->cfg.deess_max_cut_x10,
        dev->cfg.deess_q_x100
    );
}

uint8_t ks01_rate_tier(uint32_t fs_hz) {
    if (fs_hz >= 352800u) return 2u;
    if (fs_hz >= 88200u)  return 1u;
    return 0u;
}

uint16_t ks01_dsp_cycles_to_permille(uint32_t cycles, uint32_t frames, uint32_t fs_hz) {
    if (frames == 0u || fs_hz == 0u) return 0u;
    /* Core clock is 528 MHz (MIMXRT1052CVL5B Industrial rated; SysTick RVR = 528000 - 1) */
    uint64_t budget = ((uint64_t)frames * 528000000ULL) / (uint64_t)fs_hz;
    if (budget == 0u) return 0u;
    uint64_t pm = ((uint64_t)cycles * 1000ULL) / budget;
    return (pm > 65535ULL) ? 65535u : (uint16_t)pm;
}

uint16_t ks01_cycles_to_us_sat(uint32_t cycles) {
    uint32_t us = cycles / 528u;
    return (us > 65535u) ? 65535u : (uint16_t)us;
}

static float effective_slot_preamp_db(const ks01_device_state_t *dev, uint8_t slot_idx) {
    if (!dev || slot_idx >= KS01_PRESET_SLOTS) return 0.0f;
    const ks01_preset_slot_t *s = &dev->cfg.slots[slot_idx];
    float pre = (float)s->preamp_x10 / 10.0f;
    if (s->auto_headroom && slot_idx == dev->cfg.active_slot && dev->peq.auto_trim_db < pre) {
        return dev->peq.auto_trim_db;
    }
    return pre;
}

float ks01_peq_toggle_jump_db(const ks01_device_state_t *dev) {
    if (!dev || !dev->cfg.peq_enabled) return 0.0f;
    float eff = effective_slot_preamp_db(dev, dev->cfg.active_slot);
    return (eff < 0.0f) ? -eff : 0.0f;
}

float ks01_slot_switch_jump_db(const ks01_device_state_t *dev, uint8_t next_slot) {
    if (!dev || !dev->cfg.peq_enabled || next_slot >= KS01_PRESET_SLOTS) return 0.0f;
    float cur_eff = effective_slot_preamp_db(dev, dev->cfg.active_slot);
    float next_pre = (float)dev->cfg.slots[next_slot].preamp_x10 / 10.0f;
    return (next_pre > cur_eff) ? (next_pre - cur_eff) : 0.0f;
}

void ks01_device_apply_rate_profile(ks01_device_state_t *dev) {
    if (!dev || !dev->cfg.rate_profile_en) return;
    uint8_t tier = ks01_rate_tier(dev->sample_rate_hz);
    uint8_t filt = dev->cfg.prof_filter[tier];
    uint8_t dpll = dev->cfg.prof_dpll[tier];
    if (filt >= 7u) filt = 1u;
    if (dpll > 15u) dpll = 5u;
    dev->cfg.dac_filter = filt;
    dev->cfg.dpll_bandwidth = dpll;
    if (dev->i2c) {
        (void)es9038_set_filter(dev->i2c, (es9038_filter_t)filt);
        (void)es9038_set_dpll_bandwidth(dev->i2c, dpll);
    }
}

/* Exact Windows CoreAudio -50..0 dB perceptual taper (0.5 dB per step) */
static const uint8_t k_atten_to_win_pct[101] = {
    100, 97, 93, 90, 87, 84, 81, 78, 75, 73,
     70, 68, 65, 63, 61, 59, 57, 55, 53, 51,
     49, 47, 46, 44, 43, 41, 40, 38, 37, 35,
     34, 33, 32, 31, 29, 28, 27, 26, 25, 24,
     23, 22, 22, 21, 20, 19, 18, 18, 17, 16,
     16, 15, 14, 14, 13, 13, 12, 12, 11, 11,
     10, 10,  9,  9,  8,  8,  8,  7,  7,  7,
      6,  6,  6,  5,  5,  5,  4,  4,  4,  4,
      3,  3,  3,  3,  2,  2,  2,  2,  2,  1,
      1,  1,  1,  1,  1,  1,  0,  0,  0,  0, 0
};

uint8_t ks01_atten_to_pct(uint8_t atten) {
    return (atten <= 100u) ? k_atten_to_win_pct[atten] : 0u;
}

/* Exact perceptual x^3 curve: dB = 60*log10(pct/100), 0.5 dB steps => atten = round(-120*log10(pct/100)), clamped 0..160 */
static const uint8_t k_log_x3_atten[101] = {
    0xFFu, 160u, 160u, 160u, 160u, 156u, 147u, 139u, 132u, 125u, 120u,
    115u, 110u, 106u, 102u,  99u,  95u,  92u,  89u,  87u,  84u,
     81u,  79u,  77u,  74u,  72u,  70u,  68u,  66u,  65u,  63u,
     61u,  59u,  58u,  56u,  55u,  53u,  52u,  50u,  49u,  48u,
     46u,  45u,  44u,  43u,  42u,  40u,  39u,  38u,  37u,  36u,
     35u,  34u,  33u,  32u,  31u,  30u,  29u,  28u,  28u,  27u,
     26u,  25u,  24u,  23u,  22u,  22u,  21u,  20u,  19u,  19u,
     18u,  17u,  16u,  16u,  15u,  14u,  14u,  13u,  12u,  12u,
     11u,  10u,  10u,   9u,   8u,   8u,   7u,   7u,   6u,   5u,
      5u,   4u,   4u,   3u,   3u,   2u,   2u,   1u,   1u,   0u
};

uint8_t ks01_pct_to_atten_curve(uint8_t pct, bool log_curve) {
    if (pct == 0u) return 0xFFu;
    if (pct >= 100u) return 0u;
    if (log_curve) {
        return k_log_x3_atten[pct];
    }
    for (uint8_t a = 0u; a <= 100u; ++a) {
        if (k_atten_to_win_pct[a] <= pct) return a;
    }
    return 100u;
}

uint8_t ks01_pct_to_atten(uint8_t pct) {
    return ks01_pct_to_atten_curve(pct, false);
}

void ks01_device_apply_config(ks01_device_state_t *dev) {
    if (dev->current_vol_pct > dev->cfg.max_vol_pct) {
        dev->current_vol_pct = dev->cfg.max_vol_pct;
    }
    dev->oled_sleeping = false;
    dev->last_ui_activity_ms = ks01_millis();
    dev->target_atten = ks01_pct_to_atten_curve(dev->current_vol_pct, (dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u);
    dev->last_atten = dev->target_atten;
    load_active_slot_into_peq(dev, true);
    if (dev->cfg.rate_profile_en) {
        ks01_device_apply_rate_profile(dev);
    }
    if (dev->i2c) {
        es9038_set_filter(dev->i2c, (es9038_filter_t)dev->cfg.dac_filter);
        es9038_set_thd_comp(dev->i2c, dev->cfg.thd_c2, dev->cfg.thd_c3);
        es9038_set_dpll_bandwidth(dev->i2c, dev->cfg.dpll_bandwidth);
        es9038_set_anti_standby(dev->i2c, dev->cfg.anti_standby != 0u);
        es9038_set_volume_attenuation(dev->i2c, dev->last_atten);
        oled_set_power(&dev->oled, dev->i2c, dev->cfg.oled_enabled != 0u);
        oled_set_brightness(&dev->oled, dev->i2c, dev->cfg.oled_brightness);
        oled_set_flip_180(&dev->oled, dev->i2c, dev->cfg.oled_flip_180 != 0u);
    } else {
        dev->oled.power_on = dev->cfg.oled_enabled != 0u;
        dev->oled.brightness = dev->cfg.oled_brightness;
        dev->oled.flip_180 = dev->cfg.oled_flip_180 != 0u;
    }
    oled_render_status(
        &dev->oled,
        dev->sample_rate_hz,
        dev->is_dsd,
        dev->current_vol_pct,
        dev->cfg.slots[dev->cfg.active_slot].name,
        dev->cfg.dac_filter
    );
    if (dev->i2c) {
        oled_flush_burst(&dev->oled, dev->i2c);
    }
}

void ks01_device_init_state(ks01_device_state_t *dev, const ks01_i2c_ops_t *i2c) {
    memset(dev, 0, sizeof(*dev));
    dev->i2c = i2c;
    dev->sample_rate_hz = 48000u;
    ks01_cfg_load_defaults(&dev->cfg);
    dev->current_vol_pct = dev->cfg.startup_vol_pct;
    peq_init(&dev->peq, dev->sample_rate_hz);
    ks01_device_apply_config(dev);
}

int ks01_hid_handle_packet(
    ks01_device_state_t *dev,
    const uint8_t req[KS01_HID_PAYLOAD_LEN],
    uint8_t resp[KS01_HID_PAYLOAD_LEN]
) {
    memset(resp, 0, KS01_HID_PAYLOAD_LEN);
    uint8_t cmd = req[0];
    resp[0] = cmd;
    resp[1] = 0u;

    uint8_t slot_idx = (dev->cfg.active_slot < KS01_PRESET_SLOTS) ? dev->cfg.active_slot : 0u;
    ks01_preset_slot_t *slot = &dev->cfg.slots[slot_idx];

    switch (cmd) {
    case HID_CMD_GET_STATUS:
        wr_u32(&resp[2], dev->sample_rate_hz);
        resp[6] = dev->cfg.peq_enabled;
        wr_i16(&resp[7], slot->preamp_x10);
        resp[9] = dev->cfg.dac_filter;
        resp[10] = dev->cfg.vol_mode;
        resp[11] = dev->cfg.max_vol_pct;
        resp[12] = dev->cfg.startup_vol_pct;
        resp[13] = dev->cfg.oled_enabled;
        resp[14] = dev->cfg.oled_timeout_sec;
        resp[15] = dev->cfg.oled_brightness;
        resp[16] = dev->cfg.oled_flip_180;
        resp[17] = dev->cfg.active_slot;
        resp[18] = dev->cfg.dpll_bandwidth;
        resp[19] = dev->cfg.anti_standby;
        wr_i16(&resp[20], slot->balance_x10);
        resp[22] = slot->soft_clip;
        resp[23] = dev->cfg.soft_ramp;
        resp[24] = dev->dac_chip_id;
        resp[25] = (uint8_t)dev->dac_init_rc;
        resp[26] = (uint8_t)dev->mcu_temp_c;
        resp[27] = dev->current_vol_pct;
        wr_u32(&resp[28], dev->usb_rx_frames);
        wr_u32(&resp[32], dev->dma_eng ? dev->dma_eng->dma_irq_count : 0u);
        wr_u32(&resp[36], dev->usb_audio_peak);
        resp[40] = dev->last_atten;
        wr_u32(&resp[41], dev->dma_eng ? dev->dma_eng->overrun_count : 0u);
        wr_u32(&resp[45], dev->dma_eng ? dev->dma_eng->underrun_count : 0u);
        wr_u16(&resp[49], dev->dma_eng ? (uint16_t)audio_dma_buffered_frames(dev->dma_eng) : 0u);
        resp[51] = (uint8_t)((dev->cfg.oled_mode & 0x0Fu) | ((dev->cfg.oled_marquee_speed & 0x07u) << 4));
        resp[52] = dev->cfg.buttons.vol_up_single;
        resp[53] = dev->cfg.buttons.vol_up_double;
        resp[54] = dev->cfg.buttons.vol_up_long;
        resp[55] = dev->cfg.buttons.vol_dn_single;
        resp[56] = dev->cfg.buttons.vol_dn_double;
        resp[57] = dev->cfg.buttons.vol_dn_long;
        resp[58] = dev->cfg.buttons.both_short;
        resp[59] = dev->cfg.buttons.both_long;
        resp[60] = slot->auto_headroom;
        resp[61] = (uint8_t)((slot->crossfeed & 0x03u) |
                             ((dev->hw_muted || dev->target_atten == 0xFFu) ? 0x40u : 0u) |
                             (dev->is_dsd ? 0x80u : 0u));
        resp[62] = (uint8_t)((dev->peq.auto_trim_db < 0.0f) ? (int)(-dev->peq.auto_trim_db * 10.0f) : 0);
        return 0;

    case HID_CMD_GET_EXT_STATUS:
        resp[2] = KS01_FW_VERSION;
        resp[3] = KS01_PRESET_SLOTS;
        resp[4] = PEQ_NUM_BANDS;
        resp[5] = KS01_CAP_ALL;
        resp[6] = dev->cfg.stereo_width_pct;
        resp[7] = dev->cfg.loudness_pct;
        resp[8] = dev->cfg.rate_profile_en;
        resp[9]  = dev->cfg.prof_filter[0];
        resp[10] = dev->cfg.prof_filter[1];
        resp[11] = dev->cfg.prof_filter[2];
        resp[12] = dev->cfg.prof_dpll[0];
        resp[13] = dev->cfg.prof_dpll[1];
        resp[14] = dev->cfg.prof_dpll[2];
        resp[15] = dev->cfg.active_slot;
        memcpy(&resp[16], slot->name, 16u);
        uint16_t avg_pm = dev->dsp_load_valid ? (uint16_t)(dev->dsp_load_avg_q4 >> 4) : 0u;
        uint16_t peak_pm = dev->dsp_load_peak_pm;
        wr_u16(&resp[32], avg_pm);
        wr_u16(&resp[34], peak_pm);
        dev->dsp_load_peak_pm = 0u;
        wr_u16(&resp[36], dev->max_audio_gap_us);
        wr_u16(&resp[38], dev->max_tud_task_us);
        wr_u16(&resp[40], dev->max_hid_cb_us);
        wr_u16(&resp[42], dev->max_main_other_us);
        wr_u16(&resp[44], dev->dsp_load_peak_frames);
        resp[46] = dev->thermal.flags;
        uint32_t hl = (uint32_t)((dev->hid_peak_l >= 1.0f ? 1.0f : (dev->hid_peak_l < 0.0f ? 0.0f : dev->hid_peak_l)) * 65535.0f);
        uint32_t hr = (uint32_t)((dev->hid_peak_r >= 1.0f ? 1.0f : (dev->hid_peak_r < 0.0f ? 0.0f : dev->hid_peak_r)) * 65535.0f);
        uint8_t lflags = KS01_LEVEL_VALID;
        if (dev->is_dsd) {
            lflags |= KS01_LEVEL_DSD;
            hl = 0u;
            hr = 0u;
        } else if (dev->hid_peak_l >= 0.9999f || dev->hid_peak_r >= 0.9999f) {
            lflags |= KS01_LEVEL_CLIP;
        }
        wr_u16(&resp[47], (uint16_t)hl);
        wr_u16(&resp[49], (uint16_t)hr);
        resp[51] = lflags;
        resp[52] = dev->bit_depth ? dev->bit_depth : 32u;
        dev->hid_peak_l = 0.0f;
        dev->hid_peak_r = 0.0f;
        dev->max_audio_gap_us = 0u;
        dev->max_tud_task_us = 0u;
        dev->max_hid_cb_us = 0u;
        dev->max_main_other_us = 0u;
        dev->dsp_load_peak_frames = 0u;
        return 0;

    case HID_CMD_GET_LIVE_METERS: {
        uint32_t hl = (uint32_t)((dev->hid_peak_l >= 1.0f ? 1.0f : (dev->hid_peak_l < 0.0f ? 0.0f : dev->hid_peak_l)) * 65535.0f);
        uint32_t hr = (uint32_t)((dev->hid_peak_r >= 1.0f ? 1.0f : (dev->hid_peak_r < 0.0f ? 0.0f : dev->hid_peak_r)) * 65535.0f);
        uint8_t lflags = KS01_LEVEL_VALID;
        if (dev->is_dsd) {
            lflags |= KS01_LEVEL_DSD;
            hl = 0u;
            hr = 0u;
        } else {
            lflags |= KS01_LEVEL_SPEC;
            if (dev->hid_peak_l >= 0.9999f || dev->hid_peak_r >= 0.9999f) {
                lflags |= KS01_LEVEL_CLIP;
            }
        }
        wr_u16(&resp[2], (uint16_t)hl);
        wr_u16(&resp[4], (uint16_t)hr);
        resp[6] = lflags;
        resp[7] = KS01_RTA_BANDS;
        if (!dev->is_dsd) {
            memcpy(&resp[8], dev->hid_rta, KS01_RTA_BANDS);
        }
        wr_u32(&resp[56], dev->usb_rx_frames);
        {
            float gr = dev->peq.comp_gr_peak_db;
            if (gr < 0.0f) gr = 0.0f;
            if (gr > 25.5f) gr = 25.5f;
            resp[60] = (uint8_t)(gr * 10.0f + 0.5f);
            dev->peq.comp_gr_peak_db = 0.0f;
        }
        {
            float denom = sqrtf(dev->corr_sum_ll * dev->corr_sum_rr);
            float corr = (denom > 1e-9f) ? (dev->corr_sum_lr / denom) : 1.0f;
            if (corr > 1.0f) corr = 1.0f;
            if (corr < -1.0f) corr = -1.0f;
            resp[61] = (uint8_t)(int8_t)(corr * 100.0f);
            float dgr = dev->peq.deess_gr_peak_db;
            if (dgr < 0.0f) dgr = 0.0f;
            if (dgr > 25.5f) dgr = 25.5f;
            resp[62] = (uint8_t)(dgr * 10.0f + 0.5f);
            dev->peq.deess_gr_peak_db = 0.0f;
            dev->corr_sum_lr = 0.0f;
            dev->corr_sum_ll = 0.0f;
            dev->corr_sum_rr = 0.0f;
        }
        dev->hid_peak_l = 0.0f;
        dev->hid_peak_r = 0.0f;
        dev->hid_spec_active_until_ms = ks01_millis() + 1000u;
        return 0;
    }

    case HID_CMD_SET_PEQ_BAND: {
        uint8_t band = req[1];
        if (band >= PEQ_NUM_BANDS || req[2] > PEQ_BAND_HIGHPASS) {
            resp[1] = 1u;
            return -1;
        }
        uint8_t ch = (req[9] <= PEQ_CH_SIDE) ? req[9] : PEQ_CH_BOTH;
        peq_band_cfg_t cfg = {
            .type = (peq_band_type_t)req[2],
            .ch = ch,
            .freq_hz = (float)rd_u16(&req[3]),
            .gain_db = (float)rd_i16(&req[5]) / 10.0f,
            .q = (float)rd_u16(&req[7]) / 100.0f
        };
        slot->bands[band] = ks01_band_pack(cfg);
        peq_set_band(&dev->peq, band, ks01_band_unpack(slot->bands[band]));
        dev->flash_dirty = true;
        dev->eq_curve_dirty = true;
        resp[2] = band;
        return 0;
    }

    case HID_CMD_GET_PEQ_BAND: {
        uint8_t band = req[1];
        if (band >= PEQ_NUM_BANDS) {
            resp[1] = 1u;
            return -1;
        }
        peq_band_cfg_t c = ks01_band_unpack(slot->bands[band]);
        resp[2] = band;
        resp[3] = (uint8_t)c.type;
        wr_u16(&resp[4], (uint16_t)c.freq_hz);
        wr_i16(&resp[6], (int16_t)(c.gain_db * 10.0f));
        wr_u16(&resp[8], (uint16_t)(c.q * 100.0f));
        resp[10] = c.ch;
        return 0;
    }

    case HID_CMD_SET_PREAMP_DSP: {
        int16_t pre_x10 = rd_i16(&req[1]);
        int16_t bal_x10 = rd_i16(&req[4]);
        if (pre_x10 < -150) pre_x10 = -150;
        if (pre_x10 > 60) pre_x10 = 60;
        if (bal_x10 < -300) bal_x10 = -300;
        if (bal_x10 > 300) bal_x10 = 300;
        slot->preamp_x10 = pre_x10;
        dev->cfg.peq_enabled = req[3] ? 1u : 0u;
        slot->balance_x10 = bal_x10;
        slot->soft_clip = req[6] ? 1u : 0u;
        slot->auto_headroom = req[7] ? 1u : 0u;
        slot->crossfeed = (req[8] <= 3u) ? req[8] : 0u;
        {
            static const uint8_t k_xf_pct[4] = { 0u, 25u, 40u, 55u };
            dev->cfg.xfeed_feed_pct = k_xf_pct[slot->crossfeed];
        }
        peq_set_preamp(&dev->peq, (float)slot->preamp_x10 / 10.0f, dev->cfg.peq_enabled != 0u);
        peq_set_balance_and_limiter(&dev->peq, (float)slot->balance_x10 / 10.0f, slot->soft_clip != 0u);
        peq_set_extras(&dev->peq, slot->auto_headroom != 0u, slot->crossfeed);
        dev->flash_dirty = true;
        dev->eq_curve_dirty = true;
        return 0;
    }

    case HID_CMD_SET_SPATIAL_DSP: {
        uint8_t feed = (req[1] <= 100u) ? req[1] : 100u;
        uint16_t fc = rd_u16(&req[2]);
        if (fc < 300u) fc = 300u;
        if (fc > 1200u) fc = 1200u;
        uint8_t ph = req[4] & (PEQ_PHASE_INV_L | PEQ_PHASE_INV_R);
        uint8_t mm = req[5];
        if (mm != 0u) {
            if (mm < 40u) mm = 40u;
            if (mm > 250u) mm = 250u;
        }
        uint8_t dl = (req[6] <= 20u) ? req[6] : 20u;
        uint8_t dr = (req[7] <= 20u) ? req[7] : 20u;
        dev->cfg.xfeed_feed_pct = feed;
        dev->cfg.xfeed_cutoff_hz = fc;
        dev->cfg.phase_flags = ph;
        dev->cfg.mono_maker_hz = mm;
        dev->cfg.delay_l_x10 = dl;
        dev->cfg.delay_r_x10 = dr;
        slot->crossfeed = (feed == 0u) ? 0u : ((feed <= 30u) ? 1u : ((feed <= 48u) ? 2u : 3u));
        peq_set_spatial(&dev->peq, feed, fc, ph, mm, dl, dr);
        dev->flash_dirty = true;
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_GET_SPATIAL_DSP:
        resp[2] = dev->cfg.xfeed_feed_pct;
        wr_u16(&resp[3], dev->cfg.xfeed_cutoff_hz);
        resp[5] = dev->cfg.phase_flags;
        resp[6] = dev->cfg.mono_maker_hz;
        resp[7] = dev->cfg.delay_l_x10;
        resp[8] = dev->cfg.delay_r_x10;
        return 0;

    case HID_CMD_SET_COMP_DSP: {
        uint8_t en = req[1] ? 1u : 0u;
        int16_t th = rd_i16(&req[2]);
        if (th < -400) th = -400;
        if (th > 0) th = 0;
        uint8_t rat = (req[4] < 10u) ? 10u : ((req[4] > 200u) ? 200u : req[4]);
        uint8_t atk = (req[5] < 1u) ? 1u : ((req[5] > 100u) ? 100u : req[5]);
        uint16_t rel = rd_u16(&req[6]);
        if (rel < 20u) rel = 20u;
        if (rel > 500u) rel = 500u;
        uint8_t knee = (req[8] > 12u) ? 12u : req[8];
        uint8_t mk = (req[9] > 180u) ? 180u : req[9];
        int8_t ceil = (int8_t)req[10];
        if (ceil < -60) ceil = -60;
        if (ceil > 0) ceil = 0;
        dev->cfg.comp_enabled = en;
        dev->cfg.comp_thresh_x10 = th;
        dev->cfg.comp_ratio_x10 = rat;
        dev->cfg.comp_attack_ms = atk;
        dev->cfg.comp_release_ms = rel;
        dev->cfg.comp_knee_db = knee;
        dev->cfg.comp_makeup_x10 = mk;
        dev->cfg.limiter_ceil_x10 = ceil;
        peq_set_comp(&dev->peq, en != 0u, th, rat, atk, rel, knee, mk, ceil);
        dev->flash_dirty = true;
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_GET_COMP_DSP: {
        resp[2] = dev->cfg.comp_enabled;
        wr_i16(&resp[3], dev->cfg.comp_thresh_x10);
        resp[5] = dev->cfg.comp_ratio_x10;
        resp[6] = dev->cfg.comp_attack_ms;
        wr_u16(&resp[7], dev->cfg.comp_release_ms);
        resp[9] = dev->cfg.comp_knee_db;
        resp[10] = dev->cfg.comp_makeup_x10;
        resp[11] = (uint8_t)dev->cfg.limiter_ceil_x10;
        float gr = dev->peq.comp_gr_peak_db;
        if (gr < 0.0f) gr = 0.0f;
        if (gr > 25.5f) gr = 25.5f;
        resp[12] = (uint8_t)(gr * 10.0f + 0.5f);
        return 0;
    }

    case HID_CMD_SET_FX_DSP: {
        uint8_t cm = (req[1] <= 2u) ? req[1] : 0u;
        uint8_t cd = (req[2] <= 100u) ? req[2] : 100u;
        uint8_t cx = (req[3] <= 100u) ? req[3] : 100u;
        uint8_t de = req[4] ? 1u : 0u;
        uint16_t df = rd_u16(&req[5]);
        if (df < 100u) df = 100u;
        if (df > 16000u) df = 16000u;
        int16_t dt = rd_i16(&req[7]);
        if (dt < -400) dt = -400;
        if (dt > 0) dt = 0;
        uint8_t dc = (req[9] <= 120u) ? req[9] : 120u;
        uint16_t dq = rd_u16(&req[10]);
        if (dq < 50u) dq = 50u;
        if (dq > 600u) dq = 600u;
        dev->cfg.color_mode = cm;
        dev->cfg.color_drive_pct = cd;
        dev->cfg.color_mix_pct = cx;
        dev->cfg.deess_enabled = de;
        dev->cfg.deess_freq_hz = df;
        dev->cfg.deess_thresh_x10 = dt;
        dev->cfg.deess_max_cut_x10 = dc;
        dev->cfg.deess_q_x100 = dq;
        peq_set_fx(&dev->peq, cm, cd, cx, de != 0u, df, dt, dc, dq);
        dev->flash_dirty = true;
        return 0;
    }

    case HID_CMD_GET_FX_DSP:
        resp[2] = dev->cfg.color_mode;
        resp[3] = dev->cfg.color_drive_pct;
        resp[4] = dev->cfg.color_mix_pct;
        resp[5] = dev->cfg.deess_enabled;
        wr_u16(&resp[6], dev->cfg.deess_freq_hz);
        wr_i16(&resp[8], dev->cfg.deess_thresh_x10);
        resp[10] = dev->cfg.deess_max_cut_x10;
        wr_u16(&resp[11], dev->cfg.deess_q_x100);
        return 0;

    case HID_CMD_SET_EXT_DSP: {
        uint8_t width = (req[1] <= 200u) ? req[1] : 200u;
        uint8_t loud = (req[2] <= 100u) ? req[2] : 100u;
        uint8_t new_prof_en = req[3] ? 1u : 0u;
        bool prof_changed = (new_prof_en != dev->cfg.rate_profile_en);
        dev->cfg.stereo_width_pct = width;
        dev->cfg.loudness_pct = loud;
        dev->cfg.rate_profile_en = new_prof_en;
        for (int t = 0; t < 3; ++t) {
            uint8_t f = (req[4 + t] < 7u) ? req[4 + t] : 1u;
            uint8_t d = (req[7 + t] <= 15u) ? req[7 + t] : 5u;
            if (f != dev->cfg.prof_filter[t] || d != dev->cfg.prof_dpll[t]) {
                prof_changed = true;
            }
            dev->cfg.prof_filter[t] = f;
            dev->cfg.prof_dpll[t] = d;
        }
        peq_set_width_and_loudness(&dev->peq, width, loud);
        peq_update_loudness_atten(&dev->peq, dev->last_atten);
        if (prof_changed && dev->cfg.rate_profile_en) {
            ks01_device_apply_rate_profile(dev);
        }
        dev->flash_dirty = true;
        if (prof_changed) dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_SET_SLOT_NAME: {
        uint8_t s = req[1];
        if (s >= KS01_PRESET_SLOTS) {
            resp[1] = 1u;
            return -1;
        }
        size_t len = 0u;
        for (size_t i = 0u; i < 15u && req[2u + i] != 0u; ++i) {
            uint8_t ch = req[2u + i];
            dev->cfg.slots[s].name[len++] = (ch >= 0x20u && ch <= 0x7Eu) ? (char)ch : ' ';
        }
        dev->cfg.slots[s].name[len] = '\0';
        dev->flash_dirty = true;
        dev->oled_dirty = true;
        resp[2] = s;
        return 0;
    }

    case HID_CMD_SET_DAC_ADVANCED: {
        uint8_t filt = req[1];
        if (filt >= 7u) {
            resp[1] = 1u;
            return -1;
        }
        dev->cfg.dac_filter = filt;
        dev->cfg.thd_c2 = rd_i16(&req[2]);
        dev->cfg.thd_c3 = rd_i16(&req[4]);
        dev->cfg.dpll_bandwidth = (req[6] > 15u) ? 15u : req[6];
        dev->cfg.anti_standby = req[7] ? 1u : 0u;
        dev->flash_dirty = true;
        dev->dac_cfg_dirty = true;
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_SET_VOLUME_CFG: {
        bool old_log = (dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u;
        bool new_log = (req[1] & KS01_VOL_CURVE_LOG) != 0u;
        dev->cfg.vol_mode = (uint8_t)((req[1] & 0x01u) | (new_log ? KS01_VOL_CURVE_LOG : 0u));
        dev->cfg.max_vol_pct = (req[2] < 10u) ? 10u : ((req[2] > 100u) ? 100u : req[2]);
        dev->cfg.startup_vol_pct = (req[3] > dev->cfg.max_vol_pct) ? dev->cfg.max_vol_pct : req[3];
        dev->cfg.soft_ramp = req[4] ? 1u : 0u;
        if (old_log != new_log && dev->current_vol_pct > 0u) {
            /* Keep current volume % and let the smooth I2C glide ramp directly to the new curve */
            if (dev->current_vol_pct > dev->cfg.max_vol_pct) {
                dev->current_vol_pct = dev->cfg.max_vol_pct;
            }
            dev->target_atten = ks01_pct_to_atten_curve(dev->current_vol_pct, new_log);
            dev->oled_dirty = true;
        } else if (dev->current_vol_pct > dev->cfg.max_vol_pct) {
            dev->current_vol_pct = dev->cfg.max_vol_pct;
            dev->target_atten = ks01_pct_to_atten_curve(dev->current_vol_pct, new_log);
            dev->oled_dirty = true;
        }
        dev->flash_dirty = true;
        return 0;
    }

    case HID_CMD_SET_OLED_CFG: {
        dev->cfg.oled_enabled = req[1] ? 1u : 0u;
        dev->cfg.oled_timeout_sec = req[2];
        dev->cfg.oled_brightness = req[3];
        dev->cfg.oled_flip_180 = req[4] ? 1u : 0u;
        if (req[5] < OLED_MODE_COUNT) {
            dev->cfg.oled_mode = req[5];
        }
        if (req[6] <= 4u) {
            dev->cfg.oled_marquee_speed = req[6];
        }
        dev->flash_dirty = true;
        dev->last_ui_activity_ms = ks01_millis();
        dev->oled_cfg_dirty = true;
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_SAVE_TO_FLASH:
        ks01_cfg_seal(&dev->cfg);
        dev->flash_dirty = false;
        dev->save_flash_requested = true;
        wr_u32(&resp[2], dev->cfg.crc32);
        return 0;

    case HID_CMD_SET_CUSTOM_ART_CHUNK: {
        uint8_t frame = req[1];
        uint8_t chunk = req[2];
        uint8_t len   = req[3];
        uint32_t off  = (uint32_t)chunk * 58u;
        if (!dev->custom_art_buf || frame >= OLED_ART_MAX_FRAMES || len == 0u || len > 58u ||
            (off + (uint32_t)len) > OLED_ART_FRAME_BYTES) {
            resp[1] = 1u;
            return -1;
        }
        memcpy(&dev->custom_art_buf[(uint32_t)frame * OLED_ART_FRAME_BYTES + off], &req[4], len);
        return 0;
    }

    case HID_CMD_COMMIT_CUSTOM_ART: {
        uint8_t count = req[1];
        uint8_t fps   = req[2];
        uint8_t ss    = req[3];
        if (count > OLED_ART_MAX_FRAMES) {
            resp[1] = 1u;
            return -1;
        }
        if (fps < 1u) fps = 1u;
        if (fps > 15u) fps = 15u;
        if (ss > 120u) ss = 120u;
        dev->custom_art_count = count;
        dev->custom_art_fps = fps;
        dev->custom_art_ss_sec = ss;
        dev->save_art_requested = true;
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_SET_TIME: {
        uint8_t h = req[1];
        uint8_t m = req[2];
        uint8_t s = req[3];
        if (h >= 24u || m >= 60u || s >= 60u) {
            resp[1] = 1u;
            return -1;
        }
        dev->clock_synced = true;
        dev->clock_base_sec = (uint32_t)h * 3600u + (uint32_t)m * 60u + (uint32_t)s;
        dev->clock_sync_ms = ks01_millis();
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_SET_WIDGETS: {
        uint8_t count = req[1];
        if (count > OLED_MAX_WIDGETS) count = OLED_MAX_WIDGETS;
        dev->widget_count = count;
        for (uint8_t i = 0u; i < OLED_MAX_WIDGETS; ++i) {
            size_t off = 2u + (size_t)i * 4u;
            uint8_t t = req[off];
            uint8_t x = req[off + 1u];
            uint8_t y = req[off + 2u];
            uint8_t fl = req[off + 3u];
            dev->widgets[i].type = (t <= 13u) ? t : 0u;
            dev->widgets[i].x = (x < OLED_WIDTH) ? x : (OLED_WIDTH - 1u);
            dev->widgets[i].y = (y < OLED_HEIGHT) ? y : (OLED_HEIGHT - 1u);
            dev->widgets[i].flags = fl;
        }
        dev->save_widgets_requested = true;
        dev->oled_dirty = true;
        return 0;
    }

    case HID_CMD_SWITCH_PRESET_SLOT: {
        if (req[1] >= KS01_PRESET_SLOTS) {
            resp[1] = 1u;
            return -1;
        }
        dev->cfg.active_slot = req[1];
        dev->flash_dirty = true;
        load_active_slot_into_peq(dev, false);
        dev->eq_curve_dirty = true;
        dev->oled_dirty = true;
        resp[2] = dev->cfg.active_slot;
        return 0;
    }

    case HID_CMD_SET_BUTTON_MAP: {
        dev->cfg.buttons.vol_up_single = (req[1] < BTN_ACT_COUNT) ? req[1] : BTN_ACT_NONE;
        dev->cfg.buttons.vol_up_double = (req[2] < BTN_ACT_COUNT) ? req[2] : BTN_ACT_NONE;
        dev->cfg.buttons.vol_up_long   = (req[3] < BTN_ACT_COUNT) ? req[3] : BTN_ACT_NONE;
        dev->cfg.buttons.vol_dn_single = (req[4] < BTN_ACT_COUNT) ? req[4] : BTN_ACT_NONE;
        dev->cfg.buttons.vol_dn_double = (req[5] < BTN_ACT_COUNT) ? req[5] : BTN_ACT_NONE;
        dev->cfg.buttons.vol_dn_long   = (req[6] < BTN_ACT_COUNT) ? req[6] : BTN_ACT_NONE;
        dev->cfg.buttons.both_short    = (req[7] < BTN_ACT_COUNT) ? req[7] : BTN_ACT_NONE;
        dev->cfg.buttons.both_long     = (req[8] < BTN_ACT_COUNT) ? req[8] : BTN_ACT_NONE;
        dev->flash_dirty = true;
        return 0;
    }

    case HID_CMD_FACTORY_RESET:
        ks01_cfg_load_defaults(&dev->cfg);
        dev->current_vol_pct = dev->cfg.startup_vol_pct;
        dev->target_atten = ks01_pct_to_atten_curve(dev->current_vol_pct, (dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u);
        load_active_slot_into_peq(dev, false);
        dev->flash_dirty = true;
        dev->dac_cfg_dirty = true;
        dev->oled_cfg_dirty = true;
        dev->oled_dirty = true;
        return 0;

    case HID_CMD_SET_NOW_PLAYING: {
        char tmp[62];
        size_t len = 0u;
        for (size_t i = 0u; i < 61u && req[1u + i] != 0u; ++i) {
            uint8_t ch = req[1u + i];
            tmp[len++] = (ch >= 0x20u && ch <= 0x7Eu) ? (char)ch : ' ';
        }
        tmp[len] = '\0';
        if (strcmp(dev->now_playing, tmp) != 0) {
            memcpy(dev->now_playing, tmp, len + 1u);
            dev->marquee_px = 0u;
            dev->oled_dirty = true;
        }
        return 0;
    }

    case HID_CMD_SET_HW_VOLUME: {
        uint8_t pct = req[1];
        uint8_t mute_arg = req[2];
        if (pct <= 100u) {
            if (pct > dev->cfg.max_vol_pct) pct = dev->cfg.max_vol_pct;
            dev->current_vol_pct = pct;
        }
        if (mute_arg == 0u) dev->hw_muted = false;
        else if (mute_arg == 1u) dev->hw_muted = true;
        dev->target_atten = (dev->hw_muted || dev->current_vol_pct == 0u)
                                ? 0xFFu
                                : ks01_pct_to_atten_curve(dev->current_vol_pct, (dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u);
        uint32_t now = ks01_millis();
        dev->last_ui_activity_ms = now;
        dev->toast_until_ms = now;
        dev->vol_overlay_until_ms = now + 1400u;
        dev->oled_dirty = true;
        resp[2] = dev->current_vol_pct;
        resp[3] = dev->hw_muted ? 1u : 0u;
        return 0;
    }

    case HID_CMD_REBOOT_BOOTLOADER:
        if (req[1] == 0xDEu && req[2] == 0xADu && req[3] == 0xBEu && req[4] == 0xEFu) {
            ks01_safety_request_bootloader_reboot();
            dev->reboot_requested = true;
            return 0;
        }
        resp[1] = 2u;
        return -1;

#ifdef OPENKS01_HW_FAULT_TEST
    case 0x7Eu:
        /* Test-only WDOG1 hang trigger (compiled out of all release builds). */
        if (req[1] == 0xFAu && req[2] == 0x17u && req[3] == 0x7Eu && req[4] == 0x57u) {
            dev->test_hang_requested = true;
            return 0;
        }
        resp[1] = 2u;
        return -1;
#endif

    default:
        resp[1] = 0xFFu;
        return -1;
    }
}
