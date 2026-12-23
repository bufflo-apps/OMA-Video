//! OMA-Video backend.
//! - The video itself plays in mpv's own window; this app is the
//!   control + play-list (재생목록) window and drives mpv over its
//!   IPC socket (pause/seek/volume/speed/fullscreen/subtitle).
//! - Nothing plays by itself: playback starts only from a user action
//!   (open files, double-click, Play, recent item, Open-With file).
//!   The saved play list is restored on startup but never auto-played.
//! - Resume positions, recent files, per-file subtitles and settings
//!   live in ~/.local/share/omavideo/state.json. No account, no token,
//!   no network. No file is ever deleted or overwritten by this app;
//!   removing/clearing only changes the lists (UI asks first).
//! - mpv missing -> the UI shows install guidance, nothing crashes.
//!   Playback failure -> mpv's stderr reason is shown in the UI.

use omavideo_core::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

struct Player {
    child: Option<Child>,
    socket: String,
    /// Index into the play list; None when the playing file was
    /// removed from the list (it keeps playing, next/prev pause).
    index: Option<usize>,
    current_path: Option<String>,
    subtitle: Option<String>,
    paused: bool,
    started: Option<Instant>,
    stopped_by_user: bool,
    last_error: String,
    stderr_lines: Arc<Mutex<Vec<String>>>,
    last_saved_pos: f64,
}

impl Player {
    fn new() -> Self {
        Player {
            child: None,
            socket: String::new(),
            index: None,
            current_path: None,
            subtitle: None,
            paused: false,
            started: None,
            stopped_by_user: false,
            last_error: String::new(),
            stderr_lines: Arc::new(Mutex::new(Vec::new())),
            last_saved_pos: 0.0,
        }
    }
}

struct Inner {
    state: State,
    player: Player,
    mpv_found: bool,
    pending_files: Vec<String>,
}

struct AppState(Mutex<Inner>);

fn state_path() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".local/share")
        });
    base.join("omavideo").join("state.json")
}

fn load_state() -> State {
    let path = state_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(mut state) = serde_json::from_str::<State>(&text) {
            state.normalize();
            return state;
        }
    }
    State::default()
}

fn save_state(state: &State) {
    let path = state_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(state) {
        // Write-then-rename so a crash mid-write cannot truncate state.
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

fn which(prog: &str) -> bool {
    if let Ok(paths) = std::env::var("PATH") {
        for dir in paths.split(':') {
            if Path::new(dir).join(prog).is_file() {
                return true;
            }
        }
    }
    false
}

fn is_arch() -> bool {
    which("pacman") && !which("apt")
}

fn expand_tilde(path: &str) -> String {
    let p = path.trim();
    if p == "~" {
        std::env::var("HOME").unwrap_or_else(|_| p.to_string())
    } else if let Some(rest) = p.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{}/{}", home.trim_end_matches('/'), rest)
    } else {
        p.to_string()
    }
}

fn seed_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x2545_F491_4F6C_DD1D)
}

// ------------------------------------------------------------ mpv IPC

fn mpv_send(socket: &str, command: Vec<Value>) -> bool {
    if socket.is_empty() {
        return false;
    }
    if let Ok(mut stream) = UnixStream::connect(socket) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
        let line = mpv_command(&command, 1);
        return writeln!(stream, "{}", line).is_ok();
    }
    false
}

/// Query several mpv properties in one connection.
/// Returns request_id -> data for the replies that arrived in time.
fn mpv_query(socket: &str, props: &[&str]) -> std::collections::HashMap<u64, Value> {
    let mut out = std::collections::HashMap::new();
    if socket.is_empty() {
        return out;
    }
    let stream = match UnixStream::connect(socket) {
        Ok(s) => s,
        Err(_) => return out,
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
    let mut writer = match stream.try_clone() {
        Ok(w) => w,
        Err(_) => return out,
    };
    for (i, prop) in props.iter().enumerate() {
        let line = mpv_command(&cmd_get_property(prop), (i + 1) as u64);
        if writeln!(writer, "{}", line).is_err() {
            return out;
        }
    }
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if let Some((Some(rid), data)) = parse_mpv_line(&line) {
            out.insert(rid, data);
            if out.len() >= props.len() {
                break;
            }
        }
    }
    out
}

