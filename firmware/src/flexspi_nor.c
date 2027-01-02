// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "flexspi_nor.h"
#include "bsp_ks01.h"
#include <string.h>

#ifndef OPENKS01_HOST_TEST

#define REG32(addr) (*(volatile uint32_t *)(uintptr_t)(addr))

#define FLEXSPI_MCR0       (KS01_FLEXSPI_BASE + 0x000u)
#define FLEXSPI_MCR2       (KS01_FLEXSPI_BASE + 0x008u)
#define FLEXSPI_LUTKEY     (KS01_FLEXSPI_BASE + 0x018u)
#define FLEXSPI_LUTCR      (KS01_FLEXSPI_BASE + 0x01Cu)
#define FLEXSPI_FLSHA1CR0  (KS01_FLEXSPI_BASE + 0x060u)
#define FLEXSPI_FLSHA1CR1  (KS01_FLEXSPI_BASE + 0x070u)
#define FLEXSPI_IPCR0      (KS01_FLEXSPI_BASE + 0x0A0u)
#define FLEXSPI_IPCR1      (KS01_FLEXSPI_BASE + 0x0A4u)
#define FLEXSPI_IPCMD      (KS01_FLEXSPI_BASE + 0x0B0u)
#define FLEXSPI_INTR       (KS01_FLEXSPI_BASE + 0x014u)
#define FLEXSPI_IPRXFCR    (KS01_FLEXSPI_BASE + 0x0B8u)
#define FLEXSPI_IPTXFCR    (KS01_FLEXSPI_BASE + 0x0BCu)
#define FLEXSPI_STS0       (KS01_FLEXSPI_BASE + 0x0E0u)
#define FLEXSPI_RFDR0      (KS01_FLEXSPI_BASE + 0x100u)
#define FLEXSPI_TFDR0      (KS01_FLEXSPI_BASE + 0x180u)
#define FLEXSPI_LUT_BASE   (KS01_FLEXSPI_BASE + 0x200u)

#define FLEXSPI_LUT_KEY_VAL  0x5AF05AF0u
#define FLEXSPI_TIMEOUT      2000000u

/* Exact LUT sequences verified from KS01 V25 CORE.BIN (VA 0x19098) */
#define LUT_SEQ_READ       0u
#define LUT_SEQ_PP         4u
#define LUT_SEQ_CMD_ONLY   10u
#define LUT_SEQ_CMD_WRITE  11u
#define LUT_SEQ_CMD_READ   12u

static bool g_flexspi_ready = false;

static void flexspi_unlock_lut(void) {
    REG32(FLEXSPI_LUTKEY) = FLEXSPI_LUT_KEY_VAL;
    REG32(FLEXSPI_LUTCR)  = 0x2u; /* UNLOCK */
}

static void flexspi_lock_lut(void) {
    REG32(FLEXSPI_LUTKEY) = FLEXSPI_LUT_KEY_VAL;
    REG32(FLEXSPI_LUTCR)  = 0x1u; /* LOCK */
}

static void flexspi_write_lut_seq(uint32_t seq, uint32_t w0, uint32_t w1) {
    uint32_t base = FLEXSPI_LUT_BASE + seq * 16u;
    REG32(base + 0u)  = w0;
    REG32(base + 4u)  = w1;
    REG32(base + 8u)  = 0u;
    REG32(base + 12u) = 0u;
}

static int flexspi_wait_idle(void) {
    for (uint32_t t = 0; t < FLEXSPI_TIMEOUT; ++t) {
        if ((REG32(FLEXSPI_STS0) & 0x3u) == 0x3u) return 0;
    }
    return -1;
}

