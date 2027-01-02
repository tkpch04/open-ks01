// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
#ifndef FLEXSPI_NOR_H
#define FLEXSPI_NOR_H

#include <stdbool.h>
#include <stdint.h>

#define KS01_FLEXSPI_BASE     0x402A8000u
#define KS01_NOR_SECTOR_SIZE  4096u
#define KS01_NOR_PAGE_SIZE    256u
#define KS01_NOR_TOTAL_SIZE   (256u * 1024u)

int flexspi_nor_init(void);
int flexspi_nor_read_id(uint16_t *id_out);
int flexspi_nor_read_sr(uint8_t idx, uint8_t *val_out);
int flexspi_nor_write_sr(uint8_t idx, uint8_t val);
int flexspi_nor_erase_sector_4k(uint32_t addr);
int flexspi_nor_write_page(uint32_t addr, const uint8_t *data, uint32_t len);
int flexspi_nor_write_4k(uint32_t addr, const uint8_t *data, uint32_t len);
int flexspi_nor_read(uint32_t addr, uint8_t *out, uint32_t len);
void flexspi_nor_set_yield_cb(void (*cb)(void));

#ifdef OPENKS01_HOST_TEST
void     flexspi_nor_mock_reset(void);
uint8_t *flexspi_nor_mock_buf(void);
#endif

#endif
