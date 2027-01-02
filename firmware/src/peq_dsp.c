// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "peq_dsp.h"
#include <math.h>
#include <string.h>

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

static uint32_t smooth_samples_for_fs(uint32_t fs) {
    uint32_t n = fs / 60u; /* ~16.7 ms silky per-sample glide */
    if (n < 384u) n = 384u;
    if (n > 8192u) n = 8192u;
    return n;
}

static uint32_t swap_samples_for_fs(uint32_t fs) {
    uint32_t n = fs / 80u; /* ~12.5 ms seamless parallel crossfade (0 dip, 0 chirp) */
    if (n < 512u) n = 512u;
    if (n > 4096u) n = 4096u;
    return n;
}

static void calc_rbj_coeffs(
    const peq_band_cfg_t *c,
    uint32_t fs,
    bool force_unity_gain,
    double *nb0, double *nb1, double *nb2,
    double *na1, double *na2,
    bool *is_unity
) {
    bool zero_gain_noop = (c->type == PEQ_BAND_PEAK || c->type == PEQ_BAND_LOWSHELF || c->type == PEQ_BAND_HIGHSHELF)
                          && (force_unity_gain || fabs((double)c->gain_db) < 1e-4);
    if (c->type == PEQ_BAND_BYPASS || c->freq_hz <= 1.0f || c->freq_hz >= 0.49f * (float)fs) {
        *nb0 = 1.0; *nb1 = 0.0; *nb2 = 0.0; *na1 = 0.0; *na2 = 0.0;
        *is_unity = true;
        return;
    }

    *is_unity = zero_gain_noop;
    double A = zero_gain_noop ? 1.0 : pow(10.0, (double)c->gain_db / 40.0);
    double w0 = 2.0 * M_PI * (double)c->freq_hz / (double)fs;
    double cosw = cos(w0);
    double sinw = sin(w0);
    double q = (c->q > 0.05f) ? (double)c->q : 0.7071;
    double alpha = sinw / (2.0 * q);
    double b0, b1, b2, a0, a1, a2;

    switch (c->type) {
    case PEQ_BAND_PEAK:
        b0 = 1.0 + alpha * A;
        b1 = -2.0 * cosw;
        b2 = 1.0 - alpha * A;
        a0 = 1.0 + alpha / A;
        a1 = -2.0 * cosw;
        a2 = 1.0 - alpha / A;
        break;
    case PEQ_BAND_LOWSHELF: {
        double t = 2.0 * sqrt(A) * alpha;
        b0 = A * ((A + 1.0) - (A - 1.0) * cosw + t);
        b1 = 2.0 * A * ((A - 1.0) - (A + 1.0) * cosw);
        b2 = A * ((A + 1.0) - (A - 1.0) * cosw - t);
        a0 = (A + 1.0) + (A - 1.0) * cosw + t;
        a1 = -2.0 * ((A - 1.0) + (A + 1.0) * cosw);
        a2 = (A + 1.0) + (A - 1.0) * cosw - t;
        break;
    }
    case PEQ_BAND_HIGHSHELF: {
        double t = 2.0 * sqrt(A) * alpha;
        b0 = A * ((A + 1.0) + (A - 1.0) * cosw + t);
        b1 = -2.0 * A * ((A - 1.0) + (A + 1.0) * cosw);
        b2 = A * ((A + 1.0) + (A - 1.0) * cosw - t);
        a0 = (A + 1.0) - (A - 1.0) * cosw + t;
        a1 = 2.0 * ((A - 1.0) - (A + 1.0) * cosw);
        a2 = (A + 1.0) - (A - 1.0) * cosw - t;
        break;
    }
    case PEQ_BAND_LOWPASS:
        b0 = (1.0 - cosw) * 0.5;
        b1 = 1.0 - cosw;
        b2 = (1.0 - cosw) * 0.5;
        a0 = 1.0 + alpha;
        a1 = -2.0 * cosw;
        a2 = 1.0 - alpha;
        break;
    case PEQ_BAND_HIGHPASS:
        b0 = (1.0 + cosw) * 0.5;
        b1 = -(1.0 + cosw);
        b2 = (1.0 + cosw) * 0.5;
        a0 = 1.0 + alpha;
        a1 = -2.0 * cosw;
        a2 = 1.0 - alpha;
        break;
    default:
        b0 = 1.0; b1 = 0.0; b2 = 0.0; a0 = 1.0; a1 = 0.0; a2 = 0.0;
        *is_unity = true;
        break;
    }

    *nb0 = b0 / a0;
    *nb1 = b1 / a0;
    *nb2 = b2 / a0;
    *na1 = a1 / a0;
    *na2 = a2 / a0;
}

/* mode: 0 = immediate, 1 = smooth glide (pole-locked), 2 = stage target only for micro-fade swap */
static void compute_biquad(peq_biquad_t *bq, const peq_band_cfg_t *c, uint32_t fs, uint8_t mode) {
    double nb0, nb1, nb2, na1, na2;
    bool is_unity = true;
    calc_rbj_coeffs(c, fs, false, &nb0, &nb1, &nb2, &na1, &na2, &is_unity);

    bq->tb0 = nb0; bq->tb1 = nb1; bq->tb2 = nb2; bq->ta1 = na1; bq->ta2 = na2;
    bq->target_unity = is_unity;
    bq->ch = (c->ch <= PEQ_CH_SIDE) ? c->ch : PEQ_CH_BOTH;
    /* Low/low-mid bands at >= 88.2 kHz use f64 DF2T (0 pole quantization noise); upper bands run fast native f32 */
    bq->use_f64 = (fs >= 88200u && c->freq_hz > 1.0f && c->freq_hz <= 600.0f);

    if (mode == 2u) {
        return; /* Staged only: active b0..a2 stay untouched until swap midpoint */
    }
    if (mode == 0u) {
        bq->b0 = nb0; bq->b1 = nb1; bq->b2 = nb2; bq->a1 = na1; bq->a2 = na2;
        bq->smooth_rem = 0u;
        bq->active = !is_unity;
        return;
    }

    /* Smooth glide: if waking from bypassed unity, seed poles at target freq so a1/a2 NEVER sweep from 0! */
    if (!bq->active) {
        if (is_unity) {
            bq->b0 = nb0; bq->b1 = nb1; bq->b2 = nb2; bq->a1 = na1; bq->a2 = na2;
            bq->smooth_rem = 0u;
            return;
        }
        bool dummy = true;
        calc_rbj_coeffs(c, fs, true, &bq->b0, &bq->b1, &bq->b2, &bq->a1, &bq->a2, &dummy);
        bq->z1[0] = 0.0; bq->z2[0] = 0.0;
        bq->z1[1] = 0.0; bq->z2[1] = 0.0;
    }

    uint32_t n = smooth_samples_for_fs(fs);
    double inv_n = 1.0 / (double)n;
    bq->db0 = (nb0 - bq->b0) * inv_n;
    bq->db1 = (nb1 - bq->b1) * inv_n;
    bq->db2 = (nb2 - bq->b2) * inv_n;
    bq->da1 = (na1 - bq->a1) * inv_n;
    bq->da2 = (na2 - bq->a2) * inv_n;
    bq->smooth_rem = n;
    bq->active = true;
}

static void update_loudness_biquads(peq_engine_t *peq, uint8_t mode) {
    float att_db = (peq->loudness_atten >= 100u) ? 50.0f : ((float)peq->loudness_atten * 0.5f);
    float scale = ((float)peq->loudness_pct / 100.0f) * (att_db / 30.0f);
    if (scale > 1.0f) scale = 1.0f;
    if (scale < 0.0f) scale = 0.0f;
    peq_band_cfg_t low = { PEQ_BAND_LOWSHELF, PEQ_CH_BOTH, 90.0f, 6.0f * scale, 0.71f };
    peq_band_cfg_t high = { PEQ_BAND_HIGHSHELF, PEQ_CH_BOTH, 8000.0f, 2.5f * scale, 0.71f };
    compute_biquad(&peq->loud_bq[0], &low, peq->sample_rate_hz, mode);
    compute_biquad(&peq->loud_bq[1], &high, peq->sample_rate_hz, mode);
}

static void peq_snap_staged_targets(peq_engine_t *peq) {
    peq->enabled = peq->pending_enabled;
    peq->gain_l = peq->tgain_l;
    peq->gain_r = peq->tgain_r;
    peq->gain_smooth_rem = 0u;
    peq->stereo_width = peq->twidth;
    peq->width_smooth_rem = 0u;
    peq->xfeed_lp[0] = 0.0;
    peq->xfeed_lp[1] = 0.0;
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        peq_biquad_t *q = &peq->bq[i];
        q->b0 = q->tb0; q->b1 = q->tb1; q->b2 = q->tb2; q->a1 = q->ta1; q->a2 = q->ta2;
        q->smooth_rem = 0u;
        q->active = !q->target_unity;
        q->z1[0] = 0.0; q->z2[0] = 0.0;
        q->z1[1] = 0.0; q->z2[1] = 0.0;
    }
    for (uint8_t i = 0; i < 2u; ++i) {
        peq_biquad_t *q = &peq->loud_bq[i];
        q->b0 = q->tb0; q->b1 = q->tb1; q->b2 = q->tb2; q->a1 = q->ta1; q->a2 = q->ta2;
        q->smooth_rem = 0u;
        q->active = !q->target_unity;
        q->z1[0] = 0.0; q->z2[0] = 0.0;
        q->z1[1] = 0.0; q->z2[1] = 0.0;
    }
}