static int flexspi_ip_cmd(uint32_t addr, uint32_t seq_id, const uint8_t *tx, uint8_t *rx, uint32_t len) {
    if (!g_flexspi_ready) {
        if (flexspi_nor_init() != 0) return -1;
    }
    if (flexspi_wait_idle() != 0) return -1;

    REG32(FLEXSPI_INTR)    = 0x00000FFFu;
    REG32(FLEXSPI_IPRXFCR) = 0x1u; /* CLRIPRXF */
    REG32(FLEXSPI_IPTXFCR) = 0x1u; /* CLRIPTXF */

    REG32(FLEXSPI_IPCR0) = addr;
    REG32(FLEXSPI_IPCR1) = (seq_id << 16) | (len & 0xFFFFu);

    if (tx && len > 0u) {
        /* Exact NXP SDK FLEXSPI_WriteBlocking protocol: trigger IPCMD, then push TXWMRK+1 (8 bytes) per IPTXWE */
        REG32(FLEXSPI_IPCMD) = 0x1u; /* TRG */
        uint32_t pos = 0u;
        while (pos < len) {
            uint32_t t = 0u;
            while ((REG32(FLEXSPI_INTR) & ((1u << 6) | (1u << 3) | (1u << 1))) == 0u) {
                if (++t >= FLEXSPI_TIMEOUT) return -2;
            }
            uint32_t intr = REG32(FLEXSPI_INTR);
            if (intr & ((1u << 3) | (1u << 1))) {
                REG32(FLEXSPI_INTR) = 0x00000FFFu;
                return -4;
            }
            uint32_t rem = len - pos;
            uint32_t chunk = (rem > 8u) ? 8u : rem;
            for (uint32_t off = 0u; off < 8u; off += 4u) {
                uint32_t w = 0u;
                for (uint32_t b = 0u; b < 4u && off + b < chunk && pos < len; ++b, ++pos) {
                    w |= ((uint32_t)tx[pos] << (b * 8u));
                }
                REG32(FLEXSPI_TFDR0 + off) = w;
            }
            REG32(FLEXSPI_INTR) = (1u << 6); /* Clear IPTXWE -> hardware pushes 8 bytes into TX FIFO */
        }
    } else {
        REG32(FLEXSPI_IPCMD) = 0x1u; /* TRG */
        if (rx && len > 0u) {
            uint32_t pos = 0u;
            while (pos < len) {
                uint32_t t = 0u;
                while ((REG32(FLEXSPI_INTR) & ((1u << 5) | 1u)) == 0u) {
                    if (++t >= FLEXSPI_TIMEOUT) return -3;
                }
                uint32_t rem = len - pos;
                uint32_t chunk = (rem > 8u) ? 8u : rem;
                for (uint32_t off = 0u; off < chunk; off += 4u) {
                    uint32_t w = REG32(FLEXSPI_RFDR0 + off);
                    for (uint32_t b = 0; b < 4u && pos < len; ++b, ++pos) {
                        rx[pos] = (uint8_t)((w >> (b * 8u)) & 0xFFu);
                    }
                }
                REG32(FLEXSPI_INTR) = (1u << 5); /* IPRXWA */
            }
        }
    }

    for (uint32_t t = 0; t < FLEXSPI_TIMEOUT; ++t) {
        uint32_t intr = REG32(FLEXSPI_INTR);
        if (intr & 1u) { /* IPCMDDONE */
            REG32(FLEXSPI_INTR) = 0x00000FFFu;
            return flexspi_wait_idle();
        }
        if (intr & ((1u << 3) | (1u << 1))) { /* IPCMDERR | IPCMDGE */
            REG32(FLEXSPI_INTR) = 0x00000FFFu;
            return -4;
        }
    }
    return -5;
}

static int flexspi_write_enable(void) {
    return flexspi_ip_cmd(0x06u, LUT_SEQ_CMD_ONLY, NULL, NULL, 0u);
}

static void (*g_nor_yield_cb)(void) = NULL;

void flexspi_nor_set_yield_cb(void (*cb)(void)) {
    g_nor_yield_cb = cb;
}

static int flexspi_wait_wip(void) {
    for (uint32_t t = 0; t < 200000u; ++t) {
        if (g_nor_yield_cb) g_nor_yield_cb();
        uint8_t sr = 0u;
        if (flexspi_nor_read_sr(0u, &sr) != 0) return -1;
        if ((sr & 1u) == 0u) return 0;
    }
    return -2;
}

