// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "audio_clock_dma.h"
#include "bsp_ks01.h"
#include "es9038q2m.h"
#include "flexio2_audio.h"
#include "flexspi_nor.h"
#include "hid_protocol.h"
#include "lpi2c3_rt1052.h"
#include "oled_ssd1306.h"
#include "safety_boot.h"
#include "usb_ks01.h"
#include <math.h>
#include <stdio.h>
#include <string.h>

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

/* Last 4 KB sector of P25Q21H (256 KB NOR Flash) reserved for persistent user config */
#define KS01_CFG_FLASH_ADDR  (KS01_NOR_TOTAL_SIZE - KS01_NOR_SECTOR_SIZE)
#define KS01_ART_FLASH_ADDR  (KS01_NOR_TOTAL_SIZE - (3u * KS01_NOR_SECTOR_SIZE))
#define KS01_WIDGET_FLASH_ADDR (KS01_NOR_TOTAL_SIZE - (4u * KS01_NOR_SECTOR_SIZE))
#define KS01_WIDGET_MAGIC    0x32534B4Fu /* "OKS2" pixel-Y format */

typedef struct {
    uint32_t      magic;
    uint8_t       count;
    uint8_t       reserved[3];
    uint32_t      crc32;
    oled_widget_t widgets[OLED_MAX_WIDGETS];
} ks01_widget_blob_t;
#define KS01_ART_SECTORS     2u
#define KS01_ART_FLASH_SIZE  (KS01_ART_SECTORS * KS01_NOR_SECTOR_SIZE)
#define KS01_ART_MAGIC       0x41534B4Fu /* "OKSA" */

typedef struct {
    uint32_t magic;
    uint8_t  frame_count;
    uint8_t  fps;
    uint16_t reserved;
    uint32_t crc32;
} ks01_art_hdr_t;

static uint8_t g_custom_art_buf[OLED_ART_MAX_FRAMES * OLED_ART_FRAME_BYTES];
static uint8_t g_art_flash_buf[KS01_ART_FLASH_SIZE];

/* Place audio/DSP hot-path buffers in 600 MHz 0-wait-state uncached DTCM (unused in Bootloader Mode) */
#define DTCM_BSS __attribute__((section(".dtcm_bss"), aligned(32)))
DTCM_BSS static audio_dma_engine_t g_audio_dma;
DTCM_BSS static ks01_device_state_t g_dev;
DTCM_BSS static flexio2_audio_state_t g_audio;
static uint8_t g_nor_sector_buf[KS01_NOR_SECTOR_SIZE];

/* Precomputed 64-pt spectrum LUTs + 128-pt log frequency table (0 pow() at runtime!) */
DTCM_BSS static float g_hann64[64];
DTCM_BSS static float g_cos64[64];
DTCM_BSS static float g_sin64[64];
DTCM_BSS static float g_eq_freqs[OLED_WIDTH];

/* Sliced dual-band FFT buffers in 0-wait-state DTCM (~2 us per sub-slice -> 0 USB drops!) */
DTCM_BSS static float g_rta_cap[KS01_RTA_FFT_N];
DTCM_BSS static float g_rta_lo_ring[KS01_RTA_LO_N];
DTCM_BSS static float g_rta_re[KS01_RTA_FFT_N];
DTCM_BSS static float g_rta_im[KS01_RTA_FFT_N];
DTCM_BSS static float g_rta_hann[KS01_RTA_FFT_N];
DTCM_BSS static float g_rta_lo_hann[KS01_RTA_LO_N];
DTCM_BSS static float g_rta_tw_c[KS01_RTA_FFT_N / 2u];
DTCM_BSS static float g_rta_tw_s[KS01_RTA_FFT_N / 2u];
DTCM_BSS static float g_rta_band_hz[KS01_RTA_BANDS + 1u];
static uint8_t  g_rta_stage = 0u;
static uint16_t g_rta_sub = 0u;
static uint8_t  g_rta_lo_snap_wr = 0u;
static uint32_t g_rta_last_done_ms = 0u;

static void init_spectrum_luts(void) {
    for (int n = 0; n < 64; ++n) {
        g_hann64[n] = 0.5f - 0.5f * cosf((float)(2.0 * M_PI * n / 63.0));
        float a = (float)(2.0 * M_PI * n / 64.0);
        g_cos64[n] = cosf(a);
        g_sin64[n] = sinf(a);
    }
    const float f_min = log10f(20.0f);
    const float f_max = log10f(20000.0f);
    for (int x = 0; x < (int)OLED_WIDTH; ++x) {
        g_eq_freqs[x] = powf(10.0f, f_min + ((float)x / (float)(OLED_WIDTH - 1u)) * (f_max - f_min));
    }
    for (uint32_t n = 0; n < KS01_RTA_FFT_N; ++n) {
        g_rta_hann[n] = 0.5f - 0.5f * cosf((float)(2.0 * M_PI * n / (double)(KS01_RTA_FFT_N - 1u)));
    }
    for (uint32_t n = 0; n < KS01_RTA_LO_N; ++n) {
        g_rta_lo_hann[n] = 0.5f - 0.5f * cosf((float)(2.0 * M_PI * n / (double)(KS01_RTA_LO_N - 1u)));
    }
    for (uint32_t k = 0; k < KS01_RTA_FFT_N / 2u; ++k) {
        float a = (float)(2.0 * M_PI * k / (double)KS01_RTA_FFT_N);
        g_rta_tw_c[k] = cosf(a);
        g_rta_tw_s[k] = sinf(a);
    }
    for (uint32_t b = 0; b <= KS01_RTA_BANDS; ++b) {
        g_rta_band_hz[b] = powf(10.0f, f_min + ((float)b / (float)KS01_RTA_BANDS) * (f_max - f_min));
    }
}

static void step_hid_rta(ks01_device_state_t *dev, uint32_t now) {
    if (dev->hid_spec_active_until_ms == 0u ||
        (int32_t)(dev->hid_spec_active_until_ms - now) <= 0) {
        dev->hid_spec_active_until_ms = 0u;
        dev->rta_ready = 0u;
        g_rta_stage = 0u;
        g_rta_sub = 0u;
        return;
    }
    if (dev->is_dsd) {
        memset(dev->hid_rta, 0, sizeof(dev->hid_rta));
        dev->rta_ready = 0u;
        g_rta_stage = 0u;
        g_rta_sub = 0u;
        return;
    }
    if (dev->rta_ready == 0u) return;

    if (g_rta_stage == 0u) {
        if ((now - g_rta_last_done_ms) < 12u) return; /* Smooth ~50-60 FPS (~2 us DTCM sub-slices) */
        dev->rta_ready = 2u;
        /* Sub-slice: 64 samples per pass (~1.5 us in DTCM) */
        uint32_t end = (uint32_t)g_rta_sub + 64u;
        if (end > KS01_RTA_FFT_N) end = KS01_RTA_FFT_N;
        for (uint32_t i = g_rta_sub; i < end; ++i) {
            uint32_t r = 0u, v = i;
            for (int b = 0; b < 9; ++b) { r = (r << 1) | (v & 1u); v >>= 1; }
            g_rta_re[r] = g_rta_cap[i] * g_rta_hann[i];
            g_rta_im[r] = 0.0f;
        }
        g_rta_sub = (uint16_t)end;
        if (g_rta_sub >= KS01_RTA_FFT_N) {
            g_rta_sub = 0u;
            g_rta_stage = 1u;
        }
        return;
    }

    if (g_rta_stage <= 9u) {
        /* 9 stages of 512-pt FFT, 64 butterflies per pass (~1.5 us in DTCM) */
        uint32_t s = (uint32_t)(g_rta_stage - 1u);
        uint32_t half = 1u << s;
        uint32_t len = half << 1;
        uint32_t step = (KS01_RTA_FFT_N / 2u) >> s;
        uint32_t done = 0u;
        uint32_t bf_idx = g_rta_sub;
        while (done < 64u && bf_idx < (KS01_RTA_FFT_N / 2u)) {
            uint32_t grp = bf_idx >> s;
            uint32_t j = bf_idx & (half - 1u);
            uint32_t u = grp * len + j;
            uint32_t v = u + half;
            uint32_t tw = j * step;
            float wr = g_rta_tw_c[tw];
            float wi = -g_rta_tw_s[tw];
            float tr = g_rta_re[v] * wr - g_rta_im[v] * wi;
            float ti = g_rta_re[v] * wi + g_rta_im[v] * wr;
            g_rta_re[v] = g_rta_re[u] - tr;
            g_rta_im[v] = g_rta_im[u] - ti;
            g_rta_re[u] += tr;
            g_rta_im[u] += ti;
            bf_idx++;
            done++;
        }
        g_rta_sub = (uint16_t)bf_idx;
        if (g_rta_sub >= (KS01_RTA_FFT_N / 2u)) {
            g_rta_sub = 0u;
            g_rta_stage++;
        }
        return;
    }

    /* Stage 10: map high-band bins (>= 260 Hz) into hid_rta, 8 bands per pass (~2 us) */
    if (g_rta_stage == 10u) {
        uint32_t fs = dev->sample_rate_hz ? dev->sample_rate_hz : 48000u;
        uint8_t dec = dev->rta_decim ? dev->rta_decim : 1u;
        float bin_hz = ((float)fs / (float)dec) / (float)KS01_RTA_FFT_N;
        const float inv_norm = 1.0f / 128.0f;
        uint32_t end_b = (uint32_t)g_rta_sub + 8u;
        if (end_b > KS01_RTA_BANDS) end_b = KS01_RTA_BANDS;
        for (uint32_t b = g_rta_sub; b < end_b; ++b) {
            float f0 = g_rta_band_hz[b];
            float f1 = g_rta_band_hz[b + 1u];
            if (0.5f * (f0 + f1) < 260.0f) continue;
            int k0 = (int)(f0 / bin_hz);
            int k1 = (int)(f1 / bin_hz + 0.5f);
            if (k0 < 1) k0 = 1;
            if (k1 < k0) k1 = k0;
            if (k1 > 255) k1 = 255;
            float max_p2 = 0.0f;
            for (int k = k0; k <= k1; ++k) {
                float p2 = g_rta_re[k] * g_rta_re[k] + g_rta_im[k] * g_rta_im[k];
                if (p2 > max_p2) max_p2 = p2;
            }
            float mag = sqrtf(max_p2) * inv_norm;
            float db = (mag > 1.5849e-5f) ? (20.0f * log10f(mag)) : -96.0f;
            float q = (db + 96.0f) * (255.0f / 96.0f);
            if (q < 0.0f) q = 0.0f;
            if (q > 255.0f) q = 255.0f;
            dev->hid_rta[b] = (uint8_t)q;
        }
        g_rta_sub = (uint16_t)end_b;
        if (g_rta_sub >= KS01_RTA_BANDS) {
            g_rta_sub = 0u;
            g_rta_lo_snap_wr = dev->rta_lo_wr;
            g_rta_stage = 11u;
        }
        return;
    }

    /* Stage 11: low-band 256-pt bit-reverse copy + Hann (64 samples/pass, ~1.5 us) */
    if (g_rta_stage == 11u) {
        uint32_t end = (uint32_t)g_rta_sub + 64u;
        if (end > KS01_RTA_LO_N) end = KS01_RTA_LO_N;
        for (uint32_t i = g_rta_sub; i < end; ++i) {
            uint32_t r = 0u, v = i;
            for (int b = 0; b < 8; ++b) { r = (r << 1) | (v & 1u); v >>= 1; }
            uint8_t src_idx = (uint8_t)(g_rta_lo_snap_wr + i);
            g_rta_re[r] = g_rta_lo_ring[src_idx] * g_rta_lo_hann[i];
            g_rta_im[r] = 0.0f;
        }
        g_rta_sub = (uint16_t)end;
        if (g_rta_sub >= KS01_RTA_LO_N) {
            g_rta_sub = 0u;
            g_rta_stage = 12u;
        }
        return;
    }

    /* Stages 12..19: 8 radix-2 stages of 256-pt low-band FFT (64 bf/pass, ~1.5 us) */
    if (g_rta_stage <= 19u) {
        uint32_t s = (uint32_t)(g_rta_stage - 12u);
        uint32_t half = 1u << s;
        uint32_t len = half << 1;
        /* Reuse 512-pt twiddle table with 2x stride */
        uint32_t step = (KS01_RTA_FFT_N / 2u) >> s;
        uint32_t done = 0u;
        uint32_t bf_idx = g_rta_sub;
        while (done < 64u && bf_idx < (KS01_RTA_LO_N / 2u)) {
            uint32_t grp = bf_idx >> s;
            uint32_t j = bf_idx & (half - 1u);
            uint32_t u = grp * len + j;
            uint32_t v = u + half;
            uint32_t tw = j * step;
            float wr = g_rta_tw_c[tw];
            float wi = -g_rta_tw_s[tw];
            float tr = g_rta_re[v] * wr - g_rta_im[v] * wi;
            float ti = g_rta_re[v] * wi + g_rta_im[v] * wr;
            g_rta_re[v] = g_rta_re[u] - tr;
            g_rta_im[v] = g_rta_im[u] - ti;
            g_rta_re[u] += tr;
            g_rta_im[u] += ti;
            bf_idx++;
            done++;
        }
        g_rta_sub = (uint16_t)bf_idx;
        if (g_rta_sub >= (KS01_RTA_LO_N / 2u)) {
            g_rta_sub = 0u;
            g_rta_stage++;
        }
        return;
    }

    /* Stage 20: map low-band bins (< 260 Hz, 10.77 Hz/bin!) into hid_rta, 8 bands/pass */
    uint32_t fs = dev->sample_rate_hz ? dev->sample_rate_hz : 48000u;
    uint8_t dec = dev->rta_decim ? dev->rta_decim : 1u;
    float bin_hz_lo = ((float)fs / (float)(dec * 16u)) / (float)KS01_RTA_LO_N;
    const float inv_norm_lo = 1.0f / 64.0f; /* Hann 0.5 * 256/2 = 64 */
    uint32_t end_b = (uint32_t)g_rta_sub + 8u;
    if (end_b > KS01_RTA_BANDS) end_b = KS01_RTA_BANDS;
    for (uint32_t b = g_rta_sub; b < end_b; ++b) {
        float f0 = g_rta_band_hz[b];
        float f1 = g_rta_band_hz[b + 1u];
        if (0.5f * (f0 + f1) >= 260.0f) {
            g_rta_sub = KS01_RTA_BANDS;
            break;
        }
        int k0 = (int)(f0 / bin_hz_lo + 0.5f);
        int k1 = (int)(f1 / bin_hz_lo + 0.5f);
        if (k0 < 1) k0 = 1;
        if (k1 < k0) k1 = k0;
        if (k1 > 127) k1 = 127;
        float max_p2 = 0.0f;
        for (int k = k0; k <= k1; ++k) {
            float p2 = g_rta_re[k] * g_rta_re[k] + g_rta_im[k] * g_rta_im[k];
            if (p2 > max_p2) max_p2 = p2;
        }
        float mag = sqrtf(max_p2) * inv_norm_lo;
        float db = (mag > 1.5849e-5f) ? (20.0f * log10f(mag)) : -96.0f;
        float q = (db + 96.0f) * (255.0f / 96.0f);
        if (q < 0.0f) q = 0.0f;
        if (q > 255.0f) q = 255.0f;
        dev->hid_rta[b] = (uint8_t)q;
    }
    if (g_rta_sub < KS01_RTA_BANDS) g_rta_sub = (uint16_t)end_b;
    if (g_rta_sub >= KS01_RTA_BANDS) {
        dev->rta_idx = 0u;
        dev->rta_ready = 0u;
        g_rta_stage = 0u;
        g_rta_sub = 0u;
        g_rta_last_done_ms = now;
    }
}

