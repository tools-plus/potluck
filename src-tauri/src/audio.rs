//! Records the microphone and the computer's audio output to two 16 kHz mono
//! WAV files (`mic.wav`, `system.wav`), kept aligned to the wall clock.

use std::{
    fs::File,
    io::BufWriter,
    path::Path,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use anyhow::{anyhow, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};

pub const RATE: u32 = 16_000;

/// A buffer the recorder also appends each track's 16 kHz samples to, so
/// live transcription can consume them while the meeting is still running.
pub type Tap = std::sync::Arc<std::sync::Mutex<Vec<i16>>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Track {
    Mic,
    System,
}

impl Track {
    /// The file this track is saved in, for part 1, 2, 3... of a recording.
    pub fn file(self, part: usize) -> String {
        crate::store::track_file(match self {
            Track::Mic => "mic",
            Track::System => "system",
        }, part)
    }
    fn label(self) -> &'static str {
        match self {
            Track::Mic => "microphone",
            Track::System => "system audio",
        }
    }
}

/// Silence written where a recording was paused, so the words on either
/// side are not run together when they are transcribed.
pub const PAUSE_GAP_SECS: f64 = 1.0;

enum Msg {
    Audio { track: Track, gen: u64, rate: u32, data: Vec<f32> },
    StreamError { track: Track, gen: u64 },
    /// Stop capturing; answers with the audio position, in seconds, at
    /// which recording will carry on.
    Pause(Sender<f64>),
    Resume,
    /// Record silence in place of the microphone, or stop doing so.
    Mute(bool),
    Stop,
}

/// Windowed-sinc resampler to 16 kHz that can be fed in arbitrary blocks.
pub struct Resampler {
    ratio: f64,
    fc: f64,
    half: usize,
    buf: Vec<f32>,
    pos: f64,
    passthrough: bool,
}

impl Resampler {
    pub fn new(in_rate: u32) -> Self {
        let ratio = in_rate as f64 / RATE as f64;
        let fc = (1.0 / ratio).min(1.0) * 0.94;
        let half = (12.0 / fc).ceil() as usize;
        Self { ratio, fc, half, buf: vec![0.0; half], pos: half as f64, passthrough: in_rate == RATE }
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.buf.extend_from_slice(input);
        let half = self.half as f64;
        while self.pos + half + 1.0 < self.buf.len() as f64 {
            let lo = (self.pos - half).ceil().max(0.0) as usize;
            let hi = (self.pos + half).floor() as usize;
            let (mut acc, mut wsum) = (0.0f64, 0.0f64);
            for i in lo..=hi {
                let x = i as f64 - self.pos;
                let a = std::f64::consts::PI * x * self.fc;
                let sinc = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                let w = sinc * (0.5 + 0.5 * (std::f64::consts::PI * x / half).cos());
                acc += self.buf[i] as f64 * w;
                wsum += w;
            }
            out.push((acc / wsum) as f32);
            self.pos += self.ratio;
        }
        let drop = (self.pos - half).floor().max(0.0) as usize;
        if drop > 0 {
            self.buf.drain(..drop.min(self.buf.len()));
            self.pos -= drop as f64;
        }
    }
}

struct Live {
    stream: Stream,
    _guard: Option<Box<dyn std::any::Any>>,
    device_id: String,
}

struct TrackState {
    track: Track,
    writer: Option<hound::WavWriter<BufWriter<File>>>,
    resampler: Resampler,
    in_rate: u32,
    written: u64,
    sumsq: f64,
    count: u64,
    gen: u64,
    live: Option<Live>,
    retry_at: Instant,
    scratch: Vec<f32>,
    tap: Option<Tap>,
}

