// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef FLEXIO2_AUDIO_H
#define FLEXIO2_AUDIO_H

#include <stdbool.h>
#include <stdint.h>

/* Verified DSD64 threshold in KS01 CORE.BIN (0x2B1100 = 2,822,400 Hz) */
#define KS01_DSD64_RATE_HZ 2822400u

typedef enum {
    KS01_AUDIO_MODE_PCM = 0,
    KS01_AUDIO_MODE_DSD = 1
} ks01_audio_mode_t;

typedef struct {
    ks01_audio_mode_t mode;
    uint32_t          sample_rate_hz;
    bool              running;
} flexio2_audio_state_t;

void flexio2_audio_stop_clean(flexio2_audio_state_t *st);
int  flexio2_audio_configure(flexio2_audio_state_t *st, uint32_t sample_rate_hz, bool is_dsd);
void flexio2_audio_start(flexio2_audio_state_t *st);

#endif
