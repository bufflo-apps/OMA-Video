use omavideo_core::*;
use serde_json::json;
use std::path::Path;

#[test]
fn video_and_subtitle_extensions() {
    assert!(is_video_file(Path::new("/v/movie.MKV")));
    assert!(is_video_file(Path::new("/v/clip.webm")));
    assert!(!is_video_file(Path::new("/v/song.mp3")));
    assert!(!is_video_file(Path::new("/v/noext")));
    assert!(is_subtitle_file(Path::new("/v/movie.srt")));
    assert!(is_subtitle_file(Path::new("/v/movie.ASS")));
    assert!(!is_subtitle_file(Path::new("/v/movie.mp4")));
}

#[test]
fn natural_sort_episodes() {
    let mut v = vec!["ep10.mkv", "ep2.mkv", "Ep1.mkv", "ep02b.mkv"];
    v.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(v, vec!["Ep1.mkv", "ep2.mkv", "ep02b.mkv", "ep10.mkv"]);
}

#[test]
fn scan_folder_finds_videos_only() {
    let dir = std::env::temp_dir().join(format!("omavideo-scan-{}", std::process::id()));
    let sub = dir.join("season1");
    let hidden = dir.join(".hidden");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&hidden).unwrap();
    for p in [
        dir.join("b-ep2.mkv"),
        dir.join("a-ep10.mp4"),
        dir.join("note.txt"),
        sub.join("c-ep1.avi"),
        hidden.join("secret.mp4"),
    ] {
        std::fs::write(&p, b"x").unwrap();
    }
    let mut progress = 0usize;
    let found = scan_folder(&dir, |n| progress = n);
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(progress, 3);
    assert!(found.iter().all(|p| !p.contains(".hidden")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn dedupe_add_skips_existing() {
    let existing = vec!["/a.mp4".to_string()];
    let incoming = vec![
        "/a.mp4".to_string(),
        "/b.mkv".to_string(),
        "/b.mkv".to_string(),
        "".to_string(),
    ];
    let (added, skipped) = dedupe_add(&existing, &incoming);
    assert_eq!(added, vec!["/b.mkv".to_string()]);
    assert_eq!(skipped, 3);
}

#[test]
fn recent_dedupe_and_cap() {
    let mut recent: Vec<String> = (0..40).map(|i| format!("/v{i}.mp4")).collect();
    push_recent(&mut recent, "/v5.mp4");
    assert_eq!(recent[0], "/v5.mp4");
    assert_eq!(recent.iter().filter(|p| *p == "/v5.mp4").count(), 1);
    assert_eq!(recent.len(), RECENT_MAX);
}

#[test]
fn repeat_cycle_and_next_prev() {
    assert_eq!(RepeatMode::Off.cycle(), RepeatMode::All);
    assert_eq!(RepeatMode::All.cycle(), RepeatMode::One);
    assert_eq!(RepeatMode::One.cycle(), RepeatMode::Off);
    assert_eq!(next_index(0, 3, RepeatMode::Off, false, 1), Some(1));
    assert_eq!(next_index(2, 3, RepeatMode::Off, false, 1), None);
    assert_eq!(next_index(2, 3, RepeatMode::All, false, 1), Some(0));
    assert_eq!(next_index(2, 3, RepeatMode::One, false, 1), Some(2));
    assert_eq!(next_index(0, 0, RepeatMode::All, false, 1), None);
    assert_eq!(prev_index(0, 3), None);
    assert_eq!(prev_index(2, 3), Some(1));
}

#[test]
fn shuffle_never_picks_current() {
    for seed in 0..200u64 {
        let n = next_index(2, 5, RepeatMode::Off, true, seed * 7919 + 13).unwrap();
        assert_ne!(n, 2);
        assert!(n < 5);
    }
    // One item + shuffle + repeat-all wraps to itself via the plain path.
    assert_eq!(next_index(0, 1, RepeatMode::All, true, 42), Some(0));
}

#[test]
fn resume_rules() {
    let mid = Some(SavedPosition {
        pos: 754.0,
        dur: Some(3600.0),
    });
    assert_eq!(resume_start(mid, true), Some(754.0));
    assert_eq!(resume_start(mid, false), None);
    let early = Some(SavedPosition {
        pos: 5.0,
        dur: Some(3600.0),
    });
    assert_eq!(resume_start(early, true), None);
    let near_end = Some(SavedPosition {
        pos: 3590.0,
        dur: Some(3600.0),
    });
    assert_eq!(resume_start(near_end, true), None);
    let unknown_dur = Some(SavedPosition {
        pos: 754.0,
        dur: None,
    });
    assert_eq!(resume_start(unknown_dur, true), Some(754.0));
    assert_eq!(resume_start(None, true), None);
    assert!(position_finished(3590.0, Some(3600.0)));
    assert!(!position_finished(754.0, Some(3600.0)));
    assert!(!position_finished(754.0, None));
}

#[test]
fn mpv_args_shape() {
    let args = mpv_args(
        "/tmp/s.sock",
        80,
        1.5,
        754.25,
        Some("/v/sub.srt"),
        "/v/My Movie.mkv",
    );
    assert!(args.contains(&"--input-ipc-server=/tmp/s.sock".to_string()));
    assert!(args.contains(&"--volume=80".to_string()));
    assert!(args.contains(&"--speed=1.5".to_string()));
    assert!(
        args.contains(&"--start=754.2".to_string()) || args.contains(&"--start=754.3".to_string())
    );
    assert!(args.contains(&"--sub-file=/v/sub.srt".to_string()));
    assert_eq!(args[args.len() - 2], "--");
    assert_eq!(args[args.len() - 1], "/v/My Movie.mkv");
    // No resume / no subtitle -> those options are absent, volume clamped.
    let plain = mpv_args("/tmp/s.sock", 250, 1.0, 0.0, None, "/v/a.mp4");
    assert!(plain.contains(&"--volume=100".to_string()));
    assert!(!plain.iter().any(|a| a.starts_with("--start=")));
    assert!(!plain.iter().any(|a| a.starts_with("--sub-file=")));
}

#[test]
fn ipc_command_json() {
    assert_eq!(
        mpv_command(&cmd_toggle_pause(), 1),
        r#"{"command":["cycle","pause"],"request_id":1}"#
    );
    assert_eq!(
        mpv_command(&cmd_seek_absolute(90.0), 2),
        r#"{"command":["seek",90.0,"absolute"],"request_id":2}"#
    );
    assert_eq!(cmd_seek_absolute(-5.0)[1], json!(0.0));
    assert_eq!(
        mpv_command(&cmd_set_volume(140), 3),
        r#"{"command":["set_property","volume",100],"request_id":3}"#
    );
    assert_eq!(
        cmd_set_speed(1.25),
        vec![json!("set_property"), json!("speed"), json!(1.25)]
    );
    assert_eq!(cmd_set_speed(0.0)[2], json!(1.0));
    assert_eq!(cmd_fullscreen(), vec![json!("cycle"), json!("fullscreen")]);
    assert_eq!(
        cmd_sub_add("/v/a.srt"),
        vec![json!("sub-add"), json!("/v/a.srt"), json!("select")]
    );
    assert_eq!(
        cmd_sub_off(),
        vec![json!("set_property"), json!("sid"), json!("no")]
    );
    assert_eq!(
        cmd_get_property("time-pos"),
        vec![json!("get_property"), json!("time-pos")]
    );
}

#[test]
fn ipc_reply_parsing() {
    let (rid, data) = parse_mpv_line(r#"{"data":754.5,"request_id":1,"error":"success"}"#).unwrap();
    assert_eq!(rid, Some(1));
    assert_eq!(data, json!(754.5));
    let (rid, ev) = parse_mpv_line(r#"{"event":"end-file","reason":"eof"}"#).unwrap();
    assert_eq!(rid, None);
    assert_eq!(ev["reason"], json!("eof"));
    assert!(parse_mpv_line("not json").is_none());
    assert!(parse_mpv_line(r#"{"error":"property unavailable"}"#).is_none());
}

#[test]
fn failure_reason_heuristics() {
    let err = vec![
        " (+) Video --vid=1 (h264)".to_string(),
        "[file] Cannot open file '/v/gone.mkv': No such file or directory".to_string(),
        "Failed to open /v/gone.mkv.".to_string(),
    ];
    let reason = failure_reason(&err, false, 0.4).unwrap();
    assert!(reason.contains("Failed to open"), "{reason}");
    // Same error line but after a long successful play = not a failure.
    assert!(failure_reason(&err, true, 3600.0).is_none());
    // Clean EOF.
    assert!(failure_reason(&[], true, 3600.0).is_none());
    // Fast silent non-zero exit still explains itself.
    assert!(failure_reason(&[], false, 0.3).is_some());
}

#[test]
fn settings_and_state_normalize() {
    let mut s = Settings {
        theme: "neon".into(),
        lang: "fr".into(),
        volume: 999,
        speed: -2.0,
        ..Settings::default()
    };
    s.normalize();
    assert_eq!(s.theme, "caramel");
    assert_eq!(s.lang, "en");
    assert_eq!(s.volume, 100);
    assert_eq!(s.speed, 1.0);
    let mut st = State::default();
    st.positions.insert(
        "/a.mp4".into(),
        SavedPosition {
            pos: 3.0,
            dur: None,
        },
    );
    st.positions.insert(
        "/b.mp4".into(),
        SavedPosition {
            pos: 300.0,
            dur: None,
        },
    );
    st.normalize();
    assert!(!st.positions.contains_key("/a.mp4"));
    assert!(st.positions.contains_key("/b.mp4"));
    // Round-trip through JSON like state.json does.
    let text = serde_json::to_string(&st).unwrap();
    let back: State = serde_json::from_str(&text).unwrap();
    assert_eq!(back.settings.theme, "caramel");
    assert!(back.settings.resume);
}

#[test]
fn speed_steps_and_time_format() {
    assert_eq!(speed_step(1.0, true), 1.25);
    assert_eq!(speed_step(1.0, false), 0.75);
    assert_eq!(speed_step(2.0, true), 2.0);
    assert_eq!(speed_step(0.5, false), 0.5);
    assert_eq!(format_time(Some(7.0)), "0:07");
    assert_eq!(format_time(Some(754.0)), "12:34");
    assert_eq!(format_time(Some(3723.0)), "1:02:03");
    assert_eq!(format_time(None), "-:--");
}