static uint8_t lin_to_vu_pct(float pk) {
    if (pk < 1e-4f) return 0u;
    float db = 20.0f * log10f(pk);
    /* Map -48 dB..0 dB -> 0..100 */
    float pct = (db + 48.0f) * (100.0f / 48.0f);
    if (pct < 0.0f) return 0u;
    if (pct > 100.0f) return 100u;
    return (uint8_t)pct;
}

static void compute_oled_spec_16(ks01_device_state_t *dev) {
    static const uint8_t k_bins[OLED_SPEC_BINS] = {
        1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 15, 18, 22, 25, 28, 31
    };
    float x[64];
    for (int n = 0; n < 64; ++n) {
        x[n] = dev->spec_buf[n] * g_hann64[n];
    }
    dev->spec_ready = 0u;
    for (int b = 0; b < (int)OLED_SPEC_BINS; ++b) {
        uint32_t k = k_bins[b];
        float re = 0.0f, im = 0.0f;
        for (uint32_t n = 0; n < 64u; ++n) {
            uint32_t idx = (k * n) & 63u;
            re += x[n] * g_cos64[idx];
            im -= x[n] * g_sin64[idx];
        }
        float mag = sqrtf(re * re + im * im) * (1.0f / 8.0f);
        uint8_t h = 0u;
        if (mag > 1e-4f) {
            float db = 20.0f * log10f(mag) + (float)b * 0.7f + 6.0f;
            float norm = (db + 42.0f) * (22.0f / 42.0f);
            if (norm > 22.0f) norm = 22.0f;
            if (norm > 0.0f) h = (uint8_t)norm;
        }
        dev->vis.spec[b] = (h >= dev->vis.spec[b])
                               ? h
                               : ((dev->vis.spec[b] > 2u) ? (uint8_t)(dev->vis.spec[b] - 2u) : 0u);
        dev->vis.spec_peak[b] = (dev->vis.spec[b] >= dev->vis.spec_peak[b])
                                    ? dev->vis.spec[b]
                                    : ((dev->vis.spec_peak[b] > 1u) ? (uint8_t)(dev->vis.spec_peak[b] - 1u) : 0u);
    }
}

static void update_oled_visuals(ks01_device_state_t *dev) {
    bool out_muted = (dev->target_atten == 0xFFu) || dev->hw_muted || (dev->current_vol_pct == 0u);
    float vol_scale = out_muted ? 0.0f : ((float)dev->current_vol_pct / 100.0f);
    uint8_t target_l = lin_to_vu_pct(dev->live_peak_l * vol_scale);
    uint8_t target_r = lin_to_vu_pct(dev->live_peak_r * vol_scale);
    dev->live_peak_l *= 0.25f;
    dev->live_peak_r *= 0.25f;

    /* Fast attack, smooth ballistic decay for L/R VU bars */
    dev->vis.vu_l = (target_l >= dev->vis.vu_l)
                        ? target_l
                        : ((dev->vis.vu_l > 5u) ? (uint8_t)(dev->vis.vu_l - 5u) : 0u);
    dev->vis.vu_r = (target_r >= dev->vis.vu_r)
                        ? target_r
                        : ((dev->vis.vu_r > 5u) ? (uint8_t)(dev->vis.vu_r - 5u) : 0u);

    /* Peak-hold markers: hold stationary for ~600 ms (12 ticks @ 20 FPS), then glide smoothly down */
    static uint8_t s_hold_l = 0u;
    static uint8_t s_hold_r = 0u;
    if (dev->vis.vu_l >= dev->vis.peak_l) {
        dev->vis.peak_l = dev->vis.vu_l;
        s_hold_l = 12u;
    } else if (s_hold_l > 0u) {
        s_hold_l--;
    } else if (dev->vis.peak_l > 0u) {
        dev->vis.peak_l--;
    }
    if (dev->vis.vu_r >= dev->vis.peak_r) {
        dev->vis.peak_r = dev->vis.vu_r;
        s_hold_r = 12u;
    } else if (s_hold_r > 0u) {
        s_hold_r--;
    } else if (dev->vis.peak_r > 0u) {
        dev->vis.peak_r--;
    }

    /* 16-band real-time log-spaced spectrum analyzer (LUT-accelerated 64-pt DFT: ~8 us total!) */
    if (dev->cfg.oled_mode == OLED_MODE_SPECTRUM) {
        if (dev->spec_ready && !out_muted) {
            compute_oled_spec_16(dev);
            for (int b = 0; b < (int)OLED_SPEC_BINS; ++b) {
                uint8_t s = (uint8_t)((float)dev->vis.spec[b] * vol_scale);
                dev->vis.spec[b] = s;
                if (dev->vis.spec_peak[b] > s && dev->vis.spec_peak[b] > 0u) {
                    dev->vis.spec_peak[b]--;
                }
            }
        } else {
            dev->spec_ready = 0u;
            for (int b = 0; b < (int)OLED_SPEC_BINS; ++b) {
                if (dev->vis.spec[b] > 1u) dev->vis.spec[b]--;
                else dev->vis.spec[b] = 0u;
                if (dev->vis.spec_peak[b] > 0u) dev->vis.spec_peak[b]--;
            }
        }
    } else if (dev->cfg.oled_mode == OLED_MODE_SCOPE) {
        if (dev->spec_ready && !out_muted) {
            /* Zero-crossing rising-edge trigger in first 16 samples so waveform locks cleanly */
            int trig = 0;
            for (int i = 1; i < 16; ++i) {
                if (dev->spec_buf[i - 1] <= 0.0f && dev->spec_buf[i] > 0.0f) {
                    trig = i;
                    break;
                }
            }
            for (int i = 0; i < 64; ++i) {
                int idx = (trig + i) & 63;
                int py = (int)lrintf(dev->spec_buf[idx] * 26.0f * vol_scale);
                if (py < -10) py = -10;
                if (py > 10)  py = 10;
                dev->vis.scope[i] = (int8_t)py;
            }
            dev->spec_ready = 0u;
        } else {
            for (int i = 0; i < 64; ++i) {
                dev->vis.scope[i] = (int8_t)(dev->vis.scope[i] / 2);
            }
        }
    } else {
        dev->spec_ready = 0u;
    }
}

