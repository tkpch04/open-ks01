// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "oled_ssd1306.h"
#include <stdio.h>
#include <string.h>

/* Compact 5x7 uppercase + digit glyph set for crisp OLED status rendering */
static void get_glyph_5x7(char c, uint8_t out[5]) {
    if (c >= 'a' && c <= 'z') c = (char)(c - 'a' + 'A');
    static const uint8_t digits[10][5] = {
        {0x3E,0x51,0x49,0x45,0x3E}, {0x00,0x42,0x7F,0x40,0x00},
        {0x42,0x61,0x51,0x49,0x46}, {0x21,0x41,0x45,0x4B,0x31},
        {0x18,0x14,0x12,0x7F,0x10}, {0x27,0x45,0x45,0x45,0x39},
        {0x3C,0x4A,0x49,0x49,0x30}, {0x01,0x71,0x09,0x05,0x03},
        {0x36,0x49,0x49,0x49,0x36}, {0x06,0x49,0x49,0x29,0x1E}
    };
    static const uint8_t alpha[26][5] = {
        {0x7E,0x11,0x11,0x11,0x7E}, {0x7F,0x49,0x49,0x49,0x36},
        {0x3E,0x41,0x41,0x41,0x22}, {0x7F,0x41,0x41,0x22,0x1C},
        {0x7F,0x49,0x49,0x49,0x41}, {0x7F,0x09,0x09,0x09,0x01},
        {0x3E,0x41,0x49,0x49,0x7A}, {0x7F,0x08,0x08,0x08,0x7F},
        {0x00,0x41,0x7F,0x41,0x00}, {0x20,0x40,0x41,0x3F,0x01},
        {0x7F,0x08,0x14,0x22,0x41}, {0x7F,0x40,0x40,0x40,0x40},
        {0x7F,0x02,0x0C,0x02,0x7F}, {0x7F,0x04,0x08,0x10,0x7F},
        {0x3E,0x41,0x41,0x41,0x3E}, {0x7F,0x09,0x09,0x09,0x06},
        {0x3E,0x41,0x51,0x21,0x5E}, {0x7F,0x09,0x19,0x29,0x46},
        {0x46,0x49,0x49,0x49,0x31}, {0x01,0x01,0x7F,0x01,0x01},
        {0x3F,0x40,0x40,0x40,0x3F}, {0x1F,0x20,0x40,0x20,0x1F},
        {0x3F,0x40,0x38,0x40,0x3F}, {0x63,0x14,0x08,0x14,0x63},
        {0x07,0x08,0x70,0x08,0x07}, {0x61,0x51,0x49,0x45,0x43}
    };
    memset(out, 0, 5);
    if (c >= '0' && c <= '9') memcpy(out, digits[c - '0'], 5);
    else if (c >= 'A' && c <= 'Z') memcpy(out, alpha[c - 'A'], 5);
    else if (c == '.') { out[1] = 0x60; out[2] = 0x60; }
    else if (c == '-') { out[1] = 0x08; out[2] = 0x08; out[3] = 0x08; }
    else if (c == '%') { out[0] = 0x23; out[1] = 0x13; out[2] = 0x08; out[3] = 0x64; out[4] = 0x62; }
    else if (c == ':') { out[2] = 0x36; }
    else if (c == '/') { out[0] = 0x20; out[1] = 0x10; out[2] = 0x08; out[3] = 0x04; out[4] = 0x02; }
    else if (c == '(') { out[1] = 0x1C; out[2] = 0x22; out[3] = 0x41; }
    else if (c == ')') { out[1] = 0x41; out[2] = 0x22; out[3] = 0x1C; }
    else if (c == '&') { out[0] = 0x36; out[1] = 0x49; out[2] = 0x55; out[3] = 0x22; out[4] = 0x50; }
    else if (c == '\'') { out[2] = 0x03; }
    else if (c == ',') { out[1] = 0x50; out[2] = 0x30; }
    else if (c == '!') { out[2] = 0x5F; }
    else if (c == '?') { out[0] = 0x02; out[1] = 0x01; out[2] = 0x51; out[3] = 0x09; out[4] = 0x06; }
    else if (c == '+') { out[0] = 0x08; out[1] = 0x08; out[2] = 0x3E; out[3] = 0x08; out[4] = 0x08; }
    else if (c == '<') { out[0] = 0x08; out[1] = 0x14; out[2] = 0x22; out[3] = 0x41; }
    else if (c == '>') { out[1] = 0x41; out[2] = 0x22; out[3] = 0x14; out[4] = 0x08; }
    else if (c == '^') { out[2] = 0x02; out[3] = 0x05; out[4] = 0x02; } /* Degree symbol */
}

static int oled_cmd(const ks01_i2c_ops_t *i2c, uint8_t cmd) {
    if (!i2c || !i2c->write_reg) return -1;
    return i2c->write_reg(KS01_I2C_ADDR_SSD1306, 0x00u, cmd, i2c->ctx);
}

