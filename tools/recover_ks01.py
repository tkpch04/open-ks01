# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
"""
OpenKS01 Emergency USB Recovery Tool (NXP MIMXRT1052 Mask ROM SDP -> RAM Boot).

Usage (once KS01 is in NXP Mask ROM 1FC9:0130 via Pin 4 GND <-> Pin 2 DO or Vol- hold):
    python recover_ks01.py <firmware.ekf | firmware.bin>

Uploads a firmware binary directly to ITCM (0x00002000) and a 48-byte unsigned
IVT + BootData header to ITCM (0x00001000), then issues SDP JUMP_ADDRESS (0x0B0B).
KS01 immediately boots the image live in RAM without touching SPI NOR Flash.
"""

import ctypes
import ctypes.wintypes as wt
import os
import struct
import sys
import zlib

setupapi = ctypes.windll.setupapi
hid = ctypes.windll.hid
kernel32 = ctypes.windll.kernel32


class GUID(ctypes.Structure):
    _fields_ = [
        ("Data1", ctypes.c_ulong),
        ("Data2", ctypes.c_ushort),
        ("Data3", ctypes.c_ushort),
        ("Data4", ctypes.c_ubyte * 8),
    ]


class SP_DEVICE_INTERFACE_DATA(ctypes.Structure):
    _fields_ = [
        ("cbSize", wt.DWORD),
        ("InterfaceClassGuid", GUID),
        ("Flags", wt.DWORD),
        ("Reserved", ctypes.c_void_p),
    ]


setupapi.SetupDiGetClassDevsW.argtypes = [ctypes.POINTER(GUID), wt.LPCWSTR, wt.HWND, wt.DWORD]
setupapi.SetupDiGetClassDevsW.restype = ctypes.c_void_p
setupapi.SetupDiEnumDeviceInterfaces.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(GUID), wt.DWORD, ctypes.POINTER(SP_DEVICE_INTERFACE_DATA)]
setupapi.SetupDiGetDeviceInterfaceDetailW.argtypes = [ctypes.c_void_p, ctypes.POINTER(SP_DEVICE_INTERFACE_DATA), ctypes.c_void_p, wt.DWORD, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
setupapi.SetupDiDestroyDeviceInfoList.argtypes = [ctypes.c_void_p]
kernel32.CreateFileW.argtypes = [wt.LPCWSTR, wt.DWORD, wt.DWORD, ctypes.c_void_p, wt.DWORD, wt.DWORD, ctypes.c_void_p]
kernel32.CreateFileW.restype = ctypes.c_void_p
kernel32.CloseHandle.argtypes = [ctypes.c_void_p]
kernel32.WriteFile.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wt.DWORD, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]
kernel32.ReadFile.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wt.DWORD, ctypes.POINTER(wt.DWORD), ctypes.c_void_p]


def find_nxp_sdp_path():
    hid_guid = GUID()
    hid.HidD_GetHidGuid(ctypes.byref(hid_guid))
    hdev = setupapi.SetupDiGetClassDevsW(ctypes.byref(hid_guid), None, None, 0x12)
    did = SP_DEVICE_INTERFACE_DATA()
    did.cbSize = ctypes.sizeof(did)
    idx = 0
    found = None
    while setupapi.SetupDiEnumDeviceInterfaces(hdev, None, ctypes.byref(hid_guid), idx, ctypes.byref(did)):
        idx += 1
        req = wt.DWORD(0)
        setupapi.SetupDiGetDeviceInterfaceDetailW(hdev, ctypes.byref(did), None, 0, ctypes.byref(req), None)
        buf = ctypes.create_string_buffer(req.value)
        ctypes.cast(buf, ctypes.POINTER(wt.DWORD))[0] = 8
        if setupapi.SetupDiGetDeviceInterfaceDetailW(hdev, ctypes.byref(did), buf, req.value, None, None):
            path = ctypes.wstring_at(ctypes.addressof(buf) + 4)
            if "vid_1fc9&pid_0130" in path.lower():
                found = path
                break
    setupapi.SetupDiDestroyDeviceInfoList(hdev)
    return found


def load_core_bin(path):
    with open(path, "rb") as f:
        data = f.read()
    pos = data.find(b"CZip1.00")
    if pos >= 0:
        return zlib.decompress(data[pos + 12 :], -15), os.path.basename(path)
    return data, os.path.basename(path)


