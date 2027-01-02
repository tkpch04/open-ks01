// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "usb_ks01.h"
#include "safety_boot.h"
#include "sdp_recovery.h"
#include "usb_descriptors.h"
#include <string.h>

uint8_t ks01_alt_frame_bytes(uint8_t alt) {
    switch (alt) {
    case KS01_UAC2_ALT_PCM32: return 8u;
    case KS01_UAC2_ALT_PCM24: return 6u;
    case KS01_UAC2_ALT_PCM16: return 4u;
    case KS01_UAC2_ALT_DSD:   return 8u;
    default:                  return 0u;
    }
}

size_t ks01_unpack_audio_to_i32(uint8_t alt, const uint8_t *raw, size_t nbytes, int32_t *out_i32, size_t max_frames) {
    uint8_t fb = ks01_alt_frame_bytes(alt);
    if (!raw || !out_i32 || fb == 0u || max_frames == 0u) return 0u;
    size_t frames = nbytes / fb;
    if (frames > max_frames) frames = max_frames;

    if (alt == KS01_UAC2_ALT_PCM32 || alt == KS01_UAC2_ALT_DSD) {
        if ((const uint8_t *)out_i32 != raw) {
            memcpy(out_i32, raw, frames * 8u);
        }
        return frames;
    }
    if (alt == KS01_UAC2_ALT_PCM24) {
        for (size_t i = 0; i < frames * 2u; ++i) {
            const uint8_t *p = raw + i * 3u;
            uint32_t u = ((uint32_t)p[0] << 8) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 24);
            out_i32[i] = (int32_t)u;
        }
        return frames;
    }
    if (alt == KS01_UAC2_ALT_PCM16) {
        for (size_t i = 0; i < frames * 2u; ++i) {
            const uint8_t *p = raw + i * 2u;
            uint32_t u = ((uint32_t)p[0] << 16) | ((uint32_t)p[1] << 24);
            out_i32[i] = (int32_t)u;
        }
        return frames;
    }
    return 0u;
}

#ifndef OPENKS01_HOST_TEST

#include "fsl_device_registers.h"
#include "tusb.h"

#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))

#define OCRAM_BSS __attribute__((section(".ocram_bss")))
OCRAM_BSS static ks01_device_state_t   *g_dev = NULL;
OCRAM_BSS static flexio2_audio_state_t *g_audio = NULL;
OCRAM_BSS static audio_dma_engine_t    *g_dma = NULL;
OCRAM_BSS static bool                   g_in_recovery = false;
OCRAM_BSS static sdp_state_t            g_sdp;
OCRAM_BSS static sdp_reply_t            g_sdp_pending_rep;
static uint32_t                         g_current_fs = 48000u;
static int32_t                          g_buf_ema_q4 = 0;
static uint8_t                          g_active_alt = KS01_UAC2_ALT_PCM32;
static bool                             g_hw_is_dsd = false;
static uint8_t                          g_dop_streak = 0u;
static uint8_t                          g_dop_prev = 0u;
static uint32_t                         g_last_audio_read_cyc = 0u;
static bool                             g_last_audio_read_valid = false;
static int16_t                g_uac_vol[3] = { -6400, -6400, -6400 };
static int8_t                 g_uac_mute[3] = { 0, 0, 0 };
static uint8_t                g_last_unmuted_atten = 50u;

/* Audio scratch buffers in 600 MHz 0-wait-state uncached DTCM (unused in Bootloader Mode) */
__attribute__((section(".dtcm_bss"), aligned(32))) static int32_t g_pcm_i32[192 * 2];
__attribute__((section(".dtcm_bss"), aligned(32))) static uint8_t g_pcm_raw[192 * 8];
__attribute__((section(".dtcm_bss"), aligned(32))) static float   g_pcm_f32[192 * 2];

