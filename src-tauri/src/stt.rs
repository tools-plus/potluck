//! Speech to text. Local whisper.cpp, Parakeet or TinyASR, an OpenAI-compatible
//! `/audio/transcriptions` endpoint, an audio-capable chat model
//! (OpenRouter and similar), or Google Gemini.

use std::{
    fs::File,
    io::{BufReader, Cursor},
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{anyhow, Context, Result};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::json;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{audio::RATE, config::SttConfig, llm, parakeet::{self, Parakeet}, tiny::{self, Tiny}};

pub const PARAKEET: &str = "parakeet-v3";

/// (id, file name on Hugging Face, label, approximate size in MB). For
/// Parakeet and TinyASR the name is the folder their files are kept in.
/// TinyASR is one entry for many small models: see `tiny::PACKS`.
pub const MODELS: &[(&str, &str, &str, u32)] = &[
    ("tiny", "ggml-tiny.bin", "Tiny: fastest, rough", 75),
    ("base", "ggml-base.bin", "Base: fast, basic accuracy", 142),
    ("small", "ggml-small.bin", "Small: good for PCs without a GPU", 466),
    ("medium", "ggml-medium.bin", "Medium", 1500),
    ("large-v3-turbo-q5", "ggml-large-v3-turbo-q5_0.bin", "Large v3 Turbo, compressed (recommended)", 547),
    ("large-v3-turbo", "ggml-large-v3-turbo.bin", "Large v3 Turbo", 1600),
    ("large-v3", "ggml-large-v3.bin", "Large v3: most accurate, slowest", 3100),
    (PARAKEET, parakeet::FOLDER, "Parakeet v3: fast without a graphics card", 660),
    (tiny::ID, tiny::FOLDER, "TinyASR: small and fast, one model for each language you speak", 40),
];
const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

const PROMPT: &str = "Transcribe this audio verbatim. Output only the spoken words, with no commentary, \
timestamps or speaker labels. If there is no speech, output nothing.";

#[derive(Serialize, Deserialize, Clone)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub speaker: String,
    pub text: String,
}

pub fn model_path(models_dir: &Path, id: &str) -> Option<PathBuf> {
    MODELS.iter().find(|m| m.0 == id).map(|m| models_dir.join(m.1))
}

/// Every file a model needs: where it comes from, where it is kept, and
/// the size of the download where that is known. Which files TinyASR needs
/// depends on the languages spoken; the others take no notice of them.
fn model_files(models_dir: &Path, id: &str, language: &str) -> Option<Vec<(String, PathBuf, u64)>> {
    let path = model_path(models_dir, id)?;
    Some(if id == tiny::ID {
        tiny::downloads(language).into_iter().map(|(url, name, bytes)| (url, path.join(name), bytes)).collect()
    } else if id == PARAKEET {
        parakeet::FILES.iter().map(|(f, bytes)| (format!("{}/{f}", parakeet::URL), path.join(f), *bytes)).collect()
    } else {
        let file = path.file_name()?.to_string_lossy().to_string();
        vec![(format!("{MODEL_URL}/{file}"), path, 0)]
    })
}

/// Whether a model is ready to transcribe speech in these languages.
pub fn downloaded(models_dir: &Path, id: &str, language: &str) -> bool {
    model_files(models_dir, id, language).is_some_and(|files| files.iter().all(|f| f.1.exists()))
}

/// The size of what is still to download, in bytes: for TinyASR, which
/// keeps the models it already has.
pub fn to_download(models_dir: &Path, id: &str, language: &str) -> u64 {
    model_files(models_dir, id, language).map(|files| files.iter().filter(|f| !f.1.exists()).map(|f| f.2).sum()).unwrap_or(0)
}

/// Whisper models to stand in for one that does not know a language, best
/// first.
const STAND_INS: &[&str] = &["large-v3-turbo-q5", "large-v3-turbo", "large-v3", "medium", "small", "base", "tiny"];
pub const STOOD_IN: &str = "Transcribed with ";

/// A model's name as Settings shows it, without the advice after it.
pub fn model_name(id: &str) -> String {
    let label = MODELS.iter().find(|m| m.0 == id).map(|m| m.2).unwrap_or(id);
    let short = label.split([':', '(']).next().unwrap_or(label).trim();
    if id == PARAKEET || id == tiny::ID { short.to_string() } else { format!("Whisper {short}") }
}

/// The codes in a language setting that a model does not know. Whisper
/// knows them all.
pub fn unknown_languages(id: &str, setting: &str) -> Vec<String> {
    match id {
        tiny::ID => tiny::unknown_languages(setting),
        PARAKEET => parakeet::unknown_languages(setting),
        _ => Vec::new(),
    }
}

/// The model to use for a language: the chosen one when it knows the
/// language, otherwise the best downloaded model that does.
pub fn model_for(models_dir: &Path, chosen: &str, language: &str) -> Result<String> {
    let unknown = unknown_languages(chosen, language);
    if unknown.is_empty() {
        return Ok(chosen.to_string());
    }
    STAND_INS.iter().find(|id| downloaded(models_dir, id, language)).map(|id| id.to_string()).ok_or_else(|| {
        anyhow!(
            "{} cannot transcribe \"{}\", and no Whisper model is downloaded. Download one in Settings, on the Transcript tab; it will be used for this language.",
            model_name(chosen),
            unknown.join(", ")
        )
    })
}

