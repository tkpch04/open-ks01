// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::io::{Read, Write};

pub const EKF_MAGIC: u32 = 0x1976_1024;
pub const EKF_HEADER_SIZE: usize = 0x13C;
pub const EKF_ENTRY_SIZE: usize = 32;
pub const EKF_NAME_OFFSET: usize = EKF_HEADER_SIZE + EKF_ENTRY_SIZE;
pub const EKF_DATA_OFFSET: usize = EKF_NAME_OFFSET + 16;
pub const EKF_VERSION: u32 = 0x0001_0000;
const CZIP_MAGIC: &[u8; 8] = b"CZip1.00";
const ENTRY_NAME: &[u8; 16] = b"[CORE.BIN]\0\0\0\0\0\0";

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
    pub entry_count: u32,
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

pub fn inspect_ekf(bytes: &[u8]) -> Result<EkfInfo, String> {
    if bytes.len() < EKF_DATA_OFFSET + 12 {
        return Err(format!("file too small: {} bytes", bytes.len()));
    }
    let magic = read_u32(bytes, 0x00)?;
    if magic != EKF_MAGIC {
        return Err(format!("invalid EKF magic: 0x{magic:08x} (expected 0x{EKF_MAGIC:08x})"));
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
    let entry_count = read_u32(bytes, 0x1C)?;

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

    let initial_sp = read_u32(&core, 0).unwrap_or(0);
    let reset_handler = read_u32(&core, 4).unwrap_or(0);

    Ok(EkfInfo {
        total_size,
        stored_crc,
        computed_crc,
        crc_valid: stored_crc == computed_crc,
        version,
        year: (date_raw >> 16) as u16,
        month: ((date_raw >> 8) & 0xFF) as u8,
        day: (date_raw & 0xFF) as u8,
        entry_count,
        label,
        entry_name,
        compressed_size: data_len,
        uncompressed_size: core.len(),
        initial_sp,
        reset_handler,
    })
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

pub fn unpack_ekf(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let info = inspect_ekf(bytes)?;
    if !info.crc_valid {
        return Err(format!(
            "CRC mismatch: stored=0x{:08x}, computed=0x{:08x}",
            info.stored_crc, info.computed_crc
        ));
    }
    let data_off = read_u32(bytes, EKF_HEADER_SIZE + 0x18)? as usize;
    let data_len = read_u32(bytes, EKF_HEADER_SIZE + 0x1C)? as usize;
    decompress_czip(&bytes[data_off..data_off + data_len])
}

pub fn pack_ekf(
    core_bin: &[u8],
    label: &str,
    year: u16,
    month: u8,
    day: u8,
    fw_ver: u16,
) -> Result<Vec<u8>, String> {
    if core_bin.len() < 8 {
        return Err("core binary must be at least 8 bytes (ARM vector table)".to_string());
    }
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    enc.write_all(core_bin)
        .map_err(|e| format!("deflate write failed: {e}"))?;
    let deflated = enc
        .finish()
        .map_err(|e| format!("deflate finish failed: {e}"))?;

    let mut blob = Vec::with_capacity(12 + deflated.len() + 4);
    blob.extend_from_slice(CZIP_MAGIC);
    blob.extend_from_slice(&(core_bin.len() as u32).to_le_bytes());
    blob.extend_from_slice(&deflated);
    /* Official USBADC_UpdateTool.exe CZip1.00 inflater (0x4053a8) requires 4-byte trailing uninverted CRC32 of raw CORE.BIN! */
    blob.extend_from_slice(&ks01_crc32(core_bin).to_le_bytes());

    // Pad total size to 4-byte boundary like official EKF packages.
    let unpadded = EKF_DATA_OFFSET + blob.len();
    let total_size = (unpadded + 3) & !3;
    let mut out = vec![0u8; total_size];

    let date_raw = ((year as u32) << 16) | ((month as u32) << 8) | (day as u32);
    out[0x00..0x04].copy_from_slice(&EKF_MAGIC.to_le_bytes());
    out[0x04..0x08].copy_from_slice(&(EKF_HEADER_SIZE as u32).to_le_bytes());
    out[0x08..0x0C].copy_from_slice(&(total_size as u32).to_le_bytes());
    let ver_field = EKF_VERSION | (fw_ver as u32);
    out[0x10..0x14].copy_from_slice(&ver_field.to_le_bytes());
    out[0x14..0x18].copy_from_slice(&date_raw.to_le_bytes());
    out[0x1C..0x20].copy_from_slice(&1u32.to_le_bytes());

    for (idx, u) in label.encode_utf16().take((EKF_HEADER_SIZE - 0x20) / 2 - 1).enumerate() {
        let pos = 0x20 + idx * 2;
        out[pos..pos + 2].copy_from_slice(&u.to_le_bytes());
    }

    // Entry table at 0x13C
    const DEFAULT_FILETIME: u64 = 0x01DA_2B2D_3D6C_C9DD;
    out[EKF_HEADER_SIZE..EKF_HEADER_SIZE + 8].copy_from_slice(&DEFAULT_FILETIME.to_le_bytes());
    out[EKF_HEADER_SIZE + 8..EKF_HEADER_SIZE + 16].copy_from_slice(&DEFAULT_FILETIME.to_le_bytes());
    out[EKF_HEADER_SIZE + 16..EKF_HEADER_SIZE + 20]
        .copy_from_slice(&(core_bin.len() as u32).to_le_bytes());
    out[EKF_HEADER_SIZE + 20..EKF_HEADER_SIZE + 24]
        .copy_from_slice(&(EKF_NAME_OFFSET as u32).to_le_bytes());
    out[EKF_HEADER_SIZE + 24..EKF_HEADER_SIZE + 28]
        .copy_from_slice(&(EKF_DATA_OFFSET as u32).to_le_bytes());
    out[EKF_HEADER_SIZE + 28..EKF_HEADER_SIZE + 32]
        .copy_from_slice(&(blob.len() as u32).to_le_bytes());

    out[EKF_NAME_OFFSET..EKF_NAME_OFFSET + 16].copy_from_slice(ENTRY_NAME);
    out[EKF_DATA_OFFSET..EKF_DATA_OFFSET + blob.len()].copy_from_slice(&blob);

    let crc = ks01_crc32(&out);
    out[0x0C..0x10].copy_from_slice(&crc.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_pack_inspect_unpack() {
        let mut fake_core = vec![0xAAu8; 4096];
        fake_core[0..4].copy_from_slice(&0x2002_0000u32.to_le_bytes());
        fake_core[4..8].copy_from_slice(&0x0000_2415u32.to_le_bytes());

        let ekf = pack_ekf(&fake_core, "EROS AM1", 2026, 12, 29, 48).unwrap();
        let info = inspect_ekf(&ekf).unwrap();
        assert!(info.crc_valid);
        assert_eq!(info.label, "EROS AM1");
        assert_eq!(info.entry_name, "[CORE.BIN]");
        assert_eq!((info.year, info.month, info.day), (2026, 12, 29));
        assert_eq!(info.initial_sp, 0x2002_0000);
        assert_eq!(info.reset_handler, 0x0000_2415);

        let unpacked = unpack_ekf(&ekf).unwrap();
        assert_eq!(unpacked, fake_core);
    }

    #[test]
    fn detects_crc_corruption() {
        let fake_core = vec![0x11u8; 256];
        let mut ekf = pack_ekf(&fake_core, "EROS AM1", 2026, 1, 1, 0).unwrap();
        ekf[0x170] ^= 0xFF;
        let info = inspect_ekf(&ekf);
        assert!(info.is_err() || !info.unwrap().crc_valid);
        assert!(unpack_ekf(&ekf).is_err());
    }
}