static void rt1052_usb1_phy_clock_init(void) {
    /*
     * Exact MIMXRT1052 USB1 + USBPHY1 + PMU_REG_3P0 sequence verified from
     * KS01 V25 CORE.BIN (0x03eb0..0x03f7e).
     */
    REG32(CCM_BASE + 0x080u) |= 3u;                  /* CCM_CCGR6: ungate USBOH3 */
    REG32(USB1_BASE + 0x140u) |= 2u;                 /* USB1 USBCMD soft reset */
    for (volatile uint32_t d = 0; d < 200000u; ++d) { __asm volatile("nop"); }

    /* Enable 3.0V USB analog LDO (PMU_REG_3P0 at 0x400D8120) */
    REG32(PMU_REG_3P0_ADDR) = (REG32(PMU_REG_3P0_ADDR) | 0x1701u) & ~0x800u;

    /* Enable USB1 480 MHz PLL (CCM_ANALOG_PLL_USB1 at 0x400D8010), exact V25 0x04e68 */
    uint32_t pll = REG32(CCM_ANALOG_BASE + 0x010u);
    pll = (pll & ~0x1C000u) | (1u << 16);            /* BYPASS=1, BYPASS_CLK_SRC=0 (24 MHz OSC) */
    REG32(CCM_ANALOG_BASE + 0x010u) = pll;
    REG32(CCM_ANALOG_BASE + 0x010u) |= 0x3040u;      /* ENABLE | POWER | EN_USB_CLKS */
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if (REG32(CCM_ANALOG_BASE + 0x010u) & (1u << 31)) break;
    }
    REG32(CCM_ANALOG_BASE + 0x010u) &= ~(1u << 16);  /* Clear BYPASS -> 480 MHz active! */

    /* Clear SFTRST + CLKGATE, power up USBPHY1 (0x400D9000), enable UTMI level 2/3 */
    REG32(USBPHY1_BASE + 0x030u) &= ~(1u << 31);
    REG32(USBPHY1_BASE + 0x030u) &= ~(1u << 30);
    REG32(USBPHY1_BASE + 0x000u) = 0u;
    REG32(USBPHY1_BASE + 0x030u) |= 0x0018C000u;

    /* Disable USB_OTG1 Over-Current detect (USBNC1->USB_OTG1_CTRL bit 7) because GPIO_AD_B0_03 is a physical button! */
    REG32(0x402E0800u) |= (1u << 7);
}

void USB_OTG1_IRQHandler(void) {
    dcd_int_handler(0);
}

void usb_ks01_init(
    ks01_device_state_t *dev,
    flexio2_audio_state_t *audio,
    audio_dma_engine_t *dma,
    bool recovery_mode
) {
    g_dev = dev;
    g_audio = audio;
    g_dma = dma;
    g_in_recovery = recovery_mode;
    sdp_init(&g_sdp);
    memset(&g_sdp_pending_rep, 0, sizeof(g_sdp_pending_rep));
    if (tud_inited()) {
        tud_disconnect();
        for (volatile uint32_t d = 0; d < 8000000u; ++d) { __asm volatile("nop"); }
        tud_deinit(0);
    }
    usb_desc_set_recovery_mode(recovery_mode);
    rt1052_usb1_phy_clock_init();
    tusb_init();
}

bool usb_ks01_send_media_key(uint16_t usage) {
    if (g_in_recovery || !tud_mounted()) return false;
    if (!tud_hid_n_ready(1)) return false;
    uint8_t bits = 0u;
    switch (usage) {
    case 0x00E9u: bits = (1u << 0); break; /* Vol+ */
    case 0x00EAu: bits = (1u << 1); break; /* Vol- */
    case 0x00E2u: bits = (1u << 2); break; /* Mute */
    case 0x00CDu: bits = (1u << 3); break; /* Play/Pause */
    case 0x00B5u: bits = (1u << 4); break; /* Next Track */
    case 0x00B6u: bits = (1u << 5); break; /* Prev Track */
    default:      bits = 0u;        break; /* Release */
    }
    return tud_hid_n_report(1, 1u, &bits, sizeof(bits));
}