impl TrackState {
    fn new(track: Track, dir: &Path, tap: Option<Tap>, part: usize) -> Result<Self> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let writer = hound::WavWriter::create(dir.join(track.file(part)), spec)
            .with_context(|| format!("creating {}", track.file(part)))?;
        Ok(Self {
            track,
            writer: Some(writer),
            resampler: Resampler::new(48_000),
            in_rate: 48_000,
            written: 0,
            sumsq: 0.0,
            count: 0,
            gen: 0,
            live: None,
            retry_at: Instant::now(),
            scratch: Vec::new(),
            tap,
        })
    }

    fn open(&mut self, tx: &Sender<Msg>) -> Result<()> {
        self.live = None; // drop the old stream before creating a new one
        self.gen += 1;
        self.retry_at = Instant::now() + Duration::from_secs(2);
        let live = open_stream(self.track, self.gen, tx.clone())?;
        self.live = Some(live);
        Ok(())
    }

    fn pad_to(&mut self, target: u64) {
        if let Some(w) = self.writer.as_mut() {
            if let Some(tap) = &self.tap {
                let n = target.saturating_sub(self.written) as usize;
                tap.lock().unwrap().extend(std::iter::repeat(0i16).take(n));
            }
            while self.written < target {
                let _ = w.write_sample(0i16);
                self.written += 1;
            }
        }
    }

    fn push(&mut self, data: &[f32], rate: u32, elapsed: Duration) {
        if rate != self.in_rate {
            self.in_rate = rate;
            self.resampler = Resampler::new(rate);
        }
        self.scratch.clear();
        let mut out = std::mem::take(&mut self.scratch);
        self.resampler.process(data, &mut out);
        // Streams can start late, stall, or (on Windows loopback) deliver
        // nothing while the system is silent. Fill the gap with silence so
        // both tracks stay aligned to the wall clock.
        let target_end = (elapsed.as_secs_f64() * RATE as f64) as u64;
        let n = out.len() as u64;
        if self.written + n + (RATE as u64 / 2) < target_end {
            self.pad_to(target_end - n);
        }
        if let Some(w) = self.writer.as_mut() {
            let mut live = self.tap.as_ref().map(|t| t.lock().unwrap());
            for &s in &out {
                let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                let _ = w.write_sample(v);
                if let Some(buf) = live.as_mut() {
                    buf.push(v);
                }
                self.sumsq += (s as f64) * (s as f64);
            }
            self.written += n;
            self.count += n;
        }
        self.scratch = out;
    }

    fn take_level(&mut self) -> f32 {
        let rms = if self.count == 0 { 0.0 } else { (self.sumsq / self.count as f64).sqrt() };
        self.sumsq = 0.0;
        self.count = 0;
        rms as f32
    }
}

fn build<T>(device: &cpal::Device, config: StreamConfig, track: Track, gen: u64, tx: Sender<Msg>) -> Result<Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = (config.channels as usize).max(1);
    let rate = config.sample_rate;
    let use_ch = ch.min(2);
    let etx = tx.clone();
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mut mono = Vec::with_capacity(data.len() / ch);
            for frame in data.chunks_exact(ch) {
                let mut s = 0.0f32;
                for v in &frame[..use_ch] {
                    s += f32::from_sample(*v);
                }
                mono.push(s / use_ch as f32);
            }
            let _ = tx.send(Msg::Audio { track, gen, rate, data: mono });
        },
        move |err: cpal::Error| {
            if !matches!(err.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
                eprintln!("[audio] {} stream error: {err}", track.label());
                let _ = etx.send(Msg::StreamError { track, gen });
            }
        },
        None,
    )?;
    Ok(stream)
}

fn start_on(device: &cpal::Device, cfg: cpal::SupportedStreamConfig, track: Track, gen: u64, tx: Sender<Msg>) -> Result<Stream> {
    let fmt = cfg.sample_format();
    let config: StreamConfig = cfg.into();
    let stream = match fmt {
        SampleFormat::F32 => build::<f32>(device, config, track, gen, tx)?,
        SampleFormat::I16 => build::<i16>(device, config, track, gen, tx)?,
        SampleFormat::I32 => build::<i32>(device, config, track, gen, tx)?,
        SampleFormat::U16 => build::<u16>(device, config, track, gen, tx)?,
        SampleFormat::I8 => build::<i8>(device, config, track, gen, tx)?,
        SampleFormat::U8 => build::<u8>(device, config, track, gen, tx)?,
        other => return Err(anyhow!("unsupported sample format {other}")),
    };
    stream.play()?;
    Ok(stream)
}

fn default_id(track: Track) -> String {
    let host = cpal::default_host();
    let dev = match track {
        Track::Mic => host.default_input_device(),
        Track::System => host.default_output_device(),
    };
    dev.and_then(|d| d.id().ok()).map(|id| id.to_string()).unwrap_or_default()
}

fn open_stream(track: Track, gen: u64, tx: Sender<Msg>) -> Result<Live> {
    let host = cpal::default_host();
    match track {
        Track::Mic => {
            let device = host.default_input_device().ok_or_else(|| anyhow!("no microphone found"))?;
            let cfg = device.default_input_config().context("microphone config")?;
            let stream = start_on(&device, cfg, track, gen, tx)?;
            Ok(Live { stream, _guard: None, device_id: default_id(track) })
        }
        Track::System => {
            // macOS: a global tap captures everything the computer plays, on
            // whichever output device, so it survives switching headphones.
            #[cfg(target_os = "macos")]
            {
                match crate::systap::open(&host) {
                    Ok((device, guard)) => {
                        let cfg = device.default_input_config().context("system audio tap config")?;
                        let stream = start_on(&device, cfg, track, gen, tx)?;
                        return Ok(Live { stream, _guard: Some(Box::new(guard)), device_id: "tap".into() });
                    }
                    Err(e) => eprintln!("[audio] global tap unavailable ({e:#}); using device loopback"),
                }
            }
            // Windows (WASAPI loopback) and the macOS fallback: opening an
            // input stream on the output device records what it plays.
            let device = host.default_output_device().ok_or_else(|| anyhow!("no output device found"))?;
            let cfg = device.default_output_config().context("output device config")?;
            let stream = start_on(&device, cfg, track, gen, tx)?;
            Ok(Live { stream, _guard: None, device_id: default_id(track) })
        }
    }
}

