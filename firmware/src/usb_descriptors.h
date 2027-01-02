// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef USB_DESCRIPTORS_H
#define USB_DESCRIPTORS_H

#include <stdbool.h>
#include <stdint.h>

/* Open-source class-compliant VID/PID (pid.codes 1209:4B53 "KS") -> native Win11 usbaudio2 + HID + Android */
#define OPENKS01_USB_VID  0x1209u
#define OPENKS01_USB_PID  0x4B53u

/* NXP i.MX RT1050 SDP Recovery Bootloader VID/PID */
#define NXP_SDP_USB_VID   0x1FC9u
#define NXP_SDP_USB_PID   0x0130u

enum {
    ITF_NUM_AUDIO_CONTROL = 0,
    ITF_NUM_AUDIO_STREAMING,
    ITF_NUM_HID_VENDOR,
    ITF_NUM_HID_MEDIA,
    ITF_NUM_TOTAL
};

enum {
    EPNUM_AUDIO_OUT = 0x01,
    EPNUM_AUDIO_FB  = 0x81,
    EPNUM_HID_VEND_OUT = 0x02,
    EPNUM_HID_VEND_IN  = 0x82,
    EPNUM_HID_MEDIA_IN = 0x83
};

extern const uint8_t g_openks01_dev_desc[18];
extern const uint8_t g_openks01_hid_report_desc[27];

void usb_desc_set_recovery_mode(bool recovery);

#endif