/// Deletes a downloaded model, dropping it from memory first.
pub fn delete_model(models_dir: &Path, id: &str) -> Result<()> {
    let path = model_path(models_dir, id).ok_or_else(|| anyhow!("unknown model {id}"))?;
    {
        let mut loaded = LOADED.lock().unwrap();
        if loaded.as_ref().is_some_and(|e| e.0.starts_with(&path)) {
            *loaded = None;
        }
    }
    if path.is_dir() {
        std::fs::remove_dir_all(&path)?;
    } else if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

/// Downloads what a model still lacks. `language` is the Spoken language
/// setting, which decides the files TinyASR needs.
pub async fn download_model(models_dir: &Path, id: &str, language: &str, progress: impl Fn(u64, u64)) -> Result<()> {
    let files = model_files(models_dir, id, language).ok_or_else(|| anyhow!("unknown model {id}"))?;
    // A model in several files reports progress against their known sizes.
    let known: u64 = files.iter().map(|f| f.2).sum();
    // One connection for every file. A server has several addresses, and one
    // that cannot be reached is given up on quickly so the next is tried.
    let http = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(12)).build()?;
    let (mut done, mut last) = (0u64, 0u64);
    for (url, dest, bytes) in files {
        if dest.exists() && known > 0 {
            done += bytes;
            continue;
        }
        tokio::fs::create_dir_all(dest.parent().unwrap_or(models_dir)).await?;
        let part = dest.with_extension("part");
        let packed = url.ends_with(".gz");
        let mut resp = http.get(url).send().await?.error_for_status()?;
        let size = resp.content_length().unwrap_or(0);
        let total = if known > 0 { known } else { size };
        let mut out = tokio::fs::File::create(&part).await?;
        let mut got = 0u64;
        while let Some(chunk) = resp.chunk().await? {
            tokio::io::AsyncWriteExt::write_all(&mut out, &chunk).await?;
            got += chunk.len() as u64;
            done += chunk.len() as u64;
            if done - last > 2_000_000 {
                last = done;
                progress(done, total.max(done));
            }
        }
        tokio::io::AsyncWriteExt::flush(&mut out).await?;
        drop(out);
        if size > 0 && got != size {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(anyhow!("download was cut short ({got} of {size} bytes)"));
        }
        if packed {
            let (from, to) = (part.clone(), dest.with_extension("unpacked"));
            let unpacked = tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf> {
                std::io::copy(&mut flate2::read::GzDecoder::new(BufReader::new(File::open(&from)?)), &mut File::create(&to)?)?;
                Ok(to)
            })
            .await?
            .context("the downloaded model could not be unpacked")?;
            tokio::fs::remove_file(&part).await?;
            tokio::fs::rename(&unpacked, &dest).await?;
        } else {
            tokio::fs::rename(&part, &dest).await?;
        }
    }
    progress(done, done);
    Ok(())
}

const FRAME: usize = RATE as usize * 30 / 1000;
/// Pauses longer than this are cut out before transcription.
const KEEP_SILENCE_FRAMES: usize = 33;
const PREROLL_FRAMES: usize = 10;

fn energy(s: &[i16]) -> f64 {
    s.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / s.len().max(1) as f64
}

fn open_wav(path: &Path) -> Result<hound::WavReader<BufReader<File>>> {
    let reader = hound::WavReader::open(path).with_context(|| format!("opening {}", path.display()))?;
    let spec = reader.spec();
    if spec.sample_rate != RATE || spec.channels != 1 || spec.bits_per_sample != 16 {
        return Err(anyhow!("{} is not a 16 kHz mono 16-bit recording", path.display()));
    }
    Ok(reader)
}

/// Decides how loud a 30 ms frame must be to count as sound: a little above
/// the background noise of everything heard on that track so far.
pub struct Gate {
    hist: [u64; 100],
}

impl Gate {
    pub fn new() -> Self {
        Self { hist: [0; 100] }
    }

    fn feed(&mut self, samples: &[i16]) {
        for frame in samples.chunks(FRAME) {
            let rms = energy(frame).sqrt() / 32768.0;
            if rms > 0.0 {
                let db = (20.0 * rms.log10()).clamp(-99.0, 0.0);
                self.hist[(-db) as usize] += 1;
            }
        }
    }

    pub fn threshold(&self) -> f64 {
        let total: u64 = self.hist.iter().sum();
        let mut floor = 0.0015;
        let mut seen = 0;
        for db in (0..100).rev() {
            seen += self.hist[db];
            if total > 0 && seen * 10 >= total {
                floor = 10f64.powf(-(db as f64) / 20.0);
                break;
            }
        }
        let rms = (floor * 3.0).clamp(0.0015, 0.02);
        (rms * 32768.0).powi(2)
    }
}

fn speech_threshold(path: &Path) -> Result<f64> {
    let mut reader = open_wav(path)?;
    let mut gate = Gate::new();
    let mut block = Vec::with_capacity(FRAME * 100);
    loop {
        block.clear();
        block.extend(reader.samples::<i16>().take(FRAME * 100).filter_map(|s| s.ok()));
        if block.is_empty() {
            break;
        }
        gate.feed(&block);
    }
    Ok(gate.threshold())
}

/// True when the buffer holds enough sound to be worth a model run.
pub fn has_sound(buf: &[i16], threshold: f64) -> bool {
    buf.chunks_exact(FRAME).filter(|f| energy(f) > threshold).count() >= 8
}

pub enum LiveCut {
    /// Not enough audio yet.
    Wait,
    /// Only silence so far: discard this many samples without transcribing.
    Skip(usize),
    /// Transcribe this many samples now.
    Take(usize),
}

/// Decides when buffered live audio is ready: as soon as the speaker pauses
/// (so text appears within a few seconds), or at `max` samples if they do
/// not pause.
pub fn live_cut(buf: &[i16], threshold: f64, max: usize) -> LiveCut {
    const PAUSE_FRAMES: usize = 20; // 0.6 s
    let frames: Vec<bool> = buf.chunks_exact(FRAME).map(|f| energy(f) > threshold).collect();
    let Some(first) = frames.iter().position(|a| *a) else {
        let keep = FRAME * PREROLL_FRAMES;
        return if buf.len() > RATE as usize * 2 { LiveCut::Skip(buf.len() - keep) } else { LiveCut::Wait };
    };
    let (mut run, mut cut) = (0, None);
    for (i, active) in frames.iter().enumerate().skip(first) {
        if *active {
            run = 0;
        } else {
            run += 1;
            if run == PAUSE_FRAMES {
                cut = Some((i + 1 - PAUSE_FRAMES / 2) * FRAME);
            }
        }
    }
    match cut {
        Some(c) => LiveCut::Take(c.min(max)),
        None if buf.len() >= max => LiveCut::Take(quiet_cut(&buf[..max])),
        None => LiveCut::Wait,
    }
}

