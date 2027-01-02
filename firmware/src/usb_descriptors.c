// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "usb_descriptors.h"
#include <string.h>

#ifndef OPENKS01_HOST_TEST
#include "tusb.h"
#endif

static bool g_recovery_mode = false;

void usb_desc_set_recovery_mode(bool recovery) {
    g_recovery_mode = recovery;
}

const uint8_t g_openks01_dev_desc[18] = {
    0x12, 0x01, 0x00, 0x02,
    0xEF, 0x02, 0x01, 0x40,
    (uint8_t)(OPENKS01_USB_VID & 0xFFu), (uint8_t)(OPENKS01_USB_VID >> 8),
    (uint8_t)(OPENKS01_USB_PID & 0xFFu), (uint8_t)(OPENKS01_USB_PID >> 8),
    0x00, 0x01, 0x01, 0x02, 0x03, 0x01
};

const uint8_t g_openks01_hid_report_desc[27] = {
    0x06, 0x00, 0xFF, /* Usage Page (Vendor Defined 0xFF00 - OpenKS01 Control) */
    0x09, 0x01,       /* Usage (0x01) */
    0xA1, 0x01,       /* Collection (Application) */
    0x85, 0x01,       /*   Report ID (1) */
    0x15, 0x00,       /*   Logical Minimum (0) */
    0x26, 0xFF, 0x00, /*   Logical Maximum (255) */
    0x75, 0x08,       /*   Report Size (8) */
    0x95, 0x3F,       /*   Report Count (63 bytes + 1 ID = 64 bytes) */
    0x09, 0x01,       /*   Usage (Vendor IN) */
    0x81, 0x02,       /*   Input (Data, Var, Abs) */
    0x09, 0x02,       /*   Usage (Vendor OUT) */
    0x91, 0x02,       /*   Output (Data, Var, Abs) */
    0xC0              /* End Collection */
};

#ifndef OPENKS01_HOST_TEST

/* Placed in DTCM (.data) and 32-byte aligned so USB_OTG1 DMA can always read without DCache assert */
#define USB_DMA_DESC __attribute__((aligned(32)))

USB_DMA_DESC static tusb_desc_device_t k_dev_normal = {
    .bLength            = sizeof(tusb_desc_device_t),
    .bDescriptorType    = TUSB_DESC_DEVICE,
    .bcdUSB             = 0x0200,
    .bDeviceClass       = TUSB_CLASS_MISC,
    .bDeviceSubClass    = MISC_SUBCLASS_COMMON,
    .bDeviceProtocol    = MISC_PROTOCOL_IAD,
    .bMaxPacketSize0    = CFG_TUD_ENDPOINT0_SIZE,
    .idVendor           = OPENKS01_USB_VID,
    .idProduct          = OPENKS01_USB_PID,
    .bcdDevice          = 0x0100,
    .iManufacturer      = 1,
    .iProduct           = 2,
    .iSerialNumber      = 3,
    .bNumConfigurations = 1
};

USB_DMA_DESC static tusb_desc_device_t k_dev_recovery = {
    .bLength            = sizeof(tusb_desc_device_t),
    .bDescriptorType    = TUSB_DESC_DEVICE,
    .bcdUSB             = 0x0200,
    .bDeviceClass       = 0x00,
    .bDeviceSubClass    = 0x00,
    .bDeviceProtocol    = 0x00,
    .bMaxPacketSize0    = CFG_TUD_ENDPOINT0_SIZE,
    .idVendor           = NXP_SDP_USB_VID,
    .idProduct          = NXP_SDP_USB_PID,
    .bcdDevice          = 0x0101,
    .iManufacturer      = 4,
    .iProduct           = 5,
    .iSerialNumber      = 0,
    .bNumConfigurations = 1
};

