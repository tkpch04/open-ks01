// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "audio_clock_dma.h"
#include "es9038q2m.h"
#include "flash_config.h"
#include "flexio2_audio.h"
#include "flexspi_nor.h"
#include "hid_protocol.h"
#include "oled_ssd1306.h"
#include "peq_dsp.h"
#include "safety_boot.h"
#include "sdp_recovery.h"
#include "usb_descriptors.h"
#include "usb_ks01.h"

#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

typedef struct {
    uint8_t last_addr;
    uint8_t regs[256];
    int     write_count;
    int     burst_count;
} mock_i2c_t;

static int mock_write_reg(uint8_t addr7, uint8_t reg, uint8_t val, void *ctx) {
    mock_i2c_t *m = (mock_i2c_t *)ctx;
    m->last_addr = addr7;
    m->regs[reg] = val;
    m->write_count++;
    return 0;
}

static int mock_read_reg(uint8_t addr7, uint8_t reg, uint8_t *val, void *ctx) {
    mock_i2c_t *m = (mock_i2c_t *)ctx;
    (void)addr7;
    *val = m->regs[reg];
    return 0;
}

static int mock_write_burst(uint8_t addr7, uint8_t ctrl, const uint8_t *data, uint16_t len, void *ctx) {
    mock_i2c_t *m = (mock_i2c_t *)ctx;
    (void)ctrl; (void)data; (void)len;
    m->last_addr = addr7;
    m->burst_count++;
    return 0;
}

static double measure_sine_gain_db(peq_engine_t *peq, double freq_hz, int ch) {
    const size_t frames = 4096;
    float buf[4096 * 2];
    const double fs = (double)peq->sample_rate_hz;
    for (size_t i = 0; i < frames; ++i) {
        float s = (float)(0.25 * sin(2.0 * M_PI * freq_hz * (double)i / fs));
        buf[i * 2] = s;
        buf[i * 2 + 1] = s;
    }
    peq_reset_state(peq);
    peq_process_stereo_f32(peq, buf, frames);

    double sum_sq = 0.0;
    for (size_t i = frames / 2; i < frames; ++i) {
        double v = (double)buf[i * 2 + (size_t)ch];
        sum_sq += v * v;
    }
    double out_rms = sqrt(sum_sq / (double)(frames / 2));
    double in_rms = 0.25 / sqrt(2.0);
    return 20.0 * log10(out_rms / in_rms);
}

static void test_peq_dsp_and_limiter(void) {
    peq_engine_t peq;
    peq_init(&peq, 48000u);
    peq_load_preset_flat(&peq);

    /* Peak -6.0 dB at 8000 Hz, Q=2.5 */
    peq_set_band(&peq, 8, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 8000.0f, -6.0f, 2.5f });
    double g_1k = measure_sine_gain_db(&peq, 1000.0, 0);
    double g_8k = measure_sine_gain_db(&peq, 8000.0, 0);
    printf("PEQ test: 1kHz=%.2f dB, 8kHz=%.2f dB\n", g_1k, g_8k);
    assert(fabs(g_1k) < 0.25);
    assert(fabs(g_8k - (-6.0)) < 0.25);

    /* Independent L/R band: boost L-only at 1 kHz, R stays flat */
    peq_load_preset_flat(&peq);
    peq_set_band(&peq, 12, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_LEFT, 1000.0f, 4.0f, 1.4f });
    double gl_lr = measure_sine_gain_db(&peq, 1000.0, 0);
    double gr_lr = measure_sine_gain_db(&peq, 1000.0, 1);
    assert(fabs(gl_lr - 4.0) < 0.25 && fabs(gr_lr) < 0.15);

    /* M/S Stereo Width: 0% collapses L-only tone smoothly to equal L/R mono */
    peq_load_preset_flat(&peq);
    peq_set_width_and_loudness(&peq, 0u, 0u);
    float mono[4] = { 0.8f, 0.0f, 0.4f, -0.4f };
    peq_reset_state(&peq);
    peq_process_stereo_f32(&peq, mono, 2);
    assert(fabsf(mono[0] - 0.4f) < 0.01f && fabsf(mono[1] - 0.4f) < 0.01f);
    assert(fabsf(mono[2]) < 0.01f && fabsf(mono[3]) < 0.01f);

    /* Verify Width glide is smooth (no hard jump on first sample) */
    peq_set_width_and_loudness(&peq, 100u, 0u);
    assert(peq.width_smooth_rem > 0u);
    float glide[4] = { 1.0f, -1.0f, 1.0f, -1.0f };
    peq_process_stereo_f32(&peq, glide, 2);
    assert(fabsf(glide[0]) < 0.05f && peq.width_smooth_rem > 0u);

    /* Width=0% (Mono) MUST preserve L/R Balance & independent L/R panning */
    peq_load_preset_flat(&peq);
    peq_set_width_and_loudness(&peq, 0u, 0u);
    peq_set_balance_and_limiter(&peq, -30.0f, true);
    peq_reset_state(&peq);
    float pan_mono[2] = { 0.8f, 0.2f };
    peq_process_stereo_f32(&peq, pan_mono, 1);
    assert(fabsf(pan_mono[0] - 0.5f) < 0.01f && fabsf(pan_mono[1]) < 0.001f);

    /* Dynamic ISO 226 Loudness: zero at max vol (atten=0), bass+treble lift at -30 dB (atten=60) */
    peq_load_preset_flat(&peq);
    peq_set_width_and_loudness(&peq, 100u, 100u);
    peq_update_loudness_atten(&peq, 0u);
    peq_loudness_step(&peq);
    assert(fabs(measure_sine_gain_db(&peq, 60.0, 0)) < 0.1);
    peq_update_loudness_atten(&peq, 60u);
    peq_loudness_step(&peq);
    double loud_bass = measure_sine_gain_db(&peq, 50.0, 0);
    double loud_mid  = measure_sine_gain_db(&peq, 1000.0, 0);
    double loud_high = measure_sine_gain_db(&peq, 12000.0, 0);
    assert(loud_bass > loud_mid + 3.0 && loud_high > loud_mid + 1.0);
    peq_set_width_and_loudness(&peq, 100u, 0u);
    peq_loudness_step(&peq);

    /* Channel balance +3.0 dB attenuates Left by 3 dB, leaves Right untouched */
    peq_load_preset_flat(&peq);
    peq_set_balance_and_limiter(&peq, 3.0f, true);
    double gl = measure_sine_gain_db(&peq, 1000.0, 0);
    double gr = measure_sine_gain_db(&peq, 1000.0, 1);
    assert(fabs(gl - (-3.0)) < 0.15 && fabs(gr) < 0.15);

    /* Soft-clip limiter smoothly compresses overdrive without exceeding 1.0 */
    peq_set_balance_and_limiter(&peq, 0.0f, true);
    peq_set_preamp(&peq, 3.0f, true);
    peq_reset_state(&peq);
    float hot[4] = { 0.72f, -0.72f, 0.95f, -0.95f };
    peq_process_stereo_f32(&peq, hot, 2);
    assert(hot[0] > 0.96f && hot[0] < 1.0f);
    assert(hot[1] < -0.96f && hot[1] > -1.0f);
    assert(hot[2] <= 1.0f && hot[3] >= -1.0f);

    /* DSD bypass leaves samples bit-exact */
    peq.dsd_bypass = true;
    float s[4] = { 0.5f, -0.5f, 0.25f, -0.25f };
    peq_process_stereo_f32(&peq, s, 2);
    assert(s[0] == 0.5f && s[1] == -0.5f);
}

