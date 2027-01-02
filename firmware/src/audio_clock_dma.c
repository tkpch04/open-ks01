// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "audio_clock_dma.h"
#include "bsp_ks01.h"
#include <string.h>

#ifndef OPENKS01_HOST_TEST
#include "fsl_device_registers.h"

#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))
#define REG16(addr) (*(volatile uint16_t *)(uintptr_t)(addr))
#define REG8(addr)  (*(volatile uint8_t *)(uintptr_t)(addr))

#define CCM_ANALOG_PLL_AUDIO       (CCM_ANALOG_BASE + 0x070u)
#define CCM_ANALOG_PLL_AUDIO_NUM   (CCM_ANALOG_BASE + 0x080u)
#define CCM_ANALOG_PLL_AUDIO_DENOM (CCM_ANALOG_BASE + 0x090u)
#define CCM_ANALOG_MISC2           (CCM_ANALOG_BASE + 0x170u)

#define CCM_CSCMR2                 (CCM_BASE + 0x020u)
#define CCM_CS1CDR                 (CCM_BASE + 0x028u)
#define CCM_CCGR3                  (CCM_BASE + 0x074u)
#define CCM_CCGR5                  (CCM_BASE + 0x07Cu)

#define DMAMUX_CHCFG1              (KS01_DMAMUX_BASE + 0x004u)
#define DMA0_SERQ                  (KS01_DMA0_BASE + 0x01Bu)
#define DMA0_CERQ                  (KS01_DMA0_BASE + 0x01Au)
#define DMA0_CINT                  (KS01_DMA0_BASE + 0x01Fu)
#define DMA0_INT                   (KS01_DMA0_BASE + 0x024u)

#define DMA0_TCD1_BASE             (KS01_DMA0_BASE + 0x1020u)
#define FLEXIO2_SHIFTBUFBIS0       (KS01_FLEXIO2_BASE + 0x280u)

static audio_dma_engine_t *g_dma_eng = NULL;
#endif

audio_pll4_params_t audio_calc_pll4(uint32_t sample_rate_hz) {
    bool is_44k_family = (sample_rate_hz % 44100u) == 0u;
    /* Dynamic root clock so MCLK >= 128*Fs up to 384k:
     *   <=  96k: /8 -> MCLK 11.2896 / 12.288 MHz (256*Fs @ 48k, 128*Fs @ 96k)
     *   <= 192k: /4 -> MCLK 22.5792 / 24.576 MHz (128*Fs @ 192k)
     *    > 192k: /2 -> MCLK 45.1584 / 49.152 MHz (128*Fs @ 384k, 64*Fs @ 768k w/ Reg 0x0A=0x10)
     */
    uint8_t pred = 3u; /* /4 */
    uint8_t podf = 1u; /* /2 -> total /8 */
    uint32_t div_total = 8u;
    if (sample_rate_hz > 192000u) {
        pred = 0u; /* /1 */
        podf = 1u; /* /2 -> total /2 */
        div_total = 2u;
    } else if (sample_rate_hz > 96000u) {
        pred = 1u; /* /2 */
        podf = 1u; /* /2 -> total /4 */
        div_total = 4u;
    }

    if (is_44k_family) {
        /* 24 MHz * (30 + 1056/10000) / 4 = 180.6336 MHz */
        return (audio_pll4_params_t){
            .div_select = 30u,
            .num = 1056u,
            .denom = 10000u,
            .pll_out_hz = 180633600u,
            .flexio2_root_hz = 180633600u / div_total,
            .pred_div = pred,
            .podf_div = podf
        };
    }
    /* 24 MHz * (32 + 768/1000) / 4 = 196.608 MHz */
    return (audio_pll4_params_t){
        .div_select = 32u,
        .num = 768u,
        .denom = 1000u,
        .pll_out_hz = 196608000u,
        .flexio2_root_hz = 196608000u / div_total,
        .pred_div = pred,
        .podf_div = podf
    };
}

