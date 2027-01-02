// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#include "sdp_recovery.h"
#include "flexspi_nor.h"
#include <string.h>

static uint16_t rd_le16(const uint8_t *p) { return (uint16_t)(((uint16_t)p[1] << 8) | p[0]); }
static uint32_t rd_be32(const uint8_t *p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | p[3];
}
static void wr_le32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)(v & 0xFFu);
    p[1] = (uint8_t)((v >> 8) & 0xFFu);
    p[2] = (uint8_t)((v >> 16) & 0xFFu);
    p[3] = (uint8_t)((v >> 24) & 0xFFu);
}

void sdp_init(sdp_state_t *st) {
    if (st) memset(st, 0, sizeof(*st));
}

bool sdp_addr_in_safe_ram(uint32_t addr, uint32_t len) {
    if (len == 0u || addr + len < addr) return false;
    uint32_t end = addr + len;
    if (addr >= SDP_DTCM_START && end <= SDP_DTCM_END) return true;
    if (addr >= SDP_OCRAM_START && end <= SDP_OCRAM_END) return true;
    return false;
}

static bool sdp_addr_in_ocotp(uint32_t addr, uint32_t len) {
    if (len == 0u || addr + len < addr) return false;
    return (addr >= SDP_OCOTP_START) && ((addr + len) <= SDP_OCOTP_END);
}

static uint8_t *resolve_ram_ptr(sdp_state_t *st, uint32_t addr, uint32_t len, bool allow_ocotp) {
    if (st->host_ram_override) {
        if (addr >= st->host_ram_base && (addr - st->host_ram_base) + len <= st->host_ram_size) {
            return st->host_ram_override + (addr - st->host_ram_base);
        }
        return NULL;
    }
    if (sdp_addr_in_safe_ram(addr, len)) return (uint8_t *)(uintptr_t)addr;
    if (allow_ocotp && sdp_addr_in_ocotp(addr, len)) return (uint8_t *)(uintptr_t)addr;
    return NULL;
}

static void set_hab_and_status(sdp_reply_t *r, uint32_t status) {
    r->send_rep3 = true;
    wr_le32(r->rep3, SDP_HAB_OPEN);
    r->send_rep4 = true;
    r->rep4_len = 4u;
    wr_le32(r->rep4, status);
}