static void test_dac_oled_and_config(void) {
    mock_i2c_t mock = {0};
    mock.regs[0x40] = 0x90u;
    ks01_i2c_ops_t ops = { mock_write_reg, mock_read_reg, mock_write_burst, &mock };

    uint8_t id = 0;
    assert(es9038_probe(&ops, &id) == 0 && id == 0x90u);
    assert(es9038_init_default(&ops) == 0);
    assert(mock.regs[0x01] == 0x80u && mock.regs[0x02] == 0x34u && (mock.regs[0x0E] & 0x80u) != 0u);

    assert(es9038_set_filter(&ops, ES9038_FILTER_SLOW_LINEAR) == 0);
    assert(mock.regs[0x07] == 0x20u);
    assert(es9038_set_dpll_bandwidth(&ops, 7u) == 0 && mock.regs[0x0C] == 0x77u);
    assert(es9038_set_anti_standby(&ops, true) == 0 && mock.regs[0x04] == 0x00u);
    assert(es9038_soft_ramp_volume(&ops, 0x40u, 0x20u) == 0 && mock.regs[0x0F] == 0x20u);

    oled_state_t oled;
    assert(oled_init(&oled, &ops) == 0);
    assert(oled_set_flip_180(&oled, &ops, true) == 0 && oled.flip_180);
    oled_render_status(&oled, 192000u, false, 35u, "Warm Harman", 1u);
    int non_zero = 0;
    for (size_t p = 0; p < OLED_PAGES; ++p)
        for (size_t x = 0; x < OLED_WIDTH; ++x)
            if (oled.fb[p][x] != 0) non_zero++;
    assert(non_zero > 50);

    ks01_flash_config_t cfg;
    assert(sizeof(cfg) <= KS01_NOR_SECTOR_SIZE);
    printf("Flash config v3 size: %u / %u bytes\n", (unsigned)sizeof(cfg), (unsigned)KS01_NOR_SECTOR_SIZE);
    ks01_cfg_load_defaults(&cfg);
    assert(ks01_cfg_validate(&cfg));
    cfg.max_vol_pct ^= 0xFFu;
    assert(!ks01_cfg_validate(&cfg));

    /* Verify OLED menu renders cleanly */
    oled_render_menu(&oled, 0u, 12u, "PRESET SLOT", "1: Flat Ref");
    int menu_px = 0;
    for (size_t p = 0; p < OLED_PAGES; ++p)
        for (size_t x = 0; x < OLED_WIDTH; ++x)
            if (oled.fb[p][x] != 0) menu_px++;
    assert(menu_px > 200);

    /* Verify v2 -> v3 flash config migration preserves user slot & settings */
    typedef struct { uint32_t t; float f, g, q; } b2_t;
    typedef struct { char name[16]; float pre, bal; uint8_t sc, hr, xf, res; b2_t b[10]; } s2_t;
    typedef struct {
        uint32_t magic; uint16_t ver; uint16_t len; uint32_t crc;
        uint8_t active, peq, filt, dpll; int16_t c2, c3;
        uint8_t anti, vmode, maxv, startv, ramp, oen, oto, obr, oflip, omode, omq, res;
        ks01_button_map_t btn;
        s2_t slots[4];
    } cfg2_t;
    cfg2_t old = {0};
    old.magic = KS01_CFG_MAGIC; old.ver = 2u; old.len = (uint16_t)sizeof(old);
    old.active = 2u; old.peq = 1u; old.filt = 3u; old.dpll = 6u; old.maxv = 90u; old.startv = 30u;
    old.obr = 200u; old.oen = 1u;
    strncpy(old.slots[2].name, "MyV2Slot", 15);
    old.slots[2].pre = -3.0f;
    old.slots[2].b[0] = (b2_t){ PEQ_BAND_LOWSHELF, 90.0f, 3.5f, 0.71f };
    old.crc = ks01_cfg_crc32((const uint8_t *)&old, sizeof(old));
    ks01_flash_config_t migrated;
    assert(ks01_cfg_try_migrate_v2((const uint8_t *)&old, sizeof(old), &migrated));
    assert(ks01_cfg_validate(&migrated));
    assert(migrated.active_slot == 2u && migrated.dac_filter == 3u && migrated.max_vol_pct == 90u);
    assert(strcmp(migrated.slots[2].name, "MyV2Slot") == 0);
    assert(migrated.slots[2].preamp_x10 == -30);
    peq_band_cfg_t ub = ks01_band_unpack(migrated.slots[2].bands[0]);
    assert(ub.type == PEQ_BAND_LOWSHELF && fabs(ub.freq_hz - 90.0f) < 1.0f && fabs(ub.gain_db - 3.5f) < 0.2f);
}

