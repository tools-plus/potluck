//! Meetings live as plain folders: `<output_dir>/<id>/{meta.json, mic.wav,
//! system.wav, transcript.md, transcript.json, notes.md}`. A recording that
//! was continued after it was stopped has one more pair of audio files per
//! part: `mic-2.wav`, `system-2.wav`, and so on.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

/// A stretch during which recording was paused. Nothing was captured, so
/// the audio files simply carry on; this says where, and for how long.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Pause {
    /// Seconds into the audio at which recording resumed.
    pub at: f64,
    /// How long the clock ran while nothing was recorded.
    pub secs: f64,
}

/// A part added by continuing a recording after it was stopped. The first
/// part is the recording itself and has no entry.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Session {
    pub started_at: String,
    /// Where this part begins on the recording's timeline: the seconds of
    /// audio in the parts before it. Its transcript times count from here.
    pub offset: f64,
    pub duration_secs: f64,
    /// Whether this part's words are in the transcript yet.
    pub transcribed: bool,
}

/// The audio file of one track ("mic" or "system") for part 1, 2, 3...
pub fn track_file(track: &str, part: usize) -> String {
    if part <= 1 { format!("{track}.wav") } else { format!("{track}-{part}.wav") }
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Meta {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub duration_secs: f64,
    /// recording | recorded | transcribing | summarizing | done | error
    pub status: String,
    pub error: Option<String>,
    pub warnings: Vec<String>,
    pub tracks: Vec<String>,
    /// The spoken language chosen for this recording alone, written as in
    /// Settings ("hi", or "hi, en"). Without one, the setting is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// A note typed by hand: it has no audio and no transcript.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub note: bool,
    /// Made elsewhere and brought in as a file, so when it took place is
    /// not known and can be set by hand.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
    /// The user's own labels, for filing and filtering.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pauses: Vec<Pause>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<Session>,
    /// Set while work sent to Potluck Cloud for this recording is unfinished:
    /// the start of the names its requests go under. Trying again sends the
    /// same names, so a piece that was already paid for is not paid for twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_try: Option<String>,
    /// Set when Potluck Cloud refused work on this recording because the
    /// allowance and the wallet were empty: "transcription" or "notes",
    /// whichever was refused. The work carries on from there once money
    /// has been added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_funds: Option<String>,
    /// Whether anything of this recording was ever sent to Potluck Cloud.
    /// Only such a recording has usage there to show.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cloud_used: bool,
}

impl Meta {
    /// Whether its date and time may be set by hand: true of a note, of text
    /// an assistant added and of a file brought in, and of nothing that was
    /// recorded here, since that started when it started.
    pub fn movable(&self) -> bool {
        (self.note || self.imported || self.tracks.is_empty()) && self.sessions.is_empty() && self.pauses.is_empty()
    }

    /// How many parts the recording has: one, plus one per continuation.
    pub fn parts(&self) -> usize {
        1 + self.sessions.len()
    }

    /// Where part 1, 2, 3... begins on the timeline, in seconds.
    pub fn offset(&self, part: usize) -> f64 {
        part.checked_sub(2).and_then(|i| self.sessions.get(i)).map(|s| s.offset).unwrap_or(0.0)
    }
}

/// Tags as they are kept: trimmed, single-spaced, at most 40 characters
/// each and twelve in all, with no tag twice. Tags differing only in
/// capitals are the same tag; the first spelling given is kept.
pub fn clean_tags(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag: String = tag.trim().trim_start_matches('#').split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
        if !tag.is_empty() && !out.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) && out.len() < 12 {
            out.push(tag);
        }
    }
    out
}

/// Renames a tag on every recording that has it, or removes it when `to` is
/// empty. Returns how many recordings were changed.
pub fn rename_tag(root: &Path, from: &str, to: &str) -> Result<usize> {
    let from = from.trim().to_lowercase();
    let mut changed = 0;
    for mut meta in list(root) {
        if !meta.tags.iter().any(|t| t.to_lowercase() == from) {
            continue;
        }
        let renamed = meta.tags.iter().map(|t| if t.to_lowercase() == from { to.to_string() } else { t.clone() });
        meta.tags = clean_tags(renamed.collect::<Vec<_>>());
        save(root, &meta)?;
        changed += 1;
    }
    Ok(changed)
}