/// Where to end a live chunk: the quietest moment in its second half, so a
/// sentence is rarely split between two chunks.
pub fn quiet_cut(s: &[i16]) -> usize {
    let win = RATE as usize * 4 / 10;
    let step = RATE as usize / 10;
    let mut best = (f64::MAX, s.len());
    let mut i = s.len() / 2;
    while i + win <= s.len() {
        let e = energy(&s[i..i + win]);
        if e < best.0 {
            best = (e, i + win / 2);
        }
        i += step;
    }
    best.1
}

/// A stretch of audio with the long silences removed, and the points where
/// its timeline jumps relative to the original recording.
struct Piece {
    samples: Vec<i16>,
    anchors: Vec<(usize, u64)>,
    active: usize,
}

impl Piece {
    fn new() -> Self {
        Self { samples: Vec::new(), anchors: Vec::new(), active: 0 }
    }
    /// Converts a time inside the piece to a time in the recording.
    fn original_secs(&self, t: f64) -> f64 {
        let p = (t.max(0.0) * RATE as f64) as usize;
        let (piece_pos, orig) = self.anchors.iter().rev().find(|a| a.0 <= p).or(self.anchors.first()).copied().unwrap_or((0, 0));
        (orig as f64 + p.saturating_sub(piece_pos) as f64) / RATE as f64
    }
}

/// Reads a recording frame by frame and yields pieces of at most `max_len`
/// samples, so memory use stays flat however long the meeting was.
struct Pieces {
    source: Box<dyn Iterator<Item = i16> + Send>,
    threshold: f64,
    max_len: usize,
    gap_break: Option<usize>,
    pos: u64,
    total: u64,
    cur: Piece,
    silence_run: usize,
    preroll: std::collections::VecDeque<i16>,
}

impl Pieces {
    fn open(path: &Path, max_secs: usize, gap_break_secs: Option<usize>) -> Result<Self> {
        let threshold = speech_threshold(path)?;
        let reader = open_wav(path)?;
        let total = reader.duration() as u64;
        let source = Box::new(reader.into_samples::<i16>().filter_map(|s| s.ok()));
        Ok(Self::new(source, 0, total, threshold, max_secs, gap_break_secs))
    }

    /// `base` is where `source` starts in the recording, in samples.
    fn new(
        source: Box<dyn Iterator<Item = i16> + Send>,
        base: u64,
        total: u64,
        threshold: f64,
        max_secs: usize,
        gap_break_secs: Option<usize>,
    ) -> Self {
        Self {
            source,
            threshold,
            max_len: max_secs * RATE as usize,
            gap_break: gap_break_secs.map(|s| s * 1000 / 30),
            pos: base,
            total,
            cur: Piece::new(),
            silence_run: usize::MAX / 2,
            preroll: Default::default(),
        }
    }

    fn flush(&mut self) -> Option<Piece> {
        let piece = std::mem::replace(&mut self.cur, Piece::new());
        self.silence_run = usize::MAX / 2;
        self.preroll.clear();
        (piece.active >= 8).then_some(piece)
    }

    fn next(&mut self) -> Option<Piece> {
        let mut frame = Vec::with_capacity(FRAME);
        loop {
            frame.clear();
            frame.extend(self.source.by_ref().take(FRAME));
            if frame.is_empty() {
                return self.flush();
            }
            let frame_start = self.pos;
            self.pos += frame.len() as u64;
            let active = energy(&frame) > self.threshold;
            if active {
                if self.silence_run > KEEP_SILENCE_FRAMES {
                    // Resuming after removed silence: note where we are in
                    // the original and keep a little lead-in.
                    self.cur.anchors.push((self.cur.samples.len(), frame_start - self.preroll.len() as u64));
                    self.cur.samples.extend(self.preroll.drain(..));
                }
                self.cur.samples.extend_from_slice(&frame);
                self.cur.active += 1;
                self.silence_run = 0;
            } else {
                self.silence_run += 1;
                if self.silence_run <= KEEP_SILENCE_FRAMES {
                    self.cur.samples.extend_from_slice(&frame);
                } else {
                    self.preroll.extend(frame.iter().copied());
                    while self.preroll.len() > PREROLL_FRAMES * FRAME {
                        self.preroll.pop_front();
                    }
                }
            }
            let len = self.cur.samples.len();
            let at_pause = !active && self.silence_run >= 10 && self.silence_run < usize::MAX / 4;
            let full = len >= self.max_len || (len >= self.max_len * 8 / 10 && at_pause);
            let long_gap = len > 0 && self.gap_break.is_some_and(|g| self.silence_run == g);
            if full || long_gap {
                if let Some(p) = self.flush() {
                    return Some(p);
                }
            }
        }
    }
}

fn wav_bytes(samples: &[i16]) -> Result<Vec<u8>> {
    let mut buf = Cursor::new(Vec::with_capacity(samples.len() * 2 + 64));
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::new(&mut buf, spec)?;
    for s in samples {
        w.write_sample(*s)?;
    }
    w.finalize()?;
    Ok(buf.into_inner())
}

fn clean(text: &str) -> Option<String> {
    let t = text.trim();
    let noise = t.is_empty()
        || (t.starts_with('[') && t.ends_with(']'))
        || (t.starts_with('(') && t.ends_with(')'))
        || (t.starts_with('*') && t.ends_with('*'));
    (!noise).then(|| t.to_string())
}

