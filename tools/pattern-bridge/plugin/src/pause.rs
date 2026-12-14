//! Parse Kimi DamageMeter's ring-shrink and full-game pause state.
//!
//! The DamageMeter plugin writes the authoritative pause state to
//! `Runtime/Native/DamageMeter/DamageMeter.log`.  This module reads the tail
//! of that file; no game memory is touched.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One megabyte easily covers many pause heartbeats on a busy damage log.
const TAIL_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PauseSnapshot {
    /// False when the damage log is missing or unreadable.
    pub available: bool,
    /// Ring shrink and night timer paused; enemies keep acting.
    pub ring_paused: Option<bool>,
    /// Seconds the current ring pause has been held.
    pub ring_seconds: Option<u64>,
    /// Whole game paused for the party.
    pub game_paused: Option<bool>,
    /// Seconds the current game pause has been held.
    pub game_seconds: Option<u64>,
    /// DamageMeter `SESSION_START` identity when its line is in the tail.
    pub session: Option<String>,
    pub log_path: Option<PathBuf>,
}

impl PauseSnapshot {
    /// State signature used to log pause/resume and session changes.
    pub fn signature(&self) -> (Option<bool>, Option<bool>, Option<String>) {
        (self.ring_paused, self.game_paused, self.session.clone())
    }
}

fn value_u64(line: &str, key: &str) -> Option<u64> {
    let idx = line.find(key)?;
    line[idx + key.len()..]
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn value_i32(line: &str, key: &str) -> Option<i32> {
    value_u64(line, key).map(|value| value as i32)
}

fn text_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let idx = line.find(key)?;
    line[idx + key.len()..].split_whitespace().next()
}

pub fn parse(text: &str, path: &Path) -> PauseSnapshot {
    let mut snapshot = PauseSnapshot {
        available: true,
        log_path: Some(path.to_path_buf()),
        ..PauseSnapshot::default()
    };
    for line in text.lines() {
        if line.contains("SESSION_START") {
            // A new game process appends a fresh session marker.  Never carry
            // an old pause across runs when the tail still contains both.
            snapshot.ring_paused = None;
            snapshot.ring_seconds = None;
            snapshot.game_paused = None;
            snapshot.game_seconds = None;
            snapshot.session = match (text_value(line, "pid="), text_value(line, "local_time=")) {
                (Some(pid), Some(local_time)) => Some(format!("{pid}@{local_time}")),
                (Some(pid), None) => Some(pid.to_string()),
                (None, Some(local_time)) => Some(local_time.to_string()),
                (None, None) => None,
            };
            continue;
        }
        // `SHRINK_SHOWN on=1` is written when the pause starts and `on=0`
        // when it resumes.  The HELD lines refresh the duration every 30 s.
        if line.contains("SHRINK_SHOWN") {
            if let Some(on) = value_i32(line, "on=") {
                snapshot.ring_paused = Some(on != 0);
                if on == 0 {
                    snapshot.ring_seconds = None;
                }
            }
        } else if line.contains("SHRINK_HELD") {
            if let Some(seconds) = value_u64(line, "seconds=") {
                snapshot.ring_seconds = Some(seconds);
            }
            if value_i32(line, "applied=") == Some(1) {
                snapshot.ring_paused = Some(true);
            }
        } else if line.contains("PAUSE_HOLD") {
            if let Some(on) = value_i32(line, "on=") {
                snapshot.game_paused = Some(on != 0);
                if on == 0 {
                    snapshot.game_seconds = None;
                }
            }
        } else if line.contains("PAUSE_HELD") {
            if let Some(seconds) = value_u64(line, "seconds=") {
                snapshot.game_seconds = Some(seconds);
            }
            snapshot.game_paused = Some(true);
        } else if line.contains("PAUSE_GF_STATE") && snapshot.game_paused.is_none() {
            // Older logs may only carry the game-frozen flag.
            if let Some(gf) = value_i32(line, "gf=") {
                snapshot.game_paused = Some(gf != 0);
            }
        }
    }
    snapshot
}

/// Read only the tail of the log: pause events are always among the newest
/// lines, and the damage log can grow large during a long session.
pub fn read(path: Option<&Path>) -> PauseSnapshot {
    let Some(path) = path else {
        return PauseSnapshot::default();
    };
    let Ok(mut file) = File::open(path) else {
        return PauseSnapshot {
            log_path: Some(path.to_path_buf()),
            ..PauseSnapshot::default()
        };
    };
    let length = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    if length > TAIL_BYTES {
        let _ = file.seek(SeekFrom::Start(length - TAIL_BYTES));
    }
    let mut buffer = Vec::with_capacity(TAIL_BYTES as usize);
    let _ = file.read_to_end(&mut buffer);
    let text = String::from_utf8_lossy(&buffer);
    parse(&text, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_ring_and_game_pause() {
        let text = "\
74451312 SHRINK_ROLE role=1
74451312 SHRINK_SHOWN on=1 epoch=1 author=1 self=1 role=1 applied=0 hook=ready
74461359 PAUSE_HOLD on=1 epoch=1 author=1 self=1 gf=1
74461656 PAUSE_HELD seconds=10 gf=1 tx=0 rx=0
74481312 SHRINK_HELD seconds=30 role=1 applied=1 polls=4529 tx=0 rx=0
74594734 PAUSE_HOLD on=0 epoch=2 author=1 self=1 gf=1
74661343 SHRINK_HELD seconds=180 role=1 applied=1 polls=13464 tx=0 rx=0
";
        let snapshot = parse(text, Path::new("DamageMeter.log"));
        assert!(snapshot.available);
        assert_eq!(snapshot.ring_paused, Some(true));
        assert_eq!(snapshot.ring_seconds, Some(180));
        assert_eq!(snapshot.game_paused, Some(false));
        assert_eq!(snapshot.game_seconds, None);
    }

    #[test]
    fn resume_clears_duration() {
        let text = "\
SHRINK_SHOWN on=1 epoch=1 applied=0
SHRINK_HELD seconds=30 role=1 applied=1
SHRINK_SHOWN on=0 epoch=2 applied=0
PAUSE_GF_STATE gf=0
";
        let snapshot = parse(text, Path::new("DamageMeter.log"));
        assert_eq!(snapshot.ring_paused, Some(false));
        assert_eq!(snapshot.ring_seconds, None);
        assert_eq!(snapshot.game_paused, Some(false));
    }

    #[test]
    fn new_session_clears_old_pause() {
        let text = "\
SHRINK_SHOWN on=1 epoch=1
SHRINK_HELD seconds=450 role=1 applied=1
12181625 SESSION_START local_time=2026-12-13T18:18:49 pid=12220 build=x channel=1
";
        let snapshot = parse(text, Path::new("DamageMeter.log"));
        assert_eq!(
            snapshot.session.as_deref(),
            Some("12220@2026-12-13T18:18:49")
        );
        assert_eq!(snapshot.ring_paused, None);
        assert_eq!(snapshot.ring_seconds, None);
        assert_eq!(snapshot.game_paused, None);
    }
}