USB_DMA_DESC static uint8_t k_hid_vendor_report_desc[27] = {
    0x06, 0x00, 0xFF, /* Usage Page (Vendor Defined 0xFF00 - OpenKS01 Control) */
    0x09, 0x01,       /* Usage (0x01) */
    0xA1, 0x01,       /* Collection (Application) */
    0x85, 0x01,       /*   Report ID (1) */
    0x15, 0x00,       /*   Logical Minimum (0) */
    0x26, 0xFF, 0x00, /*   Logical Maximum (255) */
    0x75, 0x08,       /*   Report Size (8) */
    0x95, 0x3F,       /*   Report Count (63 bytes + 1 ID = 64 bytes) */
    0x09, 0x01,       /*   Usage (Vendor IN) */
    0x81, 0x02,       /*   Input (Data, Var, Abs) */
    0x09, 0x02,       /*   Usage (Vendor OUT) */
    0x91, 0x02,       /*   Output (Data, Var, Abs) */
    0xC0              /* End Collection */
};

/* Bitfield Consumer Control (1B + Report ID 1): universal Windows / Android / Poweramp / iOS support */
USB_DMA_DESC static uint8_t k_hid_media_report_desc[] = {
    0x05, 0x0C,       /* Usage Page (Consumer) */
    0x09, 0x01,       /* Usage (Consumer Control) */
    0xA1, 0x01,       /* Collection (Application) */
    0x85, 0x01,       /*   Report ID (1) */
    0x15, 0x00,       /*   Logical Minimum (0) */
    0x25, 0x01,       /*   Logical Maximum (1) */
    0x75, 0x01,       /*   Report Size (1) */
    0x95, 0x06,       /*   Report Count (6) */
    0x09, 0xE9,       /*   Usage (Volume Increment)   bit 0 */
    0x09, 0xEA,       /*   Usage (Volume Decrement)   bit 1 */
    0x09, 0xE2,       /*   Usage (Mute)               bit 2 */
    0x09, 0xCD,       /*   Usage (Play/Pause)         bit 3 */
    0x09, 0xB5,       /*   Usage (Scan Next Track)    bit 4 */
    0x09, 0xB6,       /*   Usage (Scan Prev Track)    bit 5 */
    0x81, 0x02,       /*   Input (Data, Var, Abs) */
    0x75, 0x02,       /*   Report Size (2) */
    0x95, 0x01,       /*   Report Count (1) */
    0x81, 0x03,       /*   Input (Const, Var, Abs)    pad bits 6..7 */
    0xC0              /* End Collection */
};

/* Standard NXP i.MX RT SDP HID Report Descriptor (Report IDs 1=16B OUT, 2=1024B OUT, 3=4B IN, 4=64B IN) */
USB_DMA_DESC static uint8_t k_hid_sdp_report_desc[] = {
    0x06, 0x00, 0xFF, /* Usage Page (Vendor 0xFF00) */
    0x09, 0x01,       /* Usage (1) */
    0xA1, 0x01,       /* Collection (Application) */
    0x85, 0x01, 0x19, 0x01, 0x29, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x10, 0x91, 0x02,
    0x85, 0x02, 0x19, 0x01, 0x29, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x96, 0x00, 0x04, 0x91, 0x02,
    0x85, 0x03, 0x19, 0x01, 0x29, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x04, 0x81, 0x02,
    0x85, 0x04, 0x19, 0x01, 0x29, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x40, 0x81, 0x02,
    0xC0
};

#define CONFIG_RECOVERY_LEN (TUD_CONFIG_DESC_LEN + TUD_HID_DESC_LEN)
USB_DMA_DESC static uint8_t k_cfg_recovery[CONFIG_RECOVERY_LEN] = {
    TUD_CONFIG_DESCRIPTOR(1, 1, 0, CONFIG_RECOVERY_LEN, 0x80, 100),
    TUD_HID_DESCRIPTOR(0, 0, HID_ITF_PROTOCOL_NONE, sizeof(k_hid_sdp_report_desc), 0x81, 64, 1)
};

