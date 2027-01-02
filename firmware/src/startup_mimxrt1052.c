// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "bsp_ks01.h"
#include "safety_boot.h"
#include <stdint.h>

extern uint32_t _estack;
extern uint32_t _eocram_load;
extern uint32_t _socram_data;
extern uint32_t _eocram_data;
extern uint32_t _socram_bss;
extern uint32_t _eocram_bss;
extern uint32_t _etext;
extern uint32_t _sdata;
extern uint32_t _edata;
extern uint32_t _sbss;
extern uint32_t _ebss;

extern int main(void);

void Reset_Handler(void);
void Default_Handler(void);
void Fault_Recovery_Handler(void);

void NMI_Handler(void)        __attribute__((weak, alias("Default_Handler")));
void HardFault_Handler(void)  __attribute__((weak, alias("Fault_Recovery_Handler")));
void MemManage_Handler(void)  __attribute__((weak, alias("Fault_Recovery_Handler")));
void BusFault_Handler(void)   __attribute__((weak, alias("Fault_Recovery_Handler")));
void UsageFault_Handler(void) __attribute__((weak, alias("Fault_Recovery_Handler")));
void SVC_Handler(void)        __attribute__((weak, alias("Default_Handler")));
void DebugMon_Handler(void)   __attribute__((weak, alias("Default_Handler")));
void PendSV_Handler(void)     __attribute__((weak, alias("Default_Handler")));
void SysTick_Handler(void);

void DMA1_DMA17_IRQHandler(void)          __attribute__((weak, alias("Default_Handler")));
void LPUART1_IRQHandler(void)             __attribute__((weak, alias("Default_Handler")));
void LPI2C3_IRQHandler(void)              __attribute__((weak, alias("Default_Handler")));
void GPIO1_Combined_0_15_IRQHandler(void) __attribute__((weak, alias("Default_Handler")));
void WDOG1_IRQHandler(void)               __attribute__((weak, alias("Default_Handler")));
void USB_OTG1_IRQHandler(void)            __attribute__((weak, alias("Default_Handler")));

typedef void (*irq_fn_t)(void);

/* Reserved 16-byte slot at CORE.BIN offset 0x0800 (VA 0x00002800) written by USBADC_UpdateTool.exe */
__attribute__((section(".ks01_key_slot"), used))
const uint8_t g_ks01_reserved_slot[16] = {
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF
};

/* Vector table placed at ITCM 0x00002000 (matching KS01 hardware layout). */
__attribute__((section(".isr_vector"), used))
const irq_fn_t g_vectors[16 + 120] = {
    [0]  = (irq_fn_t)(uintptr_t)&_estack,
    [1]  = Reset_Handler,
    [2]  = NMI_Handler,
    [3]  = HardFault_Handler,
    [4]  = MemManage_Handler,
    [5]  = BusFault_Handler,
    [6]  = UsageFault_Handler,
    [11] = SVC_Handler,
    [12] = DebugMon_Handler,
    [14] = PendSV_Handler,
    [15] = SysTick_Handler,

    /* MIMXRT1052 Peripheral IRQs (offset 16 + IRQ#) */
    [16 + 1]   = DMA1_DMA17_IRQHandler,
    [16 + 20]  = LPUART1_IRQHandler,
    [16 + 30]  = LPI2C3_IRQHandler,
    [16 + 80]  = GPIO1_Combined_0_15_IRQHandler,
    [16 + 92]  = WDOG1_IRQHandler,
    [16 + 113] = USB_OTG1_IRQHandler,
};

#define SCB_VTOR     (*(volatile uint32_t *)0xE000ED08u)
#define SCB_AIRCR    (*(volatile uint32_t *)0xE000ED0Cu)
#define SCB_CCR      (*(volatile uint32_t *)0xE000ED14u)
#define SCB_CCSIDR   (*(volatile uint32_t *)0xE000ED80u)
#define SCB_CSSELR   (*(volatile uint32_t *)0xE000ED84u)
#define SCB_CPACR    (*(volatile uint32_t *)0xE000ED88u)
#define SCB_DCCISW   (*(volatile uint32_t *)0xE000EF74u)
#define SYST_CSR     (*(volatile uint32_t *)0xE000E010u)
#define SYST_RVR     (*(volatile uint32_t *)0xE000E014u)
#define SYST_CVR     (*(volatile uint32_t *)0xE000E018u)

static volatile uint32_t g_systick_ms = 0u;

void SysTick_Handler(void) {
    g_systick_ms++;
}

uint32_t ks01_millis(void) {
    return g_systick_ms;
}
#define WDOG1_WCR    (*(volatile uint16_t *)0x400B8000u)
#define WDOG1_WMCR   (*(volatile uint16_t *)0x400B8008u)
#define WDOG2_WCR    (*(volatile uint16_t *)0x400D0000u)
#define WDOG2_WMCR   (*(volatile uint16_t *)0x400D0008u)
#define RTWDOG_CS    (*(volatile uint32_t *)0x400BC000u)
#define RTWDOG_CNT   (*(volatile uint32_t *)0x400BC004u)
#define RTWDOG_TOVAL (*(volatile uint32_t *)0x400BC008u)

