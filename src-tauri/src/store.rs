//! Meetings live as plain folders: `<output_dir>/<id>/{meta.json, mic.wav,
//! system.wav, transcript.md, transcript.json, notes.md}`.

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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pauses: Vec<Pause>,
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
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

pub fn read_text(root: &Path, id: &str, file: &str) -> String {
    dir(root, id).ok().and_then(|d| std::fs::read_to_string(d.join(file)).ok()).unwrap_or_default()
}

/// After a crash or forced quit, meetings can be left mid-state. The audio is
/// still usable because the WAV header is rewritten every few seconds.
pub fn recover(root: &Path) {
    for mut m in list(root) {
        let fixed = match m.status.as_str() {
            "recording" => {
                let wav = root.join(&m.id).join(m.tracks.first().map(String::as_str).unwrap_or("mic.wav"));
                if let Ok(r) = hound::WavReader::open(wav) {
                    m.duration_secs = r.duration() as f64 / r.spec().sample_rate as f64;
                }
                Some("recorded")
            }
            "transcribing" | "summarizing" => Some("recorded"),
            _ => None,
        };
        if let Some(s) = fixed {
            m.status = s.into();
            m.warnings.push("The app closed before this recording finished processing.".into());
            let _ = save(root, &m);
        }
    }
}
