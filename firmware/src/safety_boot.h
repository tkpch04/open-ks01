// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef SAFETY_BOOT_H
#define SAFETY_BOOT_H

#include <stdbool.h>
#include <stdint.h>

/* MIMXRT1052 SRC_GPR4 (0x400F802C): 1-cycle AHB persistent register (survives SYSRESETREQ & WDOG1,
 * untouched by single-core RT1052 Boot ROM, no 32 kHz SNVS_LP sync delay or zeroization). */
#define KS01_SNVS_LPGPR_ADDR      0x400F802Cu
#define KS01_SAFETY_MAGIC_MASK    0xFFFF0000u
#define KS01_SAFETY_MAGIC_VAL     0x4B530000u /* "KS" */
#define KS01_MAX_CONSEC_FAULTS    3u

typedef enum {
    KS01_BOOT_NORMAL = 0,
    KS01_BOOT_RECOVERY_BUTTON = 1,
    KS01_BOOT_RECOVERY_FAULT_LOOP = 2,
    KS01_BOOT_RECOVERY_HOST_CMD = 3
} ks01_boot_reason_t;

ks01_boot_reason_t ks01_safety_check_boot(void);
void ks01_safety_mark_healthy(void);
void ks01_safety_record_fault(void);
void ks01_safety_request_bootloader_reboot(void);

#endif
