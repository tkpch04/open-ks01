// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use flate2::read::DeflateDecoder;
use std::io::Read;

pub const EKF_MAGIC: u32 = 0x1976_1024;
pub const EKF_HEADER_SIZE: usize = 0x13C;
pub const EKF_DATA_OFFSET: usize = EKF_HEADER_SIZE + 32 + 16;
const CZIP_MAGIC: &[u8; 8] = b"CZip1.00";

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct EkfInfo {
    pub total_size: usize,
    pub stored_crc: u32,
    pub computed_crc: u32,
    pub crc_valid: bool,
    pub version: u32,
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub label: String,
    pub entry_name: String,
    pub compressed_size: usize,
    pub uncompressed_size: usize,
    pub initial_sp: u32,
    pub reset_handler: u32,
}

/// KS01 EKF uses standard IEEE 802.3 CRC-32 without final XOR inversion (init = 0xFFFFFFFF).
pub fn ks01_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc
}

fn read_u32(buf: &[u8], off: usize) -> Result<u32, String> {
    buf.get(off..off + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| format!("unexpected EOF at 0x{off:x}"))
}

fn compute_file_crc(bytes: &[u8]) -> u32 {
    let mut copy = bytes.to_vec();
    if copy.len() >= 16 {
        copy[0x0C..0x10].fill(0);
    }
    ks01_crc32(&copy)
}

fn decompress_czip(blob: &[u8]) -> Result<Vec<u8>, String> {
    if blob.len() < 16 {
        return Err("CZip1.00 blob too small".to_string());
    }
    let stored_tail_crc = read_u32(blob, blob.len() - 4)?;
    let mut dec = DeflateDecoder::new(&blob[12..blob.len() - 4]);
    let mut out = Vec::new();
    dec.read_to_end(&mut out)
        .map_err(|e| format!("deflate decompress failed: {e}"))?;
    let calc_crc = ks01_crc32(&out);
    if stored_tail_crc != calc_crc {
        return Err(format!(
            "CZip1.00 trailing CRC mismatch: stored=0x{stored_tail_crc:08x}, calc=0x{calc_crc:08x}"
        ));
    }
    Ok(out)
}

pub fn inspect_ekf(bytes: &[u8]) -> Result<EkfInfo, String> {
    if bytes.len() < EKF_DATA_OFFSET + 12 {
        return Err(format!("file too small: {} bytes", bytes.len()));
    }
    let magic = read_u32(bytes, 0x00)?;
    if magic != EKF_MAGIC {
        return Err(format!("invalid EKF magic: 0x{magic:08x}"));
    }
    let hdr_size = read_u32(bytes, 0x04)? as usize;
    if hdr_size != EKF_HEADER_SIZE {
        return Err(format!("unexpected header size: 0x{hdr_size:x}"));
    }
    let total_size = read_u32(bytes, 0x08)? as usize;
    if total_size != bytes.len() {
        return Err(format!("size mismatch: header={total_size}, actual={}", bytes.len()));
    }

    let stored_crc = read_u32(bytes, 0x0C)?;
    let computed_crc = compute_file_crc(bytes);
    let version = read_u32(bytes, 0x10)?;
    let date_raw = read_u32(bytes, 0x14)?;

    let label_units: Vec<u16> = bytes[0x20..EKF_HEADER_SIZE]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    let label = String::from_utf16_lossy(&label_units);

    let uncomp_entry = read_u32(bytes, EKF_HEADER_SIZE + 0x10)? as usize;
    let name_off = read_u32(bytes, EKF_HEADER_SIZE + 0x14)? as usize;
    let data_off = read_u32(bytes, EKF_HEADER_SIZE + 0x18)? as usize;
    let data_len = read_u32(bytes, EKF_HEADER_SIZE + 0x1C)? as usize;

    let entry_name = bytes
        .get(name_off..name_off + 32)
        .map(|s| {
            let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
            String::from_utf8_lossy(&s[..end]).into_owned()
        })
        .ok_or_else(|| "invalid entry name offset".to_string())?;

    let blob = bytes
        .get(data_off..data_off + data_len)
        .ok_or_else(|| "invalid entry data range".to_string())?;
    if blob.len() < 12 || &blob[0..8] != CZIP_MAGIC {
        return Err("missing CZip1.00 magic in payload".to_string());
    }
    let uncomp_blob = read_u32(blob, 8)? as usize;
    let core = decompress_czip(blob)?;
    if core.len() != uncomp_entry || core.len() != uncomp_blob {
        return Err(format!(
            "uncompressed size mismatch: actual={}, entry={}, czip={}",
            core.len(),
            uncomp_entry,
            uncomp_blob
        ));
    }

    Ok(EkfInfo {
        total_size,
        stored_crc,
        computed_crc,
        crc_valid: stored_crc == computed_crc,
        version,
        year: (date_raw >> 16) as u16,
        month: ((date_raw >> 8) & 0xFF) as u8,
        day: (date_raw & 0xFF) as u8,
        label,
        entry_name,
        compressed_size: data_len,
        uncompressed_size: core.len(),
        initial_sp: read_u32(&core, 0).unwrap_or(0),
        reset_handler: read_u32(&core, 4).unwrap_or(0),
    })
}

pub fn unpack_ekf(bytes: &[u8]) -> Result<(EkfInfo, Vec<u8>), String> {
    let info = inspect_ekf(bytes)?;
    if !info.crc_valid {
        return Err(format!(
            "CRC mismatch: stored=0x{:08x}, computed=0x{:08x}",
            info.stored_crc, info.computed_crc
        ));
    }
    let data_off = read_u32(bytes, EKF_HEADER_SIZE + 0x18)? as usize;
    let data_len = read_u32(bytes, EKF_HEADER_SIZE + 0x1C)? as usize;
    let core = decompress_czip(&bytes[data_off..data_off + data_len])?;
    Ok((info, core))
}