static void test_safety_boot_and_hid(void) {
    /* 3 consecutive crashes trigger automatic recovery boot mode */
    ks01_safety_mark_healthy();
    ks01_safety_record_fault();
    ks01_safety_record_fault();
    ks01_safety_record_fault();
    assert(ks01_safety_check_boot() == KS01_BOOT_RECOVERY_FAULT_LOOP);
    assert(ks01_safety_check_boot() == KS01_BOOT_NORMAL);

    mock_i2c_t mock = {0};
    ks01_i2c_ops_t ops = { mock_write_reg, mock_read_reg, mock_write_burst, &mock };
    ks01_device_state_t dev;
    ks01_device_init_state(&dev, &ops);

    uint8_t req[KS01_HID_PAYLOAD_LEN] = {0};
    uint8_t resp[KS01_HID_PAYLOAD_LEN] = {0};

    /* Switch to Preset Slot 6 (Studio Neutral) */
    req[0] = HID_CMD_SWITCH_PRESET_SLOT;
    req[1] = 6u;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0 && dev.cfg.active_slot == 6u);

    /* Rename slot 6 and read back via GET_EXT_STATUS */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_SET_SLOT_NAME;
    req[1] = 6u;
    memcpy(&req[2], "HD600 Ref", 9);
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_GET_EXT_STATUS;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    assert(resp[2] == KS01_FW_VERSION && resp[3] == 8u && resp[4] == 16u);
    assert(strcmp((const char *)&resp[16], "HD600 Ref") == 0);

    /* Extended DSP: Width 140%, Loudness 50%, Auto Rate Profile ON */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_SET_EXT_DSP;
    req[1] = 140u; req[2] = 50u; req[3] = 1u;
    req[4] = 0u; req[5] = 1u; req[6] = 2u;
    req[7] = 6u; req[8] = 4u; req[9] = 2u;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    assert(dev.cfg.stereo_width_pct == 140u && dev.cfg.loudness_pct == 50u && dev.cfg.rate_profile_en == 1u);
    dev.sample_rate_hz = 384000u;
    ks01_device_apply_rate_profile(&dev);
    assert(dev.cfg.dac_filter == 2u && dev.cfg.dpll_bandwidth == 2u);

    /* Per-band channel target (band 15, Right only) */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_SET_PEQ_BAND;
    req[1] = 15u; req[2] = PEQ_BAND_PEAK;
    req[3] = 0x88; req[4] = 0x13; /* 5000 Hz */
    req[5] = 0x1E; req[6] = 0x00; /* +3.0 dB */
    req[7] = 0xC8; req[8] = 0x00; /* Q=2.00 */
    req[9] = PEQ_CH_RIGHT;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_GET_PEQ_BAND;
    req[1] = 15u;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0 && resp[10] == PEQ_CH_RIGHT);

    /* Switch back to Slot 1 for remaining checks */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_SWITCH_PRESET_SLOT;
    req[1] = 1u;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0 && dev.cfg.active_slot == 1u);

    /* Custom button map (all 8 gestures) */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_SET_BUTTON_MAP;
    req[1] = BTN_ACT_VOL_UP; req[2] = BTN_ACT_CYCLE_PRESET; req[3] = BTN_ACT_MUTE_TOGGLE;
    req[4] = BTN_ACT_VOL_DOWN; req[5] = BTN_ACT_PREV_TRACK; req[6] = BTN_ACT_OLED_TOGGLE;
    req[7] = BTN_ACT_CYCLE_OLED_MODE; req[8] = BTN_ACT_TOGGLE_PEQ;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    assert(dev.cfg.buttons.vol_up_double == BTN_ACT_CYCLE_PRESET);
    assert(dev.cfg.buttons.both_short == BTN_ACT_CYCLE_OLED_MODE);
    assert(dev.cfg.buttons.both_long == BTN_ACT_TOGGLE_PEQ);

    /* Save to flash seals valid CRC32 */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_SAVE_TO_FLASH;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0 && ks01_cfg_validate(&dev.cfg));

    /* REBOOT_BOOTLOADER sets SNVS host flag */
    memset(req, 0, sizeof(req));
    req[0] = HID_CMD_REBOOT_BOOTLOADER;
    req[1] = 0xDE; req[2] = 0xAD; req[3] = 0xBE; req[4] = 0xEF;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0 && dev.reboot_requested);
    assert(ks01_safety_check_boot() == KS01_BOOT_RECOVERY_HOST_CMD);
    assert(g_openks01_dev_desc[0] == 18 && g_openks01_hid_report_desc[0] == 0x06);
}

static void test_audio_pll_and_dma(void) {
    audio_pll4_params_t p44 = audio_calc_pll4(44100u);
    audio_pll4_params_t p96 = audio_calc_pll4(96000u);
    audio_pll4_params_t p192 = audio_calc_pll4(192000u);
    audio_pll4_params_t p384 = audio_calc_pll4(384000u);
    assert(p44.flexio2_root_hz == 22579200u);
    assert(p96.flexio2_root_hz == 24576000u);
    assert(p192.flexio2_root_hz == 49152000u);
    assert(p384.flexio2_root_hz == 98304000u);

    audio_dma_engine_t eng;
    audio_dma_init(&eng, 48000u);
    int32_t stereo[8] = { 100, -100, 200, -200, 300, -300, 400, -400 };
    assert(audio_dma_push_stereo_i32(&eng, stereo, 4u) == 4u);
    assert(audio_dma_buffered_frames(&eng) == 4u);

    /* While priming (< prime_frames), DMA outputs clean silence without draining ring */
    audio_dma_fill_half(&eng, 0u);
    assert(eng.priming == 1u);
    assert(eng.dma_buf[0] == 0 && eng.dma_buf[1] == 0);
    assert(audio_dma_buffered_frames(&eng) == 4u);

    /* Once primed, first 4 stereo pairs match and remaining pairs are clean zero underrun + re-prime */
    eng.priming = 0u;
    audio_dma_fill_half(&eng, 0u);
    assert(eng.dma_buf[0] == 100 && eng.dma_buf[1] == -100);
    assert(eng.dma_buf[6] == 400 && eng.dma_buf[7] == -400);
    /* Micro-fade anti-pop: decays smoothly from last sample toward 0 instead of hard-stepping */
    assert(eng.dma_buf[8] > 0 && eng.dma_buf[8] < 400);
    assert(eng.dma_buf[9] < 0 && eng.dma_buf[9] > -400);
    assert(eng.dma_buf[(AUDIO_DMA_HALF - 1u) * 2u] == 0);
    assert(eng.dma_buf[(AUDIO_DMA_HALF - 1u) * 2u + 1u] == 0);
    assert(eng.underrun_count == (AUDIO_DMA_HALF - 4u));
    assert(eng.priming == 1u);
}

