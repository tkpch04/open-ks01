// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef USB_KS01_H
#define USB_KS01_H

#include "audio_clock_dma.h"
#include "flexio2_audio.h"
#include "hid_protocol.h"
#include <stdbool.h>

#include <stddef.h>

/* UAC2 alternate settings on ITF_NUM_AUDIO_STREAMING */
#define KS01_UAC2_ALT_IDLE   0u
#define KS01_UAC2_ALT_PCM32  1u
#define KS01_UAC2_ALT_PCM24  2u
#define KS01_UAC2_ALT_PCM16  3u
#define KS01_UAC2_ALT_DSD    4u

/* Returns bytes per stereo frame for the given alt setting (0 if invalid/idle). */
uint8_t ks01_alt_frame_bytes(uint8_t alt);

/* Unpacks raw USB stereo frames for alt 1..4 into interleaved 32-bit words. Returns frame count. */
size_t ks01_unpack_audio_to_i32(uint8_t alt, const uint8_t *raw, size_t nbytes, int32_t *out_i32, size_t max_frames);

void usb_ks01_init(
    ks01_device_state_t *dev,
    flexio2_audio_state_t *audio,
    audio_dma_engine_t *dma,
    bool recovery_mode
);
void usb_ks01_task(void);
void usb_ks01_force_sample_rate(uint32_t new_fs);
bool usb_ks01_send_media_key(uint16_t usage);

#endif
