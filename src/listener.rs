use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{config, tray};

pub const LISTEN_ADDR: &str = "127.0.0.1:19100";
const CREATE_NO_WINDOW: u32 = 0x08000000;
static JOB_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn wake_listener() {
    let _ = TcpStream::connect_timeout(
        &"127.0.0.1:19100".parse().unwrap(),
        Duration::from_millis(200),
    );
}

fn temp_job_dir() -> PathBuf {
    env::temp_dir().join("reverse-print")
}

fn next_job_path() -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = JOB_SEQ.fetch_add(1, Ordering::Relaxed);
    temp_job_dir().join(format!("job-{ts}-{seq}.oxps"))
}

fn handle_connection(mut stream: TcpStream, hwnd_raw: isize) {
    let dir = temp_job_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let oxps_path = next_job_path();

    let total_bytes = {
        let Ok(file) = File::create(&oxps_path) else {
            return;
        };
        let mut writer = BufWriter::with_capacity(64 * 1024, file);
        let mut buf = [0u8; 64 * 1024];
        let mut total = 0usize;
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if writer.write_all(&buf[..n]).is_err() {
                        total = 0;
                        break;
                    }
                    total += n;
                }
                Err(_) => break,
            }
        }
        let _ = writer.flush();
        total
    };

    if total_bytes == 0 {
        let _ = fs::remove_file(&oxps_path);
        return;
    }

    config::ensure_default_printer();
    let Some(target_printer) = config::get_target_printer() else {
        let _ = fs::remove_file(&oxps_path);
        return;
    };

    tray::post_toast(hwnd_raw, "Reverse in process");

    let Ok(exe_path) = env::current_exe() else {
        let _ = fs::remove_file(&oxps_path);
        return;
    };

    let spawn_res = Command::new(exe_path)
        .arg("--worker")
        .arg(&oxps_path)
        .arg("--printer")
        .arg(&target_printer)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();

    if let Ok(mut child) = spawn_res {
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if line.trim() == "REVERSED" {
                    tray::post_toast(hwnd_raw, "Reverse complete");
                    break;
                }
            }
        }
        let _ = child.wait();
    }

    // Ensure temp file is always cleaned up immediately after dispatch
    let _ = fs::remove_file(&oxps_path);
    tray::trim_working_set();
}

pub fn run_listener(hwnd_raw: isize, shutdown: Arc<AtomicBool>) {
    let listener = match TcpListener::bind(LISTEN_ADDR) {
        Ok(l) => l,
        Err(_) => return,
    };

    for stream in listener.incoming() {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        match stream {
            Ok(s) => {
                if shutdown.load(Ordering::SeqCst) {
                    break;
                }
                handle_connection(s, hwnd_raw);
            }
            Err(_) => {
                if shutdown.load(Ordering::SeqCst) {
                    break;
                }
            }
        }
    }
}
