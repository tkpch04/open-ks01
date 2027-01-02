// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "flash_config.h"
#include <string.h>

typedef struct {
    peq_band_type_t type;
    float           freq_hz;
    float           gain_db;
    float           q;
} ks01_band_v2_t;

typedef struct {
    char           name[16];
    float          preamp_db;
    float          balance_db;
    uint8_t        soft_clip;
    uint8_t        auto_headroom;
    uint8_t        crossfeed;
    uint8_t        reserved;
    ks01_band_v2_t bands[KS01_BANDS_V2];
} ks01_slot_v2_t;

typedef struct {
    uint32_t          magic;
    uint16_t          schema_ver;
    uint16_t          payload_len;
    uint32_t          crc32;
    uint8_t           active_slot;
    uint8_t           peq_enabled;
    uint8_t           dac_filter;
    uint8_t           dpll_bandwidth;
    int16_t           thd_c2;
    int16_t           thd_c3;
    uint8_t           anti_standby;
    uint8_t           vol_mode;
    uint8_t           max_vol_pct;
    uint8_t           startup_vol_pct;
    uint8_t           soft_ramp;
    uint8_t           oled_enabled;
    uint8_t           oled_timeout_sec;
    uint8_t           oled_brightness;
    uint8_t           oled_flip_180;
    uint8_t           oled_mode;
    uint8_t           oled_marquee_speed;
    uint8_t           reserved;
    ks01_button_map_t buttons;
    ks01_slot_v2_t    slots[KS01_PRESET_SLOTS_V2];
} ks01_flash_config_v2_t;

peq_band_cfg_t ks01_band_unpack(ks01_band_packed_t p) {
    uint8_t type = p.type_ch & 0x0Fu;
    uint8_t ch = (uint8_t)((p.type_ch >> 4) & 0x07u);
    if (type > (uint8_t)PEQ_BAND_HIGHPASS) type = (uint8_t)PEQ_BAND_PEAK;
    if (ch > (uint8_t)PEQ_CH_SIDE) ch = (uint8_t)PEQ_CH_BOTH;
    return (peq_band_cfg_t){
        .type = (peq_band_type_t)type,
        .ch = ch,
        .freq_hz = (float)p.freq_hz,
        .gain_db = (float)p.gain_x10 / 10.0f,
        .q = (float)p.q_x100 / 100.0f
    };
}

ks01_band_packed_t ks01_band_pack(peq_band_cfg_t b) {
    uint8_t type = ((uint8_t)b.type <= (uint8_t)PEQ_BAND_HIGHPASS) ? (uint8_t)b.type : (uint8_t)PEQ_BAND_PEAK;
    uint8_t ch = (b.ch <= (uint8_t)PEQ_CH_SIDE) ? b.ch : (uint8_t)PEQ_CH_BOTH;
    int32_t f = (int32_t)(b.freq_hz + 0.5f);
    if (f < 20) f = 20;
    if (f > 20000) f = 20000;
    int32_t g = (int32_t)((b.gain_db >= 0.0f) ? (b.gain_db * 10.0f + 0.5f) : (b.gain_db * 10.0f - 0.5f));
    if (g < -150) g = -150;
    if (g > 150) g = 150;
    int32_t q = (int32_t)(b.q * 100.0f + 0.5f);
    if (q < 20) q = 20;
    if (q > 1200) q = 1200;
    return (ks01_band_packed_t){
        .type_ch = (uint8_t)(type | (uint8_t)(ch << 4)),
        .reserved = 0u,
        .freq_hz = (uint16_t)f,
        .gain_x10 = (int16_t)g,
        .q_x100 = (uint16_t)q
    };
}

uint32_t ks01_cfg_crc32(const uint8_t *data, size_t len) {
    uint32_t crc = 0xFFFFFFFFu;
    for (size_t i = 0; i < len; ++i) {
        crc ^= data[i];
        for (int b = 0; b < 8; ++b) {
            crc = (crc & 1u) ? ((crc >> 1) ^ 0xEDB88320u) : (crc >> 1);
        }
    }
    return ~crc;
}

static void fill_flat_bands(ks01_band_packed_t bands[PEQ_NUM_BANDS]) {
    static const float freqs[PEQ_NUM_BANDS] = {
        32.0f, 50.0f, 80.0f, 125.0f, 200.0f, 315.0f, 500.0f, 800.0f,
        1250.0f, 2000.0f, 3150.0f, 5000.0f, 7000.0f, 9000.0f, 12000.0f, 16000.0f
    };
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        bands[i] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, freqs[i], 0.0f, 1.41f });
    }
}