int oled_init(oled_state_t *st, const ks01_i2c_ops_t *i2c) {
    if (!st || !i2c) return -1;
    memset(st, 0, sizeof(*st));
    st->brightness = 0xFFu;
    /* Exact KS01 V25 OLED init sequence verified from CORE.BIN (0x0f438..0x0f51a) */
    static const uint8_t init_seq[] = {
        0xAEu, 0x00u, 0x10u, 0x00u, 0xB0u,
        0x81u, 0xFFu,
        0xA1u, 0xA6u,
        0xA8u, 0x1Fu,
        0xC8u,
        0xD3u, 0x00u,
        0xD5u, 0x80u,
        0xD9u, 0x1Fu,
        0xDAu, 0x00u,
        0xDBu, 0x40u,
        0x8Du, 0x14u,
        0xC0u, 0xA0u,
        0xAFu
    };
    for (size_t i = 0; i < sizeof(init_seq); ++i) {
        int rc = oled_cmd(i2c, init_seq[i]);
        if (rc != 0) return rc;
    }
    st->power_on = true;
    return oled_flush_burst(st, i2c);
}

int oled_set_power(oled_state_t *st, const ks01_i2c_ops_t *i2c, bool on) {
    if (!st || !i2c) return -1;
    int rc = oled_cmd(i2c, on ? 0xAFu : 0xAEu);
    if (rc == 0) st->power_on = on;
    return rc;
}

int oled_set_brightness(oled_state_t *st, const ks01_i2c_ops_t *i2c, uint8_t contrast) {
    if (!st || !i2c) return -1;
    int rc = oled_cmd(i2c, 0x81u);
    if (rc != 0) return rc;
    rc = oled_cmd(i2c, contrast);
    if (rc == 0) st->brightness = contrast;
    return rc;
}

int oled_set_flip_180(oled_state_t *st, const ks01_i2c_ops_t *i2c, bool flip) {
    if (!st || !i2c) return -1;
    /*
     * Atomic 180-deg rotation (both Segment Remap + COM Scan in one burst with retry)
     * so half-applied horizontal mirror (0xA1 + 0xC0) can never happen!
     * KS01 normal: 0xA0 + 0xC0; rotated 180 deg: 0xA1 + 0xC8.
     */
    const uint8_t cmds[2] = { flip ? 0xA1u : 0xA0u, flip ? 0xC8u : 0xC0u };
    for (int attempt = 0; attempt < 3; ++attempt) {
        int rc;
        if (i2c->write_burst) {
            rc = i2c->write_burst(KS01_I2C_ADDR_SSD1306, 0x00u, cmds, 2u, i2c->ctx);
        } else {
            rc = oled_cmd(i2c, cmds[0]);
            if (rc == 0) rc = oled_cmd(i2c, cmds[1]);
        }
        if (rc == 0) {
            st->flip_180 = flip;
            return 0;
        }
    }
    return -1;
}

void oled_clear(oled_state_t *st) {
    if (!st) return;
    memset(st->fb, 0, sizeof(st->fb));
}

void oled_draw_text(oled_state_t *st, uint8_t page, uint8_t x, const char *text) {
    if (!st || !text || page >= OLED_PAGES) return;
    uint16_t cur = x;
    while (*text && cur + 5u <= OLED_WIDTH) {
        uint8_t glyph[5];
        get_glyph_5x7(*text++, glyph);
        for (uint8_t col = 0; col < 5u; ++col) {
            st->fb[page][cur + col] = glyph[col];
        }
        if (cur + 5u < OLED_WIDTH) st->fb[page][cur + 5u] = 0u;
        cur += 6u;
    }
}

static inline void oled_px(oled_state_t *st, int x, int y, bool on) {
    if (x < 0 || x >= (int)OLED_WIDTH || y < 0 || y >= (int)OLED_HEIGHT) return;
    uint8_t mask = (uint8_t)(1u << (y & 7));
    if (on) st->fb[y >> 3][x] |= mask;
    else    st->fb[y >> 3][x] &= (uint8_t)~mask;
}

static void oled_fill_rect(oled_state_t *st, int x, int y, int w, int h, bool on) {
    for (int yy = y; yy < y + h; ++yy) {
        for (int xx = x; xx < x + w; ++xx) {
            oled_px(st, xx, yy, on);
        }
    }
}

static void oled_draw_rect(oled_state_t *st, int x, int y, int w, int h) {
    for (int xx = x; xx < x + w; ++xx) {
        oled_px(st, xx, y, true);
        oled_px(st, xx, y + h - 1, true);
    }
    for (int yy = y; yy < y + h; ++yy) {
        oled_px(st, x, yy, true);
        oled_px(st, x + w - 1, yy, true);
    }
}