def write_report(h, report_id, payload, total_len):
    buf = bytearray(total_len)
    buf[0] = report_id
    buf[1 : 1 + len(payload)] = payload
    written = wt.DWORD(0)
    ok = kernel32.WriteFile(h, (ctypes.c_ubyte * total_len)(*buf), total_len, ctypes.byref(written), None)
    if not ok:
        raise RuntimeError(f"WriteFile(id={report_id}) failed: WinError {kernel32.GetLastError()}")


def read_report(h):
    buf = (ctypes.c_ubyte * 65)()
    rd = wt.DWORD(0)
    ok = kernel32.ReadFile(h, buf, 65, ctypes.byref(rd), None)
    if not ok:
        raise RuntimeError(f"ReadFile failed: WinError {kernel32.GetLastError()}")
    return bytes(buf[: rd.value])


def sdp_write_file(h, addr, data):
    cmd = struct.pack(">HIBII", 0x0404, addr, 0x00, len(data), 0) + b"\x00"
    write_report(h, 1, cmd, 1025)
    for off in range(0, len(data), 1024):
        chunk = data[off : off + 1024]
        write_report(h, 2, chunk, 1025)
    r3 = read_report(h)
    r4 = read_report(h)
    hab = struct.unpack_from("<I", r3, 1)[0]
    status = struct.unpack_from("<I", r4, 1)[0]
    print(f"  WRITE_FILE 0x{addr:08x} ({len(data)} bytes) -> HAB=0x{hab:08x}, STATUS=0x{status:08x}")
    if status != 0x88888888:
        raise RuntimeError(f"WRITE_FILE returned unexpected status 0x{status:08x}")


def sdp_jump(h, ivt_addr):
    cmd = struct.pack(">HIBII", 0x0B0B, ivt_addr, 0x00, 0, 0) + b"\x00"
    write_report(h, 1, cmd, 1025)
    r3 = read_report(h)
    hab = struct.unpack_from("<I", r3, 1)[0]
    print(f"  JUMP_ADDRESS 0x{ivt_addr:08x} -> HAB=0x{hab:08x}")


def main():
    if len(sys.argv) < 2:
        print("Usage: python recover_ks01.py <firmware.ekf | firmware.bin>")
        return 1

    path = find_nxp_sdp_path()
    if not path:
        print("ERROR: NXP Mask ROM (1FC9:0130) not found. Hold Vol- (or short Pin 4 GND <-> Pin 2 DO) while plugging USB-C.")
        return 1

    print("Found NXP SDP device:", path)
    core, label = load_core_bin(sys.argv[1])
    sp, reset_vec = struct.unpack_from("<2I", core, 0)
    print(f"Loaded {label}: {len(core)} bytes (SP=0x{sp:08x}, Reset_Handler=0x{reset_vec:08x})")

    h = kernel32.CreateFileW(path, 0xC0000000, 3, None, 3, 0, None)
    if not h or h == 0xFFFFFFFFFFFFFFFF:
        print("ERROR: CreateFileW failed:", kernel32.GetLastError())
        return 1

    try:
        # 1. Verify SDP link with ERROR_STATUS (0x0505)
        cmd = struct.pack(">HIBII", 0x0505, 0, 0, 0, 0) + b"\x00"
        write_report(h, 1, cmd, 1025)
        r3 = read_report(h)
        r4 = read_report(h)
        print(f"  ERROR_STATUS -> HAB=0x{struct.unpack_from('<I', r3, 1)[0]:08x}, ERR=0x{struct.unpack_from('<I', r4, 1)[0]:08x}")

        # 2. Upload stock V25 CORE.BIN to ITCM 0x00002000
        sdp_write_file(h, 0x00002000, core)

        # 3. Upload exact KS01 48-byte IVT + BootData at ITCM 0x00001000 (matching USBADC_UpdateTool 0x401ce0)
        ivt_addr = 0x00001000
        boot_len = ((len(core) + 0xFFF) & ~0xFFF) + 0x2000
        ivt = struct.pack(
            "<12I",
            0x412000D1, 0x00002000, 0, 0,
            0x00001020, ivt_addr, 0, 0,
            0x00000000, boot_len, 0, 0,
        )
        sdp_write_file(h, ivt_addr, ivt)

        # 4. Jump to firmware in ITCM!
        sdp_jump(h, ivt_addr)
        print(f"\nSUCCESS! KS01 is now booting {label} live from RAM (SPI Flash untouched).")
    finally:
        kernel32.CloseHandle(h)
    return 0


if __name__ == "__main__":
    sys.exit(main())