void ks01_cfg_load_defaults(ks01_flash_config_t *cfg) {
    memset(cfg, 0, sizeof(*cfg));
    cfg->magic = KS01_CFG_MAGIC;
    cfg->schema_ver = KS01_CFG_SCHEMA_VER;
    cfg->payload_len = (uint16_t)sizeof(*cfg);

    cfg->active_slot = 0u;
    cfg->peq_enabled = 1u;
    cfg->dac_filter = (uint8_t)ES9038_FILTER_FAST_LINEAR;
    cfg->dpll_bandwidth = 5u;
    cfg->thd_c2 = 0;
    cfg->thd_c3 = 0;
    cfg->anti_standby = 1u;
    cfg->vol_mode = 0u;
    cfg->max_vol_pct = 100u;
    cfg->startup_vol_pct = 25u;
    cfg->soft_ramp = 1u;

    cfg->oled_enabled = 1u;
    cfg->oled_timeout_sec = 15u;
    cfg->oled_brightness = 128u;
    cfg->oled_flip_180 = 0u;
    cfg->oled_marquee_speed = 2u;

    cfg->stereo_width_pct = 100u; /* 100% = true bypass */
    cfg->loudness_pct = 0u;       /* 0% = off */
    cfg->rate_profile_en = 0u;    /* Opt-in per-tier filter/DPLL */
    cfg->prof_filter[0] = (uint8_t)ES9038_FILTER_APODIZING_FAST; /* <= 48 kHz */
    cfg->prof_filter[1] = (uint8_t)ES9038_FILTER_FAST_LINEAR;    /* 88.2..192 kHz */
    cfg->prof_filter[2] = (uint8_t)ES9038_FILTER_SLOW_LINEAR;    /* >= 352.8 kHz */
    cfg->prof_dpll[0] = 5u;
    cfg->prof_dpll[1] = 4u;
    cfg->prof_dpll[2] = 3u;

    cfg->xfeed_feed_pct = 0u;
    cfg->xfeed_cutoff_hz = 700u;
    cfg->phase_flags = 0u;
    cfg->mono_maker_hz = 0u;
    cfg->delay_l_x10 = 0u;
    cfg->delay_r_x10 = 0u;

    cfg->comp_enabled = 0u;
    cfg->comp_thresh_x10 = -180;
    cfg->comp_ratio_x10 = 30u;
    cfg->comp_attack_ms = 10u;
    cfg->comp_release_ms = 120u;
    cfg->comp_knee_db = 6u;
    cfg->comp_makeup_x10 = 0u;
    cfg->limiter_ceil_x10 = -3;

    cfg->color_mode = 0u;
    cfg->color_drive_pct = 25u;
    cfg->color_mix_pct = 50u;
    cfg->deess_enabled = 0u;
    cfg->deess_freq_hz = 6500u;
    cfg->deess_thresh_x10 = -180;
    cfg->deess_max_cut_x10 = 60u;
    cfg->deess_q_x100 = 200u;

    cfg->buttons = (ks01_button_map_t){
        .vol_up_single = BTN_ACT_VOL_UP,
        .vol_up_double = BTN_ACT_NEXT_TRACK,
        .vol_up_long   = BTN_ACT_CYCLE_PRESET,
        .vol_dn_single = BTN_ACT_VOL_DOWN,
        .vol_dn_double = BTN_ACT_PREV_TRACK,
        .vol_dn_long   = BTN_ACT_PLAY_PAUSE,
        .both_short    = BTN_ACT_CYCLE_OLED_MODE,
        .both_long     = BTN_ACT_OPEN_MENU
    };

    static const char *const k_names[KS01_PRESET_SLOTS] = {
        "Flat Ref", "Warm Harman", "Vocal Detail", "User Custom",
        "Bass Lift", "Air Detail", "Studio Neutral", "User 2"
    };
    for (uint8_t s = 0; s < KS01_PRESET_SLOTS; ++s) {
        strncpy(cfg->slots[s].name, k_names[s], sizeof(cfg->slots[s].name) - 1);
        cfg->slots[s].soft_clip = 1u;
        fill_flat_bands(cfg->slots[s].bands);
    }

    /* Slot 1: Warm Harman */
    cfg->slots[1].preamp_x10 = -25;
    cfg->slots[1].bands[0] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_LOWSHELF,  PEQ_CH_BOTH,    85.0f,  2.5f, 0.71f });
    cfg->slots[1].bands[3] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,   200.0f,  0.8f, 0.90f });
    cfg->slots[1].bands[7] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,  3200.0f, -1.0f, 1.40f });
    cfg->slots[1].bands[9] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH, 10000.0f,  0.6f, 1.00f });

    /* Slot 2: Vocal / Detail */
    cfg->slots[2].preamp_x10 = -20;
    cfg->slots[2].bands[3] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,   220.0f, -1.0f, 0.90f });
    cfg->slots[2].bands[6] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,  1800.0f,  1.5f, 1.20f });
    cfg->slots[2].bands[7] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,  3500.0f,  1.8f, 1.50f });
    cfg->slots[2].bands[9] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_HIGHSHELF, PEQ_CH_BOTH, 10000.0f,  1.5f, 0.71f });

    /* Slot 4: Bass Lift */
    cfg->slots[4].preamp_x10 = -40;
    cfg->slots[4].bands[0] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_LOWSHELF,  PEQ_CH_BOTH,    95.0f,  4.0f, 0.71f });
    cfg->slots[4].bands[4] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,   250.0f, -0.8f, 1.00f });

    /* Slot 5: Air Detail */
    cfg->slots[5].preamp_x10 = -25;
    cfg->slots[5].bands[11] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,  5500.0f,  1.0f, 1.50f });
    cfg->slots[5].bands[14] = ks01_band_pack((peq_band_cfg_t){ PEQ_BAND_HIGHSHELF, PEQ_CH_BOTH, 11000.0f,  2.5f, 0.71f });

    ks01_cfg_seal(cfg);
}

