// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
pub const ART_WIDTH: usize = 128;
pub const ART_HEIGHT: usize = 32;
pub const ART_FRAME_BYTES: usize = 512;
pub const ART_MAX_FRAMES: usize = 15;

pub const WIDGET_TYPES: [&str; 14] = [
    "None",
    "Clock",
    "Rate",
    "Bit Depth",
    "Volume",
    "Temp",
    "Preset",
    "Filter",
    "Vol Curve",
    "Mini VU",
    "Now Playing",
    "PEQ State",
    "Mode",
    "Signal Path",
];

#[derive(Clone, Copy)]
pub struct WidgetItem {
    pub wtype: u8,
    pub x: u8,
    pub y: u8,     // 0..31 full pixel Y
    pub flags: u8, // bit0: 2x font, bit1: show seconds
}

#[derive(Clone)]
pub struct CustomArtState {
    pub frames: Vec<[u8; ART_FRAME_BYTES]>,
    pub active_frame: usize,
    pub fps: u8,
    pub screensaver_sec: u8,
    pub brush_px: usize,
    pub eraser: bool,
    pub drag_frame: Option<usize>,
    pub preview_play: bool,
    pub status: String,
    pub invert_import: bool,
    pub widgets: Vec<WidgetItem>,
    pub active_widget: usize,
    pub widget_snap: u8,
    pub widget_status: String,
}

impl Default for CustomArtState {
    fn default() -> Self {
        Self {
            frames: demo_wave(),
            active_frame: 0,
            fps: 6,
            screensaver_sec: 0,
            brush_px: 1,
            eraser: false,
            drag_frame: None,
            preview_play: true,
            status: String::new(),
            invert_import: false,
            widgets: widgets_clock_rate(),
            active_widget: 0,
            widget_snap: 2,
            widget_status: String::new(),
        }
    }
}

pub fn widget_size_px(wtype: u8, flags: u8) -> (u8, u8) {
    let big = (flags & 1) != 0;
    let sec = (flags & 2) != 0;
    let chars = match wtype {
        1 => if sec { 8 } else { 5 }, // Clock
        2 => 6,                       // Rate
        3 => 3,                       // Bit
        4 => 4,                       // Vol
        5 => 3,                       // Temp
        6 => 8,                       // Preset
        7 => 4,                       // Filter
        8 => 3,                       // Curve
        9 => return (48, 8),          // Mini VU
        10 => return (60, 8),         // Now Playing
        11 => 6,                      // PEQ State
        12 => 3,                      // Mode
        13 => return (71, 8),         // Signal Path
        _ => 1,
    };
    let cw = if big { 12u8 } else { 6u8 };
    let ch = if big { 14u8 } else { 7u8 };
    (((chars as u8).saturating_mul(cw)).min(128), ch)
}

