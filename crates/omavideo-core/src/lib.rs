//! OMA-Video core: pure logic only (no Tauri, no process spawning).
//! Play list (재생목록) = the list of videos shown and played in order.
//! Playback itself is mpv, controlled over its IPC socket; every IPC
//! command is built here so it can be unit-tested without mpv installed.
//! Nothing here deletes or overwrites user files.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const VERSION: &str = "0.1.0";
pub const VERSION_LABEL: &str = "omavideo-v2 · v0.1.0";

pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "wmv", "flv", "m4v", "mpg", "mpeg", "ts", "m2ts", "3gp",
    "ogv", "rmvb", "rm", "asf", "vob", "divx", "f4v",
];
pub const SUBTITLE_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "smi", "sub", "idx", "sup"];

pub const THEMES: &[&str] = &[
    "black",
    "dark-green",
    "navy",
    "dark-gray",
    "caramel",
    "light-gray",
    "slate",
    "beige-pink",
    "lavender",
    "clean-white",
];

/// Speeds offered in the UI (mpv accepts any positive float).
pub const SPEEDS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

pub const RECENT_MAX: usize = 30;
/// Resume only when at least this far in (avoids restarting at 3s).
pub const RESUME_MIN_SECS: f64 = 10.0;
/// Near the end there is nothing worth resuming; start over instead.
pub const RESUME_END_GUARD_SECS: f64 = 30.0;

fn ext_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn is_video_file(path: &Path) -> bool {
    VIDEO_EXTS.contains(&ext_lower(path).as_str())
}

pub fn is_subtitle_file(path: &Path) -> bool {
    SUBTITLE_EXTS.contains(&ext_lower(path).as_str())
}

pub fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .to_string()
}

/// Natural order: "ep2" before "ep10", case-insensitive.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ca), Some(&cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let mut na = String::new();
                    let mut nb = String::new();
                    while ai.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                        na.push(ai.next().unwrap());
                    }
                    while bi.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                        nb.push(bi.next().unwrap());
                    }
                    let ta = na.trim_start_matches('0');
                    let tb = nb.trim_start_matches('0');
                    match ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb)) {
                        Ordering::Equal => continue,
                        other => return other,
                    }
                }
                match ca.cmp(&cb) {
                    Ordering::Equal => {
                        ai.next();
                        bi.next();
                    }
                    other => return other,
                }
            }
        }
    }
}

/// Recursive folder scan for videos. Manual only — called when the user
/// presses Open folder. `on_progress(found)` fires as files are found.
/// Hidden folders are skipped; symlinks to folders are not followed
/// (avoids loops on big disks).
pub fn scan_folder<F: FnMut(usize)>(folder: &Path, mut on_progress: F) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<std::path::PathBuf> = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                if !name.starts_with('.') {
                    stack.push(path);
                }
            } else if is_video_file(&path) {
                out.push(path.to_string_lossy().to_string());
                if out.len() % 25 == 0 {
                    on_progress(out.len());
                }
            }
        }
    }
    out.sort_by(|a, b| natural_cmp(a, b));
    on_progress(out.len());
    out
}

/// Add paths to the play list, skipping exact duplicates already present.
/// Returns (added_paths_in_order, skipped_count).
pub fn dedupe_add(existing: &[String], incoming: &[String]) -> (Vec<String>, usize) {
    let mut added: Vec<String> = Vec::new();
    let mut skipped = 0usize;
    for p in incoming {
        if p.is_empty() || existing.contains(p) || added.contains(p) {
            skipped += 1;
        } else {
            added.push(p.clone());
        }
    }
    (added, skipped)
}

/// Most-recent-first list, de-duplicated, capped.
pub fn push_recent(recent: &mut Vec<String>, path: &str) {
    recent.retain(|p| p != path);
    recent.insert(0, path.to_string());
    recent.truncate(RECENT_MAX);
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub lang: String,
    pub volume: u32,
    pub speed: f64,
    pub repeat: RepeatMode,
    pub shuffle: bool,
    /// Apply the saved position when a video starts (이어보기).
    pub resume: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "caramel".to_string(),
            lang: "en".to_string(),
            volume: 80,
            speed: 1.0,
            repeat: RepeatMode::Off,
            shuffle: false,
            resume: true,
        }
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = "caramel".to_string();
        }
        if self.lang != "ko" {
            self.lang = "en".to_string();
        }
        self.volume = self.volume.min(100);
        self.speed = clamp_speed(self.speed);
    }
}