/// Every tag in use with how many recordings carry it, most used first,
/// and how many recordings have no tag.
pub fn tag_counts(metas: &[Meta]) -> (Vec<(String, usize)>, usize) {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for tag in metas.iter().flat_map(|m| &m.tags) {
        match counts.iter_mut().find(|c| c.0.to_lowercase() == tag.to_lowercase()) {
            Some(c) => c.1 += 1,
            None => counts.push((tag.clone(), 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    (counts, metas.iter().filter(|m| m.tags.is_empty()).count())
}

/// Seconds of audio in a WAV file, or 0.0 if there is none to read.
fn wav_secs(path: &Path) -> f64 {
    hound::WavReader::open(path).map(|r| r.duration() as f64 / r.spec().sample_rate.max(1) as f64).unwrap_or(0.0)
}

/// Where the recording's audio ends on its timeline: the place a new part
/// would begin. 0.0 means there is no audio at all.
pub fn audio_end(dir: &Path, meta: &Meta) -> f64 {
    (1..=meta.parts())
        .flat_map(|part| ["mic", "system"].map(|t| (part, wav_secs(&dir.join(track_file(t, part))))))
        .filter(|(_, secs)| *secs > 0.0)
        .map(|(part, secs)| meta.offset(part) + secs)
        .fold(0.0, f64::max)
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn dir(root: &Path, id: &str) -> Result<PathBuf> {
    if !valid_id(id) {
        return Err(anyhow!("invalid recording id"));
    }
    Ok(root.join(id))
}

pub fn load(root: &Path, id: &str) -> Result<Meta> {
    let p = dir(root, id)?.join("meta.json");
    let s = std::fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?;
    Ok(serde_json::from_str(&s)?)
}

pub fn save(root: &Path, meta: &Meta) -> Result<()> {
    let d = dir(root, &meta.id)?;
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join("meta.json"), serde_json::to_string_pretty(meta)?)?;
    Ok(())
}

pub fn list(root: &Path) -> Vec<Meta> {
    let mut out: Vec<Meta> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|id| load(root, &id).ok())
        .collect();
    // Newest first, by when each took place; a folder's name stays as it was
    // made even when that time is changed later.
    out.sort_by(|a, b| (&b.started_at, &b.id).cmp(&(&a.started_at, &a.id)));
    out
}

pub fn read_text(root: &Path, id: &str, file: &str) -> String {
    dir(root, id).ok().and_then(|d| std::fs::read_to_string(d.join(file)).ok()).unwrap_or_default()
}

/// Said of a recording whose processing was cut short by the app closing.
pub const INTERRUPTED: &str = "The app closed before this recording finished processing.";

/// After a crash or forced quit, meetings can be left mid-state. The audio is
/// still usable because the WAV header is rewritten every few seconds.
pub fn recover(root: &Path) {
    for mut m in list(root) {
        let fixed = match m.status.as_str() {
            "recording" => {
                let wav = root.join(&m.id).join(m.tracks.first().map(String::as_str).unwrap_or("mic.wav"));
                if m.sessions.is_empty() {
                    if let Ok(r) = hound::WavReader::open(wav) {
                        m.duration_secs = r.duration() as f64 / r.spec().sample_rate as f64;
                    }
                }
                Some("recorded")
            }
            "transcribing" | "summarizing" => Some("recorded"),
            _ => None,
        };
        if let Some(s) = fixed {
            m.status = s.into();
            m.warnings.retain(|w| w != INTERRUPTED);
            m.warnings.push(INTERRUPTED.into());
            let _ = save(root, &m);
        }
    }
}

/// Makes the folder for an entry that has no audio: a note typed by hand,
/// or text an assistant adds. An empty title gets `untitled`.
pub fn new_text(root: &Path, started: chrono::NaiveDateTime, title: &str, untitled: &str, note: bool) -> Result<Meta> {
    std::fs::create_dir_all(root)?;
    // Never reuse a folder: step a second on until the name is free.
    let mut when = started;
    let id = loop {
        let id = when.format("%Y-%m-%d_%H-%M-%S").to_string();
        if !root.join(&id).exists() {
            break id;
        }
        when += chrono::Duration::seconds(1);
    };
    let title = if title.trim().is_empty() { untitled.to_string() } else { title.trim().chars().take(160).collect() };
    let meta = Meta { id, title, started_at: started.format("%Y-%m-%dT%H:%M:%S").to_string(), status: "done".into(), note, ..Default::default() };
    save(root, &meta)?;
    Ok(meta)
}

/// Changes when a note or an imported recording is said to have taken place.
/// Its folder keeps its name; the times beside the transcript's lines, which
/// are counted from the start, move with it.
pub fn set_started(root: &Path, id: &str, when: chrono::NaiveDateTime) -> Result<Meta> {
    let mut meta = load(root, id)?;
    if !meta.movable() {
        anyhow::bail!("Only a note or an imported recording can have its date changed.");
    }
    if matches!(meta.status.as_str(), "recording" | "transcribing" | "summarizing") {
        anyhow::bail!("Wait until this has finished being processed.");
    }
    let started_at = when.format("%Y-%m-%dT%H:%M:%S").to_string();
    // A title that was only the date follows it.
    if crate::pipeline::is_default_title(&meta.title, &meta.started_at) {
        meta.title = crate::pipeline::default_title(&started_at);
    }
    meta.started_at = started_at;
    save(root, &meta)?;
    let d = dir(root, id)?;
    if let Some(segments) = std::fs::read_to_string(d.join("transcript.json")).ok().and_then(|t| serde_json::from_str::<Vec<crate::stt::Segment>>(&t).ok()) {
        std::fs::write(d.join("transcript.md"), crate::stt::to_markdown(&segments, crate::stt::Clock::of(&meta)))?;
    }
    Ok(meta)
}
