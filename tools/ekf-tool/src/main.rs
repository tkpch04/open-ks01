// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
mod ekf;

use std::{env, fs, process};

fn usage() -> ! {
    eprintln!("Usage:");
    eprintln!("  ekf-tool inspect <file.ekf>");
    eprintln!("  ekf-tool unpack  <file.ekf> <out.bin>");
    eprintln!("  ekf-tool pack    <core.bin> <out.ekf> [--label <str>] [--date YYYY-MM-DD] [--fw-ver <num>]");
    process::exit(1);
}

fn parse_date(s: &str) -> Result<(u16, u8, u8), String> {
    let mut parts = s.split('-');
    let y: u16 = parts
        .next()
        .ok_or("missing year")?
        .parse()
        .map_err(|_| "invalid year")?;
    let m: u8 = parts
        .next()
        .ok_or("missing month")?
        .parse()
        .map_err(|_| "invalid month")?;
    let d: u8 = parts
        .next()
        .ok_or("missing day")?
        .parse()
        .map_err(|_| "invalid day")?;
    Ok((y, m, d))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("");

    match cmd {
        "inspect" => {
            let path = args.get(2).ok_or("missing <file.ekf>")?;
            let bytes = fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
            let info = ekf::inspect_ekf(&bytes)?;
            println!("File:          {path}");
            println!("Total size:    {} bytes", info.total_size);
            println!("Label:         {}", info.label);
            println!("Build date:    {:04}-{:02}-{:02}", info.year, info.month, info.day);
            let fw_ver = info.version & 0xFFFF;
            if fw_ver > 0 {
                println!("Version:       0x{:08x} (FW v{})", info.version, fw_ver);
            } else {
                println!("Version:       0x{:08x}", info.version);
            }
            println!(
                "CRC32:         0x{:08x} ({})",
                info.stored_crc,
                if info.crc_valid { "OK" } else { "MISMATCH" }
            );
            println!("Entry:         {} ({} entries)", info.entry_name, info.entry_count);
            println!(
                "Payload:       {} bytes compressed -> {} bytes raw",
                info.compressed_size, info.uncompressed_size
            );
            println!(
                "Vector table:  SP=0x{:08x}, Reset_Handler=0x{:08x}",
                info.initial_sp, info.reset_handler
            );
            Ok(())
        }
        "unpack" => {
            let src = args.get(2).ok_or("missing <file.ekf>")?;
            let dst = args.get(3).ok_or("missing <out.bin>")?;
            let bytes = fs::read(src).map_err(|e| format!("read {src}: {e}"))?;
            let core = ekf::unpack_ekf(&bytes)?;
            fs::write(dst, &core).map_err(|e| format!("write {dst}: {e}"))?;
            println!("Unpacked {} bytes -> {dst}", core.len());
            Ok(())
        }
        "pack" => {
            let src = args.get(2).ok_or("missing <core.bin>")?;
            let dst = args.get(3).ok_or("missing <out.ekf>")?;
            let mut label = "EROS AM1".to_string();
            let mut date = (2026u16, 12u8, 30u8);
            let mut fw_ver = 0u16;
            let mut i = 4;
            while i < args.len() {
                match args[i].as_str() {
                    "--label" => {
                        label = args.get(i + 1).ok_or("missing --label value")?.clone();
                        i += 2;
                    }
                    "--date" => {
                        date = parse_date(args.get(i + 1).ok_or("missing --date value")?)?;
                        i += 2;
                    }
                    "--fw-ver" => {
                        fw_ver = args
                            .get(i + 1)
                            .ok_or("missing --fw-ver value")?
                            .trim_start_matches('v')
                            .parse::<u16>()
                            .map_err(|_| "invalid --fw-ver number")?;
                        i += 2;
                    }
                    other => return Err(format!("unknown flag: {other}")),
                }
            }
            let core = fs::read(src).map_err(|e| format!("read {src}: {e}"))?;
            let ekf_bytes = ekf::pack_ekf(&core, &label, date.0, date.1, date.2, fw_ver)?;
            fs::write(dst, &ekf_bytes).map_err(|e| format!("write {dst}: {e}"))?;
            println!("Packed {} bytes -> {dst} ({} bytes)", core.len(), ekf_bytes.len());
            Ok(())
        }
        _ => usage(),
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}
