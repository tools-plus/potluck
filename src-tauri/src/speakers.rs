//! Tells the people on the other side of a call apart by voice. Each
//! stretch of their speech gets a voice fingerprint from a small local
//! model, and fingerprints that are alike are grouped into one speaker.

use std::{collections::BTreeMap, path::{Path, PathBuf}};

use anyhow::{anyhow, Result};
use pyannote_rs::EmbeddingExtractor;

use crate::{audio::RATE, stt::Segment};

const MODEL_FILE: &str = "wespeaker_en_voxceleb_CAM++.onnx";
const MODEL_URL: &str = "https://github.com/thewh1teagle/pyannote-rs/releases/download/v0.1.0/wespeaker_en_voxceleb_CAM++.onnx";
/// Fingerprints from less speech than this are not reliable.
const MIN_SPEECH: usize = RATE as usize * 3 / 2;
/// A voice heard for less than this in total is not listed as a person of
/// its own: it is usually a misjudged clip, music or a noise.
const MIN_TOTAL_SECS: f64 = 5.0;
const MAX_SPEECH: usize = RATE as usize * 12;
/// Cosine similarity above which two fingerprints are the same person.
/// Measured on real recordings: same voice 0.45-0.85, different under 0.35.
const SAME: f32 = 0.38;
const MAX_SPEAKERS: usize = 10;
const LONG_CLIP: usize = RATE as usize * 3;
const CLEARLY_OTHER: f32 = 0.15;

/// Downloads the voice model (29 MB) the first time it is needed.
pub async fn ensure_model(http: &reqwest::Client, models_dir: &Path) -> Result<PathBuf> {
    let dest = models_dir.join(MODEL_FILE);
    if dest.exists() {
        return Ok(dest);
    }
    tokio::fs::create_dir_all(models_dir).await?;
    let bytes = http.get(MODEL_URL).send().await?.error_for_status()?.bytes().await?;
    if bytes.len() < 1_000_000 {
        return Err(anyhow!("the voice model download was incomplete"));
    }
    let part = models_dir.join(format!("{MODEL_FILE}.part"));
    tokio::fs::write(&part, &bytes).await?;
    tokio::fs::rename(&part, &dest).await?;
    Ok(dest)
}

/// The clip without the silence at its two ends, and how much of it is
/// speech. Pauses inside are kept: cutting them out spoils the fingerprint.
fn speech_only(clip: &[i16]) -> (&[i16], usize) {
    const FRAME: usize = RATE as usize * 30 / 1000;
    let rms = |f: &[i16]| (f.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / f.len() as f64).sqrt();
    let levels: Vec<f64> = clip.chunks_exact(FRAME).map(rms).collect();
    let mut sorted = levels.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let Some(loud) = sorted.get(sorted.len() * 9 / 10) else { return (&[], 0) };
    let floor = (loud * 0.1).max(60.0);
    let active: Vec<usize> = levels.iter().enumerate().filter(|(_, l)| **l > floor).map(|(i, _)| i).collect();
    let (Some(first), Some(last)) = (active.first(), active.last()) else { return (&[], 0) };
    let from = first * FRAME;
    let to = ((last + 1) * FRAME).min(from + MAX_SPEECH);
    (&clip[from..to], active.len() * FRAME)
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter_mut().for_each(|x| *x /= norm);
    v
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    dot / (a.iter().map(|x| x * x).sum::<f32>().sqrt() * b.iter().map(|x| x * x).sum::<f32>().sqrt()).max(1e-9)
}

pub struct Speakers {
    extractor: EmbeddingExtractor,
    /// One running sum of fingerprints per person, in order of appearance.
    voices: Vec<Vec<f32>>,
    last: Option<usize>,
}

impl Speakers {
    pub fn open(model: &Path) -> Result<Self> {
        let extractor = EmbeddingExtractor::new(model).map_err(|e| anyhow!("loading the voice model: {e}"))?;
        Ok(Self { extractor, voices: Vec::new(), last: None })
    }

