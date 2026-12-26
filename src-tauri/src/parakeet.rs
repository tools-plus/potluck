//! NVIDIA's Parakeet TDT 0.6B v3 speech model, run with ONNX Runtime. It
//! is much faster than Whisper on a processor without a graphics chip, but
//! knows 25 European languages only.

use std::path::Path;

use anyhow::{anyhow, Context, Result};
use ort::{session::{builder::GraphOptimizationLevel, Session}, value::Tensor};

use crate::audio::RATE;

/// The folder the model's files are kept in, inside the models folder.
pub const FOLDER: &str = "parakeet-tdt-0.6b-v3";
pub const URL: &str = "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main";
/// (file name, approximate size in bytes)
pub const FILES: &[(&str, u64)] = &[
    ("vocab.txt", 93_939),
    ("nemo128.onnx", 138_778),
    ("decoder_joint-model.int8.onnx", 23_543_873),
    ("encoder-model.int8.onnx", 636_386_400),
];
/// The languages the model was trained on.
pub const LANGUAGES: &[&str] = &[
    "bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk",
];

/// One step of the encoder's output covers this much audio.
const STEP_SECS: f64 = 0.08;
/// The decoder's memory: two layers of this many numbers, twice over.
const STATE: usize = 2 * 640;
const MAX_TOKENS_PER_STEP: usize = 10;
/// A silence this long between words starts a new line.
const PAUSE_SECS: f64 = 1.2;
/// A line is ended at the next sentence end once it is this long.
const LINE_SECS: f64 = 12.0;

/// The codes in a language setting that the model does not know.
pub fn unknown_languages(setting: &str) -> Vec<String> {
    setting
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty() && c != "auto" && !LANGUAGES.contains(&c.as_str()))
        .collect()
}

pub struct Parakeet {
    features: Session,
    encoder: Session,
    decoder: Session,
    vocab: Vec<String>,
    blank: usize,
}

fn session(path: &Path, threads: usize) -> Result<Session> {
    Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_intra_threads(threads)?
        .commit_from_file(path)
        .with_context(|| format!("could not load {}", path.display()))
}

impl Parakeet {
    pub fn load(dir: &Path) -> Result<Self> {
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let mut vocab = Vec::new();
        for line in std::fs::read_to_string(dir.join("vocab.txt"))?.lines() {
            let Some((token, id)) = line.rsplit_once(' ') else { continue };
            let id: usize = id.parse()?;
            if vocab.len() <= id {
                vocab.resize(id + 1, String::new());
            }
            vocab[id] = token.replace('\u{2581}', " ");
        }
        let blank = vocab.iter().position(|t| t == "<blk>").ok_or_else(|| anyhow!("the model's word list is incomplete"))?;
        Ok(Self {
            features: session(&dir.join("nemo128.onnx"), 1)?,
            encoder: session(&dir.join("encoder-model.int8.onnx"), threads)?,
            decoder: session(&dir.join("decoder_joint-model.int8.onnx"), 1)?,
            vocab,
            blank,
        })
    }

    /// The words in a stretch of audio, each piece of a word with the time
    /// it starts and ends, in seconds.
    fn tokens(&mut self, samples: &[i16]) -> Result<Vec<(f64, f64, String)>> {
        let mut audio: Vec<f32> = samples.iter().map(|s| *s as f32 / 32768.0).collect();
        // Very short clips give the model too little to work on.
        audio.resize(audio.len().max(RATE as usize / 2), 0.0);
        let len = audio.len();
        let out = self.features.run(ort::inputs![
            "waveforms" => Tensor::from_array(([1, len], audio))?,
            "waveforms_lens" => Tensor::from_array(([1usize], vec![len as i64]))?,
        ])?;
        let (shape, feats) = out["features"].try_extract_tensor::<f32>()?;
        let frames = shape[2] as usize;
        let feats = feats.to_vec();
        let lens = out["features_lens"].try_extract_tensor::<i64>()?.1.to_vec();
        drop(out);

        let out = self.encoder.run(ort::inputs![
            "audio_signal" => Tensor::from_array(([1, 128, frames], feats))?,
            "length" => Tensor::from_array(([1usize], lens))?,
        ])?;
        let (shape, enc) = out["outputs"].try_extract_tensor::<f32>()?;
        let (width, total) = (shape[1] as usize, shape[2] as usize);
        let enc = enc.to_vec();
        let steps = total.min(out["encoded_lengths"].try_extract_tensor::<i64>()?.1[0] as usize);
        drop(out);

        let (mut h, mut c) = (vec![0f32; STATE], vec![0f32; STATE]);
        let mut last = self.blank;
        let (mut t, mut emitted) = (0usize, 0usize);
        let mut found = Vec::new();
        while t < steps {
            let frame: Vec<f32> = (0..width).map(|d| enc[d * total + t]).collect();
            let out = self.decoder.run(ort::inputs![
                "encoder_outputs" => Tensor::from_array(([1, width, 1], frame))?,
                "targets" => Tensor::from_array(([1usize, 1], vec![last as i32]))?,
                "target_length" => Tensor::from_array(([1usize], vec![1i32]))?,
                "input_states_1" => Tensor::from_array(([2usize, 1, 640], h.clone()))?,
                "input_states_2" => Tensor::from_array(([2usize, 1, 640], c.clone()))?,
            ])?;
            let scores = out["outputs"].try_extract_tensor::<f32>()?.1;
            let words = self.vocab.len();
            let best = |s: &[f32]| s.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).unwrap_or(0);
            let token = best(&scores[..words]);
            // The model also says how many steps to move on by.
            let skip = best(&scores[words..]);
            if token != self.blank {
                h = out["output_states_1"].try_extract_tensor::<f32>()?.1.to_vec();
                c = out["output_states_2"].try_extract_tensor::<f32>()?.1.to_vec();
                last = token;
                emitted += 1;
                found.push((t as f64 * STEP_SECS, (t + skip.max(1)) as f64 * STEP_SECS, self.vocab[token].clone()));
            }
            if skip > 0 {
                t += skip;
                emitted = 0;
            } else if token == self.blank || emitted >= MAX_TOKENS_PER_STEP {
                t += 1;
                emitted = 0;
            }
        }
        Ok(found)
    }

    /// Transcribes a stretch of audio into timed lines.
    pub fn transcribe(&mut self, samples: &[i16]) -> Result<Vec<(f64, f64, String)>> {
        Ok(lines(&self.tokens(samples)?))
    }
}

/// Joins word pieces into lines: a new line after a pause, or at the end
/// of a sentence once the line has run for a while.
pub fn lines(tokens: &[(f64, f64, String)]) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = Vec::new();
    let mut sentence_ended = false;
    for (start, end, text) in tokens {
        let new_word = text.starts_with(' ');
        let fresh = match out.last() {
            None => true,
            Some(line) => new_word && (start - line.1 > PAUSE_SECS || (sentence_ended && end - line.0 > LINE_SECS)),
        };
        if fresh {
            out.push((*start, *end, text.trim_start().to_string()));
        } else if let Some(line) = out.last_mut() {
            line.1 = *end;
            line.2.push_str(text);
        }
        sentence_ended = text.ends_with(['.', '?', '!']);
    }
    out.retain(|l| !l.2.trim().is_empty());
    out
}