void usb_ks01_task(void) {
    uint32_t t_tud0 = ks01_bsp_dwt_cycles();
    tud_task();
    if (g_dev) {
        uint16_t tud_us = ks01_cycles_to_us_sat(ks01_bsp_dwt_cycles() - t_tud0);
        if (tud_us > g_dev->max_tud_task_us) g_dev->max_tud_task_us = tud_us;
    }
    if (g_in_recovery) {
        bool tx_idle = !g_sdp_pending_rep.send_rep4 && !g_sdp_pending_rep.stream_nor_rep4 && tud_hid_n_ready(0);
        if (g_sdp.jump_pending && tx_idle) {
            for (volatile uint32_t d = 0; d < 800000u; ++d) { __asm volatile("nop"); }
            tud_disconnect();
            for (volatile uint32_t d = 0; d < 6000000u; ++d) { __asm volatile("nop"); }
            tud_deinit(0);
            sdp_execute_pending_jump(&g_sdp);
        }
        if (g_sdp.reset_pending && tx_idle) {
            sdp_execute_pending_reset(&g_sdp);
        }
        return;
    }
    if (!g_dev) return;

    for (int burst = 0; burst < 4; ++burst) {
    uint8_t fb = ks01_alt_frame_bytes(g_active_alt);
    if (fb == 0u) break;
    uint16_t avail = tud_audio_available();
    if (avail < fb) break;
    {
        uint16_t max_bytes = (uint16_t)(192u * fb);
        uint16_t to_read = (avail > max_bytes) ? max_bytes : avail;
        to_read = (uint16_t)(to_read - (to_read % fb));
        size_t frames = 0u;
        if (g_active_alt == KS01_UAC2_ALT_PCM32 || g_active_alt == KS01_UAC2_ALT_DSD) {
            uint16_t nbytes = tud_audio_read(g_pcm_i32, to_read);
            frames = (size_t)nbytes / fb;
        } else {
            uint16_t nbytes = tud_audio_read(g_pcm_raw, to_read);
            frames = ks01_unpack_audio_to_i32(g_active_alt, g_pcm_raw, nbytes, g_pcm_i32, 192u);
        }
        if (frames > 0u) {
            uint32_t now_cyc = ks01_bsp_dwt_cycles();
            if (g_last_audio_read_valid) {
                uint16_t gap_us = ks01_cycles_to_us_sat(now_cyc - g_last_audio_read_cyc);
                if (gap_us < 25000u && gap_us > g_dev->max_audio_gap_us) {
                    g_dev->max_audio_gap_us = gap_us;
                }
            }
            g_last_audio_read_cyc = now_cyc;
            g_last_audio_read_valid = true;
        }
        g_dev->usb_rx_frames += (uint32_t)frames;

        /* Native DSD (Alt 4) or bit-perfect DoP64/128/256 auto-detection (top byte alternates 0x05 / 0xFA at >= 176.4 kHz) */
        bool dsd_active = false;
        if (g_active_alt == KS01_UAC2_ALT_DSD) {
            g_dop_streak = 0u;
            g_dop_prev = 0u;
            dsd_active = true;
        } else {
            if (g_active_alt != KS01_UAC2_ALT_PCM16 && g_current_fs >= 176400u && frames > 0u) {
                bool all_dop = true;
                for (size_t n = 0; n < frames; ++n) {
                    uint8_t ml = (uint8_t)((uint32_t)g_pcm_i32[n * 2u] >> 24);
                    uint8_t mr = (uint8_t)((uint32_t)g_pcm_i32[n * 2u + 1u] >> 24);
                    if (ml != mr || (ml != 0x05u && ml != 0xFAu) || (g_dop_prev != 0u && ml == g_dop_prev)) {
                        all_dop = false;
                        break;
                    }
                    g_dop_prev = ml;
                }
                if (all_dop) {
                    if (g_dop_streak < 32u) g_dop_streak++;
                } else {
                    g_dop_streak = 0u;
                    g_dop_prev = 0u;
                }
            } else {
                g_dop_streak = 0u;
                g_dop_prev = 0u;
            }
            dsd_active = (g_dop_streak >= 8u);
        }
        bool dop_active = dsd_active;
        if (dop_active != g_dev->is_dsd) {
            g_dev->is_dsd = dop_active;
            peq_set_dsd_bypass(&g_dev->peq, dop_active);
            g_dev->oled_dirty = true;
        }

        if (!dop_active && frames > 0u) {
            uint32_t t0_cyc = ks01_bsp_dwt_cycles();
            const float inv = 1.0f / 2147483648.0f;
            const bool true_bypass = (
                !g_dev->peq.enabled &&
                !g_dev->peq.comp_enabled &&
                g_dev->peq.color_mode == 0u &&
                !g_dev->peq.deess_enabled &&
                g_dev->peq.xfeed_feed_pct == 0u &&
                g_dev->peq.phase_flags == 0u &&
                g_dev->peq.mono_maker_hz == 0u &&
                g_dev->peq.delay_samp_l == 0u &&
                g_dev->peq.delay_samp_r == 0u &&
                g_dev->peq.swap_phase == 0u &&
                !g_dev->peq.loud_bq[0].active &&
                !g_dev->peq.loud_bq[1].active &&
                g_dev->peq.width_smooth_rem == 0u &&
                g_dev->peq.stereo_width_pct == 100u
            );
            uint32_t peak = g_dev->usb_audio_peak;
            float pk_l = g_dev->live_peak_l;
            float pk_r = g_dev->live_peak_r;
            float hpk_l = g_dev->hid_peak_l;
            float hpk_r = g_dev->hid_peak_r;
            float c_lr = g_dev->corr_sum_lr;
            float c_ll = g_dev->corr_sum_ll;
            float c_rr = g_dev->corr_sum_rr;
            for (size_t n = 0; n < frames; ++n) {
                int32_t sl = g_pcm_i32[n * 2u];
                int32_t sr = g_pcm_i32[n * 2u + 1u];
                uint32_t ml = (sl < 0) ? (uint32_t)(-(int64_t)sl) : (uint32_t)sl;
                uint32_t mr = (sr < 0) ? (uint32_t)(-(int64_t)sr) : (uint32_t)sr;
                if (ml > peak) peak = ml;
                if (mr > peak) peak = mr;
                float fl = (float)sl * inv;
                float fr = (float)sr * inv;
                float afl = (fl < 0.0f) ? -fl : fl;
                float afr = (fr < 0.0f) ? -fr : fr;
                if (afl > pk_l) pk_l = afl;
                if (afr > pk_r) pk_r = afr;
                if (afl > hpk_l) hpk_l = afl;
                if (afr > hpk_r) hpk_r = afr;
                c_lr += fl * fr;
                c_ll += fl * fl;
                c_rr += fr * fr;
                g_pcm_f32[n * 2u]      = fl;
                g_pcm_f32[n * 2u + 1u] = fr;
            }
            g_dev->usb_audio_peak = peak;
            g_dev->live_peak_l = pk_l;
            g_dev->live_peak_r = pk_r;
            g_dev->hid_peak_l = hpk_l;
            g_dev->hid_peak_r = hpk_r;
            g_dev->corr_sum_lr = c_lr;
            g_dev->corr_sum_ll = c_ll;
            g_dev->corr_sum_rr = c_rr;

            /* Capture pre-DSP 512 (~44.1/48 kHz) + 16x decimated (~2.75/3 kHz) bass ring for HID 48-band RTA */
            if (g_dev->rta_buf && g_dev->hid_spec_active_until_ms != 0u) {
                uint8_t rdec = (uint8_t)(g_current_fs / 44100u);
                if (rdec < 1u) rdec = 1u;
                float rinv = 1.0f / (float)rdec;
                for (size_t n = 0; n < frames; ++n) {
                    g_dev->rta_accum += 0.5f * (g_pcm_f32[n * 2u] + g_pcm_f32[n * 2u + 1u]);
                    if (++g_dev->rta_decim_cnt >= rdec) {
                        g_dev->rta_decim_cnt = 0u;
                        float s_hi = g_dev->rta_accum * rinv;
                        g_dev->rta_accum = 0.0f;
                        if (g_dev->rta_lo_ring) {
                            g_dev->rta_lo_accum += s_hi;
                            if (++g_dev->rta_lo_cnt >= 16u) {
                                g_dev->rta_lo_cnt = 0u;
                                g_dev->rta_lo_ring[g_dev->rta_lo_wr++] = g_dev->rta_lo_accum * (1.0f / 16.0f);
                                g_dev->rta_lo_accum = 0.0f;
                            }
                        }
                        if (g_dev->rta_ready == 0u) {
                            g_dev->rta_buf[g_dev->rta_idx++] = s_hi;
                            if (g_dev->rta_idx >= KS01_RTA_FFT_N) {
                                g_dev->rta_idx = 0u;
                                g_dev->rta_decim = rdec;
                                g_dev->rta_ready = 1u;
                            }
                        }
                    }
                }
            }

            if (!true_bypass) {
                peq_process_stereo_f32(&g_dev->peq, g_pcm_f32, frames);
            }

            /* Accumulate 64 boxcar-averaged (~24 kHz) mono samples across USB microframes for OLED 16-band DFT */
            if (!g_dev->spec_ready) {
                uint8_t decim = (uint8_t)(g_current_fs / 24000u);
                if (decim < 1u) decim = 1u;
                float inv_decim = 1.0f / (float)decim;
                for (size_t n = 0; n < frames && !g_dev->spec_ready; ++n) {
                    g_dev->spec_accum += 0.5f * (g_pcm_f32[n * 2u] + g_pcm_f32[n * 2u + 1u]);
                    if (++g_dev->spec_decim_cnt >= decim) {
                        g_dev->spec_decim_cnt = 0u;
                        g_dev->spec_buf[g_dev->spec_idx++] = g_dev->spec_accum * inv_decim;
                        g_dev->spec_accum = 0.0f;
                        if (g_dev->spec_idx >= 64u) {
                            g_dev->spec_idx = 0u;
                            g_dev->spec_ready = 1u;
                        }
                    }
                }
            }

            /* True bit-perfect bypass leaves g_pcm_i32 completely untouched! */
            if (!true_bypass) {
                for (size_t i = 0; i < frames * 2u; ++i) {
                    g_pcm_i32[i] = (int32_t)(g_pcm_f32[i] * 2147483520.0f);
                }
            }

            /* Measure DSP audio-block execution time as permille (0.1%) of buffer duration */
            uint32_t elapsed_cyc = ks01_bsp_dwt_cycles() - t0_cyc;
            uint16_t pm = ks01_dsp_cycles_to_permille(elapsed_cyc, (uint32_t)frames, g_current_fs);
            if (!g_dev->dsp_load_valid) {
                g_dev->dsp_load_avg_q4 = (uint32_t)pm << 4;
                g_dev->dsp_load_valid = true;
            } else {
                int32_t cur_pm = (int32_t)(g_dev->dsp_load_avg_q4 >> 4);
                int32_t next_q4 = (int32_t)g_dev->dsp_load_avg_q4 + ((int32_t)pm - cur_pm);
                g_dev->dsp_load_avg_q4 = (next_q4 > 0) ? (uint32_t)next_q4 : 0u;
            }
            if (pm > g_dev->dsp_load_peak_pm) {
                g_dev->dsp_load_peak_pm = pm;
                g_dev->dsp_load_peak_frames = (frames > 65535u) ? 65535u : (uint16_t)frames;
            }
        }
        if (g_dma) {
            (void)audio_dma_push_stereo_i32(g_dma, g_pcm_i32, frames);
            /* Smooth EMA-filtered UAC2 HS async feedback (strictly within USB +-976 PPM spec -> 0 Android/Win drops!) */
            uint32_t nom = (uint32_t)(((uint64_t)g_current_fs << 16) / 8000u);
            int32_t target = (g_current_fs > 192000u) ? 2048 : ((g_current_fs > 96000u) ? 1536 : 1024);
            int32_t buf = (int32_t)audio_dma_buffered_frames(g_dma);
            if (g_buf_ema_q4 == 0) g_buf_ema_q4 = buf << 4;
            g_buf_ema_q4 += (buf - (g_buf_ema_q4 >> 4));
            int32_t err = target - (g_buf_ema_q4 >> 4);
            int32_t adj = 0;
            if (err > 32)       err -= 32;
            else if (err < -32) err += 32;
            else                err = 0;
            int32_t max_adj = (int32_t)(nom >> 10); /* <= +-976 PPM (strictly inside UAC2 +-1000 PPM limit) */
            if (max_adj < 64) max_adj = 64;
            adj = (err * (int32_t)(nom >> 12)) >> 5;
            if (adj >  max_adj) adj =  max_adj;
            if (adj < -max_adj) adj = -max_adj;
            (void)tud_audio_fb_set((uint32_t)((int32_t)nom + adj));
        }
    }
    }
}

