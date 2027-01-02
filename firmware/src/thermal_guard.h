// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef THERMAL_GUARD_H
#define THERMAL_GUARD_H

#include <stdbool.h>
#include <stdint.h>

#define KS01_THERM_FLAG_WARN    0x01u
#define KS01_THERM_FLAG_MUTED   0x02u
#define KS01_THERM_FLAG_INVALID 0x04u

#ifdef OPENKS01_HW_FAULT_TEST
/* Test-only thresholds for safe hardware verification at normal 50-60 C temps. */
#define KS01_THERM_WARN_ON_C    45
#define KS01_THERM_WARN_OFF_C   42
#define KS01_THERM_MUTE_ON_C    52
#define KS01_THERM_MUTE_OFF_C   47
#else
/* Conservative limits for MIMXRT1052CVL5B (95 C max junction temperature). */
#define KS01_THERM_WARN_ON_C    78
#define KS01_THERM_WARN_OFF_C   73
#define KS01_THERM_MUTE_ON_C    85
#define KS01_THERM_MUTE_OFF_C   78
#endif

#define KS01_THERM_DEBOUNCE_S   3u
#define KS01_THERM_INVALID_S    5u

typedef struct {
    uint8_t flags;
    uint8_t warn_on_cnt;
    uint8_t warn_off_cnt;
    uint8_t mute_on_cnt;
    uint8_t mute_off_cnt;
    uint8_t invalid_cnt;
    int8_t  last_valid_c;
} ks01_thermal_guard_t;

void    ks01_thermal_init(ks01_thermal_guard_t *tg);
uint8_t ks01_thermal_step(ks01_thermal_guard_t *tg, bool sample_ok, int8_t temp_c);

static inline bool ks01_thermal_is_warn(const ks01_thermal_guard_t *tg) {
    return tg && ((tg->flags & KS01_THERM_FLAG_WARN) != 0u);
}

static inline bool ks01_thermal_is_muted(const ks01_thermal_guard_t *tg) {
    return tg && ((tg->flags & KS01_THERM_FLAG_MUTED) != 0u);
}

static inline bool ks01_thermal_is_invalid(const ks01_thermal_guard_t *tg) {
    return tg && ((tg->flags & KS01_THERM_FLAG_INVALID) != 0u);
}

#endif
