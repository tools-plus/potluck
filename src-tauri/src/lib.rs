mod audio;
mod cli;
mod cloud;
mod config;
mod export;
mod import;
mod indicator;
mod live;
mod llm;
mod machine;
mod search;
pub mod mcp;
mod pipeline;
mod parakeet;
mod tiny;
mod playback;
mod secrets;
mod speakers;
mod store;
mod stt;
#[cfg(target_os = "macos")]
mod systap;
#[cfg(test)]
mod tests;

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::json;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, WindowEvent, Wry,
};

use config::Config;
use store::Meta;

struct Active {
    id: String,
    recorder: audio::Recorder,
    started: Instant,
    live: Option<live::Live>,
    /// Set while paused: when it began, and the audio position to resume at.
    paused: Option<(Instant, f64)>,
    /// Set while the microphone is muted: only the others are recorded.
    muted: bool,
    /// Time spent paused so far, not counting a pause still in progress.
    paused_for: Duration,
    /// Shared with live transcription, which needs it for clock times.
    clock: std::sync::Arc<Mutex<stt::Clock>>,
    /// 1, or higher when this adds to a recording that was stopped earlier.
    part: usize,
    /// Where this part begins on the recording's timeline, in seconds.
    offset: f64,
    /// The status the earlier recording had, to put back if this is discarded.
    was: String,
}

impl Active {
    /// Time spent recording, which leaves out the pauses.
    fn recorded(&self) -> Duration {
        let pausing = self.paused.map(|(at, _)| at.elapsed()).unwrap_or_default();
        self.started.elapsed().saturating_sub(self.paused_for + pausing)
    }
}

/// What the tray, the Dock and the taskbar show.
#[derive(Clone, Copy, PartialEq)]
enum Rec {
    Off,
    On,
    Paused,
}

pub struct AppState {
    pub cfg: Mutex<Config>,
    pub cfg_path: PathBuf,
    pub models_dir: PathBuf,
    pub http: reqwest::Client,
    pub jobs: tokio::sync::Mutex<()>,
    active: Mutex<Option<Active>>,
    tray_toggle: Mutex<Option<MenuItem<Wry>>>,
    tray_pause: Mutex<Option<MenuItem<Wry>>>,
}

fn s<T>(r: Result<T>) -> Result<T, String> {
    r.map_err(|e| format!("{e:#}"))
}

fn root(app: &AppHandle) -> PathBuf {
    PathBuf::from(&app.state::<AppState>().cfg.lock().unwrap().output_dir)
}

/// Whether the menu bar is showing light-on-dark icons right now (it
/// follows the wallpaper as well as the system appearance).
#[cfg(target_os = "macos")]
fn menu_bar_is_dark(tray: &tauri::tray::TrayIcon) -> bool {
    use objc2::{msg_send, runtime::AnyObject};
    tray.with_inner_tray_icon(|inner| {
        let Some(item) = inner.ns_status_item() else { return true };
        unsafe {
            let button: *mut AnyObject = msg_send![&*item, button];
            if button.is_null() {
                return true;
            }
            let appearance: *mut AnyObject = msg_send![button, effectiveAppearance];
            if appearance.is_null() {
                return true;
            }
            let name: *mut objc2_foundation::NSString = msg_send![appearance, name];
            name.is_null() || (*name).to_string().contains("Dark")
        }
    })
    .unwrap_or(true)
}

fn set_tray(app: &AppHandle, rec: Rec) {
    let state = app.state::<AppState>();
    let (recording, paused) = (rec != Rec::Off, rec == Rec::Paused);
    if let Some(item) = state.tray_toggle.lock().unwrap().as_ref() {
        let _ = item.set_text(if recording { "Stop Recording" } else { "Start Recording" });
    }
    if let Some(item) = state.tray_pause.lock().unwrap().as_ref() {
        let _ = item.set_text(if paused { "Resume Recording" } else { "Pause Recording" });
        let _ = item.set_enabled(recording);
    }
    set_indicators(app, rec);
    let _ = app.emit("recording-changed", recording);
}

/// The menu bar or tray icon, and the Dock or taskbar mark.
fn set_indicators(app: &AppHandle, rec: Rec) {
    let (recording, paused) = (rec != Rec::Off, rec == Rec::Paused);
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(match rec {
            Rec::Off => "Potluck",
            Rec::On => "Potluck: recording",
            Rec::Paused => "Potluck: paused, nothing is being recorded",
        }));
        // The icon gains a red dot. macOS normally tints the one-colour menu
        // bar shape itself; an icon with a red dot is drawn as given, so the
        // shape is coloured here to suit the menu bar.
        #[cfg(target_os = "macos")]
        if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png")) {
            if recording {
                let shade = if menu_bar_is_dark(&tray) { [255, 255, 255] } else { [0, 0, 0] };
                let _ = tray.set_icon(Some(indicator::shape_with_dot(&icon, shade, paused)));
            } else {
                let _ = tray.set_icon_templated(Some(icon));
            }
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(icon) = app.default_window_icon() {
            let shown = if recording { indicator::with_dot(icon, paused) } else { icon.clone() };
            let _ = tray.set_icon(Some(shown));
        }
    }
    // Also where a minimised window lives: the Dock or the taskbar.
    if let Some(_window) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        let _ = _window.set_badge_label(recording.then(|| if paused { "PAUSED" } else { "REC" }.to_string()));
        #[cfg(target_os = "windows")]
        let _ = _window.set_overlay_icon(recording.then(|| indicator::dot(32, 1.0, paused)));
    }
}

/// Stops capturing without ending the recording, or carries on again.
/// While paused nothing is recorded: the microphone and system audio
/// streams are stopped, and nothing from that time reaches the files.
fn pause_inner(app: &AppHandle, pause: bool) -> Result<()> {
    let state = app.state::<AppState>();
    let mut guard = state.active.lock().unwrap();
    let active = guard.as_mut().ok_or_else(|| anyhow!("Not recording."))?;
    match (pause, active.paused) {
        (true, None) => {
            let at = active.recorder.pause()?;
            active.paused = Some((Instant::now(), at));
        }
        (false, Some((since, at))) => {
            active.recorder.resume()?;
            active.paused = None;
            active.paused_for += since.elapsed();
            // The audio already holds a short silence for the pause.
            let secs = (since.elapsed().as_secs_f64() - audio::PAUSE_GAP_SECS).max(0.0);
            let root = PathBuf::from(&state.cfg.lock().unwrap().output_dir);
            let mut meta = store::load(&root, &active.id)?;
            meta.pauses.push(store::Pause { at: active.offset + at, secs });
            store::save(&root, &meta)?;
            *active.clock.lock().unwrap() = stt::Clock::of(&meta);
        }
        _ => return Ok(()),
    }
    drop(guard);
    set_paused(app, pause);
    Ok(())
}

fn set_paused(app: &AppHandle, paused: bool) {
    // Not `set_tray`'s "recording-changed": the window would treat that as
    // a new recording and jump to it.
    let state = app.state::<AppState>();
    if let Some(item) = state.tray_pause.lock().unwrap().as_ref() {
        let _ = item.set_text(if paused { "Resume Recording" } else { "Pause Recording" });
    }
    set_indicators(app, if paused { Rec::Paused } else { Rec::On });
    let _ = app.emit("recording-paused", paused);
}

fn toggle_pause(app: &AppHandle) {
    let paused = match app.state::<AppState>().active.lock().unwrap().as_ref() {
        Some(a) => a.paused.is_some(),
        None => return,
    };
    if let Err(e) = pause_inner(app, !paused) {
        show_window(app);
        let _ = app.emit("app-error", format!("{e:#}"));
    }
}