    fn fingerprint(&mut self, clip: &[i16]) -> Option<(Vec<f32>, usize)> {
        let (voiced, speech) = speech_only(clip);
        if speech < MIN_SPEECH {
            return None;
        }
        // The model is only steady on clips that are a whole number of
        // 2-second blocks (it pools over fixed windows), so the clip is
        // repeated from its start to fill the last block.
        const BLOCK: usize = RATE as usize * 2;
        let filled: Vec<i16> = voiced.iter().copied().cycle().take(voiced.len().div_ceil(BLOCK) * BLOCK).collect();
        let v: Vec<f32> = self.extractor.compute(&filled).ok()?.collect();
        (!v.is_empty() && v.iter().all(|x| x.is_finite())).then(|| (unit(v), speech))
    }

    fn nearest(&self, v: &[f32]) -> Option<(usize, f32)> {
        self.voices.iter().enumerate().map(|(i, c)| (i, cosine(v, c))).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Which person (0, 1, 2, ... in order of first appearance) is speaking
    /// in `clip`. Clips too short to judge go to whoever spoke last.
    pub fn who(&mut self, clip: &[i16]) -> usize {
        let Some((v, speech)) = self.fingerprint(clip) else {
            return self.last.unwrap_or(0);
        };
        let nearest = self.nearest(&v);
        let score = nearest.map(|n| n.1).unwrap_or(-1.0);
        // A short clip gives a rough fingerprint, so it has to be clearly
        // unlike everyone heard so far to count as somebody new.
        let is_new = self.voices.is_empty() || speech >= LONG_CLIP || (speech >= RATE as usize * 2 && score < CLEARLY_OTHER);
        let found = match nearest {
            Some((i, _)) if score >= SAME => {
                self.voices[i].iter_mut().zip(&v).for_each(|(c, x)| *c += x);
                i
            }
            _ if is_new && self.voices.len() < MAX_SPEAKERS => {
                self.voices.push(v);
                self.voices.len() - 1
            }
            _ => self.last.or(nearest.map(|n| n.0)).unwrap_or(0),
        };
        self.last = Some(found);
        found
    }

    /// Labels segments whose audio is in `samples`, which starts `base`
    /// samples into the recording.
    pub fn label(&mut self, segments: &mut [Segment], samples: &[i16], base: u64) {
        for seg in segments {
            let from = ((seg.start * RATE as f64) as u64).saturating_sub(base) as usize;
            let to = (((seg.end * RATE as f64) as u64).saturating_sub(base) as usize).min(samples.len());
            let clip = if from < to { &samples[from..to] } else { &[][..] };
            seg.speaker = name(self.who(clip));
        }
    }
}

pub fn name(index: usize) -> String {
    format!("Speaker {}", index + 1)
}

/// A voice the user has given a name, kept on this computer so the same
/// person is recognised in later meetings.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Known {
    pub name: String,
    /// Sum of this person's fingerprints from every meeting they were named in.
    pub sum: Vec<f32>,
}

/// Similarity between a meeting's voice and a remembered one to call it a match.
const KNOWN_SAME: f32 = 0.42;

pub fn load_known(path: &Path) -> Vec<Known> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_known(path: &Path, known: &[Known]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string(known)?)?;
    Ok(())
}

/// Adds a fingerprint to the remembered voice called `name`, or starts one.
pub fn remember(known: &mut Vec<Known>, name: &str, fingerprint: &[f32]) {
    match known.iter_mut().find(|k| k.name.eq_ignore_ascii_case(name) && k.sum.len() == fingerprint.len()) {
        Some(k) => k.sum.iter_mut().zip(fingerprint).for_each(|(s, x)| *s += x),
        None => known.push(Known { name: name.to_string(), sum: fingerprint.to_vec() }),
    }
}

/// The fingerprint of each speaker shown in a meeting, by the name shown.
pub type Fingerprints = std::collections::BTreeMap<String, Vec<f32>>;