pub struct Options {
    pub mic: bool,
    pub system: bool,
    pub mic_tap: Option<Tap>,
    pub system_tap: Option<Tap>,
    /// 1 for a new recording; 2, 3... when continuing one, which records
    /// into files of its own.
    pub part: usize,
}

pub struct Recorder {
    tx: Sender<Msg>,
    handle: Option<JoinHandle<Result<()>>>,
    pub warnings: Vec<String>,
    pub tracks: Vec<String>,
}

impl Recorder {
    pub fn start(dir: &Path, opts: Options, on_level: impl Fn(f32, f32) + Send + 'static) -> Result<Self> {
        if !opts.mic && !opts.system {
            return Err(anyhow!("Both microphone and system audio are turned off in Settings."));
        }
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let dir = dir.to_path_buf();
        let tx2 = tx.clone();
        let handle = thread::Builder::new()
            .name("recorder".into())
            .spawn(move || run(&dir, opts, tx2, rx, ready_tx, on_level))?;
        let (warnings, tracks) = match ready_rx.recv() {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err(anyhow!("recorder thread exited before starting")),
        };
        Ok(Self { tx, handle: Some(handle), warnings, tracks })
    }

    /// Stops capturing without ending the recording. Returns how many
    /// seconds of audio there are; whatever is recorded next starts there.
    pub fn pause(&self) -> Result<f64> {
        let (reply, answer) = mpsc::channel();
        self.tx.send(Msg::Pause(reply)).map_err(|_| anyhow!("the recorder has stopped"))?;
        answer.recv_timeout(Duration::from_secs(5)).map_err(|_| anyhow!("the recorder did not answer"))
    }

    /// While muted the microphone track holds silence; the system track
    /// carries on, and both stay in step.
    pub fn mute(&self, muted: bool) -> Result<()> {
        self.tx.send(Msg::Mute(muted)).map_err(|_| anyhow!("the recorder has stopped"))
    }

    pub fn resume(&self) -> Result<()> {
        self.tx.send(Msg::Resume).map_err(|_| anyhow!("the recorder has stopped"))
    }

    pub fn stop(mut self) -> Result<()> {
        let _ = self.tx.send(Msg::Stop);
        match self.handle.take().map(|h| h.join()) {
            Some(Ok(r)) => r,
            Some(Err(_)) => Err(anyhow!("recorder thread panicked")),
            None => Ok(()),
        }
    }
}

type Ready = Sender<Result<(Vec<String>, Vec<String>)>>;