pub fn clamp_speed(speed: f64) -> f64 {
    if !speed.is_finite() || speed <= 0.0 {
        1.0
    } else {
        speed.clamp(0.25, 4.0)
    }
}

/// Next speed step up/down from the offered list (for [ ] keys).
pub fn speed_step(current: f64, up: bool) -> f64 {
    if up {
        SPEEDS
            .iter()
            .copied()
            .find(|s| *s > current + 0.001)
            .unwrap_or(*SPEEDS.last().unwrap())
    } else {
        SPEEDS
            .iter()
            .rev()
            .copied()
            .find(|s| *s < current - 0.001)
            .unwrap_or(SPEEDS[0])
    }
}

// ---------------------------------------------------------------- positions

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SavedPosition {
    pub pos: f64,
    pub dur: Option<f64>,
}

/// Where to start, given a saved position. None = from the beginning.
pub fn resume_start(saved: Option<SavedPosition>, resume_enabled: bool) -> Option<f64> {
    if !resume_enabled {
        return None;
    }
    let saved = saved?;
    if !saved.pos.is_finite() || saved.pos < RESUME_MIN_SECS {
        return None;
    }
    if let Some(dur) = saved.dur {
        if dur > 0.0 && saved.pos >= dur - RESUME_END_GUARD_SECS {
            return None;
        }
    }
    Some(saved.pos)
}

/// True when playback is effectively finished, so the saved position
/// should be cleared instead of kept for resume.
pub fn position_finished(pos: f64, dur: Option<f64>) -> bool {
    match dur {
        Some(d) if d > 0.0 => pos >= d - RESUME_END_GUARD_SECS || pos / d >= 0.95,
        _ => false,
    }
}

// ---------------------------------------------------------------- queue order

/// Index to play after `current` ends (or Next is pressed).
/// `seed` feeds the shuffle pick so tests are deterministic; the app
/// passes the current time in nanoseconds.
pub fn next_index(
    current: usize,
    len: usize,
    repeat: RepeatMode,
    shuffle: bool,
    seed: u64,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if repeat == RepeatMode::One {
        return Some(current.min(len - 1));
    }
    if shuffle && len > 1 {
        // xorshift64* — tiny, no dependency.
        let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
        if x == 0 {
            x = 0x2545_F491_4F6C_DD1D;
        }
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        // Pick among the len-1 indexes that are not `current`.
        let pick = (r % (len as u64 - 1)) as usize;
        return Some(if pick >= current { pick + 1 } else { pick });
    }
    if current + 1 < len {
        Some(current + 1)
    } else if repeat == RepeatMode::All {
        Some(0)
    } else {
        None
    }
}

pub fn prev_index(current: usize, len: usize) -> Option<usize> {
    if len == 0 || current == 0 {
        None
    } else {
        Some((current - 1).min(len - 1))
    }
}

// ---------------------------------------------------------------- mpv IPC

/// mpv command line. The video shows in mpv's own window; this app is
/// the control + play-list window and talks to mpv over the IPC socket.
pub fn mpv_args(
    socket_path: &str,
    volume: u32,
    speed: f64,
    start_secs: f64,
    subtitle: Option<&str>,
    file: &str,
) -> Vec<String> {
    let mut args = vec![
        format!("--input-ipc-server={}", socket_path),
        "--force-window=yes".to_string(),
        "--keep-open=no".to_string(),
        "--no-terminal".to_string(),
        format!("--volume={}", volume.min(100)),
        format!("--speed={}", clamp_speed(speed)),
        format!("--title=OMA-Video - {}", file_name(file)),
    ];
    if start_secs >= 1.0 {
        args.push(format!("--start={:.1}", start_secs));
    }
    if let Some(sub) = subtitle {
        if !sub.is_empty() {
            args.push(format!("--sub-file={}", sub));
        }
    }
    args.push("--".to_string());
    args.push(file.to_string());
    args
}

/// One IPC line: {"command":[...],"request_id":N}
pub fn mpv_command(command: &[serde_json::Value], request_id: u64) -> String {
    serde_json::json!({"command": command, "request_id": request_id}).to_string()
}