/// Starts a new recording, or with `continuing` adds a part to one that
/// was stopped earlier. A new part records into audio files of its own and
/// its words are added after the transcript that is already there.
fn start_inner(app: &AppHandle, continuing: Option<&str>) -> Result<Meta> {
    let state = app.state::<AppState>();
    let mut active = state.active.lock().unwrap();
    if active.is_some() {
        return Err(anyhow!("Already recording."));
    }
    let cfg = state.cfg.lock().unwrap().clone();
    let root = PathBuf::from(&cfg.output_dir);
    let now = chrono::Local::now();
    let started_at = now.format("%Y-%m-%dT%H:%M:%S").to_string();
    let earlier = match continuing {
        Some(id) => {
            let meta = store::load(&root, id)?;
            if matches!(meta.status.as_str(), "recording" | "transcribing" | "summarizing") {
                return Err(anyhow!("This recording is still being processed. Try again when it has finished."));
            }
            let offset = store::audio_end(&store::dir(&root, id)?, &meta);
            if offset <= 0.0 {
                return Err(anyhow!("This recording has no audio, so there is nothing to continue."));
            }
            // Each part needs a place of its own on the timeline, even after
            // one whose audio was lost when the app closed unexpectedly.
            let offset = offset.max(meta.sessions.last().map(|p| p.offset + 1.0).unwrap_or(0.0));
            Some((meta, offset))
        }
        None => None,
    };
    let id = earlier.as_ref().map(|(m, _)| m.id.clone()).unwrap_or_else(|| now.format("%Y-%m-%d_%H-%M-%S").to_string());
    let part = earlier.as_ref().map(|(m, _)| m.parts() + 1).unwrap_or(1);
    let offset = earlier.as_ref().map(|(_, o)| *o).unwrap_or(0.0);
    let dir = store::dir(&root, &id)?;
    std::fs::create_dir_all(&dir)?;
    let taps = cfg.live_transcribe.then(|| (live::new_tap(), live::new_tap()));
    let level_app = app.clone();
    let recorder = audio::Recorder::start(
        &dir,
        audio::Options {
            mic: cfg.capture_mic,
            system: cfg.capture_system,
            mic_tap: taps.as_ref().map(|t| t.0.clone()),
            system_tap: taps.as_ref().map(|t| t.1.clone()),
            part,
        },
        move |mic, sys| {
            let _ = level_app.emit("levels", json!({ "mic": mic, "system": sys }));
        },
    )
    .inspect_err(|_| {
        // Only a recording that was new: an earlier one keeps its folder.
        if part == 1 {
            let _ = std::fs::remove_dir_all(&dir);
        }
    })?;
    let was = earlier.as_ref().map(|(m, _)| m.status.clone()).unwrap_or_default();
    let meta = match earlier {
        Some((mut meta, _)) => {
            meta.sessions.push(store::Session { started_at, offset, duration_secs: 0.0, transcribed: false });
            meta.status = "recording".into();
            meta.error = None;
            meta.warnings.extend(recorder.warnings.iter().cloned());
            meta
        }
        None => Meta {
            id: id.clone(),
            title: pipeline::default_title(&started_at),
            started_at,
            duration_secs: 0.0,
            status: "recording".into(),
            error: None,
            warnings: recorder.warnings.clone(),
            tracks: recorder.tracks.clone(),
            language: None,
            note: false,
            imported: false,
            tags: Vec::new(),
            pauses: Vec::new(),
            sessions: Vec::new(),
            cloud_try: None,
            needs_funds: None,
            cloud_used: false,
        },
    };
    store::save(&root, &meta)?;
    let clock = std::sync::Arc::new(Mutex::new(stt::Clock::of(&meta)));
    let live = taps.map(|(mic, system)| {
        let earlier: Vec<stt::Segment> = if part > 1 {
            std::fs::read_to_string(dir.join("transcript.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
        } else {
            Vec::new()
        };
        live::start(live::Job {
            app: app.clone(),
            // A part added to a recording keeps the language chosen for it.
            cfg: Config { language: meta.language.clone().unwrap_or_else(|| cfg.language.clone()), ..cfg.clone() },
            dir: dir.clone(),
            id: id.clone(),
            clock: clock.clone(),
            earlier_prints: if part > 1 { speakers::load_prints(&dir) } else { Default::default() },
            earlier,
            offset,
            models_dir: state.models_dir.clone(),
            voices_path: state.cfg_path.with_file_name("voices.json"),
            http: state.http.clone(),
            mic,
            system,
        })
    });
    *active = Some(Active { id, recorder, started: Instant::now(), live, paused: None, muted: false, paused_for: Duration::ZERO, clock, part, offset, was });
    drop(active);
    set_tray(app, Rec::On);
    Ok(meta)
}

fn stop_inner(app: &AppHandle, process: bool) -> Result<Meta> {
    let state = app.state::<AppState>();
    let active = state.active.lock().unwrap().take().ok_or_else(|| anyhow!("Not recording."))?;
    let duration = active.recorded().as_secs_f64();
    let Active { id, recorder, live, part, .. } = active;
    let stop_result = recorder.stop();
    let cfg = state.cfg.lock().unwrap().clone();
    let root = PathBuf::from(&cfg.output_dir);
    let mut meta = store::load(&root, &id)?;
    match meta.sessions.last_mut() {
        Some(last) if part > 1 => {
            last.duration_secs = duration;
            meta.duration_secs += duration;
        }
        _ => meta.duration_secs = duration,
    }
    meta.status = "recorded".into();
    if let Err(e) = &stop_result {
        meta.warnings.push(format!("Saving the recording reported a problem: {e:#}"));
    }
    // With live transcription most of the transcript already exists; the
    // worker only has the last few seconds left to do.
    let finishing = live.is_some() && process;
    if finishing {
        meta.status = "transcribing".into();
    }
    store::save(&root, &meta)?;
    set_tray(app, Rec::Off);
    let _ = app.emit("meeting-updated", &id);
    if let Some(live) = &live {
        live.finish();
    }
    match live {
        Some(live) if process => {
            let app = app.clone();
            let (auto, notes) = (cfg.auto_process, cfg.write_notes);
            tauri::async_runtime::spawn(async move {
                let complete = live.handle.await.unwrap_or(false);
                if complete {
                    pipeline::mark_transcribed(&root, &id, part);
                }
                if auto {
                    // Falls back to transcribing this part from its audio
                    // if live did not finish.
                    pipeline::run(app, id, if complete { pipeline::Redo::No } else { pipeline::Redo::From(part) }, notes).await;
                } else {
                    pipeline::set_status(&app, &root, &id, "recorded", None);
                }
            });
        }
        Some(_) => {}
        None => {
            if process && cfg.auto_process {
                tauri::async_runtime::spawn(pipeline::run(app.clone(), id, pipeline::Redo::From(part), cfg.write_notes));
            }
        }
    }
    Ok(meta)
}

/// Takes back a part that was being added to an earlier recording: its
/// audio, its words and its pauses go, and the recording is as it was.
fn undo_part(root: &std::path::Path, id: &str, part: usize, offset: f64, was: &str) -> Result<()> {
    let dir = store::dir(root, id)?;
    let mut meta = store::load(root, id)?;
    if meta.parts() == part {
        if let Some(gone) = meta.sessions.pop() {
            meta.duration_secs = (meta.duration_secs - gone.duration_secs).max(0.0);
        }
        meta.pauses.retain(|p| p.at < offset);
    }
    meta.status = if was.is_empty() { "done".into() } else { was.into() };
    store::save(root, &meta)?;
    for track in ["mic", "system"] {
        let _ = std::fs::remove_file(dir.join(store::track_file(track, part)));
    }
    let path = dir.join("transcript.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        let all: Vec<stt::Segment> = serde_json::from_str(&text)?;
        let kept: Vec<stt::Segment> = all.iter().filter(|s| s.start < offset).cloned().collect();
        if kept.is_empty() {
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(dir.join("transcript.md"));
        } else if kept.len() != all.len() {
            std::fs::write(&path, serde_json::to_string_pretty(&kept)?)?;
            std::fs::write(dir.join("transcript.md"), stt::to_markdown(&kept, stt::Clock::of(&meta)))?;
        }
    }
    Ok(())
}

/// Starts a recording, or stops the one in progress and writes its notes.
/// Used by the tray menu and the system-wide shortcut.
fn toggle_recording(app: &AppHandle) {
    let recording = app.state::<AppState>().active.lock().unwrap().is_some();
    let result = if recording { stop_inner(app, true).map(|_| ()) } else { start_inner(app, None).map(|_| ()) };
    if let Err(e) = result {
        show_window(app);
        let _ = app.emit("app-error", format!("{e:#}"));
    }
}

/// Makes `keys` the system-wide shortcut; empty removes it.
fn apply_shortcut(app: &AppHandle, keys: &str) -> Result<()> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    let keys = keys.trim();
    if keys.is_empty() {
        return Ok(());
    }
    let shortcut: Shortcut = keys.parse().map_err(|_| anyhow!("\"{keys}\" is not a shortcut this system understands."))?;
    shortcuts.register(shortcut).map_err(|e| anyhow!("The shortcut {keys} could not be set. Another app may already use it. ({e})"))
}

#[tauri::command]
async fn start_recording(app: AppHandle) -> Result<Meta, String> {
    s(start_inner(&app, None))
}

/// Adds a new part to a recording that was stopped earlier.
#[tauri::command]
async fn continue_recording(app: AppHandle, id: String) -> Result<Meta, String> {
    s(start_inner(&app, Some(&id)))
}

#[tauri::command]
async fn stop_recording(app: AppHandle) -> Result<Meta, String> {
    s(stop_inner(&app, true))
}

/// Stops recording and throws the recording away. When it was adding to an
/// earlier recording, only the new part goes; the answer is then that
/// recording's id.
#[tauri::command]
async fn discard_recording(app: AppHandle) -> Result<Option<String>, String> {
    let adding = app.state::<AppState>().active.lock().unwrap().as_ref().filter(|a| a.part > 1).map(|a| (a.part, a.offset, a.was.clone()));
    let meta = s(stop_inner(&app, false))?;
    if let Some((part, offset, was)) = adding {
        // As below: once now, and again after the live transcriber has
        // written its last lines.
        let mut result = Ok(());
        for wait in [0, 1500, 3000] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            result = undo_part(&root(&app), &meta.id, part, offset, &was);
            let _ = app.emit("meeting-updated", &meta.id);
        }
        return s(result).map(|_| Some(meta.id));
    }
    let dir = s(store::dir(&root(&app), &meta.id))?;
    // The live transcriber may still be writing its last lines: remove the
    // folder, then once more after it has had time to finish.
    for wait in [0, 1500, 3000] {
        tokio::time::sleep(Duration::from_millis(wait)).await;
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        let _ = app.emit("meeting-updated", &meta.id);
    }
    if dir.exists() {
        return Err("The recording was stopped but its files could not be removed.".into());
    }
    Ok(None)
}