/* Official USBADC_UpdateTool.exe VDFU switch request (CORE.BIN 0x109de: wValue_lo=0xD9, wLength=0x0234) */
bool tud_vendor_control_xfer_cb(uint8_t rhport, uint8_t stage, tusb_control_request_t const *request) {
    (void)rhport;
    if (stage == CONTROL_STAGE_SETUP && g_dev &&
        (request->wValue & 0xFFu) == 0xD9u && request->wLength == 0x0234u) {
        ks01_safety_request_bootloader_reboot();
        g_dev->reboot_requested = true;
        return tud_control_status(rhport, request);
    }
    return false;
}

uint16_t tud_hid_get_report_cb(
    uint8_t instance, uint8_t report_id, hid_report_type_t report_type,
    uint8_t *buffer, uint16_t reqlen
) {
    (void)instance; (void)report_id; (void)report_type; (void)buffer; (void)reqlen;
    return 0;
}

void tud_hid_report_complete_cb(uint8_t instance, uint8_t const *report, uint16_t len) {
    (void)report; (void)len;
    if (instance != 0 || !g_in_recovery) return;

    if (g_sdp_pending_rep.stream_nor_rep4) {
        uint8_t chunk[64];
        if (sdp_next_nor_chunk(&g_sdp, chunk)) {
            tud_hid_n_report(0, 4u, chunk, 64u);
        } else {
            g_sdp_pending_rep.stream_nor_rep4 = false;
        }
        return;
    }

    if (g_sdp_pending_rep.send_rep4) {
        /* Send queued Report ID 4 (64-byte status) immediately after Report ID 3 completes */
        g_sdp_pending_rep.send_rep4 = false;
        uint8_t padded[64] = {0};
        uint16_t n = (g_sdp_pending_rep.rep4_len > 64u) ? 64u : g_sdp_pending_rep.rep4_len;
        memcpy(padded, g_sdp_pending_rep.rep4, n);
        tud_hid_n_report(0, 4u, padded, 64u);
    }
}