void audio_clock_configure_pll4(uint32_t sample_rate_hz) {
    audio_pll4_params_t p = audio_calc_pll4(sample_rate_hz);
#ifndef OPENKS01_HOST_TEST
    static uint32_t s_last_pll_hz = 0u;
    if (p.pll_out_hz != s_last_pll_hz) {
        /* Clear AUDIO_DIV_LSB (bit 15) & AUDIO_DIV_MSB (bit 23) in MISC2 -> /1 (exact V25 0x03706) */
        REG32(CCM_ANALOG_MISC2) &= ~((1u << 15) | (1u << 23));
        /* Bypass & power down PLL4 while reprogramming */
        REG32(CCM_ANALOG_PLL_AUDIO) = (1u << 16) | (1u << 12);
        REG32(CCM_ANALOG_PLL_AUDIO_NUM) = p.num;
        REG32(CCM_ANALOG_PLL_AUDIO_DENOM) = p.denom;
        /* Keep BYPASS=1 while locking: POST_DIV_SELECT=0 (/4), ENABLE=1, DIV_SELECT=p.div_select */
        REG32(CCM_ANALOG_PLL_AUDIO) = (1u << 16) | (1u << 13) | (uint32_t)p.div_select;
        ks01_bsp_wdog_kick();
        for (volatile uint32_t t = 0; t < 1000000u; ++t) {
            if (REG32(CCM_ANALOG_PLL_AUDIO) & (1u << 31)) break;
        }
        ks01_bsp_wdog_kick();
        /* Clear bypass once locked */
        REG32(CCM_ANALOG_PLL_AUDIO) &= ~(1u << 16);
        s_last_pll_hz = p.pll_out_hz;
    }

    /* Route FLEXIO2 clock from PLL4 (CCM_CSCMR2[FLEXIO2_CLK_SEL]=0, CS1CDR div=/4) */
    uint32_t cscmr2 = REG32(CCM_CSCMR2);
    cscmr2 &= ~(3u << 19);
    REG32(CCM_CSCMR2) = cscmr2;

    uint32_t cs1cdr = REG32(CCM_CS1CDR);
    cs1cdr &= ~((7u << 25) | (7u << 9));
    cs1cdr |= ((uint32_t)p.pred_div << 25) | ((uint32_t)p.podf_div << 9);
    REG32(CCM_CS1CDR) = cs1cdr;

    /* Ungate FLEXIO2 (CCGR3) and eDMA (CCGR5) clocks */
    REG32(CCM_CCGR3) |= (3u << 0);
    REG32(CCM_CCGR5) |= (3u << 6);
#else
    (void)p;
#endif
}

void audio_dma_init(audio_dma_engine_t *eng, uint32_t sample_rate_hz) {
    if (!eng) return;
    memset(eng, 0, sizeof(*eng));
    eng->sample_rate_hz = (sample_rate_hz > 0u) ? sample_rate_hz : 48000u;
    eng->prime_frames = (eng->sample_rate_hz > 192000u) ? 1024u : ((eng->sample_rate_hz > 96000u) ? 768u : 512u);
    eng->priming = 1u;
    audio_clock_configure_pll4(eng->sample_rate_hz);

#ifndef OPENKS01_HOST_TEST
    g_dma_eng = eng;
    REG8(DMA0_CERQ) = 1u;
    /* Verified KS01 DMAMUX CHCFG[1] = ENBL | Source 1 (FlexIO2 Request 0/1) */
    REG32(DMAMUX_CHCFG1) = 0u;
    REG32(DMAMUX_CHCFG1) = 0x80000001u;

    /* Configure eDMA Channel 1 TCD for circular ping-pong 32-bit transfers to FLEXIO2->SHIFTBUFBIS0 */
    const uint32_t total_bytes = (uint32_t)sizeof(eng->dma_buf);
    const uint16_t major_iters = (uint16_t)(total_bytes / 4u);

    REG32(DMA0_TCD1_BASE + 0x00u) = (uint32_t)(uintptr_t)eng->dma_buf; /* SADDR */
    REG16(DMA0_TCD1_BASE + 0x04u) = 4u;                                  /* SOFF */
    REG16(DMA0_TCD1_BASE + 0x06u) = (2u << 8) | 2u;                      /* ATTR: 32-bit src/dst */
    REG32(DMA0_TCD1_BASE + 0x08u) = 4u;                                  /* NBYTES */
    REG32(DMA0_TCD1_BASE + 0x0Cu) = (uint32_t)(-(int32_t)total_bytes);   /* SLAST wrap */
    REG32(DMA0_TCD1_BASE + 0x10u) = FLEXIO2_SHIFTBUFBIS0;                /* DADDR */
    REG16(DMA0_TCD1_BASE + 0x14u) = 0u;                                  /* DOFF */
    REG16(DMA0_TCD1_BASE + 0x16u) = major_iters;                         /* CITER */
    REG32(DMA0_TCD1_BASE + 0x18u) = 0u;                                  /* DLASTSGA */
    REG16(DMA0_TCD1_BASE + 0x1Cu) = (1u << 2) | (1u << 1);               /* CSR: INTHALF | INTMAJOR */
    REG16(DMA0_TCD1_BASE + 0x1Eu) = major_iters;                         /* BITER */

    /* Highest NVIC priority (0) for FlexIO2 DMA1, priority 1 for USB_OTG1 (IRQ 113) */
    (*(volatile uint8_t *)(0xE000E400u + 1u)) = 0x00u;
    (*(volatile uint8_t *)(0xE000E400u + 113u)) = 0x10u;
    /* Enable DMA1_DMA17 IRQ (IRQ 1) */
    (*(volatile uint32_t *)0xE000E100u) = (1u << 1);
#endif
}

