// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "bsp_ks01.h"

#ifndef OPENKS01_HOST_TEST

#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))

#define CCM_CSCDR2  0x400FC038u
#define CCM_CCGR0   0x400FC068u
#define CCM_CCGR1   0x400FC06Cu
#define CCM_CCGR2   0x400FC070u
#define CCM_CCGR3   0x400FC074u
#define CCM_CCGR4   0x400FC078u
#define CCM_CCGR5   0x400FC07Cu
#define CCM_CCGR6   0x400FC080u

static inline void iomux_set(uint32_t mux_off, uint32_t pad_off, uint32_t mux_val, uint32_t pad_val) {
    REG32(KS01_IOMUXC_BASE + mux_off) = mux_val;
    REG32(KS01_IOMUXC_BASE + pad_off) = pad_val;
}

static void ks01_bsp_init_xtal24m(void) {
    /*
     * Exact V25 cold-boot XTAL24M sequence (0x031cc, 0x04c80, 0x05220):
     * On cold POR from SPI NOR Flash, NXP Boot ROM leaves external 24 MHz crystal off / RC selected.
     * USB HS 480 MHz PLL3 and Audio PLL4 REQUIRE external 24 MHz crystal powered up & selected!
     */
    REG32(0x400D82C0u) = (REG32(0x400D82C0u) | (1u << 16)) & ~(1u << 17); /* XTALOSC24M_OSC_CONFIG2 */
    REG32(0x400D8158u) = (1u << 0) | (1u << 30); /* MISC0_CLR: clear REFTOP_PWD & XTAL_24M_PWD */
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if (REG32(0x400D8270u) & (1u << 16)) break; /* XTALOSC_PWRUP_STAT */
    }
    REG32(0x400D8154u) = (1u << 16); /* MISC0_SET: OSC_XTALOK_EN */
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if (REG32(0x400D8150u) & (1u << 15)) break; /* OSC_XTALOK */
    }
    REG32(0x400D8158u) = (1u << 16); /* MISC0_CLR: OSC_XTALOK_EN */
    REG32(0x400D8270u) |= 1u;        /* Keep RC_OSC_EN during switch */
    REG32(0x400D8278u) = 0x10u;      /* LOWPWR_CTRL_CLR: OSC_SEL = 0 (External 24 MHz XTAL!) */
    REG32(0x400FC000u) = (REG32(0x400FC000u) & ~0xFFu) | 0x7Fu; /* CCM_CCR[OSCNT] = 0x7F */
}

static void ks01_bsp_set_core_528mhz(void) {
    /*
     * Switch MIMXRT1052CVL5B from Boot ROM 396 MHz to rated 528 MHz Industrial:
     * 1. Raise VDD_SOC to 1.250 V (DCDC_REG3[TRG] = 0x12) and wait for STS_DC_OK.
     * 2. Temporarily route PERIPH_CLK off 24 MHz XTAL while reprogramming PLL1.
     * 3. Lock PLL1 (ARM_PLL) at 24 * 88 / 2 = 1056 MHz, ARM_PODF = /2 -> 528 MHz.
     * 4. Set AHB_PODF = /1 (528 MHz), IPG_PODF = /4 (132 MHz <= 150 MHz max), switch back.
     * 5. Update SysTick reload to 528000 - 1 so ks01_millis() stays 1.000 ms exact.
     */
    const uint32_t dcdc_r0 = 0x40080000u;
    const uint32_t dcdc_r3 = 0x4008000Cu;
    const uint32_t pll_arm = 0x400D8000u;
    const uint32_t cacrr   = 0x400FC010u;
    const uint32_t cbcdr   = 0x400FC014u;
    const uint32_t cbcmr   = 0x400FC018u;
    const uint32_t cdhipr  = 0x400FC048u;

    /* 1. VDD_SOC = 1.250 V (0x12) */
    uint32_t r3 = REG32(dcdc_r3);
    r3 = (r3 & ~0x1Fu) | 0x12u;
    REG32(dcdc_r3) = r3;
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if (REG32(dcdc_r0) & (1u << 31)) break;
    }

    /* 2. Switch PERIPH_CLK to PERIPH_CLK2 = 24 MHz OSC / 1 */
    REG32(cbcmr) = (REG32(cbcmr) & ~(3u << 12)) | (1u << 12); /* PERIPH_CLK2_SEL = 1 (OSC) */
    REG32(cbcdr) = (REG32(cbcdr) & ~(7u << 27));              /* PERIPH_CLK2_PODF = /1 */
    REG32(cbcdr) |= (1u << 25);                               /* PERIPH_CLK_SEL = 1 */
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if ((REG32(cdhipr) & (1u << 5)) == 0u) break;
    }

    /* 3. Lock PLL1 at 1056 MHz (DIV_SELECT = 88, bypass during lock) */
    REG32(pll_arm) = (1u << 16) | (1u << 13) | 88u;
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if (REG32(pll_arm) & (1u << 31)) break;
    }
    REG32(pll_arm) &= ~(1u << 16);

    /* 4. ARM_PODF = /2 (528 MHz), AHB_PODF = /1 (528 MHz), IPG_PODF = /4 (132 MHz) */
    REG32(cacrr) = 1u;
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if ((REG32(cdhipr) & (1u << 16)) == 0u) break;
    }
    REG32(cbcmr) = (REG32(cbcmr) & ~(3u << 18)) | (3u << 18); /* PRE_PERIPH_CLK_SEL = 3 (PLL1) */
    uint32_t cb = REG32(cbcdr);
    cb = (cb & ~(7u << 10)) | (0u << 10);                     /* AHB_PODF = /1 */
    cb = (cb & ~(3u << 8))  | (3u << 8);                      /* IPG_PODF = /4 (132 MHz) */
    REG32(cbcdr) = cb;
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if ((REG32(cdhipr) & (1u << 1)) == 0u) break;
    }

    /* 5. Switch PERIPH_CLK back to PRE_PERIPH_CLK (528 MHz) */
    REG32(cbcdr) &= ~(1u << 25);
    for (volatile uint32_t t = 0; t < 1000000u; ++t) {
        if ((REG32(cdhipr) & (1u << 5)) == 0u) break;
    }

    /* 6. Update SysTick reload for 528 MHz so ks01_millis() remains 1 ms exact */
    REG32(0xE000E014u) = 528000u - 1u;
    REG32(0xE000E018u) = 0u;
}