void tud_hid_set_report_cb(
    uint8_t instance, uint8_t report_id, hid_report_type_t report_type,
    uint8_t const *buffer, uint16_t bufsize
) {
    (void)report_type;
    if (instance != 0 || bufsize < 1) return;

    if (g_in_recovery) {
        if (report_id == 0u && bufsize > 1u) {
            report_id = buffer[0];
            buffer++;
            bufsize--;
        }
        /*
         * Official USBADC_UpdateTool.exe sends Report ID 1 (16B cmd padded to 1024B)
         * and Report ID 2 (1024B data), then reads Report ID 3 (4B HAB) followed by
         * Report ID 4 (64B status).
         */
        sdp_reply_t rep;
        (void)sdp_handle_hid_report(&g_sdp, report_id, buffer, bufsize, &rep);
        if (rep.send_rep3 && tud_hid_n_ready(0)) {
            g_sdp_pending_rep = rep;
            g_sdp_pending_rep.send_rep3 = false;
            /* Always send 64-byte padded Report ID 3 so Windows ReadFile(0x41) gets exact match */
            tud_hid_n_report(0, 3u, rep.rep3, 4u);
        } else if (rep.send_rep4 && tud_hid_n_ready(0)) {
            uint8_t padded[64] = {0};
            uint16_t n = (rep.rep4_len > 64u) ? 64u : rep.rep4_len;
            memcpy(padded, rep.rep4, n);
            tud_hid_n_report(0, 4u, padded, 64u);
        }
        return;
    }

    if (!g_dev) return;
    uint32_t t_hid0 = ks01_bsp_dwt_cycles();
    if (report_id == 0u && bufsize > 1u && buffer[0] == 1u) {
        report_id = 1u;
        buffer++;
        bufsize--;
    }
    uint8_t req[KS01_HID_PAYLOAD_LEN] = {0};
    uint8_t resp[KS01_HID_PAYLOAD_LEN] = {0};
    uint16_t copy_len = (bufsize > KS01_HID_PAYLOAD_LEN) ? KS01_HID_PAYLOAD_LEN : bufsize;
    memcpy(req, buffer, copy_len);

    (void)ks01_hid_handle_packet(g_dev, req, resp);
    if (tud_hid_n_ready(0)) {
        tud_hid_n_report(0, report_id ? report_id : 1u, resp, KS01_HID_PAYLOAD_LEN);
    }
    uint16_t hid_us = ks01_cycles_to_us_sat(ks01_bsp_dwt_cycles() - t_hid0);
    if (hid_us > g_dev->max_hid_cb_us) g_dev->max_hid_cb_us = hid_us;
}