void ks01_cfg_seal(ks01_flash_config_t *cfg) {
    cfg->magic = KS01_CFG_MAGIC;
    cfg->schema_ver = KS01_CFG_SCHEMA_VER;
    cfg->payload_len = (uint16_t)sizeof(*cfg);
    cfg->crc32 = 0u;
    cfg->crc32 = ks01_cfg_crc32((const uint8_t *)cfg, sizeof(*cfg));
}

bool ks01_cfg_validate(const ks01_flash_config_t *cfg) {
    if (!cfg) return false;
    if (cfg->magic != KS01_CFG_MAGIC) return false;
    if (cfg->schema_ver != KS01_CFG_SCHEMA_VER) return false;
    if (cfg->payload_len != (uint16_t)sizeof(*cfg)) return false;
    if (cfg->active_slot >= KS01_PRESET_SLOTS) return false;

    ks01_flash_config_t copy = *cfg;
    copy.crc32 = 0u;
    return ks01_cfg_crc32((const uint8_t *)&copy, sizeof(copy)) == cfg->crc32;
}

bool ks01_cfg_try_migrate_v2(const uint8_t *raw, size_t len, ks01_flash_config_t *out) {
    if (!raw || !out || len < sizeof(ks01_flash_config_v2_t)) return false;
    ks01_flash_config_v2_t v2;
    memcpy(&v2, raw, sizeof(v2));
    if (v2.magic != KS01_CFG_MAGIC || v2.schema_ver != KS01_CFG_SCHEMA_V2 ||
        v2.payload_len != (uint16_t)sizeof(v2) || v2.active_slot >= KS01_PRESET_SLOTS_V2) {
        return false;
    }
    uint32_t expected_crc = v2.crc32;
    v2.crc32 = 0u;
    if (ks01_cfg_crc32((const uint8_t *)&v2, sizeof(v2)) != expected_crc) {
        return false;
    }

    ks01_cfg_load_defaults(out);
    out->active_slot = v2.active_slot;
    out->peq_enabled = v2.peq_enabled;
    out->dac_filter = (v2.dac_filter < 7u) ? v2.dac_filter : 1u;
    out->dpll_bandwidth = (v2.dpll_bandwidth <= 15u) ? v2.dpll_bandwidth : 5u;
    out->thd_c2 = v2.thd_c2;
    out->thd_c3 = v2.thd_c3;
    out->anti_standby = v2.anti_standby;
    out->vol_mode = v2.vol_mode;
    out->max_vol_pct = (v2.max_vol_pct >= 10u && v2.max_vol_pct <= 100u) ? v2.max_vol_pct : 100u;
    out->startup_vol_pct = (v2.startup_vol_pct <= out->max_vol_pct) ? v2.startup_vol_pct : out->max_vol_pct;
    out->soft_ramp = v2.soft_ramp;
    out->oled_enabled = v2.oled_enabled;
    out->oled_timeout_sec = v2.oled_timeout_sec;
    out->oled_brightness = v2.oled_brightness;
    out->oled_flip_180 = v2.oled_flip_180;
    out->oled_mode = v2.oled_mode;
    out->oled_marquee_speed = v2.oled_marquee_speed;
    out->buttons = v2.buttons;

    for (uint8_t s = 0; s < KS01_PRESET_SLOTS_V2; ++s) {
        memcpy(out->slots[s].name, v2.slots[s].name, sizeof(out->slots[s].name));
        out->slots[s].name[sizeof(out->slots[s].name) - 1u] = '\0';
        out->slots[s].preamp_x10 = (int16_t)(v2.slots[s].preamp_db * 10.0f);
        out->slots[s].balance_x10 = (int16_t)(v2.slots[s].balance_db * 10.0f);
        out->slots[s].soft_clip = v2.slots[s].soft_clip;
        out->slots[s].auto_headroom = v2.slots[s].auto_headroom;
        out->slots[s].crossfeed = v2.slots[s].crossfeed;
        fill_flat_bands(out->slots[s].bands);
        for (uint8_t b = 0; b < KS01_BANDS_V2; ++b) {
            out->slots[s].bands[b] = ks01_band_pack((peq_band_cfg_t){
                .type = v2.slots[s].bands[b].type,
                .ch = PEQ_CH_BOTH,
                .freq_hz = v2.slots[s].bands[b].freq_hz,
                .gain_db = v2.slots[s].bands[b].gain_db,
                .q = v2.slots[s].bands[b].q
            });
        }
    }
    ks01_cfg_seal(out);
    return true;
}