#define OPENKS01_AS_ALT_DESC(alt, fmt, subslot, bits) \
    TUD_AUDIO_DESC_STD_AS_INT(ITF_NUM_AUDIO_STREAMING, (alt), 0x02, 0x00), \
    TUD_AUDIO_DESC_CS_AS_INT(UAC2_ENTITY_INPUT_TERMINAL, AUDIO_CTRL_NONE, AUDIO_FORMAT_TYPE_I, \
        (fmt), 0x02, AUDIO_CHANNEL_CONFIG_FRONT_LEFT | AUDIO_CHANNEL_CONFIG_FRONT_RIGHT, 0x00), \
    TUD_AUDIO_DESC_TYPE_I_FORMAT((subslot), (bits)), \
    TUD_AUDIO_DESC_STD_AS_ISO_EP(EPNUM_AUDIO_OUT, \
        (uint8_t)(TUSB_XFER_ISOCHRONOUS | TUSB_ISO_EP_ATT_ASYNCHRONOUS | TUSB_ISO_EP_ATT_DATA), \
        CFG_TUD_AUDIO_FUNC_1_EP_OUT_SZ_MAX, 0x01), \
    TUD_AUDIO_DESC_CS_AS_ISO_EP(AUDIO_CS_AS_ISO_DATA_EP_ATT_NON_MAX_PACKETS_OK, AUDIO_CTRL_NONE, \
        AUDIO_CS_AS_ISO_DATA_EP_LOCK_DELAY_UNIT_MILLISEC, 0x0001), \
    TUD_AUDIO_DESC_STD_AS_ISO_FB_EP(EPNUM_AUDIO_FB, 4, 4)

#define CONFIG_TOTAL_LEN (TUD_CONFIG_DESC_LEN + OPENKS01_UAC2_DESC_LEN + TUD_HID_DESC_LEN + TUD_HID_DESC_LEN)

USB_DMA_DESC static uint8_t k_cfg_normal[CONFIG_TOTAL_LEN] = {
    TUD_CONFIG_DESCRIPTOR(1, ITF_NUM_TOTAL, 0, CONFIG_TOTAL_LEN, 0x80, 250),

    /* UAC2 Stereo with Explicit Async Feedback: PCM 32/24/16-bit + Native DSD (RAW_DATA) */
    TUD_AUDIO_DESC_IAD(ITF_NUM_AUDIO_CONTROL, 0x02, 0x00),
    TUD_AUDIO_DESC_STD_AC(ITF_NUM_AUDIO_CONTROL, 0x00, 2),
    TUD_AUDIO_DESC_CS_AC(
        0x0200, AUDIO_FUNC_HEADSET,
        TUD_AUDIO_DESC_CLK_SRC_LEN + TUD_AUDIO_DESC_INPUT_TERM_LEN +
        TUD_AUDIO_DESC_OUTPUT_TERM_LEN + TUD_AUDIO_DESC_FEATURE_UNIT_TWO_CHANNEL_LEN,
        AUDIO_CS_AS_INTERFACE_CTRL_LATENCY_POS
    ),
    TUD_AUDIO_DESC_CLK_SRC(UAC2_ENTITY_CLOCK, AUDIO_CLOCK_SOURCE_ATT_INT_PRO_CLK,
        (AUDIO_CTRL_RW << AUDIO_CLOCK_SOURCE_CTRL_CLK_FRQ_POS) | (AUDIO_CTRL_R << AUDIO_CLOCK_SOURCE_CTRL_CLK_VAL_POS),
        0x00, 0x00),
    TUD_AUDIO_DESC_INPUT_TERM(UAC2_ENTITY_INPUT_TERMINAL, AUDIO_TERM_TYPE_USB_STREAMING, 0x00,
        UAC2_ENTITY_CLOCK, 0x02, AUDIO_CHANNEL_CONFIG_FRONT_LEFT | AUDIO_CHANNEL_CONFIG_FRONT_RIGHT,
        0x00, 0x0000, 0x00),
    TUD_AUDIO_DESC_OUTPUT_TERM(UAC2_ENTITY_OUTPUT_TERMINAL, AUDIO_TERM_TYPE_OUT_HEADPHONES,
        0x00, UAC2_ENTITY_FEATURE_UNIT, UAC2_ENTITY_CLOCK, 0x0000, 0x00),
    TUD_AUDIO_DESC_FEATURE_UNIT_TWO_CHANNEL(UAC2_ENTITY_FEATURE_UNIT, UAC2_ENTITY_INPUT_TERMINAL,
        (AUDIO_CTRL_RW << AUDIO_FEATURE_UNIT_CTRL_MUTE_POS) | (AUDIO_CTRL_RW << AUDIO_FEATURE_UNIT_CTRL_VOLUME_POS),
        (AUDIO_CTRL_RW << AUDIO_FEATURE_UNIT_CTRL_MUTE_POS) | (AUDIO_CTRL_RW << AUDIO_FEATURE_UNIT_CTRL_VOLUME_POS),
        (AUDIO_CTRL_RW << AUDIO_FEATURE_UNIT_CTRL_MUTE_POS) | (AUDIO_CTRL_RW << AUDIO_FEATURE_UNIT_CTRL_VOLUME_POS),
        0x00),
    TUD_AUDIO_DESC_STD_AS_INT(ITF_NUM_AUDIO_STREAMING, 0x00, 0x00, 0x00),
    OPENKS01_AS_ALT_DESC(0x01, AUDIO_DATA_FORMAT_TYPE_I_PCM,      CFG_TUD_AUDIO_FUNC_1_N_BYTES_PER_SAMPLE_RX, CFG_TUD_AUDIO_FUNC_1_RESOLUTION_RX),
    OPENKS01_AS_ALT_DESC(0x02, AUDIO_DATA_FORMAT_TYPE_I_PCM,      3, 24),
    OPENKS01_AS_ALT_DESC(0x03, AUDIO_DATA_FORMAT_TYPE_I_PCM,      2, 16),
    OPENKS01_AS_ALT_DESC(0x04, AUDIO_DATA_FORMAT_TYPE_I_RAW_DATA, 4, 32),

    /* OpenKS01 Vendor Control HID (UsagePage 0xFF00, EP0 SET_REPORT OUT + 64B INT IN) */
    TUD_HID_DESCRIPTOR(
        ITF_NUM_HID_VENDOR,
        0,
        HID_ITF_PROTOCOL_NONE,
        sizeof(k_hid_vendor_report_desc),
        EPNUM_HID_VEND_IN,
        64,
        1
    ),

    /* Standard Media Keys HID (UsagePage 0x000C) */
    TUD_HID_DESCRIPTOR(
        ITF_NUM_HID_MEDIA,
        0,
        HID_ITF_PROTOCOL_NONE,
        sizeof(k_hid_media_report_desc),
        EPNUM_HID_MEDIA_IN,
        16,
        4
    )
};