/* Compute 1 column of 128-pt EQ curve preview (~10 us, single log10f -> 0 USB drops!) */
static void compute_eq_curve_col(ks01_device_state_t *dev, int x) {
    const float fs = (float)(dev->sample_rate_hz ? dev->sample_rate_hz : 48000u);
    float total_db = dev->peq.enabled ? dev->peq.preamp_db : 0.0f;
    if (dev->peq.enabled && !dev->peq.dsd_bypass) {
        float w = (float)(2.0 * M_PI) * g_eq_freqs[x] / fs;
        float c1 = cosf(w), s1 = sinf(w);
        float c2 = 2.0f * c1 * c1 - 1.0f;
        float s2 = 2.0f * s1 * c1;
        float prod_m2 = 1.0f;
        for (uint8_t b = 0; b < PEQ_NUM_BANDS; ++b) {
            const peq_biquad_t *q = &dev->peq.bq[b];
            float nr = (float)q->tb0 + (float)q->tb1 * c1 + (float)q->tb2 * c2;
            float ni = -((float)q->tb1 * s1 + (float)q->tb2 * s2);
            float dr = 1.0f + (float)q->ta1 * c1 + (float)q->ta2 * c2;
            float di = -((float)q->ta1 * s1 + (float)q->ta2 * s2);
            prod_m2 *= (nr * nr + ni * ni) / (dr * dr + di * di + 1e-18f);
        }
        total_db += 10.0f * log10f(prod_m2 + 1e-18f);
    }
    int px = (int)lrintf(total_db * (11.0f / 12.0f));
    if (px < -11) px = -11;
    if (px > 11)  px = 11;
    dev->vis.eq_curve[x] = (int8_t)px;
}

static void recompute_eq_curve_preview(ks01_device_state_t *dev) {
    for (int x = 0; x < (int)OLED_WIDTH; ++x) {
        compute_eq_curve_col(dev, x);
    }
}

__attribute__((optimize("Os")))
static void load_widgets_from_nor(ks01_device_state_t *dev) {
    /* Default clean layout: Clock 2x + Rate + Vol + Temp + Preset + Mini VU */
    dev->widget_count = 6u;
    dev->widgets[0] = (oled_widget_t){ 1u, 2u,   2u, 1u }; /* Clock HH:MM 2x */
    dev->widgets[1] = (oled_widget_t){ 2u, 76u,  0u, 0u }; /* Rate */
    dev->widgets[2] = (oled_widget_t){ 3u, 108u, 0u, 0u }; /* Bit depth */
    dev->widgets[3] = (oled_widget_t){ 4u, 76u,  10u, 0u }; /* Vol */
    dev->widgets[4] = (oled_widget_t){ 5u, 108u, 10u, 0u }; /* Temp */
    dev->widgets[5] = (oled_widget_t){ 6u, 2u,   24u, 0u }; /* Preset */
    if (flexspi_nor_init() != 0) return;
    if (flexspi_nor_read(KS01_WIDGET_FLASH_ADDR, g_nor_sector_buf, KS01_NOR_SECTOR_SIZE) != 0) return;
    ks01_widget_blob_t blob;
    memcpy(&blob, g_nor_sector_buf, sizeof(blob));
    if (blob.magic != KS01_WIDGET_MAGIC || blob.count > OLED_MAX_WIDGETS) return;
    if (ks01_cfg_crc32((const uint8_t *)blob.widgets, sizeof(blob.widgets)) != blob.crc32) return;
    dev->widget_count = blob.count;
    memcpy(dev->widgets, blob.widgets, sizeof(blob.widgets));
}

__attribute__((optimize("Os")))
static void save_widgets_to_nor(const ks01_device_state_t *dev) {
    if (flexspi_nor_init() != 0) return;
    ks01_widget_blob_t blob;
    memset(&blob, 0, sizeof(blob));
    blob.magic = KS01_WIDGET_MAGIC;
    blob.count = (dev->widget_count <= OLED_MAX_WIDGETS) ? dev->widget_count : OLED_MAX_WIDGETS;
    memcpy(blob.widgets, dev->widgets, sizeof(blob.widgets));
    blob.crc32 = ks01_cfg_crc32((const uint8_t *)blob.widgets, sizeof(blob.widgets));
    memset(g_nor_sector_buf, 0xFF, sizeof(g_nor_sector_buf));
    memcpy(g_nor_sector_buf, &blob, sizeof(blob));
    flexspi_nor_set_yield_cb(usb_ks01_task);
    if (flexspi_nor_erase_sector_4k(KS01_WIDGET_FLASH_ADDR) == 0) {
        (void)flexspi_nor_write_4k(KS01_WIDGET_FLASH_ADDR, g_nor_sector_buf, KS01_NOR_SECTOR_SIZE);
    }
    flexspi_nor_set_yield_cb(NULL);
}

static void load_saved_config_from_nor(ks01_device_state_t *dev) {
    if (flexspi_nor_init() != 0) return;
    if (flexspi_nor_read(KS01_CFG_FLASH_ADDR, g_nor_sector_buf, KS01_NOR_SECTOR_SIZE) != 0) return;
    ks01_flash_config_t saved;
    memcpy(&saved, g_nor_sector_buf, sizeof(saved));
    if (ks01_cfg_validate(&saved)) {
        dev->cfg = saved;
        dev->current_vol_pct = dev->cfg.startup_vol_pct;
        return;
    }
    if (ks01_cfg_try_migrate_v5(g_nor_sector_buf, KS01_NOR_SECTOR_SIZE, &saved)) {
        dev->cfg = saved;
        dev->current_vol_pct = dev->cfg.startup_vol_pct;
        dev->save_flash_requested = true;
        return;
    }
    if (ks01_cfg_try_migrate_v4(g_nor_sector_buf, KS01_NOR_SECTOR_SIZE, &saved)) {
        dev->cfg = saved;
        dev->current_vol_pct = dev->cfg.startup_vol_pct;
        dev->save_flash_requested = true;
        return;
    }
    if (ks01_cfg_try_migrate_v3(g_nor_sector_buf, KS01_NOR_SECTOR_SIZE, &saved)) {
        dev->cfg = saved;
        dev->current_vol_pct = dev->cfg.startup_vol_pct;
        dev->save_flash_requested = true;
        return;
    }
    if (ks01_cfg_try_migrate_v2(g_nor_sector_buf, KS01_NOR_SECTOR_SIZE, &saved)) {
        dev->cfg = saved;
        dev->current_vol_pct = dev->cfg.startup_vol_pct;
        dev->save_flash_requested = true;
    }
}

static void save_config_to_nor(const ks01_flash_config_t *cfg) {
    if (flexspi_nor_init() != 0) return;
    memset(g_nor_sector_buf, 0xFF, sizeof(g_nor_sector_buf));
    memcpy(g_nor_sector_buf, cfg, sizeof(*cfg));
    flexspi_nor_set_yield_cb(usb_ks01_task);
    if (flexspi_nor_erase_sector_4k(KS01_CFG_FLASH_ADDR) == 0) {
        (void)flexspi_nor_write_4k(KS01_CFG_FLASH_ADDR, g_nor_sector_buf, KS01_NOR_SECTOR_SIZE);
    }
    flexspi_nor_set_yield_cb(NULL);
}

__attribute__((optimize("Os")))
static void load_custom_art_from_nor(ks01_device_state_t *dev) {
    dev->custom_art_buf = g_custom_art_buf;
    dev->custom_art_count = 0u;
    dev->custom_art_fps = 6u;
    dev->custom_art_ss_sec = 0u;
    if (flexspi_nor_init() != 0) return;
    if (flexspi_nor_read(KS01_ART_FLASH_ADDR, g_art_flash_buf, KS01_ART_FLASH_SIZE) != 0) return;
    ks01_art_hdr_t hdr;
    memcpy(&hdr, g_art_flash_buf, sizeof(hdr));
    if (hdr.magic != KS01_ART_MAGIC || hdr.frame_count == 0u || hdr.frame_count > OLED_ART_MAX_FRAMES) return;
    uint32_t data_len = (uint32_t)hdr.frame_count * OLED_ART_FRAME_BYTES;
    if (sizeof(hdr) + data_len > KS01_ART_FLASH_SIZE) return;
    if (ks01_cfg_crc32(g_art_flash_buf + sizeof(hdr), data_len) != hdr.crc32) return;
    memcpy(g_custom_art_buf, g_art_flash_buf + sizeof(hdr), data_len);
    dev->custom_art_count = hdr.frame_count;
    dev->custom_art_fps = (hdr.fps >= 1u && hdr.fps <= 15u) ? hdr.fps : 6u;
    uint8_t ss = (uint8_t)(hdr.reserved & 0xFFu);
    dev->custom_art_ss_sec = (ss <= 120u) ? ss : 0u;
}

__attribute__((optimize("Os")))
static void save_custom_art_to_nor(const ks01_device_state_t *dev) {
    if (flexspi_nor_init() != 0) return;
    memset(g_art_flash_buf, 0xFF, sizeof(g_art_flash_buf));
    uint32_t sectors = 1u;
    if (dev->custom_art_count > 0u && dev->custom_art_count <= OLED_ART_MAX_FRAMES) {
        uint32_t data_len = (uint32_t)dev->custom_art_count * OLED_ART_FRAME_BYTES;
        uint32_t total = (uint32_t)sizeof(ks01_art_hdr_t) + data_len;
        sectors = (total > KS01_NOR_SECTOR_SIZE) ? KS01_ART_SECTORS : 1u;
        ks01_art_hdr_t hdr = {
            .magic = KS01_ART_MAGIC,
            .frame_count = dev->custom_art_count,
            .fps = (dev->custom_art_fps >= 1u && dev->custom_art_fps <= 15u) ? dev->custom_art_fps : 6u,
            .reserved = (uint16_t)(dev->custom_art_ss_sec <= 120u ? dev->custom_art_ss_sec : 0u),
            .crc32 = ks01_cfg_crc32(g_custom_art_buf, data_len),
        };
        memcpy(g_art_flash_buf, &hdr, sizeof(hdr));
        memcpy(g_art_flash_buf + sizeof(hdr), g_custom_art_buf, data_len);
    }
    flexspi_nor_set_yield_cb(usb_ks01_task);
    for (uint32_t s = 0u; s < sectors; ++s) {
        uint32_t addr = KS01_ART_FLASH_ADDR + (s * KS01_NOR_SECTOR_SIZE);
        if (flexspi_nor_erase_sector_4k(addr) == 0) {
            if (dev->custom_art_count > 0u) {
                (void)flexspi_nor_write_4k(addr, g_art_flash_buf + (s * KS01_NOR_SECTOR_SIZE), KS01_NOR_SECTOR_SIZE);
            }
        }
        usb_ks01_task();
    }
    flexspi_nor_set_yield_cb(NULL);
}

