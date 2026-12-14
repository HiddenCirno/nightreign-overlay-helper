//! Minimal Nightreign pattern bridge.
//!
//! Reads the `nrallinone` MMV219 log and Kimi DamageMeter's pause log, then
//! POSTs two isolated channels to the local bridge started by the overlay:
//!
//!   POST http://127.0.0.1:<port>/api/pattern   (change + 5 s keepalive)
//!   POST http://127.0.0.1:<port>/api/game      (1 s pause state)
//!
//! It installs no D3D hooks, draws nothing, reads no player memory, and never
//! listens on a socket.  If the bridge is down it retries in the background.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod config;
mod http;
mod pattern;
mod pause;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HINSTANCE, HMODULE, TRUE};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Threading::CreateThread;

const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

static MODULE_ADDR: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static LOG_LOCK: Mutex<()> = Mutex::new(());

fn timestamp() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => format!("{}.{:03}", d.as_secs(), d.subsec_millis()),
        Err(_) => "0.000".to_string(),
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn log(message: impl AsRef<str>) {
    let Some(path) = LOG_PATH.get() else {
        return;
    };
    let _guard = LOG_LOCK.lock().ok();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {}", timestamp(), message.as_ref());
        let _ = file.flush();
    }
}

unsafe fn module_path(module: HMODULE) -> PathBuf {
    let mut buffer = [0u16; 32768];
    let len = GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32);
    if len == 0 {
        return std::env::temp_dir().join("unknown-module");
    }
    PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize]))
}

fn build_body(snapshot: &pattern::Snapshot, manual: bool) -> String {
    let source = if manual { "manual" } else { snapshot.source };
    let pattern_id = if manual {
        snapshot.pattern_id
    } else {
        snapshot.pattern_id
    };
    let valid = if manual { true } else { snapshot.valid };
    let mut extra: Vec<(&str, String)> = Vec::new();
    if manual {
        extra.push(("manual", "1".to_string()));
    }
    if let Some(path) = &snapshot.log_path {
        extra.push(("log_path", path.display().to_string()));
    }
    if let Some(before) = snapshot.pattern_before {
        extra.push(("pattern_before", before.to_string()));
    }
    if let Some(error) = &snapshot.error {
        extra.push(("error", error.clone()));
    }
    let extra_json = extra
        .iter()
        .map(|(key, value)| {
            format!(
                "{{\"key\":\"{}\",\"value\":\"{}\"}}",
                http::json_escape(key),
                http::json_escape(value)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"schema\":1,\"pattern_id\":{pattern_id},\"valid\":{valid},\"source\":\"{}\",\"updated_at\":{},\"extra\":[{}]}}",
        http::json_escape(source),
        now_secs(),
        extra_json
    )
}

fn opt_bool(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    }
}

fn opt_u64(value: Option<u64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "null".to_string())
}

fn opt_string(value: Option<String>) -> String {
    value
        .map(|value| format!("\"{}\"", http::json_escape(&value)))
        .unwrap_or_else(|| "null".to_string())
}

fn build_game_body(pause: &pause::PauseSnapshot) -> String {
    format!(
        "{{\"schema\":1,\"available\":{},\"source\":\"damage-meter-log\",\
         \"ring_paused\":{},\"ring_seconds\":{},\"game_paused\":{},\"game_seconds\":{},\
         \"session\":{},\"log_path\":{},\"updated_at\":{}}}",
        pause.available,
        opt_bool(pause.ring_paused),
        opt_u64(pause.ring_seconds),
        opt_bool(pause.game_paused),
        opt_u64(pause.game_seconds),
        opt_string(pause.session.clone()),
        opt_string(
            pause
                .log_path
                .as_ref()
                .map(|path| path.display().to_string())
        ),
        now_secs()
    )
}

fn game_loop(cfg: config::Config, pause_log: Option<PathBuf>) {
    let mut last_signature = (None, None, None);
    let mut last_fail_log = Instant::now() - Duration::from_secs(60);
    let mut connected = false;

    loop {
        let pause = pause::read(pause_log.as_deref());
        let body = build_game_body(&pause);
        let now = Instant::now();
        match http::post_to(
            &cfg.bridge_host,
            cfg.bridge_port,
            &cfg.token,
            "/api/game",
            &body,
        ) {
            Ok(()) => {
                connected = true;
                if pause.signature() != last_signature {
                    log(format!(
                        "pattern-bridge: game channel available={} ring_paused={:?} game_paused={:?} session={:?}",
                        pause.available, pause.ring_paused, pause.game_paused, pause.session
                    ));
                    last_signature = pause.signature();
                }
            }
            Err(e) => {
                if !connected || last_fail_log.elapsed() >= Duration::from_secs(30) {
                    log(format!(
                        "pattern-bridge: game channel unavailable ({}:{}): {e}",
                        cfg.bridge_host, cfg.bridge_port
                    ));
                    last_fail_log = now;
                }
                connected = false;
            }
        }
        std::thread::sleep(cfg.game_poll);
    }
}

