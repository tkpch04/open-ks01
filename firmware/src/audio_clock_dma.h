// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef AUDIO_CLOCK_DMA_H
#define AUDIO_CLOCK_DMA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define AUDIO_RING_FRAMES  4096u /* Stereo 32-bit frames in non-cached DTCM (~5.3ms @ 768kHz, ~85ms @ 48kHz) */
#define AUDIO_DMA_HALF     256u  /* Frames per ping-pong DMA half-buffer */

typedef struct {
    uint8_t  div_select;
    uint32_t num;
    uint32_t denom;
    uint32_t pll_out_hz;
    uint32_t flexio2_root_hz;
    uint8_t  pred_div; /* CCM_CS1CDR PRED field (div = pred_div + 1) */
    uint8_t  podf_div; /* CCM_CS1CDR PODF field (div = podf_div + 1) */
} audio_pll4_params_t;

typedef struct {
    uint32_t sample_rate_hz;
    uint32_t underrun_count;
    uint32_t overrun_count;
    uint32_t prime_frames;
    volatile uint8_t  priming;
    volatile uint32_t dma_irq_count;
    volatile uint32_t wr_idx;
    volatile uint32_t rd_idx;
    int32_t  ring[AUDIO_RING_FRAMES * 2u];
    int32_t  dma_buf[AUDIO_DMA_HALF * 2u * 2u]; /* Ping + Pong stereo 32-bit */
} audio_dma_engine_t;

audio_pll4_params_t audio_calc_pll4(uint32_t sample_rate_hz);
void audio_clock_configure_pll4(uint32_t sample_rate_hz);

void audio_dma_init(audio_dma_engine_t *eng, uint32_t sample_rate_hz);
void audio_dma_stop(audio_dma_engine_t *eng);
void audio_dma_start(audio_dma_engine_t *eng);
size_t audio_dma_push_stereo_i32(audio_dma_engine_t *eng, const int32_t *interleaved, size_t frames);
void audio_dma_fill_half(audio_dma_engine_t *eng, uint8_t half_idx);
uint32_t audio_dma_buffered_frames(const audio_dma_engine_t *eng);

#endif