int sdp_handle_hid_report(
    sdp_state_t *st,
    uint8_t report_id,
    const uint8_t *data,
    uint16_t len,
    sdp_reply_t *reply
) {
    if (!st || !data || !reply) return -1;
    memset(reply, 0, sizeof(*reply));

    if (report_id == 2u) {
        /* Report ID 2: payload chunk (up to 1024 bytes) for WRITE_FILE or 0x15A5 NOR_WRITE_4K */
        if (!st->rx_file_active || st->rx_remaining == 0u) return -1;
        uint32_t chunk = (len > st->rx_remaining) ? st->rx_remaining : (uint32_t)len;

        if (st->rx_to_nor) {
            if (st->rx_written + chunk > SDP_NOR_BUF_SIZE) {
                st->rx_file_active = false;
                st->rx_to_nor = false;
                set_hab_and_status(reply, 0x00000001u);
                return -1;
            }
            memcpy(st->nor_buf + st->rx_written, data, chunk);
            st->rx_written += chunk;
            st->rx_remaining -= chunk;
            if (st->rx_remaining == 0u) {
                st->rx_file_active = false;
                st->rx_to_nor = false;
                int rc = flexspi_nor_write_4k(st->rx_addr, st->nor_buf, st->rx_written);
                set_hab_and_status(reply, (rc == 0) ? 0u : 1u);
                return rc;
            }
            return 0;
        }

        uint8_t *dst = resolve_ram_ptr(st, st->rx_addr + st->rx_written, chunk, false);
        if (!dst) {
            st->rx_file_active = false;
            set_hab_and_status(reply, 0x00000001u);
            return -1;
        }
        memcpy(dst, data, chunk);
        st->rx_written += chunk;
        st->rx_remaining -= chunk;
        if (st->rx_remaining == 0u) {
            st->rx_file_active = false;
            set_hab_and_status(reply, SDP_STATUS_COMPLETE);
        }
        return 0;
    }

    if (report_id != 1u || len < 16u) return -1;

    /* Note: standard NXP commands are symmetric (0x0101..0x0C0C); F.Audio NOR ops are LE (0x15A0..0x15A7) */
    uint16_t cmd   = rd_le16(&data[0]);
    uint32_t addr  = rd_be32(&data[2]);
    uint32_t count = rd_be32(&data[7]);
    uint32_t val   = rd_be32(&data[11]);

    switch (cmd) {
    case SDP_CMD_ERROR_STATUS:
        set_hab_and_status(reply, SDP_ERROR_STATUS_OK);
        return 0;

    case SDP_CMD_READ_REGISTER: {
        uint32_t n = (count == 0u || count > 64u) ? 4u : count;
        uint8_t *src = resolve_ram_ptr(st, addr, n, true);
        reply->send_rep3 = true;
        wr_le32(reply->rep3, SDP_HAB_OPEN);
        reply->send_rep4 = true;
        reply->rep4_len = (uint16_t)n;
        if (src) {
            memcpy(reply->rep4, src, n);
        } else if (sdp_addr_in_ocotp(addr, n)) {
            /* Host-test fallback for OCOTP UID reads when host_ram_override doesn't cover 0x401F4400 */
            memset(reply->rep4, 0, n);
        }
        return 0;
    }

    case SDP_CMD_WRITE_REGISTER: {
        uint8_t *dst = resolve_ram_ptr(st, addr, 4u, false);
        if (!dst) {
            set_hab_and_status(reply, 0x00000001u);
            return -1;
        }
        wr_le32(dst, val);
        set_hab_and_status(reply, SDP_WRITE_COMPLETE);
        return 0;
    }

    case SDP_CMD_WRITE_FILE:
        if (count == 0u || !resolve_ram_ptr(st, addr, count, false)) {
            set_hab_and_status(reply, 0x00000001u);
            return -1;
        }
        st->rx_file_active = true;
        st->rx_to_nor = false;
        st->rx_addr = addr;
        st->rx_remaining = count;
        st->rx_written = 0u;
        return 0;

    case SDP_CMD_JUMP_ADDRESS: {
        uint8_t *ivt = resolve_ram_ptr(st, addr, 32u, false);
        if (!ivt) {
            set_hab_and_status(reply, 0x00000002u);
            return -1;
        }
        uint32_t hdr = (uint32_t)ivt[0] | ((uint32_t)ivt[1] << 8) | ((uint32_t)ivt[2] << 16) | ((uint32_t)ivt[3] << 24);
        uint32_t entry = (uint32_t)ivt[4] | ((uint32_t)ivt[5] << 8) | ((uint32_t)ivt[6] << 16) | ((uint32_t)ivt[7] << 24);
        if ((hdr & 0xFEFF00FFu) != 0x402000D1u || !sdp_addr_in_safe_ram(entry & ~1u, 4u)) {
            set_hab_and_status(reply, 0x00000003u);
            return -1;
        }
        st->jump_pending = true;
        st->jump_entry_addr = entry | 1u;
        reply->send_rep3 = true;
        wr_le32(reply->rep3, SDP_HAB_OPEN);
        return 0;
    }

    /* ---- Verified F.Audio USBADC_UpdateTool.exe FlexSPI NOR Protocol ---- */
    case SDP_CMD_NOR_INIT_ID: {
        uint16_t flash_id = 0u;
        int rc = flexspi_nor_init();
        if (rc == 0) rc = flexspi_nor_read_id(&flash_id);
        set_hab_and_status(reply, (rc == 0) ? 0u : 1u);
        reply->rep4[4] = (uint8_t)(flash_id & 0xFFu);
        reply->rep4[5] = (uint8_t)(flash_id >> 8);
        reply->rep4_len = 6u;
        return rc;
    }

    case SDP_CMD_NOR_READ_SR: {
        uint8_t sr = 0u;
        int rc = flexspi_nor_read_sr((uint8_t)(addr & 0xFFu), &sr);
        set_hab_and_status(reply, (rc == 0) ? 0u : 1u);
        reply->rep4[4] = sr;
        reply->rep4_len = 5u;
        return rc;
    }

    case SDP_CMD_NOR_WRITE_SR: {
        /* USBADC_UpdateTool.exe writes value byte at data[11] (LE uint32 at offset +0xA9) */
        int rc = flexspi_nor_write_sr((uint8_t)(addr & 0xFFu), data[11]);
        set_hab_and_status(reply, (rc == 0) ? 0u : 1u);
        return rc;
    }

    case SDP_CMD_NOR_ERASE_4K: {
        int rc = flexspi_nor_erase_sector_4k(addr & 0x3FFFFFFFu);
        set_hab_and_status(reply, (rc == 0) ? 0u : 1u);
        return rc;
    }

    case SDP_CMD_NOR_WRITE_4K: {
        if (count == 0u || count > SDP_NOR_BUF_SIZE) {
            set_hab_and_status(reply, 0x00000001u);
            return -1;
        }
        st->rx_file_active = true;
        st->rx_to_nor = true;
        st->rx_addr = addr & 0x3FFFFFFFu;
        st->rx_remaining = count;
        st->rx_written = 0u;
        return 0;
    }

    case SDP_CMD_NOR_READ: {
        if (count == 0u || count > SDP_NOR_BUF_SIZE) {
            set_hab_and_status(reply, 0x00000001u);
            return -1;
        }
        int rc = flexspi_nor_read(addr & 0x3FFFFFFFu, st->nor_buf, count);
        if (rc != 0) {
            set_hab_and_status(reply, 1u);
            return rc;
        }
        st->tx_nor_total = count;
        st->tx_nor_offset = 0u;
        reply->send_rep3 = true;
        wr_le32(reply->rep3, SDP_HAB_OPEN);
        reply->stream_nor_rep4 = true;
        return 0;
    }

    case SDP_CMD_NOR_REBOOT:
        st->reset_pending = true;
        set_hab_and_status(reply, 0u);
        return 0;

    case SDP_CMD_SKIP_DCD_HDR:
        /* Standard NXP SDP SKIP_DCD_HEADER (0x0C0C) returns 0x900DD009 without resetting */
        set_hab_and_status(reply, SDP_SKIP_DCD_OK);
        return 0;

    default:
        set_hab_and_status(reply, 0x000000FFu);
        return -1;
    }
}