/// Which language to transcribe in. Whisper writes its output in the
/// language it is told the audio is in, so a wrong guess of "English" for
/// Hindi speech comes out as an English translation. Guessing afresh for
/// every few seconds of audio makes that happen often (on music, on short
/// phrases), so the guesses of one track are pooled as the recording goes.
#[derive(Clone, Default)]
pub struct Language {
    /// Codes the user allows; empty means any language.
    allowed: Vec<String>,
    /// What has been heard so far on this track, per language, in seconds.
    heard: Arc<std::sync::Mutex<Vec<f32>>>,
    /// How much of each way of writing has been used in this recording, on
    /// every track: see `SAME_SPEECH`.
    written: Written,
    /// The one language TinyASR has settled on for this track.
    settled: Arc<std::sync::Mutex<Option<String>>>,
}

/// Languages that sound the same and differ in how they are written, each
/// with the range of characters it is written in. Spoken Hindi and Urdu
/// cannot be told apart by ear, so the model's guess flips between them and
/// one conversation comes out in two scripts. They are heard as one
/// language, written the way most of the recording has been so far.
const SAME_SPEECH: &[&[(&str, std::ops::RangeInclusive<char>)]] = &[&[("hi", '\u{0900}'..='\u{097F}'), ("ur", '\u{0600}'..='\u{06FF}')]];

/// Seconds heard of each language of `SAME_SPEECH`, by language code.
type Written = Arc<std::sync::Mutex<std::collections::HashMap<&'static str, f32>>>;

/// Longest history, in seconds, that a new chunk has to outweigh.
const LANGUAGE_MEMORY_SECS: f32 = 15.0;
/// How much a language counts for each place it is listed ahead of another.
const LISTED_FIRST_BOOST: f32 = 6.0;

impl Language {
    /// `setting` is "auto", one code ("hi") or several ("hi, en").
    pub fn new(setting: &str) -> Self {
        let allowed = setting
            .split(|c: char| c == ',' || c.is_whitespace())
            .map(|c| c.trim().to_lowercase())
            .filter(|c| !c.is_empty() && c != "auto" && whisper_rs::get_lang_id(c).is_some())
            .collect();
        Self { allowed, heard: Default::default(), written: Default::default(), settled: Default::default() }
    }

    /// Gives each language that sounds like another the likelihood of them
    /// all, and the others none. The one kept is the one this recording has
    /// been written in most, among those the user allows.
    fn pooled(&self, probs: &[f32], secs: f32, remember: bool) -> Vec<f32> {
        let mut probs = probs.to_vec();
        let mut written = self.written.lock().unwrap();
        for group in SAME_SPEECH {
            let ids: Vec<(&'static str, usize)> = group.iter().filter_map(|(code, _)| whisper_rs::get_lang_id(code).map(|i| (*code, i as usize))).filter(|(_, i)| *i < probs.len()).collect();
            let total: f32 = ids.iter().map(|(_, i)| probs[*i]).sum();
            if remember {
                ids.iter().for_each(|(code, i)| *written.entry(code).or_default() += probs[*i] * secs);
            }
            let so_far = |code: &str, i: usize| written.get(code).copied().unwrap_or(0.0) + if remember { 0.0 } else { probs[i] * secs };
            let open: Vec<&(&'static str, usize)> = ids.iter().filter(|(code, _)| self.allowed.is_empty() || self.allowed.iter().any(|a| a == code)).collect();
            let Some((_, keep)) = open.iter().max_by(|a, b| so_far(a.0, a.1).total_cmp(&so_far(b.0, b.1))) else { continue };
            ids.iter().for_each(|(_, i)| probs[*i] = if i == keep { total } else { 0.0 });
        }
        probs
    }

    /// Counts text already written for this recording, so a part added
    /// later carries on in the same script.
    fn read(&self, text: &str) {
        let mut written = self.written.lock().unwrap();
        for (code, range) in SAME_SPEECH.iter().flat_map(|g| g.iter()) {
            // About fifteen characters are spoken in a second.
            let secs = text.chars().filter(|c| range.contains(c)).count() as f32 / 15.0;
            if secs > 0.0 {
                *written.entry(code).or_default() += secs;
            }
        }
    }

    /// Whether every word of `setting` is "auto" or a language code.
    pub fn understood(setting: &str) -> bool {
        setting.split(|c: char| c == ',' || c.is_whitespace()).map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).all(|c| c == "auto" || whisper_rs::get_lang_id(&c).is_some())
    }

    /// The single language to tell a cloud service about, if there is one.
    pub fn only(&self) -> Option<&str> {
        (self.allowed.len() == 1).then(|| self.allowed[0].as_str())
    }

    /// Combines this chunk's per-language likelihoods with what was heard
    /// before and returns the language to use. `secs` is the chunk's length.
    pub fn decide(&self, probs: &[f32], secs: f32, remember: bool) -> Option<&'static str> {
        let probs = &self.pooled(probs, secs, remember)[..];
        let mut heard = self.heard.lock().unwrap();
        heard.resize(probs.len(), 0.0);
        let allowed: Vec<usize> = self.allowed.iter().filter_map(|c| whisper_rs::get_lang_id(c)).map(|i| i as usize).collect();
        // The model leans towards English: Hindi speech is often scored as
        // "70% English, 20% Hindi", where real English scores Hindi under 1%.
        // So among the user's languages, one listed earlier is favoured.
        let weight = |i: usize| match allowed.iter().position(|a| *a == i) {
            Some(place) => LISTED_FIRST_BOOST.powi((allowed.len() - 1 - place) as i32),
            None => 1.0,
        };
        let score = |i: usize| (probs[i] * secs + heard[i] * 0.5) * weight(i);
        let best = (0..probs.len()).filter(|i| allowed.is_empty() || allowed.contains(i)).max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
        if remember {
            heard.iter_mut().zip(probs).for_each(|(h, p)| *h += p * secs);
            let total: f32 = heard.iter().sum();
            if total > LANGUAGE_MEMORY_SECS {
                heard.iter_mut().for_each(|h| *h *= LANGUAGE_MEMORY_SECS / total);
            }
        }
        whisper_rs::get_lang_str(best as i32)
    }