static void oled_draw_marquee_page(oled_state_t *st, uint8_t page, int x_start, int max_w, const char *text, uint16_t scroll_px) {
    if (!st || !text || page >= OLED_PAGES || max_w <= 0) return;
    size_t len = strlen(text);
    if (len == 0u) return;
    int text_w = (int)len * 6;
    if (text_w <= max_w) {
        oled_draw_text(st, page, (uint8_t)x_start, text);
        return;
    }
    int cycle = text_w + 24; /* 24 px gap between loops */
    int off = (int)(scroll_px % (uint16_t)cycle);
    for (int dx = 0; dx < max_w && (x_start + dx) < (int)OLED_WIDTH; ++dx) {
        int sx = (dx + off) % cycle;
        if (sx >= text_w) {
            st->fb[page][x_start + dx] = 0u;
        } else {
            int ch_idx = sx / 6;
            int col = sx % 6;
            if (col == 5) {
                st->fb[page][x_start + dx] = 0u;
            } else {
                uint8_t glyph[5];
                get_glyph_5x7(text[ch_idx], glyph);
                st->fb[page][x_start + dx] = glyph[col];
            }
        }
    }
}

static void oled_draw_text_2x(oled_state_t *st, int x, int y, const char *text) {
    if (!st || !text) return;
    int cur = x;
    while (*text && cur + 10 <= (int)OLED_WIDTH) {
        uint8_t glyph[5];
        get_glyph_5x7(*text++, glyph);
        for (int col = 0; col < 5; ++col) {
            uint8_t bits = glyph[col];
            for (int row = 0; row < 7; ++row) {
                if (bits & (1u << row)) {
                    oled_fill_rect(st, cur + col * 2, y + row * 2, 2, 2, true);
                }
            }
        }
        cur += 12;
    }
}

static const char *filter_short_name(uint8_t filter_idx) {
    static const char *const k_filt_names[7] = {
        "APOD", "FLIN", "SLIN", "FMIN", "SMIN", "HYBR", "BRIK"
    };
    return (filter_idx < 7u) ? k_filt_names[filter_idx] : "FLIN";
}

static void format_rate_short(char *out, size_t cap, uint32_t fs, bool is_dsd) {
    if (is_dsd) {
        unsigned mult = (fs >= 705600u) ? 256u : ((fs >= 352800u) ? 128u : 64u);
        snprintf(out, cap, "DSD%u", mult);
        return;
    }
    unsigned khz = (unsigned)(fs / 1000u);
    unsigned tenths = (unsigned)((fs % 1000u) / 100u);
    if (tenths) snprintf(out, cap, "%u.%uK", khz, tenths);
    else        snprintf(out, cap, "%uK", khz);
}

static void format_fmt_full(char *out, size_t cap, uint32_t fs, bool is_dsd, uint8_t bit_depth) {
    char r[12];
    format_rate_short(r, sizeof(r), fs, is_dsd);
    if (is_dsd) {
        snprintf(out, cap, "%s 1B", r);
    } else {
        uint8_t b = (bit_depth == 16u || bit_depth == 24u || bit_depth == 32u) ? bit_depth : 32u;
        snprintf(out, cap, "PCM %s %uB", r, (unsigned)b);
    }
}

void oled_render_splash(oled_state_t *st, uint8_t fw_ver) {
    if (!st) return;
    oled_clear(st);
    oled_draw_rect(st, 0, 0, 128, 32);
    oled_draw_text_2x(st, 16, 4, "OPENKS01");
    char sub[28];
    snprintf(sub, sizeof(sub), "V%u  ES9038Q2M  DSD", (unsigned)fw_ver);
    oled_draw_text(st, 3u, 7u, sub);
}

void oled_render_vol_overlay(oled_state_t *st, uint8_t vol_pct, bool muted) {
    if (!st) return;
    oled_clear(st);
    char big[16];
    char db_txt[20];
    if (muted || vol_pct == 0u) {
        snprintf(big, sizeof(big), "MUTE");
        snprintf(db_txt, sizeof(db_txt), "-INF DB");
    } else {
        snprintf(big, sizeof(big), "%u%%", (unsigned)vol_pct);
        extern uint8_t ks01_pct_to_atten(uint8_t pct);
        unsigned att = ks01_pct_to_atten(vol_pct);
        if (att > 100u) att = 100u;
        snprintf(db_txt, sizeof(db_txt), "-%u.%uDB", att / 2u, (att & 1u) ? 5u : 0u);
    }
    oled_draw_text_2x(st, 2, 2, big);
    oled_draw_text(st, 0u, 76u, "VOLUME");
    oled_draw_text(st, 1u, 76u, db_txt);
    /* Full-width sleek volume bar at y=21..30 */
    oled_draw_rect(st, 2, 21, 124, 10);
    int fill = (muted ? 0 : (int)vol_pct * 120) / 100;
    if (fill > 120) fill = 120;
    if (fill > 0) oled_fill_rect(st, 4, 23, fill, 6, true);
}