static void ks01_disable_dcache(void) {
    /* NXP Boot ROM enables L1 D-Cache on SPI NOR cold boot -> clean+invalidate+disable for 100% DMA coherency */
    if ((SCB_CCR & (1u << 16)) == 0u) return;
    SCB_CSSELR = 0u; /* Select L1 Data Cache */
    __asm volatile("dsb" ::: "memory");
    uint32_t ccsidr = SCB_CCSIDR;
    uint32_t sets = ((ccsidr >> 13) & 0x7FFFu);
    uint32_t ways = ((ccsidr >> 3) & 0x3FFu);
    SCB_CCR &= ~(1u << 16);
    __asm volatile("dsb" ::: "memory");
    for (uint32_t s = 0; s <= sets; ++s) {
        for (uint32_t w = 0; w <= ways; ++w) {
            SCB_DCCISW = (w << 30) | (s << 5);
        }
    }
    __asm volatile("dsb" ::: "memory");
    __asm volatile("isb" ::: "memory");
}

static void ks01_system_init(void) {
    ks01_disable_dcache();
    /* Exact SystemInit sequence verified from KS01 V25 CORE.BIN (0x08ab8..0x08b60) */
    SCB_CPACR |= (0xFu << 20);
    __asm volatile("dsb" ::: "memory");
    __asm volatile("isb" ::: "memory");

    /* Disable WDOG1 & WDOG2 power-down counter (prevents 16-second auto-reset!) */
    WDOG1_WMCR &= (uint16_t)~1u;
    WDOG2_WMCR &= (uint16_t)~1u;
    if (WDOG1_WCR & 4u) WDOG1_WCR &= (uint16_t)~4u;
    if (WDOG2_WCR & 4u) WDOG2_WCR &= (uint16_t)~4u;

    /* Exact V25 0x008b2c..0x008b88 RTWDOG disable: MUST use 16-bit unlock (0xC520 then 0xD928) when CMD32EN==0 on cold POR! */
    if ((RTWDOG_CS & (1u << 13)) != 0u) {
        RTWDOG_CNT = 0xD928C520u;
    } else {
        RTWDOG_CNT = 0xC520u;
        RTWDOG_CNT = 0xD928u;
    }
    RTWDOG_TOVAL = 0xFFFFu;
    RTWDOG_CS = (RTWDOG_CS & ~(1u << 7)) | (1u << 5);
}

__attribute__((used, noreturn))
static void ks01_reset_c(void) {
    SYST_CSR = 0u;
    /* Clear any stale NVIC interrupt enables/pendings left by NXP Boot ROM */
    for (uint32_t i = 0; i < 5u; ++i) {
        (*(volatile uint32_t *)(0xE000E180u + i * 4u)) = 0xFFFFFFFFu;
        (*(volatile uint32_t *)(0xE000E280u + i * 4u)) = 0xFFFFFFFFu;
    }
    ks01_system_init();

    /* Copy .ocram_data from ITCM load address into OCRAM */
    uint32_t *src = &_eocram_load;
    uint32_t *dst = &_socram_data;
    while (dst < &_eocram_data) {
        *dst++ = *src++;
    }
    for (dst = &_socram_bss; dst < &_eocram_bss; ++dst) {
        *dst = 0u;
    }

    /* Copy .data from ITCM load address into DTCM */
    src = &_etext;
    dst = &_sdata;
    while (dst < &_edata) {
        *dst++ = *src++;
    }

    /* Zero .bss in DTCM */
    for (dst = &_sbss; dst < &_ebss; ++dst) {
        *dst = 0u;
    }

    /* Start 1 ms Cortex-M7 SysTick (~396 MHz Boot ROM default core clock) */
    SYST_RVR = 396000u - 1u;
    SYST_CVR = 0u;
    SYST_CSR = 7u; /* CLKSOURCE | TICKINT | ENABLE */

    __asm volatile("cpsie i");
    (void)main();
    for (;;) {
        __asm volatile("wfi");
    }
}

__attribute__((naked))
void Reset_Handler(void) {
    /* Exact V25 0x002414 entry: disable IRQs, set VTOR & MSP BEFORE any stack push */
    __asm volatile(
        "cpsid i\n"
        "ldr r0, =0xE000ED08\n"
        "ldr r1, =g_vectors\n"
        "str r1, [r0]\n"
        "ldr r2, [r1]\n"
        "msr msp, r2\n"
        "dsb\n"
        "isb\n"
        "bl ks01_reset_c\n"
        "b .\n"
    );
}

void Fault_Recovery_Handler(void) {
    /* Mute amp and reset DAC immediately to avoid a loud pop on fault reset. */
    ks01_bsp_set_amp_mute(true);
    ks01_bsp_set_dac_reset(false);
    /* Record fault in SRC_GPR4 so 3 consecutive crashes auto-enter USB Recovery. */
    ks01_safety_record_fault();
    SCB_AIRCR = 0x05FA0004u; /* SYSRESETREQ */
    for (;;) {
        __asm volatile("nop");
    }
}

void Default_Handler(void) {
    for (;;) {
        __asm volatile("wfi");
    }
}