// ------------------------------------------------------------ playback

/// Persist the current position (이어보기). Near the end the saved
/// position is cleared instead, so a finished video starts over.
fn record_position(inner: &mut Inner, pos: f64, dur: Option<f64>, force_write: bool) {
    let path = match &inner.player.current_path {
        Some(p) => p.clone(),
        None => return,
    };
    if position_finished(pos, dur) {
        if inner.state.positions.remove(&path).is_some() {
            save_state(&inner.state);
        }
        return;
    }
    if pos < RESUME_MIN_SECS {
        return;
    }
    inner
        .state
        .positions
        .insert(path, SavedPosition { pos, dur });
    if force_write || (pos - inner.player.last_saved_pos).abs() >= 3.0 {
        inner.player.last_saved_pos = pos;
        save_state(&inner.state);
    }
}

/// Ask mpv where it is and record that position before stopping.
fn save_current_position(inner: &mut Inner) {
    if inner.player.child.is_none() {
        return;
    }
    let q = mpv_query(&inner.player.socket, &["time-pos", "duration"]);
    if let Some(pos) = q.get(&1).and_then(|v| v.as_f64()) {
        let dur = q.get(&2).and_then(|v| v.as_f64());
        record_position(inner, pos, dur, true);
    }
}

fn stop_child(player: &mut Player) {
    if let Some(mut child) = player.child.take() {
        if !player.socket.is_empty() {
            mpv_send(&player.socket, cmd_quit());
            // Give mpv a moment to exit cleanly, then force it.
            for _ in 0..20 {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    _ => std::thread::sleep(Duration::from_millis(25)),
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    if !player.socket.is_empty() {
        let _ = std::fs::remove_file(&player.socket);
        player.socket.clear();
    }
    player.paused = false;
}

/// Start playlist[index]. `start_override`: Some(0.0) forces the
/// beginning (restart / repeat-one); None applies the resume position.
/// Returns the resume point actually used, if any.
fn start_at(
    inner: &mut Inner,
    index: usize,
    start_override: Option<f64>,
) -> Result<Option<f64>, String> {
    let file = inner
        .state
        .playlist
        .get(index)
        .cloned()
        .ok_or_else(|| "play list is empty".to_string())?;
    if !inner.mpv_found {
        inner.player.last_error = "no-mpv".to_string();
        return Err("no-mpv".to_string());
    }
    if !Path::new(&file).is_file() {
        let msg = format!("file not found: {}", file);
        inner.player.last_error = msg.clone();
        return Err(msg);
    }
    save_current_position(inner);
    stop_child(&mut inner.player);

    let saved = inner.state.positions.get(&file).copied();
    let resume_from = match start_override {
        Some(_) => None,
        None => resume_start(saved, inner.state.settings.resume),
    };
    let start_secs = start_override.or(resume_from).unwrap_or(0.0);
    let subtitle = inner.state.subtitles.get(&file).cloned();
    let socket = format!(
        "/tmp/omavideo-mpv-{}-{}.sock",
        std::process::id(),
        seed_now() % 1_000_000
    );
    let _ = std::fs::remove_file(&socket);
    let args = mpv_args(
        &socket,
        inner.state.settings.volume,
        inner.state.settings.speed,
        start_secs,
        subtitle.as_deref(),
        &file,
    );
    let spawned = Command::new("mpv")
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    match spawned {
        Ok(mut child) => {
            let lines = Arc::new(Mutex::new(Vec::<String>::new()));
            if let Some(stderr) = child.stderr.take() {
                let lines2 = lines.clone();
                std::thread::spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().flatten() {
                        if let Ok(mut guard) = lines2.lock() {
                            guard.push(line);
                            if guard.len() > 40 {
                                guard.remove(0);
                            }
                        }
                    }
                });
            }
            inner.player.child = Some(child);
            inner.player.socket = socket;
            inner.player.index = Some(index);
            inner.player.current_path = Some(file.clone());
            inner.player.subtitle = subtitle;
            inner.player.paused = false;
            inner.player.started = Some(Instant::now());
            inner.player.stopped_by_user = false;
            inner.player.last_error.clear();
            inner.player.stderr_lines = lines;
            inner.player.last_saved_pos = start_secs;
            push_recent(&mut inner.state.recent, &file);
            save_state(&inner.state);
            Ok(resume_from)
        }
        Err(e) => {
            let msg = format!("failed to start mpv: {}", e);
            inner.player.last_error = msg.clone();
            Err(msg)
        }
    }
}

/// Playback status for the UI. Also the place where end-of-file is
/// noticed: advance to the next item (repeat/shuffle aware), or
/// surface the failure reason from mpv's stderr.
fn status_value(inner: &mut Inner) -> Value {
    let mut exited: Option<(bool, f64)> = None;
    if let Some(child) = inner.player.child.as_mut() {
        if let Ok(Some(status)) = child.try_wait() {
            let ran = inner
                .player
                .started
                .map(|t| t.elapsed().as_secs_f64())
                .unwrap_or(0.0);
            exited = Some((status.success(), ran));
        }
    }
    if let Some((success, ran)) = exited {
        inner.player.child = None;
        let lines = inner
            .player
            .stderr_lines
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let failure = if inner.player.stopped_by_user {
            None
        } else {
            failure_reason(&lines, success, ran)
        };
        if let Some(reason) = failure {
            let name = inner
                .player
                .current_path
                .as_deref()
                .map(file_name)
                .unwrap_or_default();
            inner.player.last_error = format!("{} — {}", name, reason);
            inner.player.stopped_by_user = true;
        } else if !inner.player.stopped_by_user {
            // Finished normally: forget its resume point, move on.
            if let Some(path) = inner.player.current_path.clone() {
                if inner.state.positions.remove(&path).is_some() {
                    save_state(&inner.state);
                }
            }
            if let Some(current) = inner.player.index {
                let repeat = inner.state.settings.repeat;
                let next = next_index(
                    current,
                    inner.state.playlist.len(),
                    repeat,
                    inner.state.settings.shuffle,
                    seed_now(),
                );
                if let Some(n) = next {
                    // Repeat-one restarts the same file from 0; a
                    // different file keeps its own resume position.
                    let over = if n == current { Some(0.0) } else { None };
                    if let Err(e) = start_at(inner, n, over) {
                        inner.player.last_error = e;
                        inner.player.stopped_by_user = true;
                    }
                }
            }
        }
    }

    let playing = inner.player.child.is_some();
    let (position, duration, paused) = if playing {
        let q = mpv_query(&inner.player.socket, &["time-pos", "duration", "pause"]);
        let pos = q.get(&1).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let dur = q.get(&2).and_then(|v| v.as_f64());
        let paused = q
            .get(&3)
            .and_then(|v| v.as_bool())
            .unwrap_or(inner.player.paused);
        inner.player.paused = paused;
        if pos > 0.0 {
            record_position(inner, pos, dur, false);
        }
        (pos, dur, paused)
    } else {
        (0.0, None, false)
    };
    json!({
        "mpv_found": inner.mpv_found,
        "playing": playing,
        "paused": paused,
        "position": position,
        "duration": duration,
        "index": inner.player.index,
        "current_path": inner.player.current_path,
        "subtitle": inner.player.subtitle,
        "error": inner.player.last_error,
    })
}

fn play_result(inner: &mut Inner, resumed_from: Option<f64>) -> Value {
    json!({"resumed_from": resumed_from, "status": status_value(inner)})
}

// ------------------------------------------------------------ commands

#[tauri::command]
fn get_state(state: tauri::State<AppState>) -> Value {
    let inner = state.0.lock().unwrap();
    json!({
        "settings": inner.state.settings,
        "playlist": inner.state.playlist,
        "recent": inner.state.recent,
        "positions": inner.state.positions,
        "subtitles": inner.state.subtitles,
        "mpv_found": inner.mpv_found,
        "pending_files": inner.pending_files,
        "version": VERSION_LABEL,
    })
}

#[tauri::command]
fn save_settings(state: tauri::State<AppState>, mut settings: Settings) -> Result<(), String> {
    settings.normalize();
    let mut inner = state.0.lock().unwrap();
    inner.state.settings = settings;
    save_state(&inner.state);
    if inner.player.child.is_some() {
        let socket = inner.player.socket.clone();
        mpv_send(&socket, cmd_set_volume(inner.state.settings.volume));
        mpv_send(&socket, cmd_set_speed(inner.state.settings.speed));
    }
    Ok(())
}

/// Add files to the 재생목록. Subtitle files dropped/opened together
/// are applied to the first video (or the playing one). When
/// `play_first` is set (Open files / drag & drop / Open-With), the
/// first added video starts playing — that is the user's explicit
/// action, never a startup behaviour.
#[tauri::command]
fn add_files(
    state: tauri::State<AppState>,
    paths: Vec<String>,
    play_first: bool,
) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    let mut videos: Vec<String> = Vec::new();
    let mut subtitles: Vec<String> = Vec::new();
    for p in &paths {
        let path = expand_tilde(p);
        if is_subtitle_file(Path::new(&path)) {
            subtitles.push(path);
        } else if is_video_file(Path::new(&path)) || Path::new(&path).is_file() {
            videos.push(path);
        }
    }
    let (added, skipped) = dedupe_add(&inner.state.playlist, &videos);
    let first_new_index = if added.is_empty() {
        // Already in the list: playing it is still what Open means.
        videos
            .first()
            .and_then(|v| inner.state.playlist.iter().position(|p| p == v))
    } else {
        Some(inner.state.playlist.len())
    };
    inner.state.playlist.extend(added.iter().cloned());

    let mut subtitle_applied: Option<String> = None;
    if let Some(sub) = subtitles.first() {
        let target = if inner.player.child.is_some() {
            inner.player.current_path.clone()
        } else {
            added.first().cloned().or_else(|| videos.first().cloned())
        };
        if let Some(target) = target {
            inner.state.subtitles.insert(target.clone(), sub.clone());
            subtitle_applied = Some(sub.clone());
            if inner.player.child.is_some()
                && inner.player.current_path.as_deref() == Some(target.as_str())
            {
                let socket = inner.player.socket.clone();
                mpv_send(&socket, cmd_sub_add(sub));
                inner.player.subtitle = Some(sub.clone());
            }
        }
    }
    save_state(&inner.state);

    let mut resumed_from = None;
    let mut play_error = String::new();
    if play_first {
        if let Some(index) = first_new_index {
            match start_at(&mut inner, index, None) {
                Ok(r) => resumed_from = r,
                Err(e) => play_error = e,
            }
        }
    }
    Ok(json!({
        "added": added.len(),
        "skipped": skipped,
        "subtitle": subtitle_applied,
        "resumed_from": resumed_from,
        "play_error": play_error,
        "playlist": inner.state.playlist,
        "recent": inner.state.recent,
        "status": status_value(&mut inner),
    }))
}

