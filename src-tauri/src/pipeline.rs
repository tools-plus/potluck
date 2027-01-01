//! Turns a finished recording into a transcript and meeting notes.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::{cloud, config::Config, llm, speakers, store, stt, AppState};

pub fn emit_progress(app: &AppHandle, id: &str, stage: &str, pct: f32, detail: &str) {
    let _ = app.emit("progress", json!({ "id": id, "stage": stage, "pct": pct, "detail": detail }));
}

pub fn set_status(app: &AppHandle, root: &Path, id: &str, status: &str, error: Option<String>) {
    if let Ok(mut m) = store::load(root, id) {
        m.status = status.into();
        m.error = error;
        let _ = store::save(root, &m);
    }
    let _ = app.emit("meeting-updated", id);
}

/// When a recording took place and how long it ran, as told to the model
/// that writes its notes.
pub(crate) fn about(meta: &store::Meta) -> String {
    let Ok(start) = chrono::NaiveDateTime::parse_from_str(&meta.started_at, "%Y-%m-%dT%H:%M:%S") else { return String::new() };
    let mins = (meta.duration_secs / 60.0).round() as i64;
    let length = match (mins / 60, mins % 60) {
        (0, m) => format!("{} min", m.max(1)),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    };
    let ran = if meta.duration_secs > 0.0 { format!(" and ran for {length}") } else { String::new() };
    format!(
        "\n\nAbout this recording: it started on {}{ran}. Use this wherever the notes call for the meeting's date, time or length, and do not write that they were not stated.",
        start.format("%A, %-d %B %Y at %H:%M")
    )
}

pub fn default_title(started_at: &str) -> String {
    let when = chrono::NaiveDateTime::parse_from_str(started_at, "%Y-%m-%dT%H:%M:%S")
        .map(|t| t.format("%-d %b %Y, %H:%M").to_string())
        .unwrap_or_else(|_| started_at.replace('T', " "));
    format!("Recording - {when}")
}

/// Whether a title is still the one given when recording started (in this
/// or an earlier wording), so the notes' own heading may replace it.
pub(crate) fn is_default_title(title: &str, started_at: &str) -> bool {
    let now = default_title(started_at);
    title == now
        || now.strip_prefix("Recording").is_some_and(|rest| title == format!("Notes{rest}"))
        || title == format!("Meeting {}", started_at.get(..16).unwrap_or(started_at).replace('T', " "))
}

/// How much of a recording to transcribe.
#[derive(Clone, Copy, PartialEq)]
pub enum Redo {
    /// Nothing, unless there is no transcript yet.
    No,
    /// This part and any after it; the words of the parts before are kept
    /// as they are. `From(1)` is the whole recording.
    From(usize),
}

/// Records that parts `from` onwards now have their words in the transcript.
pub fn mark_transcribed(root: &Path, id: &str, from: usize) {
    if let Ok(mut meta) = store::load(root, id) {
        for part in meta.sessions.iter_mut().skip(from.saturating_sub(2)) {
            part.transcribed = true;
        }
        let _ = store::save(root, &meta);
    }
}

/// What an error from the notes step says it was doing.
const WRITING_NOTES: &str = "writing notes";

/// The step Potluck Cloud refused for an empty wallet, when that is why the
/// work failed: "notes" when the transcript is already there, and
/// "transcription" otherwise.
/// Said on a recording whose notes stopped at a limit on Potluck Cloud.
pub(crate) const CUT_SHORT: &str = "The notes were cut short: they reached the most Potluck Cloud would write for this account. Add money in Settings, on the Potluck Cloud tab, then press Rewrite notes.";

pub(crate) fn waiting_for_funds(e: &anyhow::Error) -> Option<&'static str> {
    cloud::no_funds(e).then(|| if e.to_string() == WRITING_NOTES { "notes" } else { "transcription" })
}

