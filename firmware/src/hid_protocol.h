// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef HID_PROTOCOL_H
#define HID_PROTOCOL_H

#include "audio_clock_dma.h"
#include "es9038q2m.h"
#include "flash_config.h"
#include "oled_ssd1306.h"
#include "peq_dsp.h"
#include "thermal_guard.h"
#include <stdbool.h>
#include <stdint.h>

#define KS01_HID_PAYLOAD_LEN 63u
#define KS01_FW_VERSION      68u
#define KS01_VOL_CURVE_LOG   0x80u
#define KS01_LEVEL_VALID     0x01u
#define KS01_LEVEL_DSD       0x02u
#define KS01_LEVEL_CLIP      0x04u
#define KS01_LEVEL_SPEC      0x08u
#define KS01_RTA_FFT_N       512u
#define KS01_RTA_LO_N        256u
#define KS01_RTA_BANDS       48u
#define KS01_CAP_LR_PEQ      0x01u
#define KS01_CAP_WIDTH       0x02u
#define KS01_CAP_LOUDNESS    0x04u
#define KS01_CAP_RATE_PROF   0x08u
#define KS01_CAP_OLED_MENU   0x10u
#define KS01_CAP_SLOT_RENAME 0x20u
#define KS01_CAP_DSP_LOAD    0x40u
#define KS01_CAP_TIMING      0x80u
#define KS01_CAP_ALL         0xFFu

typedef enum {
    HID_CMD_GET_STATUS         = 0x01,
    HID_CMD_SET_PEQ_BAND       = 0x02,
    HID_CMD_GET_PEQ_BAND       = 0x03,
    HID_CMD_SET_PREAMP_DSP     = 0x04,
    HID_CMD_SET_DAC_ADVANCED   = 0x05,
    HID_CMD_SET_VOLUME_CFG     = 0x06,
    HID_CMD_SET_OLED_CFG       = 0x07,
    HID_CMD_SAVE_TO_FLASH      = 0x08,
    HID_CMD_SWITCH_PRESET_SLOT = 0x09,
    HID_CMD_SET_BUTTON_MAP     = 0x0A,
    HID_CMD_FACTORY_RESET      = 0x0B,
    HID_CMD_SET_NOW_PLAYING    = 0x0C,
    HID_CMD_SET_HW_VOLUME      = 0x0D,
    HID_CMD_GET_EXT_STATUS     = 0x0E,
    HID_CMD_SET_EXT_DSP        = 0x0F,
    HID_CMD_SET_SLOT_NAME      = 0x10,
    HID_CMD_GET_LIVE_METERS    = 0x11,
    HID_CMD_SET_CUSTOM_ART_CHUNK = 0x12,
    HID_CMD_COMMIT_CUSTOM_ART  = 0x13,
    HID_CMD_SET_TIME           = 0x14,
    HID_CMD_SET_WIDGETS        = 0x15,
    HID_CMD_SET_SPATIAL_DSP    = 0x16,
    HID_CMD_GET_SPATIAL_DSP    = 0x17,
    HID_CMD_SET_COMP_DSP       = 0x18,
    HID_CMD_GET_COMP_DSP       = 0x19,
    HID_CMD_SET_FX_DSP         = 0x1A,
    HID_CMD_GET_FX_DSP         = 0x1B,
    HID_CMD_REBOOT_BOOTLOADER  = 0x7F
} ks01_hid_cmd_t;

