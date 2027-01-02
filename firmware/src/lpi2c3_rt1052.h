// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef LPI2C3_RT1052_H
#define LPI2C3_RT1052_H

#include "bsp_ks01.h"

void lpi2c3_rt1052_init(uint32_t bus_hz);
void lpi2c3_set_yield_cb(void (*cb)(void));
ks01_i2c_ops_t lpi2c3_rt1052_ops(void);

#endif