#[tauri::command]
async fn pause_recording(app: AppHandle) -> Result<(), String> {
    s(pause_inner(&app, true))
}

#[tauri::command]
async fn resume_recording(app: AppHandle) -> Result<(), String> {
    s(pause_inner(&app, false))
}

/// Keeps the user's own voice out of the recording, or lets it back in.
/// This is about what Potluck records: it cannot mute them in the call.
#[tauri::command]
async fn mute_recording(app: AppHandle, muted: bool) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let mut active = state.active.lock().unwrap();
        let active = active.as_mut().ok_or("Nothing is being recorded.")?;
        s(active.recorder.mute(muted))?;
        active.muted = muted;
    }
    let _ = app.emit("recording-muted", muted);
    Ok(())
}

#[derive(Serialize)]
struct RecState {
    id: String,
    /// Seconds spent recording, leaving out the pauses.
    elapsed: f64,
    paused: bool,
    muted: bool,
    /// Whether the microphone is being recorded at all.
    mic: bool,
    /// 1, or higher when adding to a recording that was stopped earlier.
    part: usize,
}

#[tauri::command]
async fn recording_state(app: AppHandle) -> Option<RecState> {
    let state = app.state::<AppState>();
    let active = state.active.lock().unwrap();
    active.as_ref().map(|a| RecState { id: a.id.clone(), elapsed: a.recorded().as_secs_f64(), paused: a.paused.is_some(), muted: a.muted, mic: a.recorder.tracks.iter().any(|t| t.starts_with("mic")), part: a.part })
}

#[tauri::command]
async fn get_config(app: AppHandle) -> Config {
    app.state::<AppState>().cfg.lock().unwrap().clone()
}

#[tauri::command]
async fn save_config(app: AppHandle, mut config: Config) -> Result<(), String> {
    let state = app.state::<AppState>();
    // The Settings form does not hold the Potluck Cloud sign-in, so saving
    // the form leaves it as it is.
    config.cloud = state.cfg.lock().unwrap().cloud.clone();
    if config.output_dir.trim().is_empty() {
        return Err("Choose a folder for recordings.".into());
    }
    s(std::fs::create_dir_all(&config.output_dir).map_err(|e| anyhow!("cannot use that folder: {e}")))?;
    let keys_changed = {
        let old = state.cfg.lock().unwrap();
        old.stt.api_key != config.stt.api_key || old.llm.api_key != config.llm.api_key
    };
    if keys_changed {
        s(secrets::store(&config))?;
    }
    let old_shortcut = state.cfg.lock().unwrap().shortcut.clone();
    if old_shortcut != config.shortcut {
        if let Err(e) = apply_shortcut(&app, &config.shortcut) {
            let _ = apply_shortcut(&app, &old_shortcut);
            return Err(format!("{e:#}"));
        }
    }
    s(config.save(&state.cfg_path))?;
    *state.cfg.lock().unwrap() = config;
    Ok(())
}

/// What the window may know about Potluck Cloud. The token stays here.
#[derive(serde::Serialize, Clone)]
struct CloudState {
    /// False when no server address is set: the window then shows nothing
    /// about Potluck Cloud at all.
    available: bool,
    signed_in: bool,
    /// Who is signed in, or who was before the sign-in ended.
    email: String,
    /// Set when the server has just said this computer's sign-in has ended.
    ended: bool,
    /// Set when the sign-in that has just happened made the account.
    new_account: bool,
}

fn cloud_state_of(cfg: &Config, ended: bool) -> CloudState {
    let available = !cfg.cloud.server.trim().is_empty();
    CloudState { available, signed_in: available && !cfg.cloud.token.is_empty(), email: cfg.cloud.email.clone(), ended, new_account: false }
}

/// Changes the Potluck Cloud sign-in, in the credential store and the
/// settings file, and tells the window.
fn set_cloud(app: &AppHandle, email: Option<String>, token: String, ended: bool) -> Result<CloudState> {
    let state = app.state::<AppState>();
    let mut cfg = state.cfg.lock().unwrap().clone();
    if let Some(email) = email {
        cfg.cloud.email = email;
    }
    cfg.cloud.token = token;
    secrets::store(&cfg)?;
    cfg.save(&state.cfg_path)?;
    let now = cloud_state_of(&cfg, ended);
    *state.cfg.lock().unwrap() = cfg;
    let _ = app.emit("cloud-changed", now.clone());
    Ok(now)
}

/// Called when Potluck Cloud answers that this computer's sign-in has ended.
/// The token is forgotten and the window asks for a new code; recordings,
/// including one in progress, are not touched.
pub(crate) fn cloud_sign_in_ended(app: &AppHandle) {
    if let Err(e) = set_cloud(app, None, String::new(), true) {
        eprintln!("Potluck Cloud sign-in: {e:#}");
    }
}

fn cloud_server(app: &AppHandle) -> (String, String) {
    let state = app.state::<AppState>();
    let cfg = state.cfg.lock().unwrap();
    (cfg.cloud.server.clone(), cfg.cloud.token.clone())
}

#[tauri::command]
async fn cloud_state(app: AppHandle) -> CloudState {
    let state = app.state::<AppState>();
    let cfg = state.cfg.lock().unwrap();
    cloud_state_of(&cfg, false)
}

#[tauri::command]
async fn cloud_send_code(app: AppHandle, email: String) -> Result<cloud::CodeSent, String> {
    let (server, _) = cloud_server(&app);
    let http = app.state::<AppState>().http.clone();
    s(cloud::send_code(&http, &server, email.trim()).await)
}

#[tauri::command]
async fn cloud_verify(app: AppHandle, email: String, code: String) -> Result<CloudState, String> {
    let (server, _) = cloud_server(&app);
    let http = app.state::<AppState>().http.clone();
    let device = cloud::device_name();
    let signed = s(cloud::verify(&http, &server, email.trim(), code.trim(), &device).await)?;
    let mut now = s(set_cloud(&app, Some(signed.email), signed.token, false))?;
    now.new_account = signed.new_account;
    Ok(now)
}

