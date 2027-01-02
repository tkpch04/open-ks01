// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef ES9038Q2M_H
#define ES9038Q2M_H

#include "bsp_ks01.h"
#include <stdbool.h>
#include <stdint.h>

typedef enum {
    ES9038_FILTER_APODIZING_FAST   = 0,
    ES9038_FILTER_FAST_LINEAR      = 1,
    ES9038_FILTER_SLOW_LINEAR      = 2,
    ES9038_FILTER_FAST_MINIMUM     = 3,
    ES9038_FILTER_SLOW_MINIMUM     = 4,
    ES9038_FILTER_CORRECTED_MIN    = 5,
    ES9038_FILTER_BRICK_WALL       = 6
} es9038_filter_t;

int es9038_probe(const ks01_i2c_ops_t *i2c, uint8_t *chip_id_out);
int es9038_init_default(const ks01_i2c_ops_t *i2c);
int es9038_set_filter(const ks01_i2c_ops_t *i2c, es9038_filter_t filter);
int es9038_set_volume_attenuation(const ks01_i2c_ops_t *i2c, uint8_t atten_half_db);
int es9038_soft_ramp_volume(const ks01_i2c_ops_t *i2c, uint8_t from_atten, uint8_t to_atten);
int es9038_set_thd_comp(const ks01_i2c_ops_t *i2c, int16_t c2, int16_t c3);
int es9038_set_dpll_bandwidth(const ks01_i2c_ops_t *i2c, uint8_t bw_0_to_15);
int es9038_set_anti_standby(const ks01_i2c_ops_t *i2c, bool disable_automute);
int es9038_set_sample_rate(const ks01_i2c_ops_t *i2c, uint32_t sample_rate_hz);
int es9038_set_input_mode(const ks01_i2c_ops_t *i2c, bool is_dsd);

#endif