/// `notes`: also write notes from the transcript.
pub async fn run(app: AppHandle, id: String, redo: Redo, notes: bool) {
    let state = app.state::<AppState>();
    let cfg = state.cfg.lock().unwrap().clone();
    let root = std::path::PathBuf::from(&cfg.output_dir);
    // Processing it again answers the warning that it was cut short before.
    if let Ok(mut m) = store::load(&root, &id) {
        if m.warnings.iter().any(|w| w == store::INTERRUPTED) || m.needs_funds.is_some() {
            m.warnings.retain(|w| w != store::INTERRUPTED);
            m.needs_funds = None;
            let _ = store::save(&root, &m);
        }
    }
    // Mark it queued straight away; jobs run one at a time.
    set_status(&app, &root, &id, if redo != Redo::No || !notes { "transcribing" } else { "summarizing" }, None);
    let _job = state.jobs.lock().await;
    if let Err(e) = inner(&app, &state, &cfg, &root, &id, redo, notes).await {
        // An empty wallet is remembered, so the work can carry on by itself
        // from where it was refused once money has been added.
        if let Some(step) = waiting_for_funds(&e) {
            if let Ok(mut m) = store::load(&root, &id) {
                m.needs_funds = Some(step.into());
                let _ = store::save(&root, &m);
            }
        }
        set_status(&app, &root, &id, "error", Some(format!("{e:#}")));
        if cloud::signed_out(&e) {
            crate::cloud_sign_in_ended(&app);
        }
    }
}

/// What a recording's requests to Potluck Cloud are named after, until the
/// work they belong to is finished. A try that follows a failed one finds
/// the same value here, so the pieces the first try paid for are not paid
/// for again.
pub(crate) fn cloud_try(root: &Path, id: &str) -> Result<String> {
    let mut meta = store::load(root, id)?;
    if let (Some(seed), true) = (&meta.cloud_try, meta.cloud_used) {
        return Ok(seed.clone());
    }
    let seed = meta.cloud_try.clone().unwrap_or_else(cloud::fresh);
    meta.cloud_try = Some(seed.clone());
    meta.cloud_used = true;
    store::save(root, &meta)?;
    Ok(seed)
}

/// Notes on a recording that something of it is being sent to Potluck
/// Cloud, so its usage there can be shown later.
pub(crate) fn cloud_used(root: &Path, id: &str) {
    if let Ok(mut meta) = store::load(root, id) {
        if !meta.cloud_used {
            meta.cloud_used = true;
            let _ = store::save(root, &meta);
        }
    }
}

/// The work is finished: anything sent for this recording later is new work.
pub(crate) fn cloud_done(root: &Path, id: &str) {
    if let Ok(mut meta) = store::load(root, id) {
        if meta.cloud_try.take().is_some() {
            let _ = store::save(root, &meta);
        }
    }
}