static void ks01_bsp_ungate_clocks(void) {
    ks01_bsp_init_xtal24m();
    ks01_bsp_set_core_528mhz();
    /* Ungate all KS01 peripheral clocks before touching any peripheral register */
    REG32(CCM_CCGR0) |= (3u << 30);                         /* GPIO2 */
    REG32(CCM_CCGR1) |= (3u << 26) | (3u << 30);            /* GPIO1, GPIO5 */
    REG32(CCM_CCGR2) |= (3u << 4)  | (3u << 10) | (3u << 12); /* IOMUXC_SNVS, LPI2C3, OCOTP */
    REG32(CCM_CCGR3) |= (3u << 0) | (3u << 16);             /* FLEXIO2, WDOG1 */
    REG32(CCM_CCGR4) |= (3u << 2)  | (3u << 4);             /* IOMUXC, IOMUXC_GPR */
    REG32(CCM_CCGR5) |= (3u << 6)  | (3u << 8) | (3u << 10);/* DMA, SNVS_HP, SNVS_LP */
    REG32(CCM_CCGR6) |= (3u << 0)  | (3u << 10);            /* USBOH3, FLEXSPI */

    /* Route LPI2C root clock to 24 MHz OSC / 1 (deterministic 24 MHz regardless of PLL3) */
    uint32_t cscdr2 = REG32(CCM_CSCDR2);
    cscdr2 &= ~(0x3Fu << 19); /* LPI2C_CLK_PODF = 0 (/1) */
    cscdr2 |=  (1u << 18);    /* LPI2C_CLK_SEL = 1 (OSC 24 MHz) */
    REG32(CCM_CSCDR2) = cscdr2;
}