typedef struct {
    uint32_t           magic;
    uint16_t           schema_ver;
    uint16_t           payload_len;
    uint32_t           crc32;
    uint8_t            active_slot;
    uint8_t            peq_enabled;
    uint8_t            dac_filter;
    uint8_t            dpll_bandwidth;
    int16_t            thd_c2;
    int16_t            thd_c3;
    uint8_t            anti_standby;
    uint8_t            vol_mode;
    uint8_t            max_vol_pct;
    uint8_t            startup_vol_pct;
    uint8_t            soft_ramp;
    uint8_t            oled_enabled;
    uint8_t            oled_timeout_sec;
    uint8_t            oled_brightness;
    uint8_t            oled_flip_180;
    uint8_t            oled_mode;
    uint8_t            oled_marquee_speed;
    uint8_t            stereo_width_pct;
    uint8_t            loudness_pct;
    uint8_t            rate_profile_en;
    uint8_t            prof_filter[3];
    uint8_t            prof_dpll[3];
    ks01_button_map_t  buttons;
    ks01_preset_slot_t slots[KS01_PRESET_SLOTS];
} ks01_flash_config_v3_t;

bool ks01_cfg_try_migrate_v3(const uint8_t *raw, size_t len, ks01_flash_config_t *out) {
    if (!raw || !out || len < sizeof(ks01_flash_config_v3_t)) return false;
    ks01_flash_config_v3_t v3;
    memcpy(&v3, raw, sizeof(v3));
    if (v3.magic != KS01_CFG_MAGIC || v3.schema_ver != KS01_CFG_SCHEMA_V3 ||
        v3.payload_len != (uint16_t)sizeof(v3) || v3.active_slot >= KS01_PRESET_SLOTS) {
        return false;
    }
    uint32_t expected_crc = v3.crc32;
    v3.crc32 = 0u;
    if (ks01_cfg_crc32((const uint8_t *)&v3, sizeof(v3)) != expected_crc) {
        return false;
    }

    ks01_cfg_load_defaults(out);
    out->active_slot = v3.active_slot;
    out->peq_enabled = v3.peq_enabled;
    out->dac_filter = (v3.dac_filter < 7u) ? v3.dac_filter : 1u;
    out->dpll_bandwidth = (v3.dpll_bandwidth <= 15u) ? v3.dpll_bandwidth : 5u;
    out->thd_c2 = v3.thd_c2;
    out->thd_c3 = v3.thd_c3;
    out->anti_standby = v3.anti_standby;
    out->vol_mode = v3.vol_mode;
    out->max_vol_pct = (v3.max_vol_pct >= 10u && v3.max_vol_pct <= 100u) ? v3.max_vol_pct : 100u;
    out->startup_vol_pct = (v3.startup_vol_pct <= out->max_vol_pct) ? v3.startup_vol_pct : out->max_vol_pct;
    out->soft_ramp = v3.soft_ramp;
    out->oled_enabled = v3.oled_enabled;
    out->oled_timeout_sec = v3.oled_timeout_sec;
    out->oled_brightness = v3.oled_brightness;
    out->oled_flip_180 = v3.oled_flip_180;
    out->oled_mode = v3.oled_mode;
    out->oled_marquee_speed = v3.oled_marquee_speed;
    out->stereo_width_pct = (v3.stereo_width_pct <= 200u) ? v3.stereo_width_pct : 100u;
    out->loudness_pct = (v3.loudness_pct <= 100u) ? v3.loudness_pct : 0u;
    out->rate_profile_en = v3.rate_profile_en ? 1u : 0u;
    memcpy(out->prof_filter, v3.prof_filter, 3u);
    memcpy(out->prof_dpll, v3.prof_dpll, 3u);
    out->buttons = v3.buttons;
    memcpy(out->slots, v3.slots, sizeof(v3.slots));

    static const uint8_t k_xf_pct[4] = { 0u, 25u, 40u, 55u };
    uint8_t xf = v3.slots[v3.active_slot].crossfeed;
    out->xfeed_feed_pct = (xf <= 3u) ? k_xf_pct[xf] : 0u;
    out->xfeed_cutoff_hz = 700u;
    out->phase_flags = 0u;
    out->mono_maker_hz = 0u;
    out->delay_l_x10 = 0u;
    out->delay_r_x10 = 0u;

    ks01_cfg_seal(out);
    return true;
}

