"use strict";
/* OMA-Video frontend. The video plays in mpv's own window; this window
   is the control + 재생목록 (play list) + recent files.
   Nothing plays by itself: playback starts only from a user action.
   Removing/clearing lists asks first with a preview; files are never
   deleted or overwritten. */
const invoke = window.__TAURI__?.core?.invoke;
const DEMO = !invoke;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? "").replace(/[&<>"]/g,
  (c) => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;"}[c]));
const baseName = (p) => String(p || "").split("/").pop() || String(p || "");

const THEMES = [["black","Black"],["dark-green","Dark Green"],["navy","Navy"],
  ["dark-gray","Dark Gray"],["caramel","Cafe Caramel"],["light-gray","Light Gray"],
  ["slate","Slate Blue"],["beige-pink","Beige Pink"],["lavender","Lavender"],
  ["clean-white","Clean White"]];
const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];

const I18N = {
  en: { mFile:"File", mEdit:"Edit", mTools:"Tools", mHelp:"Help",
    openFiles:"Open files…", openFolder:"Open folder…",
    addSubtitle:"Add subtitle file…", subtitleOff:"Subtitles off", quit:"Quit",
    removeSelected:"Remove selected from play list",
    clearPlaylist:"Clear play list…", clearRecent:"Clear recent files…",
    fullscreen:"Fullscreen (mpv window)", about:"About / keys",
    mpvHelp:"mpv install guidance",
    openFilesBtn:"📂 Open files", openFolderBtn:"🗂 Open folder",
    subtitleBtn:"💬 Subtitle", fullscreenBtn:"⛶ Fullscreen",
    resume:"Resume", playList:"Play List", remove:"Remove", clear:"Clear…",
    nowPlaying:"Now Playing", recent:"Recent Files",
    searchPh:"Search play list…",
    emptyList:"Play list is empty.\nOpen files or a folder, or drop videos here.\nThe list is kept for next time, but nothing plays by itself.",
    emptySearch:"No videos match the search.",
    emptyRecent:"No recent files yet.",
    hint:"Double-click plays. Video shows in the mpv window; this window controls it. Positions are saved for resume.",
    count:(n)=>`${n} video(s)`,
    playTip:"Play / pause (Space)", prevTip:"Previous (restarts if >5s in)",
    nextTip:"Next", stopTip:"Stop (position saved)",
    repeatOff:"Repeat: Off", repeatAll:"Repeat: All", repeatOne:"Repeat: One",
    shuffleOn:"Shuffle: On", shuffleOff:"Shuffle: Off",
    resumeOn:"Resume position: On", resumeOff:"Resume position: Off",
    volumeTip:"Volume", speedTip:"Playback speed",
    noMpv:`<b>mpv</b> is not installed, so videos cannot play yet. Install it, then restart OMA-Video:
      Ubuntu <code>sudo apt install -y mpv ffmpeg</code> · Arch <code>sudo pacman -S mpv ffmpeg</code>
      (the build script's <code>--install-deps</code> installs mpv/ffmpeg/kdialog too)`,
    added:(a,s)=>`Added ${a} video(s)${s?`, skipped ${s} duplicate(s)`:""}`,
    folderAdded:(f,found,a,s)=>`${f}: found ${found}, added ${a}${s?`, skipped ${s} duplicate(s)`:""}`,
    scanning:(f,n)=>`Scanning ${f}… ${n} found`,
    scanTitle:"Open folder",
    subtitleApplied:(n)=>`Subtitle applied: ${n}`,
    subtitleSaved:(n)=>`Subtitle saved for next play: ${n}`,
    subtitleOffDone:"Subtitles off",
    resumed:(at)=>`Resumed at ${at}`,
    fromBeginning:"↩ From beginning",
    resumedNote:(at)=>`Resumed at ${at} — `,
    selectFirst:"Select a video in the play list first.",
    nothingToPlay:"Nothing to play. Open a video file first.",
    notPlaying:"Nothing is playing.",
    removeTitle:"Remove from play list?",
    removeBody:(names)=>`These will be removed from the 재생목록 (play list) only. <b>Files stay untouched.</b><ul>${names}</ul>`,
    clearTitle:"Clear play list?",
    clearBody:(n,names)=>`All ${n} item(s) will be removed from the 재생목록 and playback stops. <b>Files stay untouched.</b><ul>${names}</ul>`,
    clearRecentTitle:"Clear recent files?",
    clearRecentBody:(n,names)=>`The recent list (${n} item(s)) will be cleared. Resume positions are kept.<ul>${names}</ul>`,
    removed:(n)=>`Removed ${n} item(s) from the list`,
    cleared:(n)=>`Cleared ${n} item(s)`,
    cancel:"Cancel", ok:"OK", close:"Close",
    nowNone:"—", subtitleNone:"No subtitle", subtitleIs:(n)=>`💬 ${n}`,
    demoNote:"DEMO — sample data, no real files are played.",
    demoPicker:"DEMO: file picker is not available here.",
    aboutBody:`<b>OMA-Video</b> omavideo-v2 · v0.2.0<br>
      Video plays in the <b>mpv window</b>; this window is the play list (재생목록) and controls.<br><br>
      Keys: Space play/pause · ←/→ seek 10s (Shift 60s) · ↑/↓ volume ·
      F fullscreen · N/P next/previous · [ ] speed · M mute · Enter play selected · Del remove selected<br><br>
      Resume positions, recent files and per-file subtitles are saved in
      <code>~/.local/share/omavideo/state.json</code>. Nothing plays by itself on startup.`,
    mpvHelpBody:`Playback needs <b>mpv</b> (controlled over its IPC socket).<br><br>
      Ubuntu / Xubuntu: <code>sudo apt install -y mpv ffmpeg kdialog</code><br>
      Arch: <code>sudo pacman -S mpv ffmpeg kdialog</code><br><br>
      Or build with <code>./build-appimage.sh --install-deps --install</code>,
      which installs mpv/ffmpeg/kdialog together with the build packages.`,
    playFailed:"Playback failed",
    noMpvShort:"mpv is not installed. Install mpv (see Help > mpv install guidance), then restart.",
    moreItems:(n)=>`<li>… and ${n} more</li>`,
  },
  ko: { mFile:"파일", mEdit:"편집", mTools:"도구", mHelp:"도움말",
    openFiles:"파일 열기…", openFolder:"폴더 열기…",
    addSubtitle:"자막 파일 추가…", subtitleOff:"자막 끄기", quit:"종료",
    removeSelected:"선택 항목 재생목록에서 빼기",
    clearPlaylist:"재생목록 비우기…", clearRecent:"최근 파일 비우기…",
    fullscreen:"전체화면 (mpv 창)", about:"정보 / 단축키",
    mpvHelp:"mpv 설치 안내",
    openFilesBtn:"📂 파일 열기", openFolderBtn:"🗂 폴더 열기",
    subtitleBtn:"💬 자막", fullscreenBtn:"⛶ 전체화면",
    resume:"이어보기", playList:"재생목록", remove:"빼기", clear:"비우기…",
    nowPlaying:"재생 중", recent:"최근 파일",
    searchPh:"재생목록 검색…",
    emptyList:"재생목록이 비어 있습니다.\n파일이나 폴더를 열거나, 동영상을 여기에 끌어다 놓으세요.\n목록은 다음에 켤 때도 남아 있지만, 저절로 재생되지는 않습니다.",
    emptySearch:"검색에 맞는 동영상이 없습니다.",
    emptyRecent:"최근 파일이 아직 없습니다.",
    hint:"두 번 누르면 재생합니다. 영상은 mpv 창에 나오고, 이 창에서 제어합니다. 재생 위치는 이어보기용으로 저장됩니다.",
    count:(n)=>`${n}개`,
    playTip:"재생 / 일시정지 (Space)", prevTip:"이전 (5초 넘게 봤으면 처음부터)",
    nextTip:"다음", stopTip:"정지 (위치 저장됨)",
    repeatOff:"반복: 끔", repeatAll:"반복: 전체", repeatOne:"반복: 한 개",
    shuffleOn:"셔플: 켬", shuffleOff:"셔플: 끔",
    resumeOn:"이어보기: 켬", resumeOff:"이어보기: 끔",
    volumeTip:"볼륨", speedTip:"재생 속도",
    noMpv:`<b>mpv</b>가 설치되어 있지 않아 아직 재생할 수 없습니다. 설치한 뒤 OMA-Video를 다시 시작하세요:
      Ubuntu <code>sudo apt install -y mpv ffmpeg</code> · Arch <code>sudo pacman -S mpv ffmpeg</code>
      (빌드 스크립트 <code>--install-deps</code>가 mpv/ffmpeg/kdialog까지 같이 설치합니다)`,
    added:(a,s)=>`${a}개 추가했어요${s?`, 중복 ${s}개 건너뜀`:""}`,
    folderAdded:(f,found,a,s)=>`${f}: ${found}개 찾음, ${a}개 추가${s?`, 중복 ${s}개 건너뜀`:""}`,
    scanning:(f,n)=>`${f} 스캔 중… ${n}개 찾음`,
    scanTitle:"폴더 열기",
    subtitleApplied:(n)=>`자막 적용: ${n}`,
    subtitleSaved:(n)=>`다음 재생 때 적용할 자막 저장: ${n}`,
    subtitleOffDone:"자막을 껐어요",
    resumed:(at)=>`${at}부터 이어서 재생합니다`,
    fromBeginning:"↩ 처음부터",
    resumedNote:(at)=>`${at}부터 이어보기 중 — `,
    selectFirst:"먼저 재생목록에서 동영상을 선택하세요.",
    nothingToPlay:"재생할 것이 없습니다. 먼저 동영상 파일을 여세요.",
    notPlaying:"재생 중인 영상이 없습니다.",
    removeTitle:"재생목록에서 뺄까요?",
    removeBody:(names)=>`아래 항목을 재생목록에서만 뺍니다. <b>파일은 그대로 둡니다.</b><ul>${names}</ul>`,
    clearTitle:"재생목록을 비울까요?",
    clearBody:(n,names)=>`재생목록 ${n}개를 전부 빼고 재생을 멈춥니다. <b>파일은 그대로 둡니다.</b><ul>${names}</ul>`,
    clearRecentTitle:"최근 파일을 비울까요?",
    clearRecentBody:(n,names)=>`최근 파일 목록 ${n}개를 비웁니다. 이어보기 위치는 그대로 둡니다.<ul>${names}</ul>`,
    removed:(n)=>`목록에서 ${n}개 뺐어요`,
    cleared:(n)=>`${n}개 비웠어요`,
    cancel:"취소", ok:"확인", close:"닫기",
    nowNone:"—", subtitleNone:"자막 없음", subtitleIs:(n)=>`💬 ${n}`,
    demoNote:"DEMO — 샘플 데이터입니다. 실제 파일은 재생되지 않습니다.",
    demoPicker:"DEMO: 여기서는 파일 선택창을 쓸 수 없습니다.",
    aboutBody:`<b>OMA-Video</b> omavideo-v2 · v0.2.0<br>
      영상은 <b>mpv 창</b>에 나오고, 이 창은 재생목록과 제어용입니다.<br><br>
      단축키: Space 재생/일시정지 · ←/→ 10초 이동 (Shift 60초) · ↑/↓ 볼륨 ·
      F 전체화면 · N/P 다음/이전 · [ ] 배속 · M 음소거 · Enter 선택 재생 · Del 선택 빼기<br><br>
      이어보기 위치·최근 파일·파일별 자막은
      <code>~/.local/share/omavideo/state.json</code>에 저장됩니다. 시작할 때 저절로 재생하지 않습니다.`,
    mpvHelpBody:`재생에는 <b>mpv</b>가 필요합니다 (IPC 소켓으로 제어합니다).<br><br>
      Ubuntu / Xubuntu: <code>sudo apt install -y mpv ffmpeg kdialog</code><br>
      Arch: <code>sudo pacman -S mpv ffmpeg kdialog</code><br><br>
      또는 <code>./build-appimage.sh --install-deps --install</code>로 빌드하면
      mpv/ffmpeg/kdialog까지 같이 설치됩니다.`,
    playFailed:"재생 실패",
    noMpvShort:"mpv가 설치되어 있지 않습니다. mpv를 설치한 뒤(도움말 > mpv 설치 안내) 다시 시작하세요.",
    moreItems:(n)=>`<li>… 외 ${n}개</li>`,
  },
};

let S = { settings:{theme:"caramel",lang:"en",volume:80,speed:1,repeat:"off",shuffle:false,resume:true},
          playlist:[], recent:[], positions:{}, subtitles:{}, mpv_found:true };
let ST = { playing:false, paused:false, position:0, duration:null, index:null,
           current_path:null, subtitle:null, error:"", mpv_found:true };
let selected = -1;             // selected play-list index
let draggingProgress = false;
let lastErrorShown = "";
let resumedFor = null;         // {path, at} for the "from beginning" note
let scanJob = null;
let mutedFrom = null;

const t = () => I18N[S.settings.lang] || I18N.en;
function fmtTime(secs){
  if (secs == null || !isFinite(secs) || secs < 0) return "-:--";
  const total = Math.round(secs);
  const h = Math.floor(total/3600), m = Math.floor((total%3600)/60), s = total%60;
  return h > 0 ? `${h}:${String(m).padStart(2,"0")}:${String(s).padStart(2,"0")}`
               : `${m}:${String(s).padStart(2,"0")}`;
}
function status(msg, busy){
  $("statusMsg").textContent = msg || "";
  $("statusMsg").classList.toggle("busy", !!busy);
}
async function call(cmd, args){ return invoke(cmd, args); }
function toastDone(msg){ window.OMAProgress.toast(msg, "done"); status(msg); }
function toastFail(msg){ window.OMAProgress.toast(msg, "fail"); status(msg); }

// ------------------------------------------------------------- DEMO data
function demoState(){
  const dir = "/home/user/Videos";
  const playlist = [`${dir}/Trip to Busan - ep1.mp4`, `${dir}/Trip to Busan - ep2.mkv`,
    `${dir}/Trip to Busan - ep10.mkv`, `${dir}/Cooking Class 03.webm`,
    `${dir}/Old Movie (1962).avi`];
  return { settings:{theme:"caramel",lang:"en",volume:80,speed:1,repeat:"off",shuffle:false,resume:true},
    playlist, recent:[playlist[1], playlist[3], playlist[0]],
    positions:{ [playlist[1]]:{pos:754, dur:2640}, [playlist[3]]:{pos:125, dur:1800} },
    subtitles:{ [playlist[1]]:`${dir}/Trip to Busan - ep2.srt` },
    mpv_found:true, pending_files:[] };
}

// ------------------------------------------------------------- confirm
let modalResolve = null;
function confirmDialog(title, bodyHtml, okLabel, cancelLabel){
  return new Promise((resolve)=>{
    modalResolve = resolve;
    $("modalTitle").textContent = title;
    $("modalBody").innerHTML = bodyHtml;
    $("modalOk").textContent = okLabel || t().ok;
    $("modalCancel").textContent = cancelLabel || t().cancel;
    $("modalCancel").hidden = cancelLabel === null;
    $("modalBack").hidden = false;
    $("modalOk").focus();
  });
}
function closeModal(value){
  $("modalBack").hidden = true;
  if (modalResolve){ modalResolve(value); modalResolve = null; }
}
$("modalOk").addEventListener("click", ()=>closeModal(true));
$("modalCancel").addEventListener("click", ()=>closeModal(false));
$("modalBack").addEventListener("click", (e)=>{ if (e.target === $("modalBack")) closeModal(false); });

function previewNames(paths){
  const shown = paths.slice(0, 10).map((p)=>`<li>${esc(baseName(p))}</li>`).join("");
  return shown + (paths.length > 10 ? t().moreItems(paths.length - 10) : "");
}

// ------------------------------------------------------------- rendering
function visibleIndices(){
  const q = $("search").value.trim().toLowerCase();
  const words = q ? q.split(/\s+/) : [];
  const out = [];
  S.playlist.forEach((p, i)=>{
    const hay = p.toLowerCase();
    if (words.every((w)=>hay.includes(w))) out.push(i);
  });
  return out;
}
function resumeMeta(path){
  const saved = S.positions[path];
  if (!saved || !(saved.pos >= 10)) return "";
  return `▶ ${fmtTime(saved.pos)}${saved.dur ? " / " + fmtTime(saved.dur) : ""}`;
}
function renderList(){
  const idxs = visibleIndices();
  $("listCount").textContent = S.playlist.length ? `· ${t().count(S.playlist.length)}` : "";
  const ol = $("playList");
  ol.innerHTML = idxs.map((i)=>{
    const p = S.playlist[i];
    const meta = [resumeMeta(p), S.subtitles[p] ? "💬" : ""].filter(Boolean).join("  ");
    const cls = [i === selected ? "sel" : "", i === ST.index && ST.current_path === p ? "current" : ""].join(" ");
    const mark = i === ST.index && ST.playing ? (ST.paused ? "⏸" : "▶") : String(i + 1);
    return `<li data-i="${i}" class="${cls}" title="${esc(p)}">
      <span class="num">${mark}</span><span class="name">${esc(baseName(p))}</span>
      <span class="meta">${esc(meta)}</span></li>`;
  }).join("");
  const empty = $("emptyMsg");
  if (!S.playlist.length){ empty.hidden = false; empty.textContent = t().emptyList; }
  else if (!idxs.length){ empty.hidden = false; empty.textContent = t().emptySearch; }
  else empty.hidden = true;
  ol.querySelectorAll("li").forEach((li)=>{
    const i = Number(li.dataset.i);
    li.addEventListener("click", ()=>{ selected = i; renderList(); });
    li.addEventListener("dblclick", ()=>playIndex(i, false));
  });
}
function renderRecent(){
  const ul = $("recentList");
  if (!S.recent.length){
    ul.innerHTML = `<li class="muted" style="cursor:default">${esc(t().emptyRecent)}</li>`;
    return;
  }
  ul.innerHTML = S.recent.map((p)=>{
    const meta = resumeMeta(p);
    return `<li data-p="${esc(p)}" title="${esc(p)}">
      <span class="name">${esc(baseName(p))}</span><span class="meta">${esc(meta)}</span></li>`;
  }).join("");
  ul.querySelectorAll("li[data-p]").forEach((li)=>{
    li.addEventListener("click", ()=>playRecent(li.dataset.p));
  });
}
function renderNow(){
  $("nowTitle").textContent = ST.current_path ? baseName(ST.current_path) : t().nowNone;
  $("nowPath").textContent = ST.current_path || "";
  let sub = ST.subtitle ? t().subtitleIs(baseName(ST.subtitle)) : t().subtitleNone;
  if (resumedFor && ST.current_path === resumedFor.path && ST.playing){
    sub += `  ·  ${t().resumedNote(fmtTime(resumedFor.at))}`;
    $("nowSub").innerHTML = `${esc(sub)}<button id="restartBtn">${esc(t().fromBeginning)}</button>`;
    $("restartBtn").addEventListener("click", ()=>{
      if (ST.index != null) playIndex(ST.index, true);
    });
  } else {
    $("nowSub").textContent = ST.current_path ? sub : "";
  }
  const err = $("nowError");
  if (ST.error && ST.error !== "no-mpv"){ err.hidden = false; err.textContent = "⚠ " + ST.error; }
  else err.hidden = true;
  const badge = $("engineBadge");
  badge.textContent = S.mpv_found ? "mpv" : "mpv ✕";
  badge.classList.toggle("none", !S.mpv_found);
}
function renderTransport(){
  $("playBtn").textContent = ST.playing && !ST.paused ? "⏸" : "▶";
  $("playBtn").dataset.tip = t().playTip;
  $("prevBtn").dataset.tip = t().prevTip;
  $("nextBtn").dataset.tip = t().nextTip;
  $("stopBtn").dataset.tip = t().stopTip;
  const repeat = S.settings.repeat;
  $("repeatBtn").textContent = repeat === "one" ? "🔂" : "🔁";
  $("repeatBtn").classList.toggle("on", repeat !== "off");
  $("repeatBtn").dataset.tip = repeat === "one" ? t().repeatOne
    : repeat === "all" ? t().repeatAll : t().repeatOff;
  $("shuffleBtn").classList.toggle("on", !!S.settings.shuffle);
  $("shuffleBtn").dataset.tip = S.settings.shuffle ? t().shuffleOn : t().shuffleOff;
  $("menuRepeat").textContent = $("repeatBtn").dataset.tip;
  $("menuShuffle").textContent = $("shuffleBtn").dataset.tip;
  $("menuResume").textContent = S.settings.resume ? t().resumeOn : t().resumeOff;
  if (!draggingProgress){
    $("progress").value = ST.duration > 0
      ? Math.round(Math.min(1, ST.position / ST.duration) * 1000) : 0;
  }
  $("posTime").textContent = fmtTime(ST.position);
  $("durTime").textContent = fmtTime(ST.duration);
  $("volume").value = S.settings.volume;
  $("volNum").textContent = S.settings.volume;
  $("volume").dataset.tip = t().volumeTip;
  $("speedSel").value = String(nearestSpeed(S.settings.speed));
  $("speedSel").dataset.tip = t().speedTip;
  $("resumeChk").checked = !!S.settings.resume;
}
function nearestSpeed(v){
  return SPEEDS.reduce((a, b)=>Math.abs(b - v) < Math.abs(a - v) ? b : a, 1);
}
function renderAll(){ renderList(); renderRecent(); renderNow(); renderTransport(); }

function applyI18n(){
  document.documentElement.lang = S.settings.lang;
  document.querySelectorAll("[data-i18n]").forEach((el)=>{
    const v = t()[el.dataset.i18n];
    if (typeof v === "string") el.textContent = v;
  });
  $("search").placeholder = t().searchPh;
  $("leftHint").textContent = t().hint;
  const banner = $("noMpv");
  if (!S.mpv_found && !DEMO){ banner.hidden = false; banner.innerHTML = t().noMpv; }
  else banner.hidden = true;
  renderAll();
}
function applyThemeLang(){
  document.documentElement.dataset.theme = S.settings.theme;
  $("themeSel").value = S.settings.theme;
  $("langSel").value = S.settings.lang;
  applyI18n();
}
async function saveSettings(){
  if (DEMO) return;
  try{ await call("save_settings", {settings:S.settings}); }
  catch(e){ toastFail(String(e)); }
}
async function refreshState(){
  if (DEMO) return;
  const st = await call("get_state");
  S.settings = st.settings; S.playlist = st.playlist; S.recent = st.recent;
  S.positions = st.positions || {}; S.subtitles = st.subtitles || {};
  S.mpv_found = st.mpv_found;
  if (selected >= S.playlist.length) selected = S.playlist.length - 1;
}
function applyStatus(st){
  if (!st) return;
  const wasIndex = ST.index;
  ST = Object.assign(ST, st);
  if (ST.error && ST.error !== "no-mpv" && ST.error !== lastErrorShown){
    lastErrorShown = ST.error;
    window.OMAProgress.toast(ST.error, "fail", t().playFailed);
    status(ST.error);
  }
  if (!ST.error) lastErrorShown = "";
  if (ST.index != null && ST.index !== wasIndex) selected = ST.index;
  renderList(); renderNow(); renderTransport();
}
function noteResumed(path, resumedFrom){
  if (resumedFrom != null && resumedFrom >= 10){
    resumedFor = {path, at: resumedFrom};
    toastDone(t().resumed(fmtTime(resumedFrom)));
  } else {
    resumedFor = null;
  }
}

// ------------------------------------------------------------- actions
async function playIndex(i, fromBeginning){
  if (i < 0 || i >= S.playlist.length) return;
  selected = i;
  if (DEMO){
    ST = {...ST, playing:true, paused:false, index:i, current_path:S.playlist[i],
      subtitle:S.subtitles[S.playlist[i]] || null,
      position: fromBeginning ? 0 : (S.positions[S.playlist[i]]?.pos || 0),
      duration: S.positions[S.playlist[i]]?.dur || 2640, error:""};
    noteResumed(ST.current_path, fromBeginning ? null : ST.position);
    renderAll(); return;
  }
  try{
    const r = await call("play_index", {index:i, fromBeginning:!!fromBeginning});
    await refreshState();
    applyStatus(r.status);
    noteResumed(ST.current_path, r.resumed_from);
    renderAll();
  }catch(e){ toastFail(e === "no-mpv" ? t().noMpvShort : String(e)); }
}
async function playRecent(path){
  if (DEMO){
    let i = S.playlist.indexOf(path);
    if (i < 0){ S.playlist.push(path); i = S.playlist.length - 1; }
    playIndex(i, false); return;
  }
  try{
    const r = await call("play_recent", {path});
    await refreshState();
    applyStatus(r.status);
    noteResumed(ST.current_path, r.resumed_from);
    renderAll();
  }catch(e){ toastFail(String(e)); }
}
async function addFiles(paths, playFirst){
  if (!paths.length) return;
  const job = window.OMAProgress.start(t().openFiles, paths.map(baseName).join(", "));
  try{
    const r = await call("add_files", {paths, playFirst:!!playFirst});
    await refreshState();
    applyStatus(r.status);
    let msg = t().added(r.added, r.skipped);
    if (r.subtitle) msg += ` · 💬 ${baseName(r.subtitle)}`;
    if (r.play_error){ const m = r.play_error === "no-mpv" ? t().noMpvShort : r.play_error; job.fail(m); status(m); }
    else { job.done(msg); status(msg); }
    noteResumed(ST.current_path, r.resumed_from);
    renderAll();
  }catch(e){ job.fail(String(e)); status(String(e)); }
}
async function openFiles(){
  if (DEMO){ toastDone(t().demoPicker); return; }
  try{
    const paths = await call("pick_files_cmd", {kind:"video"});
    if (paths.length) await addFiles(paths, true);
  }catch(e){ toastFail(String(e)); }
}
async function openFolder(){
  if (DEMO){ toastDone(t().demoPicker); return; }
  let folder = "";
  try{ folder = await call("pick_folder_cmd"); }
  catch(e){ toastFail(String(e)); return; }
  if (!folder) return;
  scanJob = window.OMAProgress.start(t().scanTitle, folder);
  try{
    const r = await call("add_folder", {path:folder});
    await refreshState();
    const msg = t().folderAdded(folder, r.found, r.added, r.skipped);
    scanJob.done(msg); status(msg);
    renderAll();
  }catch(e){ scanJob.fail(String(e)); status(String(e)); }
  scanJob = null;
}
async function addSubtitle(){
  if (DEMO){ toastDone(t().demoPicker); return; }
  if (!ST.playing && (selected < 0 || selected >= S.playlist.length)){
    toastFail(t().selectFirst); return;
  }
  try{
    const paths = await call("pick_files_cmd", {kind:"subtitle"});
    if (!paths.length) return;
    const wasPlaying = ST.playing;
    const r = await call("add_subtitle", {path:paths[0], forIndex:selected >= 0 ? selected : null});
    await refreshState();
    applyStatus(r.status);
    toastDone(wasPlaying ? t().subtitleApplied(baseName(paths[0]))
                         : t().subtitleSaved(baseName(paths[0])));
    renderAll();
  }catch(e){ toastFail(String(e)); }
}
async function subtitleOff(){
  if (DEMO){ ST.subtitle = null; renderNow(); toastDone(t().subtitleOffDone); return; }
  try{
    const r = await call("subtitle_off");
    await refreshState(); applyStatus(r.status);
    toastDone(t().subtitleOffDone); renderAll();
  }catch(e){ toastFail(String(e)); }
}
async function removeSelected(){
  if (selected < 0 || selected >= S.playlist.length){ toastFail(t().selectFirst); return; }
  const path = S.playlist[selected];
  const ok = await confirmDialog(t().removeTitle, t().removeBody(previewNames([path])),
    t().remove, t().cancel);
  if (!ok) return;
  if (DEMO){
    S.playlist.splice(selected, 1);
    if (ST.index === selected) ST.index = null;
    selected = Math.min(selected, S.playlist.length - 1);
    renderAll(); toastDone(t().removed(1)); return;
  }
  try{
    const r = await call("remove_items", {indices:[selected]});
    await refreshState(); applyStatus(r.status);
    toastDone(t().removed(r.removed)); renderAll();
  }catch(e){ toastFail(String(e)); }
}
async function clearPlaylist(){
  if (!S.playlist.length) return;
  const ok = await confirmDialog(t().clearTitle,
    t().clearBody(S.playlist.length, previewNames(S.playlist)), t().clear, t().cancel);
  if (!ok) return;
  if (DEMO){
    const n = S.playlist.length; S.playlist = []; selected = -1;
    ST = {...ST, playing:false, index:null, current_path:null, position:0, duration:null};
    renderAll(); toastDone(t().cleared(n)); return;
  }
  try{
    const r = await call("clear_playlist");
    selected = -1; resumedFor = null;
    await refreshState(); applyStatus(r.status);
    toastDone(t().cleared(r.removed)); renderAll();
  }catch(e){ toastFail(String(e)); }
}
async function clearRecent(){
  if (!S.recent.length) return;
  const ok = await confirmDialog(t().clearRecentTitle,
    t().clearRecentBody(S.recent.length, previewNames(S.recent)), t().clear, t().cancel);
  if (!ok) return;
  if (DEMO){
    const n = S.recent.length; S.recent = [];
    renderAll(); toastDone(t().cleared(n)); return;
  }
  try{
    const r = await call("clear_recent");
    await refreshState();
    toastDone(t().cleared(r.removed)); renderAll();
  }catch(e){ toastFail(String(e)); }
}
async function transport(cmd, args){
  if (DEMO){
    if (cmd === "player_toggle"){
      if (!ST.playing && S.playlist.length){ playIndex(selected >= 0 ? selected : 0, false); return; }
      ST.paused = !ST.paused;
    } else if (cmd === "player_stop"){
      ST = {...ST, playing:false, paused:false, position:0};
    } else if (cmd === "player_next" && ST.index != null){
      const n = ST.index + 1;
      if (n < S.playlist.length) playIndex(n, false);
      else if (S.settings.repeat === "all") playIndex(0, false);
      return;
    } else if (cmd === "player_prev" && ST.index != null){
      if (ST.position > 5) ST.position = 0;
      else if (ST.index > 0) playIndex(ST.index - 1, false);
      return;
    } else if (cmd === "player_seek"){ ST.position = args.secs; }
    else if (cmd === "player_seek_relative"){ ST.position = Math.max(0, ST.position + args.secs); }
    else if (cmd === "player_fullscreen"){ toastDone("DEMO: fullscreen"); return; }
    renderAll(); return;
  }
  try{
    const r = await call(cmd, args);
    if (r && r.status) applyStatus(r.status);
    if (r && r.resumed_from != null) noteResumed(ST.current_path, r.resumed_from);
    if (cmd === "player_next" || cmd === "player_prev") await refreshState();
    renderAll();
  }catch(e){
    toastFail(e === "nothing to play" ? t().nothingToPlay
      : e === "nothing is playing" ? t().notPlaying
      : e === "no-mpv" ? t().noMpvShort : String(e));
  }
}
function cycleRepeat(){
  S.settings.repeat = S.settings.repeat === "off" ? "all"
    : S.settings.repeat === "all" ? "one" : "off";
  saveSettings(); renderTransport();
  status($("repeatBtn").dataset.tip);
}
function toggleShuffle(){
  S.settings.shuffle = !S.settings.shuffle;
  saveSettings(); renderTransport();
  status($("shuffleBtn").dataset.tip);
}
function toggleResume(){
  S.settings.resume = !S.settings.resume;
  saveSettings(); renderTransport();
  status($("menuResume").textContent);
}
async function setSpeed(v){
  S.settings.speed = v;
  if (DEMO){ renderTransport(); return; }
  try{ const r = await call("player_speed", {speed:v}); applyStatus(r.status); }
  catch(e){ toastFail(String(e)); }
  renderTransport();
}
let volumeTimer = null;
function setVolume(v){
  S.settings.volume = Math.max(0, Math.min(100, Math.round(v)));
  $("volNum").textContent = S.settings.volume;
  if (DEMO) return;
  clearTimeout(volumeTimer);
  volumeTimer = setTimeout(async ()=>{
    try{ await call("player_volume", {volume:S.settings.volume}); }catch(e){}
  }, 120);
}

const ACTIONS = {
  openFiles, openFolder, addSubtitle, subtitleOff,
  removeSelected, clearPlaylist, clearRecent,
  fullscreen: ()=>transport("player_fullscreen"),
  cycleRepeat, toggleShuffle, toggleResume,
  about: ()=>confirmDialog(t().about, t().aboutBody, t().close, null),
  mpvHelp: ()=>confirmDialog(t().mpvHelp, t().mpvHelpBody, t().close, null),
  quit: async ()=>{ if (!DEMO){ try{ await call("quit_app"); }catch(e){} } },
};

// ------------------------------------------------------------- wiring
document.querySelectorAll(".menu").forEach((menu)=>{
  const btn = menu.querySelector(".menuBtn");
  const pop = menu.querySelector(".menuPop");
  btn.addEventListener("click", (e)=>{
    e.stopPropagation();
    const wasOpen = !pop.hidden;
    document.querySelectorAll(".menuPop").forEach((p)=>{ p.hidden = true; });
    document.querySelectorAll(".menu").forEach((m)=>m.classList.remove("open"));
    if (!wasOpen){ pop.hidden = false; menu.classList.add("open"); }
  });
  pop.querySelectorAll("button[data-action]").forEach((item)=>{
    item.addEventListener("click", ()=>{
      pop.hidden = true; menu.classList.remove("open");
      const fn = ACTIONS[item.dataset.action];
      if (fn) fn();
    });
  });
});
document.addEventListener("click", ()=>{
  document.querySelectorAll(".menuPop").forEach((p)=>{ p.hidden = true; });
  document.querySelectorAll(".menu").forEach((m)=>m.classList.remove("open"));
});

$("openFilesBtn").addEventListener("click", openFiles);
$("openFolderBtn").addEventListener("click", openFolder);
$("subtitleBtn").addEventListener("click", addSubtitle);
$("fullscreenBtn").addEventListener("click", ()=>transport("player_fullscreen"));
$("removeBtn").addEventListener("click", removeSelected);
$("clearBtn").addEventListener("click", clearPlaylist);
$("clearRecentBtn").addEventListener("click", clearRecent);
$("search").addEventListener("input", renderList);
$("resumeChk").addEventListener("change", (e)=>{
  S.settings.resume = e.target.checked; saveSettings(); renderTransport();
});
$("playBtn").addEventListener("click", ()=>transport("player_toggle"));
$("stopBtn").addEventListener("click", ()=>transport("player_stop"));
$("nextBtn").addEventListener("click", ()=>transport("player_next"));
$("prevBtn").addEventListener("click", ()=>transport("player_prev"));
$("repeatBtn").addEventListener("click", cycleRepeat);
$("shuffleBtn").addEventListener("click", toggleShuffle);
$("progress").addEventListener("pointerdown", ()=>{ draggingProgress = true; });
$("progress").addEventListener("pointerup", ()=>{ draggingProgress = false; });
$("progress").addEventListener("change", (e)=>{
  draggingProgress = false;
  if (ST.duration > 0) transport("player_seek", {secs: Number(e.target.value) / 1000 * ST.duration});
});
$("volume").addEventListener("input", (e)=>setVolume(Number(e.target.value)));
$("speedSel").addEventListener("change", (e)=>setSpeed(Number(e.target.value)));
$("themeSel").addEventListener("change", (e)=>{
  S.settings.theme = e.target.value; applyThemeLang(); saveSettings();
});
$("langSel").addEventListener("change", (e)=>{
  S.settings.lang = e.target.value; applyThemeLang(); saveSettings();
});

document.addEventListener("keydown", (e)=>{
  if (!$("modalBack").hidden){
    if (e.key === "Escape") closeModal(false);
    if (e.key === "Enter") closeModal(true);
    return;
  }
  const tag = (e.target.tagName || "").toLowerCase();
  if (tag === "input" || tag === "select" || tag === "textarea") return;
  const seekStep = e.shiftKey ? 60 : 10;
  switch (e.key){
    case " ": e.preventDefault(); transport("player_toggle"); break;
    case "ArrowLeft": transport("player_seek_relative", {secs:-seekStep}); break;
    case "ArrowRight": transport("player_seek_relative", {secs:seekStep}); break;
    case "ArrowUp": e.preventDefault(); setVolume(S.settings.volume + 5); renderTransport(); break;
    case "ArrowDown": e.preventDefault(); setVolume(S.settings.volume - 5); renderTransport(); break;
    case "f": case "F": transport("player_fullscreen"); break;
    case "n": case "N": transport("player_next"); break;
    case "p": case "P": transport("player_prev"); break;
    case "[": setSpeed(SPEEDS[Math.max(0, SPEEDS.indexOf(nearestSpeed(S.settings.speed)) - 1)]); break;
    case "]": setSpeed(SPEEDS[Math.min(SPEEDS.length - 1, SPEEDS.indexOf(nearestSpeed(S.settings.speed)) + 1)]); break;
    case "m": case "M":
      if (mutedFrom == null){ mutedFrom = S.settings.volume; setVolume(0); }
      else { setVolume(mutedFrom); mutedFrom = null; }
      renderTransport(); break;
    case "Enter": if (selected >= 0) playIndex(selected, false); break;
    case "Delete": removeSelected(); break;
  }
});

// ------------------------------------------------------------- init
async function init(){
  $("themeSel").innerHTML = THEMES.map(([v, label])=>`<option value="${v}">${label}</option>`).join("");
  $("speedSel").innerHTML = SPEEDS.map((s)=>`<option value="${s}">${s}×</option>`).join("");
  try{
    if (DEMO){
      const st = demoState();
      S = {...S, ...st};
      $("demoBadge").hidden = false;
      selected = 1;
      ST = {...ST, playing:true, paused:false, index:1, current_path:S.playlist[1],
        subtitle:S.subtitles[S.playlist[1]], position:754, duration:2640};
      resumedFor = {path:S.playlist[1], at:754};
      applyThemeLang();
      status(t().demoNote);
      setInterval(()=>{
        if (ST.playing && !ST.paused){
          ST.position = Math.min(ST.duration || 0, ST.position + 0.5 * S.settings.speed);
          renderTransport();
        }
      }, 500);
      return;
    }
    const st = await call("get_state");
    S.settings = st.settings; S.playlist = st.playlist; S.recent = st.recent;
    S.positions = st.positions || {}; S.subtitles = st.subtitles || {};
    S.mpv_found = st.mpv_found;
    applyThemeLang();
    const listen = window.__TAURI__?.event?.listen;
    if (listen){
      listen("scan-progress", (e)=>{
        status(t().scanning(e.payload.folder, e.payload.found), true);
        if (scanJob) scanJob.update(e.payload.found, 0, e.payload.folder);
      });
      // Drag & drop: videos (+ a subtitle) dropped on the window.
      listen("tauri://drag-drop", (e)=>{
        const paths = e.payload?.paths || [];
        if (paths.length) addFiles(paths, true);
      });
    }
    // Open-With files from the command line: add + play the first.
    if (st.pending_files && st.pending_files.length){
      await addFiles(st.pending_files, true);
    }
    setInterval(async ()=>{
      try{ applyStatus(await call("player_status")); }catch(e){}
    }, 500);
  }catch(e){
    status(String(e));
  }
}
init();
