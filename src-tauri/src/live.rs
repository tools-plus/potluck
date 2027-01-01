//! Live transcription: while a meeting is being recorded, takes each track's
//! audio a phrase at a time (or in 30-second chunks in the lighter mode),
//! transcribes it in the background and keeps `transcript.md` up to date.

use std::{path::PathBuf, sync::Arc, time::Duration};

use anyhow::Result;
use tauri::{async_runtime::JoinHandle, AppHandle, Emitter};
use tokio::sync::watch;

use crate::{
    audio::{Tap, RATE},
    config::Config,
    speakers,
    stt::{self, Gate, Segment, Transcriber},
};

/// Lighter mode: fixed chunks, fewer model runs or API calls.
const SLOW_CHUNK: usize = 30 * RATE as usize;
/// Fast mode: cut at each pause, or here if the speaker does not pause.
const FAST_MAX: usize = 10 * RATE as usize;
const POLL: Duration = Duration::from_millis(200);
/// New audio needed before the in-progress phrase is transcribed again.
const PARTIAL_STEP: usize = RATE as usize * 4 / 10;

pub struct Live {
    stop: watch::Sender<bool>,
    /// Resolves to true when the whole recording was transcribed.
    pub handle: JoinHandle<bool>,
}

impl Live {
    /// Tells the worker the recording has ended; it transcribes what is
    /// left in the buffers and then finishes.
    pub fn finish(&self) {
        let _ = self.stop.send(true);
    }
}

pub fn new_tap() -> Tap {
    Arc::new(std::sync::Mutex::new(Vec::new()))
}

struct TrackFeed {
    tap: Tap,
    speaker: String,
    gate: Gate,
    consumed: u64,
    /// Buffer length when the in-progress phrase was last transcribed.
    partial_len: usize,
    partial_shown: bool,
}

pub struct Job {
    pub app: AppHandle,
    pub cfg: Config,
    pub dir: PathBuf,
    pub id: String,
    /// Gives each line its clock time; the recording updates it when it
    /// is paused and resumed.
    pub clock: Arc<std::sync::Mutex<stt::Clock>>,
    /// When continuing a recording: the transcript so far, which is kept
    /// as it is, its voices, and where the new part begins on the timeline.
    pub earlier: Vec<Segment>,
    pub earlier_prints: speakers::Fingerprints,
    pub offset: f64,
    pub models_dir: PathBuf,
    /// Where the voices the user has named are kept.
    pub voices_path: PathBuf,
    pub http: reqwest::Client,
    pub mic: Tap,
    pub system: Tap,
}

pub fn start(job: Job) -> Live {
    let (stop, mut stopped) = watch::channel(false);
    let handle = tauri::async_runtime::spawn(async move {
        let app = job.app.clone();
        let taps = [job.mic.clone(), job.system.clone()];
        match run(job, stopped.clone()).await {
            Ok(()) => true,
            Err(e) => {
                if crate::cloud::signed_out(&e) {
                    crate::cloud_sign_in_ended(&app);
                }
                let said = if crate::cloud::no_funds(&e) {
                    format!("Live transcription stopped: {e:#} The recording continues. It is kept, and is transcribed once you add money or choose another service.")
                } else {
                    format!("Live transcription stopped: {e:#}. The recording continues and will be transcribed when you stop.")
                };
                let _ = app.emit("app-error", said);
                // Keep the buffers from growing for the rest of the meeting.
                while !*stopped.borrow() {
                    for tap in &taps {
                        tap.lock().unwrap().clear();
                    }
                    let _ = tokio::time::timeout(Duration::from_secs(2), stopped.changed()).await;
                }
                false
            }
        }
    });
    Live { stop, handle }
}

fn partial(app: &AppHandle, id: &str, speaker: &str, text: &str) {
    let _ = app.emit("live-partial", serde_json::json!({ "id": id, "speaker": speaker, "text": text }));
}

/// `echo_of` is the microphone speaker's name when echo removal is on. The
/// whole list is filtered again on every write, because the other side's
/// text for a moment can arrive after the microphone's.
/// What `write` needs besides the segments.
struct Shown<'a> {
    clock: stt::Clock,
    me: &'a str,
    echo: bool,
    voices: Option<&'a speakers::Speakers>,
    known: &'a [speakers::Known],
    taken: &'a [String],
    earlier: &'a [Segment],
    earlier_prints: &'a speakers::Fingerprints,
    offset: f64,
}

fn write(dir: &std::path::Path, segments: &mut [Segment], how: Shown) -> Result<()> {
    segments.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut shown = if how.echo { stt::remove_echo(segments, how.me) } else { segments.to_vec() };
    let mut prints = how.earlier_prints.clone();
    speakers::merge(&mut prints, speakers::finish(&mut shown, how.me, how.voices, how.known, how.taken));
    speakers::save_prints(dir, &prints)?;
    let shown: Vec<Segment> = how
        .earlier
        .iter()
        .cloned()
        .chain(shown.into_iter().map(|s| Segment { start: s.start + how.offset, end: s.end + how.offset, ..s }))
        .collect();
    std::fs::write(dir.join("transcript.json"), serde_json::to_string_pretty(&shown)?)?;
    std::fs::write(dir.join("transcript.md"), stt::to_markdown(&shown, how.clock))?;
    Ok(())
}