    /// The language heard most so far, for text that is only tentative.
    fn leading(&self) -> Option<&'static str> {
        let heard = self.heard.lock().unwrap();
        let best = (0..heard.len()).max_by(|a, b| heard[*a].total_cmp(&heard[*b]))?;
        (heard[best] > 0.0).then(|| whisper_rs::get_lang_str(best as i32)).flatten()
    }
}

fn whisper_chunk(ctx: &WhisperContext, samples: &[i16], language: &Language, quick: bool) -> Result<Vec<(f64, f64, String)>> {
    let mut audio: Vec<f32> = samples.iter().map(|s| *s as f32 / 32768.0).collect();
    if audio.len() < RATE as usize * 11 / 10 {
        audio.resize(RATE as usize * 11 / 10, 0.0);
    }
    let mut state = ctx.create_state().map_err(|e| anyhow!("whisper: {e}"))?;
    // Quick mode is for text that will be replaced a moment later.
    let mut p = FullParams::new(if quick {
        SamplingStrategy::Greedy { best_of: 1 }
    } else {
        SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 }
    });
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let chosen: Option<&str> = match language.only() {
        Some(one) => Some(one),
        // Tentative text reuses the language already settled on.
        None if quick && language.leading().is_some() => language.leading(),
        None => {
            let secs = samples.len() as f32 / RATE as f32;
            state.pcm_to_mel(&audio, threads).ok().and_then(|_| state.lang_detect(0, threads).ok()).and_then(|(_, probs)| language.decide(&probs, secs, !quick))
        }
    };
    p.set_language(chosen);
    p.set_translate(false);
    p.set_n_threads(threads as i32);
    if quick {
        // Only look at as much audio as there is (plus a margin) instead of
        // a full 30-second window: several times faster for short phrases.
        let frames = (audio.len() as f64 / RATE as f64 * 50.0) as i32 + 128;
        p.set_audio_ctx(frames.clamp(256, 1500));
        p.set_single_segment(true);
    }
    p.set_no_context(true);
    p.set_suppress_blank(true);
    p.set_print_special(false);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    state.full(p, &audio).map_err(|e| anyhow!("whisper: {e}"))?;
    let mut out = Vec::new();
    for seg in state.as_iter() {
        let text = seg.to_str_lossy().map_err(|e| anyhow!("whisper: {e}"))?.to_string();
        out.push((seg.start_timestamp() as f64 / 100.0, seg.end_timestamp() as f64 / 100.0, text));
    }
    Ok(out)
}

/// The loaded speech model is kept for a while so back-to-back meetings do
/// not pay the load time again, then released to give the memory back.
static LOADED: std::sync::Mutex<Option<(PathBuf, Engine, u64)>> = std::sync::Mutex::new(None);

/// A speech model loaded on this computer.
#[derive(Clone)]
enum Engine {
    Whisper(Arc<WhisperContext>),
    Parakeet(Arc<std::sync::Mutex<Parakeet>>),
    Tiny(Arc<std::sync::Mutex<Tiny>>),
}

fn tiny_chunk(model: &std::sync::Mutex<Tiny>, samples: &[i16], lang: &Language, quick: bool) -> Result<Vec<(f64, f64, String)>> {
    let mut last = lang.settled.lock().unwrap();
    model.lock().unwrap().transcribe(samples, &lang.allowed, &mut last, quick)
}

fn parakeet_chunk(model: &std::sync::Mutex<Parakeet>, samples: &[i16]) -> Result<Vec<(f64, f64, String)>> {
    model.lock().unwrap().transcribe(samples)
}
static USES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const KEEP_MODEL_SECS: u64 = 600;

fn release_model_later() {
    let stamp = USES.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    if let Some(entry) = LOADED.lock().unwrap().as_mut() {
        entry.2 = stamp;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(KEEP_MODEL_SECS)).await;
        let mut loaded = LOADED.lock().unwrap();
        if loaded.as_ref().is_some_and(|e| e.2 == stamp) {
            *loaded = None;
        }
    });
}

pub struct Transcriber {
    cfg: SttConfig,
    language: String,
    /// The language memory of each track ("Me", "Others").
    tracks: std::sync::Mutex<std::collections::HashMap<String, Language>>,
    /// What all the tracks share: which script the recording is written in.
    shared: Language,
    http: reqwest::Client,
    ctx: Option<Engine>,
    /// Set when another model stood in for the chosen one: what to tell the user.
    pub stood_in: Option<String>,
    /// For Potluck Cloud: where its requests go and what they are called.
    cloud: Option<crate::cloud::Ticket>,
}

/// An OpenAI-style transcription answer as (start, end, text): its timed
/// segments, or its whole text over all `secs` when it has none.
fn timed(v: &serde_json::Value, secs: f64) -> Vec<(f64, f64, String)> {
    match v["segments"].as_array().filter(|a| !a.is_empty()) {
        Some(segs) => segs
            .iter()
            .map(|s| (s["start"].as_f64().unwrap_or(0.0), s["end"].as_f64().unwrap_or(secs), s["text"].as_str().unwrap_or_default().to_string()))
            .collect(),
        None => vec![(0.0, secs, v["text"].as_str().unwrap_or_default().to_string())],
    }
}