/// Open folder: recursive scan (manual, with progress), videos are
/// added to the 재생목록 but NOT auto-played.
#[tauri::command]
async fn add_folder(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<Value, String> {
    let folder = expand_tilde(&path);
    if folder.is_empty() || !Path::new(&folder).is_dir() {
        return Err(format!("folder not found: {}", folder));
    }
    let app2 = app.clone();
    let folder2 = folder.clone();
    let found = tauri::async_runtime::spawn_blocking(move || {
        scan_folder(Path::new(&folder2), |n| {
            let _ = app2.emit("scan-progress", json!({"folder": folder2, "found": n}));
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    let mut inner = state.0.lock().unwrap();
    let (added, skipped) = dedupe_add(&inner.state.playlist, &found);
    inner.state.playlist.extend(added.iter().cloned());
    save_state(&inner.state);
    Ok(json!({
        "folder": folder,
        "found": found.len(),
        "added": added.len(),
        "skipped": skipped,
        "playlist": inner.state.playlist,
    }))
}

/// Remove items from the 재생목록 (list only — files are untouched;
/// the UI shows what will be removed and asks first).
#[tauri::command]
fn remove_items(state: tauri::State<AppState>, indices: Vec<usize>) -> Value {
    let mut inner = state.0.lock().unwrap();
    let mut sorted = indices.clone();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted.dedup();
    let mut removed = 0usize;
    for i in sorted {
        if i < inner.state.playlist.len() {
            inner.state.playlist.remove(i);
            removed += 1;
            if let Some(current) = inner.player.index {
                if current == i {
                    inner.player.index = None; // keeps playing
                } else if current > i {
                    inner.player.index = Some(current - 1);
                }
            }
        }
    }
    save_state(&inner.state);
    json!({
        "removed": removed,
        "playlist": inner.state.playlist,
        "status": status_value(&mut inner),
    })
}

#[tauri::command]
fn clear_playlist(state: tauri::State<AppState>) -> Value {
    let mut inner = state.0.lock().unwrap();
    save_current_position(&mut inner);
    inner.player.stopped_by_user = true;
    stop_child(&mut inner.player);
    inner.player.index = None;
    inner.player.current_path = None;
    inner.player.subtitle = None;
    let count = inner.state.playlist.len();
    inner.state.playlist.clear();
    save_state(&inner.state);
    json!({"removed": count, "playlist": inner.state.playlist, "status": status_value(&mut inner)})
}

#[tauri::command]
fn clear_recent(state: tauri::State<AppState>) -> Value {
    let mut inner = state.0.lock().unwrap();
    let count = inner.state.recent.len();
    inner.state.recent.clear();
    save_state(&inner.state);
    json!({"removed": count, "recent": inner.state.recent})
}

#[tauri::command]
fn play_index(state: tauri::State<AppState>, index: usize, from_beginning: bool) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    let over = if from_beginning { Some(0.0) } else { None };
    let resumed = start_at(&mut inner, index, over)?;
    Ok(json!({
        "resumed_from": resumed,
        "recent": inner.state.recent,
        "status": status_value(&mut inner),
    }))
}

/// Play a recent file: it joins the 재생목록 first if it is not there.
#[tauri::command]
fn play_recent(state: tauri::State<AppState>, path: String) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    let index = match inner.state.playlist.iter().position(|p| p == &path) {
        Some(i) => i,
        None => {
            inner.state.playlist.push(path.clone());
            inner.state.playlist.len() - 1
        }
    };
    let resumed = start_at(&mut inner, index, None)?;
    Ok(json!({
        "resumed_from": resumed,
        "playlist": inner.state.playlist,
        "recent": inner.state.recent,
        "status": status_value(&mut inner),
    }))
}

#[tauri::command]
fn player_toggle(state: tauri::State<AppState>) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    if inner.player.child.is_none() {
        if inner.state.playlist.is_empty() {
            return Err("nothing to play".to_string());
        }
        let index = inner
            .player
            .index
            .filter(|i| *i < inner.state.playlist.len())
            .unwrap_or(0);
        let resumed = start_at(&mut inner, index, None)?;
        return Ok(play_result(&mut inner, resumed));
    }
    let socket = inner.player.socket.clone();
    if !mpv_send(&socket, cmd_toggle_pause()) {
        return Err("mpv is not responding".to_string());
    }
    inner.player.paused = !inner.player.paused;
    Ok(play_result(&mut inner, None))
}

#[tauri::command]
fn player_stop(state: tauri::State<AppState>) -> Value {
    let mut inner = state.0.lock().unwrap();
    save_current_position(&mut inner);
    inner.player.stopped_by_user = true;
    stop_child(&mut inner.player);
    play_result(&mut inner, None)
}

#[tauri::command]
fn player_next(state: tauri::State<AppState>) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    let current = inner.player.index.ok_or("nothing is playing")?;
    // Manual Next ignores repeat-one; wraps only on repeat-all.
    let repeat = if inner.state.settings.repeat == RepeatMode::One {
        RepeatMode::Off
    } else {
        inner.state.settings.repeat
    };
    match next_index(
        current,
        inner.state.playlist.len(),
        repeat,
        inner.state.settings.shuffle,
        seed_now(),
    ) {
        Some(n) => {
            let resumed = start_at(&mut inner, n, None)?;
            Ok(play_result(&mut inner, resumed))
        }
        None => Ok(play_result(&mut inner, None)),
    }
}

#[tauri::command]
fn player_prev(state: tauri::State<AppState>) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    // PotPlayer-style: well into the video, Prev restarts it first.
    if inner.player.child.is_some() {
        let q = mpv_query(&inner.player.socket, &["time-pos"]);
        if q.get(&1).and_then(|v| v.as_f64()).unwrap_or(0.0) > 5.0 {
            let socket = inner.player.socket.clone();
            mpv_send(&socket, cmd_seek_absolute(0.0));
            return Ok(play_result(&mut inner, None));
        }
    }
    let current = inner.player.index.ok_or("nothing is playing")?;
    match prev_index(current, inner.state.playlist.len()) {
        Some(n) => {
            let resumed = start_at(&mut inner, n, None)?;
            Ok(play_result(&mut inner, resumed))
        }
        None => Ok(play_result(&mut inner, None)),
    }
}