/// Final pass over the other side's labels, run on the whole transcript:
/// voices heard only briefly are folded into whoever spoke next to them,
/// voices that match a remembered one get that person's name, the rest are
/// numbered in order of appearance, and a single unnamed voice is shown as
/// "Others", since there is nobody to tell apart.
///
/// `taken` holds the names already used earlier in a recording that is being
/// continued: a new voice then gets the next free number, so it is not
/// mistaken for somebody from the earlier part.
pub fn finish(segments: &mut [Segment], me: &str, voices: Option<&Speakers>, known: &[Known], taken: &[String]) -> Fingerprints {
    let theirs: Vec<usize> = (0..segments.len()).filter(|i| segments[*i].speaker != me).collect();
    let mut total: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for i in &theirs {
        *total.entry(segments[*i].speaker.clone()).or_default() += segments[*i].end - segments[*i].start;
    }
    let lasting = |name: &str| total.get(name).copied().unwrap_or(0.0) >= MIN_TOTAL_SECS;
    let mut order: Vec<String> = Vec::new();
    for (n, i) in theirs.iter().enumerate() {
        if !lasting(&segments[*i].speaker) {
            let neighbour = theirs[..n].iter().rev().chain(theirs[n + 1..].iter()).map(|j| segments[*j].speaker.clone()).find(|s| lasting(s));
            if let Some(neighbour) = neighbour {
                segments[*i].speaker = neighbour;
            }
        }
        if !order.contains(&segments[*i].speaker) {
            order.push(segments[*i].speaker.clone());
        }
    }
    let centroid = |raw: &str| -> Option<Vec<f32>> {
        let index = raw.strip_prefix("Speaker ")?.parse::<usize>().ok()?.checked_sub(1)?;
        voices?.voices.get(index).map(|sum| unit(sum.clone()))
    };
    let mut prints = Fingerprints::new();
    let mut shown: Vec<String> = Vec::new();
    let mut unnamed = 0;
    for raw in &order {
        let print = centroid(raw);
        let matched = print.as_ref().and_then(|p| {
            known
                .iter()
                .filter(|k| k.sum.len() == p.len())
                .map(|k| (k, cosine(p, &k.sum)))
                .filter(|(_, score)| *score >= KNOWN_SAME)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(k, _)| k.name.clone())
        });
        let label = matched.unwrap_or_else(|| {
            if print.is_some() && !taken.is_empty() {
                return (0..).map(name).find(|n| !taken.contains(n) && !shown.contains(n)).unwrap_or_default();
            }
            unnamed += 1;
            if order.len() == 1 { "Others".into() } else { name(unnamed - 1) }
        });
        if let Some(print) = print {
            match prints.get_mut(&label) {
                Some(sum) => sum.iter_mut().zip(&print).for_each(|(s, x)| *s += x),
                None => {
                    prints.insert(label.clone(), print);
                }
            }
        }
        shown.push(label);
    }
    for i in theirs {
        if let Some(position) = order.iter().position(|s| *s == segments[i].speaker) {
            segments[i].speaker = shown[position].clone();
        }
    }
    prints
}

/// For a recording that is being continued: the voices of its earlier
/// parts, to be recognised again ahead of the remembered ones, and the
/// names those parts already use.
pub fn carry(prints: &Fingerprints, earlier: &[Segment], me: &str, known: &[Known]) -> (Vec<Known>, Vec<String>) {
    let mut all: Vec<Known> = prints.iter().map(|(name, sum)| Known { name: name.clone(), sum: sum.clone() }).collect();
    all.extend(known.iter().filter(|k| !prints.contains_key(&k.name)).cloned());
    let mut taken: Vec<String> = earlier.iter().filter(|s| s.speaker != me).map(|s| s.speaker.clone()).collect();
    taken.sort();
    taken.dedup();
    (all, taken)
}

/// Adds a later part's fingerprints to the recording's.
pub fn merge(into: &mut Fingerprints, new: Fingerprints) {
    for (name, print) in new {
        match into.get_mut(&name) {
            Some(sum) if sum.len() == print.len() => sum.iter_mut().zip(&print).for_each(|(s, x)| *s += x),
            _ => {
                into.insert(name, print);
            }
        }
    }
}

