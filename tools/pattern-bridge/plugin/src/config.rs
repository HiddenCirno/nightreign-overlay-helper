use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Config {
    pub log_dir: Option<PathBuf>,
    pub damage_meter_log: Option<PathBuf>,
    pub bridge_host: String,
    pub bridge_port: u16,
    pub token: String,
    pub poll: Duration,
    pub heartbeat: Duration,
    pub game_poll: Duration,
    pub manual_pattern_id: i32,
}

impl Config {
    fn defaults() -> Self {
        Self {
            log_dir: None,
            damage_meter_log: None,
            bridge_host: "127.0.0.1".to_string(),
            bridge_port: 38999,
            token: String::new(),
            poll: Duration::from_millis(500),
            heartbeat: Duration::from_secs(5),
            game_poll: Duration::from_secs(1),
            manual_pattern_id: 0,
        }
    }
}

fn parse_ini(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        map.insert(
            key.trim().to_ascii_lowercase(),
            value.trim().trim_matches('"').to_string(),
        );
    }
    map
}

fn resolve_path(dll_dir: &Path, value: &str) -> Option<PathBuf> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    Some(if path.is_absolute() {
        path
    } else {
        dll_dir.join(path)
    })
}

fn parse_ms(value: Option<&String>, default: u64, min: u64, max: u64) -> Duration {
    let ms = value
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(default)
        .clamp(min, max);
    Duration::from_millis(ms)
}

pub fn load(dll_dir: &Path) -> Config {
    let mut cfg = Config::defaults();
    let ini_path = dll_dir.join("PatternBridge.ini");
    let Ok(text) = fs::read_to_string(&ini_path) else {
        return cfg;
    };
    let map = parse_ini(&text);

    if let Some(path) = map.get("log_dir").and_then(|v| resolve_path(dll_dir, v)) {
        cfg.log_dir = Some(path);
    }
    if let Some(path) = map
        .get("damage_meter_log")
        .and_then(|v| resolve_path(dll_dir, v))
    {
        cfg.damage_meter_log = Some(path);
    }
    if let Some(host) = map.get("bridge_host").filter(|v| !v.is_empty()) {
        cfg.bridge_host = host.clone();
    }
    if let Some(port) = map.get("bridge_port").and_then(|v| v.parse::<u16>().ok()) {
        cfg.bridge_port = port;
    }
    if let Some(token) = map.get("token") {
        cfg.token = token.clone();
    }
    if let Some(manual) = map
        .get("manual_pattern_id")
        .and_then(|v| v.parse::<i32>().ok())
    {
        cfg.manual_pattern_id = manual;
    }
    cfg.poll = parse_ms(map.get("poll_ms"), 500, 100, 5_000);
    cfg.heartbeat = parse_ms(map.get("heartbeat_ms"), 5_000, 1_000, 60_000);
    cfg.game_poll = parse_ms(map.get("game_poll_ms"), 1_000, 200, 5_000);
    cfg
}

fn looks_like_log_dir(path: &Path) -> bool {
    path.is_dir()
        && fs::read_dir(path)
            .map(|mut dir| {
                dir.any(|entry| {
                    entry
                        .ok()
                        .map(|e| {
                            e.path()
                                .extension()
                                .and_then(|x| x.to_str())
                                .map(|x| x.eq_ignore_ascii_case("txt"))
                                .unwrap_or(false)
                        })
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false)
}

/// The payload lives at `.../App/Data/Mods/<id>/payload`, while the logs are at
/// `.../App/Data/Runtime/Native/MMV219`.  Walk up a few levels and try both
/// direct and `Data/`-prefixed variants.
pub fn find_log_dir(dll_dir: &Path) -> Option<PathBuf> {
    for ancestor in dll_dir.ancestors().take(10) {
        for rel in ["Runtime/Native/MMV219", "Data/Runtime/Native/MMV219"] {
            let candidate = ancestor.join(rel);
            if looks_like_log_dir(&candidate) {
                return Some(candidate);
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(10) {
            for rel in ["Runtime/Native/MMV219", "Data/Runtime/Native/MMV219"] {
                let candidate = ancestor.join(rel);
                if looks_like_log_dir(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// DamageMeter lives beside the MMV219 directory:
/// `.../Runtime/Native/DamageMeter/DamageMeter.log`.
pub fn find_damage_meter_log(log_dir: &Path) -> Option<PathBuf> {
    for ancestor in log_dir.ancestors().take(6) {
        let candidate = ancestor.join("DamageMeter").join("DamageMeter.log");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
