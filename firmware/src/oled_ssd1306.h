// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef OLED_SSD1306_H
#define OLED_SSD1306_H

#include "bsp_ks01.h"
#include <stdbool.h>
#include <stdint.h>

#define OLED_WIDTH   128u
#define OLED_HEIGHT  32u
#define OLED_PAGES   (OLED_HEIGHT / 8u)
#define OLED_SPEC_BINS 16u
#define OLED_ART_MAX_FRAMES  15u
#define OLED_ART_FRAME_BYTES 512u

typedef enum {
    OLED_MODE_DASHBOARD  = 0,
    OLED_MODE_VU_METER   = 1,
    OLED_MODE_SPECTRUM   = 2,
    OLED_MODE_EQ_CURVE   = 3,
    OLED_MODE_SCOPE      = 4,
    OLED_MODE_MINIMAL    = 5,
    OLED_MODE_CUSTOM_ART  = 6,
    OLED_MODE_SIGNAL_PATH = 7,
    OLED_MODE_WIDGETS     = 8,
    OLED_MODE_COUNT       = 9
} oled_display_mode_t;

#define OLED_MAX_WIDGETS 8u

typedef struct {
    uint8_t type;   /* 0=None,1=Clock,2=Rate,3=Bit,4=Vol,5=Temp,6=Preset,7=Filter,8=Curve,9=VU,10=NowPlay,11=PEQ,12=Mode,13=SigPath */
    uint8_t x;      /* 0..127 pixel X */
    uint8_t y;      /* 0..31 pixel Y */
    uint8_t flags;  /* bit0: 2x font, bit1: show seconds on clock */
} oled_widget_t;

typedef struct {
    uint8_t vu_l;                      /* 0..100 */
    uint8_t vu_r;                      /* 0..100 */
    uint8_t peak_l;                    /* 0..100 */
    uint8_t peak_r;                    /* 0..100 */
    uint8_t spec[OLED_SPEC_BINS];      /* 0..22 px height */
    uint8_t spec_peak[OLED_SPEC_BINS]; /* 0..22 px peak cap */
    int8_t  scope[64];                 /* -10..+10 px live oscilloscope trace */
    int8_t  eq_curve[OLED_WIDTH];      /* -11..+11 px offset for EQ curve preview */
    const char *now_playing;           /* Optional Windows/Apple Music track string */
    uint16_t marquee_px;               /* Smooth 1px horizontal scroll offset */
    int8_t   temp_c;                   /* MIMXRT1052 die temperature in Celsius (0 = n/a) */
    uint8_t  bit_depth;                /* Active bit depth (16/24/32 PCM, 1 DSD; 0 defaults to 32) */
    const uint8_t *custom_art_frame;   /* Optional 512-byte SSD1306 page-packed frame for OLED_MODE_CUSTOM_ART */
    uint8_t  sp_flags;                 /* Signal path active flags for OLED_MODE_SIGNAL_PATH */
    uint8_t  sp_dyn_mask;              /* bit0=Comp, bit1=Color, bit2=DynEQ, bit3=SoftClip */
    uint8_t  sp_vol_log;               /* 1 when Logarithmic IEM volume curve active */
    uint8_t  clock_synced;             /* 1 after host sent HID_CMD_SET_TIME */
    uint8_t  clock_h;
    uint8_t  clock_m;
    uint8_t  clock_s;
    uint8_t  widget_count;
    const oled_widget_t *widgets;
} oled_visual_t;

typedef struct {
    uint8_t fb[OLED_PAGES][OLED_WIDTH];
    bool    power_on;
    bool    flip_180;
    uint8_t brightness;
} oled_state_t;

int  oled_init(oled_state_t *st, const ks01_i2c_ops_t *i2c);
int  oled_set_power(oled_state_t *st, const ks01_i2c_ops_t *i2c, bool on);
int  oled_set_brightness(oled_state_t *st, const ks01_i2c_ops_t *i2c, uint8_t contrast);
int  oled_set_flip_180(oled_state_t *st, const ks01_i2c_ops_t *i2c, bool flip);
void oled_clear(oled_state_t *st);
void oled_draw_text(oled_state_t *st, uint8_t page, uint8_t x, const char *text);
void oled_render_splash(oled_state_t *st, uint8_t fw_ver);
void oled_render_vol_overlay(oled_state_t *st, uint8_t vol_pct, bool muted);
void oled_render_toast(oled_state_t *st, const char *title, const char *detail);
void oled_render_menu(
    oled_state_t *st,
    uint8_t item_idx,
    uint8_t item_count,
    const char *label,
    const char *value
);
void oled_render_status(
    oled_state_t *st,
    uint32_t sample_rate_hz,
    bool is_dsd,
    uint8_t vol_pct,
    const char *preset_name,
    uint8_t filter_idx
);
void oled_render_mode(
    oled_state_t *st,
    oled_display_mode_t mode,
    uint32_t sample_rate_hz,
    bool is_dsd,
    uint8_t vol_pct,
    const char *preset_name,
    uint8_t filter_idx,
    const oled_visual_t *vis
);
int  oled_flush_page(const oled_state_t *st, const ks01_i2c_ops_t *i2c, uint8_t page);
int  oled_flush_burst(const oled_state_t *st, const ks01_i2c_ops_t *i2c);

#endif