/// Asks the server whether this computer is still signed in. Only a clear
/// answer that it is not ends the sign-in; being offline changes nothing.
#[tauri::command]
async fn cloud_check(app: AppHandle) -> Result<CloudState, String> {
    let (server, token) = cloud_server(&app);
    if server.trim().is_empty() || token.is_empty() {
        return Ok(cloud_state(app).await);
    }
    let http = app.state::<AppState>().http.clone();
    match cloud::me(&http, &server, &token).await {
        Err(e) if cloud::signed_out(&e) => s(set_cloud(&app, None, String::new(), true)),
        _ => Ok(cloud_state(app).await),
    }
}

/// Ends this computer's sign-in. The token is forgotten here whatever the
/// server answers, so signing out works offline too.
#[tauri::command]
async fn cloud_sign_out(app: AppHandle) -> Result<CloudState, String> {
    let (server, token) = cloud_server(&app);
    if !token.is_empty() {
        let http = app.state::<AppState>().http.clone();
        let _ = cloud::sign_out(&http, &server, &token).await;
    }
    s(set_cloud(&app, None, String::new(), false))
}

/// Deletes the Potluck Cloud account for good, then forgets the sign-in here.
/// Nothing on this computer is removed: recordings, transcripts and notes stay.
#[tauri::command]
async fn cloud_delete_account(app: AppHandle, email: String) -> Result<CloudState, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::delete_account(&http, &server, &token, email.trim()).await)?;
    s(set_cloud(&app, None, String::new(), false))
}

/// The answer to something the window asked of Potluck Cloud. A sign-in the
/// server has ended is forgotten here, as it is for paid work.
fn cloud_answer<T>(app: &AppHandle, answer: Result<T>) -> Result<T, String> {
    if answer.as_ref().err().is_some_and(cloud::signed_out) {
        cloud_sign_in_ended(app);
    }
    s(answer)
}

/// The server and this computer's sign-in, for a request that needs both.
fn cloud_signed_in(app: &AppHandle) -> Result<(String, String, reqwest::Client), String> {
    let (server, token) = cloud_server(app);
    if token.is_empty() {
        return Err("This computer is not signed in to Potluck Cloud.".into());
    }
    Ok((server, token, app.state::<AppState>().http.clone()))
}

/// Hands a web address or a file to the system, which opens it in the browser.
fn open_in_browser(target: &str) {
    let program = if cfg!(target_os = "windows") { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(program).arg(target).spawn();
}

/// The wallet, the free allowance, the prices, and how money can be added.
#[tauri::command]
async fn cloud_wallet(app: AppHandle) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    let account = cloud_answer(&app, cloud::account(&http, &server, &token).await)?;
    // Adding money being out of order must not hide the balance.
    let topups = cloud::topup_options(&http, &server, &token).await.unwrap_or_else(|_| serde_json::json!({ "enabled": false }));
    // Nor must the list of UPI payments still to be confirmed.
    let upi = if topups["upi"].as_bool().unwrap_or(false) { cloud::upi_requests(&http, &server, &token).await.ok() } else { None };
    Ok(serde_json::json!({ "account": account, "topups": topups, "upi": upi.map(|u| u["requests"].clone()).unwrap_or_else(|| serde_json::json!([])) }))
}

#[tauri::command]
async fn cloud_activity(app: AppHandle, before: Option<String>) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::activity(&http, &server, &token, before.as_deref()).await)
}

/// What Potluck Cloud charged for one recording.
#[tauri::command]
async fn cloud_recording_usage(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::recording_usage(&http, &server, &token, &id).await)
}

/// Starts a payment and opens its page in the browser. The card details
/// are entered there; the app never sees them.
#[tauri::command]
async fn cloud_topup_start(app: AppHandle, rupees: u64) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    let payment = cloud_answer(&app, cloud::start_topup(&http, &server, &token, rupees).await)?;
    let url = payment["url"].as_str().unwrap_or_default();
    if !cloud::openable(url) {
        return Err("Potluck Cloud gave a payment page that cannot be opened. Nothing was charged; try again.".into());
    }
    open_in_browser(url);
    Ok(payment)
}

/// Starts a payment by UPI. The window shows the QR code it answers with.
#[tauri::command]
async fn cloud_upi_start(app: AppHandle, rupees: u64) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::start_upi(&http, &server, &token, rupees).await)
}

/// The person has paid by UPI and gives the number their UPI app shows.
#[tauri::command]
async fn cloud_upi_paid(app: AppHandle, id: String, utr: String) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::upi_paid(&http, &server, &token, &id, utr.trim()).await)
}

/// Asks the people who run Potluck Cloud for another way to pay.
#[tauri::command]
async fn cloud_ask_to_pay(app: AppHandle, message: String) -> Result<(), String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::ask_to_pay(&http, &server, &token, message.trim()).await)
}

/// The person's own GSTIN and state, printed on their tax invoices.
#[tauri::command]
async fn cloud_billing_set(app: AppHandle, gstin: String, state: String) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::set_billing(&http, &server, &token, gstin.trim(), state.trim()).await)
}

#[tauri::command]
async fn cloud_topup_status(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    cloud_answer(&app, cloud::topup(&http, &server, &token, &id).await)
}

/// Opens a web page Potluck Cloud named: a payment page again, or its terms.
#[tauri::command]
fn cloud_open(url: String) -> Result<(), String> {
    if !cloud::openable(&url) {
        return Err("That address cannot be opened.".into());
    }
    open_in_browser(&url);
    Ok(())
}

/// Fetches a paid top-up's receipt with the sign-in, which a browser does
/// not have, and opens the page from a file of its own.
#[tauri::command]
async fn cloud_receipt(app: AppHandle, id: String) -> Result<(), String> {
    let (server, token, http) = cloud_signed_in(&app)?;
    let page = cloud_answer(&app, cloud::receipt(&http, &server, &token, &id).await)?;
    let path = std::env::temp_dir().join(format!("potluck-receipt-{id}.html"));
    s(std::fs::write(&path, page).map_err(Into::into))?;
    open_in_browser(&path.to_string_lossy());
    Ok(())
}

/// After money has been added: carries on with every recording whose
/// work was refused for an empty wallet, from the step that was refused.
/// Returns how many were taken up.
#[tauri::command]
async fn cloud_carry_on(app: AppHandle) -> usize {
    let waiting: Vec<Meta> = store::list(&root(&app)).into_iter().filter(|m| m.status == "error" && m.needs_funds.is_some()).collect();
    for meta in &waiting {
        reprocess(&app, meta, meta.needs_funds.as_deref() != Some("notes"));
    }
    waiting.len()
}

/// Transcribes a recording again, or only writes its notes again.
fn reprocess(app: &AppHandle, meta: &Meta, retranscribe: bool) {
    // Asking for notes by hand always writes them; transcribing again
    // follows the setting.
    let notes = !retranscribe || app.state::<AppState>().cfg.lock().unwrap().write_notes;
    // A part added later that has no words yet is transcribed alone, and
    // the transcript before it is kept. Otherwise everything is redone.
    let waiting = meta.sessions.iter().position(|p| !p.transcribed).filter(|_| root(app).join(&meta.id).join("transcript.json").exists());
    let redo = match (retranscribe, waiting) {
        (false, _) => pipeline::Redo::No,
        (true, Some(i)) => pipeline::Redo::From(i + 2),
        (true, None) => pipeline::Redo::From(1),
    };
    tauri::async_runtime::spawn(pipeline::run(app.clone(), meta.id.clone(), redo, notes));
}

#[tauri::command]
async fn list_meetings(app: AppHandle) -> Vec<Meta> {
    store::list(&root(&app))
}

#[derive(Serialize)]
struct Found {
    /// The pieces of text that were looked for, to mark them where they show.
    terms: Vec<String>,
    hits: Vec<search::Hit>,
}

/// Every recording and note that holds the words typed in the search box.
#[tauri::command]
async fn search(app: AppHandle, query: String) -> Result<Found, String> {
    let root = root(&app);
    let (terms, hits) = tauri::async_runtime::spawn_blocking(move || search::find(&root, &query, 60, 3)).await.map_err(|e| e.to_string())?;
    Ok(Found { terms, hits })
}

