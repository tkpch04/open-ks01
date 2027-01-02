// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef TUSB_CONFIG_H
#define TUSB_CONFIG_H

#define CFG_TUSB_MCU               OPT_MCU_MIMXRT10XX
#define CFG_TUSB_OS                OPT_OS_NONE
#define CFG_TUSB_DEBUG             0

#define CFG_TUD_ENABLED            1
#define CFG_TUD_MAX_SPEED          OPT_MODE_HIGH_SPEED
#define CFG_TUSB_RHPORT0_MODE      (OPT_MODE_DEVICE | OPT_MODE_HIGH_SPEED)
#define CFG_TUD_ENDPOINT0_SIZE     64

/* Composite classes: UAC2 Audio + 2x HID (Vendor 0xFF00 + Consumer Media 0x000C) */
#define CFG_TUD_AUDIO              1
#define CFG_TUD_HID                2
#define CFG_TUD_CDC                0
#define CFG_TUD_MSC                0
#define CFG_TUD_MIDI               0
#define CFG_TUD_VENDOR             0

/* Must hold 1025-byte NXP SDP WRITE_FILE Report ID 2 payloads for USBADC_UpdateTool.exe */
#define CFG_TUD_HID_EP_BUFSIZE     1028

/* UAC2 Stereo 32-bit PCM High-Speed (44.1 kHz .. 192 kHz, explicit async feedback) */
#define UAC2_ENTITY_INPUT_TERMINAL   0x01
#define UAC2_ENTITY_FEATURE_UNIT     0x02
#define UAC2_ENTITY_OUTPUT_TERMINAL  0x03
#define UAC2_ENTITY_CLOCK            0x04

#define OPENKS01_AS_ALT_DESC_LEN ( \
    TUD_AUDIO_DESC_STD_AS_INT_LEN + \
    TUD_AUDIO_DESC_CS_AS_INT_LEN + \
    TUD_AUDIO_DESC_TYPE_I_FORMAT_LEN + \
    TUD_AUDIO_DESC_STD_AS_ISO_EP_LEN + \
    TUD_AUDIO_DESC_CS_AS_ISO_EP_LEN + \
    TUD_AUDIO_DESC_STD_AS_ISO_FB_EP_LEN)

/* Alt 0 (idle) + Alt 1 (PCM32) + Alt 2 (PCM24 packed) + Alt 3 (PCM16) + Alt 4 (Native DSD RAW_DATA) */
#define OPENKS01_UAC2_DESC_LEN ( \
    TUD_AUDIO_DESC_IAD_LEN + \
    TUD_AUDIO_DESC_STD_AC_LEN + \
    TUD_AUDIO_DESC_CS_AC_LEN + \
    TUD_AUDIO_DESC_CLK_SRC_LEN + \
    TUD_AUDIO_DESC_INPUT_TERM_LEN + \
    TUD_AUDIO_DESC_OUTPUT_TERM_LEN + \
    TUD_AUDIO_DESC_FEATURE_UNIT_TWO_CHANNEL_LEN + \
    TUD_AUDIO_DESC_STD_AS_INT_LEN + \
    (4 * OPENKS01_AS_ALT_DESC_LEN))

#define CFG_TUD_AUDIO_FUNC_1_N_CHANNELS_RX           2
#define CFG_TUD_AUDIO_FUNC_1_N_BYTES_PER_SAMPLE_RX   4
#define CFG_TUD_AUDIO_FUNC_1_RESOLUTION_RX           32
#define CFG_TUD_AUDIO_FUNC_1_MAX_SAMPLE_RATE         768000
/* High-Speed (8 microframes/ms): (768000/8000 + 1) * 4 bytes * 2 ch = 776 bytes (<= 1024 HS max) */
#define CFG_TUD_AUDIO_FUNC_1_EP_OUT_SZ_MAX           776
#define CFG_TUD_AUDIO_FUNC_1_EP_OUT_SW_BUF_SZ        (8 * CFG_TUD_AUDIO_FUNC_1_EP_OUT_SZ_MAX)
#define CFG_TUD_AUDIO_ENABLE_EP_OUT                  1
#define CFG_TUD_AUDIO_ENABLE_FEEDBACK_EP             1
#define CFG_TUD_AUDIO_FUNC_1_CTRL_BUF_SZ             160
#define CFG_TUD_AUDIO_FUNC_1_N_AS_INT                1
#define CFG_TUD_AUDIO_FUNC_1_DESC_LEN                OPENKS01_UAC2_DESC_LEN

#endif