static void peq_start_band_fade(peq_engine_t *peq, uint8_t idx) {
    if (idx >= PEQ_NUM_BANDS) return;
    peq->band_fade_old = peq->bq[idx];
    compute_biquad(&peq->bq[idx], &peq->cfg[idx], peq->sample_rate_hz, 0u);
    peq->bq[idx].z1[0] = 0.0; peq->bq[idx].z2[0] = 0.0;
    peq->bq[idx].z1[1] = 0.0; peq->bq[idx].z2[1] = 0.0;
    peq->band_fade_idx = idx;
    peq->band_fade_total = swap_samples_for_fs(peq->sample_rate_hz);
    peq->band_fade_rem = peq->band_fade_total;
    peq->band_fade_active = true;
    if (peq->auto_headroom) {
        peq->auto_headroom_dirty = true;
    }
}

static void peq_trigger_swap(peq_engine_t *peq) {
    if (peq->swap_phase == 1u) {
        peq->full_swap_pending = true;
        return;
    }
    /* Preserve any in-progress single-band blend on the old bank so full swap stays continuous */
    peq->old_band_fade_active = peq->band_fade_active;
    peq->old_band_fade_idx = peq->band_fade_idx;
    peq->old_band_fade_rem = peq->band_fade_rem;
    peq->old_band_fade_total = peq->band_fade_total;
    peq->old_band_fade_old = peq->band_fade_old;
    peq->band_fade_active = false;
    peq->band_fade_rem = 0u;
    peq->band_fade_pend_mask = 0u;
    peq->old_enabled = peq->enabled;
    peq->old_soft_clip = peq->soft_clip;
    peq->old_crossfeed = peq->crossfeed;
    peq->old_width = peq->stereo_width;
    peq->old_gain_l = peq->gain_l;
    peq->old_gain_r = peq->gain_r;
    peq->old_xfeed_alpha = peq->xfeed_alpha;
    peq->old_xfeed_mix = peq->xfeed_mix;
    peq->old_xfeed_norm = peq->xfeed_norm;
    peq->old_xfeed_lp[0] = peq->xfeed_lp[0];
    peq->old_xfeed_lp[1] = peq->xfeed_lp[1];
    memcpy(peq->old_bq, peq->bq, sizeof(peq->old_bq));
    memcpy(peq->old_loud_bq, peq->loud_bq, sizeof(peq->old_loud_bq));
    /* Immediately load staged targets onto the new bank (starts at crossfade weight 0.0!) */
    peq_snap_staged_targets(peq);
    peq->swap_total = swap_samples_for_fs(peq->sample_rate_hz);
    peq->swap_rem = peq->swap_total;
    peq->swap_phase = 1u;
}

/* Precomputed 32-point log-spaced frequencies (20 Hz..20 kHz) for zero-pow() incremental Auto-Headroom */
static const float k_hr_freqs[32] = {
       20.0f,    25.0f,    31.2f,    39.0f,    48.8f,    61.0f,    76.2f,    95.3f,
      119.1f,   148.9f,   186.1f,   232.6f,   290.8f,   363.5f,   454.4f,   568.0f,
      710.0f,   887.5f,  1109.4f,  1386.7f,  1733.4f,  2166.8f,  2708.5f,  3385.6f,
     4232.0f,  5290.0f,  6612.5f,  8265.6f, 10332.0f, 12915.0f, 16144.0f, 20000.0f
};

static void update_xfeed_coeffs(peq_engine_t *peq) {
    uint8_t pct = (peq->xfeed_feed_pct <= 100u) ? peq->xfeed_feed_pct : 100u;
    double mix = (double)pct * 0.01;
    peq->xfeed_mix_tgt = mix;
    uint16_t fc_u = peq->xfeed_cutoff_hz;
    if (fc_u < 300u) fc_u = 700u;
    if (fc_u > 1200u) fc_u = 1200u;
    double fs = (peq->sample_rate_hz > 0u) ? (double)peq->sample_rate_hz : 48000.0;
    peq->xfeed_alpha_tgt = 1.0 - exp(-2.0 * M_PI * (double)fc_u / fs);
    /* Only snap immediately before audio has started (e.g. init / sample-rate reset). */
    if (peq->xfeed_alpha <= 0.0) {
        peq->xfeed_alpha = peq->xfeed_alpha_tgt;
        peq->xfeed_mix = mix;
        peq->xfeed_norm = 1.0 / (1.0 + mix);
    }
}

static void update_spatial_coeffs(peq_engine_t *peq) {
    double fs = (peq->sample_rate_hz > 0u) ? (double)peq->sample_rate_hz : 48000.0;
    if (peq->mono_maker_hz >= 40u) {
        double fc = (double)((peq->mono_maker_hz > 250u) ? 250u : peq->mono_maker_hz);
        peq->mono_alpha = 1.0 - exp(-2.0 * M_PI * fc / fs);
    }
    uint32_t dl = (uint32_t)((fs * (double)peq->delay_l_x10) / 10000.0 + 0.5);
    uint32_t dr = (uint32_t)((fs * (double)peq->delay_r_x10) / 10000.0 + 0.5);
    if (dl >= PEQ_MAX_DELAY_SAMPLES) dl = PEQ_MAX_DELAY_SAMPLES - 1u;
    if (dr >= PEQ_MAX_DELAY_SAMPLES) dr = PEQ_MAX_DELAY_SAMPLES - 1u;
    peq->delay_samp_l = (uint16_t)dl;
    peq->delay_samp_r = (uint16_t)dr;
}

static void update_comp_coeffs(peq_engine_t *peq) {
    float fs = (peq->sample_rate_hz > 0u) ? (float)peq->sample_rate_hz : 48000.0f;
    float atk_s = (float)((peq->comp_attack_ms < 1u) ? 1u : peq->comp_attack_ms) * 0.001f;
    float rel_s = (float)((peq->comp_release_ms < 20u) ? 20u : peq->comp_release_ms) * 0.001f;
    peq->comp_atk_coeff = 1.0f - expf(-1.0f / (fs * atk_s));
    peq->comp_rel_coeff = 1.0f - expf(-1.0f / (fs * rel_s));
    peq->comp_makeup_lin = powf(10.0f, ((float)peq->comp_makeup_x10 * 0.1f) * 0.05f);
    if (peq->comp_makeup_cur <= 0.0f) {
        peq->comp_makeup_cur = peq->comp_makeup_lin;
    }
    peq->limiter_ceil_lin = powf(10.0f, ((float)peq->limiter_ceil_x10 * 0.1f) * 0.05f);
}

static void update_deess_coeffs(peq_engine_t *peq) {
    float fs = (peq->sample_rate_hz > 0u) ? (float)peq->sample_rate_hz : 48000.0f;
    float fc = (float)((peq->deess_freq_hz < 100u) ? 6500u : peq->deess_freq_hz);
    if (fc > fs * 0.45f) fc = fs * 0.45f;
    float q = (float)((peq->deess_q_x100 < 50u) ? 200u : peq->deess_q_x100) * 0.01f;
    float w0 = 2.0f * (float)M_PI * fc / fs;
    float alpha = sinf(w0) / (2.0f * q);
    float a0_inv = 1.0f / (1.0f + alpha);
    peq->deess_b0 = alpha * a0_inv;
    peq->deess_b2 = -alpha * a0_inv;
    peq->deess_a1 = (-2.0f * cosf(w0)) * a0_inv;
    peq->deess_a2 = (1.0f - alpha) * a0_inv;
}

static void update_gains(peq_engine_t *peq, uint8_t mode) {
    double eff_pre = (double)peq->preamp_db;
    if (peq->auto_headroom && peq->auto_trim_db < (float)eff_pre) {
        eff_pre = (double)peq->auto_trim_db;
    }
    double base = pow(10.0, eff_pre / 20.0);
    double bal = (double)peq->balance_db;
    /* Full L/R balance (-30..+30 dB): >=29.5 dB hard-mutes opposite channel for pure L-only or R-only! */
    double gl = (bal >= 29.5) ? 0.0 : ((bal > 0.0) ? base * pow(10.0, -bal / 20.0) : base);
    double gr = (bal <= -29.5) ? 0.0 : ((bal < 0.0) ? base * pow(10.0, bal / 20.0) : base);
    peq->tgain_l = gl;
    peq->tgain_r = gr;
    if (mode == 2u) {
        return; /* Staged only: snapped at swap midpoint */
    }
    if (mode == 0u) {
        peq->gain_l = gl;
        peq->gain_r = gr;
        peq->gain_smooth_rem = 0u;
    } else {
        uint32_t n = smooth_samples_for_fs(peq->sample_rate_hz);
        double inv_n = 1.0 / (double)n;
        peq->dgain_l = (gl - peq->gain_l) * inv_n;
        peq->dgain_r = (gr - peq->gain_r) * inv_n;
        peq->gain_smooth_rem = n;
    }
}

