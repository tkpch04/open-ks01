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
    pub page: u8,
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
            widget_status: String::new(),
        }
    }
}

pub fn widgets_clock_rate() -> Vec<WidgetItem> {
    vec![
        WidgetItem { wtype: 1, x: 2, page: 0, flags: 1 },   // Clock 2x
        WidgetItem { wtype: 2, x: 76, page: 0, flags: 0 },  // Rate
        WidgetItem { wtype: 3, x: 108, page: 0, flags: 0 }, // Bit
        WidgetItem { wtype: 4, x: 76, page: 1, flags: 0 },  // Vol
        WidgetItem { wtype: 5, x: 108, page: 1, flags: 0 }, // Temp
        WidgetItem { wtype: 6, x: 2, page: 3, flags: 0 },   // Preset
    ]
}

pub fn widgets_mini_studio() -> Vec<WidgetItem> {
    vec![
        WidgetItem { wtype: 2, x: 2, page: 0, flags: 0 },   // Rate
        WidgetItem { wtype: 3, x: 34, page: 0, flags: 0 },  // Bit
        WidgetItem { wtype: 1, x: 96, page: 0, flags: 0 },  // Clock
        WidgetItem { wtype: 9, x: 2, page: 1, flags: 0 },   // Mini VU
        WidgetItem { wtype: 4, x: 72, page: 1, flags: 1 },  // Vol 2x
        WidgetItem { wtype: 10, x: 2, page: 3, flags: 0 },  // Now Playing
    ]
}

pub fn widgets_full_telemetry() -> Vec<WidgetItem> {
    vec![
        WidgetItem { wtype: 1, x: 2, page: 0, flags: 2 },   // Clock HH:MM:SS
        WidgetItem { wtype: 5, x: 104, page: 0, flags: 0 }, // Temp
        WidgetItem { wtype: 2, x: 2, page: 1, flags: 0 },   // Rate
        WidgetItem { wtype: 3, x: 36, page: 1, flags: 0 },  // Bit
        WidgetItem { wtype: 7, x: 64, page: 1, flags: 0 },  // Filter
        WidgetItem { wtype: 11, x: 2, page: 2, flags: 0 },  // PEQ
        WidgetItem { wtype: 8, x: 52, page: 2, flags: 0 },  // Curve
        WidgetItem { wtype: 4, x: 96, page: 2, flags: 0 },  // Vol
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