#[derive(Serialize)]
struct Detail {
    meta: Meta,
    notes: String,
    transcript: String,
    folder: String,
    /// Seconds of audio there are to listen to; 0.0 when there is none.
    audio_secs: f64,
    /// Where in the audio each paragraph of the transcript begins.
    marks: Vec<f64>,
}

#[tauri::command]
async fn get_meeting(app: AppHandle, id: String) -> Result<Detail, String> {
    let root = root(&app);
    let meta = s(store::load(&root, &id))?;
    let dir = root.join(&id);
    let segments: Vec<stt::Segment> = std::fs::read_to_string(dir.join("transcript.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    Ok(Detail {
        audio_secs: playback::Mix::open(&dir, &meta).secs(),
        marks: stt::paragraphs(&segments, &stt::Clock::of(&meta)).iter().map(|(first, _)| first.start).collect(),
        notes: store::read_text(&root, &id, "notes.md"),
        transcript: store::read_text(&root, &id, "transcript.md"),
        folder: root.join(&id).to_string_lossy().into_owned(),
        meta,
    })
}

/// Saves notes the user edited by hand, or an item they ticked.
#[tauri::command]
async fn save_notes(app: AppHandle, id: String, notes: String) -> Result<(), String> {
    let root = root(&app);
    let meta = s(store::load(&root, &id))?;
    if meta.status == "summarizing" {
        return Err("The notes are being written just now. Try again when that has finished.".into());
    }
    let path = s(store::dir(&root, &id))?.join("notes.md");
    // Written beside the file and moved into place, so a save that is cut
    // short cannot leave half the notes.
    let draft = path.with_extension("md.saving");
    s(std::fs::write(&draft, notes).and_then(|_| std::fs::rename(&draft, &path)).map_err(Into::into))
}

#[tauri::command]
async fn process_meeting(app: AppHandle, id: String, retranscribe: bool, language: Option<String>) -> Result<(), String> {
    let mut meta = s(store::load(&root(&app), &id))?;
    if matches!(meta.status.as_str(), "recording" | "transcribing" | "summarizing") {
        return Err("This recording is still running or being processed.".into());
    }
    // A language given here is kept for this recording; an empty one goes
    // back to the setting.
    if let Some(language) = language {
        let language = language.trim().to_lowercase();
        if !stt::Language::understood(&language) {
            return Err(format!("\"{language}\" is not a language code. Use one such as hi, or several such as hi, en."));
        }
        meta.language = (!language.is_empty()).then_some(language);
        s(store::save(&root(&app), &meta))?;
    }
    reprocess(&app, &meta, retranscribe);
    Ok(())
}

/// Saves a meeting's notes or transcript as a Word document where the user
/// chooses. Returns the saved path, or nothing when they cancel.
#[tauri::command]
async fn export_meeting(app: AppHandle, id: String, what: String, foot: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let root = root(&app);
    let meta = s(store::load(&root, &id))?;
    let (file, label) = if what == "transcript" { ("transcript.md", "Transcript") } else { ("notes.md", "Notes") };
    let text = store::read_text(&root, &id, file);
    if text.trim().is_empty() {
        return Err(format!("There is no {} to export yet.", label.to_lowercase()));
    }
    let bytes = s(export::docx(label, &meta.title, &foot, &text))?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Save as Word document")
        .set_file_name(format!("{} - {label}.docx", export::file_name(&meta.title)))
        .add_filter("Word document", &["docx"])
        .save_file(move |file| {
            let _ = tx.send(file);
        });
    let Some(mut path) = rx.await.ok().flatten().and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    if path.extension().is_none() {
        path.set_extension("docx");
    }
    s(std::fs::write(&path, bytes).map_err(|e| anyhow!("could not save the file: {e}")))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Prints the window's page straight into a PDF file, without showing the
/// print window. The page's print styles decide what is on it.
#[cfg(target_os = "macos")]
fn print_to_pdf(window: &tauri::WebviewWindow, path: &std::path::Path) -> Result<()> {
    use objc2::{class, msg_send, rc::Retained, runtime::{AnyObject, Sel}};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL};
    #[link(name = "AppKit", kind = "framework")]
    extern "C" {
        static NSPrintSaveJob: &'static NSString;
        static NSPrintJobSavingURL: &'static NSString;
    }
    let path = path.to_string_lossy().into_owned();
    window.with_webview(move |webview| unsafe {
        let web_view = webview.inner() as *mut AnyObject;
        let ns_window = webview.ns_window() as *mut AnyObject;
        let shared: *mut AnyObject = msg_send![class!(NSPrintInfo), sharedPrintInfo];
        let info: Retained<AnyObject> = msg_send![shared, copy];
        // The page's own @page rule sets the margins.
        let _: () = msg_send![&*info, setTopMargin: 0.0f64];
        let _: () = msg_send![&*info, setBottomMargin: 0.0f64];
        let _: () = msg_send![&*info, setLeftMargin: 0.0f64];
        let _: () = msg_send![&*info, setRightMargin: 0.0f64];
        let _: () = msg_send![&*info, setJobDisposition: NSPrintSaveJob];
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
        let settings: *mut AnyObject = msg_send![&*info, dictionary];
        let _: () = msg_send![settings, setObject: &*url, forKey: NSPrintJobSavingURL];
        let operation: *mut AnyObject = msg_send![web_view, printOperationWithPrintInfo: &*info];
        let _: () = msg_send![operation, setShowsPrintPanel: false];
        let _: () = msg_send![operation, setShowsProgressPanel: false];
        let paper: NSSize = msg_send![&*info, paperSize];
        let view: *mut AnyObject = msg_send![operation, view];
        let _: () = msg_send![view, setFrame: NSRect::new(NSPoint::new(0.0, 0.0), paper)];
        let _: () = msg_send![operation, runOperationModalForWindow: ns_window, delegate: std::ptr::null::<AnyObject>(), didRunSelector: None::<Sel>, contextInfo: std::ptr::null_mut::<std::ffi::c_void>()];
    })?;
    Ok(())
}

/// The same on Windows, through the web view's own PDF writer.
#[cfg(windows)]
fn print_to_pdf(window: &tauri::WebviewWindow, path: &std::path::Path) -> Result<()> {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment6, ICoreWebView2_7},
        PrintToPdfCompletedHandler,
    };
    use windows::core::{Interface, HSTRING};
    let path = HSTRING::from(path.as_os_str());
    window.with_webview(move |webview| unsafe {
        let run = || -> windows::core::Result<()> {
            let core: ICoreWebView2_7 = webview.controller().CoreWebView2()?.cast()?;
            // The page's own @page rule sets the margins.
            let settings = webview.environment().cast::<ICoreWebView2Environment6>()?.CreatePrintSettings()?;
            settings.SetMarginTop(0.0)?;
            settings.SetMarginBottom(0.0)?;
            settings.SetMarginLeft(0.0)?;
            settings.SetMarginRight(0.0)?;
            settings.SetShouldPrintBackgrounds(false)?;
            settings.SetShouldPrintHeaderAndFooter(false)?;
            let done = PrintToPdfCompletedHandler::create(Box::new(|_result, _saved| Ok(())));
            core.PrintToPdf(&path, &settings, &done)
        };
        if let Err(e) = run() {
            eprintln!("PDF export: {e}");
        }
    })?;
    Ok(())
}