static void test_sdp_recovery_protocol(void) {
    static uint8_t mock_ram[4096];
    memset(mock_ram, 0, sizeof(mock_ram));

    sdp_state_t sdp;
    sdp_init(&sdp);
    sdp.host_ram_override = mock_ram;
    sdp.host_ram_base = SDP_DTCM_START;
    sdp.host_ram_size = sizeof(mock_ram);

    sdp_reply_t rep;
    uint8_t cmd[16] = {0};

    /* 1. ERROR_STATUS (0x0505) returns HAB_OPEN + 0xF0F0F0F0 */
    cmd[0] = 0x05; cmd[1] = 0x05;
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0);
    assert(rep.send_rep3 && rep.send_rep4);
    assert(rep.rep3[0] == 0x56 && rep.rep3[1] == 0x78 && rep.rep3[2] == 0x78 && rep.rep3[3] == 0x56);
    assert(rep.rep4[0] == 0xF0 && rep.rep4[1] == 0xF0 && rep.rep4[2] == 0xF0 && rep.rep4[3] == 0xF0);

    /* 2. WRITE_FILE (0x0404) 32-byte NXP IVT to 0x20000400 */
    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0x04; cmd[1] = 0x04;
    cmd[2] = 0x20; cmd[3] = 0x00; cmd[4] = 0x04; cmd[5] = 0x00; /* addr = 0x20000400 */
    cmd[10] = 32; /* count = 32 bytes */
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0 && sdp.rx_file_active);

    uint8_t ivt[32] = {0};
    ivt[0] = 0xD1; ivt[1] = 0x00; ivt[2] = 0x20; ivt[3] = 0x40; /* IVT header 0x402000D1 */
    ivt[4] = 0x01; ivt[5] = 0x08; ivt[6] = 0x00; ivt[7] = 0x20; /* entry = 0x20000801 */
    assert(sdp_handle_hid_report(&sdp, 2u, ivt, 32u, &rep) == 0);
    assert(!sdp.rx_file_active && rep.send_rep4 && rep.rep4[0] == 0x88);

    /* 3. JUMP_ADDRESS (0x0B0B) validates IVT and queues jump to 0x20000801 */
    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0x0B; cmd[1] = 0x0B;
    cmd[2] = 0x20; cmd[3] = 0x00; cmd[4] = 0x04; cmd[5] = 0x00;
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0);
    assert(sdp.jump_pending && sdp.jump_entry_addr == 0x20000801u);

    /* 4. Rejects JUMP_ADDRESS to invalid IVT */
    cmd[4] = 0x00; /* 0x20000000 has zeroed IVT */
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) != 0);

    /* 5. Official USBADC_UpdateTool.exe FlexSPI NOR sequence (0x15A0/A2/A3/A5/A6/0C0C) */
    flexspi_nor_mock_reset();
    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0xA0; cmd[1] = 0x15; /* 0x15A0 Init + Flash ID */
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0);
    assert(rep.send_rep3 && rep.send_rep4 && rep.rep4[4] == 0xEF && rep.rep4[5] == 0x11);

    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0xA3; cmd[1] = 0x15; /* 0x15A3 Erase sector 0x2000 */
    cmd[4] = 0x20; cmd[5] = 0x00;
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0 && rep.rep4[0] == 0);

    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0xA5; cmd[1] = 0x15; /* 0x15A5 Write 4096 bytes at 0x2000 */
    cmd[4] = 0x20; cmd[5] = 0x00;
    cmd[9] = 0x10; cmd[10] = 0x00;
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0 && sdp.rx_to_nor);
    uint8_t page1k[1024];
    for (int p = 0; p < 4; ++p) {
        memset(page1k, (uint8_t)(0x40 + p), sizeof(page1k));
        assert(sdp_handle_hid_report(&sdp, 2u, page1k, 1024u, &rep) == 0);
    }
    assert(!sdp.rx_file_active && rep.send_rep3 && rep.send_rep4 && rep.rep4[0] == 0);

    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0xA6; cmd[1] = 0x15; /* 0x15A6 Read 128 bytes back from 0x2000 */
    cmd[4] = 0x20; cmd[5] = 0x00;
    cmd[10] = 128;
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0 && rep.stream_nor_rep4);
    uint8_t rd64[64];
    assert(sdp_next_nor_chunk(&sdp, rd64) && rd64[0] == 0x40 && rd64[63] == 0x40);
    assert(sdp_next_nor_chunk(&sdp, rd64) && rd64[0] == 0x40);
    assert(!sdp_next_nor_chunk(&sdp, rd64));

    memset(cmd, 0, sizeof(cmd));
    cmd[0] = 0x0C; cmd[1] = 0x0C; /* 0x0C0C SKIP_DCD_HEADER -> 0x900DD009 */
    assert(sdp_handle_hid_report(&sdp, 1u, cmd, 16u, &rep) == 0 && !sdp.reset_pending);
    assert(rep.rep4[0] == 0x09 && rep.rep4[1] == 0xD0 && rep.rep4[2] == 0x0D && rep.rep4[3] == 0x90);
}

