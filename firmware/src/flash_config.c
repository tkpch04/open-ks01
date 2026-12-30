#include "flash_config.h"
#include <string.h>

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

static void fill_flat_bands(peq_band_cfg_t bands[PEQ_NUM_BANDS]) {
    static const float freqs[PEQ_NUM_BANDS] = {
        32.0f, 64.0f, 125.0f, 250.0f, 500.0f, 1000.0f, 2000.0f, 4000.0f, 8000.0f, 12000.0f
    };
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        bands[i] = (peq_band_cfg_t){ PEQ_BAND_PEAK, freqs[i], 0.0f, 1.41f };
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
    cfg->dpll_bandwidth = 5u; /* Balanced jitter rejection + fast lock */
    cfg->thd_c2 = 0;
    cfg->thd_c3 = 0;
    cfg->anti_standby = 1u;   /* Avoid sleep/wake pop and 5s resume delay */
    cfg->vol_mode = 0u;       /* Synchronized HW/OS volume by default (switchable to Independent/Memory in app) */
    cfg->max_vol_pct = 100u;
    cfg->startup_vol_pct = 25u;
    cfg->soft_ramp = 1u;

    cfg->oled_enabled = 1u;
    cfg->oled_timeout_sec = 15u;
    cfg->oled_brightness = 128u;
    cfg->oled_flip_180 = 0u;
    cfg->oled_marquee_speed = 2u; /* Smooth slow scroll by default */

    cfg->buttons = (ks01_button_map_t){
        .vol_up_single = BTN_ACT_VOL_UP,
        .vol_up_double = BTN_ACT_NEXT_TRACK,
        .vol_up_long   = BTN_ACT_CYCLE_PRESET,
        .vol_dn_single = BTN_ACT_VOL_DOWN,
        .vol_dn_double = BTN_ACT_PREV_TRACK,
        .vol_dn_long   = BTN_ACT_PLAY_PAUSE,
        .both_short    = BTN_ACT_CYCLE_OLED_MODE,
        .both_long     = BTN_ACT_TOGGLE_PEQ
    };

    /* Slot 0: Flat Reference (safe neutral default) */
    strncpy(cfg->slots[0].name, "Flat Ref", sizeof(cfg->slots[0].name) - 1);
    cfg->slots[0].preamp_db = 0.0f;
    cfg->slots[0].soft_clip = 1u;
    fill_flat_bands(cfg->slots[0].bands);

    /* Slot 1: Warm Harman */
    strncpy(cfg->slots[1].name, "Warm Harman", sizeof(cfg->slots[1].name) - 1);
    cfg->slots[1].preamp_db = -2.5f;
    cfg->slots[1].soft_clip = 1u;
    fill_flat_bands(cfg->slots[1].bands);
    cfg->slots[1].bands[0] = (peq_band_cfg_t){ PEQ_BAND_LOWSHELF,   85.0f,  2.5f, 0.71f };
    cfg->slots[1].bands[3] = (peq_band_cfg_t){ PEQ_BAND_PEAK,      200.0f,  0.8f, 0.90f };
    cfg->slots[1].bands[7] = (peq_band_cfg_t){ PEQ_BAND_PEAK,     3200.0f, -1.0f, 1.40f };
    cfg->slots[1].bands[9] = (peq_band_cfg_t){ PEQ_BAND_PEAK,    10000.0f,  0.6f, 1.00f };

    /* Slot 2: Vocal / Detail */
    strncpy(cfg->slots[2].name, "Vocal Detail", sizeof(cfg->slots[2].name) - 1);
    cfg->slots[2].preamp_db = -2.0f;
    cfg->slots[2].soft_clip = 1u;
    fill_flat_bands(cfg->slots[2].bands);
    cfg->slots[2].bands[3] = (peq_band_cfg_t){ PEQ_BAND_PEAK,      220.0f, -1.0f, 0.90f };
    cfg->slots[2].bands[6] = (peq_band_cfg_t){ PEQ_BAND_PEAK,     1800.0f,  1.5f, 1.20f };
    cfg->slots[2].bands[7] = (peq_band_cfg_t){ PEQ_BAND_PEAK,     3500.0f,  1.8f, 1.50f };
    cfg->slots[2].bands[9] = (peq_band_cfg_t){ PEQ_BAND_HIGHSHELF,10000.0f, 1.5f, 0.71f };

    /* Slot 3: User Custom */
    strncpy(cfg->slots[3].name, "User Custom", sizeof(cfg->slots[3].name) - 1);
    cfg->slots[3].preamp_db = 0.0f;
    cfg->slots[3].soft_clip = 1u;
    fill_flat_bands(cfg->slots[3].bands);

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