/// Parse one IPC reply line. Returns (request_id, data); event lines
/// (no request_id) return (None, whole object).
pub fn parse_mpv_line(line: &str) -> Option<(Option<u64>, serde_json::Value)> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let rid = v.get("request_id").and_then(|r| r.as_u64());
    let data = v.get("data").cloned().unwrap_or(serde_json::Value::Null);
    if rid.is_some() {
        Some((rid, data))
    } else if v.get("event").is_some() {
        Some((None, v))
    } else {
        None
    }
}

use serde_json::{json, Value};

pub fn cmd_toggle_pause() -> Vec<Value> {
    vec![json!("cycle"), json!("pause")]
}
pub fn cmd_seek_absolute(secs: f64) -> Vec<Value> {
    vec![json!("seek"), json!(secs.max(0.0)), json!("absolute")]
}
pub fn cmd_seek_relative(secs: f64) -> Vec<Value> {
    vec![json!("seek"), json!(secs), json!("relative")]
}
pub fn cmd_set_volume(volume: u32) -> Vec<Value> {
    vec![
        json!("set_property"),
        json!("volume"),
        json!(volume.min(100)),
    ]
}
pub fn cmd_set_speed(speed: f64) -> Vec<Value> {
    vec![
        json!("set_property"),
        json!("speed"),
        json!(clamp_speed(speed)),
    ]
}
pub fn cmd_fullscreen() -> Vec<Value> {
    vec![json!("cycle"), json!("fullscreen")]
}
pub fn cmd_sub_add(path: &str) -> Vec<Value> {
    // "select" makes the added subtitle the active one right away.
    vec![json!("sub-add"), json!(path), json!("select")]
}
pub fn cmd_sub_off() -> Vec<Value> {
    vec![json!("set_property"), json!("sid"), json!("no")]
}
pub fn cmd_get_property(name: &str) -> Vec<Value> {
    vec![json!("get_property"), json!(name)]
}
pub fn cmd_quit() -> Vec<Value> {
    vec![json!("quit")]
}

/// Why playback failed, from mpv's stderr tail. None = no failure seen
/// (normal end of file). A very fast exit with an error line is a
/// failure even if mpv's exit code was 0.
pub fn failure_reason(
    stderr_lines: &[String],
    exit_success: bool,
    ran_secs: f64,
) -> Option<String> {
    let interesting = stderr_lines.iter().rev().find(|l| {
        let s = l.to_lowercase();
        s.contains("error")
            || s.contains("failed")
            || s.contains("no such file")
            || s.contains("permission denied")
            || s.contains("unsupported")
            || s.contains("could not")
            || s.contains("cannot")
    });
    if let Some(line) = interesting {
        if !exit_success || ran_secs < 2.5 {
            return Some(line.trim().to_string());
        }
        return None;
    }
    if !exit_success && ran_secs < 2.5 {
        return Some(
            "mpv exited right away without playing (file may be missing or unsupported)"
                .to_string(),
        );
    }
    None
}

// ---------------------------------------------------------------- state

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct State {
    pub settings: Settings,
    /// 재생목록 — kept across restarts, never auto-played on startup.
    pub playlist: Vec<String>,
    pub recent: Vec<String>,
    pub positions: BTreeMap<String, SavedPosition>,
    /// Last subtitle chosen per video, re-applied when it plays again.
    pub subtitles: BTreeMap<String, String>,
}

impl State {
    pub fn normalize(&mut self) {
        self.settings.normalize();
        self.recent.truncate(RECENT_MAX);
        self.positions
            .retain(|_, p| p.pos.is_finite() && p.pos >= RESUME_MIN_SECS);
    }
}

// ---------------------------------------------------------------- misc

/// 0:07 / 12:34 / 1:02:03 ; "-:--" when unknown.
pub fn format_time(secs: Option<f64>) -> String {
    match secs {
        Some(s) if s.is_finite() && s >= 0.0 => {
            let total = s.round() as u64;
            let (h, m, sec) = (total / 3600, (total % 3600) / 60, total % 60);
            if h > 0 {
                format!("{}:{:02}:{:02}", h, m, sec)
            } else {
                format!("{}:{:02}", m, sec)
            }
        }
        _ => "-:--".to_string(),
    }
}