static void test_dsp_load_permille_and_hid(void) {
    /* 48 kHz, 6 frames -> budget = 49,500 cycles; 4,950 cycles = 100 permille (10.0%) */
    assert(ks01_dsp_cycles_to_permille(4950u, 6u, 48000u) == 100u);
    /* 384 kHz, 48 frames -> budget = 49,500 cycles; 24,750 cycles = 500 permille (50.0%) */
    assert(ks01_dsp_cycles_to_permille(24750u, 48u, 384000u) == 500u);
    /* 768 kHz, 96 frames -> budget = 49,500 cycles; 39,600 cycles = 800 permille (80.0%) */
    assert(ks01_dsp_cycles_to_permille(39600u, 96u, 768000u) == 800u);
    assert(ks01_dsp_cycles_to_permille(1000u, 0u, 48000u) == 0u);
    assert(ks01_cycles_to_us_sat(39600u) == 100u);
    assert(ks01_cycles_to_us_sat(0xFFFFFFFFu) == 65535u);

    ks01_device_state_t dev;
    ks01_device_init_state(&dev, NULL);
    dev.dsp_load_valid = true;
    dev.dsp_load_avg_q4 = 123u << 4; /* 12.3% */
    dev.dsp_load_peak_pm = 456u;     /* 45.6% */
    dev.dsp_load_peak_frames = 48u;
    dev.max_audio_gap_us = 2345u;
    dev.max_tud_task_us = 180u;
    dev.max_hid_cb_us = 75u;
    dev.max_main_other_us = 410u;

    uint8_t req[KS01_HID_PAYLOAD_LEN] = { HID_CMD_GET_EXT_STATUS };
    uint8_t resp[KS01_HID_PAYLOAD_LEN] = { 0 };
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    assert((resp[5] & KS01_CAP_DSP_LOAD) != 0u);
    assert((resp[5] & KS01_CAP_TIMING) != 0u);
    uint16_t avg_pm = (uint16_t)(resp[32] | ((uint16_t)resp[33] << 8));
    uint16_t peak_pm = (uint16_t)(resp[34] | ((uint16_t)resp[35] << 8));
    assert(avg_pm == 123u);
    assert(peak_pm == 456u);
    assert((uint16_t)(resp[36] | ((uint16_t)resp[37] << 8)) == 2345u);
    assert((uint16_t)(resp[38] | ((uint16_t)resp[39] << 8)) == 180u);
    assert((uint16_t)(resp[40] | ((uint16_t)resp[41] << 8)) == 75u);
    assert((uint16_t)(resp[42] | ((uint16_t)resp[43] << 8)) == 410u);
    assert((uint16_t)(resp[44] | ((uint16_t)resp[45] << 8)) == 48u);
    /* Peak and timing counters reset to 0 on read */
    assert(dev.dsp_load_peak_pm == 0u);
    assert(dev.dsp_load_peak_frames == 0u);
    assert(dev.max_audio_gap_us == 0u);
    assert(dev.max_tud_task_us == 0u);
    assert(dev.max_hid_cb_us == 0u);
    assert(dev.max_main_other_us == 0u);
}