#[tauri::command]
fn player_seek(state: tauri::State<AppState>, secs: f64) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    if inner.player.child.is_none() {
        return Err("nothing is playing".to_string());
    }
    let socket = inner.player.socket.clone();
    mpv_send(&socket, cmd_seek_absolute(secs));
    Ok(play_result(&mut inner, None))
}

#[tauri::command]
fn player_seek_relative(state: tauri::State<AppState>, secs: f64) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    if inner.player.child.is_none() {
        return Err("nothing is playing".to_string());
    }
    let socket = inner.player.socket.clone();
    mpv_send(&socket, cmd_seek_relative(secs));
    Ok(play_result(&mut inner, None))
}

#[tauri::command]
fn player_volume(state: tauri::State<AppState>, volume: u32) -> Value {
    let mut inner = state.0.lock().unwrap();
    inner.state.settings.volume = volume.min(100);
    save_state(&inner.state);
    if inner.player.child.is_some() {
        let socket = inner.player.socket.clone();
        mpv_send(&socket, cmd_set_volume(volume));
    }
    play_result(&mut inner, None)
}

#[tauri::command]
fn player_speed(state: tauri::State<AppState>, speed: f64) -> Value {
    let mut inner = state.0.lock().unwrap();
    inner.state.settings.speed = clamp_speed(speed);
    save_state(&inner.state);
    if inner.player.child.is_some() {
        let socket = inner.player.socket.clone();
        mpv_send(&socket, cmd_set_speed(speed));
    }
    play_result(&mut inner, None)
}