typedef struct {
    ks01_flash_config_t  cfg;
    peq_engine_t         peq;
    oled_state_t         oled;
    oled_visual_t        vis;
    uint32_t             sample_rate_hz;
    uint8_t              bit_depth;
    uint8_t              current_vol_pct;
    bool                 is_dsd;
    bool                 reboot_requested;
    bool                 flash_dirty;
    bool                 save_flash_requested;
    bool                 save_art_requested;
    bool                 save_widgets_requested;
    bool                 clock_synced;
    uint32_t             clock_base_sec;
    uint32_t             clock_sync_ms;
    oled_widget_t        widgets[OLED_MAX_WIDGETS];
    uint8_t              widget_count;
    uint8_t             *custom_art_buf;
    uint8_t              custom_art_count;
    uint8_t              custom_art_fps;
    uint8_t              custom_art_ss_sec;
    bool                 oled_dirty;
    bool                 oled_cfg_dirty;
    bool                 dac_cfg_dirty;
    bool                 rate_changed_dirty;
    bool                 eq_curve_dirty;
    bool                 oled_sleeping;
    bool                 hw_muted;
    bool                 menu_open;
    uint8_t              menu_idx;
    uint32_t             menu_last_ms;
    uint32_t             last_ui_activity_ms;
    uint32_t             vol_overlay_until_ms;
    uint32_t             toast_until_ms;
    uint32_t             rate_unmute_at_ms;
    uint8_t              loud_confirm_kind;   /* 0=none, 1=peq_off, 2=cycle_preset */
    uint8_t              loud_confirm_target;
    uint32_t             loud_confirm_until_ms;
    char                 toast_title[22];
    char                 toast_detail[22];
    uint8_t              dac_chip_id;
    int8_t               dac_init_rc;
    int8_t               oled_init_rc;
    int8_t               mcu_temp_c;
    ks01_thermal_guard_t thermal;
#ifdef OPENKS01_HW_FAULT_TEST
    bool                 test_hang_requested;
#endif
    uint8_t              last_atten;
    uint8_t              target_atten;
    uint32_t             usb_rx_frames;
    uint32_t             usb_audio_peak;
    uint32_t             dsp_load_avg_q4;
    uint16_t             dsp_load_peak_pm;
    uint16_t             dsp_load_peak_frames;
    bool                 dsp_load_valid;
    uint16_t             max_audio_gap_us;
    uint16_t             max_tud_task_us;
    uint16_t             max_hid_cb_us;
    uint16_t             max_main_other_us;
    float                live_peak_l;
    float                live_peak_r;
    float                hid_peak_l;
    float                hid_peak_r;
    float                corr_sum_lr;
    float                corr_sum_ll;
    float                corr_sum_rr;
    float                spec_buf[64];
    float                spec_accum;
    uint8_t              spec_idx;
    uint8_t              spec_decim_cnt;
    uint8_t              spec_ready;
    uint8_t              hid_rta[KS01_RTA_BANDS];
    float               *rta_buf;
    float               *rta_lo_ring;
    float                rta_accum;
    float                rta_lo_accum;
    uint16_t             rta_idx;
    uint8_t              rta_lo_wr;
    uint8_t              rta_lo_cnt;
    uint8_t              rta_decim_cnt;
    uint8_t              rta_decim;
    uint8_t              rta_ready;
    uint32_t             hid_spec_active_until_ms;
    char                 now_playing[64];
    uint16_t             marquee_px;
    const audio_dma_engine_t *dma_eng;
    const ks01_i2c_ops_t *i2c;
} ks01_device_state_t;

uint8_t  ks01_atten_to_pct(uint8_t atten);
uint8_t  ks01_pct_to_atten(uint8_t pct);
uint8_t  ks01_pct_to_atten_curve(uint8_t pct, bool log_curve);
uint8_t  ks01_rate_tier(uint32_t fs_hz);
uint16_t ks01_dsp_cycles_to_permille(uint32_t cycles, uint32_t frames, uint32_t fs_hz);
uint16_t ks01_cycles_to_us_sat(uint32_t cycles);
float    ks01_peq_toggle_jump_db(const ks01_device_state_t *dev);
float    ks01_slot_switch_jump_db(const ks01_device_state_t *dev, uint8_t next_slot);
void ks01_device_init_state(ks01_device_state_t *dev, const ks01_i2c_ops_t *i2c);
void ks01_device_apply_config(ks01_device_state_t *dev);
void ks01_device_apply_rate_profile(ks01_device_state_t *dev);
int  ks01_hid_handle_packet(
    ks01_device_state_t *dev,
    const uint8_t req[KS01_HID_PAYLOAD_LEN],
    uint8_t resp[KS01_HID_PAYLOAD_LEN]
);

#endif
