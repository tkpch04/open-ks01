// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use crate::ekf::{self, EkfInfo};
use hidapi::{HidApi, HidDevice};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const NXP_VID: u16 = 0x1FC9;
const NXP_PIDS: [u16; 2] = [0x0130, 0x0135];

const CMD_SKIP_DCD_HDR: u16 = 0x0C0C;
const CMD_NOR_INIT_ID: u16 = 0x15A0;
const CMD_NOR_ERASE_4K: u16 = 0x15A3;
const CMD_NOR_WRITE_4K: u16 = 0x15A5;
const CMD_NOR_READ: u16 = 0x15A6;
const CMD_NOR_REBOOT: u16 = 0x15A8;
const SDP_SKIP_DCD_OK: u32 = 0x900D_D009;

const STOCK_KS01_VID: u16 = 0x20B1;
const STOCK_KS01_PID: u16 = 0x0008;
const STOCK_KS01_BCD: u16 = 0x06C5;

const SECTOR_SIZE: usize = 4096;
const IVT_ADDR: u32 = 0x1000;
const CORE_BASE_ADDR: u32 = 0x2000;
const MAX_SAFE_CORE: usize = 0x3D000; // Leave last 4KB sector (0x3F000) untouched for user config

#[derive(Debug, Clone)]
pub struct FlashProgress {
    pub running: bool,
    pub done: bool,
    pub ok: bool,
    pub progress: f32,
    pub stage: String,
    pub logs: Vec<String>,
}

impl Default for FlashProgress {
    fn default() -> Self {
        Self {
            running: false,
            done: false,
            ok: false,
            progress: 0.0,
            stage: "Idle".to_string(),
            logs: Vec::new(),
        }
    }
}

fn push_log(state: &Arc<Mutex<FlashProgress>>, msg: impl Into<String>) {
    if let Ok(mut s) = state.lock() {
        let m = msg.into();
        s.stage = m.clone();
        s.logs.push(m);
    }
}

fn set_progress(state: &Arc<Mutex<FlashProgress>>, frac: f32) {
    if let Ok(mut s) = state.lock() {
        s.progress = frac.clamp(0.0, 1.0);
    }
}

#[cfg(windows)]
mod stock_usb {
    use super::{STOCK_KS01_BCD, STOCK_KS01_PID, STOCK_KS01_VID};
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct SpDeviceInterfaceData {
        cb_size: u32,
        interface_class_guid: Guid,
        flags: u32,
        reserved: usize,
    }

    const GUID_DEVINTERFACE_USB_HUB: Guid = Guid {
        data1: 0xF18A_0E88,
        data2: 0xC30C,
        data3: 0x11D0,
        data4: [0x88, 0x15, 0x00, 0xA0, 0xC9, 0x06, 0xBE, 0xD8],
    };

    const DIGCF_PRESENT_INTERFACE: u32 = 0x12;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_RW: u32 = 0x03;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE: isize = -1;

    const IOCTL_USB_GET_NODE_INFORMATION: u32 = 0x0022_0408;
    const IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION: u32 = 0x0022_0410;
    const IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX: u32 = 0x0022_0448;

