//! Bringing in a recording made elsewhere (a phone call, a voice memo):
//! the file, or a direct link to it, is decoded to the same 16 kHz mono
//! WAV the recorder writes, so the rest of the app treats it as a meeting.

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{anyhow, bail, Context, Result};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error as SymError, formats::FormatOptions, io::MediaSourceStream,
    meta::MetadataOptions, probe::Hint,
};

use crate::audio::{Resampler, RATE};

/// Largest file fetched from a link.
const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;

pub fn is_link(source: &str) -> bool {
    let s = source.trim().to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://")
}

/// A title from a file name or link: "Call with Ravi.m4a" -> "Call with Ravi".
pub fn title_of(source: &str) -> String {
    let name = source.trim().split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    // For a link, only the path can hold a file name, never the site's name.
    let name = if is_link(source) { name.splitn(4, '/').nth(3).unwrap_or("") } else { name };
    let name = name.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let title: String = stem.replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    if title.is_empty() { "Imported recording".into() } else { title }
}

/// Downloads `url` into `dir` and returns the file's path.
pub async fn download(http: &reqwest::Client, url: &str, dir: &Path) -> Result<PathBuf> {
    let mut resp = http.get(url.trim()).send().await.context("could not reach that link")?.error_for_status().context("the link did not return a file")?;
    let kind = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if kind.starts_with("text/html") {
        bail!("That link opens a web page, not an audio file. Use a direct download link, or download the file and import it.");
    }
    if resp.content_length().is_some_and(|n| n > MAX_DOWNLOAD) {
        bail!("That file is larger than 1 GB.");
    }
    let ext = Path::new(url.split(['?', '#']).next().unwrap_or("")).extension().and_then(|e| e.to_str()).filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()));
    let path = dir.join(format!("download.{}", ext.unwrap_or("audio")));
    let mut out = tokio::fs::File::create(&path).await?;
    let mut done = 0u64;
    while let Some(chunk) = resp.chunk().await? {
        done += chunk.len() as u64;
        if done > MAX_DOWNLOAD {
            drop(out);
            let _ = tokio::fs::remove_file(&path).await;
            bail!("That file is larger than 1 GB.");
        }
        tokio::io::AsyncWriteExt::write_all(&mut out, &chunk).await?;
    }
    tokio::io::AsyncWriteExt::flush(&mut out).await?;
    Ok(path)
}

fn writer(dest: &Path) -> Result<hound::WavWriter<std::io::BufWriter<File>>> {
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    Ok(hound::WavWriter::create(dest, spec)?)
}

/// Decodes with the built-in decoders: m4a/AAC, mp3, wav, flac, ogg, and more.
fn decode_builtin(src: &Path, dest: &Path) -> Result<f64> {
    let mut hint = Hint::new();
    if let Some(ext) = src.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let stream = MediaSourceStream::new(Box::new(File::open(src)?), Default::default());
    let probed = symphonia::default::get_probe().format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow!("no audio track in the file"))?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let mut out = writer(dest)?;
    let mut resampler: Option<Resampler> = None;
    let (mut mono, mut resampled) = (Vec::<f32>::new(), Vec::<f32>::new());
    let mut written = 0u64;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged packet: skip it and keep going.
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        mono.clear();
        mono.extend(buf.samples().chunks(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32));
        resampled.clear();
        resampler.get_or_insert_with(|| Resampler::new(spec.rate)).process(&mono, &mut resampled);
        for s in &resampled {
            out.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
        }
        written += resampled.len() as u64;
    }
    out.finalize()?;
    if written == 0 {
        bail!("no audio could be read from the file");
    }
    Ok(written as f64 / RATE as f64)
}

/// Falls back to ffmpeg, if the computer has it, for formats the built-in
/// decoders do not know (AMR and Opus from some phones, for example).
fn decode_ffmpeg(src: &Path, dest: &Path) -> Result<f64> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-y", "-i"]).arg(src).args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-f", "wav"]).arg(dest);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let output = cmd.output().context("ffmpeg is not installed")?;
    if !output.status.success() {
        bail!("ffmpeg could not read it: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    let reader = hound::WavReader::open(dest)?;
    Ok(reader.duration() as f64 / RATE as f64)
}

/// Converts any supported audio (or the sound of a video) file into the
/// recorder's WAV format. Returns the length in seconds.
pub fn to_wav(src: &Path, dest: &Path) -> Result<f64> {
    let builtin = match decode_builtin(src, dest) {
        Ok(secs) => return Ok(secs),
        Err(e) => e,
    };
    let _ = std::fs::remove_file(dest);
    decode_ffmpeg(src, dest).map_err(|ffmpeg| {
        let _ = std::fs::remove_file(dest);
        anyhow!("This file's audio format is not supported ({builtin:#}; {ffmpeg:#}). Convert it to m4a, mp3 or wav and import it again.")
    })
}