impl Transcriber {
    pub async fn new(mut cfg: SttConfig, language: String, http: reqwest::Client, models_dir: &Path) -> Result<Self> {
        let mut stood_in = None;
        let ctx = if cfg.provider == "local" {
            let model = model_for(models_dir, &cfg.local_model, &language)?;
            if model != cfg.local_model {
                stood_in = Some(format!(
                    "{STOOD_IN}{}, because {} does not know \"{}\".",
                    model_name(&model),
                    model_name(&cfg.local_model),
                    unknown_languages(&cfg.local_model, &language).join(", ")
                ));
                cfg.local_model = model;
            }
            let is_parakeet = cfg.local_model == PARAKEET;
            let is_tiny = cfg.local_model == tiny::ID;
            let path = model_path(models_dir, &cfg.local_model).filter(|_| downloaded(models_dir, &cfg.local_model, &language)).ok_or_else(|| {
                if is_tiny {
                    let names: Vec<&str> = tiny::packs_for(&language).iter().map(|p| p.label).collect();
                    anyhow!("TinyASR does not have its model for {} yet. Open Settings, set Spoken language on the Transcript tab, and press Download model.", names.join("; "))
                } else {
                    anyhow!("The local speech model \"{}\" is not downloaded yet. Open Settings to download it.", cfg.local_model)
                }
            })?;
            // TinyASR is kept in memory by the models these languages use.
            let path = if is_tiny { path.join(tiny::packs_for(&language).iter().map(|p| p.stem).collect::<Vec<_>>().join("+")) } else { path };
            let spoken = language.clone();
            let cached = LOADED.lock().unwrap().as_ref().filter(|e| e.0 == path).map(|e| e.1.clone());
            let ctx = match cached {
                Some(ctx) => ctx,
                None => {
                    let load_path = path.clone();
                    let ctx = tauri::async_runtime::spawn_blocking(move || -> Result<Engine> {
                        Ok(if is_tiny {
                            Engine::Tiny(Arc::new(std::sync::Mutex::new(Tiny::load(load_path.parent().unwrap_or(&load_path), &spoken)?)))
                        } else if is_parakeet {
                            Engine::Parakeet(Arc::new(std::sync::Mutex::new(Parakeet::load(&load_path)?)))
                        } else {
                            Engine::Whisper(Arc::new(WhisperContext::new_with_params(&load_path, WhisperContextParameters::default())?))
                        })
                    })
                    .await?
                    .map_err(|e| anyhow!("loading the speech model failed: {e}"))?;
                    *LOADED.lock().unwrap() = Some((path, ctx.clone(), 0));
                    ctx
                }
            };
            Some(ctx)
        } else {
            // Potluck Cloud chooses its own model.
            if cfg.model.trim().is_empty() && cfg.provider != "cloud" {
                return Err(anyhow!("No transcription model is set. Choose one in Settings."));
            }
            None
        };
        let shared = Language::new(&language);
        Ok(Self { cfg, language, tracks: Default::default(), shared, http, ctx, stood_in, cloud: None })
    }

    /// Needed before anything is transcribed when the service is Potluck Cloud.
    pub fn with_cloud(mut self, ticket: crate::cloud::Ticket) -> Self {
        self.cloud = Some(ticket);
        self
    }

    /// (longest piece in seconds, break at pauses of this many seconds)
    fn piece_limits(&self) -> (usize, Option<usize>) {
        match self.cfg.provider.as_str() {
            // Parakeet's memory use grows quickly with the length of a piece.
            "local" if matches!(self.ctx, Some(Engine::Parakeet(_))) => (30, None),
            // These return text without timestamps, so shorter pieces that
            // end at pauses keep the speakers interleaved in the right order.
            "chat_audio" | "gemini" => (60, Some(6)),
            // OpenAI's newer transcribe models also return text only.
            "openai" if !self.cfg.model.to_lowercase().contains("whisper") => (60, Some(6)),
            _ => (300, None),
        }
    }

    /// Tells the transcriber what an earlier part of the recording says, so
    /// a part added to it is written in the same script.
    pub fn carry_on_from(&self, earlier: &[Segment]) {
        earlier.iter().for_each(|s| self.shared.read(&s.text));
    }

    /// The one language set by the user, if exactly one is.
    fn lang(&self) -> Option<String> {
        Language::new(&self.language).only().map(str::to_string)
    }

    fn track(&self, name: &str) -> Language {
        self.tracks.lock().unwrap().entry(name.to_string()).or_insert_with(|| Language { written: self.shared.written.clone(), ..Language::new(&self.language) }).clone()
    }

    fn prompt(&self) -> String {
        match self.lang() {
            Some(l) => format!("{PROMPT} The language code is \"{l}\"."),
            None => PROMPT.to_string(),
        }
    }