static void recompute_all(peq_engine_t *peq) {
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        compute_biquad(&peq->bq[i], &peq->cfg[i], peq->sample_rate_hz, 0u);
    }
    update_loudness_biquads(peq, 0u);
    update_xfeed_coeffs(peq);
    update_spatial_coeffs(peq);
    update_comp_coeffs(peq);
    update_deess_coeffs(peq);
    peq->auto_hr_step = 32u;
    peq->auto_headroom_dirty = peq->auto_headroom;
    update_gains(peq, 0u);
}

void peq_reset_state(peq_engine_t *peq) {
    peq->swap_phase = 0u;
    peq->full_swap_pending = false;
    peq->swap_rem = 0u;
    peq->band_fade_active = false;
    peq->band_fade_rem = 0u;
    peq->band_fade_pend_mask = 0u;
    peq->old_band_fade_active = false;
    peq->old_band_fade_rem = 0u;
    peq_snap_staged_targets(peq);
}

void peq_set_dsd_bypass(peq_engine_t *peq, bool bypass) {
    if (!peq) return;
    if (bypass && !peq->dsd_bypass) {
        peq_reset_state(peq);
    }
    peq->dsd_bypass = bypass;
}

void peq_init(peq_engine_t *peq, uint32_t sample_rate_hz) {
    memset(peq, 0, sizeof(*peq));
    peq->sample_rate_hz = (sample_rate_hz > 0u) ? sample_rate_hz : 48000u;
    peq->soft_clip = true;
    peq->stereo_width_pct = 100u;
    peq->stereo_width = 1.0f;
    peq->twidth = 1.0f;
    peq->old_width = 1.0f;
    peq->phase_l_cur = 1.0f;
    peq->phase_r_cur = 1.0f;
    peq->comp_makeup_cur = 1.0f;
    peq->xfeed_cutoff_hz = 700u;
    peq->comp_thresh_x10 = -180;
    peq->comp_ratio_x10 = 30u;
    peq->comp_attack_ms = 10u;
    peq->comp_release_ms = 120u;
    peq->comp_knee_db = 6u;
    peq->comp_makeup_x10 = 0u;
    peq->limiter_ceil_x10 = -3;
    peq->color_drive_pct = 25u;
    peq->color_mix_pct = 50u;
    peq->deess_freq_hz = 6500u;
    peq->deess_thresh_x10 = -180;
    peq->deess_max_cut_x10 = 60u;
    peq->deess_q_x100 = 200u;
    peq_load_preset_flat(peq);
}

void peq_load_preset_flat(peq_engine_t *peq) {
    static const float default_freqs[PEQ_NUM_BANDS] = {
        32.0f, 50.0f, 80.0f, 125.0f, 200.0f, 315.0f, 500.0f, 800.0f,
        1250.0f, 2000.0f, 3150.0f, 5000.0f, 7000.0f, 9000.0f, 12000.0f, 16000.0f
    };
    peq->enabled = true;
    peq->pending_enabled = true;
    peq->preamp_db = 0.0f;
    peq->balance_db = 0.0f;
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        peq->cfg[i] = (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, default_freqs[i], 0.0f, 1.41f };
    }
    peq_reset_state(peq);
    recompute_all(peq);
}

void peq_set_sample_rate(peq_engine_t *peq, uint32_t sample_rate_hz) {
    if (sample_rate_hz == 0u || sample_rate_hz == peq->sample_rate_hz) return;
    peq->sample_rate_hz = sample_rate_hz;
    peq_reset_state(peq);
    recompute_all(peq);
}

void peq_set_band(peq_engine_t *peq, uint8_t idx, peq_band_cfg_t cfg) {
    if (idx >= PEQ_NUM_BANDS) return;
    peq_band_cfg_t prev = peq->cfg[idx];
    peq->cfg[idx] = cfg;

    /* Type or channel change or big frequency jump (>25%) uses single-band parallel crossfade */
    bool type_changed = (prev.type != cfg.type || prev.ch != cfg.ch) && (peq->bq[idx].active || fabs((double)cfg.gain_db) >= 1e-4);
    float f_lo = (prev.freq_hz < cfg.freq_hz) ? prev.freq_hz : cfg.freq_hz;
    float f_hi = (prev.freq_hz > cfg.freq_hz) ? prev.freq_hz : cfg.freq_hz;
    bool big_freq_jump = peq->bq[idx].active && (f_lo > 1.0f) && ((f_hi / f_lo) > 1.25f);

    if (peq->swap_phase == 1u) {
        compute_biquad(&peq->bq[idx], &peq->cfg[idx], peq->sample_rate_hz, 2u);
        peq->full_swap_pending = true;
    } else if (!peq->enabled || peq->dsd_bypass) {
        peq->band_fade_active = false;
        peq->band_fade_rem = 0u;
        peq->band_fade_pend_mask = 0u;
        compute_biquad(&peq->bq[idx], &peq->cfg[idx], peq->sample_rate_hz, 0u);
        peq->bq[idx].z1[0] = 0.0; peq->bq[idx].z2[0] = 0.0;
        peq->bq[idx].z1[1] = 0.0; peq->bq[idx].z2[1] = 0.0;
    } else if (peq->band_fade_active) {
        if (idx == peq->band_fade_idx || type_changed || big_freq_jump) {
            /* Coalesce while fade is running; keep staged tb0..ta2 current for Auto-HR/reset */
            compute_biquad(&peq->bq[idx], &peq->cfg[idx], peq->sample_rate_hz, 2u);
            peq->band_fade_pend_mask |= (uint16_t)(1u << idx);
        } else {
            compute_biquad(&peq->bq[idx], &peq->cfg[idx], peq->sample_rate_hz, 1u);
        }
    } else if (type_changed || big_freq_jump) {
        peq_start_band_fade(peq, idx);
    } else {
        compute_biquad(&peq->bq[idx], &peq->cfg[idx], peq->sample_rate_hz, 1u);
    }
    if (peq->auto_headroom) {
        /* Defer Auto-Headroom scan out of USB HID callback -> 0 dropped microframes! */
        peq->auto_headroom_dirty = true;
    }
}

void peq_set_preamp(peq_engine_t *peq, float preamp_db, bool enabled) {
    bool toggle_changed = (enabled != peq->pending_enabled);
    peq->preamp_db = preamp_db;
    peq->pending_enabled = enabled;
    if (toggle_changed) {
        update_gains(peq, 2u);
        peq_trigger_swap(peq);
    } else {
        update_gains(peq, (peq->swap_phase == 1u) ? 2u : 1u);
    }
}

void peq_set_balance_and_limiter(peq_engine_t *peq, float balance_db, bool soft_clip) {
    if (balance_db < -30.0f) balance_db = -30.0f;
    if (balance_db > 30.0f) balance_db = 30.0f;
    peq->balance_db = balance_db;
    peq->soft_clip = soft_clip;
    update_gains(peq, (peq->swap_phase == 1u) ? 2u : 1u);
}

void peq_set_extras(peq_engine_t *peq, bool auto_headroom, uint8_t crossfeed) {
    static const uint8_t k_xf_pct[4] = { 0u, 25u, 40u, 55u };
    peq->auto_headroom = auto_headroom;
    peq->crossfeed = (crossfeed <= 3u) ? crossfeed : 0u;
    peq->xfeed_feed_pct = k_xf_pct[peq->crossfeed];
    if (peq->xfeed_cutoff_hz < 300u || peq->xfeed_cutoff_hz > 1200u) {
        peq->xfeed_cutoff_hz = 700u;
    }
    update_xfeed_coeffs(peq);
    if (auto_headroom) {
        peq->auto_headroom_dirty = true;
    } else {
        peq->auto_headroom_dirty = false;
        peq->auto_hr_step = 32u;
        peq->auto_trim_db = 0.0f;
        update_gains(peq, (peq->swap_phase == 1u) ? 2u : 1u);
    }
}

void peq_set_spatial(
    peq_engine_t *peq,
    uint8_t xfeed_feed_pct,
    uint16_t xfeed_cutoff_hz,
    uint8_t phase_flags,
    uint8_t mono_maker_hz,
    uint8_t delay_l_x10,
    uint8_t delay_r_x10
) {
    if (!peq) return;
    if (xfeed_feed_pct > 100u) xfeed_feed_pct = 100u;
    if (xfeed_cutoff_hz < 300u) xfeed_cutoff_hz = 300u;
    if (xfeed_cutoff_hz > 1200u) xfeed_cutoff_hz = 1200u;
    if (mono_maker_hz != 0u) {
        if (mono_maker_hz < 40u) mono_maker_hz = 40u;
        if (mono_maker_hz > 250u) mono_maker_hz = 250u;
    }
    if (delay_l_x10 > 20u) delay_l_x10 = 20u;
    if (delay_r_x10 > 20u) delay_r_x10 = 20u;

    peq->xfeed_feed_pct = xfeed_feed_pct;
    peq->xfeed_cutoff_hz = xfeed_cutoff_hz;
    peq->crossfeed = (xfeed_feed_pct == 0u) ? 0u : ((xfeed_feed_pct <= 30u) ? 1u : ((xfeed_feed_pct <= 48u) ? 2u : 3u));
    peq->phase_flags = phase_flags & (PEQ_PHASE_INV_L | PEQ_PHASE_INV_R);
    peq->mono_maker_hz = mono_maker_hz;
    peq->delay_l_x10 = delay_l_x10;
    peq->delay_r_x10 = delay_r_x10;
    update_xfeed_coeffs(peq);
    update_spatial_coeffs(peq);
}