void ks01_bsp_init_pins(void) {
    ks01_bsp_ungate_clocks();

    /* LPUART1 debug console: GPIO_AD_B0_12/13 (ALT2) */
    iomux_set(0x0ECu, 0x2DCu, 2u, 0x10B0u);
    iomux_set(0x0F0u, 0x2E0u, 2u, 0x10B0u);

    /* LPI2C3 shared bus (ESS9038Q2M 0x48 + SSD1306 0x3C): GPIO_AD_B1_06/07 (ALT1 + SION) */
    iomux_set(0x114u, 0x304u, 0x11u, 0x08B8u);
    iomux_set(0x118u, 0x308u, 0x11u, 0x08B8u);
    REG32(KS01_IOMUXC_BASE + 0x4E0u) = 2u; /* LPI2C3_SDA daisy */
    REG32(KS01_IOMUXC_BASE + 0x4DCu) = 2u; /* LPI2C3_SCL daisy */

    /* FLEXIO2 audio lines (PCM I2S 768kHz + Native DSD512): ALT4 */
    iomux_set(0x16Cu, 0x35Cu, 4u, 0x11088u); /* GPIO_B0_12 -> D12 */
    iomux_set(0x170u, 0x360u, 4u, 0x11088u); /* GPIO_B0_13 -> D13 */
    iomux_set(0x180u, 0x370u, 4u, 0x11088u); /* GPIO_B1_01 -> D17 */
    iomux_set(0x184u, 0x374u, 4u, 0x11088u); /* GPIO_B1_02 -> D18 */

    /* Auxiliary GPIO2 pins (exact V25 0x0e4c4..0x0e5a8): IO19, IO30, IO31 -> ALT5 */
    iomux_set(0x188u, 0x378u, 5u, 0x0000u); /* GPIO_B1_03 -> GPIO2_IO19 */
    iomux_set(0x1B4u, 0x3A4u, 5u, 0x0008u); /* GPIO_B1_14 -> GPIO2_IO30 (analog rail) */
    iomux_set(0x1B8u, 0x3A8u, 5u, 0x0008u); /* GPIO_B1_15 -> GPIO2_IO31 (analog rail) */

    /* Auxiliary GPIO1 pins (exact V25 0x0e5b4..0x0e658) */
    iomux_set(0x0BCu, 0x2ACu, 5u, 0xA008u); /* GPIO1_IO00 */
    iomux_set(0x0C0u, 0x2B0u, 5u, 0xA008u); /* GPIO1_IO01 */
    iomux_set(0x0E0u, 0x2D0u, 5u, 0xA008u); /* GPIO1_IO09 */

    /* Buttons (GPIO1_IO02/03) with strong 22K internal pull-up (PKE=1, PUE=1, PUS=11b -> 0xF008) for fast cold-boot RC rise */
    iomux_set(0x0C4u, 0x2B4u, 5u, 0xF008u);
    iomux_set(0x0C8u, 0x2B8u, 5u, 0xF008u);

    /* DAC/Amp control (GPIO1_IO29/30/31): ALT5 */
    iomux_set(0x130u, 0x320u, 5u, 0xA008u);
    iomux_set(0x134u, 0x324u, 5u, 0xA008u);
    iomux_set(0x138u, 0x328u, 5u, 0xA008u);

    /* Disable GPIO1 interrupts (we poll buttons cleanly in main loop) */
    REG32(KS01_GPIO1_BASE + 0x14u) = 0u;
    REG32(KS01_GPIO1_BASE + 0x18u) = 0xFFFFFFFFu;

    /* GPIO1 directions: IO02/03 inputs, IO29/30/31 outputs (exact V25 0x0e7b0..0x0e7e2) */
    REG32(KS01_GPIO1_BASE + 0x84u) = KS01_GPIO1_RAIL_EN_MASK | KS01_GPIO1_AMP_MUTE_MASK; /* IO29=1, IO30=1 (MUTED) */
    REG32(KS01_GPIO1_BASE + 0x88u) = KS01_GPIO1_DAC_RST_MASK;                            /* IO31=0 (DAC in reset) */
    uint32_t gdir = REG32(KS01_GPIO1_BASE + 0x04u);
    gdir |= (KS01_GPIO1_RAIL_EN_MASK | KS01_GPIO1_AMP_MUTE_MASK | KS01_GPIO1_DAC_RST_MASK);
    gdir &= ~(KS01_GPIO1_BTN_1_MASK | KS01_GPIO1_BTN_2_MASK);
    REG32(KS01_GPIO1_BASE + 0x04u) = gdir;

    /* Auxiliary power/gain rails GPIO2_IO30/31 HIGH (exact V25 0x0e7e4..0x0e800) */
    REG32(KS01_GPIO2_BASE + 0x84u) = (1u << 30) | (1u << 31);
    REG32(KS01_GPIO2_BASE + 0x04u) |= (1u << 30) | (1u << 31);

    /* Allow button RC debounce caps & 3.3V analog rails to fully charge (~50 ms) on cold power-on before sampling buttons */
    for (volatile uint32_t d = 0; d < 5000000u; ++d) {
        __asm volatile("nop");
    }
}

/* Cortex-M7 DWT cycle counter (396 MHz Boot ROM core clock, unchanged) */
#define COREDEBUG_DEMCR  0xE000EDFCu
#define DWT_CTRL_ADDR    0xE0001000u
#define DWT_CYCCNT_ADDR  0xE0001004u
#define DWT_LAR_ADDR     0xE0001FB0u

