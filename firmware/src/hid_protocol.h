#ifndef HID_PROTOCOL_H
#define HID_PROTOCOL_H

#include "audio_clock_dma.h"
#include "es9038q2m.h"
#include "flash_config.h"
#include "oled_ssd1306.h"
#include "peq_dsp.h"
#include <stdbool.h>
#include <stdint.h>

/*
 * OpenKS01 v1.0 Open HID Protocol (Report ID 0x01 + 63-byte payload):
 *   req[0] = cmd_id:
 *     0x01 GET_STATUS
 *     0x02 SET_PEQ_BAND       [1:band 0..9, 2:type 0..5, 3..4:freq u16, 5..6:gain_x10 i16, 7..8:q_x100 u16]
 *     0x03 GET_PEQ_BAND       [1:band 0..9]
 *     0x04 SET_PREAMP_DSP     [1..2:preamp_x10 i16, 3:enabled u8, 4..5:balance_x10 i16, 6:soft_clip u8]
 *     0x05 SET_DAC_ADVANCED   [1:filter 0..6, 2..3:thd_c2 i16, 4..5:thd_c3 i16, 6:dpll_bw 0..15, 7:anti_standby u8]
 *     0x06 SET_VOLUME_CFG     [1:mode 0=Sync/1=Mem, 2:max_vol_pct, 3:startup_vol_pct, 4:soft_ramp u8]
 *     0x07 SET_OLED_CFG       [1:enabled, 2:timeout_sec, 3:brightness, 4:flip_180 u8]
 *     0x08 SAVE_TO_FLASH
 *     0x09 SWITCH_PRESET_SLOT [1:slot 0..3]
 *     0x0A SET_BUTTON_MAP     [1..6: up_s, up_d, up_l, dn_s, dn_d, dn_l]
 *     0x0B FACTORY_RESET
 *     0x7F REBOOT_BOOTLOADER  [1..4: 0xDE 0xAD 0xBE 0xEF]
 */
#define KS01_HID_PAYLOAD_LEN 63u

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
    HID_CMD_REBOOT_BOOTLOADER  = 0x7F
} ks01_hid_cmd_t;

typedef struct {
    ks01_flash_config_t  cfg;
    peq_engine_t         peq;
    oled_state_t         oled;
    oled_visual_t        vis;
    uint32_t             sample_rate_hz;
    uint8_t              current_vol_pct;
    bool                 is_dsd;
    bool                 reboot_requested;
    bool                 flash_dirty;
    bool                 save_flash_requested;
    bool                 oled_dirty;
    bool                 oled_cfg_dirty;
    bool                 dac_cfg_dirty;
    bool                 rate_changed_dirty;
    bool                 eq_curve_dirty;
    bool                 oled_sleeping;
    bool                 hw_muted;
    uint32_t             last_ui_activity_ms;
    uint32_t             vol_overlay_until_ms;
    uint32_t             toast_until_ms;
    uint32_t             rate_unmute_at_ms;
    char                 toast_title[22];
    char                 toast_detail[22];
    uint8_t              dac_chip_id;
    int8_t               dac_init_rc;
    int8_t               oled_init_rc;
    int8_t               mcu_temp_c;
    uint8_t              last_atten;
    uint8_t              target_atten;
    uint32_t             usb_rx_frames;
    uint32_t             usb_audio_peak;
    float                live_peak_l;
    float                live_peak_r;
    float                spec_buf[64];
    uint8_t              spec_idx;
    uint8_t              spec_decim_cnt;
    uint8_t              spec_ready;
    char                 now_playing[64];
    uint16_t             marquee_px;
    const audio_dma_engine_t *dma_eng;
    const ks01_i2c_ops_t *i2c;
} ks01_device_state_t;

uint8_t ks01_atten_to_pct(uint8_t atten);
uint8_t ks01_pct_to_atten(uint8_t pct);
void ks01_device_init_state(ks01_device_state_t *dev, const ks01_i2c_ops_t *i2c);
void ks01_device_apply_config(ks01_device_state_t *dev);
int  ks01_hid_handle_packet(
    ks01_device_state_t *dev,
    const uint8_t req[KS01_HID_PAYLOAD_LEN],
    uint8_t resp[KS01_HID_PAYLOAD_LEN]
);

#endif
