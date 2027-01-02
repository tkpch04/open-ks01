// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef FLASH_CONFIG_H
#define FLASH_CONFIG_H

#include "es9038q2m.h"
#include "peq_dsp.h"
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define KS01_CFG_MAGIC        0x31534B4Fu /* "OKS1" */
#define KS01_CFG_SCHEMA_VER   6u
#define KS01_CFG_SCHEMA_V5    5u
#define KS01_CFG_SCHEMA_V4    4u
#define KS01_CFG_SCHEMA_V3    3u
#define KS01_PRESET_SLOTS     8u

#define KS01_CFG_SCHEMA_V2    2u
#define KS01_PRESET_SLOTS_V2  4u
#define KS01_BANDS_V2         10u

typedef enum {
    BTN_ACT_NONE             = 0,
    BTN_ACT_VOL_UP           = 1,
    BTN_ACT_VOL_DOWN         = 2,
    BTN_ACT_PLAY_PAUSE       = 3,
    BTN_ACT_NEXT_TRACK       = 4,
    BTN_ACT_PREV_TRACK       = 5,
    BTN_ACT_CYCLE_PRESET     = 6,
    BTN_ACT_MUTE_TOGGLE      = 7,
    BTN_ACT_OLED_TOGGLE      = 8,
    BTN_ACT_CYCLE_OLED_MODE  = 9,
    BTN_ACT_TOGGLE_PEQ       = 10,
    BTN_ACT_CYCLE_DAC_FILTER = 11,
    BTN_ACT_FLIP_OLED        = 12,
    BTN_ACT_TOGGLE_VOL_MODE  = 13,
    BTN_ACT_OPEN_MENU        = 14,
    BTN_ACT_COUNT            = 15
} ks01_btn_action_t;

typedef struct {
    uint8_t vol_up_single;
    uint8_t vol_up_double;
    uint8_t vol_up_long;
    uint8_t vol_dn_single;
    uint8_t vol_dn_double;
    uint8_t vol_dn_long;
    uint8_t both_short;
    uint8_t both_long;
} ks01_button_map_t;

/* Compact 8-byte band representation in NOR flash (fits 8 slots x 16 bands comfortably inside 4 KB). */
typedef struct {
    uint8_t  type_ch;   /* low nibble: peq_band_type_t (0..5), bits[5:4]: peq_ch_t (0..2) */
    uint8_t  reserved;
    uint16_t freq_hz;
    int16_t  gain_x10;
    uint16_t q_x100;
} ks01_band_packed_t;

typedef struct {
    char               name[16];
    int16_t            preamp_x10;
    int16_t            balance_x10;
    uint8_t            soft_clip;
    uint8_t            auto_headroom;
    uint8_t            crossfeed;     /* 0=Off, 1=Low(25%), 2=Med(40%), 3=High(55%) */
    uint8_t            reserved;
    ks01_band_packed_t bands[PEQ_NUM_BANDS];
} ks01_preset_slot_t;

typedef struct {
    uint32_t           magic;
    uint16_t           schema_ver;
    uint16_t           payload_len;
    uint32_t           crc32;

    uint8_t            active_slot;
    uint8_t            peq_enabled;
    uint8_t            dac_filter;
    uint8_t            dpll_bandwidth;   /* ES9038Q2M Reg 0x0C (0..15) */
    int16_t            thd_c2;
    int16_t            thd_c3;
    uint8_t            anti_standby;     /* Disables DAC auto-mute standby */
    uint8_t            vol_mode;         /* 0=Sync, 1=Memory */
    uint8_t            max_vol_pct;      /* 10..100 */
    uint8_t            startup_vol_pct;  /* 0..max_vol_pct */
    uint8_t            soft_ramp;        /* Pop-free volume ramp */
    uint8_t            oled_enabled;
    uint8_t            oled_timeout_sec;
    uint8_t            oled_brightness;
    uint8_t            oled_flip_180;
    uint8_t            oled_mode;          /* 0..5 */
    uint8_t            oled_marquee_speed; /* 0=Static, 1=Very Slow, 2=Slow, 3=Normal, 4=Fast */
    uint8_t            stereo_width_pct;   /* 0=Mono, 100=Natural bypass, 200=Wide */
    uint8_t            loudness_pct;       /* 0..100 ISO 226 dynamic loudness */
    uint8_t            rate_profile_en;    /* 0=Off, 1=Auto filter+DPLL per sample-rate tier */
    uint8_t            prof_filter[3];     /* [0]<=48k, [1]88.2..192k, [2]>=352.8k */
    uint8_t            prof_dpll[3];       /* [0]<=48k, [1]88.2..192k, [2]>=352.8k */
    uint8_t            xfeed_feed_pct;     /* 0..100 continuous BS2B crossfeed */
    uint16_t           xfeed_cutoff_hz;    /* 300..1200 Hz */
    uint8_t            phase_flags;        /* bit0=Invert L, bit1=Invert R */
    uint8_t            mono_maker_hz;      /* 0=Off, 40..250 Hz */
    uint8_t            delay_l_x10;        /* 0..20 (0.0..2.0 ms) */
    uint8_t            delay_r_x10;        /* 0..20 (0.0..2.0 ms) */
    uint8_t            comp_enabled;       /* 0=Off, 1=On */
    int16_t            comp_thresh_x10;    /* -400..0 (-40.0..0.0 dBFS) */
    uint8_t            comp_ratio_x10;     /* 10..200 (1.0:1..20.0:1) */
    uint8_t            comp_attack_ms;     /* 1..100 ms */
    uint16_t           comp_release_ms;    /* 20..500 ms */
    uint8_t            comp_knee_db;       /* 0..12 dB */
    uint8_t            comp_makeup_x10;    /* 0..180 (0.0..+18.0 dB) */
    int8_t             limiter_ceil_x10;   /* -60..0 (-6.0..0.0 dBFS) */
    uint8_t            color_mode;         /* 0=Off, 1=Tube, 2=Tape */
    uint8_t            color_drive_pct;    /* 0..100% */
    uint8_t            color_mix_pct;      /* 0..100% */
    uint8_t            deess_enabled;      /* 0=Off, 1=On */
    uint16_t           deess_freq_hz;      /* 100..16000 Hz */
    int16_t            deess_thresh_x10;   /* -400..0 dBFS */
    uint8_t            deess_max_cut_x10;  /* 0..120 (0..12 dB) */
    uint16_t           deess_q_x100;       /* 50..600 */

    ks01_button_map_t  buttons;
    ks01_preset_slot_t slots[KS01_PRESET_SLOTS];
} ks01_flash_config_t;

peq_band_cfg_t ks01_band_unpack(ks01_band_packed_t p);
ks01_band_packed_t ks01_band_pack(peq_band_cfg_t b);

uint32_t ks01_cfg_crc32(const uint8_t *data, size_t len);
void     ks01_cfg_load_defaults(ks01_flash_config_t *cfg);
void     ks01_cfg_seal(ks01_flash_config_t *cfg);
bool     ks01_cfg_validate(const ks01_flash_config_t *cfg);
bool     ks01_cfg_try_migrate_v2(const uint8_t *raw, size_t len, ks01_flash_config_t *out);
bool     ks01_cfg_try_migrate_v3(const uint8_t *raw, size_t len, ks01_flash_config_t *out);
bool     ks01_cfg_try_migrate_v4(const uint8_t *raw, size_t len, ks01_flash_config_t *out);
bool     ks01_cfg_try_migrate_v5(const uint8_t *raw, size_t len, ks01_flash_config_t *out);

#endif