void peq_set_comp(
    peq_engine_t *peq,
    bool enabled,
    int16_t thresh_x10,
    uint8_t ratio_x10,
    uint8_t attack_ms,
    uint16_t release_ms,
    uint8_t knee_db,
    uint8_t makeup_x10,
    int8_t limiter_ceil_x10
) {
    if (!peq) return;
    if (thresh_x10 < -400) thresh_x10 = -400;
    if (thresh_x10 > 0) thresh_x10 = 0;
    if (ratio_x10 < 10u) ratio_x10 = 10u;
    if (ratio_x10 > 200u) ratio_x10 = 200u;
    if (attack_ms < 1u) attack_ms = 1u;
    if (attack_ms > 100u) attack_ms = 100u;
    if (release_ms < 20u) release_ms = 20u;
    if (release_ms > 500u) release_ms = 500u;
    if (knee_db > 12u) knee_db = 12u;
    if (makeup_x10 > 180u) makeup_x10 = 180u;
    if (limiter_ceil_x10 < -60) limiter_ceil_x10 = -60;
    if (limiter_ceil_x10 > 0) limiter_ceil_x10 = 0;

    peq->comp_enabled = enabled;
    peq->comp_thresh_x10 = thresh_x10;
    peq->comp_ratio_x10 = ratio_x10;
    peq->comp_attack_ms = attack_ms;
    peq->comp_release_ms = release_ms;
    peq->comp_knee_db = knee_db;
    peq->comp_makeup_x10 = makeup_x10;
    peq->limiter_ceil_x10 = limiter_ceil_x10;
    update_comp_coeffs(peq);
}

void peq_set_fx(
    peq_engine_t *peq,
    uint8_t color_mode,
    uint8_t color_drive_pct,
    uint8_t color_mix_pct,
    bool deess_enabled,
    uint16_t deess_freq_hz,
    int16_t deess_thresh_x10,
    uint8_t deess_max_cut_x10,
    uint16_t deess_q_x100
) {
    if (!peq) return;
    if (color_mode > 2u) color_mode = 0u;
    if (color_drive_pct > 100u) color_drive_pct = 100u;
    if (color_mix_pct > 100u) color_mix_pct = 100u;
    if (deess_freq_hz < 100u) deess_freq_hz = 100u;
    if (deess_freq_hz > 16000u) deess_freq_hz = 16000u;
    if (deess_thresh_x10 < -400) deess_thresh_x10 = -400;
    if (deess_thresh_x10 > 0) deess_thresh_x10 = 0;
    if (deess_max_cut_x10 > 120u) deess_max_cut_x10 = 120u;
    if (deess_q_x100 < 50u) deess_q_x100 = 50u;
    if (deess_q_x100 > 600u) deess_q_x100 = 600u;

    peq->color_mode = color_mode;
    peq->color_drive_pct = color_drive_pct;
    peq->color_mix_pct = color_mix_pct;
    peq->deess_enabled = deess_enabled;
    peq->deess_freq_hz = deess_freq_hz;
    peq->deess_thresh_x10 = deess_thresh_x10;
    peq->deess_max_cut_x10 = deess_max_cut_x10;
    peq->deess_q_x100 = deess_q_x100;
    update_deess_coeffs(peq);
}

void peq_set_width_and_loudness(peq_engine_t *peq, uint8_t width_pct, uint8_t loudness_pct) {
    if (width_pct > 200u) width_pct = 200u;
    if (loudness_pct > 100u) loudness_pct = 100u;
    if (width_pct != peq->stereo_width_pct) {
        peq->stereo_width_pct = width_pct;
        float tw = (float)width_pct / 100.0f;
        peq->twidth = tw;
        if (peq->swap_phase == 1u) {
            peq->stereo_width = tw;
            peq->width_smooth_rem = 0u;
        } else {
            uint32_t n = smooth_samples_for_fs(peq->sample_rate_hz);
            peq->dwidth = (tw - peq->stereo_width) / (float)n;
            peq->width_smooth_rem = n;
        }
    }
    if (loudness_pct != peq->loudness_pct) {
        peq->loudness_pct = loudness_pct;
        peq->loud_dirty = true; /* Defer trig/biquad update out of USB HID callback */
    }
}

void peq_update_loudness_atten(peq_engine_t *peq, uint8_t atten_half_db) {
    if (atten_half_db == peq->loudness_atten) return;
    peq->loudness_atten = atten_half_db;
    if (peq->loudness_pct == 0u) return;
    peq->loud_dirty = true;
}

void peq_loudness_step(peq_engine_t *peq) {
    if (!peq || !peq->loud_dirty) return;
    peq->loud_dirty = false;
    update_loudness_biquads(peq, (peq->swap_phase == 1u) ? 2u : 1u);
}

void peq_stage_slot_swap(
    peq_engine_t *peq,
    const peq_band_cfg_t bands[PEQ_NUM_BANDS],
    float preamp_db,
    bool enabled,
    float balance_db,
    bool soft_clip,
    bool auto_headroom,
    uint8_t crossfeed
) {
    if (balance_db < -30.0f) balance_db = -30.0f;
    if (balance_db > 30.0f) balance_db = 30.0f;
    peq->preamp_db = preamp_db;
    peq->pending_enabled = enabled;
    peq->balance_db = balance_db;
    peq->soft_clip = soft_clip;
    peq->auto_headroom = auto_headroom;
    peq->crossfeed = (crossfeed <= 3u) ? crossfeed : 0u;
    update_xfeed_coeffs(peq);
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        peq->cfg[i] = bands[i];
        compute_biquad(&peq->bq[i], &peq->cfg[i], peq->sample_rate_hz, 2u);
    }
    if (auto_headroom) {
        peq->auto_headroom_dirty = true;
    } else {
        peq->auto_headroom_dirty = false;
        peq->auto_hr_step = 32u;
        peq->auto_trim_db = 0.0f;
    }
    update_gains(peq, 2u);
    peq_trigger_swap(peq);
}

void peq_auto_headroom_step(peq_engine_t *peq) {
    if (!peq || !peq->auto_headroom) return;
    if (peq->auto_headroom_dirty) {
        peq->auto_headroom_dirty = false;
        peq->auto_hr_step = 0u;
        peq->auto_hr_max_m2 = 1.0f;
    }
    if (peq->auto_hr_step >= 32u) return;

    const float fs = (peq->sample_rate_hz > 0u) ? (float)peq->sample_rate_hz : 48000.0f;
    /* Evaluate only 2 frequency points per main-loop tick (~3 us total -> 0 USB drops!) */
    for (int k = 0; k < 2 && peq->auto_hr_step < 32u; ++k) {
        float f = k_hr_freqs[peq->auto_hr_step++];
        if (f >= 0.48f * fs) {
            peq->auto_hr_step = 32u;
            break;
        }
        float w = (float)(2.0 * M_PI) * f / fs;
        float c1 = cosf(w), s1 = sinf(w);
        float c2 = 2.0f * c1 * c1 - 1.0f;
        float s2 = 2.0f * s1 * c1;
        float prod_m2 = 1.0f;
        for (uint8_t b = 0; b < PEQ_NUM_BANDS; ++b) {
            const peq_biquad_t *q = &peq->bq[b];
            float nr = (float)q->tb0 + (float)q->tb1 * c1 + (float)q->tb2 * c2;
            float ni = -((float)q->tb1 * s1 + (float)q->tb2 * s2);
            float dr = 1.0f + (float)q->ta1 * c1 + (float)q->ta2 * c2;
            float di = -((float)q->ta1 * s1 + (float)q->ta2 * s2);
            prod_m2 *= (nr * nr + ni * ni) / (dr * dr + di * di + 1e-18f);
        }
        if (prod_m2 > peq->auto_hr_max_m2) {
            peq->auto_hr_max_m2 = prod_m2;
        }
    }

    if (peq->auto_hr_step >= 32u) {
        float trim = (peq->auto_hr_max_m2 > 1.012f)
                         ? (-10.0f * log10f(peq->auto_hr_max_m2))
                         : 0.0f;
        peq->auto_trim_db = trim;
        update_gains(peq, (peq->swap_phase == 1u) ? 2u : 1u);
    }
}

static inline float soft_limit_f32(float x) {
    const float knee = 0.95f;
    float ax = (x < 0.0f) ? -x : x;
    if (ax <= knee) return x;
    float e = (ax - knee) * (1.0f / (1.0f - knee));
    /* C1-continuous asymptotic limiter: 4 cycles (vs ~1500 cycles for libm tanh()) -> 0 USB drops! */
    float limited = knee + (1.0f - knee) * (e / (1.0f + e));
    return (x < 0.0f) ? -limited : limited;
}