void ks01_bsp_dwt_init(void) {
    REG32(COREDEBUG_DEMCR) |= (1u << 24); /* TRCENA */
    REG32(DWT_LAR_ADDR) = 0xC5ACCE55u;    /* Unlock Cortex-M7 DWT registers */
    REG32(DWT_CYCCNT_ADDR) = 0u;
    REG32(DWT_CTRL_ADDR) |= 1u;           /* CYCCNTENA */
}

uint32_t ks01_bsp_dwt_cycles(void) {
    return REG32(DWT_CYCCNT_ADDR);
}

/* MIMXRT1052 On-Die TEMPMON (0x400D8180) + OCOTP_ANA1 factory calibration (0x401F44E0) */
#define TEMPMON_TEMPSENSE0      0x400D8180u
#define TEMPMON_TEMPSENSE0_SET  0x400D8184u
#define TEMPMON_TEMPSENSE0_CLR  0x400D8188u
#define TEMPMON_TEMPSENSE1      0x400D8190u
#define OCOTP_ANA1_ADDR         0x401F44E0u

static uint32_t s_tm_room_cnt = 0u;
static uint32_t s_tm_hot_cnt  = 0u;
static int32_t  s_tm_hot_temp = 105;

void ks01_bsp_tempmon_init(void) {
    uint32_t ana1 = REG32(OCOTP_ANA1_ADDR);
    s_tm_room_cnt = (ana1 >> 20) & 0xFFFu;
    s_tm_hot_cnt  = (ana1 >> 8)  & 0xFFFu;
    s_tm_hot_temp = (int32_t)(ana1 & 0xFFu);
    if (s_tm_hot_temp < 50 || s_tm_hot_temp > 130) s_tm_hot_temp = 105;

    REG32(TEMPMON_TEMPSENSE1) = 0u;          /* Single-shot mode */
    REG32(TEMPMON_TEMPSENSE0_CLR) = 1u;      /* Clear POWER_DOWN */
    REG32(TEMPMON_TEMPSENSE0_SET) = 2u;      /* Start first MEASURE_TEMP */
}

bool ks01_bsp_tempmon_poll_c(int8_t *out_c) {
    uint32_t reg = REG32(TEMPMON_TEMPSENSE0);
    if ((reg & 4u) == 0u) {
        if ((reg & 2u) == 0u) REG32(TEMPMON_TEMPSENSE0_SET) = 2u;
        return false;
    }
    uint32_t n_meas = (reg >> 8) & 0xFFFu;
    REG32(TEMPMON_TEMPSENSE0_CLR) = 2u;
    REG32(TEMPMON_TEMPSENSE0_SET) = 2u;      /* Arm next reading */

    int32_t tc = 0;
    if (s_tm_room_cnt > s_tm_hot_cnt && s_tm_hot_cnt > 0u) {
        tc = s_tm_hot_temp - ((int32_t)n_meas - (int32_t)s_tm_hot_cnt) * (s_tm_hot_temp - 25)
                             / (int32_t)(s_tm_room_cnt - s_tm_hot_cnt);
    } else if (s_tm_room_cnt > 300u) {
        int64_t denom = 15423LL * (int64_t)s_tm_room_cnt - 4148468LL;
        if (denom > 0) {
            int64_t c1 = 10000000000LL / denom;
            int64_t mc = ((int64_t)s_tm_room_cnt * c1 + 28581LL) - ((int64_t)n_meas * c1);
            tc = (int32_t)(mc / 1000LL);
        }
    }
    if (tc < 0) tc = 0;
    if (tc > 120) tc = 120;
    if (out_c) *out_c = (int8_t)tc;
    return true;
}

void ks01_bsp_set_dac_reset(bool released) {
    REG32(KS01_GPIO1_BASE + (released ? 0x84u : 0x88u)) = KS01_GPIO1_DAC_RST_MASK;
}

void ks01_bsp_set_amp_mute(bool muted) {
    /* Verified from V25 0x0baa8 + callers 0x0ab80/0x0ec54/0x0ecee/0x0f038: HIGH = MUTED, LOW = UNMUTED */
    REG32(KS01_GPIO1_BASE + (muted ? 0x84u : 0x88u)) = KS01_GPIO1_AMP_MUTE_MASK;
}