void audio_dma_stop(audio_dma_engine_t *eng) {
    if (!eng) return;
#ifndef OPENKS01_HOST_TEST
    REG8(DMA0_CERQ) = 1u;
    REG8(DMA0_CINT) = 1u;
#endif
    eng->wr_idx = 0u;
    eng->rd_idx = 0u;
    eng->priming = 1u;
    memset(eng->dma_buf, 0, sizeof(eng->dma_buf));
}

void audio_dma_start(audio_dma_engine_t *eng) {
    if (!eng) return;
    audio_dma_fill_half(eng, 0u);
    audio_dma_fill_half(eng, 1u);
#ifndef OPENKS01_HOST_TEST
    REG8(DMA0_SERQ) = 1u;
#endif
}

uint32_t audio_dma_buffered_frames(const audio_dma_engine_t *eng) {
    if (!eng) return 0u;
    return eng->wr_idx - eng->rd_idx;
}

size_t audio_dma_push_stereo_i32(audio_dma_engine_t *eng, const int32_t *interleaved, size_t frames) {
    if (!eng || !interleaved) return 0u;
    size_t pushed = 0u;
    for (size_t i = 0; i < frames; ++i) {
        if ((eng->wr_idx - eng->rd_idx) >= AUDIO_RING_FRAMES) {
            eng->overrun_count++;
            break;
        }
        uint32_t slot = eng->wr_idx & (AUDIO_RING_FRAMES - 1u);
        eng->ring[slot * 2u]      = interleaved[i * 2u];
        eng->ring[slot * 2u + 1u] = interleaved[i * 2u + 1u];
        eng->wr_idx++;
        pushed++;
    }
    return pushed;
}

/*
 * Always writes full stereo (L, R) frame pairs; inserts clean zero pairs on underrun
 * so FLEXIO2 shifter framing never slips by 1 sample (eliminates L/R channel swap).
 */
void audio_dma_fill_half(audio_dma_engine_t *eng, uint8_t half_idx) {
    if (!eng) return;
    static int32_t s_fade_l = 0;
    static int32_t s_fade_r = 0;
    int32_t *dst = &eng->dma_buf[(size_t)(half_idx & 1u) * AUDIO_DMA_HALF * 2u];
    uint32_t avail = eng->wr_idx - eng->rd_idx;
    if (eng->priming) {
        if (avail < eng->prime_frames) {
            for (size_t i = 0; i < AUDIO_DMA_HALF; ++i) {
                if (s_fade_l != 0 || s_fade_r != 0) {
                    s_fade_l -= (s_fade_l >> 4) + ((s_fade_l > 0) ? 1 : (s_fade_l < 0 ? -1 : 0));
                    s_fade_r -= (s_fade_r >> 4) + ((s_fade_r > 0) ? 1 : (s_fade_r < 0 ? -1 : 0));
                    if (s_fade_l > -16 && s_fade_l < 16) s_fade_l = 0;
                    if (s_fade_r > -16 && s_fade_r < 16) s_fade_r = 0;
                }
                dst[i * 2u]      = s_fade_l;
                dst[i * 2u + 1u] = s_fade_r;
            }
            return;
        }
        eng->priming = 0u;
    }
    for (size_t i = 0; i < AUDIO_DMA_HALF; ++i) {
        if (eng->rd_idx != eng->wr_idx) {
            uint32_t slot = eng->rd_idx & (AUDIO_RING_FRAMES - 1u);
            s_fade_l = eng->ring[slot * 2u];
            s_fade_r = eng->ring[slot * 2u + 1u];
            dst[i * 2u]      = s_fade_l;
            dst[i * 2u + 1u] = s_fade_r;
            eng->rd_idx++;
        } else {
            s_fade_l -= (s_fade_l >> 4) + ((s_fade_l > 0) ? 1 : (s_fade_l < 0 ? -1 : 0));
            s_fade_r -= (s_fade_r >> 4) + ((s_fade_r > 0) ? 1 : (s_fade_r < 0 ? -1 : 0));
            if (s_fade_l > -16 && s_fade_l < 16) s_fade_l = 0;
            if (s_fade_r > -16 && s_fade_r < 16) s_fade_r = 0;
            dst[i * 2u]      = s_fade_l;
            dst[i * 2u + 1u] = s_fade_r;
            eng->underrun_count++;
            eng->priming = 1u;
        }
    }
}

#ifndef OPENKS01_HOST_TEST
void DMA1_DMA17_IRQHandler(void) {
    if (REG32(DMA0_INT) & (1u << 1)) {
        REG8(DMA0_CINT) = 1u;
        if (g_dma_eng) {
            g_dma_eng->dma_irq_count++;
            uint16_t citer = REG16(DMA0_TCD1_BASE + 0x16u);
            uint16_t half_iters = (uint16_t)(AUDIO_DMA_HALF * 2u);
            uint8_t completed_half = (citer <= half_iters) ? 0u : 1u;
            audio_dma_fill_half(g_dma_eng, completed_half);
        }
    }
}
#endif
