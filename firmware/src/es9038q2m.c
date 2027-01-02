// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "es9038q2m.h"
#include <stddef.h>

/*
 * Verified ES9038Q2M (0x9038) register initialization from KS01 V25 CORE.BIN:
 *   - 0x0b026..0x0b052: Reg 0x0E |= 0x80 (soft-start output stage enabled!)
 *   - 0x0a922..0x0a968: Reg 0x01 = 0x80 (PCM I2S 32-bit; 0x83 for DSD)
 *   - 0x0aac6..0x0ab04: Reg 0x02 = 0x34 (serial/automute config)
 *   - Leaves ES9038Q2M factory defaults intact (does NOT clobber with ES9118 table 0x17E14!).
 */
typedef struct {
    uint8_t reg;
    uint8_t val;
} es9038_reg_pair_t;

static const es9038_reg_pair_t k_es9038q2m_init[] = {
    { 0x00u, 0x00u }, /* System Settings: normal clock gear */
    { 0x01u, 0x80u }, /* Input Selection: PCM I2S 32-bit (V25 0x0a92c) */
    { 0x02u, 0x34u }, /* Mixing / Serial Automute Config (V25 0x0aad4) */
    { 0x04u, 0x00u }, /* Automute Time: disabled (anti-standby) */
    { 0x06u, 0x48u }, /* De-emph bypass + smoothest 64-microstep volume_rate=0 (93.75 dB/s) */
    { 0x07u, 0x80u }, /* Filter & System Mute: Apodizing Fast, unmuted (bit 0 = 0) */
    { 0x0Au, 0x00u }, /* Master Mode / Sync: slave mode, MCLK >= 256*Fs */
    { 0x0Eu, 0x8Au }, /* Soft Start Config: bit 7 = 1 enables analog output stage (V25 0x0b044) */
    { 0x0Fu, 0x4Bu }, /* Volume Ch1: -37.5 dB safe startup */
    { 0x10u, 0x4Bu }, /* Volume Ch2: -37.5 dB safe startup */
};

/* ES9038Q2M Reg 0x07[7:5] digital filter bit patterns */
static const uint8_t k_filter_bits[7] = {
    0x80, /* 0: Apodizing Fast Roll-Off (0b100 << 5) */
    0x00, /* 1: Fast Roll-Off Linear Phase (0b000 << 5) */
    0x20, /* 2: Slow Roll-Off Linear Phase (0b001 << 5) */
    0x40, /* 3: Fast Roll-Off Minimum Phase (0b010 << 5) */
    0x60, /* 4: Slow Roll-Off Minimum Phase (0b011 << 5) */
    0xC0, /* 5: Corrected Minimum Phase Fast (0b110 << 5) */
    0xE0  /* 6: Brick Wall (0b111 << 5) */
};

int es9038_probe(const ks01_i2c_ops_t *i2c, uint8_t *chip_id_out) {
    if (!i2c || !i2c->read_reg || !chip_id_out) return -1;
    return i2c->read_reg(KS01_I2C_ADDR_ES9038Q2M, 0x40u, chip_id_out, i2c->ctx);
}

int es9038_init_default(const ks01_i2c_ops_t *i2c) {
    if (!i2c || !i2c->write_reg) return -1;
    for (size_t i = 0; i < sizeof(k_es9038q2m_init) / sizeof(k_es9038q2m_init[0]); ++i) {
        int rc = i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, k_es9038q2m_init[i].reg, k_es9038q2m_init[i].val, i2c->ctx);
        if (rc != 0) return rc;
    }
    return 0;
}

int es9038_set_filter(const ks01_i2c_ops_t *i2c, es9038_filter_t filter) {
    if (!i2c || !i2c->write_reg) return -1;
    uint8_t idx = (uint8_t)filter;
    if (idx >= 7u) idx = 1u;
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x07u, k_filter_bits[idx], i2c->ctx);
}

int es9038_set_volume_attenuation(const ks01_i2c_ops_t *i2c, uint8_t atten_half_db) {
    if (!i2c || !i2c->write_reg) return -1;
    int rc = i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x0Fu, atten_half_db, i2c->ctx);
    if (rc != 0) return rc;
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x10u, atten_half_db, i2c->ctx);
}

int es9038_soft_ramp_volume(const ks01_i2c_ops_t *i2c, uint8_t from_atten, uint8_t to_atten) {
    if (!i2c || !i2c->write_reg) return -1;
    int cur = (int)from_atten;
    int tgt = (int)to_atten;
    int step = (tgt > cur) ? 4 : -4;
    while (cur != tgt) {
        if ((step > 0 && cur + step > tgt) || (step < 0 && cur + step < tgt)) {
            cur = tgt;
        } else {
            cur += step;
        }
        int rc = es9038_set_volume_attenuation(i2c, (uint8_t)cur);
        if (rc != 0) return rc;
    }
    return 0;
}

int es9038_set_thd_comp(const ks01_i2c_ops_t *i2c, int16_t c2, int16_t c3) {
    if (!i2c || !i2c->write_reg) return -1;
    uint16_t u2 = (uint16_t)c2;
    uint16_t u3 = (uint16_t)c3;
    int rc = i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x16u, (uint8_t)(u2 & 0xFFu), i2c->ctx);
    if (rc != 0) return rc;
    rc = i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x17u, (uint8_t)(u2 >> 8), i2c->ctx);
    if (rc != 0) return rc;
    rc = i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x18u, (uint8_t)(u3 & 0xFFu), i2c->ctx);
    if (rc != 0) return rc;
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x19u, (uint8_t)(u3 >> 8), i2c->ctx);
}

int es9038_set_dpll_bandwidth(const ks01_i2c_ops_t *i2c, uint8_t bw_0_to_15) {
    if (!i2c || !i2c->write_reg) return -1;
    uint8_t bw = (bw_0_to_15 > 15u) ? 15u : bw_0_to_15;
    /* Reg 0x0C: bits[7:4] = I2S DPLL BW, bits[3:0] = DSD DPLL BW */
    uint8_t reg_c = (uint8_t)((bw << 4) | bw);
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x0Cu, reg_c, i2c->ctx);
}

int es9038_set_anti_standby(const ks01_i2c_ops_t *i2c, bool disable_automute) {
    if (!i2c || !i2c->write_reg) return -1;
    /* Reg 0x04 Automute Time: 0x00 disables automute standby, 0xFF = stock default */
    uint8_t val = disable_automute ? 0x00u : 0xFFu;
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x04u, val, i2c->ctx);
}

int es9038_set_sample_rate(const ks01_i2c_ops_t *i2c, uint32_t sample_rate_hz) {
    if (!i2c || !i2c->write_reg) return -1;
    /* MCLK is 45.158/49.152 MHz for 352.8k..768k: 128*Fs at 384k (Reg 0x0A=0x00), 64*Fs at 768k (128fs_mode=0x10) */
    uint8_t reg_a = (sample_rate_hz > 384000u) ? 0x10u : 0x00u;
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x0Au, reg_a, i2c->ctx);
}

int es9038_set_input_mode(const ks01_i2c_ops_t *i2c, bool is_dsd) {
    if (!i2c || !i2c->write_reg) return -1;
    /* Verified from V25 CORE.BIN 0x0a922..0x0a968: Reg 0x01 = 0x80 (PCM I2S 32-bit), 0x83 (DSD) */
    return i2c->write_reg(KS01_I2C_ADDR_ES9038Q2M, 0x01u, is_dsd ? 0x83u : 0x80u, i2c->ctx);
}