typedef struct {
    uint32_t           magic;
    uint16_t           schema_ver;
    uint16_t           payload_len;
    uint32_t           crc32;
    uint8_t            active_slot;
    uint8_t            peq_enabled;
    uint8_t            dac_filter;
    uint8_t            dpll_bandwidth;
    int16_t            thd_c2;
    int16_t            thd_c3;
    uint8_t            anti_standby;
    uint8_t            vol_mode;
    uint8_t            max_vol_pct;
    uint8_t            startup_vol_pct;
    uint8_t            soft_ramp;
    uint8_t            oled_enabled;
    uint8_t            oled_timeout_sec;
    uint8_t            oled_brightness;
    uint8_t            oled_flip_180;
    uint8_t            oled_mode;
    uint8_t            oled_marquee_speed;
    uint8_t            stereo_width_pct;
    uint8_t            loudness_pct;
    uint8_t            rate_profile_en;
    uint8_t            prof_filter[3];
    uint8_t            prof_dpll[3];
    uint8_t            xfeed_feed_pct;
    uint16_t           xfeed_cutoff_hz;
    uint8_t            phase_flags;
    uint8_t            mono_maker_hz;
    uint8_t            delay_l_x10;
    uint8_t            delay_r_x10;
    ks01_button_map_t  buttons;
    ks01_preset_slot_t slots[KS01_PRESET_SLOTS];
} ks01_flash_config_v4_t;

