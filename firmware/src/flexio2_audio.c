// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "flexio2_audio.h"
#include "audio_clock_dma.h"
#include "bsp_ks01.h"

#ifndef OPENKS01_HOST_TEST
#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))
#define FLEXIO2_CTRL         (KS01_FLEXIO2_BASE + 0x008u)
#define FLEXIO2_SHIFTSTAT    (KS01_FLEXIO2_BASE + 0x010u)
#define FLEXIO2_SHIFTSDEN    (KS01_FLEXIO2_BASE + 0x030u)
#define FLEXIO2_SHIFTCTL0    (KS01_FLEXIO2_BASE + 0x080u)
#define FLEXIO2_SHIFTCTL2    (KS01_FLEXIO2_BASE + 0x088u)
#define FLEXIO2_SHIFTCFG0    (KS01_FLEXIO2_BASE + 0x100u)
#define FLEXIO2_SHIFTCFG2    (KS01_FLEXIO2_BASE + 0x108u)
#define FLEXIO2_SHIFTBUFBIS0 (KS01_FLEXIO2_BASE + 0x280u)
#define FLEXIO2_TIMCTL0      (KS01_FLEXIO2_BASE + 0x400u)
#define FLEXIO2_TIMCTL1    (KS01_FLEXIO2_BASE + 0x404u)
#define FLEXIO2_TIMCTL2    (KS01_FLEXIO2_BASE + 0x408u)
#define FLEXIO2_TIMCFG0    (KS01_FLEXIO2_BASE + 0x480u)
#define FLEXIO2_TIMCFG1    (KS01_FLEXIO2_BASE + 0x484u)
#define FLEXIO2_TIMCFG2    (KS01_FLEXIO2_BASE + 0x488u)
#define FLEXIO2_TIMCMP0    (KS01_FLEXIO2_BASE + 0x500u)
#define FLEXIO2_TIMCMP1    (KS01_FLEXIO2_BASE + 0x504u)
#define FLEXIO2_TIMCMP2    (KS01_FLEXIO2_BASE + 0x508u)
#endif

void flexio2_audio_stop_clean(flexio2_audio_state_t *st) {
    if (!st) return;
#ifndef OPENKS01_HOST_TEST
    /* Disable eDMA requests before SWRST so shifter FIFOs never shift L/R across rate changes. */
    REG32(FLEXIO2_SHIFTSDEN) = 0u;
    REG32(FLEXIO2_CTRL) = 0x2u; /* SWRST */
    REG32(FLEXIO2_CTRL) = 0x0u;
#endif
    st->running = false;
}

int flexio2_audio_configure(flexio2_audio_state_t *st, uint32_t sample_rate_hz, bool is_dsd) {
    if (!st || sample_rate_hz == 0u) return -1;
    flexio2_audio_stop_clean(st);
    st->sample_rate_hz = sample_rate_hz;
    st->mode = (is_dsd || sample_rate_hz >= KS01_DSD64_RATE_HZ)
                   ? KS01_AUDIO_MODE_DSD
                   : KS01_AUDIO_MODE_PCM;

#ifndef OPENKS01_HOST_TEST
    /*
     * Bit-exact FLEXIO2 register values verified from KS01 V25 CORE.BIN (0x0c9f0..0x0cc76):
     *   - Shifter 0 -> D17 (SDATA / DSD_L), clocked by Timer 0
     *   - Timer 0   -> D18 (BCLK), dual 8-bit baud/bit (64*Fs)
     *   - Timer 1   -> D12 (LRCLK), single 16-bit counter (Fs, enabled by Timer 0)
     *   - Timer 2   -> D13 (MCLK), dual 8-bit baud/bit (/2 -> 12.288 / 11.2896 MHz, always ON)
     */
    REG32(FLEXIO2_CTRL) = 0x40000000u; /* DBGE=1 */

    audio_pll4_params_t clk = audio_calc_pll4(sample_rate_hz);
    uint32_t half_ratio = clk.flexio2_root_hz / (sample_rate_hz * 2u);
    if (half_ratio < 64u) half_ratio = 64u;

    /* Shifter 0 -> D17 (PCM SDATA / DSD_L), TIMSEL=0 (Timer 0), SMOD=2 (TX), SSTART=1 */
    REG32(FLEXIO2_SHIFTCFG0) = 0x00000001u;
    REG32(FLEXIO2_SHIFTCTL0) = 0x00031102u;

    if (st->mode == KS01_AUDIO_MODE_PCM) {
        /* Timer 1 -> D12 (LRCLK), TIMENA=1 (Timer 0 enable), PINPOL=1, TIMOD=3 (16-bit) */
        REG32(FLEXIO2_SHIFTCTL2) = 0u;
        REG32(FLEXIO2_TIMCFG1)   = 0x00000100u;
        REG32(FLEXIO2_TIMCTL1)   = 0x22030C83u;
        REG32(FLEXIO2_TIMCMP1)   = half_ratio - 1u;

        /* Timer 0 -> D18 (BCLK), TRGSEL=1 (Shifter 0), TIMENA=2, TSTART=1, TIMOD=1 (dual 8-bit) */
        uint32_t bclk_div = (half_ratio >> 6);
        if (bclk_div == 0u) bclk_div = 1u;
        REG32(FLEXIO2_TIMCFG0)   = 0x00000202u;
        REG32(FLEXIO2_TIMCTL0)   = 0x01C31201u;
        REG32(FLEXIO2_TIMCMP0)   = (uint16_t)(((bclk_div - 1u) | 0x3F00u) & 0xFFFFu);
    } else {
        /* Native DSD: Shifter 2 -> D12 (DSD_R), Timer 0 -> D18 (DSD_CLK) */
        REG32(FLEXIO2_SHIFTCFG2) = 0x00000001u;
        REG32(FLEXIO2_SHIFTCTL2) = 0x00030C02u;
        REG32(FLEXIO2_TIMCTL1)   = 0u;
        REG32(FLEXIO2_TIMCFG0)   = 0x00000202u;
        REG32(FLEXIO2_TIMCTL0)   = 0x01C31201u;
        REG32(FLEXIO2_TIMCMP0)   = (uint16_t)(((half_ratio - 1u) | 0x3F00u) & 0xFFFFu);
    }

    /* Timer 2 -> D13 (MCLK), always running (TIMENA=0) so ES9038Q2M I2C is always clocked */
    REG32(FLEXIO2_TIMCFG2) = 0x00000000u;
    REG32(FLEXIO2_TIMCTL2) = 0x01C30D01u;
    REG32(FLEXIO2_TIMCMP2) = 0x00003F00u;
#endif
    return 0;
}

void flexio2_audio_start(flexio2_audio_state_t *st) {
    if (!st) return;
#ifndef OPENKS01_HOST_TEST
    /*
     * Enable DMA request + FLEXIO2 AFTER audio_dma_start() is armed:
     * SHIFTSTAT[0]==1 triggers eDMA immediately to load dma_buf[0] (LEFT) into
     * Slot 0 (LRCLK=LOW), keeping L/R channel alignment 100% exact without a
     * manual 1-word kickstart that would shift L into R.
     */
    uint32_t sden = (st->mode == KS01_AUDIO_MODE_DSD) ? 0x5u : 0x1u;
    REG32(FLEXIO2_SHIFTSDEN) = sden;
    /* DBGE | FASTACC (bit 2) | FLEXEN (bit 0) verified at CORE.BIN 0x0cc58/0x0cc72 */
    REG32(FLEXIO2_CTRL) = 0x40000005u;
#endif
    st->running = true;
}
