// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026-2027 Timothy Kenneth (tkpch04)
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::TrayAction;
    use std::sync::{Arc, Mutex};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, Shell_NotifyIconW, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, SIGDN_FILESYSPATH,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
        GetMessageW, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, CREATESTRUCTW,
        GWLP_USERDATA, HICON, HWND_MESSAGE, HWND_NOTOPMOST, HWND_TOPMOST, ICONINFO, IDI_APPLICATION, MF_STRING, MSG,
        SET_WINDOW_POS_FLAGS, SW_RESTORE,
        SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_CLOSE, WM_COMMAND, WM_DESTROY,
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE, WM_RBUTTONUP, WM_USER, WNDCLASSW,
    };

    const WM_TRAY: u32 = WM_USER + 0x42;
    const CMD_SHOW: usize = 1001;
    const CMD_QUIT: usize = 1002;
    const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const RUN_VAL: PCWSTR = w!("OpenKS01");
    const MAIN_TITLE: PCWSTR = w!("OpenKS01 - DSP, DAC & Firmware Control");

    unsafe fn create_app_hicon() -> Option<HICON> {
        let rgba = include_bytes!("../assets/icon_64.rgba");
        let w = 64i32;
        let h = 64i32;
        if rgba.len() != (w * h * 4) as usize {
            return None;
        }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // top-down DIB
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hdc = CreateCompatibleDC(None);
        let hbmp = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let _ = DeleteDC(hdc);
        if bits.is_null() {
            let _ = DeleteObject(hbmp);
            return None;
        }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, rgba.len());
        for i in (0..rgba.len()).step_by(4) {
            // RGBA -> BGRA
            dst[i] = rgba[i + 2];
            dst[i + 1] = rgba[i + 1];
            dst[i + 2] = rgba[i];
            dst[i + 3] = rgba[i + 3];
        }
        let mask = CreateBitmap(w, h, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: hbmp,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(hbmp);
        let _ = DeleteObject(mask);
        icon
    }

    pub fn show_main_window() {
        unsafe {
            if let Ok(hwnd) = FindWindowW(None, MAIN_TITLE) {
                if !hwnd.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let flags = SET_WINDOW_POS_FLAGS(0x0001 | 0x0002 | 0x0040); // SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW
                    let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
                    let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
        }
    }

    pub fn remove_tray() {
        unsafe {
            if let Ok(hwnd) = FindWindowW(w!("OpenKS01TrayMsgWnd"), None) {
                if !hwnd.0.is_null() {
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    pub fn ensure_single_instance() -> bool {
        unsafe {
            let Ok(_h) = CreateMutexW(None, true, w!("Local\\OpenKS01DesktopSingleInstance")) else {
                return true;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                show_main_window();
                return false;
            }
            // Keep mutex handle leaked for process lifetime so OS releases it on exit.
            let _ = _h;
            true
        }
    }

    struct TrayCtx {
        pending: Arc<Mutex<Option<TrayAction>>>,
        wake: Arc<dyn Fn() + Send + Sync>,
    }

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                cs.lpCreateParams as isize,
            );
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayCtx;
        match msg {
            WM_TRAY => {
                let evt = (lparam.0 as u32) & 0xFFFF;
                if evt == WM_LBUTTONUP || evt == WM_LBUTTONDBLCLK {
                    show_main_window();
                    if !ptr.is_null() {
                        if let Ok(mut g) = (*ptr).pending.lock() {
                            *g = Some(TrayAction::Show);
                        }
                        ((*ptr).wake)();
                    }
                    return LRESULT(0);
                } else if evt == WM_RBUTTONUP {
                    let hmenu = match CreatePopupMenu() {
                        Ok(m) => m,
                        Err(_) => return LRESULT(0),
                    };
                    let _ = AppendMenuW(hmenu, MF_STRING, CMD_SHOW, w!("Show OpenKS01"));
                    let _ = AppendMenuW(hmenu, MF_STRING, CMD_QUIT, w!("Quit"));
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetForegroundWindow(hwnd);
                    let cmd = TrackPopupMenu(
                        hmenu,
                        TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        None,
                    );
                    let _ = DestroyMenu(hmenu);
                    let _ = PostMessageW(hwnd, 0, WPARAM(0), LPARAM(0));
                    if !ptr.is_null() {
                        let act = match cmd.0 as usize {
                            CMD_SHOW => Some(TrayAction::Show),
                            CMD_QUIT => Some(TrayAction::Quit),
                            _ => None,
                        };
                        if let Some(a) = act {
                            if a == TrayAction::Show {
                                show_main_window();
                            }
                            if let Ok(mut g) = (*ptr).pending.lock() {
                                *g = Some(a);
                            }
                            ((*ptr).wake)();
                        }
                    }
                    return LRESULT(0);
                }
            }
            WM_COMMAND => {
                if !ptr.is_null() {
                    let id = wparam.0 & 0xFFFF;
                    let act = match id {
                        CMD_SHOW => Some(TrayAction::Show),
                        CMD_QUIT => Some(TrayAction::Quit),
                        _ => None,
                    };
                    if let Some(a) = act {
                        if let Ok(mut g) = (*ptr).pending.lock() {
                            *g = Some(a);
                        }
                        ((*ptr).wake)();
                    }
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn spawn_tray(pending: Arc<Mutex<Option<TrayAction>>>, wake: Arc<dyn Fn() + Send + Sync>) {
        std::thread::spawn(move || unsafe {
            let hinst: HINSTANCE = match GetModuleHandleW(None) {
                Ok(h) => h.into(),
                Err(_) => return,
            };
            let class_name = w!("OpenKS01TrayMsgWnd");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst,
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let ctx = Box::new(TrayCtx { pending, wake });
            let ctx_ptr = Box::into_raw(ctx);
            let hwnd = match CreateWindowExW(
                Default::default(),
                class_name,
                w!("OpenKS01Tray"),
                Default::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                hinst,
                Some(ctx_ptr as *const _),
            ) {
                Ok(h) => h,
                Err(_) => {
                    drop(Box::from_raw(ctx_ptr));
                    return;
                }
            };

            let custom_icon = create_app_hicon();
            let mut nid = NOTIFYICONDATAW::default();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = custom_icon
                .unwrap_or_else(|| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());
            let tip = "OpenKS01 - DSP & DAC Control";
            for (i, ch) in tip.encode_utf16().take(127).enumerate() {
                nid.szTip[i] = ch;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            if let Some(ic) = custom_icon {
                let _ = DestroyIcon(ic);
            }
            let _ = DestroyWindow(hwnd);
            drop(Box::from_raw(ctx_ptr));
        });
    }

    pub fn set_start_with_windows(enable: bool) -> Result<(), String> {
        unsafe {
            let mut key = HKEY::default();
            let rc = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE, &mut key);
            if rc.is_err() {
                return Err("Cannot open HKCU Run registry key.".to_string());
            }
            let res = if enable {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                let cmd = format!("\"{}\" --minimized", exe.display());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                RegSetValueExW(key, RUN_VAL, 0, REG_SZ, Some(bytes))
                    .ok()
                    .map_err(|e| e.to_string())
            } else {
                let _ = RegDeleteValueW(key, RUN_VAL);
                Ok(())
            };
            let _ = RegCloseKey(key);
            res
        }
    }

    pub fn is_start_with_windows() -> bool {
        unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut key).is_err() {
                return false;
            }
            let mut size: u32 = 0;
            let ok = RegQueryValueExW(key, RUN_VAL, None, None, None, Some(&mut size)).is_ok() && size > 0;
            let _ = RegCloseKey(key);
            ok
        }
    }

    pub fn pick_folder(title: &str) -> Option<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let result = (|| -> Option<String> {
                let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
                let opts = dlg.GetOptions().ok()?;
                dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
                let wtitle: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
                let _ = dlg.SetTitle(PCWSTR(wtitle.as_ptr()));
                dlg.Show(None).ok()?;
                let item = dlg.GetResult().ok()?;
                let pw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let s = pw.to_string().ok();
                CoTaskMemFree(Some(pw.0 as *const _));
                s
            })();
            CoUninitialize();
            result
        }
    }
}

#[cfg(windows)]
pub fn spawn_tray(pending: Arc<Mutex<Option<TrayAction>>>, wake: Arc<dyn Fn() + Send + Sync>) {
    imp::spawn_tray(pending, wake);
}

#[cfg(not(windows))]
pub fn spawn_tray(_pending: Arc<Mutex<Option<TrayAction>>>, _wake: Arc<dyn Fn() + Send + Sync>) {}

#[cfg(windows)]
pub fn set_start_with_windows(enable: bool) -> Result<(), String> {
    imp::set_start_with_windows(enable)
}

#[cfg(not(windows))]
pub fn set_start_with_windows(_enable: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn is_start_with_windows() -> bool {
    imp::is_start_with_windows()
}

#[cfg(not(windows))]
pub fn is_start_with_windows() -> bool {
    false
}

#[cfg(windows)]
pub fn pick_folder(title: &str) -> Option<String> {
    imp::pick_folder(title)
}

#[cfg(not(windows))]
pub fn pick_folder(_title: &str) -> Option<String> {
    None
}

#[cfg(windows)]
pub fn show_main_window() {
    imp::show_main_window();
}

#[cfg(not(windows))]
pub fn show_main_window() {}

#[cfg(windows)]
pub fn remove_tray() {
    imp::remove_tray();
}

#[cfg(not(windows))]
pub fn remove_tray() {}

#[cfg(windows)]
pub fn ensure_single_instance() -> bool {
    imp::ensure_single_instance()
}

#[cfg(not(windows))]
pub fn ensure_single_instance() -> bool {
    true
}