pub fn glyph_5x7(c: char) -> [u8; 5] {
    let c = c.to_ascii_uppercase();
    const DIGITS: [[u8; 5]; 10] = [
        [0x3E, 0x51, 0x49, 0x45, 0x3E],
        [0x00, 0x42, 0x7F, 0x40, 0x00],
        [0x42, 0x61, 0x51, 0x49, 0x46],
        [0x21, 0x41, 0x45, 0x4B, 0x31],
        [0x18, 0x14, 0x12, 0x7F, 0x10],
        [0x27, 0x45, 0x45, 0x45, 0x39],
        [0x3C, 0x4A, 0x49, 0x49, 0x30],
        [0x01, 0x71, 0x09, 0x05, 0x03],
        [0x36, 0x49, 0x49, 0x49, 0x36],
        [0x06, 0x49, 0x49, 0x29, 0x1E],
    ];
    const ALPHA: [[u8; 5]; 26] = [
        [0x7E, 0x11, 0x11, 0x11, 0x7E],
        [0x7F, 0x49, 0x49, 0x49, 0x36],
        [0x3E, 0x41, 0x41, 0x41, 0x22],
        [0x7F, 0x41, 0x41, 0x22, 0x1C],
        [0x7F, 0x49, 0x49, 0x49, 0x41],
        [0x7F, 0x09, 0x09, 0x09, 0x01],
        [0x3E, 0x41, 0x49, 0x49, 0x7A],
        [0x7F, 0x08, 0x08, 0x08, 0x7F],
        [0x00, 0x41, 0x7F, 0x41, 0x00],
        [0x20, 0x40, 0x41, 0x3F, 0x01],
        [0x7F, 0x08, 0x14, 0x22, 0x41],
        [0x7F, 0x40, 0x40, 0x40, 0x40],
        [0x7F, 0x02, 0x0C, 0x02, 0x7F],
        [0x7F, 0x04, 0x08, 0x10, 0x7F],
        [0x3E, 0x41, 0x41, 0x41, 0x3E],
        [0x7F, 0x09, 0x09, 0x09, 0x06],
        [0x3E, 0x41, 0x51, 0x21, 0x5E],
        [0x7F, 0x09, 0x19, 0x29, 0x46],
        [0x46, 0x49, 0x49, 0x49, 0x31],
        [0x01, 0x01, 0x7F, 0x01, 0x01],
        [0x3F, 0x40, 0x40, 0x40, 0x3F],
        [0x1F, 0x20, 0x40, 0x20, 0x1F],
        [0x3F, 0x40, 0x38, 0x40, 0x3F],
        [0x63, 0x14, 0x08, 0x14, 0x63],
        [0x07, 0x08, 0x70, 0x08, 0x07],
        [0x61, 0x51, 0x49, 0x45, 0x43],
    ];
    match c {
        '0'..='9' => DIGITS[(c as u8 - b'0') as usize],
        'A'..='Z' => ALPHA[(c as u8 - b'A') as usize],
        '.' => [0x00, 0x60, 0x60, 0x00, 0x00],
        '-' => [0x00, 0x08, 0x08, 0x08, 0x00],
        '%' => [0x23, 0x13, 0x08, 0x64, 0x62],
        ':' => [0x00, 0x00, 0x36, 0x00, 0x00],
        '/' => [0x20, 0x10, 0x08, 0x04, 0x02],
        '(' => [0x00, 0x1C, 0x22, 0x41, 0x00],
        ')' => [0x00, 0x41, 0x22, 0x1C, 0x00],
        '&' => [0x36, 0x49, 0x55, 0x22, 0x50],
        '\'' => [0x00, 0x00, 0x03, 0x00, 0x00],
        ',' => [0x00, 0x50, 0x30, 0x00, 0x00],
        '!' => [0x00, 0x00, 0x5F, 0x00, 0x00],
        '?' => [0x02, 0x01, 0x51, 0x09, 0x06],
        '+' => [0x08, 0x08, 0x3E, 0x08, 0x08],
        '<' => [0x08, 0x14, 0x22, 0x41, 0x00],
        '>' => [0x00, 0x41, 0x22, 0x14, 0x08],
        '^' => [0x00, 0x00, 0x02, 0x05, 0x02],
        _ => [0u8; 5],
    }
}

pub fn clamp_widget(wd: &mut WidgetItem) {
    let (w, h) = widget_size_px(wd.wtype, wd.flags);
    wd.x = wd.x.min(128u8.saturating_sub(w));
    wd.y = wd.y.min(32u8.saturating_sub(h));
}

pub fn widgets_clock_rate() -> Vec<WidgetItem> {
    vec![
        WidgetItem { wtype: 1, x: 2, y: 2, flags: 1 },    // Clock 2x
        WidgetItem { wtype: 2, x: 76, y: 0, flags: 0 },   // Rate
        WidgetItem { wtype: 3, x: 108, y: 0, flags: 0 },  // Bit
        WidgetItem { wtype: 4, x: 76, y: 10, flags: 0 },  // Vol
        WidgetItem { wtype: 5, x: 108, y: 10, flags: 0 }, // Temp
        WidgetItem { wtype: 6, x: 2, y: 24, flags: 0 },   // Preset
    ]
}

pub fn widgets_mini_studio() -> Vec<WidgetItem> {
    vec![
        WidgetItem { wtype: 2, x: 2, y: 0, flags: 0 },    // Rate
        WidgetItem { wtype: 3, x: 34, y: 0, flags: 0 },   // Bit
        WidgetItem { wtype: 1, x: 96, y: 0, flags: 0 },   // Clock
        WidgetItem { wtype: 9, x: 2, y: 10, flags: 0 },   // Mini VU
        WidgetItem { wtype: 4, x: 72, y: 10, flags: 1 },  // Vol 2x
        WidgetItem { wtype: 13, x: 2, y: 23, flags: 0 },  // Signal Path
    ]
}