void oled_render_toast(oled_state_t *st, const char *title, const char *detail) {
    if (!st) return;
    oled_clear(st);
    oled_draw_rect(st, 0, 0, 128, 32);
    if (title && title[0]) {
        oled_draw_text(st, 0u, 4u, title);
    }
    oled_fill_rect(st, 2, 10, 124, 1, true);
    if (detail && detail[0]) {
        size_t len = strlen(detail);
        if (len <= 10u) {
            int w = (int)len * 12 - 2;
            int x = (w < 124) ? ((128 - w) / 2) : 4;
            oled_draw_text_2x(st, x, 14, detail);
        } else {
            int w = (int)len * 6;
            int x = (w < 124) ? ((128 - w) / 2) : 4;
            oled_draw_text(st, 2u, (uint8_t)x, detail);
        }
    }
}

void oled_render_menu(
    oled_state_t *st,
    uint8_t item_idx,
    uint8_t item_count,
    const char *label,
    const char *value
) {
    if (!st) return;
    oled_clear(st);
    char hdr[24];
    snprintf(hdr, sizeof(hdr), "MENU %u/%u", (unsigned)(item_idx + 1u), (unsigned)item_count);
    oled_draw_text(st, 0u, 2u, hdr);
    oled_draw_text(st, 0u, 68u, "+/-  B:SET");
    oled_fill_rect(st, 0, 9, 128, 1, true);
    if (label && label[0]) {
        oled_draw_text(st, 1u, 4u, label);
    }
    if (value && value[0]) {
        oled_fill_rect(st, 2, 18, 124, 13, true);
        size_t vlen = strlen(value);
        int vw = (int)vlen * 6;
        int vx = (vw < 120) ? ((128 - vw) / 2) : 4;
        for (size_t i = 0; value[i] && vx + 5 <= 126; ++i) {
            uint8_t g[5];
            get_glyph_5x7(value[i], g);
            for (int c = 0; c < 5; ++c) {
                for (int r = 0; r < 7; ++r) {
                    if (g[c] & (1u << r)) {
                        oled_px(st, vx + c, 21 + r, false);
                    }
                }
            }
            vx += 6;
        }
    }
}

void oled_render_status(
    oled_state_t *st,
    uint32_t sample_rate_hz,
    bool is_dsd,
    uint8_t vol_pct,
    const char *preset_name,
    uint8_t filter_idx
) {
    oled_render_mode(st, OLED_MODE_DASHBOARD, sample_rate_hz, is_dsd, vol_pct, preset_name, filter_idx, NULL);
}

static void oled_draw_text_xy(oled_state_t *st, int x, int y, const char *text) {
    if (!st || !text) return;
    int cx = x;
    while (*text && cx < (int)OLED_WIDTH) {
        uint8_t g[5];
        get_glyph_5x7(*text++, g);
        for (int col = 0; col < 5; ++col) {
            uint8_t bits = g[col];
            int px = cx + col;
            if (px < 0 || px >= (int)OLED_WIDTH) continue;
            for (int row = 0; row < 7; ++row) {
                if (bits & (1u << row)) {
                    int py = y + row;
                    if (py >= 0 && py < (int)OLED_HEIGHT) {
                        oled_px(st, px, py, true);
                    }
                }
            }
        }
        cx += 6;
    }
}