/// Saves the open tab as a PDF where the user chooses. Returns the saved
/// path, nothing when they cancel, or "print" where the system print
/// window has to be used instead.
#[tauri::command]
async fn export_pdf(window: tauri::WebviewWindow, name: String, foot: String) -> Result<Option<String>, String> {
    #[cfg(any(target_os = "macos", windows))]
    {
        use tauri_plugin_dialog::DialogExt;
        let (tx, rx) = tokio::sync::oneshot::channel();
        window
            .dialog()
            .file()
            .set_title("Save as PDF")
            .set_file_name(format!("{}.pdf", export::file_name(&name)))
            .add_filter("PDF", &["pdf"])
            .save_file(move |file| {
                let _ = tx.send(file);
            });
        let Some(mut path) = rx.await.ok().flatten().and_then(|f| f.into_path().ok()) else {
            return Ok(None);
        };
        if path.extension().is_none() {
            path.set_extension("pdf");
        }
        const MM: f32 = 72.0 / 25.4;
        // The web view now and then hands over pages with nothing drawn on
        // them: such a file is printed again, a few times at most.
        for attempt in 0..4 {
            let _ = std::fs::remove_file(&path);
            s(print_to_pdf(&window, &path))?;
            // The file is written in the background: wait until it is whole,
            // which is when it stops growing and can be read as a PDF.
            let mut last = 0u64;
            let mut whole = None;
            for _ in 0..150 {
                tokio::time::sleep(Duration::from_millis(200)).await;
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if size > 0 && size == last {
                    if let Ok(pdf) = std::fs::read(&path) {
                        if let Ok(blank) = export::is_blank(&pdf) {
                            whole = Some((pdf, blank));
                            break;
                        }
                    }
                }
                last = size;
            }
            let Some((pdf, blank)) = whole else { break };
            if blank && attempt < 3 {
                eprintln!("PDF export: empty pages, printing again");
                tokio::time::sleep(Duration::from_millis(400)).await;
                continue;
            }
            if blank {
                let _ = std::fs::remove_file(&path);
                return Err("The PDF came out empty. Please export it again.".into());
            }
            // Every page gets the date at its foot, and its number. A file
            // that cannot be stamped is left as the web view wrote it.
            match export::foot_pages(&pdf, &foot, 17.0 * MM, 10.0 * MM) {
                Ok(pdf) => s(std::fs::write(&path, pdf).map_err(Into::into))?,
                Err(e) => eprintln!("PDF footer: {e}"),
            }
            return Ok(Some(path.to_string_lossy().into_owned()));
        }
        Err("The PDF could not be written.".into())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (window, name, foot);
        Ok(Some("print".into()))
    }
}

/// Opens the system print dialog for the window, which can save a PDF.
#[tauri::command]
async fn print_page(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|e| e.to_string())
}

/// A newer version that can be installed.
#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    current: String,
    notes: String,
}

/// Asks GitHub whether a newer release exists. Nothing is downloaded.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| e.to_string())?;
    Ok(found.map(|u| UpdateInfo { version: u.version.clone(), current: u.current_version.clone(), notes: u.body.clone().unwrap_or_default() }))
}

