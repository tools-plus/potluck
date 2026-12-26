//! Lets the window play a recording. Its tracks, and the parts added to it
//! later, are served as one WAV file that is mixed as it is read, so nothing
//! extra is written to disk and seeking is instant.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

use crate::audio::RATE;
use crate::store::{self, Meta};

/// The size of the header put in front of the mixed audio.
const HEADER: u64 = 44;
/// The most audio handed over for one request: about half a minute.
const CHUNK: u64 = 1 << 20;

/// One audio file: where its samples start in the file, how many there are,
/// and where they belong on the recording's timeline.
struct Source {
    path: PathBuf,
    data: u64,
    frames: u64,
    start: u64,
}

pub struct Mix {
    sources: Vec<Source>,
    frames: u64,
}

/// Finds the samples in a WAV file. Only the form Potluck writes is played:
/// one channel, 16 bits, 16 kHz. A recording that was cut short can carry a
/// length that is out of date, so the file's real size has the last word.
fn locate(path: &Path) -> Option<(u64, u64)> {
    let mut f = File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return None;
    }
    let mut pos = 12u64;
    let mut ours = false;
    loop {
        let mut chunk = [0u8; 8];
        f.seek(SeekFrom::Start(pos)).ok()?;
        f.read_exact(&mut chunk).ok()?;
        let len = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        let body = pos + 8;
        match &chunk[..4] {
            b"fmt " => {
                let mut fmt = [0u8; 16];
                f.read_exact(&mut fmt).ok()?;
                let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
                let rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
                let bits = u16::from_le_bytes([fmt[14], fmt[15]]);
                ours = channels == 1 && rate == RATE && bits == 16;
            }
            b"data" => {
                let room = size.saturating_sub(body);
                // 0 and 0xFFFFFFFF both mean "not filled in yet".
                let bytes = if len == 0 || len == u32::MAX as u64 || len > room { room } else { len };
                return ours.then_some((body, bytes / 2));
            }
            _ => {}
        }
        pos = body + len + (len & 1);
    }
}

impl Mix {
    pub fn open(dir: &Path, meta: &Meta) -> Self {
        let mut sources = Vec::new();
        for part in 1..=meta.parts() {
            let start = (meta.offset(part) * RATE as f64).round() as u64;
            for track in ["mic", "system"] {
                let path = dir.join(store::track_file(track, part));
                if let Some((data, frames)) = locate(&path).filter(|(_, frames)| *frames > 0) {
                    sources.push(Source { path, data, frames, start });
                }
            }
        }
        let frames = sources.iter().map(|s| s.start + s.frames).max().unwrap_or(0);
        Self { sources, frames }
    }

    /// Seconds of audio there are to play.
    pub fn secs(&self) -> f64 {
        self.frames as f64 / RATE as f64
    }

    /// The size of the whole file as the window sees it.
    pub fn len(&self) -> u64 {
        HEADER + self.frames * 2
    }

    fn header(&self) -> [u8; HEADER as usize] {
        let data = (self.frames * 2).min(u32::MAX as u64 - HEADER) as u32;
        let mut h = [0u8; HEADER as usize];
        h[..4].copy_from_slice(b"RIFF");
        h[4..8].copy_from_slice(&(data + 36).to_le_bytes());
        h[8..16].copy_from_slice(b"WAVEfmt ");
        h[16..20].copy_from_slice(&16u32.to_le_bytes());
        h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
        h[22..24].copy_from_slice(&1u16.to_le_bytes()); // one channel
        h[24..28].copy_from_slice(&RATE.to_le_bytes());
        h[28..32].copy_from_slice(&(RATE * 2).to_le_bytes());
        h[32..34].copy_from_slice(&2u16.to_le_bytes());
        h[34..36].copy_from_slice(&16u16.to_le_bytes());
        h[36..40].copy_from_slice(b"data");
        h[40..44].copy_from_slice(&data.to_le_bytes());
        h
    }