async fn inner(app: &AppHandle, state: &AppState, cfg: &Config, root: &Path, id: &str, redo: Redo, notes: bool) -> Result<()> {
    let dir = store::dir(root, id)?;
    let transcript_path = dir.join("transcript.md");
    let redo = if transcript_path.exists() { redo } else { Redo::From(1) };

    if let Redo::From(first) = redo {
        let recorded = store::load(root, id)?;
        // A meeting added as text has no audio; transcribing it again would
        // replace its transcript with nothing.
        if store::audio_end(&dir, &recorded) <= 0.0 {
            anyhow::bail!("This recording has no audio to transcribe.");
        }
        let (parts, first) = (recorded.parts(), first.clamp(1, recorded.parts()));
        set_status(app, root, id, "transcribing", None);
        emit_progress(app, id, "transcribing", 0.0, "Loading the speech model (the first time can take a minute)");
        // A language chosen for this recording comes before the setting.
        let language = recorded.language.clone().unwrap_or_else(|| cfg.language.clone());
        let on_cloud = cfg.stt.provider == "cloud";
        // Checked before anything is loaded: the sign-in may be missing.
        let ticket = if on_cloud { Some(cloud::Ticket::new(&cfg.cloud, id, &cloud_try(root, id)?, 't')?) } else { None };
        let t = stt::Transcriber::new(cfg.stt.clone(), language, state.http.clone(), &state.models_dir).await?;
        let t = match ticket {
            Some(ticket) => t.with_cloud(ticket),
            None => t,
        };
        // Say so when another model stood in for the one chosen in Settings.
        if let Ok(mut m) = store::load(root, id) {
            let before = m.warnings.clone();
            m.warnings.retain(|w| !w.starts_with(stt::STOOD_IN));
            m.warnings.extend(t.stood_in.clone());
            if m.warnings != before {
                let _ = store::save(root, &m);
            }
        }
        let me = if cfg.my_name.trim().is_empty() { "Me" } else { cfg.my_name.trim() };
        let remembered = speakers::load_known(&state.cfg_path.with_file_name("voices.json"));
        // The parts before `first` keep their words exactly as they are.
        let (mut all, mut prints): (Vec<stt::Segment>, speakers::Fingerprints) = if first > 1 {
            let kept: Vec<stt::Segment> = std::fs::read_to_string(dir.join("transcript.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let cut = recorded.offset(first);
            (kept.into_iter().filter(|s| s.start < cut).collect(), speakers::load_prints(&dir))
        } else {
            Default::default()
        };
        t.carry_on_from(&all);
        let todo = (parts + 1 - first) as f32;
        for part in first..=parts {
            let files = [(store::track_file("mic", part), me, "your microphone"), (store::track_file("system", part), "Others", "the other participants")];
            let tracks: Vec<&(String, &str, &str)> = files.iter().filter(|(f, _, _)| dir.join(f).exists()).collect();
            let n = tracks.len().max(1) as f32;
            let done = (part - first) as f32;
            let of = if parts > 1 { format!(" (part {part} of {parts})") } else { String::new() };
            let mut segments = Vec::new();
            let mut their_voices: Option<speakers::Speakers> = None;
            for (i, (file, speaker, what)) in tracks.iter().enumerate() {
                let detail = format!("Transcribing {what}{of}");
                emit_progress(app, id, "transcribing", (done + i as f32 / n) / todo, &detail);
                let segs = t
                    .file(&dir.join(file), speaker, |p| emit_progress(app, id, "transcribing", (done + (i as f32 + p) / n) / todo, &detail))
                    .await
                    .with_context(|| format!("transcribing {file}"))?;
                let mut segs = segs;
                if *speaker == "Others" {
                    let (voices, problem) = speakers::open_if_enabled(cfg.separate_speakers, &state.http, &state.models_dir).await;
                    if let Some(problem) = problem {
                        let _ = app.emit("app-error", problem);
                    }
                    if let Some(mut voices) = voices {
                        emit_progress(app, id, "transcribing", (done + (i as f32 + 1.0) / n) / todo, "Telling the speakers apart");
                        let path = dir.join(file);
                        let (labelled, voices) = tauri::async_runtime::spawn_blocking(move || -> Result<(Vec<stt::Segment>, speakers::Speakers)> {
                            let samples: Vec<i16> = hound::WavReader::open(&path)?.samples::<i16>().collect::<std::result::Result<_, _>>()?;
                            voices.label(&mut segs, &samples, 0);
                            Ok((segs, voices))
                        })
                        .await??;
                        segs = labelled;
                        their_voices = Some(voices);
                    }
                }
                segments.extend(segs);
            }
            segments.sort_by(|a, b| a.start.total_cmp(&b.start));
            if cfg.remove_echo {
                segments = stt::remove_echo(&segments, me);
            }
            let (known, taken) = speakers::carry(&prints, &all, me, &remembered);
            speakers::merge(&mut prints, speakers::finish(&mut segments, me, their_voices.as_ref(), &known, &taken));
            let offset = recorded.offset(part);
            all.extend(segments.into_iter().map(|s| stt::Segment { start: s.start + offset, end: s.end + offset, ..s }));
        }
        speakers::save_prints(&dir, &prints)?;
        std::fs::write(dir.join("transcript.json"), serde_json::to_string_pretty(&all)?)?;
        std::fs::write(&transcript_path, stt::to_markdown(&all, stt::Clock::of(&recorded)))?;
        mark_transcribed(root, id, first);
        if on_cloud {
            cloud_done(root, id);
        }
    }

    let transcript = std::fs::read_to_string(&transcript_path).unwrap_or_default();
    let mut meta = store::load(root, id)?;
    meta.warnings.retain(|w| !w.starts_with("Notes were not written") && !w.starts_with("No speech") && w != CUT_SHORT);

    if transcript.trim().is_empty() {
        meta.warnings.push("No speech was found in this recording.".into());
    } else if !notes {
        // Transcript only: notes are turned off in Settings.
    } else if cfg.llm.model.trim().is_empty() && cfg.llm.provider != "cloud" {
        meta.warnings.push("Notes were not written: choose a notes model in Settings, then press Rewrite notes.".into());
    } else {
        set_status(app, root, id, "summarizing", None);
        emit_progress(app, id, "summarizing", -1.0, "Writing notes");
        // The notes are shown while they are written. An empty draft first,
        // so nothing left from an earlier attempt is shown.
        let _ = app.emit("notes-draft", json!({ "id": id, "text": "" }));
        let sent = std::sync::Mutex::new(std::time::Instant::now());
        let draft = |text: &str| {
            let mut sent = sent.lock().unwrap();
            if sent.elapsed() >= std::time::Duration::from_millis(120) {
                *sent = std::time::Instant::now();
                let _ = app.emit("notes-draft", json!({ "id": id, "text": speakers::draft(text) }));
            }
        };
        // With numbered speakers, the model is also asked which name belongs
        // to which, so the transcript can show the same names as the notes.
        let numbered = transcript.contains("Speaker ");
        // The transcript only has times of day, so the date and the length
        // are told apart from it, for instructions that ask for them.
        let prompt = format!("{}{}{}", cfg.notes_prompt, about(&meta), if numbered { speakers::NAMES_REQUEST } else { "" });
        let ticket = if cfg.llm.provider == "cloud" { Some(cloud::Ticket::new(&cfg.cloud, id, &cloud_try(root, id)?, 'n')?) } else { None };
        let by = llm::Writer { http: &state.http, cfg: &cfg.llm, cloud: ticket.as_ref() };
        let reply = llm::notes(by, &prompt, &transcript, |p, d| emit_progress(app, id, "summarizing", p, &d), Some(&draft)).await.context(WRITING_NOTES)?;
        let (mut notes, names) = speakers::split_names(&reply);
        if let Ok(text) = std::fs::read_to_string(dir.join("transcript.json")) {
            let mut segments: Vec<stt::Segment> = serde_json::from_str(&text).unwrap_or_default();
            let mut present: Vec<String> = segments.iter().map(|s| s.speaker.clone()).collect();
            present.sort();
            present.dedup();
            let renames = speakers::sure_names(&present, &names);
            if !renames.is_empty() {
                // For this meeting only: the voices are not remembered under
                // a name the model inferred.
                let mut prints = speakers::load_prints(&dir);
                for (from, to) in &renames {
                    speakers::rename(&mut segments, &mut prints, from, to);
                    notes = notes.replace(from.as_str(), to);
                }
                let clock = stt::Clock::of(&store::load(root, id)?);
                std::fs::write(dir.join("transcript.json"), serde_json::to_string_pretty(&segments)?)?;
                std::fs::write(&transcript_path, stt::to_markdown(&segments, clock))?;
                speakers::save_prints(&dir, &prints)?;
            }
        }
        // The notes being replaced may hold changes made by hand: keep them.
        if let Ok(old) = std::fs::read_to_string(dir.join("notes.md")) {
            if !old.trim().is_empty() && old != notes {
                std::fs::write(dir.join("notes.previous.md"), old)?;
            }
        }
        std::fs::write(dir.join("notes.md"), &notes)?;
        meta = store::load(root, id)?;
        meta.cloud_try = None;
        // Notes that stopped at a limit look finished; say that they are not.
        meta.warnings.retain(|w| w != CUT_SHORT);
        if ticket.as_ref().is_some_and(cloud::Ticket::cut_short) {
            meta.warnings.push(CUT_SHORT.into());
        }
        if is_default_title(&meta.title, &meta.started_at) {
            if let Some(t) = notes.lines().find_map(|l| l.strip_prefix("# ")) {
                meta.title = t.trim().chars().take(120).collect();
            }
        }
    }
    meta.status = "done".into();
    meta.error = None;
    store::save(root, &meta)?;
    let _ = app.emit("meeting-updated", id);
    Ok(())
}