bool sdp_next_nor_chunk(sdp_state_t *st, uint8_t out64[64]) {
    if (!st || !out64 || st->tx_nor_offset >= st->tx_nor_total) return false;
    memset(out64, 0, 64u);
    uint32_t rem = st->tx_nor_total - st->tx_nor_offset;
    uint32_t n = (rem > 64u) ? 64u : rem;
    memcpy(out64, st->nor_buf + st->tx_nor_offset, n);
    st->tx_nor_offset += n;
    return true;
}

void sdp_execute_pending_jump(sdp_state_t *st) {
    if (!st || !st->jump_pending) return;
    st->jump_pending = false;
#ifndef OPENKS01_HOST_TEST
    __asm volatile("cpsid i");
    (*(volatile uint32_t *)0xE000E010u) = 0u; /* Stop SysTick */
    for (uint32_t i = 0; i < 5u; ++i) {
        (*(volatile uint32_t *)(0xE000E180u + i * 4u)) = 0xFFFFFFFFu; /* NVIC ICER */
        (*(volatile uint32_t *)(0xE000E280u + i * 4u)) = 0xFFFFFFFFu; /* NVIC ICPR */
    }
    uint32_t entry = st->jump_entry_addr;
    uint32_t vtor = (entry & ~0xFFFFu) + 0x2000u;
    (*(volatile uint32_t *)0xE000ED08u) = vtor; /* SCB_VTOR */
    uint32_t new_sp = (*(volatile uint32_t *)(uintptr_t)vtor);
    if (!((new_sp >= SDP_DTCM_START && new_sp <= SDP_DTCM_END) ||
          (new_sp >= SDP_OCRAM_START && new_sp <= SDP_OCRAM_END))) {
        new_sp = SDP_DTCM_END;
    }
    __asm volatile(
        "msr msp, %0\n"
        "dsb\n"
        "isb\n"
        "bx %1\n"
        :: "r"(new_sp), "r"(entry) : "memory"
    );
    for (;;) {}
#endif
}

void sdp_execute_pending_reset(sdp_state_t *st) {
    if (!st || !st->reset_pending) return;
    st->reset_pending = false;
#ifndef OPENKS01_HOST_TEST
    for (volatile uint32_t d = 0; d < 2000000u; ++d) {
        __asm volatile("nop");
    }
    __asm volatile("cpsid i");
    __asm volatile("dsb" ::: "memory");
    (*(volatile uint32_t *)0xE000ED0Cu) = 0x05FA0004u; /* SCB_AIRCR SYSRESETREQ */
    for (;;) {
        __asm volatile("nop");
    }
#endif
}