    /// The tracks added together, from `first` for `count` samples.
    fn samples(&self, first: u64, count: usize) -> Result<Vec<i16>> {
        let mut out = vec![0i16; count];
        let end = first + count as u64;
        for s in &self.sources {
            let from = first.max(s.start);
            let to = end.min(s.start + s.frames);
            if from >= to {
                continue;
            }
            let mut bytes = vec![0u8; ((to - from) * 2) as usize];
            let mut f = File::open(&s.path)?;
            f.seek(SeekFrom::Start(s.data + (from - s.start) * 2))?;
            f.read_exact(&mut bytes)?;
            let at = (from - first) as usize;
            for (o, b) in out[at..].iter_mut().zip(bytes.chunks_exact(2)) {
                *o = o.saturating_add(i16::from_le_bytes([b[0], b[1]]));
            }
        }
        Ok(out)
    }

    /// Bytes `start..end` of the file.
    pub fn read(&self, start: u64, end: u64) -> Result<Vec<u8>> {
        let end = end.min(self.len());
        if start >= end {
            return Err(anyhow!("nothing to read there"));
        }
        let mut out = Vec::with_capacity((end - start) as usize);
        if start < HEADER {
            out.extend_from_slice(&self.header()[start as usize..end.min(HEADER) as usize]);
        }
        if end > HEADER {
            // Samples are two bytes each; a request may begin or end inside one.
            let from = start.max(HEADER) - HEADER;
            let to = end - HEADER;
            let first = from / 2;
            let samples = self.samples(first, (to.div_ceil(2) - first) as usize)?;
            let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
            out.extend_from_slice(&bytes[(from - first * 2) as usize..(to - first * 2) as usize]);
        }
        Ok(out)
    }
}

/// Which bytes a `Range` header asks for, held to one chunk.
fn range(header: Option<&str>, len: u64) -> Option<(u64, u64)> {
    let spec = header?.trim().strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let (start, end) = match (a.trim().parse::<u64>().ok(), b.trim().parse::<u64>().ok()) {
        (Some(start), Some(end)) => (start, end + 1),
        (Some(start), None) => (start, len),
        // "-500" is the last 500 bytes.
        (None, Some(last)) => (len.saturating_sub(last), len),
        (None, None) => return None,
    };
    (start < len).then(|| (start, end.min(len).min(start + CHUNK)))
}

/// Answers the window's request for the audio of the recording `id`.
pub fn respond(root: &Path, id: &str, wanted: Option<&str>) -> tauri::http::Response<Vec<u8>> {
    use tauri::http::{header, Response, StatusCode};
    let fail = |status: StatusCode| Response::builder().status(status).body(Vec::new()).unwrap_or_default();
    let Some((dir, meta)) = store::dir(root, id).ok().zip(store::load(root, id).ok()) else {
        return fail(StatusCode::NOT_FOUND);
    };
    let mix = Mix::open(&dir, &meta);
    let len = mix.len();
    if mix.frames == 0 {
        return fail(StatusCode::NOT_FOUND);
    }
    let base = Response::builder()
        .header(header::CONTENT_TYPE, "audio/wav")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    let built = match wanted {
        Some(_) => match range(wanted, len) {
            Some((start, end)) => mix.read(start, end).map(|body| {
                base.status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_RANGE, format!("bytes {start}-{}/{len}", end - 1))
                    .header(header::CONTENT_LENGTH, body.len())
                    .body(body)
            }),
            None => return Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE).header(header::CONTENT_RANGE, format!("bytes */{len}")).body(Vec::new()).unwrap_or_default(),
        },
        None => mix.read(0, len).map(|body| base.status(StatusCode::OK).header(header::CONTENT_LENGTH, body.len()).body(body)),
    };
    match built {
        Ok(Ok(response)) => response,
        _ => fail(StatusCode::INTERNAL_SERVER_ERROR),
    }
}