pub fn load_prints(dir: &Path) -> Fingerprints {
    std::fs::read_to_string(dir.join("voices.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_prints(dir: &Path, prints: &Fingerprints) -> Result<()> {
    std::fs::write(dir.join("voices.json"), serde_json::to_string(prints)?)?;
    Ok(())
}

/// A name safe to put in the transcript's "**[time] Name:**" lines.
pub fn clean_name(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control() && !"*:[]`<>".contains(*c)).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect()
}

/// Renames a speaker throughout one meeting's segments and saved
/// fingerprints. Returns the fingerprint now filed under the new name.
pub fn rename(segments: &mut [Segment], prints: &mut Fingerprints, from: &str, to: &str) -> Option<Vec<f32>> {
    segments.iter_mut().filter(|s| s.speaker == from).for_each(|s| s.speaker = to.to_string());
    let moved = prints.remove(from)?;
    match prints.get_mut(to) {
        Some(sum) => sum.iter_mut().zip(&moved).for_each(|(s, x)| *s += x),
        None => {
            prints.insert(to.to_string(), moved.clone());
        }
    }
    Some(moved)
}

/// Added to the notes instructions when the transcript has numbered
/// speakers, so the model also reports the names it worked out.
pub const NAMES_REQUEST: &str = "\n\nAfter the notes, add one last line in exactly this form, giving the real name of each \
\"Speaker N\" label, only where what is said in the conversation makes that person's name certain:\n\
SPEAKERS: {\"Speaker 1\": \"Asha\"}\n\
Leave out any speaker whose name is not certain, and write SPEAKERS: {} if none is. Never guess a name.";

/// The part of a reply still being written that is notes: the names line,
/// or the start of one, is left out.
pub fn draft(so_far: &str) -> &str {
    if let Some(at) = so_far.rfind("SPEAKERS:") {
        return so_far[..at].trim_end();
    }
    let start = so_far.rfind('\n').map_or(0, |i| i + 1);
    let last = so_far[start..].trim();
    if !last.is_empty() && "SPEAKERS:".starts_with(last) {
        return so_far[..start].trim_end();
    }
    so_far
}

/// Splits the model's reply into the notes and the names line, if any.
pub fn split_names(reply: &str) -> (String, BTreeMap<String, String>) {
    let Some(at) = reply.rfind("SPEAKERS:") else {
        return (reply.trim().to_string(), BTreeMap::new());
    };
    let tail = &reply[at + "SPEAKERS:".len()..];
    let names = match (tail.find('{'), tail.find('}')) {
        (Some(a), Some(b)) if a < b => serde_json::from_str(&tail[a..=b]).unwrap_or_default(),
        _ => BTreeMap::new(),
    };
    (reply[..at].trim().trim_end_matches("```").trim().to_string(), names)
}

/// The renames worth applying from the names the model reported: only
/// numbered speakers that are in the meeting, to a name nobody in it has.
pub fn sure_names(present: &[String], names: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (from, to) in names {
        let to = clean_name(to);
        let taken = present.iter().any(|p| p.eq_ignore_ascii_case(&to)) || names.iter().filter(|(_, n)| clean_name(n).eq_ignore_ascii_case(&to)).count() > 1;
        if from.starts_with("Speaker ") && present.contains(from) && !to.is_empty() && to.chars().count() <= 40 && !to.to_lowercase().starts_with("speaker") && !taken {
            out.push((from.clone(), to));
        }
    }
    // "Speaker 10" before "Speaker 1", so replacing text never cuts a label short.
    out.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    out
}

/// Opens the voice model, downloading it first if needed. None (with the
/// reason) when separation is off or the model cannot be had.
pub async fn open_if_enabled(enabled: bool, http: &reqwest::Client, models_dir: &Path) -> (Option<Speakers>, Option<String>) {
    if !enabled {
        return (None, None);
    }
    let opened = match ensure_model(http, models_dir).await {
        Ok(path) => Speakers::open(&path),
        Err(e) => Err(e),
    };
    match opened {
        Ok(s) => (Some(s), None),
        Err(e) => (None, Some(format!("The other participants are not told apart in this recording: {e:#}"))),
    }
}
