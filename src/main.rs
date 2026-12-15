#![windows_subsystem = "windows"]

mod config;
mod icon;
mod listener;
mod printers;
mod tray;
mod worker;

use std::env;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() >= 5 && args[1] == "--worker" && args[3] == "--printer" {
        let oxps_path = &args[2];
        let printer_name = &args[4];
        if let Err(err) = worker::run_worker(oxps_path, printer_name) {
            worker::log_worker_error(&err);
            std::process::exit(1);
        }
        return;
    }

    let mutex_handle = unsafe { CreateMutexW(None, true, w!("Local\\ReversePrintTraySingleton")) };
    let mutex_handle = match mutex_handle {
        Ok(h) => {
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                let _ = unsafe { CloseHandle(h) };
                return;
            }
            h
        }
        Err(_) => return,
    };

    config::ensure_default_printer();
    config::ensure_default_start_on_boot();

    let shutdown = Arc::new(AtomicBool::new(false));
    let _ = tray::run_tray(shutdown.clone());

    shutdown.store(true, Ordering::SeqCst);
    let _ = unsafe { CloseHandle(mutex_handle) };
}