#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
static void run_biquad(peq_biquad_t *q, float *interleaved, size_t frames) {
    if (!q->active) return;
    const bool do_l = (q->ch == PEQ_CH_BOTH || q->ch == PEQ_CH_LEFT);
    const bool do_r = (q->ch == PEQ_CH_BOTH || q->ch == PEQ_CH_RIGHT);
    const bool do_mid = (q->ch == PEQ_CH_MID);
    const bool do_side = (q->ch == PEQ_CH_SIDE);

    if (do_mid || do_side) {
        double z1 = q->z1[0], z2 = q->z2[0];
        double b0 = q->b0, b1 = q->b1, b2 = q->b2, a1 = q->a1, a2 = q->a2;
        const double db0 = q->db0, db1 = q->db1, db2 = q->db2, da1 = q->da1, da2 = q->da2;
        uint32_t rem = q->smooth_rem;
        for (size_t n = 0; n < frames; ++n) {
            if (rem > 0u) {
                if (--rem == 0u) {
                    b0 = q->tb0; b1 = q->tb1; b2 = q->tb2; a1 = q->ta1; a2 = q->ta2;
                } else {
                    b0 += db0; b1 += db1; b2 += db2; a1 += da1; a2 += da2;
                }
            }
            double l = (double)interleaved[n * 2u];
            double r = (double)interleaved[n * 2u + 1u];
            double m = 0.5 * (l + r);
            double s = 0.5 * (l - r);
            double x = do_mid ? m : s;
            double y = b0 * x + z1;
            z1 = b1 * x - a1 * y + z2;
            z2 = b2 * x - a2 * y;
            if (do_mid) { m = y; } else { s = y; }
            interleaved[n * 2u]      = (float)(m + s);
            interleaved[n * 2u + 1u] = (float)(m - s);
        }
        q->z1[0] = z1; q->z2[0] = z2;
        if (q->smooth_rem > 0u) {
            q->b0 = b0; q->b1 = b1; q->b2 = b2; q->a1 = a1; q->a2 = a2;
            q->smooth_rem = rem;
            if (rem == 0u && q->target_unity) q->active = false;
        }
        return;
    }

    if (q->smooth_rem == 0u) {
        if (!q->use_f64) {
            const float b0 = (float)q->b0, b1 = (float)q->b1, b2 = (float)q->b2;
            const float a1 = (float)q->a1, a2 = (float)q->a2;
            float z1l = (float)q->z1[0], z2l = (float)q->z2[0];
            float z1r = (float)q->z1[1], z2r = (float)q->z2[1];
            for (size_t n = 0; n < frames; ++n) {
                if (do_l) {
                    float xl = interleaved[n * 2u];
                    float yl = b0 * xl + z1l;
                    z1l = b1 * xl - a1 * yl + z2l;
                    z2l = b2 * xl - a2 * yl;
                    interleaved[n * 2u] = yl;
                }
                if (do_r) {
                    float xr = interleaved[n * 2u + 1u];
                    float yr = b0 * xr + z1r;
                    z1r = b1 * xr - a1 * yr + z2r;
                    z2r = b2 * xr - a2 * yr;
                    interleaved[n * 2u + 1u] = yr;
                }
            }
            if (do_l) { q->z1[0] = (double)z1l; q->z2[0] = (double)z2l; }
            if (do_r) { q->z1[1] = (double)z1r; q->z2[1] = (double)z2r; }
        } else {
            double z1l = q->z1[0], z2l = q->z2[0];
            double z1r = q->z1[1], z2r = q->z2[1];
            const double b0 = q->b0, b1 = q->b1, b2 = q->b2, a1 = q->a1, a2 = q->a2;
            for (size_t n = 0; n < frames; ++n) {
                if (do_l) {
                    double xl = (double)interleaved[n * 2u];
                    double yl = b0 * xl + z1l;
                    z1l = b1 * xl - a1 * yl + z2l;
                    z2l = b2 * xl - a2 * yl;
                    interleaved[n * 2u] = (float)yl;
                }
                if (do_r) {
                    double xr = (double)interleaved[n * 2u + 1u];
                    double yr = b0 * xr + z1r;
                    z1r = b1 * xr - a1 * yr + z2r;
                    z2r = b2 * xr - a2 * yr;
                    interleaved[n * 2u + 1u] = (float)yr;
                }
            }
            if (do_l) { q->z1[0] = z1l; q->z2[0] = z2l; }
            if (do_r) { q->z1[1] = z1r; q->z2[1] = z2r; }
        }
    } else {
        double z1l = q->z1[0], z2l = q->z2[0];
        double z1r = q->z1[1], z2r = q->z2[1];
        double b0 = q->b0, b1 = q->b1, b2 = q->b2, a1 = q->a1, a2 = q->a2;
        const double db0 = q->db0, db1 = q->db1, db2 = q->db2, da1 = q->da1, da2 = q->da2;
        uint32_t rem = q->smooth_rem;
        for (size_t n = 0; n < frames; ++n) {
            if (rem > 0u) {
                if (--rem == 0u) {
                    b0 = q->tb0; b1 = q->tb1; b2 = q->tb2; a1 = q->ta1; a2 = q->ta2;
                } else {
                    b0 += db0; b1 += db1; b2 += db2; a1 += da1; a2 += da2;
                }
            }
            if (do_l) {
                double xl = (double)interleaved[n * 2u];
                double yl = b0 * xl + z1l;
                z1l = b1 * xl - a1 * yl + z2l;
                z2l = b2 * xl - a2 * yl;
                interleaved[n * 2u] = (float)yl;
            }
            if (do_r) {
                double xr = (double)interleaved[n * 2u + 1u];
                double yr = b0 * xr + z1r;
                z1r = b1 * xr - a1 * yr + z2r;
                z2r = b2 * xr - a2 * yr;
                interleaved[n * 2u + 1u] = (float)yr;
            }
        }
        q->b0 = b0; q->b1 = b1; q->b2 = b2; q->a1 = a1; q->a2 = a2;
        q->smooth_rem = rem;
        if (rem == 0u && q->target_unity) {
            q->active = false;
        }
        if (do_l) { q->z1[0] = z1l; q->z2[0] = z2l; }
        if (do_r) { q->z1[1] = z1r; q->z2[1] = z2r; }
    }
}

#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
static void apply_stereo_width(float *interleaved, size_t frames, float width) {
    if (fabsf(width - 1.0f) < 1e-3f) return;
    for (size_t n = 0; n < frames; ++n) {
        float l = interleaved[n * 2u];
        float r = interleaved[n * 2u + 1u];
        float mid = 0.5f * (l + r);
        float side = 0.5f * (l - r) * width;
        interleaved[n * 2u]      = mid + side;
        interleaved[n * 2u + 1u] = mid - side;
    }
}

static void apply_stereo_width_smooth(peq_engine_t *peq, float *interleaved, size_t frames) {
    if (peq->width_smooth_rem == 0u) {
        apply_stereo_width(interleaved, frames, peq->stereo_width);
        return;
    }
    float w = peq->stereo_width;
    const float dw = peq->dwidth;
    const float tw = peq->twidth;
    uint32_t rem = peq->width_smooth_rem;
    for (size_t n = 0; n < frames; ++n) {
        if (rem > 0u) {
            if (--rem == 0u) w = tw;
            else w += dw;
        }
        float l = interleaved[n * 2u];
        float r = interleaved[n * 2u + 1u];
        float mid = 0.5f * (l + r);
        float side = 0.5f * (l - r) * w;
        interleaved[n * 2u]      = mid + side;
        interleaved[n * 2u + 1u] = mid - side;
    }
    peq->stereo_width = w;
    peq->width_smooth_rem = rem;
}

#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
static void run_biquad_fade(
    peq_biquad_t *old_bq,
    peq_biquad_t *new_bq,
    float *interleaved,
    size_t frames,
    uint32_t *rem_io,
    uint32_t total,
    bool *active_io
) {
#ifndef OPENKS01_HOST_TEST
    __attribute__((section(".dtcm_bss"), aligned(32)))
#endif
    static float s_band_old_buf[192 * 2];
    size_t pos = 0u;
    while (pos < frames) {
        if (!*active_io) {
            run_biquad(new_bq, &interleaved[pos * 2u], frames - pos);
            break;
        }
        size_t chunk = frames - pos;
        if (chunk > 192u) chunk = 192u;
        if (*rem_io > 0u && (size_t)(*rem_io) < chunk) {
            chunk = (size_t)(*rem_io);
        }
        float *cur = &interleaved[pos * 2u];
        memcpy(s_band_old_buf, cur, chunk * 2u * sizeof(float));
        run_biquad(old_bq, s_band_old_buf, chunk);
        run_biquad(new_bq, cur, chunk);

        const float inv_tot = (total > 0u) ? (1.0f / (float)total) : 1.0f;
        uint32_t rem = *rem_io;
        for (size_t n = 0; n < chunk; ++n) {
            rem = (rem > 0u) ? (rem - 1u) : 0u;
            float t = 1.0f - (float)rem * inv_tot;
            float w = t * t * (3.0f - 2.0f * t);
            float w_old = 1.0f - w;
            cur[n * 2u]      = s_band_old_buf[n * 2u]      * w_old + cur[n * 2u]      * w;
            cur[n * 2u + 1u] = s_band_old_buf[n * 2u + 1u] * w_old + cur[n * 2u + 1u] * w;
        }
        *rem_io = rem;
        pos += chunk;
        if (rem == 0u) {
            *active_io = false;
        }
    }
}