#[tauri::command]
fn player_fullscreen(state: tauri::State<AppState>) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    if inner.player.child.is_none() {
        return Err("nothing is playing".to_string());
    }
    let socket = inner.player.socket.clone();
    if !mpv_send(&socket, cmd_fullscreen()) {
        return Err("mpv is not responding".to_string());
    }
    Ok(play_result(&mut inner, None))
}

/// Choose a subtitle file. Playing -> applied immediately via sub-add.
/// Not playing -> remembered for the selected play-list item and
/// applied on its next play.
#[tauri::command]
fn add_subtitle(
    state: tauri::State<AppState>,
    path: String,
    for_index: Option<usize>,
) -> Result<Value, String> {
    let mut inner = state.0.lock().unwrap();
    let sub = expand_tilde(&path);
    if !Path::new(&sub).is_file() {
        return Err(format!("subtitle file not found: {}", sub));
    }
    if inner.player.child.is_some() {
        let socket = inner.player.socket.clone();
        if !mpv_send(&socket, cmd_sub_add(&sub)) {
            return Err("mpv is not responding".to_string());
        }
        inner.player.subtitle = Some(sub.clone());
        if let Some(current) = inner.player.current_path.clone() {
            inner.state.subtitles.insert(current, sub.clone());
        }
    } else {
        let index = for_index
            .filter(|i| *i < inner.state.playlist.len())
            .ok_or("select a video in the play list first")?;
        let target = inner.state.playlist[index].clone();
        inner.state.subtitles.insert(target, sub.clone());
    }
    save_state(&inner.state);
    Ok(json!({"subtitle": sub, "status": status_value(&mut inner)}))
}