/* ---- UAC2 Control Callbacks (Full KS01 spec: PCM 16/24/32-bit 44.1k..768k + DoP + Native DSD) ---- */
static const uint32_t k_rates[10] = {
    44100u, 48000u, 88200u, 96000u, 176400u, 192000u, 352800u, 384000u, 705600u, 768000u
};

static bool is_supported_rate(uint32_t fs) {
    for (size_t i = 0; i < sizeof(k_rates) / sizeof(k_rates[0]); ++i) {
        if (k_rates[i] == fs) return true;
    }
    return false;
}

bool tud_audio_get_req_entity_cb(uint8_t rhport, tusb_control_request_t const *p_request) {
    audio_control_request_t const *req = (audio_control_request_t const *)p_request;
    if (req->bEntityID == UAC2_ENTITY_CLOCK) {
        if (req->bControlSelector == AUDIO_CS_CTRL_SAM_FREQ && req->bRequest == AUDIO_CS_REQ_CUR) {
            audio_control_cur_4_t cur = { .bCur = (int32_t)g_current_fs };
            return tud_audio_buffer_and_schedule_control_xfer(rhport, p_request, &cur, sizeof(cur));
        }
        if (req->bControlSelector == AUDIO_CS_CTRL_SAM_FREQ && req->bRequest == AUDIO_CS_REQ_RANGE) {
            audio_control_range_4_n_t(10) rng;
            rng.wNumSubRanges = 10;
            for (int i = 0; i < 10; ++i) {
                rng.subrange[i].bMin = (int32_t)k_rates[i];
                rng.subrange[i].bMax = (int32_t)k_rates[i];
                rng.subrange[i].bRes = 0;
            }
            return tud_audio_buffer_and_schedule_control_xfer(rhport, p_request, &rng, sizeof(rng));
        }
        if (req->bControlSelector == AUDIO_CS_CTRL_CLK_VALID) {
            audio_control_cur_1_t valid = { .bCur = 1 };
            return tud_audio_buffer_and_schedule_control_xfer(rhport, p_request, &valid, sizeof(valid));
        }
    }
    if (req->bEntityID == UAC2_ENTITY_FEATURE_UNIT) {
        if (req->bControlSelector == AUDIO_FU_CTRL_MUTE && req->bChannelNumber < 3) {
            audio_control_cur_1_t m = { .bCur = g_uac_mute[req->bChannelNumber] };
            return tud_audio_buffer_and_schedule_control_xfer(rhport, p_request, &m, sizeof(m));
        }
        if (req->bControlSelector == AUDIO_FU_CTRL_VOLUME && req->bRequest == AUDIO_CS_REQ_CUR && req->bChannelNumber < 3) {
            audio_control_cur_2_t v = { .bCur = g_uac_vol[req->bChannelNumber] };
            return tud_audio_buffer_and_schedule_control_xfer(rhport, p_request, &v, sizeof(v));
        }
        if (req->bControlSelector == AUDIO_FU_CTRL_VOLUME && req->bRequest == AUDIO_CS_REQ_RANGE) {
            audio_control_range_2_n_t(1) r = {
                .wNumSubRanges = 1,
                .subrange = {{ .bMin = -12800, .bMax = 0, .bRes = 128 }}
            };
            return tud_audio_buffer_and_schedule_control_xfer(rhport, p_request, &r, sizeof(r));
        }
    }
    return false;
}

