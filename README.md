# OMA-Video

A simple Linux video player (PotPlayer-style core only), part of OneMoreApp (OMA).
The video plays in **mpv's own window**; OMA-Video is the play-list (재생목록)
and control window, driving mpv over its IPC socket.

Version: `omavideo-v3 · v0.3.0`

## Features (v1 core)

- Open video files (picker, drag & drop, file-manager "Open With") — added to
  the play list and the first one plays.
- Open a folder — recursive scan with progress, videos added to the play list
  (not auto-played). Duplicates are skipped and counted.
- Play list (재생목록): double-click to play, search filter, remove selected /
  clear all — always with a preview + confirmation first, and **files are
  never deleted or overwritten** (only the list changes).
- Playback via mpv IPC: play/pause, seek bar, ±10s/60s keys, volume, speed
  (0.5×–2×), previous/next, repeat off/all/one, shuffle, fullscreen
  (in the mpv window).
- Subtitles: pick a subtitle file (srt/ass/vtt/smi/…) while playing to apply
  it immediately, or select a video first and it is remembered for that file.
  Dropping a video + subtitle together applies the subtitle too.
- Recent files (30) and **resume positions**: where you stopped is saved per
  file and playback continues from there (with a "From beginning" button).
  Finished videos start over. Resume can be turned off in Tools / toolbar.
- Playback failure shows the reason from mpv (missing file, unsupported
  format, …) instead of failing silently.
- If mpv is not installed, the app shows install guidance and does not crash.
- 10 themes (Black, Dark Green, Navy, Dark Gray, Cafe Caramel, Light Gray,
  Slate Blue, Beige Pink, Lavender, Clean White), pastel caramel by default.
  English by default, Korean in the language selector (saved).
- Nothing plays by itself: the play list is restored on startup, but
  playback only starts from your action.
- State: `~/.local/share/omavideo/state.json` (settings, play list, recent,
  resume positions, per-file subtitles). No account, no token, no network.

Keys: Space play/pause · ←/→ seek 10s (Shift 60s) · ↑/↓ volume ·
F fullscreen · N/P next/previous · [ ] speed · M mute ·
Enter play selected · Del remove selected.

Not in v1: embedded video surface (mpv window is separate), chapters,
bookmarks, capture, filters/effects, streaming URLs, playlist files
(m3u), audio/subtitle track menus beyond adding a subtitle file.

## Build & install (Xubuntu 24.04 KDE X11 first, Arch next)

```bash
./build-appimage.sh --install-deps --install
```

`--install-deps` installs the Tauri build packages **and mpv / ffmpeg /
kdialog** (apt on Ubuntu, pacman on Arch). `--install` puts the AppImage in
`~/.local/opt/omavideo/`, adds the `omavideo` command and an app-menu entry.
It does **not** change your default video app; use "Open With" to pick
OMA-Video. Remove with `./install-appimage.sh --uninstall`
(settings in `~/.local/share/omavideo` are kept).

Playback requires mpv at runtime:

```bash
sudo apt install -y mpv ffmpeg      # Ubuntu / Xubuntu
sudo pacman -S mpv ffmpeg           # Arch
```

## Layout

- `src/` — frontend (menus File/Edit/Tools/Help, toolbar, play list,
  now-playing + recent, transport bar)
- `src-tauri/` — Tauri backend (mpv process + IPC socket, pickers, state)
- `crates/omavideo-core/` — pure logic + tests (play-list order, resume
  rules, mpv IPC command builders, failure-reason parsing)

---

# OMA-Video (한국어)

리눅스 동영상 플레이어 (팟플레이어 핵심만), OneMoreApp(OMA) 시리즈입니다.
영상은 **mpv 창**에 나오고, OMA-Video는 재생목록과 제어 창이며
mpv를 IPC 소켓으로 제어합니다.

버전: `omavideo-v3 · v0.3.0`

## 기능 (v1 핵심)

- 동영상 파일 열기 (선택창, 끌어다 놓기, 파일관리자 "다른 프로그램으로 열기")
  — 재생목록에 추가되고 첫 번째가 재생됩니다.
- 폴더 열기 — 하위 폴더까지 스캔(진행 표시), 재생목록에 추가만 하고
  저절로 재생하지 않습니다. 중복은 건너뛰고 개수를 알려줍니다.
- 재생목록: 두 번 누르면 재생, 검색, 선택 빼기/전부 비우기 —
  미리보기+확인 후에만 하고, **파일은 절대 지우거나 덮어쓰지 않습니다**
  (목록만 바뀝니다).
- mpv IPC 재생 제어: 재생/일시정지, 탐색바, ←/→ 10초(Shift 60초),
  볼륨, 배속(0.5×–2×), 이전/다음, 반복 끔/전체/한 개, 셔플,
  전체화면(mpv 창).
- 자막: 재생 중에 자막 파일(srt/ass/vtt/smi 등)을 고르면 바로 적용되고,
  재생 전이면 선택한 영상에 기억해 둡니다. 영상+자막을 같이 끌어다
  놓아도 적용됩니다.
- 최근 파일 30개와 **이어보기**: 멈춘 위치를 파일별로 저장해 그 자리부터
  재생합니다 ("처음부터" 버튼 있음). 다 본 영상은 처음부터 시작합니다.
  이어보기는 도구 메뉴/툴바에서 끌 수 있습니다.
- 재생 실패 시 이유(mpv 메시지: 파일 없음, 지원 안 되는 형식 등)를
  보여줍니다. 조용히 실패하지 않습니다.
- mpv가 없으면 설치 안내를 보여주고, 프로그램이 죽지 않습니다.
- 테마 10종 (Black, Dark Green, Navy, Dark Gray, Cafe Caramel, Light Gray,
  Slate Blue, Beige Pink, Lavender, Clean White), 기본 파스텔 카라멜.
  영어 기본, 한국어는 언어 선택에서 (저장됨).
- 저절로 재생하지 않습니다: 재생목록은 다음에 켤 때도 남아 있지만
  재생은 직접 눌러야 시작됩니다.
- 저장: `~/.local/share/omavideo/state.json` (설정, 재생목록, 최근 파일,
  이어보기 위치, 파일별 자막). 계정·토큰·네트워크 없음.

단축키: Space 재생/일시정지 · ←/→ 10초 이동(Shift 60초) · ↑/↓ 볼륨 ·
F 전체화면 · N/P 다음/이전 · [ ] 배속 · M 음소거 ·
Enter 선택 재생 · Del 선택 빼기.

v1에 없음: 창 안에 영상 넣기(mpv 창 별도), 챕터, 북마크, 캡처,
필터/효과, 스트리밍 주소, 재생목록 파일(m3u), 자막 파일 추가 외의
오디오/자막 트랙 메뉴.

## 빌드·설치 (Xubuntu 24.04 KDE X11 먼저, 그다음 Arch)

```bash
./build-appimage.sh --install-deps --install
```

`--install-deps`는 Tauri 빌드 패키지와 **mpv / ffmpeg / kdialog**를 같이
설치합니다 (Ubuntu는 apt, Arch는 pacman). `--install`은 AppImage를
`~/.local/opt/omavideo/`에 넣고 `omavideo` 명령과 앱 메뉴를 만듭니다.
기본 동영상 앱은 바꾸지 않습니다. 제거는
`./install-appimage.sh --uninstall` (설정은 그대로 둡니다).

재생에는 mpv가 필요합니다:

```bash
sudo apt install -y mpv ffmpeg      # Ubuntu / Xubuntu
sudo pacman -S mpv ffmpeg           # Arch
```
