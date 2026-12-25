//! Turns a finished recording into a transcript and meeting notes.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::{config::Config, llm, speakers, store, stt, AppState};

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

/// `notes`: also write notes from the transcript.
pub async fn run(app: AppHandle, id: String, retranscribe: bool, notes: bool) {
    let state = app.state::<AppState>();
    let cfg = state.cfg.lock().unwrap().clone();
    let root = std::path::PathBuf::from(&cfg.output_dir);
    // Mark it queued straight away; jobs run one at a time.
    set_status(&app, &root, &id, if retranscribe || !notes { "transcribing" } else { "summarizing" }, None);
    let _job = state.jobs.lock().await;
    if let Err(e) = inner(&app, &state, &cfg, &root, &id, retranscribe, notes).await {
        set_status(&app, &root, &id, "error", Some(format!("{e:#}")));
    }
}

async fn inner(app: &AppHandle, state: &AppState, cfg: &Config, root: &Path, id: &str, retranscribe: bool, notes: bool) -> Result<()> {
    let dir = store::dir(root, id)?;
    let transcript_path = dir.join("transcript.md");

    if retranscribe || !transcript_path.exists() {
        // A meeting added as text has no audio; transcribing it again would
        // replace its transcript with nothing.
        if !dir.join("mic.wav").exists() && !dir.join("system.wav").exists() {
            anyhow::bail!("This recording has no audio to transcribe.");
        }
        set_status(app, root, id, "transcribing", None);
        emit_progress(app, id, "transcribing", 0.0, "Loading the speech model (the first time can take a minute)");
        let t = stt::Transcriber::new(cfg.stt.clone(), cfg.language.clone(), state.http.clone(), &state.models_dir).await?;
        let me = if cfg.my_name.trim().is_empty() { "Me" } else { cfg.my_name.trim() };
        let tracks: Vec<(&str, &str, &str)> = [("mic.wav", me, "your microphone"), ("system.wav", "Others", "the other participants")]
            .into_iter()
            .filter(|(f, _, _)| dir.join(f).exists())
            .collect();
        let n = tracks.len().max(1) as f32;
        let mut segments = Vec::new();
        let mut their_voices: Option<speakers::Speakers> = None;
        for (i, (file, speaker, what)) in tracks.iter().enumerate() {
            let detail = format!("Transcribing {what}");
            emit_progress(app, id, "transcribing", i as f32 / n, &detail);
            let segs = t
                .file(&dir.join(file), speaker, |p| emit_progress(app, id, "transcribing", (i as f32 + p) / n, &detail))
                .await
                .with_context(|| format!("transcribing {file}"))?;
            let mut segs = segs;
            if *speaker == "Others" {
                let (voices, problem) = speakers::open_if_enabled(cfg.separate_speakers, &state.http, &state.models_dir).await;
                if let Some(problem) = problem {
                    let _ = app.emit("app-error", problem);
                }
                if let Some(mut voices) = voices {
                    emit_progress(app, id, "transcribing", (i as f32 + 1.0) / n, "Telling the speakers apart");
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
        let known = speakers::load_known(&state.cfg_path.with_file_name("voices.json"));
        let prints = speakers::finish(&mut segments, me, their_voices.as_ref(), &known);
        speakers::save_prints(&dir, &prints)?;
        std::fs::write(dir.join("transcript.json"), serde_json::to_string_pretty(&segments)?)?;
        let base = stt::clock_base(&store::load(root, id)?.started_at);
        std::fs::write(&transcript_path, stt::to_markdown(&segments, base))?;
    }

    let transcript = std::fs::read_to_string(&transcript_path).unwrap_or_default();
    let mut meta = store::load(root, id)?;
    meta.warnings.retain(|w| !w.starts_with("Notes were not written") && !w.starts_with("No speech"));

    if transcript.trim().is_empty() {
        meta.warnings.push("No speech was found in this recording.".into());
    } else if !notes {
        // Transcript only: notes are turned off in Settings.
    } else if cfg.llm.model.trim().is_empty() {
        meta.warnings.push("Notes were not written: choose a notes model in Settings, then press Rewrite notes.".into());
    } else {
        set_status(app, root, id, "summarizing", None);
        emit_progress(app, id, "summarizing", 0.0, "Writing notes");
        // With numbered speakers, the model is also asked which name belongs
        // to which, so the transcript can show the same names as the notes.
        let numbered = transcript.contains("Speaker ");
        let prompt = if numbered { format!("{}{}", cfg.notes_prompt, speakers::NAMES_REQUEST) } else { cfg.notes_prompt.clone() };
        let reply = llm::notes(&state.http, &cfg.llm, &prompt, &transcript, |p, d| emit_progress(app, id, "summarizing", p, &d))
            .await
            .context("writing notes")?;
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
                let started = store::load(root, id)?.started_at;
                std::fs::write(dir.join("transcript.json"), serde_json::to_string_pretty(&segments)?)?;
                std::fs::write(&transcript_path, stt::to_markdown(&segments, stt::clock_base(&started)))?;
                speakers::save_prints(&dir, &prints)?;
            }
        }
        std::fs::write(dir.join("notes.md"), &notes)?;
        meta = store::load(root, id)?;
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