void usb_ks01_force_sample_rate(uint32_t new_fs) {
    if (!is_supported_rate(new_fs) || new_fs == g_current_fs) return;
    g_current_fs = new_fs;
    g_buf_ema_q4 = 0;
    bool native_dsd = (g_active_alt == KS01_UAC2_ALT_DSD);
    g_dop_streak = 0u;
    g_dop_prev = 0u;
    if (g_dma) audio_dma_stop(g_dma);
    if (g_audio) flexio2_audio_stop_clean(g_audio);
    while (tud_audio_available() >= 4u) {
        (void)tud_audio_read(g_pcm_raw, sizeof(g_pcm_raw));
    }
    if (g_dev) {
        g_dev->sample_rate_hz = new_fs;
        g_dev->is_dsd = native_dsd;
        peq_set_dsd_bypass(&g_dev->peq, native_dsd);
        g_dev->last_atten = 0xFFu;
        g_dev->rate_unmute_at_ms = ks01_millis() + 120u;
        peq_set_sample_rate(&g_dev->peq, new_fs);
        g_dev->rate_changed_dirty = true;
        g_dev->eq_curve_dirty = true;
        g_dev->oled_dirty = true;
    }
    if (g_dma) audio_dma_init(g_dma, new_fs);
    if (g_audio) flexio2_audio_configure(g_audio, new_fs, native_dsd);
    g_hw_is_dsd = native_dsd;
    if (g_dma) audio_dma_start(g_dma);
    if (g_audio) flexio2_audio_start(g_audio);
    (void)tud_audio_fb_set((uint32_t)(((uint64_t)new_fs << 16) / 8000u));
}

bool tud_audio_set_req_entity_cb(uint8_t rhport, tusb_control_request_t const *p_request, uint8_t *pBuff) {
    (void)rhport;
    audio_control_request_t const *req = (audio_control_request_t const *)p_request;
    if (req->bEntityID == UAC2_ENTITY_CLOCK && req->bControlSelector == AUDIO_CS_CTRL_SAM_FREQ) {
        uint32_t new_fs = (uint32_t)((audio_control_cur_4_t *)pBuff)->bCur;
        if (is_supported_rate(new_fs)) {
            if (new_fs == g_current_fs) {
                (void)tud_audio_fb_set((uint32_t)(((uint64_t)new_fs << 16) / 8000u));
                return true;
            }
            usb_ks01_force_sample_rate(new_fs);
            return true;
        }
        return false;
    }
    if (req->bEntityID == UAC2_ENTITY_FEATURE_UNIT && req->bChannelNumber < 3) {
        if (req->bControlSelector == AUDIO_FU_CTRL_MUTE) {
            g_uac_mute[req->bChannelNumber] = ((audio_control_cur_1_t *)pBuff)->bCur;
            /* In Independent HW mode (vol_mode bit 0 == 1), ignore OS UAC2 mute so Android/Apple Music never hijacks DAC */
            if (g_dev && (g_dev->cfg.vol_mode & 0x01u) == 0u) {
                bool muted = (g_uac_mute[0] || (g_uac_mute[1] && g_uac_mute[2]));
                if (muted) {
                    g_dev->target_atten = 0xFFu;
                } else {
                    g_dev->target_atten = (g_dev->current_vol_pct == 0u) ? 0xFFu : g_last_unmuted_atten;
                }
                g_dev->last_ui_activity_ms = ks01_millis();
                g_dev->vol_overlay_until_ms = g_dev->last_ui_activity_ms + 1400u;
                g_dev->oled_dirty = true;
            }
            return true;
        }
        if (req->bControlSelector == AUDIO_FU_CTRL_VOLUME) {
            int16_t new_vol = ((audio_control_cur_2_t *)pBuff)->bCur;
            g_uac_vol[req->bChannelNumber] = new_vol;
            /* In Independent HW mode (vol_mode bit 0 == 1), ignore OS UAC2 volume so Apple Music never jumps volume */
            if (g_dev && (g_dev->cfg.vol_mode & 0x01u) == 0u && req->bChannelNumber <= 1u) {
                g_uac_vol[0] = new_vol;
                g_uac_vol[1] = new_vol;
                g_uac_vol[2] = new_vol;
                int32_t atten = (-(int32_t)new_vol + 64) / 128;
                if (atten < 0) atten = 0;
                if (atten > 100) atten = 100;
                bool log_curve = (g_dev->cfg.vol_mode & KS01_VOL_CURVE_LOG) != 0u;
                uint8_t pct = ks01_atten_to_pct((uint8_t)atten);
                if (pct > g_dev->cfg.max_vol_pct) {
                    pct = g_dev->cfg.max_vol_pct;
                }
                uint8_t new_pct = pct;
                uint8_t unmuted_att = log_curve
                                          ? ks01_pct_to_atten_curve(pct, true)
                                          : ((atten >= 100) ? 0xFFu : (uint8_t)atten);
                if (!log_curve && pct == g_dev->cfg.max_vol_pct) {
                    uint8_t max_att = ks01_pct_to_atten(pct);
                    if (unmuted_att < max_att) unmuted_att = max_att;
                }
                g_last_unmuted_atten = unmuted_att;
                uint8_t new_atten = (g_uac_mute[0] || (g_uac_mute[1] && g_uac_mute[2]))
                                        ? 0xFFu
                                        : unmuted_att;
                if (new_pct != g_dev->current_vol_pct || new_atten != g_dev->target_atten) {
                    g_dev->current_vol_pct = new_pct;
                    g_dev->target_atten = new_atten;
                    g_dev->last_ui_activity_ms = ks01_millis();
                    g_dev->vol_overlay_until_ms = g_dev->last_ui_activity_ms + 1400u;
                    g_dev->oled_dirty = true;
                }
            }
            return true;
        }
    }
    return false;
}

