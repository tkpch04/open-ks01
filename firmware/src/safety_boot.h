#ifndef SAFETY_BOOT_H
#define SAFETY_BOOT_H

#include <stdbool.h>
#include <stdint.h>

/* SNVS LPGPR persistent boot-health word (survives warm reset across crashes) */
#define KS01_SNVS_LPGPR_ADDR      0x400A8068u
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