pub fn widgets_full_telemetry() -> Vec<WidgetItem> {
    vec![
        WidgetItem { wtype: 1, x: 2, y: 0, flags: 2 },    // Clock HH:MM:SS
        WidgetItem { wtype: 5, x: 104, y: 0, flags: 0 },  // Temp
        WidgetItem { wtype: 2, x: 2, y: 9, flags: 0 },    // Rate
        WidgetItem { wtype: 3, x: 36, y: 9, flags: 0 },   // Bit
        WidgetItem { wtype: 7, x: 64, y: 9, flags: 0 },   // Filter
        WidgetItem { wtype: 11, x: 2, y: 18, flags: 0 },  // PEQ
        WidgetItem { wtype: 8, x: 52, y: 18, flags: 0 },  // Curve
        WidgetItem { wtype: 4, x: 96, y: 18, flags: 0 },  // Vol
    ]
}

pub fn get_px(frame: &[u8; ART_FRAME_BYTES], x: usize, y: usize) -> bool {
    if x >= ART_WIDTH || y >= ART_HEIGHT {
        return false;
    }
    let page = y / 8;
    let bit = y % 8;
    (frame[page * ART_WIDTH + x] & (1u8 << bit)) != 0
}

pub fn set_px(frame: &mut [u8; ART_FRAME_BYTES], x: usize, y: usize, on: bool) {
    if x >= ART_WIDTH || y >= ART_HEIGHT {
        return;
    }
    let page = y / 8;
    let bit = y % 8;
    if on {
        frame[page * ART_WIDTH + x] |= 1u8 << bit;
    } else {
        frame[page * ART_WIDTH + x] &= !(1u8 << bit);
    }
}

pub fn demo_wave() -> Vec<[u8; ART_FRAME_BYTES]> {
    (0..6)
        .map(|f| {
            let mut buf = [0u8; ART_FRAME_BYTES];
            let phase = (f as f32 / 6.0) * std::f32::consts::TAU;
            for x in 0..ART_WIDTH {
                let t = (x as f32 / ART_WIDTH as f32) * std::f32::consts::TAU * 2.0 + phase;
                let y = (16.0 + t.sin() * 10.0).round().clamp(1.0, 30.0) as usize;
                set_px(&mut buf, x, y.saturating_sub(1), true);
                set_px(&mut buf, x, y, true);
                set_px(&mut buf, x, (y + 1).min(31), true);
                let y2 = (16.0 + (t + 1.5).cos() * 6.0).round().clamp(1.0, 30.0) as usize;
                if x % 2 == 0 {
                    set_px(&mut buf, x, y2, true);
                }
            }
            buf
        })
        .collect()
}

pub fn demo_heart() -> Vec<[u8; ART_FRAME_BYTES]> {
    let scales = [0.72_f32, 0.92, 1.08, 0.85];
    scales
        .iter()
        .map(|&sc| {
            let mut buf = [0u8; ART_FRAME_BYTES];
            for y in 0..ART_HEIGHT {
                for x in 0..ART_WIDTH {
                    let nx = ((x as f32 - 64.0) / (11.0 * sc)) * 1.0;
                    let ny = -((y as f32 - 15.0) / (11.0 * sc));
                    let a = nx * nx + ny * ny - 1.0;
                    if a * a * a - nx * nx * ny * ny * ny <= 0.0 {
                        set_px(&mut buf, x, y, true);
                    }
                }
            }
            buf
        })
        .collect()
}

pub fn demo_bounce() -> Vec<[u8; ART_FRAME_BYTES]> {
    (0..ART_MAX_FRAMES)
        .map(|f| {
            let mut buf = [0u8; ART_FRAME_BYTES];
            let t = f as f32 / (ART_MAX_FRAMES - 1) as f32;
            let cx = (18.0 + t * 92.0).round() as i32;
            let cy = (24.0 - (t * std::f32::consts::PI).sin() * 17.0).round() as i32;
            for dy in -4..=4 {
                for dx in -4..=4 {
                    if dx * dx + dy * dy <= 18 {
                        let px = cx + dx;
                        let py = cy + dy;
                        if (0..ART_WIDTH as i32).contains(&px) && (0..ART_HEIGHT as i32).contains(&py) {
                            set_px(&mut buf, px as usize, py as usize, true);
                        }
                    }
                }
            }
            for x in 4..(ART_WIDTH - 4) {
                set_px(&mut buf, x, 30, true);
            }
            buf
        })
        .collect()
}

