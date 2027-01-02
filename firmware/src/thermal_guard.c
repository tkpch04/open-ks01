// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "thermal_guard.h"
#include <string.h>

void ks01_thermal_init(ks01_thermal_guard_t *tg) {
    if (!tg) return;
    memset(tg, 0, sizeof(*tg));
}

uint8_t ks01_thermal_step(ks01_thermal_guard_t *tg, bool sample_ok, int8_t temp_c) {
    if (!tg) return 0u;

    /* Valid MIMXRT1052 TEMPMON readings sit strictly inside (0, 120) C. */
    bool valid = sample_ok && (temp_c > 0) && (temp_c < 120);
    if (!valid) {
        if (tg->invalid_cnt < 255u) tg->invalid_cnt++;
        if (tg->invalid_cnt >= KS01_THERM_INVALID_S) {
            /* Invalid sensor: flag warning only, never false-mute audio. */
            tg->flags = KS01_THERM_FLAG_INVALID;
            tg->warn_on_cnt = 0u;
            tg->warn_off_cnt = 0u;
            tg->mute_on_cnt = 0u;
            tg->mute_off_cnt = 0u;
        }
        return tg->flags;
    }

    tg->invalid_cnt = 0u;
    tg->flags &= (uint8_t)~KS01_THERM_FLAG_INVALID;
    tg->last_valid_c = temp_c;

    /* Warning state with debounce + hysteresis */
    if ((tg->flags & KS01_THERM_FLAG_WARN) == 0u) {
        if (temp_c >= KS01_THERM_WARN_ON_C) {
            if (++tg->warn_on_cnt >= KS01_THERM_DEBOUNCE_S) {
                tg->flags |= KS01_THERM_FLAG_WARN;
                tg->warn_on_cnt = 0u;
                tg->warn_off_cnt = 0u;
            }
        } else {
            tg->warn_on_cnt = 0u;
        }
    } else {
        if (temp_c <= KS01_THERM_WARN_OFF_C && (tg->flags & KS01_THERM_FLAG_MUTED) == 0u) {
            if (++tg->warn_off_cnt >= KS01_THERM_DEBOUNCE_S) {
                tg->flags &= (uint8_t)~KS01_THERM_FLAG_WARN;
                tg->warn_off_cnt = 0u;
                tg->warn_on_cnt = 0u;
            }
        } else {
            tg->warn_off_cnt = 0u;
        }
    }

    /* Thermal mute state with debounce + hysteresis */
    if ((tg->flags & KS01_THERM_FLAG_MUTED) == 0u) {
        if (temp_c >= KS01_THERM_MUTE_ON_C) {
            if (++tg->mute_on_cnt >= KS01_THERM_DEBOUNCE_S) {
                tg->flags |= (KS01_THERM_FLAG_MUTED | KS01_THERM_FLAG_WARN);
                tg->mute_on_cnt = 0u;
                tg->mute_off_cnt = 0u;
            }
        } else {
            tg->mute_on_cnt = 0u;
        }
    } else {
        if (temp_c <= KS01_THERM_MUTE_OFF_C) {
            if (++tg->mute_off_cnt >= KS01_THERM_DEBOUNCE_S) {
                tg->flags &= (uint8_t)~KS01_THERM_FLAG_MUTED;
                tg->mute_off_cnt = 0u;
                tg->mute_on_cnt = 0u;
            }
        } else {
            tg->mute_off_cnt = 0u;
        }
    }

    return tg->flags;
}