static void show_toast(ks01_device_state_t *dev, uint32_t now, const char *title, const char *detail) {
    strncpy(dev->toast_title, title ? title : "", sizeof(dev->toast_title) - 1u);
    dev->toast_title[sizeof(dev->toast_title) - 1u] = '\0';
    strncpy(dev->toast_detail, detail ? detail : "", sizeof(dev->toast_detail) - 1u);
    dev->toast_detail[sizeof(dev->toast_detail) - 1u] = '\0';
    dev->toast_until_ms = now + 1150u;
    dev->vol_overlay_until_ms = now;
    dev->oled_dirty = true;
}

static bool check_loud_confirm(
    ks01_device_state_t *dev,
    uint32_t now,
    uint8_t kind,
    uint8_t target,
    float jump_db
) {
    if (jump_db < 1.5f) {
        dev->loud_confirm_kind = 0u;
        return true;
    }
    if (dev->loud_confirm_kind == kind
        && dev->loud_confirm_target == target
        && (int32_t)(dev->loud_confirm_until_ms - now) > 0) {
        dev->loud_confirm_kind = 0u;
        return true;
    }
    dev->loud_confirm_kind = kind;
    dev->loud_confirm_target = target;
    dev->loud_confirm_until_ms = now + 3000u;
    char hdr[28];
    int tenths = (int)(jump_db * 10.0f + 0.5f);
    if (tenths < 0) tenths = 0;
    if (tenths > 300) tenths = 300;
    snprintf(hdr, sizeof(hdr), "LOUD +%d.%d dB", tenths / 10, tenths % 10);
    show_toast(dev, now, hdr, "PRESS AGAIN (3s)");
    dev->toast_until_ms = now + 3000u;
    return false;
}