unsafe extern "system" fn init_thread(_: *mut c_void) -> u32 {
    let module = MODULE_ADDR.load(Ordering::SeqCst);
    let (dll, dll_dir) = if !module.is_null() {
        let dll = module_path(module);
        let dir = dll
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .to_path_buf();
        (dll, dir)
    } else {
        (PathBuf::new(), std::env::temp_dir())
    };

    let _ = LOG_PATH.set(dll_dir.join("NightreignPatternBridge.log"));
    log(format!("pattern-bridge: module={}", dll.display()));

    let cfg = config::load(&dll_dir);
    let log_dir = cfg
        .log_dir
        .clone()
        .or_else(|| config::find_log_dir(&dll_dir));
    let pause_log = cfg
        .damage_meter_log
        .clone()
        .or_else(|| log_dir.as_deref().and_then(config::find_damage_meter_log));
    log(format!(
        "pattern-bridge: log_dir={} pause_log={} bridge={}:{} poll={}ms heartbeat={}ms game_poll={}ms manual={}",
        log_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(none)".to_string()),
        pause_log
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(none)".to_string()),
        cfg.bridge_host,
        cfg.bridge_port,
        cfg.poll.as_millis(),
        cfg.heartbeat.as_millis(),
        cfg.game_poll.as_millis(),
        cfg.manual_pattern_id
    ));

    let game_cfg = cfg.clone();
    std::thread::spawn(move || game_loop(game_cfg, pause_log));

    let mut last_pattern = i32::MIN;
    let mut last_valid = false;
    let mut last_ok = Instant::now() - Duration::from_secs(60);
    let mut last_attempt = Instant::now() - Duration::from_secs(60);
    let mut last_fail_log = Instant::now() - Duration::from_secs(60);
    let mut connected = false;

    loop {
        let snapshot = if cfg.manual_pattern_id > 0 {
            pattern::Snapshot {
                pattern_id: cfg.manual_pattern_id,
                valid: true,
                source: "manual",
                log_path: None,
                pattern_before: None,
                error: None,
            }
        } else {
            pattern::read(log_dir.as_deref())
        };
        let manual = cfg.manual_pattern_id > 0;
        let body = build_body(&snapshot, manual);
        let now = Instant::now();
        let changed = snapshot.pattern_id != last_pattern || snapshot.valid != last_valid;
        let due = changed
            || now.duration_since(last_ok) >= cfg.heartbeat
            || now.duration_since(last_attempt) >= Duration::from_secs(2);

        if due {
            last_attempt = now;
            match http::post(&cfg.bridge_host, cfg.bridge_port, &cfg.token, &body) {
                Ok(()) => {
                    last_ok = now;
                    connected = true;
                    if changed {
                        log(format!(
                            "pattern-bridge: sent pattern_id={} valid={} source={}",
                            snapshot.pattern_id, snapshot.valid, snapshot.source
                        ));
                        last_pattern = snapshot.pattern_id;
                        last_valid = snapshot.valid;
                    }
                }
                Err(e) => {
                    if !connected || last_fail_log.elapsed() >= Duration::from_secs(30) {
                        log(format!(
                            "pattern-bridge: bridge unavailable ({}:{}): {e}",
                            cfg.bridge_host, cfg.bridge_port
                        ));
                        last_fail_log = now;
                    }
                    connected = false;
                }
            }
        }

        std::thread::sleep(cfg.poll);
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    instance: HINSTANCE,
    reason: u32,
    reserved: *mut c_void,
) -> BOOL {
    match reason {
        DLL_PROCESS_ATTACH => {
            MODULE_ADDR.store(instance, Ordering::SeqCst);
            let _ = CreateThread(null(), 0, Some(init_thread), null(), 0, null_mut());
        }
        DLL_PROCESS_DETACH => {
            if reserved.is_null() {
                log("pattern-bridge: unloaded");
            } else {
                log("pattern-bridge: process termination");
            }
        }
        _ => {}
    }
    TRUE
}

#[no_mangle]
pub extern "C" fn NightreignPatternBridgeVersion() -> u32 {
    2
}
