// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef SDP_RECOVERY_H
#define SDP_RECOVERY_H

#include <stdbool.h>
#include <stdint.h>

/* Standard NXP i.MX RT Serial Download Protocol (SDP over USB HID, VID 1FC9 / PID 0130) */
#define SDP_CMD_READ_REGISTER  0x0101u
#define SDP_CMD_WRITE_REGISTER 0x0202u
#define SDP_CMD_WRITE_FILE     0x0404u
#define SDP_CMD_ERROR_STATUS   0x0505u
#define SDP_CMD_JUMP_ADDRESS   0x0B0Bu
#define SDP_CMD_SKIP_DCD_HDR   0x0C0Cu

/* Verified F.Audio / USBADC_UpdateTool.exe FlexSPI NOR extensions (little-endian opcode) */
#define SDP_CMD_NOR_INIT_ID    0x15A0u
#define SDP_CMD_NOR_READ_SR    0x15A2u
#define SDP_CMD_NOR_ERASE_4K   0x15A3u
#define SDP_CMD_NOR_WRITE_4K   0x15A5u
#define SDP_CMD_NOR_READ       0x15A6u
#define SDP_CMD_NOR_WRITE_SR   0x15A7u
#define SDP_CMD_NOR_REBOOT     0x15A8u

#define SDP_HAB_OPEN           0x56787856u
#define SDP_ERROR_STATUS_OK    0xF0F0F0F0u
#define SDP_STATUS_COMPLETE    0x88888888u
#define SDP_WRITE_COMPLETE     0x128A8A12u
#define SDP_SKIP_DCD_OK        0x900DD009u

/* Allowed RAM targets for flashloader upload (DTCM + OCRAM) + read-only OCOTP UID */
#define SDP_DTCM_START         0x20000000u
#define SDP_DTCM_END           0x20020000u
#define SDP_OCRAM_START        0x20200000u
#define SDP_OCRAM_END          0x20240000u
#define SDP_OCOTP_START        0x401F4400u
#define SDP_OCOTP_END          0x401F4600u

#define SDP_NOR_BUF_SIZE       4096u

typedef struct {
    bool     rx_file_active;
    bool     rx_to_nor;
    uint32_t rx_addr;
    uint32_t rx_remaining;
    uint32_t rx_written;
    bool     jump_pending;
    uint32_t jump_entry_addr;
    bool     reset_pending;

    /* Streaming multi-packet Report ID 4 buffer for 0x15A6 Read NOR (up to 4096 bytes) */
    uint32_t tx_nor_total;
    uint32_t tx_nor_offset;
    uint8_t  nor_buf[SDP_NOR_BUF_SIZE];

    uint8_t *host_ram_override; /* Optional RAM buffer for host unit tests */
    uint32_t host_ram_base;
    uint32_t host_ram_size;
} sdp_state_t;

typedef struct {
    bool     send_rep3;
    uint8_t  rep3[4];  /* HAB status */
    bool     send_rep4;
    uint8_t  rep4[64]; /* Command status / first 64B data chunk */
    uint16_t rep4_len;
    bool     stream_nor_rep4; /* Follow Report ID 3 with 64-byte Report ID 4 chunks from st->nor_buf */
} sdp_reply_t;

void sdp_init(sdp_state_t *st);
bool sdp_addr_in_safe_ram(uint32_t addr, uint32_t len);
int  sdp_handle_hid_report(
    sdp_state_t *st,
    uint8_t report_id,
    const uint8_t *data,
    uint16_t len,
    sdp_reply_t *reply
);
bool sdp_next_nor_chunk(sdp_state_t *st, uint8_t out64[64]);
void sdp_execute_pending_jump(sdp_state_t *st);
void sdp_execute_pending_reset(sdp_state_t *st);

#endif