int flexspi_nor_init(void) {
    /* Ungate FLEXSPI clock in CCM_CCGR6 (bits 11:10) */
    REG32(0x400FC080u) |= (3u << 10);

    /* Ensure FlexSPI pads GPIO_SD_B1_06..11 are ALT1 (matching V25) */
    for (uint32_t i = 0; i < 6u; ++i) {
        REG32(KS01_IOMUXC_BASE + 0x1D4u + i * 4u) = 0x11u; /* ALT1 + SION */
        REG32(KS01_IOMUXC_BASE + 0x3C4u + i * 4u) = 0x10F1u;
    }

    /* Enable module if disabled (bounded timeout so cold boot never hangs if root clock is off) */
    REG32(FLEXSPI_MCR0) &= ~(1u << 1); /* Clear MDIS */
    REG32(FLEXSPI_MCR0) |= 1u;         /* SWRESET */
    for (uint32_t t = 0; t < FLEXSPI_TIMEOUT; ++t) {
        if ((REG32(FLEXSPI_MCR0) & 1u) == 0u) break;
    }
    if (REG32(FLEXSPI_MCR0) & 1u) return -1;

    /* Configure Flash A1 size (256 KB) and watermarks (8-byte RX/TX) */
    REG32(FLEXSPI_FLSHA1CR0) = 256u;
    REG32(FLEXSPI_FLSHA1CR1) = (3u << 5) | 3u;
    REG32(FLEXSPI_IPRXFCR)   = 0x0u; /* watermark = 8 bytes */
    REG32(FLEXSPI_IPTXFCR)   = 0x0u; /* watermark = 8 bytes */

    /* Load verified KS01 V25 LUT sequences (VA 0x19098) */
    flexspi_unlock_lut();
    flexspi_write_lut_seq(LUT_SEQ_READ,      0x08180403u, 0x00002404u);
    flexspi_write_lut_seq(LUT_SEQ_PP,        0x08180402u, 0x00002004u);
    flexspi_write_lut_seq(LUT_SEQ_CMD_ONLY,  0x00000808u, 0x00000000u);
    flexspi_write_lut_seq(LUT_SEQ_CMD_WRITE, 0x20040808u, 0x00000000u);
    flexspi_write_lut_seq(LUT_SEQ_CMD_READ,  0x24040808u, 0x00000000u);
    flexspi_lock_lut();

    g_flexspi_ready = true;
    return flexspi_wait_idle();
}

int flexspi_nor_read_id(uint16_t *id_out) {
    if (!id_out) return -1;
    uint8_t buf[5] = {0};
    /* Exact V25 0x0d388: opcode 0x90 + 5 bytes RX -> buf[3]=MFR, buf[4]=DEV */
    int rc = flexspi_ip_cmd(0x90u, LUT_SEQ_CMD_READ, NULL, buf, 5u);
    if (rc != 0) return rc;
    *id_out = (uint16_t)((uint16_t)buf[3] | ((uint16_t)buf[4] << 8));
    return 0;
}

int flexspi_nor_read_sr(uint8_t idx, uint8_t *val_out) {
    static const uint8_t k_sr_ops[3] = { 0x05u, 0x35u, 0x15u };
    if (!val_out || idx > 2u) return -1;
    return flexspi_ip_cmd(k_sr_ops[idx], LUT_SEQ_CMD_READ, NULL, val_out, 1u);
}

int flexspi_nor_write_sr(uint8_t idx, uint8_t val) {
    static const uint8_t k_wrsr_ops[2] = { 0x01u, 0x31u };
    if (idx > 1u) return -1;
    if (flexspi_write_enable() != 0) return -1;
    if (flexspi_ip_cmd(k_wrsr_ops[idx], LUT_SEQ_CMD_WRITE, &val, NULL, 1u) != 0) return -2;
    return flexspi_wait_wip();
}

int flexspi_nor_erase_sector_4k(uint32_t addr) {
    if (addr >= KS01_NOR_TOTAL_SIZE) return -1;
    if (flexspi_write_enable() != 0) return -1;
    uint8_t be24[3] = {
        (uint8_t)((addr >> 16) & 0xFFu),
        (uint8_t)((addr >> 8) & 0xFFu),
        (uint8_t)(addr & 0xFFu)
    };
    if (flexspi_ip_cmd(0x20u, LUT_SEQ_CMD_WRITE, be24, NULL, 3u) != 0) return -2;
    return flexspi_wait_wip();
}