static void test_single_band_crossfade_and_coalesce(void) {
    const uint32_t fs = 48000u;
    peq_engine_t single_eng, full_eng;
    peq_init(&single_eng, fs);
    peq_init(&full_eng, fs);

    /* Configure active bands BEFORE (1) and AFTER (8, 10, 12) the changed band (4) */
    peq_band_cfg_t init_bands[PEQ_NUM_BANDS];
    memcpy(init_bands, single_eng.cfg, sizeof(init_bands));
    init_bands[1]  = (peq_band_cfg_t){ PEQ_BAND_LOWSHELF,  PEQ_CH_BOTH,  100.0f,  3.0f, 0.71f };
    init_bands[4]  = (peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH,  200.0f,  6.0f, 1.50f };
    init_bands[8]  = (peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH, 1000.0f, -4.0f, 2.00f };
    init_bands[10] = (peq_band_cfg_t){ PEQ_BAND_PEAK,      PEQ_CH_BOTH, 4000.0f,  5.0f, 1.80f };
    init_bands[12] = (peq_band_cfg_t){ PEQ_BAND_HIGHSHELF, PEQ_CH_BOTH, 8000.0f, -3.0f, 0.71f };

    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        peq_set_band(&single_eng, i, init_bands[i]);
        peq_set_band(&full_eng, i, init_bands[i]);
    }
    peq_reset_state(&single_eng);
    peq_reset_state(&full_eng);

    /* Warm up both engines with identical 2-tone signal (250 Hz + 2000 Hz) */
    float buf_s[96 * 2], buf_f[96 * 2];
    uint32_t sample_idx = 0u;
    for (int blk = 0; blk < 40; ++blk) {
        for (int n = 0; n < 96; ++n) {
            double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
            float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t)
                            + 0.25 * sin(2.0 * 3.14159265358979323846 * 2000.0 * t));
            buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
            buf_f[n * 2] = x; buf_f[n * 2 + 1] = x;
        }
        peq_process_stereo_f32(&single_eng, buf_s, 96u);
        peq_process_stereo_f32(&full_eng, buf_f, 96u);
        sample_idx += 96u;
    }

    /* 1. Trigger a big freq jump + type change on band 4 (with active bands 8, 10, 12 after it) */
    peq_band_cfg_t target_b4 = { PEQ_BAND_HIGHSHELF, PEQ_CH_BOTH, 2000.0f, -6.0f, 0.90f };
    peq_set_band(&single_eng, 4u, target_b4);
    assert(single_eng.swap_phase == 0u);
    assert(single_eng.band_fade_active && single_eng.band_fade_idx == 4u);

    peq_band_cfg_t full_bands[PEQ_NUM_BANDS];
    memcpy(full_bands, init_bands, sizeof(full_bands));
    full_bands[4] = target_b4;
    peq_stage_slot_swap(&full_eng, full_bands, 0.0f, true, 0.0f, true, false, 0u);
    assert(full_eng.swap_phase == 1u);

    /* Process through the transition and verify no large step pops and matching steady-state */
    float prev_s = buf_s[95 * 2];
    float prev_f = buf_f[95 * 2];
    float max_step_s = 0.0f, max_step_f = 0.0f;
    for (int blk = 0; blk < 40; ++blk) {
        for (int n = 0; n < 96; ++n) {
            double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
            float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t)
                            + 0.25 * sin(2.0 * 3.14159265358979323846 * 2000.0 * t));
            buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
            buf_f[n * 2] = x; buf_f[n * 2 + 1] = x;
        }
        peq_process_stereo_f32(&single_eng, buf_s, 96u);
        peq_process_stereo_f32(&full_eng, buf_f, 96u);
        for (int n = 0; n < 96; ++n) {
            float ds = fabsf(buf_s[n * 2] - prev_s);
            float df = fabsf(buf_f[n * 2] - prev_f);
            if (ds > max_step_s) max_step_s = ds;
            if (df > max_step_f) max_step_f = df;
            prev_s = buf_s[n * 2];
            prev_f = buf_f[n * 2];
        }
        sample_idx += 96u;
    }
    assert(!single_eng.band_fade_active && full_eng.swap_phase == 0u);
    assert(max_step_s < 0.25f && max_step_f < 0.25f);
    /* Steady-state after fade must match full-chain reference (including bands 8, 10, 12 after band 4) */
    float max_diff = 0.0f;
    for (int n = 0; n < 96; ++n) {
        float d = fabsf(buf_s[n * 2] - buf_f[n * 2]);
        if (d > max_diff) max_diff = d;
    }
    assert(max_diff < 1e-4f);

    /* 2. Fast repeated updates during an active fade must coalesce without resetting band_fade_rem */
    peq_set_band(&single_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 120.0f, 6.0f, 1.50f });
    assert(single_eng.band_fade_active);
    uint32_t tot = single_eng.band_fade_total;
    /* Advance halfway through the fade */
    for (int n = 0; n < 96; ++n) {
        double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
        float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t)
                        + 0.25 * sin(2.0 * 3.14159265358979323846 * 2000.0 * t));
        buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
    }
    peq_process_stereo_f32(&single_eng, buf_s, 96u);
    sample_idx += 96u;
    uint32_t rem_mid = single_eng.band_fade_rem;
    assert(rem_mid < tot && rem_mid > 0u);

    /* Fire 5 rapid updates mid-fade: rem must NOT reset, only latest (5000 Hz) applied next */
    const float rapid_freqs[5] = { 400.0f, 800.0f, 1500.0f, 3000.0f, 5000.0f };
    for (int k = 0; k < 5; ++k) {
        peq_set_band(&single_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, rapid_freqs[k], 5.0f, 1.40f });
        assert(single_eng.band_fade_rem == rem_mid);
        assert((single_eng.band_fade_pend_mask & (1u << 4)) != 0u);
    }

    /* Reference engine directly at 5000 Hz */
    peq_engine_t ref_eng;
    peq_init(&ref_eng, fs);
    for (uint8_t i = 0; i < PEQ_NUM_BANDS; ++i) {
        peq_set_band(&ref_eng, i, init_bands[i]);
    }
    peq_set_band(&ref_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 5000.0f, 5.0f, 1.40f });
    peq_reset_state(&ref_eng);

    prev_s = buf_s[95 * 2];
    float max_burst_step = 0.0f;
    for (int blk = 0; blk < 30; ++blk) {
        for (int n = 0; n < 96; ++n) {
            double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
            float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t)
                            + 0.25 * sin(2.0 * 3.14159265358979323846 * 5000.0 * t));
            buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
            buf_f[n * 2] = x; buf_f[n * 2 + 1] = x;
        }
        peq_process_stereo_f32(&single_eng, buf_s, 96u);
        peq_process_stereo_f32(&ref_eng, buf_f, 96u);
        for (int n = 0; n < 96; ++n) {
            float ds = fabsf(buf_s[n * 2] - prev_s);
            if (ds > max_burst_step) max_burst_step = ds;
            prev_s = buf_s[n * 2];
        }
        sample_idx += 96u;
    }
    assert(!single_eng.band_fade_active && single_eng.band_fade_pend_mask == 0u);
    assert(max_burst_step < 0.40f);
    max_diff = 0.0f;
    for (int n = 0; n < 96; ++n) {
        float d = fabsf(buf_s[n * 2] - buf_f[n * 2]);
        if (d > max_diff) max_diff = d;
    }
    assert(max_diff < 1e-4f);

    /* 3. Full-chain swap coalescing: mid-fade band edit must not reset swap_rem */
    peq_set_preamp(&full_eng, 0.0f, false);
    assert(full_eng.swap_phase == 1u);
    peq_process_stereo_f32(&full_eng, buf_f, 96u);
    uint32_t swap_mid = full_eng.swap_rem;
    assert(swap_mid > 0u && swap_mid < full_eng.swap_total);
    peq_set_band(&full_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 1000.0f, 3.0f, 1.0f });
    assert(full_eng.swap_rem == swap_mid);
    assert(full_eng.full_swap_pending);

    /* 4. Entering DSD mid-band-fade clears band_fade_active & pend_mask */
    peq_set_band(&single_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 150.0f, 6.0f, 1.4f });
    assert(single_eng.band_fade_active);
    peq_set_band(&single_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 900.0f, 4.0f, 1.4f });
    assert(single_eng.band_fade_pend_mask != 0u);
    peq_set_dsd_bypass(&single_eng, true);
    assert(!single_eng.band_fade_active && single_eng.band_fade_pend_mask == 0u);
    peq_set_dsd_bypass(&single_eng, false);

    /* 5. Band edit while PEQ is off updates immediately with no idle band_fade_active */
    single_eng.enabled = false;
    single_eng.pending_enabled = false;
    peq_set_band(&single_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_LOWSHELF, PEQ_CH_BOTH, 250.0f, 5.0f, 0.71f });
    assert(!single_eng.band_fade_active && single_eng.band_fade_pend_mask == 0u);
    single_eng.enabled = true;
    single_eng.pending_enabled = true;

    /* 6. Preset switch arriving mid-band-fade preserves old_band_fade_active continuously */
    for (int n = 0; n < 96; ++n) {
        double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
        float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t));
        buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
    }
    peq_process_stereo_f32(&single_eng, buf_s, 96u);
    sample_idx += 96u;
    peq_set_band(&single_eng, 4u, (peq_band_cfg_t){ PEQ_BAND_PEAK, PEQ_CH_BOTH, 2500.0f, -5.0f, 1.5f });
    assert(single_eng.band_fade_active);
    for (int n = 0; n < 96; ++n) {
        double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
        float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t));
        buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
    }
    peq_process_stereo_f32(&single_eng, buf_s, 96u);
    sample_idx += 96u;
    assert(single_eng.band_fade_active);
    peq_stage_slot_swap(&single_eng, init_bands, 0.0f, true, 0.0f, true, false, 0u);
    assert(single_eng.swap_phase == 1u);
    assert(!single_eng.band_fade_active);
    assert(single_eng.old_band_fade_active && single_eng.old_band_fade_idx == 4u);
    prev_s = buf_s[95 * 2];
    float max_mid_step = 0.0f;
    for (int blk = 0; blk < 20; ++blk) {
        for (int n = 0; n < 96; ++n) {
            double t = (double)(sample_idx + (uint32_t)n) / (double)fs;
            float x = (float)(0.25 * sin(2.0 * 3.14159265358979323846 * 250.0 * t));
            buf_s[n * 2] = x; buf_s[n * 2 + 1] = x;
        }
        peq_process_stereo_f32(&single_eng, buf_s, 96u);
        for (int n = 0; n < 96; ++n) {
            float ds = fabsf(buf_s[n * 2] - prev_s);
            if (ds > max_mid_step) max_mid_step = ds;
            prev_s = buf_s[n * 2];
        }
        sample_idx += 96u;
    }
    assert(single_eng.swap_phase == 0u && !single_eng.old_band_fade_active);
    assert(max_mid_step < 0.35f);

    /* 7. Hardware button loud jump calculation (with & without Auto-HR trim) */
    ks01_device_state_t dev;
    ks01_device_init_state(&dev, NULL);
    dev.cfg.peq_enabled = 1u;
    dev.cfg.active_slot = 0u;
    dev.cfg.slots[0].preamp_x10 = -30; /* -3.0 dB */
    dev.cfg.slots[0].auto_headroom = 0u;
    dev.cfg.slots[1].preamp_x10 = 0;   /*  0.0 dB */
    assert(fabsf(ks01_peq_toggle_jump_db(&dev) - 3.0f) < 1e-4f);
    assert(fabsf(ks01_slot_switch_jump_db(&dev, 1u) - 3.0f) < 1e-4f);
    dev.cfg.slots[0].auto_headroom = 1u;
    dev.peq.auto_trim_db = -5.5f;
    assert(fabsf(ks01_peq_toggle_jump_db(&dev) - 5.5f) < 1e-4f);
    assert(fabsf(ks01_slot_switch_jump_db(&dev, 1u) - 5.5f) < 1e-4f);
    dev.cfg.peq_enabled = 0u;
    assert(ks01_peq_toggle_jump_db(&dev) == 0.0f);
    assert(ks01_slot_switch_jump_db(&dev, 1u) == 0.0f);
}

