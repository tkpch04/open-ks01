// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef BSP_KS01_H
#define BSP_KS01_H

#include <stdbool.h>
#include <stdint.h>

/* Verified MIMXRT1052 peripheral bases on F.Audio KS01 */
#define KS01_IOMUXC_BASE   0x401F8000u
#define KS01_GPIO1_BASE    0x401B8000u
#define KS01_GPIO2_BASE    0x401BC000u
#define KS01_LPI2C3_BASE   0x403F8000u
#define KS01_FLEXIO2_BASE  0x401B0000u
#define KS01_LPUART1_BASE  0x40184000u
#define KS01_DMA0_BASE     0x400E8000u
#define KS01_DMAMUX_BASE   0x400EC000u

/* Verified GPIO1 bitmasks (active-low pull-up buttons, active outputs for DAC/Amp) */
#define KS01_GPIO1_BTN_1_MASK     (1u << 2)   /* GPIO_AD_B0_02 */
#define KS01_GPIO1_BTN_2_MASK     (1u << 3)   /* GPIO_AD_B0_03 */
#define KS01_GPIO1_RAIL_EN_MASK   (1u << 29)  /* GPIO_AD_B1_13 */
#define KS01_GPIO1_AMP_MUTE_MASK  (1u << 30)  /* GPIO_AD_B1_14 */
#define KS01_GPIO1_DAC_RST_MASK   (1u << 31)  /* GPIO_AD_B1_15 */

/* Shared LPI2C3 7-bit addresses */
#define KS01_I2C_ADDR_ES9038Q2M   0x48u
#define KS01_I2C_ADDR_SSD1306     0x3Cu

/* Verified FLEXIO2 pin indices (ALT4 on GPIO_B0_12/13, GPIO_B1_01/02) */
#define KS01_FLEXIO2_PIN_LRCLK_DSDR  12u /* GPIO_B0_12 */
#define KS01_FLEXIO2_PIN_MCLK        13u /* GPIO_B0_13 */
#define KS01_FLEXIO2_PIN_DATA_DSDL   17u /* GPIO_B1_01 */
#define KS01_FLEXIO2_PIN_BCLK        18u /* GPIO_B1_02 */

typedef struct {
    int (*write_reg)(uint8_t addr7, uint8_t reg, uint8_t val, void *ctx);
    int (*read_reg)(uint8_t addr7, uint8_t reg, uint8_t *val, void *ctx);
    int (*write_burst)(uint8_t addr7, uint8_t ctrl, const uint8_t *data, uint16_t len, void *ctx);
    void *ctx;
} ks01_i2c_ops_t;

void     ks01_bsp_init_pins(void);
void     ks01_bsp_dwt_init(void);
uint32_t ks01_bsp_dwt_cycles(void);
void     ks01_bsp_tempmon_init(void);
bool     ks01_bsp_tempmon_poll_c(int8_t *out_c);
void     ks01_bsp_set_dac_reset(bool released);
void     ks01_bsp_set_amp_mute(bool muted);
void     ks01_bsp_wdog_init_4s(void);
void     ks01_bsp_wdog_kick(void);
bool     ks01_bsp_consume_wdog_reset_flag(void);
bool     ks01_recovery_button_held(void);
uint8_t  ks01_bsp_read_buttons(void);
uint32_t ks01_millis(void);
void     ks01_enter_usb_recovery_bootloader(void);

#endif