bool tud_audio_set_itf_cb(uint8_t rhport, tusb_control_request_t const *p_request) {
    (void)rhport;
    uint8_t alt = (uint8_t)tu_u16_low(p_request->wValue);
    if (alt > KS01_UAC2_ALT_DSD) return false;
    bool is_dsd = (alt == KS01_UAC2_ALT_DSD);
    g_active_alt = alt;
    g_dop_streak = 0u;
    g_dop_prev = 0u;
    g_buf_ema_q4 = 0;
    g_last_audio_read_valid = false;
    if (alt != KS01_UAC2_ALT_IDLE) {
        if (g_dev) {
            uint8_t bd = (alt == KS01_UAC2_ALT_PCM16) ? 16u
                       : (alt == KS01_UAC2_ALT_PCM24) ? 24u
                       : (alt == KS01_UAC2_ALT_DSD)   ? 1u
                       : 32u;
            if (g_dev->bit_depth != bd) {
                g_dev->bit_depth = bd;
                g_dev->vis.bit_depth = bd;
                g_dev->oled_dirty = true;
            }
        }
        if (g_hw_is_dsd != is_dsd) {
            if (g_dma) audio_dma_stop(g_dma);
            if (g_audio) flexio2_audio_stop_clean(g_audio);
            while (tud_audio_available() >= 4u) {
                (void)tud_audio_read(g_pcm_raw, sizeof(g_pcm_raw));
            }
            if (g_dev) {
                g_dev->is_dsd = is_dsd;
                peq_set_dsd_bypass(&g_dev->peq, is_dsd);
                g_dev->last_atten = 0xFFu;
                g_dev->rate_unmute_at_ms = ks01_millis() + 120u;
                g_dev->oled_dirty = true;
            }
            if (g_dma) audio_dma_init(g_dma, g_current_fs);
            if (g_audio) flexio2_audio_configure(g_audio, g_current_fs, is_dsd);
            g_hw_is_dsd = is_dsd;
            if (g_dma) audio_dma_start(g_dma);
            if (g_audio) flexio2_audio_start(g_audio);
        } else if (g_dma) {
            g_dma->wr_idx = g_dma->rd_idx;
            g_dma->priming = 1u;
            g_dma->overrun_count = 0u;
            g_dma->underrun_count = 0u;
        }
        (void)tud_audio_fb_set((uint32_t)(((uint64_t)g_current_fs << 16) / 8000u));
    }
    return true;
}

void tud_audio_feedback_params_cb(uint8_t func_id, uint8_t alt_itf, audio_feedback_params_t *feedback_param) {
    (void)func_id; (void)alt_itf;
    feedback_param->method = AUDIO_FEEDBACK_METHOD_DISABLED;
    feedback_param->sample_freq = g_current_fs;
}

#else

void usb_ks01_init(
    ks01_device_state_t *dev,
    flexio2_audio_state_t *audio,
    audio_dma_engine_t *dma,
    bool recovery_mode
) {
    (void)dev; (void)audio; (void)dma; (void)recovery_mode;
}
void usb_ks01_task(void) {}
void usb_ks01_force_sample_rate(uint32_t new_fs) { (void)new_fs; }
bool usb_ks01_send_media_key(uint16_t usage) { (void)usage; return false; }

#endif