static void test_thermal_guard(void) {
    ks01_thermal_guard_t tg;
    ks01_thermal_init(&tg);

    /* Normal operating temp 55 C: no flags */
    for (int i = 0; i < 5; ++i) {
        assert(ks01_thermal_step(&tg, true, 55) == 0u);
    }

    /* 78 C for 2 s (below 3 s debounce) -> still clear; 3rd second -> WARN */
    assert(ks01_thermal_step(&tg, true, 78) == 0u);
    assert(ks01_thermal_step(&tg, true, 78) == 0u);
    assert(ks01_thermal_step(&tg, true, 78) == KS01_THERM_FLAG_WARN);

    /* Hysteresis: 74 C does not clear WARN */
    for (int i = 0; i < 5; ++i) {
        assert(ks01_thermal_step(&tg, true, 74) == KS01_THERM_FLAG_WARN);
    }

    /* 85 C for 3 s -> MUTED + WARN */
    assert(ks01_thermal_step(&tg, true, 85) == KS01_THERM_FLAG_WARN);
    assert(ks01_thermal_step(&tg, true, 85) == KS01_THERM_FLAG_WARN);
    assert(ks01_thermal_step(&tg, true, 85) == (KS01_THERM_FLAG_WARN | KS01_THERM_FLAG_MUTED));

    /* Hysteresis: 79 C keeps MUTED */
    for (int i = 0; i < 5; ++i) {
        assert(ks01_thermal_is_muted(&tg));
        (void)ks01_thermal_step(&tg, true, 79);
    }
    assert(ks01_thermal_is_muted(&tg));

    /* 78 C for 3 s clears MUTED, keeps WARN */
    assert(ks01_thermal_step(&tg, true, 78) == (KS01_THERM_FLAG_WARN | KS01_THERM_FLAG_MUTED));
    assert(ks01_thermal_step(&tg, true, 78) == (KS01_THERM_FLAG_WARN | KS01_THERM_FLAG_MUTED));
    assert(ks01_thermal_step(&tg, true, 78) == KS01_THERM_FLAG_WARN);

    /* 73 C for 3 s clears WARN */
    assert(ks01_thermal_step(&tg, true, 73) == KS01_THERM_FLAG_WARN);
    assert(ks01_thermal_step(&tg, true, 73) == KS01_THERM_FLAG_WARN);
    assert(ks01_thermal_step(&tg, true, 73) == 0u);

    /* Invalid sensor for 5 s -> INVALID flag only, never false-mutes */
    for (int i = 0; i < 4; ++i) {
        assert(ks01_thermal_step(&tg, false, 0) == 0u);
    }
    assert(ks01_thermal_step(&tg, false, 0) == KS01_THERM_FLAG_INVALID);
    assert(!ks01_thermal_is_muted(&tg));
    assert(ks01_thermal_step(&tg, true, 55) == 0u);

    /* GET_EXT_STATUS[46] carries thermal flags */
    ks01_device_state_t dev;
    ks01_device_init_state(&dev, NULL);
    dev.thermal.flags = KS01_THERM_FLAG_WARN | KS01_THERM_FLAG_MUTED;
    uint8_t req[KS01_HID_PAYLOAD_LEN] = { 0 };
    uint8_t resp[KS01_HID_PAYLOAD_LEN] = { 0 };
    req[0] = HID_CMD_GET_EXT_STATUS;
    assert(ks01_hid_handle_packet(&dev, req, resp) == 0);
    assert(resp[46] == (KS01_THERM_FLAG_WARN | KS01_THERM_FLAG_MUTED));
}