/// Downloads the newer release, checks its signature, installs it and
/// restarts. Refused while a recording is running or being worked on.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    {
        let state = app.state::<AppState>();
        if state.active.lock().unwrap().is_some() {
            return Err("Stop the recording before updating.".into());
        }
        if state.jobs.try_lock().is_err() {
            return Err("A recording is still being transcribed. Update when it has finished.".into());
        }
    }
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?.ok_or("Potluck is already up to date.")?;
    let progress = app.clone();
    let mut done: u64 = 0;
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = progress.emit("update-progress", json!({ "done": done, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

const PROJECT_URL: &str = "https://github.com/tools-plus/potluck";

/// Opens the project's page in the default browser.
fn open_project(_app: &AppHandle) {
    let program = if cfg!(target_os = "windows") { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(program).arg(PROJECT_URL).spawn();
}

#[tauri::command]
fn open_project_page(app: AppHandle) {
    open_project(&app);
}

/// Opens Potluck's website, which holds the guide and the licence notices.
#[tauri::command]
fn open_website() {
    open_in_browser("https://potluck.mguptahub.com");
}

/// Shows the system's file chooser for an audio file.
#[tauri::command]
async fn pick_audio(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose a recording to transcribe")
        .add_filter("Audio and video", &["m4a", "mp3", "wav", "aac", "mp4", "mov", "flac", "ogg", "oga", "opus", "amr", "3gp", "wma", "webm", "mkv", "caf", "aiff"])
        .add_filter("All files", &["*"])
        .pick_file(move |file| {
            let _ = tx.send(file);
        });
    rx.await.ok().flatten().and_then(|f| f.into_path().ok()).map(|p| p.to_string_lossy().into_owned())
}

/// Adds a recording made elsewhere as a meeting, from a file on this
/// computer or a direct link to one, then transcribes it and writes notes.
#[tauri::command]
async fn import_audio(app: AppHandle, source: String) -> Result<Meta, String> {
    let source = source.trim().to_string();
    let link = import::is_link(&source);
    if !link && !std::path::Path::new(&source).is_file() {
        return Err("That file could not be found.".into());
    }
    let root = root(&app);
    // A recording and an import in the same second must not share a folder.
    let mut now = chrono::Local::now();
    let mut id = now.format("%Y-%m-%d_%H-%M-%S").to_string();
    while s(store::dir(&root, &id))?.exists() {
        now += chrono::Duration::seconds(1);
        id = now.format("%Y-%m-%d_%H-%M-%S").to_string();
    }
    let dir = s(store::dir(&root, &id))?;
    s(std::fs::create_dir_all(&dir).map_err(Into::into))?;
    let meta = Meta {
        id: id.clone(),
        title: import::title_of(&source),
        started_at: now.format("%Y-%m-%dT%H:%M:%S").to_string(),
        duration_secs: 0.0,
        status: "transcribing".into(),
        error: None,
        warnings: Vec::new(),
        // One track with everyone on it, so it is treated as "the others"
        // and split into speakers by voice.
        tracks: vec!["system.wav".into()],
        language: None,
        note: false,
        imported: true,
        tags: Vec::new(),
        pauses: Vec::new(),
        sessions: Vec::new(),
        cloud_try: None,
        needs_funds: None,
        cloud_used: false,
    };
    s(store::save(&root, &meta))?;
    let task_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let app = task_app;
        let state = app.state::<AppState>();
        let prepared: Result<f64> = async {
            pipeline::emit_progress(&app, &id, "transcribing", 0.0, if link { "Downloading the recording" } else { "Reading the recording" });
            let file = if link { import::download(&state.http, &source, &dir).await? } else { PathBuf::from(&source) };
            pipeline::emit_progress(&app, &id, "transcribing", 0.0, "Reading the recording");
            let (src, dest) = (file.clone(), dir.join("system.wav"));
            let secs = tauri::async_runtime::spawn_blocking(move || import::to_wav(&src, &dest)).await?;
            if link {
                let _ = std::fs::remove_file(&file);
            }
            secs
        }
        .await;
        match prepared {
            Ok(secs) => {
                if let Ok(mut meta) = store::load(&root, &id) {
                    meta.duration_secs = secs;
                    let _ = store::save(&root, &meta);
                }
                let notes = app.state::<AppState>().cfg.lock().unwrap().write_notes;
                pipeline::run(app.clone(), id, pipeline::Redo::From(1), notes).await;
            }
            Err(e) => pipeline::set_status(&app, &root, &id, "error", Some(format!("{e:#}"))),
        }
    });
    let _ = app.emit("meeting-updated", &meta.id);
    Ok(meta)
}

/// Removes a warning the user has read, and any copies of it.
#[tauri::command]
async fn dismiss_warning(app: AppHandle, id: String, warning: String) -> Result<(), String> {
    let root = root(&app);
    let mut meta = s(store::load(&root, &id))?;
    meta.warnings.retain(|w| *w != warning);
    s(store::save(&root, &meta))?;
    let _ = app.emit("meeting-updated", id);
    Ok(())
}

/// Starts a note typed by hand: an entry with no audio, opened for writing.
#[tauri::command]
async fn new_note(app: AppHandle) -> Result<Meta, String> {
    let meta = s(store::new_text(&root(&app), chrono::Local::now().naive_local(), "", "New note", true))?;
    s(std::fs::write(s(store::dir(&root(&app), &meta.id))?.join("notes.md"), "").map_err(Into::into))?;
    let _ = app.emit("meeting-updated", &meta.id);
    Ok(meta)
}

#[tauri::command]
async fn rename_meeting(app: AppHandle, id: String, title: String) -> Result<(), String> {
    let root = root(&app);
    let mut meta = s(store::load(&root, &id))?;
    let title = title.trim();
    if !title.is_empty() {
        meta.title = title.chars().take(160).collect();
        s(store::save(&root, &meta))?;
    }
    Ok(())
}

/// Changes the date and time of a note or an imported recording. `when` is
/// written as a date-and-time box gives it: 2026-12-18T10:30.
#[tauri::command]
async fn set_started(app: AppHandle, id: String, when: String) -> Result<Meta, String> {
    let when = when.trim();
    let at = chrono::NaiveDateTime::parse_from_str(when, "%Y-%m-%dT%H:%M:%S")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(when, "%Y-%m-%dT%H:%M"))
        .map_err(|_| "That is not a date and time.".to_string())?;
    s(store::set_started(&root(&app), &id, at))
}

/// Sets a recording's tags, replacing the ones it had, and returns them as kept.
#[tauri::command]
async fn set_tags(app: AppHandle, id: String, tags: Vec<String>) -> Result<Vec<String>, String> {
    let root = root(&app);
    let mut meta = s(store::load(&root, &id))?;
    meta.tags = store::clean_tags(tags);
    s(store::save(&root, &meta))?;
    Ok(meta.tags)
}

/// Renames a tag everywhere, or removes it everywhere when `to` is empty.
#[tauri::command]
async fn rename_tag(app: AppHandle, from: String, to: String) -> Result<usize, String> {
    s(store::rename_tag(&root(&app), &from, &to))
}

/// Renames a speaker in one meeting. When the meeting has that speaker's
/// voice fingerprint, the name is also remembered for later meetings;
/// returns whether it was.
#[tauri::command]
async fn rename_speaker(app: AppHandle, id: String, from: String, to: String) -> Result<bool, String> {
    let root = root(&app);
    let state = app.state::<AppState>();
    let meta = s(store::load(&root, &id))?;
    if matches!(meta.status.as_str(), "recording" | "transcribing" | "summarizing") {
        return Err("Rename speakers once the recording has been processed.".into());
    }
    let to = speakers::clean_name(&to);
    if to.is_empty() || to == from {
        return Ok(false);
    }
    let dir = s(store::dir(&root, &id))?;
    let text = std::fs::read_to_string(dir.join("transcript.json")).map_err(|e| format!("reading the transcript: {e}"))?;
    let mut segments: Vec<stt::Segment> = serde_json::from_str(&text).map_err(|e| format!("reading the transcript: {e}"))?;
    if !segments.iter().any(|seg| seg.speaker == from) {
        return Err(format!("There is no speaker called \"{from}\" in this recording."));
    }
    let mut prints = speakers::load_prints(&dir);
    let print = speakers::rename(&mut segments, &mut prints, &from, &to);
    s(std::fs::write(dir.join("transcript.json"), s(serde_json::to_string_pretty(&segments).map_err(Into::into))?).map_err(Into::into))?;
    s(std::fs::write(dir.join("transcript.md"), stt::to_markdown(&segments, stt::Clock::of(&meta))).map_err(Into::into))?;
    s(speakers::save_prints(&dir, &prints))?;
    // "Speaker 2" is safe to replace in the notes; a word like "Others" is not.
    if from.starts_with("Speaker ") {
        if let Ok(notes) = std::fs::read_to_string(dir.join("notes.md")) {
            let _ = std::fs::write(dir.join("notes.md"), notes.replace(&from, &to));
        }
    }
    let remembered = match print {
        Some(print) => {
            let path = state.cfg_path.with_file_name("voices.json");
            let mut known = speakers::load_known(&path);
            speakers::remember(&mut known, &to, &print);
            s(speakers::save_known(&path, &known))?;
            true
        }
        None => false,
    };
    let _ = app.emit("meeting-updated", &id);
    Ok(remembered)
}

#[tauri::command]
async fn list_voices(app: AppHandle) -> Result<Vec<String>, String> {
    let state = app.state::<AppState>();
    Ok(speakers::load_known(&state.cfg_path.with_file_name("voices.json")).into_iter().map(|k| k.name).collect())
}

#[tauri::command]
async fn forget_voice(app: AppHandle, name: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let path = state.cfg_path.with_file_name("voices.json");
    let mut known = speakers::load_known(&path);
    known.retain(|k| k.name != name);
    s(speakers::save_known(&path, &known))
}

#[tauri::command]
async fn delete_meeting(app: AppHandle, id: String) -> Result<(), String> {
    let root = root(&app);
    let meta = s(store::load(&root, &id))?;
    if matches!(meta.status.as_str(), "recording" | "transcribing" | "summarizing") {
        return Err("This recording is still running or being processed.".into());
    }
    s(std::fs::remove_dir_all(s(store::dir(&root, &id))?).map_err(Into::into))
}

#[tauri::command]
async fn reveal_meeting(app: AppHandle, id: String) -> Result<(), String> {
    let dir = s(store::dir(&root(&app), &id))?;
    let program = if cfg!(target_os = "windows") { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    s(std::process::Command::new(program).arg(dir).spawn().map(|_| ()).map_err(Into::into))
}

#[derive(Serialize)]
struct LocalModel {
    id: &'static str,
    label: &'static str,
    size_mb: u32,
    downloaded: bool,
    /// "whisper", "parakeet" or "tinyasr"
    engine: &'static str,
    /// The only languages the model knows; empty when it knows most.
    languages: Vec<&'static str>,
    /// The one to start with on this computer.
    suggested: bool,
    /// For TinyASR: the models the languages spoken need, each by the
    /// languages it knows.
    parts: Vec<&'static str>,
    /// For TinyASR: how much of that is still to download.
    missing_mb: u32,
}

/// The local speech models. `language` is the Spoken language to answer
/// for, when it is not the saved one: TinyASR's size and whether it is
/// downloaded depend on it.
#[tauri::command]
async fn local_models(app: AppHandle, language: Option<String>) -> Vec<LocalModel> {
    let state = app.state::<AppState>();
    let dir = state.models_dir.clone();
    let language = language.unwrap_or_else(|| state.cfg.lock().unwrap().language.clone());
    let megabytes = |bytes: u64| bytes.div_ceil(1_000_000) as u32;
    stt::MODELS
        .iter()
        .map(|(id, _, label, size_mb)| {
            let (parakeet, tiny) = (*id == stt::PARAKEET, *id == tiny::ID);
            LocalModel {
                id,
                label,
                size_mb: if tiny { megabytes(tiny::downloads(&language).iter().map(|f| f.2).sum()) } else { *size_mb },
                downloaded: stt::downloaded(&dir, id, &language),
                engine: if tiny { "tinyasr" } else if parakeet { "parakeet" } else { "whisper" },
                languages: if tiny { tiny::languages() } else if parakeet { parakeet::LANGUAGES.to_vec() } else { Vec::new() },
                // Whisper uses the graphics chip on a Mac. Elsewhere it runs
                // on the processor, where Parakeet is many times faster.
                suggested: if cfg!(target_os = "macos") { *id == "large-v3-turbo-q5" } else { parakeet },
                parts: if tiny { tiny::packs_for(&language).iter().map(|p| p.label).collect() } else { Vec::new() },
                missing_mb: if tiny { megabytes(stt::to_download(&dir, id, &language)) } else { 0 },
            }
        })
        .collect()
}

#[tauri::command]
async fn download_model(app: AppHandle, id: String, language: Option<String>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = state.models_dir.clone();
    let language = language.unwrap_or_else(|| state.cfg.lock().unwrap().language.clone());
    let emitter = app.clone();
    let model = id.clone();
    s(stt::download_model(&dir, &id, &language, move |done, total| {
        let _ = emitter.emit("model-download", json!({ "id": model, "done": done, "total": total }));
    })
    .await)
}

/// Deletes a downloaded speech model to free its space. Refused while the
/// model might be in use.
#[tauri::command]
async fn delete_model(app: AppHandle, id: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.active.lock().unwrap().is_some() {
        return Err("Stop the recording before deleting a model.".into());
    }
    let Ok(_busy) = state.jobs.try_lock() else {
        return Err("A recording is still being transcribed. Delete the model when it has finished.".into());
    };
    s(stt::delete_model(&state.models_dir, &id))
}

#[tauri::command]
async fn remote_models(app: AppHandle, provider: String, base_url: String, api_key: String, audio_only: bool) -> Result<Vec<String>, String> {
    let http = app.state::<AppState>().http.clone();
    s(llm::list_models(&http, &provider, &base_url, &api_key, audio_only).await)
}

/// What the first-run setup shows: this computer's processor, memory and
/// graphics, which way of transcribing suits it, and the AI assistants found.
#[tauri::command]
async fn computer() -> serde_json::Value {
    // Asking the system can start other programs, so stay off the UI thread.
    tauri::async_runtime::spawn_blocking(|| {
        let machine = machine::look();
        let advice = machine::advise(&machine);
        let tools = cli::TOOLS.iter().map(|(id, _, name)| json!({ "id": id, "name": name, "found": cli::find(id).is_some() })).collect::<Vec<_>>();
        json!({ "machine": machine, "advice": advice, "tools": tools })
    })
    .await
    .unwrap_or_else(|_| json!({}))
}

/// What Settings shows about AI assistants on this computer: which ones are
/// installed, and the commands that connect them to the meetings.
#[tauri::command]
async fn assistants() -> serde_json::Value {
    // Looking for the tools can start a login shell, so stay off the UI thread.
    let found = tauri::async_runtime::spawn_blocking(|| {
        cli::TOOLS.iter().map(|(id, _, name)| json!({ "id": id, "name": name, "path": cli::find(id) })).collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "potluck".into());
    json!({
        "tools": found,
        "connect": {
            "claude": format!("claude mcp add --scope user potluck -- \"{exe}\" mcp"),
            "codex": format!("codex mcp add potluck -- \"{exe}\" mcp"),
        },
    })
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// What the app was called before it was renamed to Potluck.
const OLD_NAME: &str = "Meeting Recorder";
const OLD_IDENTIFIER: &str = "local.meetingrecorder.app";

/// Moves settings and downloaded models left by the earlier name into the
/// current folder, without replacing anything already there.
fn carry_over(old: &std::path::Path, new: &std::path::Path) {
    if !old.is_dir() || new.join("config.json").exists() {
        return;
    }
    if !new.exists() && std::fs::rename(old, new).is_ok() {
        return;
    }
    let _ = std::fs::create_dir_all(new);
    for entry in std::fs::read_dir(old).into_iter().flatten().flatten() {
        let to = new.join(entry.file_name());
        if !to.exists() {
            let _ = std::fs::rename(entry.path(), to);
        }
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let cfg_path = app.path().app_config_dir()?.join("config.json");
    let models_dir = app.path().app_data_dir()?.join("models");
    for dir in [app.path().app_config_dir()?, app.path().app_data_dir()?] {
        carry_over(&dir.with_file_name(OLD_IDENTIFIER), &dir);
    }
    let mut cfg = Config::load(&cfg_path);
    // Settings files from earlier versions held the keys in plain text:
    // move them to the system credential store and rewrite the file.
    let key_problem = if !cfg.stt.api_key.is_empty() || !cfg.llm.api_key.is_empty() {
        secrets::store(&cfg).and_then(|_| cfg.save(&cfg_path)).err()
    } else {
        secrets::fill(&mut cfg).err()
    };
    if let Some(e) = key_problem {
        eprintln!("API keys: {e:#}");
    }
    let docs = app.path().document_dir().or_else(|_| app.path().home_dir())?;
    let (old_default, default) = (docs.join(OLD_NAME), docs.join("Potluck"));
    let saved = !cfg.output_dir.trim().is_empty();
    if !saved || std::path::Path::new(cfg.output_dir.trim()) == old_default {
        // Meetings recorded under the app's earlier name move to the new folder.
        if old_default.is_dir() && !default.exists() && std::fs::rename(&old_default, &default).is_err() {
            cfg.output_dir = old_default.to_string_lossy().into_owned();
        } else if !old_default.is_dir() || default.is_dir() {
            cfg.output_dir = default.to_string_lossy().into_owned();
        }
        if saved {
            let _ = cfg.save(&cfg_path);
        }
    }
    std::fs::create_dir_all(&cfg.output_dir).ok();
    store::recover(std::path::Path::new(&cfg.output_dir));

    let toggle = MenuItem::with_id(app, "toggle", "Start Recording", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause Recording", false, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Open Potluck", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &pause, &show, &settings, &quit])?;

    // macOS has a menu bar for the app: its Help menu gains a link to the
    // project. Windows has no menu bar; the same link is in Settings.
    #[cfg(target_os = "macos")]
    {
        use tauri::menu::{MenuItemKind, Submenu};
        let handle = app.handle();
        let github = MenuItem::with_id(handle, "github", "Potluck on GitHub", true, None::<&str>)?;
        let updates = MenuItem::with_id(handle, "updates", "Check for Updates…", true, None::<&str>)?;
        let bar = Menu::default(handle)?;
        let help = bar.items()?.into_iter().find_map(|item| match item {
            MenuItemKind::Submenu(sub) if sub.text().map(|t| t == "Help").unwrap_or(false) => Some(sub),
            _ => None,
        });
        match help {
            Some(sub) => sub.append_items(&[&updates, &github])?,
            None => bar.append(&Submenu::with_items(handle, "Help", true, &[&updates, &github])?)?,
        }
        app.set_menu(bar)?;
        app.on_menu_event(|app, event| {
            match event.id.as_ref() {
                "github" => open_project(app),
                "updates" => {
                    show_window(app);
                    let _ = app.emit("check-update", ());
                }
                _ => {}
            }
        });
    }

    app.manage(AppState {
        cfg: Mutex::new(cfg),
        cfg_path,
        models_dir,
        // Local models can take minutes per request, so allow long calls.
        http: reqwest::Client::builder().timeout(Duration::from_secs(1800)).build()?,
        jobs: tokio::sync::Mutex::new(()),
        active: Mutex::new(None),
        tray_toggle: Mutex::new(Some(toggle)),
        tray_pause: Mutex::new(Some(pause)),
    });

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Potluck")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => toggle_recording(app),
            "pause" => toggle_pause(app),
            "show" => show_window(app),
            "settings" => {
                show_window(app);
                let _ = app.emit("open-settings", ());
            }
            "quit" => {
                // Finish the WAV files properly before exiting.
                let _ = stop_inner(app, false);
                app.exit(0);
            }
            _ => {}
        });
    // macOS menu bar icons are single-colour shapes the system tints for
    // light and dark menu bars; elsewhere the app icon is used.
    #[cfg(target_os = "macos")]
    {
        tray = tray.icon_templated(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(&handle)?;

    handle.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, _shortcut, event| {
                if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                    toggle_recording(app);
                }
            })
            .build(),
    )?;
    let keys = handle.state::<AppState>().cfg.lock().unwrap().shortcut.clone();
    if let Err(e) = apply_shortcut(&handle, &keys) {
        eprintln!("shortcut: {e:#}");
    }
    Ok(())
}

pub fn run() {
    // Send whisper.cpp's console chatter to the (unused) log facade.
    whisper_rs::install_logging_hooks();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(setup)
        // The audio of a recording, for listening to it in the window.
        .register_asynchronous_uri_scheme_protocol("potluck-audio", |ctx, request, responder| {
            let root = root(ctx.app_handle());
            std::thread::spawn(move || {
                let id = request.uri().path().trim_matches('/').to_string();
                let wanted = request.headers().get(tauri::http::header::RANGE).and_then(|v| v.to_str().ok());
                responder.respond(playback::respond(&root, &id, wanted));
            });
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app (and any recording) alive in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![open_project_page, open_website, check_update, install_update, 
            cloud_state,
            cloud_send_code,
            cloud_verify,
            cloud_check,
            cloud_sign_out,
            cloud_delete_account,
            cloud_wallet,
            cloud_activity,
            cloud_recording_usage,
            cloud_topup_start,
            cloud_topup_status,
            cloud_billing_set,
            cloud_upi_start,
            cloud_upi_paid,
            cloud_ask_to_pay,
            cloud_open,
            cloud_receipt,
            cloud_carry_on,
            start_recording,
            stop_recording,
            continue_recording,
            pause_recording,
            mute_recording,
            resume_recording,
            discard_recording,
            recording_state,
            get_config,
            save_config,
            list_meetings, search,
            get_meeting,
            process_meeting,
            save_notes,
            dismiss_warning,
            rename_meeting,
            set_started,
            set_tags,
            rename_tag,
            pick_audio,
            export_meeting,
            print_page,
            export_pdf,
            import_audio,
            rename_speaker,
            list_voices,
            forget_voice,
            delete_meeting,
            reveal_meeting,
            local_models,
            new_note,
            download_model,
            delete_model,
            remote_models,
            assistants,
            computer,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the app")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_window(_app);
            }
        });
}