bool ks01_cfg_try_migrate_v4(const uint8_t *raw, size_t len, ks01_flash_config_t *out) {
    if (!raw || !out || len < sizeof(ks01_flash_config_v4_t)) return false;
    ks01_flash_config_v4_t v4;
    memcpy(&v4, raw, sizeof(v4));
    if (v4.magic != KS01_CFG_MAGIC || v4.schema_ver != KS01_CFG_SCHEMA_V4 ||
        v4.payload_len != (uint16_t)sizeof(v4) || v4.active_slot >= KS01_PRESET_SLOTS) {
        return false;
    }
    uint32_t expected_crc = v4.crc32;
    v4.crc32 = 0u;
    if (ks01_cfg_crc32((const uint8_t *)&v4, sizeof(v4)) != expected_crc) {
        return false;
    }

    ks01_cfg_load_defaults(out);
    out->active_slot = v4.active_slot;
    out->peq_enabled = v4.peq_enabled;
    out->dac_filter = (v4.dac_filter < 7u) ? v4.dac_filter : 1u;
    out->dpll_bandwidth = (v4.dpll_bandwidth <= 15u) ? v4.dpll_bandwidth : 5u;
    out->thd_c2 = v4.thd_c2;
    out->thd_c3 = v4.thd_c3;
    out->anti_standby = v4.anti_standby;
    out->vol_mode = v4.vol_mode;
    out->max_vol_pct = (v4.max_vol_pct >= 10u && v4.max_vol_pct <= 100u) ? v4.max_vol_pct : 100u;
    out->startup_vol_pct = (v4.startup_vol_pct <= out->max_vol_pct) ? v4.startup_vol_pct : out->max_vol_pct;
    out->soft_ramp = v4.soft_ramp;
    out->oled_enabled = v4.oled_enabled;
    out->oled_timeout_sec = v4.oled_timeout_sec;
    out->oled_brightness = v4.oled_brightness;
    out->oled_flip_180 = v4.oled_flip_180;
    out->oled_mode = v4.oled_mode;
    out->oled_marquee_speed = v4.oled_marquee_speed;
    out->stereo_width_pct = (v4.stereo_width_pct <= 200u) ? v4.stereo_width_pct : 100u;
    out->loudness_pct = (v4.loudness_pct <= 100u) ? v4.loudness_pct : 0u;
    out->rate_profile_en = v4.rate_profile_en ? 1u : 0u;
    memcpy(out->prof_filter, v4.prof_filter, 3u);
    memcpy(out->prof_dpll, v4.prof_dpll, 3u);
    out->xfeed_feed_pct = (v4.xfeed_feed_pct <= 100u) ? v4.xfeed_feed_pct : 0u;
    out->xfeed_cutoff_hz = (v4.xfeed_cutoff_hz >= 300u && v4.xfeed_cutoff_hz <= 1200u) ? v4.xfeed_cutoff_hz : 700u;
    out->phase_flags = v4.phase_flags & 0x03u;
    out->mono_maker_hz = (v4.mono_maker_hz == 0u || (v4.mono_maker_hz >= 40u && v4.mono_maker_hz <= 250u)) ? v4.mono_maker_hz : 0u;
    out->delay_l_x10 = (v4.delay_l_x10 <= 20u) ? v4.delay_l_x10 : 0u;
    out->delay_r_x10 = (v4.delay_r_x10 <= 20u) ? v4.delay_r_x10 : 0u;
    out->buttons = v4.buttons;
    memcpy(out->slots, v4.slots, sizeof(v4.slots));

    ks01_cfg_seal(out);
    return true;
}

typedef struct {
    uint32_t           magic;
    uint16_t           schema_ver;
    uint16_t           payload_len;
    uint32_t           crc32;
    uint8_t            active_slot;
    uint8_t            peq_enabled;
    uint8_t            dac_filter;
    uint8_t            dpll_bandwidth;
    int16_t            thd_c2;
    int16_t            thd_c3;
    uint8_t            anti_standby;
    uint8_t            vol_mode;
    uint8_t            max_vol_pct;
    uint8_t            startup_vol_pct;
    uint8_t            soft_ramp;
    uint8_t            oled_enabled;
    uint8_t            oled_timeout_sec;
    uint8_t            oled_brightness;
    uint8_t            oled_flip_180;
    uint8_t            oled_mode;
    uint8_t            oled_marquee_speed;
    uint8_t            stereo_width_pct;
    uint8_t            loudness_pct;
    uint8_t            rate_profile_en;
    uint8_t            prof_filter[3];
    uint8_t            prof_dpll[3];
    uint8_t            xfeed_feed_pct;
    uint16_t           xfeed_cutoff_hz;
    uint8_t            phase_flags;
    uint8_t            mono_maker_hz;
    uint8_t            delay_l_x10;
    uint8_t            delay_r_x10;
    uint8_t            comp_enabled;
    int16_t            comp_thresh_x10;
    uint8_t            comp_ratio_x10;
    uint8_t            comp_attack_ms;
    uint16_t           comp_release_ms;
    uint8_t            comp_knee_db;
    uint8_t            comp_makeup_x10;
    int8_t             limiter_ceil_x10;
    ks01_button_map_t  buttons;
    ks01_preset_slot_t slots[KS01_PRESET_SLOTS];
} ks01_flash_config_v5_t;

