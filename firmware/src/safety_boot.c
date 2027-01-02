// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "safety_boot.h"
#include "bsp_ks01.h"

#ifdef OPENKS01_HOST_TEST
static uint32_t g_mock_lpgpr = 0u;
static inline uint32_t lpgpr_read(void) { return g_mock_lpgpr; }
static inline void lpgpr_write(uint32_t v) { g_mock_lpgpr = v; }
#else
#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))
static inline uint32_t lpgpr_read(void) { return REG32(KS01_SNVS_LPGPR_ADDR); }
static inline void lpgpr_write(uint32_t v) { REG32(KS01_SNVS_LPGPR_ADDR) = v; }
#endif

ks01_boot_reason_t ks01_safety_check_boot(void) {
    /* Clear WDOG_RST_B reset latch in SRC_SRSR; fault counter below handles boot-loop recovery. */
    (void)ks01_bsp_consume_wdog_reset_flag();

    if (ks01_recovery_button_held()) {
        return KS01_BOOT_RECOVERY_BUTTON;
    }

    uint32_t reg = lpgpr_read();
    if ((reg & KS01_SAFETY_MAGIC_MASK) == KS01_SAFETY_MAGIC_VAL) {
        uint8_t flags = (uint8_t)((reg >> 8) & 0xFFu);
        uint8_t faults = (uint8_t)(reg & 0xFFu);
        if (flags == 0xAAu) {
            lpgpr_write(KS01_SAFETY_MAGIC_VAL);
            return KS01_BOOT_RECOVERY_HOST_CMD;
        }
        if (faults >= KS01_MAX_CONSEC_FAULTS) {
            lpgpr_write(KS01_SAFETY_MAGIC_VAL);
            return KS01_BOOT_RECOVERY_FAULT_LOOP;
        }
        /* Pre-increment tentative boot counter; cleared once main loop reaches healthy USB */
        lpgpr_write(KS01_SAFETY_MAGIC_VAL | (uint32_t)(faults + 1u));
    } else {
        lpgpr_write(KS01_SAFETY_MAGIC_VAL | 1u);
    }

    return KS01_BOOT_NORMAL;
}

void ks01_safety_mark_healthy(void) {
    lpgpr_write(KS01_SAFETY_MAGIC_VAL);
}

void ks01_safety_record_fault(void) {
    uint32_t reg = lpgpr_read();
    uint8_t faults = ((reg & KS01_SAFETY_MAGIC_MASK) == KS01_SAFETY_MAGIC_VAL)
                         ? (uint8_t)(reg & 0xFFu)
                         : 0u;
    if (faults < 0xFEu) faults++;
    lpgpr_write(KS01_SAFETY_MAGIC_VAL | faults);
}

void ks01_safety_request_bootloader_reboot(void) {
    lpgpr_write(KS01_SAFETY_MAGIC_VAL | (0xAAu << 8));
}
