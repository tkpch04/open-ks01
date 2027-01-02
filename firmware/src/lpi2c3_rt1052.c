// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "lpi2c3_rt1052.h"

#ifndef OPENKS01_HOST_TEST

#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))

#define LPI2C3_MCR    (KS01_LPI2C3_BASE + 0x010u)
#define LPI2C3_MSR    (KS01_LPI2C3_BASE + 0x014u)
#define LPI2C3_MCFGR1 (KS01_LPI2C3_BASE + 0x024u)
#define LPI2C3_MCCR0  (KS01_LPI2C3_BASE + 0x048u)
#define LPI2C3_MTDR   (KS01_LPI2C3_BASE + 0x060u)
#define LPI2C3_MRDR   (KS01_LPI2C3_BASE + 0x070u)

#define LPI2C_TIMEOUT 25000u
#define LPI2C_ERR_MASK ((1u << 10) | (1u << 11) | (1u << 12)) /* NDF | ALF | FEF */

static void (*g_yield_cb)(void) = 0;
static bool g_in_yield = false;
static uint8_t g_i2c_err_streak = 0u;

void lpi2c3_set_yield_cb(void (*cb)(void)) {
    g_yield_cb = cb;
}

static inline void i2c_yield(void) {
    if (g_yield_cb && !g_in_yield) {
        g_in_yield = true;
        g_yield_cb();
        g_in_yield = false;
    }
}

static void i2c_recover_bus(void) {
    if (++g_i2c_err_streak >= 3u) {
        g_i2c_err_streak = 0u;
        lpi2c3_rt1052_init(250000u);
        return;
    }
    REG32(LPI2C3_MCR) |= (1u << 8) | (1u << 9); /* Clear TX/RX FIFOs */
    REG32(LPI2C3_MSR) = 0x00007F00u;
    REG32(LPI2C3_MTDR) = (2u << 8); /* Force STOP to release bus */
    for (uint32_t t = 0; t < 2000u; ++t) {
        if (REG32(LPI2C3_MSR) & (1u << 9)) break;
        i2c_yield();
    }
    REG32(LPI2C3_MSR) = 0x00007F00u;
}

static int wait_tx_ready(void) {
    for (uint32_t t = 0; t < LPI2C_TIMEOUT; ++t) {
        uint32_t msr = REG32(LPI2C3_MSR);
        if (msr & LPI2C_ERR_MASK) {
            i2c_recover_bus();
            return -2;
        }
        if (msr & 1u) return 0; /* TDF */
        i2c_yield();
    }
    i2c_recover_bus();
    return -1;
}

static int wait_stop(void) {
    for (uint32_t t = 0; t < LPI2C_TIMEOUT; ++t) {
        uint32_t msr = REG32(LPI2C3_MSR);
        if (msr & LPI2C_ERR_MASK) {
            i2c_recover_bus();
            return -2;
        }
        if (msr & (1u << 9)) { /* SDF */
            REG32(LPI2C3_MSR) = (1u << 9);
            g_i2c_err_streak = 0u;
            return 0;
        }
        i2c_yield();
    }
    i2c_recover_bus();
    return -1;
}

void lpi2c3_rt1052_init(uint32_t bus_hz) {
    (void)bus_hz;
    /* Ensure LPI2C3 clock gate in CCM_CCGR2 (bits 11:10) is enabled */
    REG32(0x400FC070u) |= (3u << 10);
    /* Software reset + clear FIFOs */
    REG32(LPI2C3_MCR) = (1u << 1) | (1u << 8) | (1u << 9);
    REG32(LPI2C3_MCR) = 0u;
    /* ~250 kHz rock-solid I2C timing for shared ES9038Q2M + SSD1306 bus (0 USB drop via i2c_yield) */
    REG32(LPI2C3_MCFGR1) = 0x00000000u;
    REG32(LPI2C3_MCCR0)  = (16u << 24) | (20u << 16) | (44u << 8) | 48u;
    REG32(LPI2C3_MCR)    = 1u; /* MEN */
}

static int rt_write_reg(uint8_t addr7, uint8_t reg, uint8_t val, void *ctx) {
    (void)ctx;
    REG32(LPI2C3_MSR) = 0x00007F00u;
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (4u << 8) | (uint32_t)(addr7 << 1); /* START + ADDR_W */
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = reg;
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = val;
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (2u << 8); /* STOP */
    return wait_stop();
}

static int rt_read_reg(uint8_t addr7, uint8_t reg, uint8_t *val, void *ctx) {
    (void)ctx;
    if (!val) return -1;
    REG32(LPI2C3_MSR) = 0x00007F00u;
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (4u << 8) | (uint32_t)(addr7 << 1);
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = reg;
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (4u << 8) | (uint32_t)((addr7 << 1) | 1u); /* REP START + ADDR_R */
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (1u << 8) | 0u; /* RX 1 byte */
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (2u << 8); /* STOP */

    for (uint32_t t = 0; t < LPI2C_TIMEOUT; ++t) {
        uint32_t r = REG32(LPI2C3_MRDR);
        if ((r & (1u << 14)) == 0u) {
            *val = (uint8_t)(r & 0xFFu);
            return wait_stop();
        }
        i2c_yield();
    }
    return -1;
}

static int rt_write_burst(uint8_t addr7, uint8_t ctrl, const uint8_t *data, uint16_t len, void *ctx) {
    (void)ctx;
    if (!data && len > 0u) return -1;
    REG32(LPI2C3_MSR) = 0x00007F00u;
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (4u << 8) | (uint32_t)(addr7 << 1);
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = ctrl;
    for (uint16_t i = 0; i < len; ++i) {
        if (wait_tx_ready() != 0) return -1;
        REG32(LPI2C3_MTDR) = data[i];
    }
    if (wait_tx_ready() != 0) return -1;
    REG32(LPI2C3_MTDR) = (2u << 8);
    return wait_stop();
}

ks01_i2c_ops_t lpi2c3_rt1052_ops(void) {
    return (ks01_i2c_ops_t){ rt_write_reg, rt_read_reg, rt_write_burst, 0 };
}

#else

void lpi2c3_rt1052_init(uint32_t bus_hz) { (void)bus_hz; }
void lpi2c3_set_yield_cb(void (*cb)(void)) { (void)cb; }
ks01_i2c_ops_t lpi2c3_rt1052_ops(void) { return (ks01_i2c_ops_t){ 0, 0, 0, 0 }; }

#endif