int flexspi_nor_write_page(uint32_t addr, const uint8_t *data, uint32_t len) {
    if (!data || len == 0u || len > KS01_NOR_PAGE_SIZE || addr + len > KS01_NOR_TOTAL_SIZE) return -1;
    if (flexspi_write_enable() != 0) return -1;
    if (flexspi_ip_cmd(addr, LUT_SEQ_PP, data, NULL, len) != 0) return -2;
    return flexspi_wait_wip();
}

int flexspi_nor_write_4k(uint32_t addr, const uint8_t *data, uint32_t len) {
    if (!data || len == 0u || addr + len > KS01_NOR_TOTAL_SIZE) return -1;
    uint32_t off = 0u;
    while (off < len) {
        uint32_t chunk = len - off;
        if (chunk > KS01_NOR_PAGE_SIZE) chunk = KS01_NOR_PAGE_SIZE;
        int rc = flexspi_nor_write_page(addr + off, data + off, chunk);
        if (rc != 0) return rc;
        off += chunk;
    }
    return 0;
}

int flexspi_nor_read(uint32_t addr, uint8_t *out, uint32_t len) {
    if (!out || len == 0u || addr + len > KS01_NOR_TOTAL_SIZE) return -1;
    uint32_t off = 0u;
    while (off < len) {
        uint32_t chunk = len - off;
        if (chunk > KS01_NOR_PAGE_SIZE) chunk = KS01_NOR_PAGE_SIZE;
        int rc = flexspi_ip_cmd(addr + off, LUT_SEQ_READ, NULL, out + off, chunk);
        if (rc != 0) return rc;
        off += chunk;
    }
    return 0;
}

#else

static uint8_t g_mock_nor[KS01_NOR_TOTAL_SIZE];
static uint8_t g_mock_sr[3] = { 0u, 0u, 0u };
static bool    g_mock_inited = false;

void flexspi_nor_mock_reset(void) {
    memset(g_mock_nor, 0xFF, sizeof(g_mock_nor));
    memset(g_mock_sr, 0, sizeof(g_mock_sr));
    g_mock_inited = true;
}

uint8_t *flexspi_nor_mock_buf(void) {
    if (!g_mock_inited) flexspi_nor_mock_reset();
    return g_mock_nor;
}

int flexspi_nor_init(void) {
    if (!g_mock_inited) flexspi_nor_mock_reset();
    return 0;
}

int flexspi_nor_read_id(uint16_t *id_out) {
    if (!id_out) return -1;
    *id_out = 0x11EFu; /* Winbond W25Q20 = 256 KB (2 << 0x11) */
    return 0;
}

int flexspi_nor_read_sr(uint8_t idx, uint8_t *val_out) {
    if (!val_out || idx > 2u) return -1;
    *val_out = g_mock_sr[idx];
    return 0;
}

int flexspi_nor_write_sr(uint8_t idx, uint8_t val) {
    if (idx > 1u) return -1;
    g_mock_sr[idx] = val;
    return 0;
}

int flexspi_nor_erase_sector_4k(uint32_t addr) {
    if (!g_mock_inited) flexspi_nor_mock_reset();
    uint32_t base = addr & ~(KS01_NOR_SECTOR_SIZE - 1u);
    if (base + KS01_NOR_SECTOR_SIZE > KS01_NOR_TOTAL_SIZE) return -1;
    memset(g_mock_nor + base, 0xFF, KS01_NOR_SECTOR_SIZE);
    return 0;
}

int flexspi_nor_write_page(uint32_t addr, const uint8_t *data, uint32_t len) {
    if (!g_mock_inited) flexspi_nor_mock_reset();
    if (!data || addr + len > KS01_NOR_TOTAL_SIZE) return -1;
    for (uint32_t i = 0; i < len; ++i) g_mock_nor[addr + i] &= data[i];
    return 0;
}

int flexspi_nor_write_4k(uint32_t addr, const uint8_t *data, uint32_t len) {
    return flexspi_nor_write_page(addr, data, len);
}

int flexspi_nor_read(uint32_t addr, uint8_t *out, uint32_t len) {
    if (!g_mock_inited) flexspi_nor_mock_reset();
    if (!out || addr + len > KS01_NOR_TOTAL_SIZE) return -1;
    memcpy(out, g_mock_nor + addr, len);
    return 0;
}

#endif