static inline float smooth_coeff_ms(uint32_t fs, float ms) {
    float n = (float)(fs > 0u ? fs : 48000u) * ms * 0.001f;
    return (n > 1.0f) ? (1.0f / n) : 1.0f;
}

/* Swappable pre-chain: Stereo Width -> Preamp/Bal -> PEQ 16-band -> Loudness -> Crossfeed -> Soft Clip.
 * Crossfaded old -> new during swap_phase == 1 so PEQ toggles & slot switches stay 100% seamless. */
#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
static void peq_process_core_chunk(peq_engine_t *peq, float *interleaved, size_t frames) {
    const bool do_peq = peq->enabled;
    const bool do_loud = (peq->loud_bq[0].active || peq->loud_bq[1].active);
    const bool do_xf = (peq->xfeed_mix_tgt > 1e-5 || peq->xfeed_mix > 1e-4);
    const bool do_w = (peq->width_smooth_rem > 0u || fabsf(peq->stereo_width - 1.0f) >= 1e-3f);

    /* 1. M/S Stereo Width runs BEFORE L/R Balance & L/R PEQ so Mono (0%) never cancels panning or ear calibration */
    if (do_w) {
        apply_stereo_width_smooth(peq, interleaved, frames);
    }

    if (do_peq) {
        if (peq->gain_smooth_rem == 0u) {
            const float gl = (float)peq->gain_l;
            const float gr = (float)peq->gain_r;
            for (size_t n = 0; n < frames; ++n) {
                interleaved[n * 2u]      *= gl;
                interleaved[n * 2u + 1u] *= gr;
            }
        } else {
            double gl = peq->gain_l, gr = peq->gain_r;
            const double dgl = peq->dgain_l, dgr = peq->dgain_r;
            const double tgl = peq->tgain_l, tgr = peq->tgain_r;
            uint32_t rem = peq->gain_smooth_rem;
            for (size_t n = 0; n < frames; ++n) {
                if (rem > 0u) {
                    if (--rem == 0u) { gl = tgl; gr = tgr; }
                    else { gl += dgl; gr += dgr; }
                }
                interleaved[n * 2u]      = (float)((double)interleaved[n * 2u] * gl);
                interleaved[n * 2u + 1u] = (float)((double)interleaved[n * 2u + 1u] * gr);
            }
            peq->gain_l = gl; peq->gain_r = gr;
            peq->gain_smooth_rem = rem;
        }
        for (uint8_t b = 0; b < PEQ_NUM_BANDS; ++b) {
            if (peq->band_fade_active && b == peq->band_fade_idx) {
                size_t pos = 0u;
                while (pos < frames) {
                    if (!peq->band_fade_active || peq->band_fade_idx != b) {
                        run_biquad(&peq->bq[b], &interleaved[pos * 2u], frames - pos);
                        break;
                    }
                    size_t step = frames - pos;
                    if (peq->band_fade_rem > 0u && (size_t)peq->band_fade_rem < step) {
                        step = (size_t)peq->band_fade_rem;
                    }
                    run_biquad_fade(
                        &peq->band_fade_old,
                        &peq->bq[b],
                        &interleaved[pos * 2u],
                        step,
                        &peq->band_fade_rem,
                        peq->band_fade_total,
                        &peq->band_fade_active
                    );
                    pos += step;
                    if (!peq->band_fade_active && peq->band_fade_pend_mask != 0u) {
                        for (uint8_t k = 0; k < PEQ_NUM_BANDS; ++k) {
                            if (peq->band_fade_pend_mask & (uint16_t)(1u << k)) {
                                peq->band_fade_pend_mask &= (uint16_t)~(1u << k);
                                peq_start_band_fade(peq, k);
                                break;
                            }
                        }
                    }
                }
            } else {
                run_biquad(&peq->bq[b], interleaved, frames);
            }
        }
    }

    if (do_loud) {
        run_biquad(&peq->loud_bq[0], interleaved, frames);
        run_biquad(&peq->loud_bq[1], interleaved, frames);
    }

    if (do_xf) {
        const double sc = (double)smooth_coeff_ms(peq->sample_rate_hz, 8.0f);
        const double alpha_tgt = peq->xfeed_alpha_tgt;
        const double mix_tgt = peq->xfeed_mix_tgt;
        double alpha = peq->xfeed_alpha;
        double mix = peq->xfeed_mix;
        double lp_l = peq->xfeed_lp[0], lp_r = peq->xfeed_lp[1];
        for (size_t n = 0; n < frames; ++n) {
            alpha += sc * (alpha_tgt - alpha);
            mix += sc * (mix_tgt - mix);
            double norm = 1.0 / (1.0 + mix);
            double l = (double)interleaved[n * 2u];
            double r = (double)interleaved[n * 2u + 1u];
            lp_l += alpha * (l - lp_l);
            lp_r += alpha * (r - lp_r);
            interleaved[n * 2u]      = (float)((l + mix * lp_r) * norm);
            interleaved[n * 2u + 1u] = (float)((r + mix * lp_l) * norm);
        }
        peq->xfeed_alpha = alpha;
        peq->xfeed_mix = mix;
        peq->xfeed_norm = 1.0 / (1.0 + mix);
        peq->xfeed_lp[0] = lp_l;
        peq->xfeed_lp[1] = lp_r;
        if (mix_tgt == 0.0 && mix < 1e-4) {
            peq->xfeed_mix = 0.0;
            peq->xfeed_norm = 1.0;
            peq->xfeed_lp[0] = 0.0;
            peq->xfeed_lp[1] = 0.0;
        }
    }

    if (peq->soft_clip && (do_peq || do_loud)) {
        for (size_t i = 0; i < frames * 2u; ++i) {
            float v = interleaved[i];
            if (v > 0.95f || v < -0.95f) {
                interleaved[i] = soft_limit_f32(v);
            }
        }
    }
}

static inline float fast_lin_to_db(float x) {
    if (x <= 1e-6f) return -120.0f;
    union { float f; uint32_t u; } v = { x };
    int32_t exp = (int32_t)((v.u >> 23) & 0xFFu) - 127;
    v.u = (v.u & 0x007FFFFFu) | 0x3F800000u; /* mantissa in [1, 2) */
    float m = v.f - 1.0f;
    /* Degree-3 approx for log2(1 + m) on [0, 1) */
    float lg2 = m * (1.44269504f + m * (-0.72134752f + m * 0.27865248f));
    return ((float)exp + lg2) * 6.02059991f;
}

static inline float fast_db_to_lin(float db) {
    if (db <= -120.0f) return 0.0f;
    if (db >= 40.0f) db = 40.0f;
    float p = db * 0.1660964047f; /* db / (20 * log10(2)) */
    int32_t i = (int32_t)p;
    if (p < (float)i) --i;
    float f = p - (float)i; /* fractional part in [0, 1) */
    /* Degree-3 approx for 2^f on [0, 1) */
    float mant = 1.0f + f * (0.69314718f + f * (0.24022651f + f * 0.06662631f));
    union { uint32_t u; float f; } s;
    int32_t e = i + 127;
    if (e <= 0) return 0.0f;
    s.u = (uint32_t)e << 23;
    return mant * s.f;
}

/* Persistent post-FX chain: Mono-Maker -> Polarity -> Micro Delay -> Analog Color -> Dynamic EQ -> Compressor.
 * Runs ONCE on the crossfaded output so PEQ on/off or slot switch NEVER drops, doubles, or comb-filters it. */
