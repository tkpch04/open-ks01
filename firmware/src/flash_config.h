#ifndef FLASH_CONFIG_H
#define FLASH_CONFIG_H

#include "es9038q2m.h"
#include "peq_dsp.h"
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define KS01_CFG_MAGIC        0x31534B4Fu /* "OKS1" */
#define KS01_CFG_SCHEMA_VER   2u
#define KS01_PRESET_SLOTS     4u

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
    BTN_ACT_COUNT            = 14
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

typedef struct {
    char           name[16];
    float          preamp_db;
    float          balance_db;
    uint8_t        soft_clip;
    uint8_t        auto_headroom;
    uint8_t        crossfeed;     /* 0=Off, 1=Low(25%), 2=Med(40%), 3=High(55%) */
    uint8_t        reserved;
    peq_band_cfg_t bands[PEQ_NUM_BANDS];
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
    uint8_t            reserved;

    ks01_button_map_t  buttons;
    ks01_preset_slot_t slots[KS01_PRESET_SLOTS];
} ks01_flash_config_t;

uint32_t ks01_cfg_crc32(const uint8_t *data, size_t len);
void     ks01_cfg_load_defaults(ks01_flash_config_t *cfg);
void     ks01_cfg_seal(ks01_flash_config_t *cfg);
bool     ks01_cfg_validate(const ks01_flash_config_t *cfg);

#endif
