#ifndef PEQ_DSP_H
#define PEQ_DSP_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define PEQ_NUM_BANDS 10u

typedef enum {
    PEQ_BAND_BYPASS    = 0,
    PEQ_BAND_PEAK      = 1,
    PEQ_BAND_LOWSHELF  = 2,
    PEQ_BAND_HIGHSHELF = 3,
    PEQ_BAND_LOWPASS   = 4,
    PEQ_BAND_HIGHPASS  = 5
} peq_band_type_t;

typedef struct {
    peq_band_type_t type;
    float           freq_hz;
    float           gain_db;
    float           q;
} peq_band_cfg_t;

typedef struct {
    double   b0, b1, b2, a1, a2;
    double   tb0, tb1, tb2, ta1, ta2;
    double   db0, db1, db2, da1, da2;
    uint32_t smooth_rem;
    bool     active;
    bool     target_unity;
    bool     use_f64;
    double   z1[2];
    double   z2[2];
} peq_biquad_t;

typedef struct {
    bool           enabled;
    bool           pending_enabled;
    bool           dsd_bypass;
    bool           soft_clip;
    bool           auto_headroom;
    bool           auto_headroom_dirty;
    uint8_t        crossfeed;  /* 0=Off, 1=Low(25%), 2=Med(40%), 3=High(55%) */
    uint8_t        swap_phase; /* 0=idle, 1=parallel linear crossfade old->new */
    uint32_t       swap_rem;
    uint32_t       swap_total;
    bool           old_enabled;
    bool           old_soft_clip;
    uint8_t        old_crossfeed;
    double         old_gain_l;
    double         old_gain_r;
    double         old_xfeed_alpha;
    double         old_xfeed_mix;
    double         old_xfeed_norm;
    double         old_xfeed_lp[2];
    peq_biquad_t   old_bq[PEQ_NUM_BANDS];
    uint8_t        auto_hr_step;
    float          auto_hr_max_m2;
    float          auto_trim_db;
    float          preamp_db;
    float          balance_db; /* negative attenuates R, positive attenuates L */
    double         xfeed_alpha;
    double         xfeed_mix;
    double         xfeed_norm;
    double         xfeed_lp[2];
    double         gain_l;
    double         gain_r;
    double         tgain_l;
    double         tgain_r;
    double         dgain_l;
    double         dgain_r;
    uint32_t       gain_smooth_rem;
    uint32_t       sample_rate_hz;
    peq_band_cfg_t cfg[PEQ_NUM_BANDS];
    peq_biquad_t   bq[PEQ_NUM_BANDS];
} peq_engine_t;

void peq_init(peq_engine_t *peq, uint32_t sample_rate_hz);
void peq_load_preset_kz_pr2(peq_engine_t *peq);
void peq_load_preset_flat(peq_engine_t *peq);
void peq_set_sample_rate(peq_engine_t *peq, uint32_t sample_rate_hz);
void peq_set_band(peq_engine_t *peq, uint8_t idx, peq_band_cfg_t cfg);
void peq_set_preamp(peq_engine_t *peq, float preamp_db, bool enabled);
void peq_set_balance_and_limiter(peq_engine_t *peq, float balance_db, bool soft_clip);
void peq_set_extras(peq_engine_t *peq, bool auto_headroom, uint8_t crossfeed);
void peq_stage_slot_swap(
    peq_engine_t *peq,
    const peq_band_cfg_t bands[PEQ_NUM_BANDS],
    float preamp_db,
    bool enabled,
    float balance_db,
    bool soft_clip,
    bool auto_headroom,
    uint8_t crossfeed
);
void peq_auto_headroom_step(peq_engine_t *peq);
void peq_reset_state(peq_engine_t *peq);

/* Interleaved stereo float32 in-place processing (L0, R0, L1, R1, ...). */
void peq_process_stereo_f32(peq_engine_t *peq, float *interleaved, size_t frames);

#endif