bool ks01_cfg_try_migrate_v5(const uint8_t *raw, size_t len, ks01_flash_config_t *out) {
    if (!raw || !out || len < sizeof(ks01_flash_config_v5_t)) return false;
    ks01_flash_config_v5_t v5;
    memcpy(&v5, raw, sizeof(v5));
    if (v5.magic != KS01_CFG_MAGIC || v5.schema_ver != KS01_CFG_SCHEMA_V5 ||
        v5.payload_len != (uint16_t)sizeof(v5) || v5.active_slot >= KS01_PRESET_SLOTS) {
        return false;
    }
    uint32_t expected_crc = v5.crc32;
    v5.crc32 = 0u;
    if (ks01_cfg_crc32((const uint8_t *)&v5, sizeof(v5)) != expected_crc) {
        return false;
    }

    ks01_cfg_load_defaults(out);
    out->active_slot = v5.active_slot;
    out->peq_enabled = v5.peq_enabled;
    out->dac_filter = (v5.dac_filter < 7u) ? v5.dac_filter : 1u;
    out->dpll_bandwidth = (v5.dpll_bandwidth <= 15u) ? v5.dpll_bandwidth : 5u;
    out->thd_c2 = v5.thd_c2;
    out->thd_c3 = v5.thd_c3;
    out->anti_standby = v5.anti_standby;
    out->vol_mode = v5.vol_mode;
    out->max_vol_pct = (v5.max_vol_pct >= 10u && v5.max_vol_pct <= 100u) ? v5.max_vol_pct : 100u;
    out->startup_vol_pct = (v5.startup_vol_pct <= out->max_vol_pct) ? v5.startup_vol_pct : out->max_vol_pct;
    out->soft_ramp = v5.soft_ramp;
    out->oled_enabled = v5.oled_enabled;
    out->oled_timeout_sec = v5.oled_timeout_sec;
    out->oled_brightness = v5.oled_brightness;
    out->oled_flip_180 = v5.oled_flip_180;
    out->oled_mode = v5.oled_mode;
    out->oled_marquee_speed = v5.oled_marquee_speed;
    out->stereo_width_pct = (v5.stereo_width_pct <= 200u) ? v5.stereo_width_pct : 100u;
    out->loudness_pct = (v5.loudness_pct <= 100u) ? v5.loudness_pct : 0u;
    out->rate_profile_en = v5.rate_profile_en ? 1u : 0u;
    memcpy(out->prof_filter, v5.prof_filter, 3u);
    memcpy(out->prof_dpll, v5.prof_dpll, 3u);
    out->xfeed_feed_pct = (v5.xfeed_feed_pct <= 100u) ? v5.xfeed_feed_pct : 0u;
    out->xfeed_cutoff_hz = (v5.xfeed_cutoff_hz >= 300u && v5.xfeed_cutoff_hz <= 1200u) ? v5.xfeed_cutoff_hz : 700u;
    out->phase_flags = v5.phase_flags & 0x03u;
    out->mono_maker_hz = (v5.mono_maker_hz == 0u || (v5.mono_maker_hz >= 40u && v5.mono_maker_hz <= 250u)) ? v5.mono_maker_hz : 0u;
    out->delay_l_x10 = (v5.delay_l_x10 <= 20u) ? v5.delay_l_x10 : 0u;
    out->delay_r_x10 = (v5.delay_r_x10 <= 20u) ? v5.delay_r_x10 : 0u;
    out->comp_enabled = v5.comp_enabled ? 1u : 0u;
    out->comp_thresh_x10 = v5.comp_thresh_x10;
    out->comp_ratio_x10 = (v5.comp_ratio_x10 >= 10u && v5.comp_ratio_x10 <= 200u) ? v5.comp_ratio_x10 : 30u;
    out->comp_attack_ms = (v5.comp_attack_ms >= 1u && v5.comp_attack_ms <= 100u) ? v5.comp_attack_ms : 10u;
    out->comp_release_ms = (v5.comp_release_ms >= 20u && v5.comp_release_ms <= 500u) ? v5.comp_release_ms : 120u;
    out->comp_knee_db = (v5.comp_knee_db <= 12u) ? v5.comp_knee_db : 6u;
    out->comp_makeup_x10 = (v5.comp_makeup_x10 <= 180u) ? v5.comp_makeup_x10 : 0u;
    out->limiter_ceil_x10 = (v5.limiter_ceil_x10 >= -60 && v5.limiter_ceil_x10 <= 0) ? v5.limiter_ceil_x10 : -3;
    out->buttons = v5.buttons;
    memcpy(out->slots, v5.slots, sizeof(v5.slots));

    ks01_cfg_seal(out);
    return true;
}