/// Import a 1-bit binary PBM (P4) or uncompressed 24/32-bit BMP into a 128x32 OLED frame.
pub fn import_frame_bytes(data: &[u8], invert: bool) -> Result<[u8; ART_FRAME_BYTES], String> {
    if data.starts_with(b"P4") {
        return parse_pbm_p4(data, invert);
    }
    if data.len() >= 54 && &data[0..2] == b"BM" {
        return parse_bmp(data, invert);
    }
    Err("Supported formats: uncompressed 24/32-bit .bmp or binary .pbm (P4)".to_string())
}

fn parse_pbm_p4(data: &[u8], invert: bool) -> Result<[u8; ART_FRAME_BYTES], String> {
    let mut i = 2;
    let mut tokens = Vec::new();
    while tokens.len() < 2 && i < data.len() {
        while i < data.len() && data[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < data.len() && data[i] == b'#' {
            while i < data.len() && data[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < data.len() && !data[i].is_ascii_whitespace() {
            i += 1;
        }
        if start < i {
            tokens.push(std::str::from_utf8(&data[start..i]).map_err(|_| "Invalid PBM header")?);
        }
    }
    if tokens.len() < 2 {
        return Err("Incomplete PBM header".to_string());
    }
    let w: usize = tokens[0].parse().map_err(|_| "Invalid PBM width")?;
    let h: usize = tokens[1].parse().map_err(|_| "Invalid PBM height")?;
    if i < data.len() && data[i].is_ascii_whitespace() {
        i += 1;
    }
    let row_bytes = (w + 7) / 8;
    let bits = &data[i..];
    if bits.len() < row_bytes * h {
        return Err("Truncated PBM pixel data".to_string());
    }
    let mut frame = [0u8; ART_FRAME_BYTES];
    for y in 0..ART_HEIGHT {
        let sy = (y * h) / ART_HEIGHT;
        for x in 0..ART_WIDTH {
            let sx = (x * w) / ART_WIDTH;
            let raw = (bits[sy * row_bytes + sx / 8] >> (7 - (sx % 8))) & 1;
            let on = (raw != 0) ^ invert;
            set_px(&mut frame, x, y, on);
        }
    }
    Ok(frame)
}

fn parse_bmp(data: &[u8], invert: bool) -> Result<[u8; ART_FRAME_BYTES], String> {
    let pixel_off = u32::from_le_bytes([data[10], data[11], data[12], data[13]]) as usize;
    let w = i32::from_le_bytes([data[18], data[19], data[20], data[21]]);
    let h_signed = i32::from_le_bytes([data[22], data[23], data[24], data[25]]);
    let bpp = u16::from_le_bytes([data[28], data[29]]);
    let compression = u32::from_le_bytes([data[30], data[31], data[32], data[33]]);
    if compression != 0 || (bpp != 24 && bpp != 32) {
        return Err("BMP must be uncompressed 24-bit or 32-bit".to_string());
    }
    if w <= 0 || h_signed == 0 {
        return Err("Invalid BMP dimensions".to_string());
    }
    let w = w as usize;
    let h = h_signed.unsigned_abs() as usize;
    let top_down = h_signed < 0;
    let stride = ((w * (bpp as usize / 8)) + 3) & !3;
    if pixel_off + stride * h > data.len() {
        return Err("Truncated BMP pixel data".to_string());
    }
    let bpp_bytes = bpp as usize / 8;
    let mut frame = [0u8; ART_FRAME_BYTES];
    for y in 0..ART_HEIGHT {
        let sy = (y * h) / ART_HEIGHT;
        let row = if top_down { sy } else { h - 1 - sy };
        for x in 0..ART_WIDTH {
            let sx = (x * w) / ART_WIDTH;
            let idx = pixel_off + row * stride + sx * bpp_bytes;
            let b = data[idx] as u32;
            let g = data[idx + 1] as u32;
            let r = data[idx + 2] as u32;
            let luma = (299 * r + 587 * g + 114 * b) / 1000;
            let on = (luma >= 128) ^ invert;
            set_px(&mut frame, x, y, on);
        }
    }
    Ok(frame)
}