async fn run(job: Job, mut stopped: watch::Receiver<bool>) -> Result<()> {
    // Each live piece is sent once, so its names start from nothing kept.
    let ticket = if job.cfg.stt.provider == "cloud" { Some(crate::cloud::Ticket::new(&job.cfg.cloud, &job.id, &crate::cloud::fresh(), 't')?) } else { None };
    if let (Some(_), Some(root)) = (&ticket, job.dir.parent()) {
        crate::pipeline::cloud_used(root, &job.id);
    }
    let t = Transcriber::new(job.cfg.stt.clone(), job.cfg.language.clone(), job.http.clone(), &job.models_dir).await?;
    let t = match ticket {
        Some(ticket) => t.with_cloud(ticket),
        None => t,
    };
    t.carry_on_from(&job.earlier);
    let me = if job.cfg.my_name.trim().is_empty() { "Me" } else { job.cfg.my_name.trim() };
    let mut tracks = [
        TrackFeed { tap: job.mic, speaker: me.to_string(), gate: Gate::new(), consumed: 0, partial_len: 0, partial_shown: false },
        TrackFeed { tap: job.system, speaker: "Others".into(), gate: Gate::new(), consumed: 0, partial_len: 0, partial_shown: false },
    ];
    let (mut voices, problem) = speakers::open_if_enabled(job.cfg.separate_speakers, &job.http, &job.models_dir).await;
    if let Some(problem) = problem {
        let _ = job.app.emit("app-error", problem);
    }
    let (known, taken) = speakers::carry(&job.earlier_prints, &job.earlier, me, &speakers::load_known(&job.voices_path));
    let mut segments: Vec<Segment> = Vec::new();
    let fast = job.cfg.live_fast;
    let me_name = me.to_string();
    let echo_of = job.cfg.remove_echo.then_some(me_name.as_str());
    // The other side's phrase in progress, to keep it out of my tentative text.
    let mut others_partial = String::new();
    loop {
        let stopping = *stopped.borrow();
        let mut added = false;
        for track in tracks.iter_mut() {
            loop {
                let chunk: Option<Vec<i16>> = {
                    let mut buf = track.tap.lock().unwrap();
                    if stopping && !buf.is_empty() && (!fast || buf.len() < FAST_MAX) {
                        Some(std::mem::take(&mut *buf))
                    } else if fast {
                        match stt::live_cut(&buf, track.gate.threshold(), FAST_MAX) {
                            stt::LiveCut::Take(n) => Some(buf.drain(..n).collect()),
                            stt::LiveCut::Skip(n) => {
                                buf.drain(..n);
                                track.consumed += n as u64;
                                track.partial_len = 0;
                                None
                            }
                            stt::LiveCut::Wait => None,
                        }
                    } else if buf.len() >= SLOW_CHUNK {
                        let cut = stt::quiet_cut(&buf[..SLOW_CHUNK]);
                        Some(buf.drain(..cut).collect())
                    } else {
                        None
                    }
                };
                let Some(chunk) = chunk else { break };
                track.partial_len = 0;
                let base = track.consumed;
                track.consumed += chunk.len() as u64;
                let theirs = track.speaker != me && voices.is_some();
                let audio = theirs.then(|| chunk.clone());
                let mut found = t.live_chunk(chunk, base, &mut track.gate, &track.speaker).await?;
                if let (Some(voices), Some(audio)) = (voices.as_mut(), audio) {
                    voices.label(&mut found, &audio, base);
                }
                if !found.is_empty() {
                    segments.extend(found);
                    added = true;
                }
                if track.speaker != me_name {
                    others_partial.clear();
                }
                if track.partial_shown {
                    track.partial_shown = false;
                    partial(&job.app, &job.id, &track.speaker, "");
                }
            }
        }
        if added {
            write(&job.dir, &mut segments, Shown { clock: job.clock.lock().unwrap().clone(), me: &me_name, echo: echo_of.is_some(), voices: voices.as_ref(), known: &known, taken: &taken, earlier: &job.earlier, earlier_prints: &job.earlier_prints, offset: job.offset })?;
            let _ = job.app.emit("live-transcript", &job.id);
            added = false;
        }
        // Words of a phrase that is still being spoken: shown as tentative
        // text and replaced by the proper transcription at the next pause.
        if fast && !stopping && t.supports_partial() {
            for track in tracks.iter_mut() {
                let snapshot = {
                    let buf = track.tap.lock().unwrap();
                    let grown = buf.len() >= track.partial_len + PARTIAL_STEP;
                    (grown && stt::has_sound(&buf, track.gate.threshold())).then(|| buf.clone())
                };
                if let Some(samples) = snapshot {
                    track.partial_len = samples.len();
                    if let Ok(mut text) = t.partial(samples, &track.speaker).await {
                        let from = track.consumed as f64 / RATE as f64;
                        let to = from + track.partial_len as f64 / RATE as f64;
                        if track.speaker != me_name {
                            others_partial = text.clone();
                        } else if echo_of.is_some() {
                            let mut others: Vec<Segment> = segments.iter().filter(|s| s.speaker != me_name).cloned().collect();
                            others.push(Segment { start: from, end: to, speaker: String::new(), text: others_partial.clone() });
                            text = stt::strip_echo(&text, from, to, &others);
                        }
                        // Skip it if the phrase was completed meanwhile.
                        if track.tap.lock().unwrap().len() >= track.partial_len {
                            track.partial_shown = !text.is_empty();
                            partial(&job.app, &job.id, &track.speaker, &text);
                        }
                    }
                }
            }
        }
        if added || stopping {
            write(&job.dir, &mut segments, Shown { clock: job.clock.lock().unwrap().clone(), me: &me_name, echo: echo_of.is_some(), voices: voices.as_ref(), known: &known, taken: &taken, earlier: &job.earlier, earlier_prints: &job.earlier_prints, offset: job.offset })?;
            let _ = job.app.emit("live-transcript", &job.id);
        }
        if stopping {
            break;
        }
        let _ = tokio::time::timeout(POLL, stopped.changed()).await;
    }
    t.finished();
    Ok(())
}
