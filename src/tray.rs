use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_REALTIME, NIF_TIP, NIIF_INFO,
    NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu,
    TranslateMessage, CW_USEDEFAULT, HICON, IDI_APPLICATION, MF_CHECKED, MF_DISABLED, MF_GRAYED,
    MF_POPUP, MF_STRING, MF_UNCHECKED, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY, WM_NULL, WM_RBUTTONUP,
    WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use crate::{config, icon, listener, printers};

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_APP_TOAST: u32 = WM_APP + 2;

const ID_NOTIFICATION: usize = 2000;
const ID_START_ON_BOOT: usize = 2001;
const ID_END: usize = 2002;
const ID_PRINTER_BASE: usize = 3000;

struct TrayState {
    shutdown: Arc<AtomicBool>,
    tray_icon_raw: isize,
    owns_icon: bool,
    taskbar_created_msg: u32,
    pending_printers: Vec<String>,
}

static STATE: Mutex<Option<TrayState>> = Mutex::new(None);

fn copy_wide_slice(dest: &mut [u16], text: &str) {
    dest.fill(0);
    let encoded: Vec<u16> = text.encode_utf16().collect();
    let max_len = dest.len().saturating_sub(1);
    let n = encoded.len().min(max_len);
    dest[..n].copy_from_slice(&encoded[..n]);
}

fn add_tray_icon(hwnd: HWND, hicon: HICON) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: hicon,
        ..Default::default()
    };
    copy_wide_slice(&mut nid.szTip, "Reverse Print");
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_toast_on_ui(hwnd: HWND, message: &str) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_INFO | NIF_REALTIME,
        dwInfoFlags: NIIF_INFO | NIIF_NOSOUND,
        ..Default::default()
    };
    copy_wide_slice(&mut nid.szInfoTitle, "Reverse Print");
    copy_wide_slice(&mut nid.szInfo, message);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

/// Posts a Windows toast notification safely from any background thread.
pub fn post_toast(hwnd_raw: isize, message: &'static str) {
    if !config::is_notifications_enabled() {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let ptr = Box::into_raw(Box::new(message.to_string())) as isize;
    unsafe {
        if PostMessageW(hwnd, WM_APP_TOAST, WPARAM(0), LPARAM(ptr)).is_err() {
            let _ = Box::from_raw(ptr as *mut String);
        }
    }
}

fn show_context_menu(hwnd: HWND) {
    let printer_list = printers::list_target_printers();
    let current_printer = config::get_target_printer().unwrap_or_default();
    let notif_enabled = config::is_notifications_enabled();
    let boot_enabled = config::is_start_on_boot();

    if let Ok(mut guard) = STATE.lock() {
        if let Some(state) = guard.as_mut() {
            state.pending_printers = printer_list.clone();
        }
    }

    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };
        let Ok(hsubmenu) = CreatePopupMenu() else {
            let _ = DestroyMenu(hmenu);
            return;
        };

        if printer_list.is_empty() {
            let label = w!("(No printers available)");
            let _ = AppendMenuW(hsubmenu, MF_STRING | MF_DISABLED | MF_GRAYED, 0, label);
        } else {
            for (idx, name) in printer_list.iter().enumerate() {
                let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
                let checked = if name.eq_ignore_ascii_case(&current_printer) {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                let _ = AppendMenuW(
                    hsubmenu,
                    MF_STRING | checked,
                    ID_PRINTER_BASE + idx,
                    PCWSTR(wide.as_ptr()),
                );
            }
        }

        let _ = AppendMenuW(
            hmenu,
            MF_POPUP,
            hsubmenu.0 as usize,
            w!("Select Printer"),
        );

        let notif_flags = MF_STRING | if notif_enabled { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(hmenu, notif_flags, ID_NOTIFICATION, w!("Notification"));

        let boot_flags = MF_STRING | if boot_enabled { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(hmenu, boot_flags, ID_START_ON_BOOT, w!("Start on Boot"));
        let _ = AppendMenuW(hmenu, MF_STRING, ID_END, w!("End"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            hmenu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Ok(guard) = STATE.lock() {
        if let Some(state) = guard.as_ref() {
            if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                let hicon = HICON(state.tray_icon_raw as *mut core::ffi::c_void);
                add_tray_icon(hwnd, hicon);
                return LRESULT(0);
            }
        }
    }

    match msg {
        WM_CREATE => LRESULT(0),
        WM_TRAYICON => {
            let mouse_msg = (lparam.0 as u32) & 0xFFFF;
            if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_CONTEXTMENU {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_APP_TOAST => {
            if lparam.0 != 0 {
                let boxed = Box::from_raw(lparam.0 as *mut String);
                show_toast_on_ui(hwnd, &boxed);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd_id = (wparam.0 & 0xFFFF) as usize;
            if cmd_id == ID_NOTIFICATION {
                let currently = config::is_notifications_enabled();
                let _ = config::set_notifications_enabled(!currently);
            } else if cmd_id == ID_START_ON_BOOT {
                let currently = config::is_start_on_boot();
                let _ = config::set_start_on_boot(!currently);
            } else if cmd_id == ID_END {
                let _ = DestroyWindow(hwnd);
            } else if cmd_id >= ID_PRINTER_BASE {
                let idx = cmd_id - ID_PRINTER_BASE;
                let selected = STATE
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().and_then(|s| s.pending_printers.get(idx).cloned()));
                if let Some(name) = selected {
                    let _ = config::set_target_printer(&name);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            if let Ok(mut guard) = STATE.lock() {
                if let Some(state) = guard.take() {
                    state.shutdown.store(true, Ordering::SeqCst);
                    listener::wake_listener();
                    let hicon = HICON(state.tray_icon_raw as *mut core::ffi::c_void);
                    if state.owns_icon && !hicon.is_invalid() {
                        let _ = DestroyIcon(hicon);
                    }
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn run_tray(shutdown: Arc<AtomicBool>) -> Result<(), String> {
    let hinstance = unsafe { GetModuleHandleW(None) }
        .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;

    let (tray_icon, owns_icon) = match unsafe { LoadIconW(hinstance, PCWSTR(1 as *const u16)) } {
        Ok(h) if !h.is_invalid() => (h, false),
        _ => match icon::create_tray_icon() {
            Some(h) => (h, true),
            None => {
                let fallback = unsafe { LoadIconW(None, IDI_APPLICATION) }
                    .map_err(|e| format!("LoadIconW failed: {e}"))?;
                (fallback, false)
            }
        },
    };

    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

    {
        let mut guard = STATE.lock().map_err(|_| "State mutex poisoned".to_string())?;
        *guard = Some(TrayState {
            shutdown: shutdown.clone(),
            tray_icon_raw: tray_icon.0 as isize,
            owns_icon,
            taskbar_created_msg,
            pending_printers: Vec::new(),
        });
    }

    let class_name = w!("ReversePrintTrayWndClass");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        hIcon: tray_icon,
        ..Default::default()
    };

    let atom = unsafe { RegisterClassW(&wc) };
    if atom == 0 {
        return Err("RegisterClassW failed".to_string());
    }

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            w!("Reverse Print"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            hinstance,
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

    add_tray_icon(hwnd, tray_icon);
    trim_working_set();

    let hwnd_raw = hwnd.0 as isize;
    let listener_shutdown = shutdown.clone();
    let listener_handle = thread::spawn(move || {
        listener::run_listener(hwnd_raw, listener_shutdown);
    });

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    shutdown.store(true, Ordering::SeqCst);
    listener::wake_listener();
    let _ = listener_handle.join();
    Ok(())
}