    async fn chunk(&self, samples: Vec<i16>, track: &str) -> Result<Vec<(f64, f64, String)>> {
        let secs = samples.len() as f64 / RATE as f64;
        let key = self.cfg.api_key.trim();
        let base = self.cfg.base_url.trim().trim_end_matches('/');
        let model = self.cfg.model.trim();
        match self.cfg.provider.as_str() {
            "local" => {
                let ctx = self.ctx.clone().ok_or_else(|| anyhow!("speech model not loaded"))?;
                let lang = self.track(track);
                tauri::async_runtime::spawn_blocking(move || match ctx {
                    Engine::Whisper(ctx) => whisper_chunk(&ctx, &samples, &lang, false),
                    Engine::Parakeet(model) => parakeet_chunk(&model, &samples),
                    Engine::Tiny(model) => tiny_chunk(&model, &samples, &lang, false),
                })
                .await?
            }
            "cloud" => {
                let ticket = self.cloud.as_ref().ok_or_else(|| anyhow!("Potluck Cloud is not signed in"))?;
                let v = crate::cloud::transcribe(&self.http, ticket, wav_bytes(&samples)?, self.lang()).await?;
                Ok(timed(&v, secs))
            }
            "gemini" => {
                let data = base64::engine::general_purpose::STANDARD.encode(wav_bytes(&samples)?);
                let url = format!("{}/models/{}:generateContent", llm::GEMINI_BASE, model.trim_start_matches("models/"));
                let body = json!({ "contents": [{ "role": "user", "parts": [
                    { "text": self.prompt() },
                    { "inline_data": { "mime_type": "audio/wav", "data": data } },
                ]}]});
                let resp = self.http.post(url).header("x-goog-api-key", key).json(&body).send().await?;
                let text = llm::gemini_text(&llm::check(resp).await?).unwrap_or_default();
                Ok(vec![(0.0, secs, text)])
            }
            "chat_audio" => {
                let data = base64::engine::general_purpose::STANDARD.encode(wav_bytes(&samples)?);
                let body = json!({ "model": model, "messages": [{ "role": "user", "content": [
                    { "type": "text", "text": self.prompt() },
                    { "type": "input_audio", "input_audio": { "data": data, "format": "wav" } },
                ]}]});
                let mut req = self.http.post(format!("{base}/chat/completions")).json(&body);
                if !key.is_empty() {
                    req = req.bearer_auth(key);
                }
                let text = llm::openai_text(&llm::check(req.send().await?).await?).unwrap_or_default();
                Ok(vec![(0.0, secs, text)])
            }
            _ => {
                let wav = wav_bytes(&samples)?;
                let mut last_err = None;
                // Whisper-style models return timed segments with
                // "verbose_json"; newer speech models only accept "json".
                for format in ["verbose_json", "json"] {
                    let part = reqwest::multipart::Part::bytes(wav.clone()).file_name("audio.wav").mime_str("audio/wav")?;
                    let mut form = reqwest::multipart::Form::new()
                        .part("file", part)
                        .text("model", model.to_string())
                        .text("response_format", format);
                    if let Some(l) = self.lang() {
                        form = form.text("language", l.to_string());
                    }
                    let mut req = self.http.post(format!("{base}/audio/transcriptions")).multipart(form);
                    if !key.is_empty() {
                        req = req.bearer_auth(key);
                    }
                    let resp = req.send().await.context("could not reach the transcription server")?;
                    let bad_request = resp.status() == reqwest::StatusCode::BAD_REQUEST;
                    if resp.status() == reqwest::StatusCode::NOT_FOUND {
                        return Err(anyhow!(
                            "The model \"{model}\" cannot transcribe recordings on this service (live and realtime models cannot). In Settings, press Load list under Transcription and pick one of the listed models."
                        ));
                    }
                    match llm::check(resp).await {
                        Ok(v) => return Ok(timed(&v, secs)),
                        Err(e) if bad_request && format == "verbose_json" => last_err = Some(e),
                        Err(e) => return Err(e),
                    }
                }
                Err(last_err.unwrap_or_else(|| anyhow!("transcription failed")))
            }
        }
    }

    async fn run(&self, pieces: &mut Pieces, speaker: &str, progress: impl Fn(f32)) -> Result<Vec<Segment>> {
        let total = pieces.total.max(1) as f32;
        let mut out = Vec::new();
        while let Some(mut piece) = pieces.next() {
            let samples = std::mem::take(&mut piece.samples);
            for (s, e, text) in self.chunk(samples, speaker).await? {
                if let Some(text) = clean(&text) {
                    out.push(Segment {
                        start: piece.original_secs(s),
                        end: piece.original_secs(e),
                        speaker: speaker.to_string(),
                        text,
                    });
                }
            }
            progress(pieces.pos as f32 / total);
        }
        Ok(out)
    }

    /// Transcribes one recorded track. `progress` receives 0.0..=1.0.
    pub async fn file(&self, path: &Path, speaker: &str, progress: impl Fn(f32)) -> Result<Vec<Segment>> {
        let (max_secs, gap) = self.piece_limits();
        let mut pieces = Pieces::open(path, max_secs, gap)?;
        let out = self.run(&mut pieces, speaker, &progress).await?;
        progress(1.0);
        self.finished();
        Ok(out)
    }

    /// Transcribes a chunk taken from a recording in progress. `base` is the
    /// chunk's position in the recording, in samples.
    pub async fn live_chunk(&self, samples: Vec<i16>, base: u64, gate: &mut Gate, speaker: &str) -> Result<Vec<Segment>> {
        gate.feed(&samples);
        let (max_secs, gap) = self.piece_limits();
        let total = base + samples.len() as u64;
        let mut pieces = Pieces::new(Box::new(samples.into_iter()), base, total, gate.threshold(), max_secs, gap);
        self.run(&mut pieces, speaker, |_| {}).await
    }

    /// Rolling partial text is only offered with the local model: it means
    /// a model run about every half second while someone is speaking.
    pub fn supports_partial(&self) -> bool {
        self.ctx.is_some()
    }

    /// A quick, tentative transcription of a phrase still being spoken.
    pub async fn partial(&self, samples: Vec<i16>, speaker: &str) -> Result<String> {
        let ctx = self.ctx.clone().ok_or_else(|| anyhow!("speech model not loaded"))?;
        let lang = self.track(speaker);
        let segs = tauri::async_runtime::spawn_blocking(move || match ctx {
            Engine::Whisper(ctx) => whisper_chunk(&ctx, &samples, &lang, true),
            Engine::Parakeet(model) => parakeet_chunk(&model, &samples),
            Engine::Tiny(model) => tiny_chunk(&model, &samples, &lang, true),
        })
        .await??;
        Ok(segs.iter().filter_map(|s| clean(&s.2)).collect::<Vec<_>>().join(" "))
    }

    /// Call when a batch of work is done so the model can be released later.
    pub fn finished(&self) {
        if self.ctx.is_some() {
            release_model_later();
        }
    }
}