#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
static void peq_process_post_fx_chunk(peq_engine_t *peq, float *interleaved, size_t frames) {
    const float sc_fast = smooth_coeff_ms(peq->sample_rate_hz, 6.0f);
    const float sc_med = smooth_coeff_ms(peq->sample_rate_hz, 10.0f);

    const float mm_tgt = (peq->mono_maker_hz >= 40u) ? 1.0f : 0.0f;
    if (mm_tgt > 0.0f || peq->mono_mix > 1e-4f) {
        const double alpha = peq->mono_alpha;
        double lp = peq->mono_lp;
        float mix = peq->mono_mix;
        for (size_t n = 0; n < frames; ++n) {
            mix += sc_med * (mm_tgt - mix);
            double l = (double)interleaved[n * 2u];
            double r = (double)interleaved[n * 2u + 1u];
            double m = 0.5 * (l + r);
            double s = 0.5 * (l - r);
            lp += alpha * (s - lp);
            double s_out = s - lp * (double)mix;
            interleaved[n * 2u]      = (float)(m + s_out);
            interleaved[n * 2u + 1u] = (float)(m - s_out);
        }
        peq->mono_lp = (mm_tgt == 0.0f && mix < 1e-4f) ? 0.0 : lp;
        peq->mono_mix = (mm_tgt == 0.0f && mix < 1e-4f) ? 0.0f : mix;
    }

    const float pl_tgt = (peq->phase_flags & PEQ_PHASE_INV_L) ? -1.0f : 1.0f;
    const float pr_tgt = (peq->phase_flags & PEQ_PHASE_INV_R) ? -1.0f : 1.0f;
    if (pl_tgt != 1.0f || pr_tgt != 1.0f || fabsf(peq->phase_l_cur - 1.0f) > 1e-4f || fabsf(peq->phase_r_cur - 1.0f) > 1e-4f) {
        float pl = peq->phase_l_cur;
        float pr = peq->phase_r_cur;
        for (size_t n = 0; n < frames; ++n) {
            pl += sc_fast * (pl_tgt - pl);
            pr += sc_fast * (pr_tgt - pr);
            interleaved[n * 2u]      *= pl;
            interleaved[n * 2u + 1u] *= pr;
        }
        if (fabsf(pl - pl_tgt) < 1e-4f) pl = pl_tgt;
        if (fabsf(pr - pr_tgt) < 1e-4f) pr = pr_tgt;
        peq->phase_l_cur = pl;
        peq->phase_r_cur = pr;
    }

    const float dl_tgt = (float)peq->delay_samp_l;
    const float dr_tgt = (float)peq->delay_samp_r;
    if (dl_tgt > 0.0f || dr_tgt > 0.0f || peq->delay_cur_l > 0.01f || peq->delay_cur_r > 0.01f) {
        uint16_t wr = peq->delay_wr;
        float dl = peq->delay_cur_l;
        float dr = peq->delay_cur_r;
        const float max_slew = 0.05f; /* gentle linear-interp delay glide: zero clicks */
        for (size_t n = 0; n < frames; ++n) {
            float l = interleaved[n * 2u];
            float r = interleaved[n * 2u + 1u];
            peq->delay_buf_l[wr] = l;
            peq->delay_buf_r[wr] = r;

            float d_err_l = dl_tgt - dl;
            if (d_err_l > max_slew) d_err_l = max_slew;
            else if (d_err_l < -max_slew) d_err_l = -max_slew;
            dl += d_err_l;
            if (dl > 0.01f) {
                float d_pos = (float)(wr + PEQ_MAX_DELAY_SAMPLES) - dl;
                uint16_t i0 = (uint16_t)d_pos % PEQ_MAX_DELAY_SAMPLES;
                uint16_t i1 = (uint16_t)(i0 + 1u) % PEQ_MAX_DELAY_SAMPLES;
                float frac = d_pos - floorf(d_pos);
                interleaved[n * 2u] = peq->delay_buf_l[i0] * (1.0f - frac) + peq->delay_buf_l[i1] * frac;
            }

            float d_err_r = dr_tgt - dr;
            if (d_err_r > max_slew) d_err_r = max_slew;
            else if (d_err_r < -max_slew) d_err_r = -max_slew;
            dr += d_err_r;
            if (dr > 0.01f) {
                float d_pos = (float)(wr + PEQ_MAX_DELAY_SAMPLES) - dr;
                uint16_t i0 = (uint16_t)d_pos % PEQ_MAX_DELAY_SAMPLES;
                uint16_t i1 = (uint16_t)(i0 + 1u) % PEQ_MAX_DELAY_SAMPLES;
                float frac = d_pos - floorf(d_pos);
                interleaved[n * 2u + 1u] = peq->delay_buf_r[i0] * (1.0f - frac) + peq->delay_buf_r[i1] * frac;
            }
            wr = (uint16_t)((wr + 1u) % PEQ_MAX_DELAY_SAMPLES);
        }
        peq->delay_wr = wr;
        peq->delay_cur_l = (dl_tgt == 0.0f && dl < 0.02f) ? 0.0f : dl;
        peq->delay_cur_r = (dr_tgt == 0.0f && dr < 0.02f) ? 0.0f : dr;
    }

    const float cm_tgt = (peq->color_mode != 0u) ? ((float)peq->color_mix_pct * 0.01f) : 0.0f;
    const float cd_tgt = (float)peq->color_drive_pct * 0.01f;
    if (cm_tgt > 1e-4f || peq->color_mix_cur > 1e-4f) {
        float drive = peq->color_drive_cur;
        float mix = peq->color_mix_cur;
        float dcl = peq->color_dc_l;
        float dcr = peq->color_dc_r;
        const bool is_tube = (peq->color_mode == 1u);
        for (size_t n = 0; n < frames; ++n) {
            drive += sc_med * (cd_tgt - drive);
            mix += sc_med * (cm_tgt - mix);
            float dry = 1.0f - mix;
            float l = interleaved[n * 2u];
            float r = interleaved[n * 2u + 1u];
            float wl, wr;
            if (is_tube) {
                /* Even 2nd-order warmth + subtle odd saturation, DC-blocked */
                wl = l + drive * 0.25f * (l * l) - drive * 0.08f * (l * l * l);
                wr = r + drive * 0.25f * (r * r) - drive * 0.08f * (r * r * r);
                dcl += 0.002f * (wl - dcl);
                dcr += 0.002f * (wr - dcr);
                wl -= dcl;
                wr -= dcr;
            } else {
                /* Tape/transformer smooth odd-order saturation */
                float k = drive * 1.25f;
                wl = l / (1.0f + k * l * l);
                wr = r / (1.0f + k * r * r);
            }
            interleaved[n * 2u]      = l * dry + wl * mix;
            interleaved[n * 2u + 1u] = r * dry + wr * mix;
        }
        peq->color_drive_cur = drive;
        peq->color_mix_cur = (cm_tgt == 0.0f && mix < 1e-4f) ? 0.0f : mix;
        peq->color_dc_l = dcl;
        peq->color_dc_r = dcr;
    }

    const float de_tgt = (peq->deess_enabled && peq->deess_max_cut_x10 > 0u) ? 1.0f : 0.0f;
    if (de_tgt > 0.0f || peq->deess_mix > 1e-4f) {
        const float b0 = peq->deess_b0, b2 = peq->deess_b2;
        const float a1 = peq->deess_a1, a2 = peq->deess_a2;
        const float thresh = (float)peq->deess_thresh_x10 * 0.1f;
        const float max_cut = (float)peq->deess_max_cut_x10 * 0.1f;
        float z1l = peq->deess_z1[0], z2l = peq->deess_z2[0];
        float z1r = peq->deess_z1[1], z2r = peq->deess_z2[1];
        float env = peq->deess_env_db;
        float gr_pk = peq->deess_gr_peak_db;
        float mix = peq->deess_mix;
        const float de_atk = smooth_coeff_ms(peq->sample_rate_hz, 1.5f);
        const float de_rel = smooth_coeff_ms(peq->sample_rate_hz, 22.0f);
        for (size_t n = 0; n < frames; ++n) {
            mix += sc_med * (de_tgt - mix);
            float l = interleaved[n * 2u];
            float r = interleaved[n * 2u + 1u];
            float bpl = b0 * l + z1l;
            z1l = -a1 * bpl + z2l;
            z2l = b2 * l - a2 * bpl;
            float bpr = b0 * r + z1r;
            z1r = -a1 * bpr + z2r;
            z2r = b2 * r - a2 * bpr;
            float al = (bpl < 0.0f) ? -bpl : bpl;
            float ar = (bpr < 0.0f) ? -bpr : bpr;
            float det = (al > ar) ? al : ar;
            float in_db = fast_lin_to_db(det);
            float over = in_db - thresh;
            float tgt = (over > 0.0f) ? ((over < max_cut) ? over : max_cut) : 0.0f;
            env += (tgt > env ? de_atk : de_rel) * (tgt - env);
            if (de_tgt > 0.0f && env > gr_pk) gr_pk = env;
            float cut_amt = (1.0f - fast_db_to_lin(-env)) * mix;
            interleaved[n * 2u]      = l - bpl * cut_amt;
            interleaved[n * 2u + 1u] = r - bpr * cut_amt;
        }
        peq->deess_z1[0] = z1l; peq->deess_z2[0] = z2l;
        peq->deess_z1[1] = z1r; peq->deess_z2[1] = z2r;
        peq->deess_env_db = (de_tgt == 0.0f && mix < 1e-4f) ? 0.0f : env;
        peq->deess_gr_peak_db = (de_tgt == 0.0f && mix < 1e-4f) ? 0.0f : gr_pk;
        peq->deess_mix = (de_tgt == 0.0f && mix < 1e-4f) ? 0.0f : mix;
    }

    const float cmp_tgt = peq->comp_enabled ? 1.0f : 0.0f;
    if (cmp_tgt > 0.0f || peq->comp_mix > 1e-4f) {
        const float thresh = (float)peq->comp_thresh_x10 * 0.1f;
        const float ratio = (float)peq->comp_ratio_x10 * 0.1f;
        const float slope = (ratio >= 20.0f) ? 1.0f : (1.0f - 1.0f / ratio);
        const float knee = (float)peq->comp_knee_db;
        const float half_knee = knee * 0.5f;
        const float atk = peq->comp_atk_coeff;
        const float rel = peq->comp_rel_coeff;
        const float makeup_tgt = peq->comp_makeup_lin;
        const float ceil = peq->limiter_ceil_lin;
        const bool do_ceil = (peq->limiter_ceil_x10 < 0);
        float env = peq->comp_env_db;
        float gr_pk = peq->comp_gr_peak_db;
        float makeup = peq->comp_makeup_cur;
        float mix = peq->comp_mix;

        const float inv_2knee = (knee > 0.01f) ? (1.0f / (2.0f * knee)) : 0.0f;
        for (size_t n = 0; n < frames; ++n) {
            mix += sc_med * (cmp_tgt - mix);
            makeup += sc_med * (makeup_tgt - makeup);
            float l = interleaved[n * 2u];
            float r = interleaved[n * 2u + 1u];
            float al = (l < 0.0f) ? -l : l;
            float ar = (r < 0.0f) ? -r : r;
            float det = (al > ar) ? al : ar;
            float in_db = fast_lin_to_db(det);
            float over = in_db - thresh;
            float gr_tgt = 0.0f;
            if (inv_2knee > 0.0f && over > -half_knee && over < half_knee) {
                float x = over + half_knee;
                gr_tgt = slope * (x * x) * inv_2knee;
            } else if (over >= half_knee) {
                gr_tgt = over * slope;
            }
            if (gr_tgt > env) env += atk * (gr_tgt - env);
            else env += rel * (gr_tgt - env);
            if (cmp_tgt > 0.0f && env > gr_pk) gr_pk = env;
            float g = fast_db_to_lin(-env) * makeup;
            float gm = 1.0f + (g - 1.0f) * mix;
            float yl = l * gm;
            float yr = r * gm;
            if (do_ceil && mix > 0.0f) {
                float cl = (yl > ceil) ? ceil : ((yl < -ceil) ? -ceil : yl);
                float cr = (yr > ceil) ? ceil : ((yr < -ceil) ? -ceil : yr);
                yl += (cl - yl) * mix;
                yr += (cr - yr) * mix;
            }
            interleaved[n * 2u]      = yl;
            interleaved[n * 2u + 1u] = yr;
        }
        peq->comp_makeup_cur = makeup;
        peq->comp_env_db = (cmp_tgt == 0.0f && mix < 1e-4f) ? 0.0f : env;
        peq->comp_gr_peak_db = (cmp_tgt == 0.0f && mix < 1e-4f) ? 0.0f : gr_pk;
        peq->comp_mix = (cmp_tgt == 0.0f && mix < 1e-4f) ? 0.0f : mix;
    }

    for (size_t i = 0; i < frames * 2u; ++i) {
        float v = interleaved[i];
        if (v > 1.0f) interleaved[i] = 1.0f;
        else if (v < -1.0f) interleaved[i] = -1.0f;
    }
}