uint8_t const *tud_descriptor_device_cb(void) {
    return (uint8_t const *)(g_recovery_mode ? &k_dev_recovery : &k_dev_normal);
}

uint8_t const *tud_descriptor_configuration_cb(uint8_t index) {
    (void)index;
    return g_recovery_mode ? k_cfg_recovery : k_cfg_normal;
}

uint8_t const *tud_hid_descriptor_report_cb(uint8_t instance) {
    if (g_recovery_mode) return k_hid_sdp_report_desc;
    return (instance == 0) ? k_hid_vendor_report_desc : k_hid_media_report_desc;
}

static const char *k_strings[] = {
    "",
    "OpenKS01",
    "OpenKS01 HiFi DSD",
    "OKS01-RT1052-001",
    "NXP      SemiConductors Inc ",
    "SE Blank RT Family "
};

USB_DMA_DESC static uint16_t g_desc_str[32];

uint16_t const *tud_descriptor_string_cb(uint8_t index, uint16_t langid) {
    (void)langid;
    uint8_t chr_count;
    if (index == 0) {
        g_desc_str[1] = 0x0409;
        chr_count = 1;
    } else {
        if (index >= sizeof(k_strings) / sizeof(k_strings[0])) return NULL;
        const char *str = k_strings[index];
        chr_count = (uint8_t)strlen(str);
        if (chr_count > 31) chr_count = 31;
        for (uint8_t i = 0; i < chr_count; ++i) {
            g_desc_str[1 + i] = (uint16_t)str[i];
        }
    }
    g_desc_str[0] = (uint16_t)((TUSB_DESC_STRING << 8) | (2u * chr_count + 2u));
    return g_desc_str;
}

#endif