    #[link(name = "setupapi")]
    extern "system" {
        fn SetupDiGetClassDevsW(
            class_guid: *const Guid,
            enumerator: *const u16,
            hwnd_parent: *mut c_void,
            flags: u32,
        ) -> isize;
        fn SetupDiEnumDeviceInterfaces(
            dev_info_set: isize,
            dev_info_data: *mut c_void,
            interface_class_guid: *const Guid,
            member_index: u32,
            dev_interface_data: *mut SpDeviceInterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            dev_info_set: isize,
            dev_interface_data: *mut SpDeviceInterfaceData,
            detail_data: *mut u8,
            detail_size: u32,
            required_size: *mut u32,
            dev_info_data: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(dev_info_set: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attrs: *mut c_void,
            creation_disp: u32,
            flags_and_attrs: u32,
            template_file: isize,
        ) -> isize;
        fn DeviceIoControl(
            handle: isize,
            ioctl: u32,
            in_buf: *const c_void,
            in_size: u32,
            out_buf: *mut c_void,
            out_size: u32,
            bytes_returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    // Stock KS01 enters its built-in SDP bootloader (1FC9:0130) on GET_DESCRIPTOR(STRING, 0xD9, wLength=0x234)
    pub fn trigger_stock_bootloader() -> bool {
        unsafe {
            let hdev = SetupDiGetClassDevsW(
                &GUID_DEVINTERFACE_USB_HUB,
                null(),
                null_mut(),
                DIGCF_PRESENT_INTERFACE,
            );
            if hdev == INVALID_HANDLE || hdev == 0 {
                return false;
            }
            let mut triggered = false;
            let mut idx = 0u32;
            loop {
                let mut did = SpDeviceInterfaceData {
                    cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                    interface_class_guid: Guid { data1: 0, data2: 0, data3: 0, data4: [0; 8] },
                    flags: 0,
                    reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(
                    hdev,
                    null_mut(),
                    &GUID_DEVINTERFACE_USB_HUB,
                    idx,
                    &mut did,
                ) == 0
                {
                    break;
                }
                idx += 1;

                let mut req_len = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &mut did,
                    null_mut(),
                    0,
                    &mut req_len,
                    null_mut(),
                );
                if req_len < 8 {
                    continue;
                }
                let mut detail = vec![0u8; req_len as usize];
                let cb_size: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
                detail[0..4].copy_from_slice(&cb_size.to_le_bytes());
                if SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &mut did,
                    detail.as_mut_ptr(),
                    req_len,
                    null_mut(),
                    null_mut(),
                ) == 0
                {
                    continue;
                }
                let path_ptr = detail.as_ptr().add(4) as *const u16;
                let hub = CreateFileW(
                    path_ptr,
                    GENERIC_WRITE,
                    FILE_SHARE_RW,
                    null_mut(),
                    OPEN_EXISTING,
                    0,
                    0,
                );
                if hub == INVALID_HANDLE || hub == 0 {
                    continue;
                }

                let mut node_info = [0u8; 76];
                let mut ret = 0u32;
                if DeviceIoControl(
                    hub,
                    IOCTL_USB_GET_NODE_INFORMATION,
                    node_info.as_ptr() as *const c_void,
                    node_info.len() as u32,
                    node_info.as_mut_ptr() as *mut c_void,
                    node_info.len() as u32,
                    &mut ret,
                    null_mut(),
                ) != 0
                {
                    let num_ports = node_info[6] as u32;
                    for port in 1..=num_ports {
                        let mut conn = [0u8; 512];
                        conn[0..4].copy_from_slice(&port.to_le_bytes());
                        if DeviceIoControl(
                            hub,
                            IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
                            conn.as_ptr() as *const c_void,
                            conn.len() as u32,
                            conn.as_mut_ptr() as *mut c_void,
                            conn.len() as u32,
                            &mut ret,
                            null_mut(),
                        ) == 0
                        {
                            continue;
                        }
                        let vid = u16::from_le_bytes([conn[12], conn[13]]);
                        let pid = u16::from_le_bytes([conn[14], conn[15]]);
                        let bcd = u16::from_le_bytes([conn[16], conn[17]]);
                        if vid == STOCK_KS01_VID && pid == STOCK_KS01_PID && bcd == STOCK_KS01_BCD {
                            let mut req = [0u8; 0x10B];
                            req[0..4].copy_from_slice(&port.to_le_bytes());
                            req[6..8].copy_from_slice(&0x03D9u16.to_le_bytes());
                            req[8..10].copy_from_slice(&0x0409u16.to_le_bytes());
                            req[10..12].copy_from_slice(&0x0234u16.to_le_bytes());
                            let _ = DeviceIoControl(
                                hub,
                                IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION,
                                req.as_ptr() as *const c_void,
                                req.len() as u32,
                                req.as_mut_ptr() as *mut c_void,
                                req.len() as u32,
                                &mut ret,
                                null_mut(),
                            );
                            triggered = true;
                            break;
                        }
                    }
                }
                CloseHandle(hub);
                if triggered {
                    break;
                }
            }
            SetupDiDestroyDeviceInfoList(hdev);
            triggered
        }
    }
}

#[cfg(not(windows))]
mod stock_usb {
    pub fn trigger_stock_bootloader() -> bool {
        false
    }
}

fn open_sdp_device(wait_timeout: Duration) -> Result<HidDevice, String> {
    let deadline = Instant::now() + wait_timeout;
    loop {
        if let Ok(api) = HidApi::new() {
            if let Some(info) = api
                .device_list()
                .find(|d| d.vendor_id() == NXP_VID && NXP_PIDS.contains(&d.product_id()))
            {
                if let Ok(dev) = api.open_path(info.path()) {
                    return Ok(dev);
                }
            }
        }
        if Instant::now() >= deadline {
            return Err("Timed out waiting for NXP SDP Bootloader (1FC9:0130).".to_string());
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn send_sdp_cmd(dev: &HidDevice, opcode: u16, addr: u32, count: u32) -> Result<(), String> {
    // Report ID 1 = 16-byte command payload (padded with 0 to fit OS HID report size)
    let mut pkt = [0u8; 17];
    pkt[0] = 0x01;
    pkt[1..3].copy_from_slice(&opcode.to_le_bytes());
    pkt[3..7].copy_from_slice(&addr.to_be_bytes());
    pkt[7] = 0x00;
    pkt[8..12].copy_from_slice(&count.to_be_bytes());
    dev.write(&pkt)
        .map_err(|e| format!("SDP write cmd 0x{opcode:04X} failed: {e}"))?;
    Ok(())
}

fn read_report(dev: &HidDevice, expected_id: u8, timeout_ms: i32) -> Result<Vec<u8>, String> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(200) as u64);
    let mut buf = [0u8; 65];
    loop {
        let n = dev
            .read_timeout(&mut buf, 250)
            .map_err(|e| format!("SDP read failed: {e}"))?;
        if n > 0 && buf[0] == expected_id {
            return Ok(buf[1..n].to_vec());
        }
        if Instant::now() >= deadline {
            return Err(format!("Timeout waiting for SDP Report ID {expected_id}"));
        }
    }
}

fn nor_init_id(dev: &HidDevice) -> Result<u16, String> {
    send_sdp_cmd(dev, CMD_NOR_INIT_ID, 0, 0)?;
    let _hab = read_report(dev, 3, 2000)?;
    let r4 = read_report(dev, 4, 2000)?;
    if r4.len() < 6 {
        return Err("Short response from NOR_INIT_ID".to_string());
    }
    let status = u32::from_le_bytes([r4[0], r4[1], r4[2], r4[3]]);
    if status != 0 {
        return Err(format!("NOR_INIT_ID returned error 0x{status:08X}"));
    }
    Ok(u16::from_le_bytes([r4[4], r4[5]]))
}

fn nor_read(dev: &HidDevice, addr: u32, len: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(len);
    let mut off = 0usize;
    while off < len {
        let chunk = (len - off).min(SECTOR_SIZE);
        send_sdp_cmd(dev, CMD_NOR_READ, addr + off as u32, chunk as u32)?;
        let _hab = read_report(dev, 3, 2000)?;
        let mut got = 0usize;
        while got < chunk {
            let r4 = read_report(dev, 4, 2000)?;
            let take = r4.len().min(chunk - got);
            out.extend_from_slice(&r4[..take]);
            got += take;
        }
        off += chunk;
    }
    Ok(out)
}

fn nor_erase_4k(dev: &HidDevice, addr: u32) -> Result<(), String> {
    send_sdp_cmd(dev, CMD_NOR_ERASE_4K, addr, 0)?;
    let _hab = read_report(dev, 3, 4000)?;
    let r4 = read_report(dev, 4, 4000)?;
    let status = if r4.len() >= 4 {
        u32::from_le_bytes([r4[0], r4[1], r4[2], r4[3]])
    } else {
        1
    };
    if status != 0 {
        return Err(format!("Erase 0x{addr:05X} failed (status 0x{status:08X})"));
    }
    Ok(())
}

fn nor_write_4k(dev: &HidDevice, addr: u32, data: &[u8]) -> Result<(), String> {
    send_sdp_cmd(dev, CMD_NOR_WRITE_4K, addr, data.len() as u32)?;
    let mut off = 0usize;
    while off < data.len() {
        let take = (data.len() - off).min(1024);
        let mut pkt = [0u8; 1025];
        pkt[0] = 0x02; // Report ID 2 (1024B payload chunk)
        pkt[1..1 + take].copy_from_slice(&data[off..off + take]);
        dev.write(&pkt)
            .map_err(|e| format!("NOR write chunk @0x{:05X} failed: {e}", addr + off as u32))?;
        off += take;
    }
    let _hab = read_report(dev, 3, 4000)?;
    let r4 = read_report(dev, 4, 4000)?;
    let status = if r4.len() >= 4 {
        u32::from_le_bytes([r4[0], r4[1], r4[2], r4[3]])
    } else {
        1
    };
    if status != 0 {
        return Err(format!("Write 0x{addr:05X} failed (status 0x{status:08X})"));
    }
    Ok(())
}

pub fn load_ekf_file(path: &str) -> Result<(EkfInfo, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Read failed: {e}"))?;
    ekf::unpack_ekf(&bytes)
}

pub fn start_flash_job(
    path: String,
    state: Arc<Mutex<FlashProgress>>,
    reboot_cb_done: bool,
) {
    {
        let mut s = state.lock().unwrap();
        s.running = true;
        s.done = false;
        s.ok = false;
        s.progress = 0.02;
        s.logs.clear();
        s.stage = "Validating EKF...".to_string();
    }

    thread::spawn(move || {
        let res = run_flash_flow(&path, &state, reboot_cb_done);
        if let Ok(mut s) = state.lock() {
            s.running = false;
            s.done = true;
            match res {
                Ok(msg) => {
                    s.ok = true;
                    s.progress = 1.0;
                    s.stage = msg.clone();
                    s.logs.push(msg);
                }
                Err(e) => {
                    s.ok = false;
                    s.stage = format!("ERROR: {e}");
                    s.logs.push(format!("ERROR: {e}"));
                }
            }
        }
    });
}

fn run_flash_flow(
    path: &str,
    state: &Arc<Mutex<FlashProgress>>,
    waited_for_reboot: bool,
) -> Result<String, String> {
    let (info, core) = load_ekf_file(path)?;
    if core.len() > MAX_SAFE_CORE {
        return Err(format!("CORE.BIN too large ({} bytes > max {})", core.len(), MAX_SAFE_CORE));
    }
    push_log(
        state,
        format!(
            "Verified EKF: {} ({} B raw, CRC 0x{:08X}, SP=0x{:08X})",
            info.label, info.uncompressed_size, info.stored_crc, info.initial_sp
        ),
    );
    set_progress(state, 0.06);

    let dev = if let Ok(d) = open_sdp_device(Duration::from_millis(400)) {
        d
    } else {
        let mut wait_dur = if waited_for_reboot {
            push_log(state, "Waiting for OpenKS01 Bootloader (1FC9:0130)...");
            Duration::from_secs(6)
        } else if stock_usb::trigger_stock_bootloader() {
            push_log(state, "Found stock KS01 (20B1:0008) - switching to bootloader...");
            Duration::from_secs(8)
        } else {
            push_log(state, "Waiting for NXP SDP Bootloader (1FC9:0130)...");
            Duration::from_secs(2)
        };
        match open_sdp_device(wait_dur) {
            Ok(d) => d,
            Err(_) if waited_for_reboot && stock_usb::trigger_stock_bootloader() => {
                push_log(state, "Found stock KS01 (20B1:0008) - switching to bootloader...");
                wait_dur = Duration::from_secs(8);
                open_sdp_device(wait_dur).map_err(|_| {
                    "Timed out waiting for KS01 Bootloader (1FC9:0130). Connect KS01 or hold the button near the USB-C port while plugging in USB-C.".to_string()
                })?
            }
            Err(_) => {
                return Err(
                    "Timed out waiting for KS01 Bootloader (1FC9:0130). Connect KS01 (stock or OpenKS01) or hold the button near the USB-C port while plugging in USB-C.".to_string()
                );
            }
        }
    };

    let flash_id = nor_init_id(&dev)?;
    push_log(state, format!("Connected! SPI NOR Flash ID: 0x{flash_id:04X}"));
    set_progress(state, 0.12);

    // Validate IVT@0x1000 first (never touch FCB@0x0000; write & verify CORE.BIN first before touching IVT!)
    let mut ivt_sector = nor_read(&dev, IVT_ADDR, SECTOR_SIZE)?;
    let ivt_hdr = u32::from_le_bytes([ivt_sector[0], ivt_sector[1], ivt_sector[2], ivt_sector[3]]);
    if (ivt_hdr & 0xFEFF_00FF) != 0x4020_00D1 {
        return Err(format!("Unexpected IVT header at 0x1000: 0x{ivt_hdr:08X} (aborted safely)"));
    }
    let aligned_core = (core.len() + SECTOR_SIZE - 1) & !(SECTOR_SIZE - 1);
    let boot_len = (0x2000 + aligned_core) as u32;
    let old_boot_len = u32::from_le_bytes([
        ivt_sector[0x24],
        ivt_sector[0x25],
        ivt_sector[0x26],
        ivt_sector[0x27],
    ]);
    push_log(state, format!("IVT OK (0x{ivt_hdr:08X}, boot_len=0x{old_boot_len:X})"));
    set_progress(state, 0.16);

    // Erase, write, and byte-verify every 4KB sector of CORE.BIN at 0x2000+ FIRST
    let total_sectors = aligned_core / SECTOR_SIZE;
    for s in 0..total_sectors {
        let addr = CORE_BASE_ADDR + (s * SECTOR_SIZE) as u32;
        let src_start = s * SECTOR_SIZE;
        let src_end = (src_start + SECTOR_SIZE).min(core.len());
        let mut page = vec![0xFFu8; SECTOR_SIZE];
        let copy_len = src_end - src_start;
        page[..copy_len].copy_from_slice(&core[src_start..src_end]);

        push_log(state, format!("Flashing sector {}/{total_sectors} (0x{addr:05X})...", s + 1));
        nor_erase_4k(&dev, addr)?;
        nor_write_4k(&dev, addr, &page)?;

        let readback = nor_read(&dev, addr, SECTOR_SIZE)?;
        if readback != page {
            return Err(format!("Verify mismatch at sector 0x{addr:05X}!"));
        }
        let frac = 0.16 + 0.78 * ((s + 1) as f32 / total_sectors as f32);
        set_progress(state, frac);
    }

    // Only update IVT boot_len if existing BootData is valid and smaller than new CORE.BIN
    if old_boot_len != 0xFFFF_FFFF && boot_len > old_boot_len {
        push_log(state, format!("Updating IVT boot_len: 0x{old_boot_len:X} -> 0x{boot_len:X}"));
        ivt_sector[0x24..0x28].copy_from_slice(&boot_len.to_le_bytes());
        nor_erase_4k(&dev, IVT_ADDR)?;
        nor_write_4k(&dev, IVT_ADDR, &ivt_sector)?;
        let verify_ivt = nor_read(&dev, IVT_ADDR, 64)?;
        if verify_ivt[..] != ivt_sector[..64] {
            return Err("IVT verification mismatch!".to_string());
        }
    }
    set_progress(state, 0.98);

    // Safe reboot: send 0x0C0C first (reboots stock SDP with status=0, returns 0x900DD009 on OpenKS01).
    // Never send 0x15A8 to stock SDP where 0x15A8 is SPI NOR Chip Erase.
    let rebooted = if send_sdp_cmd(&dev, CMD_SKIP_DCD_HDR, 0, 0).is_ok() {
        let _ = read_report(&dev, 3, 1500);
        let skip_status = read_report(&dev, 4, 1500)
            .ok()
            .and_then(|r4| (r4.len() >= 4).then(|| u32::from_le_bytes([r4[0], r4[1], r4[2], r4[3]])));
        match skip_status {
            Some(0) => true,
            Some(SDP_SKIP_DCD_OK) => {
                if send_sdp_cmd(&dev, CMD_NOR_REBOOT, 0, 0).is_ok() {
                    let _ = read_report(&dev, 3, 1000);
                    read_report(&dev, 4, 1000)
                        .ok()
                        .and_then(|r4| (r4.len() >= 4).then(|| u32::from_le_bytes([r4[0], r4[1], r4[2], r4[3]]) == 0))
                        .unwrap_or(false)
                } else {
                    false
                }
            }
            _ => false,
        }
    } else {
        false
    };

    if rebooted {
        Ok(format!(
            "SUCCESS! Flashed & verified {total_sectors} sectors ({} KB). Rebooting KS01...",
            aligned_core / 1024
        ))
    } else {
        Ok(format!(
            "SUCCESS! Flashed & verified {total_sectors} sectors ({} KB). Unplug & replug USB-C to boot.",
            aligned_core / 1024
        ))
    }
}

#[cfg(test)]
mod hw_tests {
    use super::*;

    #[test]
    fn stock_hub_scan_runs_cleanly() {
        let _ = stock_usb::trigger_stock_bootloader();
    }

    #[test]
    #[ignore]
    fn live_scratch_4k_roundtrip() {
        // Trigger bootloader via 1209:4B53 if online
        if let Ok(api) = HidApi::new() {
            if let Some(info) = api
                .device_list()
                .find(|d| d.vendor_id() == 0x1209 && d.product_id() == 0x4B53 && d.usage_page() == 0xFF00)
            {
                if let Ok(ctrl) = api.open_path(info.path()) {
                    let mut p = [0u8; 64];
                    p[0] = 0x01;
                    p[1] = 0x7F;
                    p[2..6].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
                    let _ = ctrl.write(&p);
                }
            }
        }
        let dev = open_sdp_device(Duration::from_secs(6)).expect("open_sdp_device");
        let fid = nor_init_id(&dev).expect("nor_init_id");
        eprintln!("RUST FID = 0x{fid:04X}");
        let ivt = nor_read(&dev, IVT_ADDR, SECTOR_SIZE).expect("nor_read IVT 4K");
        eprintln!("RUST IVT[0..8] = {:02X?}", &ivt[0..8]);
        nor_erase_4k(&dev, 0x3E000).expect("erase 0x3E000");
        let payload: Vec<u8> = (0..4096).map(|i| ((i * 37 + 13) & 0xFF) as u8).collect();
        nor_write_4k(&dev, 0x3E000, &payload).expect("write 4K 0x3E000");
        let rb = nor_read(&dev, 0x3E000, SECTOR_SIZE).expect("readback 4K 0x3E000");
        assert_eq!(rb, payload, "4K readback mismatch!");
        let _ = nor_erase_4k(&dev, 0x3E000);
        let _ = send_sdp_cmd(&dev, CMD_NOR_REBOOT, 0, 0);
        let _ = read_report(&dev, 3, 1000);
        let _ = read_report(&dev, 4, 1000);
        eprintln!("RUST 4K ROUNDTRIP + REBOOT PASSED!");
    }
}