#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
static void peq_process_old_chunk(peq_engine_t *peq, float *interleaved, size_t frames) {
    const bool do_peq = peq->old_enabled;
    const bool do_loud = (peq->old_loud_bq[0].active || peq->old_loud_bq[1].active);
    const bool do_xf = (peq->old_crossfeed != 0u && peq->old_xfeed_mix > 0.0);
    const bool do_w = (fabsf(peq->old_width - 1.0f) >= 1e-3f);
    if (!do_peq && !do_loud && !do_xf && !do_w) return;

    if (do_w) {
        apply_stereo_width(interleaved, frames, peq->old_width);
    }

    if (do_peq) {
        const float gl = (float)peq->old_gain_l;
        const float gr = (float)peq->old_gain_r;
        for (size_t n = 0; n < frames; ++n) {
            interleaved[n * 2u]      *= gl;
            interleaved[n * 2u + 1u] *= gr;
        }
        for (uint8_t b = 0; b < PEQ_NUM_BANDS; ++b) {
            if (peq->old_band_fade_active && b == peq->old_band_fade_idx) {
                run_biquad_fade(
                    &peq->old_band_fade_old,
                    &peq->old_bq[b],
                    interleaved,
                    frames,
                    &peq->old_band_fade_rem,
                    peq->old_band_fade_total,
                    &peq->old_band_fade_active
                );
            } else {
                run_biquad(&peq->old_bq[b], interleaved, frames);
            }
        }
    }

    if (do_loud) {
        run_biquad(&peq->old_loud_bq[0], interleaved, frames);
        run_biquad(&peq->old_loud_bq[1], interleaved, frames);
    }

    if (do_xf) {
        const double alpha = peq->old_xfeed_alpha;
        const double mix = peq->old_xfeed_mix;
        const double norm = peq->old_xfeed_norm;
        double lp_l = peq->old_xfeed_lp[0], lp_r = peq->old_xfeed_lp[1];
        for (size_t n = 0; n < frames; ++n) {
            double l = (double)interleaved[n * 2u];
            double r = (double)interleaved[n * 2u + 1u];
            lp_l += alpha * (l - lp_l);
            lp_r += alpha * (r - lp_r);
            interleaved[n * 2u]      = (float)((l + mix * lp_r) * norm);
            interleaved[n * 2u + 1u] = (float)((r + mix * lp_l) * norm);
        }
        peq->old_xfeed_lp[0] = lp_l;
        peq->old_xfeed_lp[1] = lp_r;
    }

    if (peq->old_soft_clip && (do_peq || do_loud)) {
        for (size_t i = 0; i < frames * 2u; ++i) {
            float v = interleaved[i];
            if (v > 0.95f || v < -0.95f) {
                interleaved[i] = soft_limit_f32(v);
            }
        }
    } else {
        for (size_t i = 0; i < frames * 2u; ++i) {
            float v = interleaved[i];
            if (v > 1.0f) interleaved[i] = 1.0f;
            else if (v < -1.0f) interleaved[i] = -1.0f;
        }
    }
}

#if defined(__GNUC__) && !defined(__clang__)
__attribute__((optimize("O3")))
#endif
void peq_process_stereo_f32(peq_engine_t *peq, float *interleaved, size_t frames) {
    if (!peq || !interleaved || peq->dsd_bypass) return;
    const bool any_post_active = peq->comp_enabled || peq->comp_mix > 1e-4f ||
                                 peq->color_mode != 0u || peq->color_mix_cur > 1e-4f ||
                                 peq->deess_enabled || peq->deess_mix > 1e-4f ||
                                 peq->phase_flags != 0u ||
                                 fabsf(peq->phase_l_cur - 1.0f) > 1e-4f || fabsf(peq->phase_r_cur - 1.0f) > 1e-4f ||
                                 peq->mono_maker_hz >= 40u || peq->mono_mix > 1e-4f ||
                                 peq->delay_samp_l > 0u || peq->delay_samp_r > 0u ||
                                 peq->delay_cur_l > 0.01f || peq->delay_cur_r > 0.01f;
    const bool any_core_active = peq->enabled ||
                                 peq->xfeed_mix_tgt > 1e-5 || peq->xfeed_mix > 1e-4 ||
                                 peq->loud_bq[0].active || peq->loud_bq[1].active ||
                                 peq->width_smooth_rem > 0u ||
                                 fabsf(peq->stereo_width - 1.0f) >= 1e-3f;
    if (peq->swap_phase == 0u) {
        if (!any_core_active && !any_post_active) return;
        if (any_core_active) peq_process_core_chunk(peq, interleaved, frames);
        if (any_post_active) peq_process_post_fx_chunk(peq, interleaved, frames);
        return;
    }

    /* True parallel linear smoothstep crossfade (old -> new) on the CORE chain ONLY.
     * Persistent post-FX (Mono-Maker, Polarity, Delay, Color, Dyn EQ, Compressor) runs ONCE
     * after the crossfade so PEQ on/off & slot switches never drop, double, or comb-filter it! */
#ifndef OPENKS01_HOST_TEST
    __attribute__((section(".dtcm_bss"), aligned(32)))
#endif
    static float s_old_buf[192 * 2];
    size_t pos = 0u;
    while (pos < frames) {
        if (peq->swap_phase == 0u) {
            if (any_core_active) peq_process_core_chunk(peq, &interleaved[pos * 2u], frames - pos);
            if (any_post_active) peq_process_post_fx_chunk(peq, &interleaved[pos * 2u], frames - pos);
            break;
        }
        size_t chunk = frames - pos;
        if (chunk > 192u) chunk = 192u;
        if (peq->swap_rem > 0u && (size_t)peq->swap_rem < chunk) {
            chunk = (size_t)peq->swap_rem;
        }

        float *cur = &interleaved[pos * 2u];
        memcpy(s_old_buf, cur, chunk * 2u * sizeof(float));
        peq_process_old_chunk(peq, s_old_buf, chunk);
        if (any_core_active) {
            peq_process_core_chunk(peq, cur, chunk);
        }

        const float inv_tot = (peq->swap_total > 0u) ? (1.0f / (float)peq->swap_total) : 1.0f;
        uint32_t rem = peq->swap_rem;
        for (size_t n = 0; n < chunk; ++n) {
            rem = (rem > 0u) ? (rem - 1u) : 0u;
            float t = 1.0f - (float)rem * inv_tot;
            float w = t * t * (3.0f - 2.0f * t); /* 0.0 (old) -> 1.0 (new) */
            float w_old = 1.0f - w;
            cur[n * 2u]      = s_old_buf[n * 2u]      * w_old + cur[n * 2u]      * w;
            cur[n * 2u + 1u] = s_old_buf[n * 2u + 1u] * w_old + cur[n * 2u + 1u] * w;
        }
        if (any_post_active) {
            peq_process_post_fx_chunk(peq, cur, chunk);
        }
        peq->swap_rem = rem;
        pos += chunk;
        if (peq->swap_rem == 0u) {
            peq->swap_phase = 0u;
            if (peq->full_swap_pending) {
                peq->full_swap_pending = false;
                peq_trigger_swap(peq);
            }
        }
    }
}
