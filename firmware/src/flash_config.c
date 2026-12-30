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
    uint8_t ch = (uint8_t)((p.type_ch >> 4) & 0x03u);
    if (type > (uint8_t)PEQ_BAND_HIGHPASS) type = (uint8_t)PEQ_BAND_PEAK;
    if (ch > (uint8_t)PEQ_CH_RIGHT) ch = (uint8_t)PEQ_CH_BOTH;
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
    uint8_t ch = (b.ch <= (uint8_t)PEQ_CH_RIGHT) ? b.ch : (uint8_t)PEQ_CH_BOTH;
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