/* MIMXRT1052 WDOG1 (0x400B8000, IRQ 92) + SRC_SRSR (0x400F8008) */
#define WDOG1_WCR_REG   (*(volatile uint16_t *)0x400B8000u)
#define WDOG1_WSR_REG   (*(volatile uint16_t *)0x400B8002u)
#define WDOG1_WICR_REG  (*(volatile uint16_t *)0x400B8006u)
#define SRC_SRSR_REG    (*(volatile uint32_t *)0x400F8008u)
#define NVIC_ISER2_REG  (*(volatile uint32_t *)0xE000E108u)
#define NVIC_IPR92_REG  (*(volatile uint8_t  *)0xE000E45Cu)

void ks01_bsp_wdog_kick(void) {
    WDOG1_WSR_REG = 0x5555u;
    WDOG1_WSR_REG = 0xAAAAu;
}

void ks01_bsp_wdog_init_4s(void) {
    /* Pre-timeout interrupt 0.5 s before hard reset (WIE=1, WICT=1) */
    WDOG1_WICR_REG = (uint16_t)((1u << 15) | (1u << 14) | 1u);
    NVIC_IPR92_REG = 0u; /* Highest priority so mute runs even if lower IRQs stall */
    NVIC_ISER2_REG = (1u << 28); /* IRQ 92 = WDOG1_IRQn */

    /* WT=7 -> (7+1)*0.5 s = 4.0 s; keep SRS=1, WDA=1, SRE=1; enable WDT=1, WDE=1, WDBG=1, WDZST=1 */
    WDOG1_WCR_REG = (uint16_t)((7u << 8) | 0x7Fu);
    ks01_bsp_wdog_kick();
}

bool ks01_bsp_consume_wdog_reset_flag(void) {
    uint32_t srsr = SRC_SRSR_REG;
    if ((srsr & (1u << 4)) != 0u) {
        SRC_SRSR_REG = (1u << 4); /* W1C WDOG_RST_B */
        return true;
    }
    return false;
}

void WDOG1_IRQHandler(void) {
    /* Clear interrupt flag and mute amp + reset DAC 500 ms before hard reset to avoid pops. */
    WDOG1_WICR_REG = (uint16_t)(1u << 14);
    ks01_bsp_set_amp_mute(true);
    ks01_bsp_set_dac_reset(false);
}

bool ks01_recovery_button_held(void) {
    /* Debounced active-low check: GPIO1_IO02 must stay LOW across 16 consecutive samples */
    for (uint32_t s = 0; s < 16u; ++s) {
        uint32_t dr = REG32(KS01_GPIO1_BASE + 0x00u);
        if ((dr & KS01_GPIO1_BTN_1_MASK) != 0u) {
            return false;
        }
        for (volatile uint32_t d = 0; d < 20000u; ++d) {
            __asm volatile("nop");
        }
    }
    return true;
}

uint8_t ks01_bsp_read_buttons(void) {
    uint32_t dr = REG32(KS01_GPIO1_BASE + 0x00u);
    uint8_t mask = 0u;
    /* Hardware silkscreen: BTN_2 (GPIO1_IO03, right/3.5mm side) = Vol+, BTN_1 (GPIO1_IO02, left/USB side) = Vol- */
    if ((dr & KS01_GPIO1_BTN_2_MASK) == 0u) mask |= 0x1u;
    if ((dr & KS01_GPIO1_BTN_1_MASK) == 0u) mask |= 0x2u;
    return mask;
}

void ks01_enter_usb_recovery_bootloader(void) {
    __asm volatile("cpsid i");
    for (;;) {
        __asm volatile("wfi");
    }
}

#else

void ks01_bsp_init_pins(void) {}
void ks01_bsp_dwt_init(void) {}
uint32_t ks01_bsp_dwt_cycles(void) { return 0u; }
void ks01_bsp_tempmon_init(void) {}
bool ks01_bsp_tempmon_poll_c(int8_t *out_c) { if (out_c) *out_c = 38; return true; }
void ks01_bsp_set_dac_reset(bool released) { (void)released; }
void ks01_bsp_set_amp_mute(bool muted) { (void)muted; }
void ks01_bsp_wdog_init_4s(void) {}
void ks01_bsp_wdog_kick(void) {}
bool ks01_bsp_consume_wdog_reset_flag(void) { return false; }
bool ks01_recovery_button_held(void) { return false; }
uint8_t ks01_bsp_read_buttons(void) { return 0u; }
uint32_t ks01_millis(void) { return 0u; }
void ks01_enter_usb_recovery_bootloader(void) {}

#endif
