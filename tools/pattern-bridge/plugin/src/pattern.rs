use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub pattern_id: i32,
    pub valid: bool,
    pub source: &'static str,
    pub log_path: Option<PathBuf>,
    pub pattern_before: Option<i32>,
    pub error: Option<String>,
}

impl Snapshot {
    pub fn invalid(source: &'static str, error: impl Into<String>) -> Self {
        Self {
            pattern_id: -1,
            valid: false,
            source,
            log_path: None,
            pattern_before: None,
            error: Some(error.into()),
        }
    }
}

pub fn newest_log(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if !path
            .extension()
            .and_then(|x| x.to_str())
            .map(|x| x.eq_ignore_ascii_case("txt"))
            .unwrap_or(false)
        {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        match &best {
            Some((time, _)) if *time >= modified => {}
            _ => best = Some((modified, path)),
        }
    }
    best.map(|(_, path)| path)
}

fn parse_value(line: &str, key: &str) -> Option<i32> {
    let idx = line.find(key)?;
    let rest = &line[idx + key.len()..];
    let rest = rest.trim_start_matches([' ', '\t', '=', ':']);
    rest.split_whitespace()
        .next()
        .and_then(|v| v.parse::<i32>().ok())
}

pub fn parse_pattern(text: &str) -> (Option<i32>, Option<i32>) {
    let mut current = None;
    let mut before = None;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(v) = parse_value(line, "pattern_id") {
            if v >= -1 {
                current = Some(v);
            }
        }
        if let Some(v) = parse_value(line, "pattern_before") {
            if v >= -1 {
                before = Some(v);
            }
        }
    }
    (current, before)
}

pub fn read(log_dir: Option<&Path>) -> Snapshot {
    let Some(dir) = log_dir else {
        return Snapshot::invalid("none", "log_dir not configured");
    };
    let Some(path) = newest_log(dir) else {
        return Snapshot::invalid("none", format!("no .txt in {}", dir.display()));
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            return Snapshot::invalid("error", format!("read {}: {e}", path.display()));
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let (current, before) = parse_pattern(&text);
    let pattern_id = current.or(before).unwrap_or(-1);
    Snapshot {
        pattern_id,
        valid: pattern_id >= 0,
        source: "kimi-log",
        log_path: Some(path),
        pattern_before: before,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_last_pattern_id() {
        let text = "pattern_id=105\nnoise\npattern_id=3318\n";
        assert_eq!(parse_pattern(text).0, Some(3318));
    }

    #[test]
    fn parses_pattern_before_fallback() {
        let text = "[SETUP_MAP #1] pattern_before=2720\n";
        assert_eq!(parse_pattern(text), (None, Some(2720)));
    }

    #[test]
    fn handles_spaces_and_negative() {
        let text = "pattern_id = -1\n";
        assert_eq!(parse_pattern(text).0, Some(-1));
    }
}
