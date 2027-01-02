// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef FSL_DEVICE_REGISTERS_H
#define FSL_DEVICE_REGISTERS_H

#include <stdint.h>

/* Verified MIMXRT1052 register bases from KS01 V25 CORE.BIN (0x0e290/0x0e29c) */
#define FSL_FEATURE_SOC_USBHS_COUNT  2
#define USB1_BASE                    0x402E0000u
#define USB2_BASE                    0x402E0200u
#define USBPHY1_BASE                 0x400D9000u
#define USBPHY2_BASE                 0x400DA000u
#define CCM_ANALOG_BASE              0x400D8000u
#define PMU_REG_3P0_ADDR             0x400D8120u
#define CCM_BASE                     0x400FC000u

typedef enum {
    USB_OTG2_IRQn = 112,
    USB_OTG1_IRQn = 113
} IRQn_Type;

#define NVIC_ISER_BASE  0xE000E100u
#define NVIC_ICER_BASE  0xE000E180u
#define SCB_DCCMVAC     (*(volatile uint32_t *)0xE000EF68u)
#define SCB_DCIMVAC     (*(volatile uint32_t *)0xE000EF5Cu)
#define SCB_DCCIMVAC    (*(volatile uint32_t *)0xE000EF70u)

static inline void NVIC_EnableIRQ(IRQn_Type irq) {
    uint32_t n = (uint32_t)irq;
    (*(volatile uint32_t *)(uintptr_t)(NVIC_ISER_BASE + ((n >> 5) * 4u))) = (1u << (n & 31u));
}

static inline void NVIC_DisableIRQ(IRQn_Type irq) {
    uint32_t n = (uint32_t)irq;
    (*(volatile uint32_t *)(uintptr_t)(NVIC_ICER_BASE + ((n >> 5) * 4u))) = (1u << (n & 31u));
}

static inline void SCB_CleanDCache_by_Addr(uint32_t *addr, int32_t dsize) {
    if (dsize <= 0) return;
    uintptr_t a = (uintptr_t)addr & ~31u;
    int32_t rem = dsize + (int32_t)((uintptr_t)addr & 31u);
    __asm volatile("dsb" ::: "memory");
    while (rem > 0) {
        SCB_DCCMVAC = (uint32_t)a;
        a += 32u;
        rem -= 32;
    }
    __asm volatile("dsb" ::: "memory");
    __asm volatile("isb" ::: "memory");
}

static inline void SCB_InvalidateDCache_by_Addr(void *addr, int32_t dsize) {
    if (dsize <= 0) return;
    uintptr_t a = (uintptr_t)addr & ~31u;
    int32_t rem = dsize + (int32_t)((uintptr_t)addr & 31u);
    __asm volatile("dsb" ::: "memory");
    while (rem > 0) {
        SCB_DCIMVAC = (uint32_t)a;
        a += 32u;
        rem -= 32;
    }
    __asm volatile("dsb" ::: "memory");
    __asm volatile("isb" ::: "memory");
}

static inline void SCB_CleanInvalidateDCache_by_Addr(uint32_t *addr, int32_t dsize) {
    if (dsize <= 0) return;
    uintptr_t a = (uintptr_t)addr & ~31u;
    int32_t rem = dsize + (int32_t)((uintptr_t)addr & 31u);
    __asm volatile("dsb" ::: "memory");
    while (rem > 0) {
        SCB_DCCIMVAC = (uint32_t)a;
        a += 32u;
        rem -= 32;
    }
    __asm volatile("dsb" ::: "memory");
    __asm volatile("isb" ::: "memory");
}

#endif