__attribute__((optimize("Os")))
void oled_render_mode(
    oled_state_t *st,
    oled_display_mode_t mode,
    uint32_t sample_rate_hz,
    bool is_dsd,
    uint8_t vol_pct,
    const char *preset_name,
    uint8_t filter_idx,
    const oled_visual_t *vis
) {
    if (!st) return;
    oled_clear(st);

    char rate[12];
    char fmt_full[20];
    uint8_t bd = (vis && (vis->bit_depth == 16u || vis->bit_depth == 24u || vis->bit_depth == 32u))
                     ? vis->bit_depth
                     : 32u;
    format_rate_short(rate, sizeof(rate), sample_rate_hz, is_dsd);
    format_fmt_full(fmt_full, sizeof(fmt_full), sample_rate_hz, is_dsd, bd);
    const char *mode_tag = is_dsd ? "DSD" : "PCM";
    const char *bit_tag  = is_dsd ? "1B" : (bd == 16u ? "16B" : (bd == 24u ? "24B" : "32B"));
    const char *fname = filter_short_name(filter_idx);
    const char *pname = preset_name ? preset_name : "FLAT";

    if (mode == OLED_MODE_VU_METER) {
        if (vis && vis->now_playing && vis->now_playing[0] != '\0') {
            char compact[16];
            snprintf(compact, sizeof(compact), "%s %s", mode_tag, rate);
            oled_draw_text(st, 0u, 1u, is_dsd ? rate : compact);
            uint8_t mx = is_dsd ? 38u : 52u;
            oled_draw_marquee_page(st, 0u, mx, (int)(127u - mx), vis->now_playing, vis->marquee_px);
        } else {
            char hdr[40];
            snprintf(hdr, sizeof(hdr), "%-14.14s %4u%%", fmt_full, (unsigned)vol_pct);
            oled_draw_text(st, 0u, 2u, hdr);
        }
        oled_draw_text(st, 1u, 2u, "L");
        oled_draw_text(st, 2u, 2u, "R");
        int vl = vis ? (int)vis->vu_l : 0;
        int vr = vis ? (int)vis->vu_r : 0;
        int pl = vis ? (int)vis->peak_l : 0;
        int pr = vis ? (int)vis->peak_r : 0;
        int wl = (vl * 112) / 100;
        int wr = (vr * 112) / 100;
        int xl = 12 + (pl * 112) / 100;
        int xr = 12 + (pr * 112) / 100;
        if (xl < 12) xl = 12;
        if (xl > 125) xl = 125;
        if (xr < 12) xr = 12;
        if (xr > 125) xr = 125;
        /* Segmented 3px-on / 1px-gap studio bar style */
        for (int x = 0; x < wl; x += 4) oled_fill_rect(st, 12 + x, 10, (x + 3 <= wl) ? 3 : (wl - x), 5, true);
        for (int x = 0; x < wr; x += 4) oled_fill_rect(st, 12 + x, 18, (x + 3 <= wr) ? 3 : (wr - x), 5, true);
        if (pl > 2 && xl > (12 + wl + 1)) oled_fill_rect(st, xl, 10, 2, 5, true);
        if (pr > 2 && xr > (12 + wr + 1)) oled_fill_rect(st, xr, 18, 2, 5, true);
        /* Scale ticks at bottom y=27..30 */
        for (int t = 0; t <= 4; ++t) {
            int tx = 12 + t * 28;
            oled_fill_rect(st, tx, 27, 1, 3, true);
        }
        oled_draw_text(st, 3u, 16u, "-36  -18  -6  0DB");
        return;
    }

    if (mode == OLED_MODE_SPECTRUM) {
        if (vis && vis->now_playing && vis->now_playing[0] != '\0') {
            char compact[16];
            snprintf(compact, sizeof(compact), "%s %s", mode_tag, rate);
            oled_draw_text(st, 0u, 1u, is_dsd ? rate : compact);
            uint8_t mx = is_dsd ? 38u : 52u;
            oled_draw_marquee_page(st, 0u, mx, (int)(127u - mx), vis->now_playing, vis->marquee_px);
        } else {
            char hdr[40];
            snprintf(hdr, sizeof(hdr), "%-14.14s %4u%%", fmt_full, (unsigned)vol_pct);
            oled_draw_text(st, 0u, 2u, hdr);
        }
        /* 16 sleek 6px bars (8px pitch -> 128px exact), y=9..31 (23px tall) */
        for (uint8_t i = 0; i < OLED_SPEC_BINS; ++i) {
            int h = vis ? (int)vis->spec[i] : 0;
            int pk = vis ? (int)vis->spec_peak[i] : 0;
            if (h > 22) h = 22;
            if (pk > 22) pk = 22;
            int bx = (int)i * 8 + 1;
            if (h > 0) {
                oled_fill_rect(st, bx, 32 - h, 6, h, true);
            }
            if (pk > 1) {
                oled_fill_rect(st, bx, 31 - pk, 6, 1, true);
            }
        }
        return;
    }

    if (mode == OLED_MODE_SCOPE) {
        if (vis && vis->now_playing && vis->now_playing[0] != '\0') {
            char compact[16];
            snprintf(compact, sizeof(compact), "%s %s", mode_tag, rate);
            oled_draw_text(st, 0u, 1u, is_dsd ? rate : compact);
            uint8_t mx = is_dsd ? 38u : 52u;
            oled_draw_marquee_page(st, 0u, mx, (int)(127u - mx), vis->now_playing, vis->marquee_px);
        } else {
            char hdr[40];
            snprintf(hdr, sizeof(hdr), "%-14.14s %4u%%", fmt_full, (unsigned)vol_pct);
            oled_draw_text(st, 0u, 2u, hdr);
        }
        /* Dotted center line at y=20 */
        for (int x = 0; x < 128; x += 6) oled_px(st, x, 20, true);
        if (vis) {
            int prev_y = 20 - (int)vis->scope[0];
            for (int i = 0; i < 64; ++i) {
                int y = 20 - (int)vis->scope[i];
                if (y < 9)  y = 9;
                if (y > 31) y = 31;
                int x0 = i * 2;
                int lo = (y < prev_y) ? y : prev_y;
                int hi = (y > prev_y) ? y : prev_y;
                for (int yy = lo; yy <= hi; ++yy) oled_px(st, x0, yy, true);
                oled_px(st, x0 + 1, y, true);
                prev_y = y;
            }
        }
        return;
    }

    if (mode == OLED_MODE_MINIMAL) {
        char vtxt[10];
        snprintf(vtxt, sizeof(vtxt), "%u%%", (unsigned)vol_pct);
        oled_draw_text_2x(st, 1, 2, rate);
        int vw = (int)strlen(vtxt) * 12 - 2;
        int vx = 127 - vw;
        int rx = 1 + (int)strlen(rate) * 12;
        if (rx + 18 <= vx) {
            uint8_t bx = (uint8_t)((rx + vx - 18) / 2);
            oled_draw_text(st, 0u, bx, mode_tag);
            oled_draw_text(st, 1u, bx, bit_tag);
        }
        oled_draw_text_2x(st, vx, 2, vtxt);
        oled_fill_rect(st, 0, 19, 128, 1, true);
        if (vis && vis->now_playing && vis->now_playing[0] != '\0') {
            oled_draw_marquee_page(st, 3u, 0, 128, vis->now_playing, vis->marquee_px);
        } else {
            char sub[32];
            snprintf(sub, sizeof(sub), "%-14.14s %s", fmt_full, fname);
            oled_draw_text(st, 3u, 2u, sub);
        }
        return;
    }

    if (mode == OLED_MODE_WIDGETS) {
        if (!vis || vis->widget_count == 0u || !vis->widgets) {
            oled_draw_text(st, 1u, 32u, "WIDGET MODE");
            oled_draw_text(st, 2u, 19u, "SETUP IN APP");
            return;
        }
        uint8_t spf = vis->sp_flags;
        for (uint8_t i = 0u; i < vis->widget_count && i < OLED_MAX_WIDGETS; ++i) {
            const oled_widget_t *wd = &vis->widgets[i];
            if (wd->type == 0u || wd->y >= OLED_HEIGHT) continue;
            uint8_t wx = (wd->x < OLED_WIDTH) ? wd->x : 0u;
            int wy = (int)wd->y;
            bool big = (wd->flags & 0x01u) != 0u;
            char txt[24];
            txt[0] = '\0';
            switch (wd->type) {
            case 1: /* Clock */
                if (!vis->clock_synced) {
                    snprintf(txt, sizeof(txt), (wd->flags & 0x02u) ? "--:--:--" : "--:--");
                } else if (wd->flags & 0x02u) {
                    snprintf(txt, sizeof(txt), "%02u:%02u:%02u", (unsigned)vis->clock_h, (unsigned)vis->clock_m, (unsigned)vis->clock_s);
                } else {
                    snprintf(txt, sizeof(txt), "%02u:%02u", (unsigned)vis->clock_h, (unsigned)vis->clock_m);
                }
                break;
            case 2: snprintf(txt, sizeof(txt), "%s", rate); break;
            case 3: snprintf(txt, sizeof(txt), "%s", bit_tag); break;
            case 4: snprintf(txt, sizeof(txt), "%u%%", (unsigned)vol_pct); break;
            case 5:
                if (vis->temp_c > 0) snprintf(txt, sizeof(txt), "%dC", (int)vis->temp_c);
                else snprintf(txt, sizeof(txt), "--C");
                break;
            case 6: snprintf(txt, sizeof(txt), "%.10s", (preset_name && preset_name[0]) ? preset_name : "FLAT"); break;
            case 7: snprintf(txt, sizeof(txt), "%s", fname); break;
            case 8: snprintf(txt, sizeof(txt), "%s", vis->sp_vol_log ? "LOG" : "STD"); break;
            case 9: { /* Mini stereo VU bar (48px wide) */
                int wl = ((int)vis->vu_l * 46) / 100;
                int wr = ((int)vis->vu_r * 46) / 100;
                oled_fill_rect(st, (int)wx, wy + 1, wl, 2, true);
                oled_fill_rect(st, (int)wx, wy + 5, wr, 2, true);
                continue;
            }
            case 10: /* Now Playing marquee */
                if (vis->now_playing && vis->now_playing[0] != '\0') {
                    uint8_t pg = (uint8_t)((wy / 8) < (int)OLED_PAGES ? (wy / 8) : ((int)OLED_PAGES - 1));
                    oled_draw_marquee_page(st, pg, wx, (int)(OLED_WIDTH - wx), vis->now_playing, vis->marquee_px);
                }
                continue;
            case 11: snprintf(txt, sizeof(txt), "EQ:%s", (spf & 0x01u) ? "ON" : "OFF"); break;
            case 12: snprintf(txt, sizeof(txt), "%s", mode_tag); break;
            case 13: { /* Compact Signal Path pedal chain */
                bool on6[6] = {
                    (spf & 0x80u) != 0u,
                    !is_dsd && ((spf & 0x01u) != 0u),
                    !is_dsd && ((spf & 0x02u) != 0u),
                    !is_dsd && ((spf & 0x04u) != 0u),
                    !is_dsd && ((spf & 0x10u) != 0u),
                    true
                };
                const char *short_l[6] = { "I", "E", "W", "C", "S", "D" };
                for (int k = 0; k < 6; ++k) {
                    int bx = (int)wx + k * 12;
                    if (bx + 10 > (int)OLED_WIDTH) break;
                    if (on6[k]) {
                        oled_fill_rect(st, bx, wy, 9, 8, true);
                    } else {
                        oled_draw_rect(st, bx, wy, 9, 8);
                    }
                    uint8_t g[5];
                    get_glyph_5x7(short_l[k][0], g);
                    for (int col = 0; col < 5; ++col) {
                        uint8_t bits = g[col];
                        for (int row = 0; row < 7; ++row) {
                            if (bits & (1u << row)) {
                                oled_px(st, bx + 2 + col, wy + row, !on6[k]);
                            }
                        }
                    }
                    if (k < 5 && bx + 11 < (int)OLED_WIDTH) {
                        oled_px(st, bx + 10, wy + 3, true);
                    }
                }
                continue;
            }
            default: continue;
            }
            if (txt[0] != '\0') {
                if (big) {
                    int by = (wy > (int)(OLED_HEIGHT - 14u)) ? (int)(OLED_HEIGHT - 14u) : wy;
                    oled_draw_text_2x(st, (int)wx, by, txt);
                } else {
                    int sy = (wy > (int)(OLED_HEIGHT - 7u)) ? (int)(OLED_HEIGHT - 7u) : wy;
                    oled_draw_text_xy(st, (int)wx, sy, txt);
                }
            }
        }
        return;
    }

    if (mode == OLED_MODE_SIGNAL_PATH) {
        char hdr[40];
        if (vis && vis->temp_c > -40 && vis->temp_c < 125) {
            snprintf(hdr, sizeof(hdr), "%-13.13s %2dC %3u%%", fmt_full, (int)vis->temp_c, (unsigned)vol_pct);
        } else {
            snprintf(hdr, sizeof(hdr), "%-14.14s %4u%%", fmt_full, (unsigned)vol_pct);
        }
        oled_draw_text(st, 0u, 2u, hdr);

        /* Guitar-pedal mini chain: 6 blocks (18x12) + 5 arrows across 128 px exact */
        uint8_t fl = vis ? vis->sp_flags : 0u;
        bool is_on[6] = {
            (fl & 0x80u) != 0u,                     /* IN streaming */
            !is_dsd && ((fl & 0x02u) != 0u),        /* WD width */
            !is_dsd && ((fl & 0x01u) != 0u),        /* EQ */
            !is_dsd && ((fl & 0x04u) != 0u),        /* CF crossfeed / spatial */
            !is_dsd && ((fl & 0x50u) != 0u),        /* DY dynamics / SC soft clip */
            true                                    /* DA DAC out */
        };
        uint8_t dm = vis ? vis->sp_dyn_mask : 0u;
        const char *dyn_lbl = "DY";
        if (dm == 0x01u) dyn_lbl = "CP";
        else if (dm == 0x02u) dyn_lbl = "CL";
        else if (dm == 0x04u) dyn_lbl = "DQ";
        else if (dm == 0x08u) dyn_lbl = "SC";
        const char *labels[6] = { "IN", "WD", "EQ", "CF", dyn_lbl, "DA" };
        for (int i = 0; i < 6; ++i) {
            int bx = i * 22;
            if (is_on[i]) {
                oled_fill_rect(st, bx, 10, 18, 12, true);
            } else {
                oled_draw_rect(st, bx, 10, 18, 12);
            }
            for (int c = 0; c < 2; ++c) {
                uint8_t g[5];
                get_glyph_5x7(labels[i][c], g);
                for (int col = 0; col < 5; ++col) {
                    uint8_t bits = g[col];
                    for (int row = 0; row < 7; ++row) {
                        if (bits & (1u << row)) {
                            oled_px(st, bx + 3 + c * 6 + col, 12 + row, !is_on[i]);
                        }
                    }
                }
            }
            if (i < 5) {
                int ax = bx + 19;
                oled_px(st, ax, 15, true);
                oled_px(st, ax + 1, 16, true);
                oled_px(st, ax, 17, true);
            }
        }

        char sub[128];
        const char *curve = (vis && vis->sp_vol_log) ? "LOG" : "STD";
        const char *pn = (preset_name && preset_name[0]) ? preset_name : "FLAT";
        const char *eq_s = (fl & 0x01u) ? "ON" : "OFF";
        const char *wd_s = (fl & 0x02u) ? "ON" : "OFF";
        const char *cf_s = (fl & 0x04u) ? "ON" : "OFF";
        const char *ld_s = (fl & 0x08u) ? "ON" : "OFF";
        const char *sc_s = (fl & 0x10u) ? "ON" : "OFF";
        const char *ah_s = (fl & 0x20u) ? "ON" : "OFF";
        if (vis && vis->temp_c > 0) {
            snprintf(sub, sizeof(sub), "%s | %s | EQ:%s WD:%s CF:%s LD:%s SC:%s AH:%s | %s | %dC",
                pn, fname, eq_s, wd_s, cf_s, ld_s, sc_s, ah_s, curve, (int)vis->temp_c);
        } else {
            snprintf(sub, sizeof(sub), "%s | %s | EQ:%s WD:%s CF:%s LD:%s SC:%s AH:%s | %s",
                pn, fname, eq_s, wd_s, cf_s, ld_s, sc_s, ah_s, curve);
        }
        oled_draw_marquee_page(st, 3u, 0u, 128, sub, vis ? vis->marquee_px : 0u);
        return;
    }

    if (mode == OLED_MODE_CUSTOM_ART) {
        if (vis && vis->custom_art_frame) {
            memcpy(st->fb, vis->custom_art_frame, OLED_ART_FRAME_BYTES);
        } else {
            oled_draw_text(st, 1u, 34u, "CUSTOM ART");
            oled_draw_text(st, 2u, 25u, "UPLOAD IN APP");
        }
        return;
    }

    if (mode == OLED_MODE_EQ_CURVE) {
        char hdr[40];
        snprintf(hdr, sizeof(hdr), "%-14.14s %s", fmt_full, fname);
        oled_draw_text(st, 0u, 2u, hdr);
        /* Dotted 0 dB baseline at y=20 */
        for (int x = 0; x < 128; x += 4) oled_px(st, x, 20, true);
        if (vis) {
            int prev_y = 20 - (int)vis->eq_curve[0];
            for (int x = 0; x < (int)OLED_WIDTH; ++x) {
                int y = 20 - (int)vis->eq_curve[x];
                if (y < 9) y = 9;
                if (y > 31) y = 31;
                int y0 = (y < prev_y) ? y : prev_y;
                int y1 = (y > prev_y) ? y : prev_y;
                for (int yy = y0; yy <= y1; ++yy) {
                    oled_px(st, x, yy, true);
                    if (yy + 1 <= 31) oled_px(st, x, yy + 1, true);
                }
                prev_y = y;
            }
        }
        return;
    }

    /* Mode 0: Audiophile Dashboard (2x Rate + PCM/32B badge + 2x Vol + Mini Stereo VU) */
    oled_draw_text_2x(st, 1, 0, rate);
    char vol_big[8];
    snprintf(vol_big, sizeof(vol_big), "%u%%", (unsigned)vol_pct);
    int vx = (vol_pct >= 100u) ? 79 : ((vol_pct >= 10u) ? 91 : 103);
    int rx = 1 + (int)strlen(rate) * 12;
    if (rx + 18 <= vx) {
        uint8_t bx = (uint8_t)((rx + vx - 18) / 2);
        oled_draw_text(st, 0u, bx, mode_tag);
        oled_draw_text(st, 1u, bx, bit_tag);
    }
    oled_draw_text_2x(st, vx, 0, vol_big);

    /* Thin mini L/R stereo VU bars at y=16..21 */
    int vl = vis ? ((int)vis->vu_l * 124) / 100 : 0;
    int vr = vis ? ((int)vis->vu_r * 124) / 100 : 0;
    if (vl > 0) oled_fill_rect(st, 2, 16, vl, 2, true);
    if (vr > 0) oled_fill_rect(st, 2, 19, vr, 2, true);

    if (vis && vis->now_playing && vis->now_playing[0] != '\0') {
        oled_draw_marquee_page(st, 3u, 1, 126, vis->now_playing, vis->marquee_px);
    } else {
        char bot[40];
        if (vis && vis->temp_c > 0) {
            snprintf(bot, sizeof(bot), "%-10.10s %s %2d^C", pname, fname, (int)vis->temp_c);
        } else {
            snprintf(bot, sizeof(bot), "%-11.11s %s %s", pname, fname, bit_tag);
        }
        oled_draw_text(st, 3u, 1u, bot);
    }
}

int oled_flush_page(const oled_state_t *st, const ks01_i2c_ops_t *i2c, uint8_t page) {
    if (!st || !i2c || page >= OLED_PAGES) return -1;
    for (int attempt = 0; attempt < 2; ++attempt) {
        int rc = oled_cmd(i2c, (uint8_t)(0xB0u | page));
        if (rc != 0) continue;
        rc = oled_cmd(i2c, 0x00u);
        if (rc != 0) continue;
        rc = oled_cmd(i2c, 0x10u);
        if (rc != 0) continue;
        if (i2c->write_burst) {
            rc = i2c->write_burst(KS01_I2C_ADDR_SSD1306, 0x40u, st->fb[page], OLED_WIDTH, i2c->ctx);
            if (rc != 0) continue;
        }
        return 0;
    }
    return -1;
}

int oled_flush_burst(const oled_state_t *st, const ks01_i2c_ops_t *i2c) {
    if (!st || !i2c) return -1;
    for (uint8_t page = 0; page < OLED_PAGES; ++page) {
        int rc = oled_flush_page(st, i2c, page);
        if (rc != 0) return rc;
    }
    return 0;
}