static void execute_btn_action(
    ks01_device_state_t *dev,
    const ks01_i2c_ops_t *i2c,
    uint8_t action,
    uint32_t now,
    bool *media_key_down
) {
    if (action == BTN_ACT_NONE) return;

    if (action == BTN_ACT_OLED_TOGGLE) {
        if (dev->oled_sleeping || !dev->cfg.oled_enabled) {
            dev->cfg.oled_enabled = 1u;
            dev->oled_sleeping = false;
            dev->last_ui_activity_ms = now;
            dev->oled_cfg_dirty = true;
            dev->oled_dirty = true;
        } else {
            dev->oled_sleeping = true;
            (void)oled_set_power(&dev->oled, i2c, false);
        }
        return;
    }

    dev->last_ui_activity_ms = now;
    if (dev->oled_sleeping && dev->cfg.oled_enabled) {
        dev->oled_dirty = true;
    }

    switch (action) {
    case BTN_ACT_VOL_UP:
    case BTN_ACT_VOL_DOWN:
        if ((dev->cfg.vol_mode & 0x01u) == 0u) {
            if (usb_ks01_send_media_key((action == BTN_ACT_VOL_UP) ? 0x00E9u : 0x00EAu)) {
                *media_key_down = true;
            }
        } else {
            dev->hw_muted = false;
            if (action == BTN_ACT_VOL_UP) {
                if (dev->current_vol_pct < dev->cfg.max_vol_pct) dev->current_vol_pct++;
            } else {
                if (dev->current_vol_pct > 0u) dev->current_vol_pct--;
            }
            dev->target_atten = ks01_pct_to_atten_curve(dev->current_vol_pct, (dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u);
            dev->toast_until_ms = now;
            dev->vol_overlay_until_ms = now + 1400u;
            dev->oled_dirty = true;
        }
        break;

    case BTN_ACT_PLAY_PAUSE:
        if (usb_ks01_send_media_key(0x00CDu)) *media_key_down = true;
        show_toast(dev, now, "MEDIA", "PLAY/PAUSE");
        break;

    case BTN_ACT_NEXT_TRACK:
        if (usb_ks01_send_media_key(0x00B5u)) *media_key_down = true;
        show_toast(dev, now, "MEDIA", "NEXT >>");
        break;

    case BTN_ACT_PREV_TRACK:
        if (usb_ks01_send_media_key(0x00B6u)) *media_key_down = true;
        show_toast(dev, now, "MEDIA", "<< PREV");
        break;

    case BTN_ACT_CYCLE_PRESET: {
        uint8_t next_slot = (uint8_t)((dev->cfg.active_slot + 1u) % KS01_PRESET_SLOTS);
        float jump = ks01_slot_switch_jump_db(dev, next_slot);
        if (!check_loud_confirm(dev, now, 2u, next_slot, jump)) break;
        uint8_t req[KS01_HID_PAYLOAD_LEN] = { HID_CMD_SWITCH_PRESET_SLOT, next_slot };
        uint8_t resp[KS01_HID_PAYLOAD_LEN];
        (void)ks01_hid_handle_packet(dev, req, resp);
        char hdr[20];
        snprintf(hdr, sizeof(hdr), "EQ PRESET %u", (unsigned)(next_slot + 1u));
        show_toast(dev, now, hdr, dev->cfg.slots[next_slot].name);
        break;
    }

    case BTN_ACT_MUTE_TOGGLE:
        if ((dev->cfg.vol_mode & 0x01u) == 0u) {
            if (usb_ks01_send_media_key(0x00E2u)) *media_key_down = true;
            show_toast(dev, now, "AUDIO", "MUTE");
        } else {
            dev->hw_muted = !dev->hw_muted;
            dev->target_atten = dev->hw_muted
                                    ? 0xFFu
                                    : ks01_pct_to_atten_curve(dev->current_vol_pct, (dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u);
            dev->toast_until_ms = now;
            dev->vol_overlay_until_ms = now + 1400u;
            dev->oled_dirty = true;
        }
        break;

    case BTN_ACT_CYCLE_OLED_MODE: {
        static const char *const k_modes[OLED_MODE_COUNT] = {
            "DASHBOARD", "VU METER", "SPECTRUM", "EQ CURVE", "SCOPE", "MINIMAL", "CUSTOM ART", "SIG PATH", "WIDGETS"
        };
        dev->cfg.oled_mode = (uint8_t)((dev->cfg.oled_mode + 1u) % OLED_MODE_COUNT);
        dev->oled_cfg_dirty = true;
        dev->flash_dirty = true;
        show_toast(dev, now, "OLED MODE", k_modes[dev->cfg.oled_mode]);
        break;
    }

    case BTN_ACT_TOGGLE_PEQ: {
        float jump = ks01_peq_toggle_jump_db(dev);
        if (!check_loud_confirm(dev, now, 1u, 0u, jump)) break;
        dev->cfg.peq_enabled = dev->cfg.peq_enabled ? 0u : 1u;
        peq_set_preamp(
            &dev->peq,
            (float)dev->cfg.slots[dev->cfg.active_slot].preamp_x10 / 10.0f,
            dev->cfg.peq_enabled != 0u
        );
        dev->eq_curve_dirty = true;
        dev->flash_dirty = true;
        show_toast(dev, now, "PARAM EQ", dev->cfg.peq_enabled ? "ENABLED" : "BYPASSED");
        break;
    }

    case BTN_ACT_CYCLE_DAC_FILTER: {
        static const char *const k_filts[7] = {
            "APODIZE", "FAST LIN", "SLOW LIN", "FAST MIN", "SLOW MIN", "HYBRID", "BRICKWALL"
        };
        dev->cfg.dac_filter = (uint8_t)((dev->cfg.dac_filter + 1u) % 7u);
        dev->dac_cfg_dirty = true;
        dev->flash_dirty = true;
        show_toast(dev, now, "DAC FILTER", k_filts[dev->cfg.dac_filter]);
        break;
    }

    case BTN_ACT_FLIP_OLED:
        dev->cfg.oled_flip_180 = dev->cfg.oled_flip_180 ? 0u : 1u;
        dev->oled_cfg_dirty = true;
        dev->flash_dirty = true;
        show_toast(dev, now, "OLED", "ROTATED");
        break;

    case BTN_ACT_TOGGLE_VOL_MODE:
        dev->cfg.vol_mode ^= 0x01u;
        dev->flash_dirty = true;
        show_toast(dev, now, "VOL MODE", (dev->cfg.vol_mode & 0x01u) ? "MEMORY HW" : "SYNC HOST");
        break;

    case BTN_ACT_OPEN_MENU:
        dev->menu_open = !dev->menu_open;
        dev->menu_idx = 0u;
        dev->menu_last_ms = now;
        dev->vol_overlay_until_ms = now;
        dev->toast_until_ms = now;
        dev->oled_dirty = true;
        break;

    default:
        break;
    }
}

#define OLED_MENU_COUNT 12u

static void get_menu_item_text(const ks01_device_state_t *dev, uint8_t idx, const char **label, char val[20]) {
    static const char *const k_filts[7] = { "APODIZE", "FAST LIN", "SLOW LIN", "FAST MIN", "SLOW MIN", "HYBRID", "BRICKWALL" };
    static const char *const k_modes[OLED_MODE_COUNT] = { "DASHBOARD", "VU METER", "SPECTRUM", "EQ CURVE", "SCOPE", "MINIMAL", "CUSTOM ART", "SIG PATH", "WIDGETS" };
    static const char *const k_xf[4] = { "OFF", "LOW 25%", "MED 40%", "HIGH 55%" };
    switch (idx) {
    case 0: *label = "PRESET SLOT"; snprintf(val, 20, "%u: %.12s", (unsigned)(dev->cfg.active_slot + 1u), dev->cfg.slots[dev->cfg.active_slot].name); break;
    case 1: *label = "PARAMETRIC EQ"; snprintf(val, 20, "%s", dev->cfg.peq_enabled ? "ON" : "BYPASS"); break;
    case 2: *label = "DAC FILTER"; snprintf(val, 20, "%s", k_filts[dev->cfg.dac_filter < 7u ? dev->cfg.dac_filter : 1u]); break;
    case 3: *label = "OLED MODE"; snprintf(val, 20, "%s", k_modes[dev->cfg.oled_mode < OLED_MODE_COUNT ? dev->cfg.oled_mode : 0u]); break;
    case 4: *label = "VOL MODE"; snprintf(val, 20, "%s", (dev->cfg.vol_mode & 0x01u) ? "MEMORY HW" : "SYNC HOST"); break;
    case 5: *label = "ISO LOUDNESS"; snprintf(val, 20, "%u%%", (unsigned)dev->cfg.loudness_pct); break;
    case 6: *label = "STEREO WIDTH"; snprintf(val, 20, "%u%%", (unsigned)dev->cfg.stereo_width_pct); break;
    case 7: *label = "CROSSFEED"; snprintf(val, 20, "%s", k_xf[dev->cfg.slots[dev->cfg.active_slot].crossfeed & 3u]); break;
    case 8: *label = "RATE PROFILE"; snprintf(val, 20, "%s", dev->cfg.rate_profile_en ? "AUTO ON" : "OFF"); break;
    case 9: *label = "ROTATE SCREEN"; snprintf(val, 20, "%s", dev->cfg.oled_flip_180 ? "180 DEG" : "NORMAL"); break;
    case 10: *label = "SAVE TO FLASH"; snprintf(val, 20, "%s", dev->flash_dirty ? "PRESS BOTH" : "SAVED"); break;
    default: *label = "EXIT MENU"; snprintf(val, 20, "CLOSE"); break;
    }
}

static void apply_menu_select(ks01_device_state_t *dev, uint32_t now) {
    uint8_t s = (dev->cfg.active_slot < KS01_PRESET_SLOTS) ? dev->cfg.active_slot : 0u;
    switch (dev->menu_idx) {
    case 0: {
        uint8_t next = (uint8_t)((s + 1u) % KS01_PRESET_SLOTS);
        float jump = ks01_slot_switch_jump_db(dev, next);
        if (!check_loud_confirm(dev, now, 2u, next, jump)) return;
        uint8_t req[KS01_HID_PAYLOAD_LEN] = { HID_CMD_SWITCH_PRESET_SLOT, next };
        uint8_t resp[KS01_HID_PAYLOAD_LEN];
        (void)ks01_hid_handle_packet(dev, req, resp);
        break;
    }
    case 1: {
        float jump = ks01_peq_toggle_jump_db(dev);
        if (!check_loud_confirm(dev, now, 1u, 0u, jump)) return;
        dev->cfg.peq_enabled = dev->cfg.peq_enabled ? 0u : 1u;
        peq_set_preamp(&dev->peq, (float)dev->cfg.slots[s].preamp_x10 / 10.0f, dev->cfg.peq_enabled != 0u);
        dev->eq_curve_dirty = true;
        dev->flash_dirty = true;
        break;
    }
    case 2:
        dev->cfg.dac_filter = (uint8_t)((dev->cfg.dac_filter + 1u) % 7u);
        dev->dac_cfg_dirty = true;
        dev->flash_dirty = true;
        break;
    case 3:
        dev->cfg.oled_mode = (uint8_t)((dev->cfg.oled_mode + 1u) % OLED_MODE_COUNT);
        dev->oled_cfg_dirty = true;
        dev->flash_dirty = true;
        break;
    case 4:
        dev->cfg.vol_mode ^= 0x01u;
        dev->flash_dirty = true;
        break;
    case 5:
        dev->cfg.loudness_pct = (uint8_t)((dev->cfg.loudness_pct + 25u) > 100u ? 0u : (dev->cfg.loudness_pct + 25u));
        peq_set_width_and_loudness(&dev->peq, dev->cfg.stereo_width_pct, dev->cfg.loudness_pct);
        peq_update_loudness_atten(&dev->peq, dev->last_atten);
        dev->flash_dirty = true;
        break;
    case 6:
        dev->cfg.stereo_width_pct = (uint8_t)((dev->cfg.stereo_width_pct + 25u) > 200u ? 0u : (dev->cfg.stereo_width_pct + 25u));
        peq_set_width_and_loudness(&dev->peq, dev->cfg.stereo_width_pct, dev->cfg.loudness_pct);
        dev->flash_dirty = true;
        break;
    case 7:
        dev->cfg.slots[s].crossfeed = (uint8_t)((dev->cfg.slots[s].crossfeed + 1u) & 3u);
        peq_set_extras(&dev->peq, dev->cfg.slots[s].auto_headroom != 0u, dev->cfg.slots[s].crossfeed);
        dev->flash_dirty = true;
        break;
    case 8:
        dev->cfg.rate_profile_en = dev->cfg.rate_profile_en ? 0u : 1u;
        if (dev->cfg.rate_profile_en) ks01_device_apply_rate_profile(dev);
        dev->flash_dirty = true;
        break;
    case 9:
        dev->cfg.oled_flip_180 = dev->cfg.oled_flip_180 ? 0u : 1u;
        dev->oled_cfg_dirty = true;
        dev->flash_dirty = true;
        break;
    case 10:
        ks01_cfg_seal(&dev->cfg);
        dev->flash_dirty = false;
        dev->save_flash_requested = true;
        dev->menu_open = false;
        show_toast(dev, now, "FLASH", "SAVED OK");
        return;
    default:
        dev->menu_open = false;
        break;
    }
    dev->menu_last_ms = now;
    dev->oled_dirty = true;
}

__attribute__((noreturn, noinline))
static void run_bootloader_loop(void) {
    usb_ks01_init(NULL, NULL, NULL, true);
    for (;;) {
        usb_ks01_task();
    }
}

__attribute__((noreturn))
static void enter_bootloader_on_ocram_stack(void) {
    /* Switch MSP to top of OCRAM (0x20240000) so DTCM (0x20000000) is 100% free for SDP flashloader */
    __asm volatile(
        "msr msp, %0\n"
        "dsb\n"
        "isb\n"
        "bx %1\n"
        :: "r"(0x20240000u), "r"(run_bootloader_loop) : "memory"
    );
    for (;;) {}
}

int main(void) {
    ks01_bsp_init_pins();

    ks01_boot_reason_t reason = ks01_safety_check_boot();
    if (reason != KS01_BOOT_NORMAL) {
        lpi2c3_rt1052_init(100000u);
        ks01_i2c_ops_t i2c_boot = lpi2c3_rt1052_ops();
        (void)oled_init(&g_dev.oled, &i2c_boot);
        oled_clear(&g_dev.oled);
        oled_draw_text(&g_dev.oled, 0u, 10u, "BOOTLOADER MODE");
        oled_draw_text(&g_dev.oled, 2u, 10u, "NXP SDP 1FC9:0130");
        oled_draw_text(&g_dev.oled, 3u, 10u, "READY FOR UPDATE");
        (void)oled_flush_burst(&g_dev.oled, &i2c_boot);
        enter_bootloader_on_ocram_stack();
    }

    ks01_bsp_dwt_init();
    ks01_bsp_set_amp_mute(true);
    ks01_bsp_set_dac_reset(false);

    /*
     * Start Audio PLL4 + eDMA + FLEXIO2 MCLK/BCLK/LRCLK FIRST:
     * Arm eDMA BEFORE flexio2_audio_start() so dma_buf[0] (LEFT) loads Slot 0 cleanly!
     * ESS ES9038Q2M's internal I2C state machine requires MCLK running to ACK 0x48!
     */
    audio_dma_init(&g_audio_dma, 48000u);
    (void)flexio2_audio_configure(&g_audio, 48000u, false);
    audio_dma_start(&g_audio_dma);
    flexio2_audio_start(&g_audio);

    /* Exact V25 ES9038Q2M hardware reset pulse (0x0ab86..0x0abb4) with MCLK running */
    for (volatile uint32_t d = 0; d < 1000000u; ++d) { __asm volatile("nop"); }
    ks01_bsp_set_dac_reset(true);
    for (volatile uint32_t d = 0; d < 200000u; ++d) { __asm volatile("nop"); }
    ks01_bsp_set_dac_reset(false);
    for (volatile uint32_t d = 0; d < 1000000u; ++d) { __asm volatile("nop"); }
    ks01_bsp_set_dac_reset(true);
    /* Wait ~60 ms for ES9038Q2M + SSD1306 OLED power-on reset */
    for (volatile uint32_t d = 0; d < 6000000u; ++d) { __asm volatile("nop"); }
    lpi2c3_rt1052_init(200000u);

    ks01_i2c_ops_t i2c = lpi2c3_rt1052_ops();
    uint8_t chip_id = 0u;
    int probe_rc = es9038_probe(&i2c, &chip_id);
    int dac_rc = es9038_init_default(&i2c);

    ks01_device_init_state(&g_dev, &i2c);
    g_dev.dma_eng = &g_audio_dma;
    g_dev.dac_chip_id = (probe_rc == 0) ? chip_id : 0xEEu;
    g_dev.dac_init_rc = (int8_t)dac_rc;
    g_dev.oled_init_rc = (int8_t)oled_init(&g_dev.oled, &i2c);

    /* Bring up USB1 + PLL3 (480 MHz) first so FlexSPI root clock is active on cold boot */
    usb_ks01_init(&g_dev, &g_audio, &g_audio_dma, false);

    /* Load saved user config from SPI NOR Flash safely after PLL3/USB1 are running */
    load_saved_config_from_nor(&g_dev);
    load_custom_art_from_nor(&g_dev);
    load_widgets_from_nor(&g_dev);
    ks01_device_apply_config(&g_dev);
    init_spectrum_luts();
    g_dev.rta_buf = g_rta_cap;
    g_dev.rta_lo_ring = g_rta_lo_ring;
    recompute_eq_curve_preview(&g_dev);

    /* Show sleek full-pixel boot splash banner AFTER apply_config (respects saved rotate/brightness) */
    if (g_dev.cfg.oled_enabled) {
        oled_render_splash(&g_dev.oled, KS01_FW_VERSION);
        (void)oled_flush_burst(&g_dev.oled, &i2c);
    }

    /* Pump USB High-Speed ISO audio continuously during every I2C wait -> 0 dropped packets! */
    lpi2c3_set_yield_cb(usb_ks01_task);

    /* Unmute headphone amp only after DAC, PLL4, FLEXIO2, eDMA, and USB are active */
    ks01_bsp_set_amp_mute(false);

    /* Enable Cortex-M7 FPU Flush-to-Zero + Default-NaN so biquad denormals never stall DSP */
    {
        uint32_t fpscr;
        __asm volatile("vmrs %0, fpscr" : "=r"(fpscr));
        fpscr |= (1u << 24) | (1u << 25);
        __asm volatile("vmsr fpscr, %0" : : "r"(fpscr));
    }

    /* Delay clearing SNVS fault counter until 10 s of healthy uptime so boot-looping WDOG resets reach SDP recovery. */
    ks01_bsp_tempmon_init();
    ks01_thermal_init(&g_dev.thermal);
    uint32_t boot_ms = ks01_millis();
    bool     boot_marked_healthy = false;
    bool     therm_amp_muted = false;
    uint8_t  prev_therm_flags = 0u;
    g_dev.last_ui_activity_ms = boot_ms;

    /* Enable 4.0 s hardware watchdog ONLY in normal mode (never in SDP recovery). */
    ks01_bsp_wdog_init_4s();
    uint32_t last_wdog_dma_irq = g_audio_dma.dma_irq_count;

    uint32_t last_poll_ms = boot_ms;
    uint32_t last_vol_ms  = boot_ms;
    uint32_t last_dac_poll_ms = boot_ms;
    uint32_t last_oled_ms = boot_ms;
    uint32_t splash_until_ms = boot_ms + 2200u;
    uint8_t  oled_flush_idx = OLED_PAGES;

    /* 8-gesture button state machine: Single / Double / Long on Vol+ & Vol-, plus Both Short / Long */
    enum { BTN_ST_IDLE = 0, BTN_ST_DOWN, BTN_ST_WAIT_DBL, BTN_ST_COMBO, BTN_ST_WAIT_ALL_UP };
    uint8_t  btn_state = BTN_ST_IDLE;
    uint8_t  btn_active = 0u;
    uint32_t btn_ts_ms = boot_ms;
    uint32_t btn_rep_ms = boot_ms;
    bool     btn_long_fired = false;

    for (;;) {
        usb_ks01_task();
        uint32_t t_other0 = ks01_bsp_dwt_cycles();
        peq_auto_headroom_step(&g_dev.peq);
        peq_loudness_step(&g_dev.peq);

        uint32_t now = ks01_millis();

        /* Kick WDOG1 only when both main loop and audio DMA ISR are alive. */
        {
            uint32_t cur_dma_irq = g_audio_dma.dma_irq_count;
            if (cur_dma_irq != last_wdog_dma_irq) {
                last_wdog_dma_irq = cur_dma_irq;
                ks01_bsp_wdog_kick();
            }
        }
        if (!boot_marked_healthy && (now - boot_ms) >= 10000u) {
            boot_marked_healthy = true;
            ks01_safety_mark_healthy();
        }
#ifdef OPENKS01_HW_FAULT_TEST
        if (g_dev.test_hang_requested) {
            for (;;) {
                __asm volatile("nop");
            }
        }
#endif

        /* Apply deferred ES9038Q2M sample-rate / PCM-vs-DSD input mode update + brief mute guard until DPLL relocks */
        static bool s_last_dsd = false;
        if (g_dev.rate_changed_dirty || g_dev.is_dsd != s_last_dsd) {
            bool rate_dirty = g_dev.rate_changed_dirty;
            g_dev.rate_changed_dirty = false;
            g_dev.last_atten = 0xFFu;
            g_dev.rate_unmute_at_ms = now + 120u;
            (void)es9038_set_volume_attenuation(&i2c, 0xFFu);
            if (g_dev.is_dsd != s_last_dsd) {
                s_last_dsd = g_dev.is_dsd;
                for (int tries = 0; tries < 3; ++tries) {
                    if (es9038_set_input_mode(&i2c, s_last_dsd) == 0) break;
                }
            }
            if (rate_dirty) {
                for (int tries = 0; tries < 3; ++tries) {
                    if (es9038_set_sample_rate(&i2c, g_dev.sample_rate_hz) == 0) break;
                }
                if (g_dev.cfg.rate_profile_en) {
                    ks01_device_apply_rate_profile(&g_dev);
                }
            }
        }

        /* Auto-rate-sync guard: if Windows audiodg.exe streams 2x/0.5x after rapid live rate switch,
         * snap clock/DMA/DAC to the real incoming stream rate after 2 consecutive 250 ms checks (~500 ms). */
        static uint32_t s_rs_ms = 0u;
        static uint32_t s_rs_rx = 0u;
        static uint32_t s_rs_cand = 0u;
        static uint8_t  s_rs_hits = 0u;
        if ((now - s_rs_ms) >= 250u) {
            uint32_t dt = now - s_rs_ms;
            uint32_t d_rx = g_dev.usb_rx_frames - s_rs_rx;
            s_rs_ms = now;
            s_rs_rx = g_dev.usb_rx_frames;
            if (dt > 0u && dt < 2000u && !g_dev.is_dsd && ((int32_t)(g_dev.rate_unmute_at_ms - now) <= 0)) {
                uint32_t meas = (uint32_t)(((uint64_t)d_rx * 1000u) / dt);
                uint32_t cur = g_dev.sample_rate_hz;
                uint32_t diff = (meas > cur) ? (meas - cur) : (cur - meas);
                if (meas >= 38000u && diff > (cur / 4u)) {
                    static const uint32_t k_valid_fs[10] = {
                        44100u, 48000u, 88200u, 96000u, 176400u, 192000u, 352800u, 384000u, 705600u, 768000u
                    };
                    uint32_t best = 0u;
                    uint32_t best_err = 0xFFFFFFFFu;
                    for (int k = 0; k < 10; ++k) {
                        uint32_t r = k_valid_fs[k];
                        uint32_t e = (meas > r) ? (meas - r) : (r - meas);
                        if (e < best_err && e < (r / 20u)) {
                            best_err = e;
                            best = r;
                        }
                    }
                    if (best != 0u && best != cur) {
                        if (best == s_rs_cand) {
                            if (++s_rs_hits >= 2u) {
                                s_rs_hits = 0u;
                                s_rs_cand = 0u;
                                usb_ks01_force_sample_rate(best);
                                s_rs_rx = g_dev.usb_rx_frames;
                            }
                        } else {
                            s_rs_cand = best;
                            s_rs_hits = 1u;
                        }
                    } else {
                        s_rs_hits = 0u;
                    }
                } else {
                    s_rs_hits = 0u;
                }
            }
        }

        /* Apply deferred DAC register updates cleanly outside USB callbacks */
        if (g_dev.dac_cfg_dirty) {
            g_dev.dac_cfg_dirty = false;
            (void)es9038_set_filter(&i2c, (es9038_filter_t)g_dev.cfg.dac_filter);
            (void)es9038_set_thd_comp(&i2c, g_dev.cfg.thd_c2, g_dev.cfg.thd_c3);
            (void)es9038_set_dpll_bandwidth(&i2c, g_dev.cfg.dpll_bandwidth);
            (void)es9038_set_anti_standby(&i2c, g_dev.cfg.anti_standby != 0u);
        }

        /* Incremental 2-columns-per-tick EQ curve recompute (only when Mode 3 active -> 0 USB drops!) */
        static uint8_t s_eq_col = OLED_WIDTH;
        if (g_dev.eq_curve_dirty && g_dev.cfg.oled_mode == OLED_MODE_EQ_CURVE) {
            g_dev.eq_curve_dirty = false;
            s_eq_col = 0u;
        }
        if (s_eq_col < OLED_WIDTH) {
            compute_eq_curve_col(&g_dev, (int)s_eq_col++);
            if (s_eq_col < OLED_WIDTH) compute_eq_curve_col(&g_dev, (int)s_eq_col++);
            if (s_eq_col == OLED_WIDTH) g_dev.oled_dirty = true;
        }

        /* Poll MIMXRT1052 die temp once per second (avoid unneeded I2C traffic on DAC bus once probed) */
        if ((now - last_dac_poll_ms) >= 1000u) {
            last_dac_poll_ms = now;
            if (g_dev.dac_chip_id == 0u) {
                uint8_t live_id = 0u;
                if (es9038_probe(&i2c, &live_id) == 0) {
                    g_dev.dac_chip_id = live_id;
                }
            }
            bool t_ok = ks01_bsp_tempmon_poll_c(&g_dev.mcu_temp_c);
            uint8_t tf = ks01_thermal_step(&g_dev.thermal, t_ok, g_dev.mcu_temp_c);
            if (tf != prev_therm_flags) {
                char td[22];
                if ((tf & KS01_THERM_FLAG_MUTED) != 0u) {
                    g_dev.last_ui_activity_ms = now;
                    snprintf(td, sizeof(td), "%dC - COOLING", (int)g_dev.mcu_temp_c);
                    show_toast(&g_dev, now, "THERMAL MUTE", td);
                } else if ((tf & KS01_THERM_FLAG_WARN) != 0u && (prev_therm_flags & KS01_THERM_FLAG_WARN) == 0u) {
                    g_dev.last_ui_activity_ms = now;
                    snprintf(td, sizeof(td), "DIE TEMP %dC", (int)g_dev.mcu_temp_c);
                    show_toast(&g_dev, now, "THERMAL WARN", td);
                } else if ((tf & KS01_THERM_FLAG_INVALID) != 0u && (prev_therm_flags & KS01_THERM_FLAG_INVALID) == 0u) {
                    g_dev.last_ui_activity_ms = now;
                    show_toast(&g_dev, now, "TEMP SENSOR", "READ INVALID");
                }
                prev_therm_flags = tf;
            }
            if ((tf & KS01_THERM_FLAG_MUTED) != 0u) {
                /* Keep OLED awake and thermal mute banner visible while muted. */
                g_dev.last_ui_activity_ms = now;
                char td[22];
                snprintf(td, sizeof(td), "%dC - COOLING", (int)g_dev.mcu_temp_c);
                show_toast(&g_dev, now, "THERMAL MUTE", td);
            }
        }

        /* Silky 0.5 dB / 6 ms analog-feel volume glide (hold mute while DAC DPLL relocks or thermal mute active) */
        bool rate_hold = ((int32_t)(g_dev.rate_unmute_at_ms - now) > 0);
        bool therm_muted = ks01_thermal_is_muted(&g_dev.thermal);
        uint8_t eff_target = therm_muted ? 0xFFu : g_dev.target_atten;
        if (!therm_muted && therm_amp_muted) {
            therm_amp_muted = false;
            ks01_bsp_set_amp_mute(false);
        }
        if (!rate_hold && g_dev.last_atten != eff_target && (now - last_vol_ms) >= 6u) {
            last_vol_ms = now;
            uint8_t next_atten;
            if (eff_target == 0xFFu) {
                next_atten = (g_dev.last_atten < 110u) ? (uint8_t)(g_dev.last_atten + 2u) : 0xFFu;
            } else if (g_dev.last_atten == 0xFFu) {
                next_atten = (eff_target < 100u) ? 100u : eff_target;
            } else if (g_dev.last_atten < eff_target) {
                next_atten = (uint8_t)(g_dev.last_atten + 1u);
            } else {
                next_atten = (uint8_t)(g_dev.last_atten - 1u);
            }
            if (es9038_set_volume_attenuation(&i2c, next_atten) == 0) {
                g_dev.last_atten = next_atten;
                peq_update_loudness_atten(&g_dev.peq, g_dev.last_atten);
            }
        }
        if (therm_muted && !therm_amp_muted && g_dev.last_atten == 0xFFu) {
            therm_amp_muted = true;
            ks01_bsp_set_amp_mute(true);
        }

        /* Apply deferred OLED settings (only send I2C for fields that actually changed -> 0 flicker!) */
        static uint8_t s_prev_fb[OLED_PAGES][OLED_WIDTH];
        static bool    s_prev_valid = false;
        static uint8_t s_last_overlay_kind = 0u;
        static uint8_t s_last_power = 0xFFu;
        static uint8_t s_last_bright = 0xFFu;
        static uint8_t s_last_flip = 0xFFu;
        static uint8_t s_last_mode = 0xFFu;
        static uint8_t s_oled_err_streak = 0u;
        if (g_dev.oled_cfg_dirty) {
            g_dev.oled_cfg_dirty = false;
            bool woke = g_dev.oled_sleeping;
            g_dev.oled_sleeping = false;
            g_dev.last_ui_activity_ms = now;
            if (woke || g_dev.cfg.oled_enabled != s_last_power) {
                if (oled_set_power(&g_dev.oled, &i2c, g_dev.cfg.oled_enabled != 0u) == 0) {
                    s_last_power = g_dev.cfg.oled_enabled;
                } else {
                    g_dev.oled_cfg_dirty = true;
                }
            }
            if (g_dev.cfg.oled_brightness != s_last_bright) {
                if (oled_set_brightness(&g_dev.oled, &i2c, g_dev.cfg.oled_brightness) == 0) {
                    s_last_bright = g_dev.cfg.oled_brightness;
                } else {
                    g_dev.oled_cfg_dirty = true;
                }
            }
            if (g_dev.cfg.oled_flip_180 != s_last_flip) {
                if (oled_set_flip_180(&g_dev.oled, &i2c, g_dev.cfg.oled_flip_180 != 0u) == 0) {
                    s_last_flip = g_dev.cfg.oled_flip_180;
                    s_prev_valid = false;
                    oled_flush_idx = 0u;
                } else {
                    g_dev.oled_cfg_dirty = true;
                }
            }
            if (g_dev.cfg.oled_mode != s_last_mode) {
                s_last_mode = g_dev.cfg.oled_mode;
                if (g_dev.cfg.oled_mode == OLED_MODE_EQ_CURVE) {
                    g_dev.eq_curve_dirty = true;
                }
                s_prev_valid = false;
                oled_flush_idx = OLED_PAGES;
                last_oled_ms = now - 60u;
                g_dev.oled_dirty = true;
            }
        }

        /* Non-blocking page-by-page ~20 FPS OLED animator with page-diffing + self-heal recovery */
        bool anim_mode = (g_dev.cfg.oled_mode != OLED_MODE_EQ_CURVE);
        bool in_splash = ((int32_t)(splash_until_ms - now) > 0);
        bool in_loud_toast = (g_dev.loud_confirm_kind != 0u) && ((int32_t)(g_dev.loud_confirm_until_ms - now) > 0);
        bool in_menu = g_dev.menu_open && !in_loud_toast;
        bool in_vol_overlay = !in_menu && !in_loud_toast && ((int32_t)(g_dev.vol_overlay_until_ms - now) > 0);
        bool in_toast = in_loud_toast || (!in_menu && !in_vol_overlay && ((int32_t)(g_dev.toast_until_ms - now) > 0));
        uint8_t overlay_kind = in_menu ? 3u : (in_vol_overlay ? 1u : (in_toast ? 2u : 0u));
        static bool s_flush_err = false;
        if (oled_flush_idx < OLED_PAGES) {
            uint8_t pg = oled_flush_idx++;
            if (!s_prev_valid || memcmp(g_dev.oled.fb[pg], s_prev_fb[pg], OLED_WIDTH) != 0) {
                if (oled_flush_page(&g_dev.oled, &i2c, pg) == 0) {
                    memcpy(s_prev_fb[pg], g_dev.oled.fb[pg], OLED_WIDTH);
                    s_oled_err_streak = 0u;
                } else {
                    s_flush_err = true;
                }
            }
            if (oled_flush_idx == OLED_PAGES) {
                if (s_flush_err) {
                    s_flush_err = false;
                    s_prev_valid = false;
                    if (++s_oled_err_streak >= 6u) {
                        s_oled_err_streak = 0u;
                        ks01_bsp_wdog_kick();
                        lpi2c3_rt1052_init(250000u);
                        (void)oled_init(&g_dev.oled, &i2c);
                        (void)oled_set_brightness(&g_dev.oled, &i2c, g_dev.cfg.oled_brightness);
                        (void)oled_set_flip_180(&g_dev.oled, &i2c, g_dev.cfg.oled_flip_180 != 0u);
                        (void)oled_set_power(&g_dev.oled, &i2c, g_dev.cfg.oled_enabled != 0u);
                        ks01_bsp_wdog_kick();
                    }
                    g_dev.oled_dirty = true;
                } else {
                    s_prev_valid = true;
                }
            }
        } else if (!in_splash && g_dev.cfg.oled_enabled && !g_dev.oled_sleeping) {
            bool overlay_edge = (overlay_kind != s_last_overlay_kind);
            bool tick_anim = (overlay_kind == 0u) && anim_mode && ((now - last_oled_ms) >= 50u);
            bool tick_dirty = (g_dev.oled_dirty || overlay_edge) && ((now - last_oled_ms) >= 35u);
            if (tick_anim || tick_dirty) {
                g_dev.oled_dirty = false;
                s_last_overlay_kind = overlay_kind;
                last_oled_ms = now;
                if (overlay_kind == 3u) {
                    const char *lbl = "";
                    char val[20];
                    get_menu_item_text(&g_dev, g_dev.menu_idx, &lbl, val);
                    oled_render_menu(&g_dev.oled, g_dev.menu_idx, OLED_MENU_COUNT, lbl, val);
                } else if (overlay_kind == 1u) {
                    oled_render_vol_overlay(&g_dev.oled, g_dev.current_vol_pct, g_dev.target_atten == 0xFFu);
                } else if (overlay_kind == 2u) {
                    oled_render_toast(&g_dev.oled, g_dev.toast_title, g_dev.toast_detail);
                } else {
                    update_oled_visuals(&g_dev);
                    g_dev.vis.now_playing = g_dev.now_playing;
                    g_dev.vis.temp_c = g_dev.mcu_temp_c;
                    {
                        const ks01_preset_slot_t *sl = &g_dev.cfg.slots[g_dev.cfg.active_slot];
                        uint8_t spf = 0u;
                        if (g_dev.cfg.peq_enabled) spf |= 0x01u;
                        if (g_dev.cfg.stereo_width_pct != 100u) spf |= 0x02u;
                        if (sl->crossfeed > 0u || g_dev.cfg.xfeed_feed_pct > 0u ||
                            g_dev.cfg.phase_flags != 0u || g_dev.cfg.mono_maker_hz >= 40u ||
                            g_dev.cfg.delay_l_x10 > 0u || g_dev.cfg.delay_r_x10 > 0u) spf |= 0x04u;
                        if (g_dev.cfg.loudness_pct > 0u) spf |= 0x08u;
                        if (sl->soft_clip) spf |= 0x10u;
                        if (sl->auto_headroom) spf |= 0x20u;
                        if (g_dev.cfg.comp_enabled || g_dev.cfg.color_mode != 0u || g_dev.cfg.deess_enabled) spf |= 0x40u;
                        g_dev.vis.sp_flags = spf;
                        uint8_t dmask = 0u;
                        if (g_dev.cfg.comp_enabled) dmask |= 0x01u;
                        if (g_dev.cfg.color_mode != 0u) dmask |= 0x02u;
                        if (g_dev.cfg.deess_enabled) dmask |= 0x04u;
                        if (sl->soft_clip && (g_dev.peq.enabled || g_dev.cfg.loudness_pct > 0u)) dmask |= 0x08u;
                        g_dev.vis.sp_dyn_mask = dmask;
                        g_dev.vis.sp_vol_log = ((g_dev.cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u) ? 1u : 0u;
                        g_dev.vis.widget_count = g_dev.widget_count;
                        g_dev.vis.widgets = g_dev.widgets;
                        g_dev.vis.clock_synced = g_dev.clock_synced ? 1u : 0u;
                        if (g_dev.clock_synced) {
                            uint32_t elapsed = (now - g_dev.clock_sync_ms) / 1000u;
                            uint32_t sec = (g_dev.clock_base_sec + elapsed) % 86400u;
                            g_dev.vis.clock_h = (uint8_t)(sec / 3600u);
                            g_dev.vis.clock_m = (uint8_t)((sec % 3600u) / 60u);
                            g_dev.vis.clock_s = (uint8_t)(sec % 60u);
                        }
                    }
                    static uint8_t s_mq_div = 0u;
                    uint8_t mspd = g_dev.cfg.oled_marquee_speed;
                    if (mspd == 0u) {
                        g_dev.marquee_px = 0u;
                    } else if (mspd == 1u) {
                        if (++s_mq_div >= 4u) { s_mq_div = 0u; g_dev.marquee_px++; }
                    } else if (mspd == 2u) {
                        if (++s_mq_div >= 2u) { s_mq_div = 0u; g_dev.marquee_px++; }
                    } else if (mspd == 3u) {
                        g_dev.marquee_px++;
                    } else {
                        g_dev.marquee_px = (uint16_t)(g_dev.marquee_px + 2u);
                    }
                    g_dev.vis.marquee_px = g_dev.marquee_px;
                    static uint32_t s_oled_rate_hz = 48000u;
                    static uint32_t s_oled_last_rx = 0u;
                    static uint32_t s_oled_stream_ms = 0u;
                    if (g_dev.usb_rx_frames != s_oled_last_rx) {
                        s_oled_last_rx = g_dev.usb_rx_frames;
                        s_oled_stream_ms = now;
                    }
                    bool oled_streaming = (s_oled_last_rx != 0u) && ((now - s_oled_stream_ms) < 800u);
                    if (oled_streaming) g_dev.vis.sp_flags |= 0x80u;
                    if (oled_streaming || g_dev.is_dsd || g_dev.sample_rate_hz < 705600u) {
                        s_oled_rate_hz = g_dev.sample_rate_hz;
                    }
                    bool ss_active = (g_dev.custom_art_count > 0u) &&
                                     (g_dev.custom_art_ss_sec > 0u) &&
                                     ((now - g_dev.last_ui_activity_ms) >= (uint32_t)g_dev.custom_art_ss_sec * 1000u);
                    oled_display_mode_t eff_mode = ss_active
                        ? OLED_MODE_CUSTOM_ART
                        : (oled_display_mode_t)g_dev.cfg.oled_mode;
                    if (eff_mode == OLED_MODE_CUSTOM_ART && g_dev.custom_art_count > 0u) {
                        static uint8_t s_art_idx = 0u;
                        static uint32_t s_art_ms = 0u;
                        uint32_t period = 1000u / (uint32_t)(g_dev.custom_art_fps ? g_dev.custom_art_fps : 6u);
                        if ((now - s_art_ms) >= period) {
                            s_art_ms = now;
                            s_art_idx = (uint8_t)((s_art_idx + 1u) % g_dev.custom_art_count);
                        }
                        if (s_art_idx >= g_dev.custom_art_count) s_art_idx = 0u;
                        g_dev.vis.custom_art_frame = &g_custom_art_buf[(uint32_t)s_art_idx * OLED_ART_FRAME_BYTES];
                    } else {
                        g_dev.vis.custom_art_frame = NULL;
                    }
                    usb_ks01_task();
                    oled_render_mode(
                        &g_dev.oled,
                        eff_mode,
                        s_oled_rate_hz,
                        g_dev.is_dsd,
                        g_dev.current_vol_pct,
                        g_dev.cfg.slots[g_dev.cfg.active_slot].name,
                        g_dev.cfg.dac_filter,
                        &g_dev.vis
                    );
                    usb_ks01_task();
                }
                oled_flush_idx = 0u;
            }
        } else if (!in_splash && g_dev.oled_dirty && g_dev.cfg.oled_enabled && g_dev.oled_sleeping) {
            bool timed_out = (g_dev.cfg.oled_timeout_sec > 0u) &&
                             ((now - g_dev.last_ui_activity_ms) >= (uint32_t)g_dev.cfg.oled_timeout_sec * 1000u);
            if (timed_out) {
                /* Ignore background dirty ticks (clock/marquee/art) while idle timeout holds the OLED asleep */
                g_dev.oled_dirty = false;
            } else {
                g_dev.oled_sleeping = false;
                s_prev_valid = false;
                (void)oled_set_power(&g_dev.oled, &i2c, true);
            }
        }

        /* Advance 1 micro-slice (~2 us) of dual-band DTCM HID RTA FFT when host polls it */
        step_hid_rta(&g_dev, now);

        if ((now - last_poll_ms) >= 20u) {
            last_poll_ms = now;

            /* 1. OLED idle timeout */
            if (g_dev.cfg.oled_enabled && g_dev.cfg.oled_timeout_sec > 0u && !g_dev.oled_sleeping) {
                if ((now - g_dev.last_ui_activity_ms) >= (uint32_t)g_dev.cfg.oled_timeout_sec * 1000u) {
                    g_dev.oled_sleeping = true;
                    (void)oled_set_power(&g_dev.oled, &i2c, false);
                }
            }

            /* 2. Physical Vol+ / Vol- customizable 8-gesture engine */
            static bool    s_media_key_down = false;
            static uint8_t s_media_hold_ticks = 0u;
            if (s_media_key_down) {
                if (s_media_hold_ticks < 2u) {
                    s_media_hold_ticks++; /* Hold ~60 ms so Android/Poweramp never drops Next/Prev */
                } else if (usb_ks01_send_media_key(0x0000u)) {
                    s_media_key_down = false;
                    s_media_hold_ticks = 0u;
                }
            }
            uint8_t btns = ks01_bsp_read_buttons();
            const ks01_button_map_t *bm = &g_dev.cfg.buttons;

            /* Dedicated 2-button OLED menu navigation while menu is open */
            static bool s_menu_was_open = false;
            static bool s_menu_wait_rel = false;
            if (g_dev.menu_open && !s_menu_was_open) {
                s_menu_wait_rel = (btns != 0u);
            }
            s_menu_was_open = g_dev.menu_open;
            if (g_dev.menu_open) {
                if ((now - g_dev.menu_last_ms) >= 8000u) {
                    g_dev.menu_open = false;
                    g_dev.oled_dirty = true;
                } else if (s_menu_wait_rel) {
                    if (btns == 0u) s_menu_wait_rel = false;
                } else if (btns != 0u) {
                    g_dev.last_ui_activity_ms = now;
                    g_dev.menu_last_ms = now;
                    if (btns == 0x3u) {
                        apply_menu_select(&g_dev, now);
                    } else if (btns == 0x1u) {
                        g_dev.menu_idx = (uint8_t)((g_dev.menu_idx + 1u) % OLED_MENU_COUNT);
                        g_dev.oled_dirty = true;
                    } else if (btns == 0x2u) {
                        g_dev.menu_idx = (uint8_t)((g_dev.menu_idx + OLED_MENU_COUNT - 1u) % OLED_MENU_COUNT);
                        g_dev.oled_dirty = true;
                    }
                    s_menu_wait_rel = true;
                    btn_state = BTN_ST_WAIT_ALL_UP;
                }
                if (g_dev.menu_open) btns = 0u;
            }

            switch (btn_state) {
            case BTN_ST_IDLE:
                if (btns == 0x3u) {
                    btn_state = BTN_ST_COMBO;
                    btn_ts_ms = now;
                    btn_long_fired = false;
                } else if (btns == 0x1u || btns == 0x2u) {
                    btn_state = BTN_ST_DOWN;
                    btn_active = (btns == 0x1u) ? 0u : 1u;
                    btn_ts_ms = now;
                    btn_rep_ms = now;
                    btn_long_fired = false;
                }
                break;

            case BTN_ST_DOWN: {
                uint8_t s_act = (btn_active == 0u) ? bm->vol_up_single : bm->vol_dn_single;
                uint8_t d_act = (btn_active == 0u) ? bm->vol_up_double : bm->vol_dn_double;
                uint8_t l_act = (btn_active == 0u) ? bm->vol_up_long   : bm->vol_dn_long;
                uint8_t mask = (uint8_t)(1u << btn_active);

                if (btns == 0x3u && !btn_long_fired) {
                    btn_state = BTN_ST_COMBO;
                    btn_ts_ms = now;
                    btn_long_fired = false;
                } else if ((btns & mask) == 0u) {
                    if (btn_long_fired) {
                        btn_state = (btns == 0u) ? BTN_ST_IDLE : BTN_ST_WAIT_ALL_UP;
                    } else if (d_act == BTN_ACT_NONE) {
                        execute_btn_action(&g_dev, &i2c, s_act, now, &s_media_key_down);
                        btn_state = (btns == 0u) ? BTN_ST_IDLE : BTN_ST_WAIT_ALL_UP;
                    } else {
                        btn_state = BTN_ST_WAIT_DBL;
                        btn_ts_ms = now;
                    }
                } else if (l_act == BTN_ACT_VOL_UP || l_act == BTN_ACT_VOL_DOWN) {
                    if (!btn_long_fired && (now - btn_ts_ms) >= 340u) {
                        btn_long_fired = true;
                        btn_rep_ms = now;
                        execute_btn_action(&g_dev, &i2c, l_act, now, &s_media_key_down);
                    } else if (btn_long_fired && (now - btn_rep_ms) >= 70u) {
                        btn_rep_ms = now;
                        execute_btn_action(&g_dev, &i2c, l_act, now, &s_media_key_down);
                    }
                } else if (l_act != BTN_ACT_NONE && !btn_long_fired && (now - btn_ts_ms) >= 480u) {
                    btn_long_fired = true;
                    execute_btn_action(&g_dev, &i2c, l_act, now, &s_media_key_down);
                }
                break;
            }

            case BTN_ST_WAIT_DBL: {
                uint8_t s_act = (btn_active == 0u) ? bm->vol_up_single : bm->vol_dn_single;
                uint8_t d_act = (btn_active == 0u) ? bm->vol_up_double : bm->vol_dn_double;
                uint8_t mask = (uint8_t)(1u << btn_active);

                if (btns == 0x3u) {
                    btn_state = BTN_ST_COMBO;
                    btn_ts_ms = now;
                    btn_long_fired = false;
                } else if ((btns & mask) != 0u) {
                    execute_btn_action(&g_dev, &i2c, d_act, now, &s_media_key_down);
                    btn_state = BTN_ST_WAIT_ALL_UP;
                } else if (btns != 0u) {
                    execute_btn_action(&g_dev, &i2c, s_act, now, &s_media_key_down);
                    btn_state = BTN_ST_DOWN;
                    btn_active = (btns == 0x1u) ? 0u : 1u;
                    btn_ts_ms = now;
                    btn_rep_ms = now;
                    btn_long_fired = false;
                } else if ((now - btn_ts_ms) >= 250u) {
                    execute_btn_action(&g_dev, &i2c, s_act, now, &s_media_key_down);
                    btn_state = BTN_ST_IDLE;
                }
                break;
            }

            case BTN_ST_COMBO:
                if (btns != 0x3u) {
                    if (!btn_long_fired) {
                        execute_btn_action(&g_dev, &i2c, bm->both_short, now, &s_media_key_down);
                    }
                    btn_state = (btns == 0u) ? BTN_ST_IDLE : BTN_ST_WAIT_ALL_UP;
                } else if (!btn_long_fired && (now - btn_ts_ms) >= 650u) {
                    btn_long_fired = true;
                    execute_btn_action(&g_dev, &i2c, bm->both_long, now, &s_media_key_down);
                }
                break;

            case BTN_ST_WAIT_ALL_UP:
                if (btns == 0u) btn_state = BTN_ST_IDLE;
                break;
            }
        }

        if (g_dev.save_flash_requested) {
            g_dev.save_flash_requested = false;
            ks01_bsp_wdog_kick();
            save_config_to_nor(&g_dev.cfg);
            ks01_bsp_wdog_kick();
            g_dev.oled_dirty = true;
        }

        if (g_dev.save_art_requested) {
            g_dev.save_art_requested = false;
            ks01_bsp_wdog_kick();
            save_custom_art_to_nor(&g_dev);
            ks01_bsp_wdog_kick();
            g_dev.oled_dirty = true;
        }

        if (g_dev.save_widgets_requested) {
            g_dev.save_widgets_requested = false;
            ks01_bsp_wdog_kick();
            save_widgets_to_nor(&g_dev);
            ks01_bsp_wdog_kick();
            g_dev.oled_dirty = true;
        }

        if (g_dev.reboot_requested) {
            /* Let the HID 0x7F OK reply finish transmitting before resetting USB. */
            uint32_t t0 = ks01_millis();
            while ((ks01_millis() - t0) < 20u) {
                usb_ks01_task();
            }
            lpi2c3_set_yield_cb(0);
            ks01_bsp_set_amp_mute(true);
            audio_dma_stop(&g_audio_dma);
            flexio2_audio_stop_clean(&g_audio);
            ks01_bsp_set_dac_reset(false);
            oled_clear(&g_dev.oled);
            oled_draw_text(&g_dev.oled, 0u, 10u, "REBOOTING TO");
            oled_draw_text(&g_dev.oled, 2u, 10u, "BOOTLOADER MODE");
            (void)oled_set_power(&g_dev.oled, &i2c, true);
            (void)oled_flush_burst(&g_dev.oled, &i2c);
            /* Re-arm SNVS LPGPR right before SYSRESETREQ so warm boot enters SDP
             * recovery cleanly with peripherals (including WDOG1) reset. */
            ks01_safety_request_bootloader_reboot();
            __asm volatile("cpsid i");
            __asm volatile("dsb" ::: "memory");
            (*(volatile uint32_t *)0xE000ED0Cu) = 0x05FA0004u; /* SCB_AIRCR SYSRESETREQ */
            for (;;) {
                __asm volatile("nop");
            }
        }
        {
            uint16_t other_us = ks01_cycles_to_us_sat(ks01_bsp_dwt_cycles() - t_other0);
            if (other_us > g_dev.max_main_other_us) g_dev.max_main_other_us = other_us;
        }
    }
}