static void test_uac2_alt_unpack_and_dac_mode(void) {
    assert(ks01_alt_frame_bytes(KS01_UAC2_ALT_IDLE) == 0u);
    assert(ks01_alt_frame_bytes(KS01_UAC2_ALT_PCM32) == 8u);
    assert(ks01_alt_frame_bytes(KS01_UAC2_ALT_PCM24) == 6u);
    assert(ks01_alt_frame_bytes(KS01_UAC2_ALT_PCM16) == 4u);
    assert(ks01_alt_frame_bytes(KS01_UAC2_ALT_DSD) == 8u);
    assert(ks01_alt_frame_bytes(5u) == 0u);

    int32_t out[4] = { 0 };

    /* Alt 1: PCM32 direct copy */
    const int32_t src32[4] = { 0x12345678, -1, INT32_MAX, INT32_MIN };
    assert(ks01_unpack_audio_to_i32(KS01_UAC2_ALT_PCM32, (const uint8_t *)src32, sizeof(src32), out, 2u) == 2u);
    assert(out[0] == 0x12345678 && out[1] == -1 && out[2] == INT32_MAX && out[3] == INT32_MIN);

    /* Alt 2: PCM24 packed LE (6 B/frame) with trailing partial bytes ignored */
    const uint8_t src24[14] = {
        0xFF, 0xFF, 0x7F,  /* +0x7FFFFF -> 0x7FFFFF00 */
        0x00, 0x00, 0x80,  /* -0x800000 -> 0x80000000 */
        0xFF, 0xFF, 0xFF,  /* -1        -> 0xFFFFFF00 (-256) */
        0x01, 0x02, 0x03,  /* +0x030201 -> 0x03020100 */
        0xAA, 0xBB         /* partial trailing bytes ignored */
    };
    assert(ks01_unpack_audio_to_i32(KS01_UAC2_ALT_PCM24, src24, sizeof(src24), out, 2u) == 2u);
    assert(out[0] == (int32_t)0x7FFFFF00u);
    assert(out[1] == (int32_t)0x80000000u);
    assert(out[2] == -256);
    assert(out[3] == (int32_t)0x03020100u);

    /* Alt 3: PCM16 LE (4 B/frame) */
    const uint8_t src16[10] = {
        0xFF, 0x7F,        /* +32767 -> 0x7FFF0000 */
        0x00, 0x80,        /* -32768 -> 0x80000000 */
        0xFF, 0xFF,        /* -1     -> 0xFFFF0000 (-65536) */
        0x34, 0x12,        /* 0x1234 -> 0x12340000 */
        0xDE, 0xAD         /* partial trailing bytes ignored */
    };
    assert(ks01_unpack_audio_to_i32(KS01_UAC2_ALT_PCM16, src16, sizeof(src16), out, 2u) == 2u);
    assert(out[0] == (int32_t)0x7FFF0000u);
    assert(out[1] == (int32_t)0x80000000u);
    assert(out[2] == -65536);
    assert(out[3] == (int32_t)0x12340000u);

    /* Alt 4: Native DSD raw passthrough untouched */
    const uint32_t src_dsd[2] = { 0xA55A0F0Fu, 0x6996F0F0u };
    assert(ks01_unpack_audio_to_i32(KS01_UAC2_ALT_DSD, (const uint8_t *)src_dsd, sizeof(src_dsd), out, 2u) == 1u);
    assert((uint32_t)out[0] == 0xA55A0F0Fu && (uint32_t)out[1] == 0x6996F0F0u);

    /* ES9038Q2M PCM vs DSD input register (V25 CORE.BIN 0x0a922..0x0a968) */
    mock_i2c_t mi = { 0 };
    ks01_i2c_ops_t ops = { .ctx = &mi, .write_reg = mock_write_reg, .read_reg = mock_read_reg };
    assert(es9038_set_input_mode(&ops, true) == 0);
    assert(mi.regs[0x01] == 0x83u);
    assert(es9038_set_input_mode(&ops, false) == 0);
    assert(mi.regs[0x01] == 0x80u);

    /* Logarithmic IEM volume curve (-80..0 dB, 160 steps) + safe curve-switch guard */
    assert(ks01_pct_to_atten_curve(0u, true) == 0xFFu);
    assert(ks01_pct_to_atten_curve(50u, true) == 80u);
    assert(ks01_pct_to_atten_curve(100u, true) == 0u);
    assert(ks01_pct_to_atten_curve(4u, true) > ks01_pct_to_atten_curve(4u, false));

    ks01_device_state_t dv;
    ks01_device_init_state(&dv, NULL);
    dv.cfg.vol_mode = 1u | KS01_VOL_CURVE_LOG;
    dv.cfg.max_vol_pct = 100u;
    dv.current_vol_pct = 50u;
    dv.target_atten = ks01_pct_to_atten_curve(50u, true); /* 80 = -40 dB */
    uint8_t vreq[KS01_HID_PAYLOAD_LEN] = { HID_CMD_SET_VOLUME_CFG, 1u, 100u, 20u, 1u };
    uint8_t vresp[KS01_HID_PAYLOAD_LEN] = { 0 };
    assert(ks01_hid_handle_packet(&dv, vreq, vresp) == 0);
    /* Must NOT jump from -40 dB to -10.5 dB when turning off Log curve! */
    assert(dv.target_atten >= 74u && dv.target_atten <= 86u);
    assert(dv.current_vol_pct <= 10u);
}

int main(void) {
    test_peq_dsp_and_limiter();
    test_dac_oled_and_config();
    test_safety_boot_and_hid();
    test_audio_pll_and_dma();
    test_sdp_recovery_protocol();
    test_dsp_load_permille_and_hid();
    test_single_band_crossfade_and_coalesce();
    test_thermal_guard();
    test_uac2_alt_unpack_and_dac_mode();
    printf("All OpenKS01 advanced firmware host tests PASSED.\n");
    return 0;
}