fn run(dir: &Path, opts: Options, tx: Sender<Msg>, rx: Receiver<Msg>, ready: Ready, on_level: impl Fn(f32, f32)) -> Result<()> {
    let mut tracks: Vec<TrackState> = Vec::new();
    let mut warnings = Vec::new();
    let wanted = [(Track::Mic, opts.mic, opts.mic_tap), (Track::System, opts.system, opts.system_tap)];
    for (track, on, tap) in wanted {
        if !on {
            continue;
        }
        let mut st = match TrackState::new(track, dir, tap, opts.part) {
            Ok(s) => s,
            Err(e) => {
                let _ = ready.send(Err(e));
                return Ok(());
            }
        };
        match st.open(&tx) {
            Ok(()) => tracks.push(st),
            Err(e) => {
                warnings.push(format!("Could not record {}: {e:#}", track.label()));
                drop(st);
                let _ = std::fs::remove_file(dir.join(track.file(opts.part)));
            }
        }
    }
    if tracks.is_empty() {
        let _ = ready.send(Err(anyhow!("No audio could be recorded. {}", warnings.join(" "))));
        return Ok(());
    }
    let names = tracks.iter().map(|t| t.track.file(opts.part)).collect();
    let _ = ready.send(Ok((warnings, names)));

    // Recorded time: the seconds of audio at `since`, plus the time that has
    // passed since then unless paused. A pause stops this clock, so the
    // files hold only what was recorded, with no gap.
    let mut since = Instant::now();
    let mut banked = 0.0f64;
    let mut paused = false;
    let mut muted = false;
    let recorded = |since: Instant, banked: f64, paused: bool| {
        Duration::from_secs_f64(banked + if paused { 0.0 } else { since.elapsed().as_secs_f64() })
    };
    let mut last_level = Instant::now();
    let mut last_flush = Instant::now();
    let mut last_poll = Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            // Audio that was already on its way when the pause began is
            // dropped: nothing from the paused time is kept.
            Ok(Msg::Audio { .. }) if paused => {}
            Ok(Msg::Mute(on)) => muted = on,
            Ok(Msg::Audio { track, gen, rate, mut data }) => {
                // Silence of the same length, so the track keeps its timing.
                if muted && track == Track::Mic {
                    data.iter_mut().for_each(|s| *s = 0.0);
                }
                if let Some(t) = tracks.iter_mut().find(|t| t.track == track && t.gen == gen) {
                    t.push(&data, rate, recorded(since, banked, paused));
                }
            }
            Ok(Msg::Pause(reply)) => {
                if !paused {
                    let now = (recorded(since, banked, paused).as_secs_f64() * RATE as f64) as u64;
                    // Stop the streams, so nothing is captured while paused.
                    // They are kept rather than closed: the system audio
                    // tap cannot always be opened again straight away.
                    for t in tracks.iter_mut() {
                        if let Some(l) = &t.live {
                            if l.stream.pause().is_err() {
                                t.live = None;
                            }
                        }
                    }
                    // Bring both tracks to the same length, then add the gap.
                    let longest = tracks.iter().map(|t| t.written).max().unwrap_or(0);
                    let end = now.max(longest) + (PAUSE_GAP_SECS * RATE as f64) as u64;
                    for t in tracks.iter_mut() {
                        t.pad_to(end);
                        if let Some(w) = t.writer.as_mut() {
                            let _ = w.flush();
                        }
                    }
                    banked = end as f64 / RATE as f64;
                    paused = true;
                }
                let _ = reply.send(banked);
            }
            Ok(Msg::Resume) => {
                if paused {
                    paused = false;
                    since = Instant::now();
                    for t in tracks.iter_mut() {
                        t.resampler = Resampler::new(t.in_rate);
                        // A stream that will not start again, or whose
                        // device went away meanwhile, is opened afresh.
                        let usable = match &t.live {
                            Some(l) => (l.device_id == "tap" || l.device_id == default_id(t.track)) && l.stream.play().is_ok(),
                            None => false,
                        };
                        if !usable {
                            if let Err(e) = t.open(&tx) {
                                eprintln!("[audio] reopening {} failed: {e:#}", t.track.label());
                            }
                        }
                    }
                }
            }
            Ok(Msg::StreamError { track, gen }) => {
                if let Some(t) = tracks.iter_mut().find(|t| t.track == track && t.gen == gen) {
                    t.live = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }

        if last_level.elapsed() >= Duration::from_millis(150) {
            last_level = Instant::now();
            let (mut mic, mut sys) = (0.0, 0.0);
            for t in tracks.iter_mut() {
                match t.track {
                    Track::Mic => mic = t.take_level(),
                    Track::System => sys = t.take_level(),
                }
            }
            on_level(mic, sys);
        }

        if last_flush.elapsed() >= Duration::from_secs(5) {
            last_flush = Instant::now();
            // Rewrites the WAV header so the file is valid even after a crash.
            for t in tracks.iter_mut() {
                if let Some(w) = t.writer.as_mut() {
                    let _ = w.flush();
                }
            }
        }

        if !paused && last_poll.elapsed() >= Duration::from_secs(2) {
            last_poll = Instant::now();
            for t in tracks.iter_mut() {
                // Reopen when the stream died or the default device changed
                // (for example headphones plugged in mid-call).
                let changed = match &t.live {
                    None => true,
                    Some(l) => l.device_id != "tap" && l.device_id != default_id(t.track),
                };
                if changed && Instant::now() >= t.retry_at {
                    if let Err(e) = t.open(&tx) {
                        eprintln!("[audio] reopening {} failed: {e:#}", t.track.label());
                    }
                }
            }
        }
    }

    let end = (recorded(since, banked, paused).as_secs_f64() * RATE as f64) as u64;
    for t in tracks.iter_mut() {
        if let Some(l) = t.live.take() {
            let _ = l.stream.pause();
            drop(l);
        }
    }
    // Drain what the callbacks sent before the streams stopped.
    while let Ok(msg) = rx.try_recv() {
        if let Msg::Audio { track, gen, rate, data } = msg {
            if let Some(t) = tracks.iter_mut().find(|t| t.track == track && t.gen == gen) {
                t.push(&data, rate, recorded(since, banked, paused));
            }
        }
    }
    for t in tracks.iter_mut() {
        t.pad_to(end);
        if let Some(w) = t.writer.take() {
            w.finalize().context("finalizing recording")?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn resample_for_test(input: &[f32], rate: u32) -> Vec<f32> {
    let mut r = Resampler::new(rate);
    let mut out = Vec::new();
    for block in input.chunks(441) {
        r.process(block, &mut out);
    }
    out
}