fn norm(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Marks the words that belong to a phrase of three or more words found
/// word for word in `window`. Shared single words and pairs are ordinary
/// conversation ("by Friday"), so they are left alone.
fn shared_words(words: &[String], window: &[String]) -> Vec<bool> {
    let (n, m) = (words.len(), window.len());
    let mut marks = vec![false; n];
    // run[j]: length of the common phrase starting at words[i] and window[j].
    let mut next = vec![0usize; m + 1];
    for i in (0..n).rev() {
        let mut run = vec![0usize; m + 1];
        for j in (0..m).rev() {
            if !words[i].is_empty() && words[i] == window[j] {
                run[j] = next[j + 1] + 1;
                if run[j] >= 3 {
                    marks[i..i + run[j]].iter_mut().for_each(|k| *k = true);
                }
            }
        }
        next = run;
    }
    marks
}

/// Removes from microphone text the words the other side said at about the
/// same time, which is what happens when their voices come out of the
/// speakers and the microphone hears them. `others` are the other track's
/// segments; only those within a few seconds of `start..end` are compared.
pub fn strip_echo(text: &str, start: f64, end: f64, others: &[Segment]) -> String {
    const NEAR_SECS: f64 = 6.0;
    let window: Vec<String> = others
        .iter()
        .filter(|o| o.start < end + NEAR_SECS && o.end > start - NEAR_SECS)
        .flat_map(|o| o.text.split_whitespace().map(norm))
        .filter(|w| !w.is_empty())
        .collect();
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if window.is_empty() || tokens.is_empty() {
        return text.to_string();
    }
    let words: Vec<String> = tokens.iter().map(|t| norm(t)).collect();
    let mut echo = shared_words(&words, &window);
    // One misheard word inside an echoed run is still echo.
    for i in 1..echo.len().saturating_sub(1) {
        if !echo[i] && echo[i - 1] && echo[i + 1] {
            echo[i] = true;
        }
    }
    let spoken = words.iter().filter(|w| !w.is_empty()).count().max(1);
    let mostly_echo = echo.iter().filter(|e| **e).count() * 10 >= spoken * 7;
    let mut keep = vec![true; tokens.len()];
    let mut i = 0;
    while i < echo.len() {
        if echo[i] {
            let from = i;
            while i < echo.len() && echo[i] {
                i += 1;
            }
            // Short matches ("yes", "I think") are ordinary conversation.
            if i - from >= 3 || mostly_echo {
                keep[from..i].iter_mut().for_each(|k| *k = false);
            }
        } else {
            i += 1;
        }
    }
    if mostly_echo {
        return String::new();
    }
    let kept: Vec<&str> = tokens.iter().zip(&keep).filter(|(_, k)| **k).map(|(t, _)| *t).collect();
    if kept.iter().all(|t| norm(t).is_empty()) {
        return String::new();
    }
    kept.join(" ")
}

/// Applies `strip_echo` to every segment spoken by `me`.
pub fn remove_echo(segments: &[Segment], me: &str) -> Vec<Segment> {
    let others: Vec<Segment> = segments.iter().filter(|s| s.speaker != me).cloned().collect();
    segments
        .iter()
        .filter_map(|seg| {
            if seg.speaker != me {
                return Some(seg.clone());
            }
            let text = strip_echo(&seg.text, seg.start, seg.end, &others);
            (!text.is_empty()).then(|| Segment { text, ..seg.clone() })
        })
        .collect()
}

fn stamp(secs: f64) -> String {
    let s = secs.max(0.0) as u64 % 86_400;
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Seconds since midnight for a meeting's start ("2026-12-24T14:32:07"),
/// so transcript lines can show the clock time they were spoken at.
pub fn clock_base(started_at: &str) -> f64 {
    let part = |range: std::ops::Range<usize>| started_at.get(range).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    part(11..13) * 3600.0 + part(14..16) * 60.0 + part(17..19)
}

/// Turns a position in the audio into the time shown beside a line.
#[derive(Clone, Default)]
pub struct Clock {
    /// The meeting's start as seconds since midnight, or 0.0 to show time
    /// elapsed.
    pub base: f64,
    /// Stretches when recording was paused: the audio has no gap there,
    /// but the clock moved on.
    pub pauses: Vec<crate::store::Pause>,
}

impl Clock {
    pub fn of(meta: &crate::store::Meta) -> Self {
        let mut pauses = meta.pauses.clone();
        // A part recorded later is, to the clock, one more pause: the time
        // between the end of the audio before it and when it began.
        let when = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok();
        let mut earlier = 0.0;
        for part in &meta.sessions {
            let Some(since_start) = when(&meta.started_at).zip(when(&part.started_at)).map(|(a, b)| (b - a).num_seconds() as f64) else { continue };
            let paused: f64 = meta.pauses.iter().filter(|p| p.at < part.offset).map(|p| p.secs).sum();
            let secs = (since_start - part.offset - paused - earlier).max(0.0);
            earlier += secs;
            pauses.push(crate::store::Pause { at: part.offset, secs });
        }
        Self { base: clock_base(&meta.started_at), pauses }
    }

    pub fn at(&self, secs: f64) -> f64 {
        self.base + secs + self.pauses.iter().filter(|p| p.at <= secs + 0.01).map(|p| p.secs).sum::<f64>()
    }
}

impl From<f64> for Clock {
    fn from(base: f64) -> Self {
        Self { base, pauses: Vec::new() }
    }
}

/// Joins consecutive segments from the same speaker into paragraphs, each
/// with the time `clock` gives its first words.
/// The transcript's paragraphs: who spoke, the seconds into the audio at
/// which they began, and what they said.
pub fn paragraphs<'a>(segments: &'a [Segment], clock: &Clock) -> Vec<(&'a Segment, String)> {
    let mut out: Vec<(&Segment, String)> = Vec::new();
    let mut end = 0.0f64;
    for seg in segments {
        match out.last_mut() {
            // Same speaker carries on in one paragraph, but a new time-stamped
            // paragraph starts after a 3 s pause or 30 s of talking.
            Some((first, text))
                if first.speaker == seg.speaker && clock.at(seg.start) - clock.at((end - 0.05).max(first.start)) < 3.05 && seg.start - first.start < 30.0 && text.len() < 500 =>
            {
                text.push(' ');
                text.push_str(&seg.text);
            }
            _ => out.push((seg, seg.text.clone())),
        }
        end = seg.end;
    }
    out
}

pub fn to_markdown(segments: &[Segment], clock: impl Into<Clock>) -> String {
    let clock: Clock = clock.into();
    paragraphs(segments, &clock).iter().map(|(first, text)| format!("**[{}] {}:** {}\n\n", stamp(clock.at(first.start)), first.speaker, text)).collect()
}