#[tauri::command]
fn subtitle_off(state: tauri::State<AppState>) -> Value {
    let mut inner = state.0.lock().unwrap();
    if inner.player.child.is_some() {
        let socket = inner.player.socket.clone();
        mpv_send(&socket, cmd_sub_off());
    }
    inner.player.subtitle = None;
    if let Some(current) = inner.player.current_path.clone() {
        inner.state.subtitles.remove(&current);
    }
    save_state(&inner.state);
    json!({"status": status_value(&mut inner)})
}

#[tauri::command]
fn player_status(state: tauri::State<AppState>) -> Value {
    let mut inner = state.0.lock().unwrap();
    status_value(&mut inner)
}

// ------------------------------------------------------------ pickers

fn run_cmd(argv: &[String]) -> Result<String, String> {
    if argv.is_empty() {
        return Err("empty command".into());
    }
    match Command::new(&argv[0]).args(&argv[1..]).output() {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).to_string()),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("{} exited with {}", argv[0], out.status)
            } else {
                format!("{}: {}", argv[0], err)
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(format!("{} is not installed", argv[0]))
        }
        Err(e) => Err(format!("{}: {}", argv[0], e)),
    }
}

fn picker_missing_error() -> String {
    format!(
        "No file picker found (kdialog/zenity). Install one: {}",
        if is_arch() {
            "sudo pacman -S kdialog"
        } else {
            "sudo apt install kdialog"
        }
    )
}

fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_else(|_| ".".into())
}

/// kind: "video" (multi) or "subtitle" (single). Empty = cancelled.
#[tauri::command]
async fn pick_files_cmd(kind: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (filter, multiple) = if kind == "subtitle" {
            (
                "*.srt *.ass *.ssa *.vtt *.smi *.sub|Subtitle files",
                false,
            )
        } else {
            (
                "*.mp4 *.mkv *.avi *.mov *.webm *.wmv *.flv *.m4v *.mpg *.mpeg *.ts *.m2ts *.3gp *.ogv *.rmvb|Video files",
                true,
            )
        };
        if which("kdialog") {
            let mut argv = vec![
                "kdialog".to_string(),
                "--getopenfilename".to_string(),
                home_dir(),
                filter.to_string(),
            ];
            if multiple {
                argv.push("--multiple".to_string());
                argv.push("--separate-output".to_string());
            }
            return match run_cmd(&argv) {
                Ok(out) => Ok(out
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()),
                Err(_) => Ok(Vec::new()),
            };
        }
        if which("zenity") {
            let mut argv = vec![
                "zenity".to_string(),
                "--file-selection".to_string(),
                format!("--filename={}/", home_dir()),
            ];
            if multiple {
                argv.push("--multiple".to_string());
                argv.push("--separator=\n".to_string());
            }
            return match run_cmd(&argv) {
                Ok(out) => Ok(out
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()),
                Err(_) => Ok(Vec::new()),
            };
        }
        Err(picker_missing_error())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Empty string = cancelled.
#[tauri::command]
async fn pick_folder_cmd() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if which("kdialog") {
            return match run_cmd(&[
                "kdialog".into(),
                "--getexistingdirectory".into(),
                home_dir(),
            ]) {
                Ok(out) => Ok(out.trim().to_string()),
                Err(_) => Ok(String::new()),
            };
        }
        if which("zenity") {
            return match run_cmd(&[
                "zenity".into(),
                "--file-selection".into(),
                "--directory".into(),
                format!("--filename={}/", home_dir()),
            ]) {
                Ok(out) => Ok(out.trim().to_string()),
                Err(_) => Ok(String::new()),
            };
        }
        Err(picker_missing_error())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

pub fn run() {
    let state = load_state();
    // Files from the command line (file manager "Open With"): added to
    // the 재생목록 and the first one plays, once, at startup.
    let pending_files: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .filter(|a| Path::new(a).is_file())
        .collect();

    tauri::Builder::default()
        .manage(AppState(Mutex::new(Inner {
            state,
            player: Player::new(),
            mpv_found: which("mpv"),
            pending_files,
        })))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                use tauri::Manager;
                let state = window.state::<AppState>();
                let mut inner = state.0.lock().unwrap();
                save_current_position(&mut inner);
                inner.player.stopped_by_user = true;
                stop_child(&mut inner.player);
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_settings,
            add_files,
            add_folder,
            remove_items,
            clear_playlist,
            clear_recent,
            play_index,
            play_recent,
            player_toggle,
            player_stop,
            player_next,
            player_prev,
            player_seek,
            player_seek_relative,
            player_volume,
            player_speed,
            player_fullscreen,
            add_subtitle,
            subtitle_off,
            player_status,
            pick_files_cmd,
            pick_folder_cmd,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Video");
}
