use std::path::PathBuf;

use crate::{audio, config, export, import, llm, speakers, stt};

#[test]
fn transcript_groups_speakers() {
    let seg = |start: f64, speaker: &str, text: &str| stt::Segment { start, end: start + 2.0, speaker: speaker.into(), text: text.into() };
    let segs = [seg(0.0, "Me", "Hello."), seg(2.0, "Me", "Shall we start?"), seg(5.0, "Others", "Yes."), seg(3700.0, "Me", "Bye.")];
    // A long monologue gets a fresh time stamp at least every 30 seconds.
    let talk: Vec<_> = (0..40).map(|i| seg(i as f64 * 2.0, "Me", "And another thing.")).collect();
    let stamps: Vec<_> = stt::to_markdown(&talk, 0.0).lines().filter(|l| !l.is_empty()).map(|l| l[3..11].to_string()).collect();
    assert_eq!(stamps, ["00:00:00", "00:00:30", "00:01:00"]);
    // Clock times, including a meeting that runs past midnight.
    let clock = stt::to_markdown(&segs, stt::clock_base("2026-12-24T23:10:30"));
    assert_eq!(
        clock,
        "**[23:10:30] Me:** Hello. Shall we start?\n\n**[23:10:35] Others:** Yes.\n\n**[00:12:10] Me:** Bye.\n\n"
    );
    let md = stt::to_markdown(&segs, 0.0);
    assert_eq!(
        md,
        "**[00:00:00] Me:** Hello. Shall we start?\n\n**[00:00:05] Others:** Yes.\n\n**[01:01:40] Me:** Bye.\n\n"
    );
}

/// The lines of a real test where a video played through the speakers and
/// the microphone heard it.
#[test]
fn echo_from_speakers_is_removed() {
    let rows: &[(f64, &str, &str)] = &[
        (0.0, "Me", "This is test 6. of my own meeting recorder application."),
        (20.0, "Me", "Uh... Uh... I hope this"),
        (27.0, "Others", "The new Hermes agent update is absolutely wild."),
        (28.0, "Me", "thing can do that. New Hermes agent update is absolutely wild."),
        (31.0, "Others", "Today I'm going to show you how Hermes is about to get way faster."),
        (33.0, "Me", "Today I'm going to show you how Hermes is about to get way faster, it's new."),
        (36.0, "Others", "It's new, it's big, and it's easy to use."),
        (39.0, "Me", "It's big and it's easy to use."),
        (51.0, "Others", "not if you set it up right. Stick around, because I'll show you how."),
        (51.5, "Me", "Well, not if you set it up right."),
        (53.0, "Others", "So here's the big claim:"),
        (55.0, "Others", "In one test, homies did a drawing job three times faster than before."),
        (56.0, "Me", "So here's the big claim. In one test, Hermes did a drawing job three times faster than before."),
        (60.0, "Others", "Three times! That's what the"),
        (62.0, "Me", "Three times, that's what the..."),
        // Real conversation must survive, even when it reuses a few words.
        (100.0, "Others", "Can you send the contract by Friday?"),
        (104.0, "Me", "Yes, I can send it by Friday, no problem."),
    ];
    let segs: Vec<_> = rows.iter().map(|(start, who, text)| stt::Segment { start: *start, end: start + 3.0, speaker: who.to_string(), text: text.to_string() }).collect();
    let mine: Vec<String> = stt::remove_echo(&segs, "Me").into_iter().filter(|s| s.speaker == "Me").map(|s| s.text).collect();
    assert_eq!(
        mine,
        [
            "This is test 6. of my own meeting recorder application.",
            "Uh... Uh... I hope this",
            "thing can do that.",
            "Yes, I can send it by Friday, no problem.",
        ]
    );
}

#[test]
fn speakers_are_renamed() {
    let seg = |speaker: &str| stt::Segment { start: 0.0, end: 6.0, speaker: speaker.into(), text: "x".into() };
    let mut segs = vec![seg("Me"), seg("Speaker 1"), seg("Speaker 2"), seg("Speaker 1")];
    let mut prints = speakers::Fingerprints::new();
    prints.insert("Speaker 1".into(), vec![1.0, 0.0]);
    prints.insert("Speaker 2".into(), vec![0.0, 1.0]);
    let name = speakers::clean_name("  **Priya:**  Shah ");
    assert_eq!(name, "Priya Shah");
    let print = speakers::rename(&mut segs, &mut prints, "Speaker 1", &name);
    assert_eq!(print, Some(vec![1.0, 0.0]));
    assert_eq!(segs.iter().map(|s| s.speaker.as_str()).collect::<Vec<_>>(), ["Me", "Priya Shah", "Speaker 2", "Priya Shah"]);
    assert_eq!(prints.keys().collect::<Vec<_>>(), ["Priya Shah", "Speaker 2"]);
    let mut known = Vec::new();
    speakers::remember(&mut known, &name, &print.unwrap());
    speakers::remember(&mut known, "priya shah", &[1.0, 0.0]);
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].sum, [2.0, 0.0]);
    // Without fingerprints (separation off), labels are left as they are.
    let mut plain = vec![seg("Me"), seg("Others")];
    assert!(speakers::finish(&mut plain, "Me", None, &known, &[]).is_empty());
    assert_eq!(plain[1].speaker, "Others");
}

/// Records nothing; checks the recorder's file handling by resampling a tone.
#[test]
fn resampler_keeps_pitch_and_level() {
    let tone: Vec<f32> = (0..48_000).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 1000.0 / 48_000.0).sin() * 0.5).collect();
    let out = audio::resample_for_test(&tone, 48_000);
    assert!((out.len() as i64 - 16_000).abs() < 40, "length {}", out.len());
    let body = &out[2000..14000];
    let rms = (body.iter().map(|s| s * s).sum::<f32>() / body.len() as f32).sqrt();
    assert!((rms - 0.3535).abs() < 0.01, "rms {rms}");
    let crossings = body.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    assert!((crossings as i64 - 750).abs() <= 2, "crossings {crossings}");
    // 44.1 kHz input, and content above the new Nyquist must be removed.
    let high: Vec<f32> = (0..44_100).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 11_000.0 / 44_100.0).sin() * 0.5).collect();
    let out = audio::resample_for_test(&high, 44_100);
    let body = &out[2000..14000];
    let rms = (body.iter().map(|s| s * s).sum::<f32>() / body.len() as f32).sqrt();
    assert!(rms < 0.01, "aliasing rms {rms}");
}

/// End to end on synthetic speech. Needs macOS `say`, network for the tiny
/// model, and (for notes) a local Ollama. Run with:
/// E2E_DIR=/some/dir cargo test e2e -- --ignored --nocapture
#[test]
#[ignore]
fn e2e() {
    let dir = PathBuf::from(std::env::var("E2E_DIR").expect("set E2E_DIR"));
    let models = std::env::var("E2E_MODELS").map(PathBuf::from).unwrap_or(dir.join("models"));
    tauri::async_runtime::block_on(async {
        let model = std::env::var("E2E_MODEL").unwrap_or("tiny".into());
        if !stt::downloaded(&models, &model, "en") {
            stt::download_model(&models, &model, "en", |d, t| eprintln!("model {d}/{t}")).await.unwrap();
        }
        let http = reqwest::Client::new();
        let cfg = config::SttConfig { provider: "local".into(), local_model: model, ..Default::default() };
        let t = stt::Transcriber::new(cfg, "en".into(), http.clone(), &models).await.unwrap();
        let mut segs = t.file(&dir.join("mic.wav"), "Me", |p| eprintln!("mic {p:.2}")).await.unwrap();
        segs.extend(t.file(&dir.join("system.wav"), "Others", |p| eprintln!("system {p:.2}")).await.unwrap());
        segs.sort_by(|a, b| a.start.total_cmp(&b.start));
        let md = stt::to_markdown(&segs, 0.0);
        println!("--- transcript ---\n{md}");
        assert!(md.to_lowercase().contains("budget"));
        // Live path: the same audio fed in 30-second chunks must give the same text.
        let read = |f: &str| -> Vec<i16> { hound::WavReader::open(dir.join(f)).unwrap().into_samples::<i16>().map(|s| s.unwrap()).collect() };
        let mut live = Vec::new();
        for (file, who) in [("mic.wav", "Me"), ("system.wav", "Others")] {
            let (all, mut gate, mut base) = (read(file), stt::Gate::new(), 0usize);
            while base < all.len() {
                let end = (base + 30 * 16_000).min(all.len());
                let cut = if end - base == 30 * 16_000 { base + stt::quiet_cut(&all[base..end]) } else { end };
                live.extend(t.live_chunk(all[base..cut].to_vec(), base as u64, &mut gate, who).await.unwrap());
                base = cut;
            }
        }
        live.sort_by(|a, b| a.start.total_cmp(&b.start));
        let live_md = stt::to_markdown(&live, 0.0);
        println!("--- live transcript ---\n{live_md}");
        assert!(live_md.to_lowercase().contains("budget") && live_md.contains("Others"));
        // Fast mode: feed 0.4 s at a time as a live meeting would, and check
        // how long after a phrase ends its text is ready to transcribe.
        let all = read("mic.wav");
        let (mut buf, mut gate, mut consumed, mut fast, mut worst) = (Vec::<i16>::new(), stt::Gate::new(), 0u64, Vec::new(), 0.0f64);
        for block in all.chunks(6400) {
            buf.extend_from_slice(block);
            match stt::live_cut(&buf, gate.threshold(), 160_000) {
                stt::LiveCut::Take(n) => {
                    let chunk: Vec<i16> = buf.drain(..n).collect();
                    let now = (consumed + n as u64 + buf.len() as u64) as f64 / 16_000.0;
                    let segs = t.live_chunk(chunk, consumed, &mut gate, "Me").await.unwrap();
                    consumed += n as u64;
                    for s in &segs {
                        worst = worst.max(now - s.end);
                        println!("heard until {:.1}s, cut at {:.1}s: {}", s.end, now, s.text);
                    }
                    fast.extend(segs);
                }
                stt::LiveCut::Skip(n) => {
                    buf.drain(..n);
                    consumed += n as u64;
                }
                stt::LiveCut::Wait => {}
            }
        }
        println!("--- fast: worst wait before transcription starts {worst:.1}s ---");
        assert!(stt::to_markdown(&fast, 0.0).to_lowercase().contains("budget"));
        assert!(worst < 3.0, "text lags speech by {worst:.1}s");
        // Rolling partials: time each quick pass on a growing phrase.
        let phrase = &all[..(8.4 * 16_000.0) as usize];
        let (mut worst_ms, mut passes) = (0u128, 0);
        for end in (6400..=phrase.len()).step_by(6400) {
            let started = std::time::Instant::now();
            let text = t.partial(phrase[..end].to_vec(), "Me").await.unwrap();
            let ms = started.elapsed().as_millis();
            worst_ms = worst_ms.max(ms);
            passes += 1;
            if passes % 4 == 0 {
                println!("partial at {:.1}s ({ms} ms): {text}", end as f64 / 16_000.0);
            }
        }
        println!("--- partial: {passes} passes, slowest {worst_ms} ms ---");
        if let Ok(model) = std::env::var("E2E_LLM") {
            let cfg = config::LlmConfig { model, ..Default::default() };
            let notes = llm::notes(llm::Writer { http: &http, cfg: &cfg, cloud: None }, config::DEFAULT_PROMPT, &md, |p, d| eprintln!("{p:.2} {d}"), None).await.unwrap();
            println!("--- notes ---\n{notes}");
            assert!(notes.contains("# "));
        }
    });
}

/// Voice separation on real audio. Each clip is "path:from:to" in seconds
/// and is fed in pieces of SPK_PIECE seconds, as transcript segments are:
/// SPK_MODEL=/path/model.onnx SPK_CLIPS="a.wav:0:20,b.wav:5:30" cargo test voices -- --ignored --nocapture
#[test]
#[ignore]
fn voices() {
    let mut who = speakers::Speakers::open(&PathBuf::from(std::env::var("SPK_MODEL").expect("set SPK_MODEL"))).unwrap();
    let piece: f64 = std::env::var("SPK_PIECE").ok().and_then(|v| v.parse().ok()).unwrap_or(4.0);
    let (mut audio, mut segs, mut marks) = (Vec::<i16>::new(), Vec::new(), Vec::new());
    for clip in std::env::var("SPK_CLIPS").expect("set SPK_CLIPS").split(',') {
        let parts: Vec<&str> = clip.rsplitn(3, ':').collect();
        let (to, from) = (parts[0].parse::<f64>().unwrap(), parts[1].parse::<f64>().unwrap());
        let all: Vec<i16> = hound::WavReader::open(parts[2]).unwrap().samples::<i16>().map(|v| v.unwrap()).collect();
        let part = &all[(from * 16_000.0) as usize..((to * 16_000.0) as usize).min(all.len())];
        marks.push((segs.len(), format!("{} {from}-{to}", &parts[2][parts[2].len().saturating_sub(34)..])));
        for c in part.chunks((piece * 16_000.0) as usize) {
            let start = audio.len() as f64 / 16_000.0;
            audio.extend_from_slice(c);
            segs.push(stt::Segment { start, end: audio.len() as f64 / 16_000.0, speaker: "Others".into(), text: "x".into() });
        }
    }
    who.label(&mut segs, &audio, 0);
    let raw: Vec<String> = segs.iter().map(|s| s.speaker.replace("Speaker ", "")).collect();
    // SPK_KNOWN="Name=path:from:to": name the voice in that clip, as if in
    // an earlier meeting, then see whether it is recognised here.
    let mut known = Vec::new();
    if let Ok(spec) = std::env::var("SPK_KNOWN") {
        let (who_name, clip) = spec.split_once('=').unwrap();
        let parts: Vec<&str> = clip.rsplitn(3, ':').collect();
        let (to, from) = (parts[0].parse::<f64>().unwrap(), parts[1].parse::<f64>().unwrap());
        let all: Vec<i16> = hound::WavReader::open(parts[2]).unwrap().samples::<i16>().map(|v| v.unwrap()).collect();
        let part = &all[(from * 16_000.0) as usize..((to * 16_000.0) as usize).min(all.len())];
        let mut earlier = speakers::Speakers::open(&PathBuf::from(std::env::var("SPK_MODEL").unwrap())).unwrap();
        let mut old: Vec<stt::Segment> = (0..part.len() / 80_000)
            .map(|i| stt::Segment { start: i as f64 * 5.0, end: i as f64 * 5.0 + 5.0, speaker: "Others".into(), text: "x".into() })
            .collect();
        earlier.label(&mut old, part, 0);
        let mut prints = speakers::finish(&mut old, "Me", Some(&earlier), &known, &[]);
        let label = old[0].speaker.clone();
        let print = speakers::rename(&mut old, &mut prints, &label, who_name).unwrap();
        speakers::remember(&mut known, who_name, &print);
        println!("earlier meeting: {label} named {who_name}");
    }
    speakers::finish(&mut segs, "Me", Some(&who), &known, &[]);
    let tidy: Vec<String> = segs.iter().map(|s| s.speaker.replace("Speaker ", "")).collect();
    for (n, (from, what)) in marks.iter().enumerate() {
        let to = marks.get(n + 1).map(|m| m.0).unwrap_or(segs.len());
        println!("{what:>46}  raw: {:<34} shown: {}", raw[*from..to].join(" "), tidy[*from..to].join(" "));
    }
}

/// Asks OpenRouter's public model list which models can transcribe.
#[test]
#[ignore]
fn openrouter_audio_models() {
    tauri::async_runtime::block_on(async {
        let http = reqwest::Client::new();
        let all = llm::list_models(&http, "openai", "https://openrouter.ai/api/v1", "", false).await.unwrap();
        let audio = llm::list_models(&http, "openai", "https://openrouter.ai/api/v1", "", true).await.unwrap();
        println!("{} models, {} accept audio, e.g. {:?}", all.len(), audio.len(), &audio[..5.min(audio.len())]);
        assert!(!audio.is_empty() && audio.len() < all.len());
        assert!(audio.iter().all(|id| !id.ends_with(":batch")));
    });
}

#[test]
fn settings_file_never_holds_keys() {
    let path = std::env::temp_dir().join(format!("mr-config-{}.json", std::process::id()));
    let mut cfg = config::Config::default();
    cfg.stt.api_key = "sk-stt-secret".into();
    cfg.llm.api_key = "sk-llm-secret".into();
    cfg.my_name = "Tester".into();
    cfg.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert!(!text.contains("secret"));
    assert!(text.contains("Tester"));
}

#[test]
fn import_titles_and_links() {
    assert!(import::is_link(" HTTPS://example.com/a.mp3"));
    assert!(!import::is_link("/Users/me/a.mp3"));
    assert_eq!(import::title_of("/Users/me/Call_with-Ravi  Kumar.m4a"), "Call with Ravi Kumar");
    assert_eq!(import::title_of("C:\\Calls\\customer.visit.mp3"), "customer.visit");
    assert_eq!(import::title_of("https://example.com/files/site-visit.mp3?token=abc#t=1"), "site visit");
    assert_eq!(import::title_of("https://example.com/"), "Imported recording");
}

/// Decodes each file in IMPORT_FILES (separated by ':') and prints its length.
#[test]
#[ignore]
fn import_formats() {
    let want: f64 = std::env::var("IMPORT_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    for file in std::env::var("IMPORT_FILES").expect("set IMPORT_FILES").split(':') {
        let dest = std::env::temp_dir().join(format!("mr-import-{}.wav", std::process::id()));
        let got = import::to_wav(std::path::Path::new(file), &dest);
        let peak = hound::WavReader::open(&dest).ok().map(|r| r.into_samples::<i16>().flatten().map(|s| s.unsigned_abs()).max().unwrap_or(0));
        std::fs::remove_file(&dest).ok();
        println!("{file}: {got:?} peak {peak:?}");
        let secs = got.unwrap();
        assert!(want == 0.0 || (secs - want).abs() < 0.5, "{file}: {secs} s, expected {want}");
        assert!(peak.unwrap() > 1000);
    }
}

#[test]
fn word_export_holds_the_notes() {
    let md = "# Budget review\n\n## Summary\nWe agreed on **forty thousand** & more <soon>.\n\n## Actions\n- [ ] Priya: send the plan\n- [x] Me: book the room\n  - nested point\n1. first\n2. second\n\n| Who | What |\n|---|---|\n| Ravi | Quote |\n";
    let bytes = export::docx("Notes", "Q1: budget", "24 Dec 2026 at 12:14 · 31 min", md).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut doc = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut doc).unwrap();
    // The notes' own heading is the only title; the recording's name is not repeated.
    assert!(doc.contains("Budget review") && doc.contains("Heading1") && !doc.contains("Q1: budget") && !doc.contains("24 Dec"));
    assert!(doc.contains(r#"<w:pStyle w:val="Closing"/>"#));
    // The date and the page's number are at the foot of every page.
    let mut foot = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/footer1.xml").unwrap(), &mut foot).unwrap();
    assert!(foot.contains("24 Dec 2026 at 12:14 · 31 min") && foot.contains(" PAGE ") && foot.contains(" NUMPAGES "));
    // Without a heading of its own, a transcript is titled by the recording.
    let plain = export::docx("Transcript", "Q1: budget", "x", "**[12:14:14] Me:** Hello").unwrap();
    let mut plain = zip::ZipArchive::new(std::io::Cursor::new(plain)).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut plain.by_name("word/document.xml").unwrap(), &mut text).unwrap();
    assert!(text.contains(r#"<w:pStyle w:val="Title"/>"#) && text.contains("Q1: budget") && text.contains("Transcript prepared with Potluck"));
    for part in ["Heading2", "forty thousand", "&amp; more", "&lt;soon&gt;", "☐", "☑", "nested point", ">1.<", ">2.<", "<w:tbl>", "Ravi", "Notes prepared with Potluck · potluck.mguptahub.com"] {
        assert!(doc.contains(part), "missing {part}");
    }
    assert!(doc.contains("<w:b/></w:rPr><w:t xml:space=\"preserve\">forty thousand"));
    assert_eq!(export::file_name("Q1: budget / review?"), "Q1 budget review");
    if let Ok(path) = std::env::var("DOCX_OUT") {
        std::fs::write(path, export::docx("Notes", "Q1: budget", "24 Dec 2026 at 12:14 · 31 min", md).unwrap()).unwrap();
    }
}

#[test]
fn names_from_the_notes_model() {
    let reply = "# Sync\n\nShruti will call.\n\nSPEAKERS: {\"Speaker 1\": \"Shruti\", \"Speaker 2\": \"Tripti Rao\", \"Speaker 3\": \"Me\", \"Speaker 9\": \"Ghost\", \"Others\": \"Ravi\"}\n";
    let (notes, names) = speakers::split_names(reply);
    assert_eq!(notes, "# Sync\n\nShruti will call.");
    let present: Vec<String> = ["Me", "Speaker 1", "Speaker 2", "Speaker 3", "Others"].iter().map(|s| s.to_string()).collect();
    let mut sure = speakers::sure_names(&present, &names);
    sure.sort();
    // Not renamed: to a name already in the meeting, a speaker who is not in it, a label that is not numbered.
    assert_eq!(sure, vec![("Speaker 1".to_string(), "Shruti".to_string()), ("Speaker 2".to_string(), "Tripti Rao".to_string())]);
    // Two speakers given the same name: neither is renamed.
    let (_, twice) = speakers::split_names("x\nSPEAKERS: {\"Speaker 1\": \"Asha\", \"Speaker 2\": \"asha\"}");
    assert!(speakers::sure_names(&present, &twice).is_empty());
    // No line, an empty one, or a broken one: the notes are kept whole.
    assert_eq!(speakers::split_names("just notes").0, "just notes");
    assert!(speakers::split_names("notes\nSPEAKERS: {}").1.is_empty());
    assert_eq!(speakers::split_names("notes\nSPEAKERS: oops").0, "notes");
}

#[test]
fn new_recordings_get_a_dated_title() {
    let at = "2026-12-24T13:54:07";
    assert_eq!(crate::pipeline::default_title(at), "Recording - 24 Dec 2026, 13:54");
    // Titles given under earlier wordings still count as untouched, so the
    // notes may replace them; a title the user typed does not.
    for old in ["Recording - 24 Dec 2026, 13:54", "Notes - 24 Dec 2026, 13:54", "Meeting 2026-12-24 13:54"] {
        assert!(crate::pipeline::is_default_title(old, at), "{old}");
    }
    assert!(!crate::pipeline::is_default_title("Budget review", at));
}

#[test]
fn language_stays_steady_within_a_recording() {
    let id = |c: &str| whisper_rs::get_lang_id(c).unwrap() as usize;
    let probs = |pairs: &[(&str, f32)]| {
        let mut v = vec![0.0f32; whisper_rs::get_lang_max_id() as usize + 1];
        pairs.iter().for_each(|(c, p)| v[id(c)] = *p);
        v
    };
    // Any language: ten seconds of clear Hindi, then a short phrase that
    // sounds a little more like English, stays Hindi.
    let any = stt::Language::new("auto");
    assert_eq!(any.decide(&probs(&[("hi", 0.9), ("en", 0.1)]), 10.0, true), Some("hi"));
    assert_eq!(any.decide(&probs(&[("hi", 0.4), ("en", 0.6)]), 2.0, true), Some("hi"));
    // A long, clearly English stretch does switch.
    assert_eq!(any.decide(&probs(&[("hi", 0.03), ("en", 0.97)]), 12.0, true), Some("en"));
    // Restricted to Hindi and English, another language can never be chosen.
    let two = stt::Language::new("hi, en");
    assert_eq!(two.decide(&probs(&[("ur", 0.7), ("hi", 0.2), ("en", 0.1)]), 5.0, true), Some("hi"));
    assert_eq!(two.only(), None);
    // Listed first, Hindi wins when the model leans English but hears some Hindi...
    let two = stt::Language::new("hi, en");
    assert_eq!(two.decide(&probs(&[("en", 0.72), ("hi", 0.17)]), 9.0, false), Some("hi"));
    // ...and real English, where Hindi scores next to nothing, stays English.
    assert_eq!(two.decide(&probs(&[("en", 0.98), ("hi", 0.004)]), 9.0, false), Some("en"));
    // Hindi and Urdu sound the same. A recording that has been Hindi stays
    // Hindi when a stretch is scored as Urdu, rather than changing script.
    let any = stt::Language::new("auto");
    assert_eq!(any.decide(&probs(&[("hi", 0.8), ("ur", 0.15)]), 30.0, true), Some("hi"));
    assert_eq!(any.decide(&probs(&[("ur", 0.9), ("hi", 0.08)]), 8.0, true), Some("hi"));
    assert_eq!(any.decide(&probs(&[("ur", 0.9), ("hi", 0.08)]), 8.0, true), Some("hi"));
    // One that began in Urdu stays Urdu the same way.
    let any = stt::Language::new("auto");
    assert_eq!(any.decide(&probs(&[("ur", 0.7), ("hi", 0.3)]), 20.0, true), Some("ur"));
    assert_eq!(any.decide(&probs(&[("hi", 0.9), ("ur", 0.1)]), 6.0, true), Some("ur"));
    // Speech scored as Urdu counts as Hindi where only Hindi is allowed,
    // so it is not mistaken for English.
    let two = stt::Language::new("en, hi");
    assert_eq!(two.decide(&probs(&[("ur", 0.9), ("en", 0.08), ("hi", 0.02)]), 8.0, true), Some("hi"));
    assert_eq!(stt::Language::new("hi").only(), Some("hi"));
    // What may be typed for one recording.
    assert!(stt::Language::understood("hi, en") && stt::Language::understood("auto") && stt::Language::understood(""));
    assert!(!stt::Language::understood("hindi please"));
    // Unknown codes are ignored, not an error.
    assert_eq!(stt::Language::new("klingon, EN").only(), Some("en"));
}

/// Transcribes the WAV in LANG_WAV with the language setting in LANG_SET.
#[test]
#[ignore]
fn languages() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let mut cfg = config::Config::default().stt;
        cfg.provider = "local".into();
        cfg.local_model = std::env::var("LANG_MODEL").unwrap_or("large-v3-turbo-q5".into());
        let dir = PathBuf::from(std::env::var("LANG_MODELS").expect("set LANG_MODELS"));
        let set = std::env::var("LANG_SET").unwrap_or("auto".into());
        if !stt::downloaded(&dir, &cfg.local_model, &set) {
            stt::download_model(&dir, &cfg.local_model, &set, |d, t| eprintln!("model {d}/{t}")).await.unwrap();
        }
        let t = stt::Transcriber::new(cfg, set.clone(), reqwest::Client::new(), &dir).await.unwrap();
        println!("stood in: {:?}", t.stood_in);
        let segs = t.file(&PathBuf::from(std::env::var("LANG_WAV").expect("set LANG_WAV")), "Others", |_| {}).await.unwrap();
        println!("--- {set}");
        for s in segs.iter().take(14) {
            println!("{:6.1} {}", s.start, s.text);
        }
    });
}

#[test]
fn recording_icons() {
    let plain = tauri::image::Image::new_owned(vec![10, 20, 30, 255].repeat(32 * 32), 32, 32);
    let marked = crate::indicator::with_dot(&plain, false);
    let px = |img: &tauri::image::Image, x: usize, y: usize| img.rgba()[(y * 32 + x) * 4..][..4].to_vec();
    assert_eq!(px(&marked, 2, 2), vec![10, 20, 30, 255]); // untouched corner
    assert_eq!(px(&marked, 22, 22), vec![255, 59, 48, 255]); // centre of the dot
    let dot = crate::indicator::dot(32, 1.0, false);
    assert_eq!(px(&dot, 16, 16)[3], 255);
    assert_eq!(px(&dot, 0, 0)[3], 0);
    let shape = crate::indicator::shape_with_dot(&plain, [255, 255, 255], false);
    assert_eq!(px(&shape, 2, 2), vec![255, 255, 255, 255]); // the shape, in white
    assert_eq!(px(&shape, 26, 26), vec![255, 59, 48, 255]); // the dot
    // Shortcuts as the Settings screen writes them.
    for keys in ["Ctrl+Alt+R", "Cmd+Shift+F9", "Ctrl+Shift+Digit1", "Alt+Space"] {
        assert!(keys.parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok(), "{keys}");
    }
}

/// Writes the macOS recording icon as raw RGBA to ICON_OUT, to look at it.
#[test]
#[ignore]
fn dump_icon() {
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png")).unwrap();
    let out = crate::indicator::shape_with_dot(&icon, [255, 255, 255], false);
    std::fs::write(std::env::var("ICON_OUT").unwrap(), out.rgba()).unwrap();
}

/// Asks an installed assistant a question, as the notes step does. Uses
/// that tool's own sign-in:
/// CLI_TOOL=claude_cli cargo test installed_assistant -- --ignored --nocapture
#[test]
#[ignore]
fn installed_assistant() {
    let tool = std::env::var("CLI_TOOL").expect("set CLI_TOOL");
    println!("found at: {:?}", crate::cli::find(&tool));
    let model = std::env::var("CLI_MODEL").unwrap_or_else(|_| "default".into());
    let system = "You write meeting notes from a transcript.\n\nWrite Markdown with a '# ' title line and a '## Summary' of one sentence.";
    let user = "Transcript:\n\n**Me** [10:00:05]: Let's ship the release on Friday.\n\n**Others** [10:00:09]: Agreed, I will write the changelog.";
    let out = tauri::async_runtime::block_on(crate::cli::complete(&tool, &model, system, user, Some(&|t: &str| eprintln!("so far: {} chars", t.len())))).unwrap();
    println!("----\n{out}\n----");
    assert!(out.contains("# "));
}

#[test]
fn mcp_describes_itself() {
    let hello = crate::mcp::answer(&serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).unwrap();
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(hello["result"]["serverInfo"]["name"], "potluck");
    let listed = crate::mcp::answer(&serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
    let names: Vec<&str> = listed["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["list_recordings", "search_recordings", "get_notes", "get_transcript", "save_notes", "rename_recording", "list_tags", "tag_recording", "add_recording"]);
    // Nothing offered can remove a recording.
    assert!(!names.iter().any(|n| n.contains("delete") || n.contains("remove")));
    // Notifications get no reply; unknown methods get an error.
    assert!(crate::mcp::answer(&serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    assert_eq!(crate::mcp::answer(&serde_json::json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" })).unwrap()["error"]["code"], -32601);
}

#[test]
fn clock_times_skip_the_time_spent_paused() {
    use crate::store::Pause;
    let seg = |start: f64, text: &str| stt::Segment { start, end: start + 2.0, speaker: "Me".into(), text: text.into() };
    // Paused at 60 s of audio for ten minutes, then again at 120 s for one.
    let clock = stt::Clock { base: stt::clock_base("2026-12-26T10:00:00"), pauses: vec![Pause { at: 61.0, secs: 600.0 }, Pause { at: 121.0, secs: 60.0 }] };
    assert_eq!(clock.at(30.0), 36_030.0);
    assert_eq!(clock.at(61.0), 36_661.0);
    assert_eq!(clock.at(125.0), 36_785.0);
    let md = stt::to_markdown(&[seg(57.0, "before"), seg(61.2, "after"), seg(63.5, "more"), seg(122.0, "last")], clock);
    let lines: Vec<_> = md.lines().filter(|l| !l.is_empty()).collect();
    // The words either side of a pause are separate paragraphs, each with
    // the time it was really said.
    assert_eq!(lines, ["**[10:00:57] Me:** before", "**[10:11:01] Me:** after more", "**[10:13:02] Me:** last"]);
    // Recordings made before pauses existed read as before.
    let old: crate::store::Meta = serde_json::from_str(r#"{"id":"a","started_at":"2026-12-26T10:00:00"}"#).unwrap();
    assert!(old.pauses.is_empty());
    assert!(!serde_json::to_string(&old).unwrap().contains("pauses"));
}

/// Records for real: two seconds, a three-second pause, two more seconds.
/// Run with `cargo test pause_leaves -- --ignored --nocapture`.
#[test]
#[ignore]
fn pause_leaves_no_audio_from_the_paused_time() {
    use std::{thread::sleep, time::Duration};
    let dir = std::env::temp_dir().join(format!("potluck-pause-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tap: audio::Tap = Default::default();
    let rec = audio::Recorder::start(&dir, audio::Options { mic: true, system: true, mic_tap: Some(tap.clone()), system_tap: None, part: 1 }, |_, _| {}).unwrap();
    println!("tracks {:?}, warnings {:?}", rec.tracks, rec.warnings);
    sleep(Duration::from_secs(2));
    let at = rec.pause().unwrap();
    println!("paused; resumes at {at:.2} s of audio");
    assert!((2.9..3.6).contains(&at), "two seconds recorded plus the one-second gap, got {at}");
    sleep(Duration::from_millis(1500));
    let during = tap.lock().unwrap().len();
    sleep(Duration::from_millis(1500));
    assert_eq!(tap.lock().unwrap().len(), during, "nothing may be captured while paused");
    assert_eq!(rec.pause().unwrap(), at, "pausing twice changes nothing");
    rec.resume().unwrap();
    sleep(Duration::from_secs(2));
    let tracks = rec.tracks.clone();
    rec.stop().unwrap();
    let mut lengths = Vec::new();
    for t in &tracks {
        let r = hound::WavReader::open(dir.join(t)).unwrap();
        let secs = r.duration() as f64 / audio::RATE as f64;
        println!("{t}: {secs:.2} s");
        assert!((4.8..5.8).contains(&secs), "{t} should hold about five seconds, not eight: {secs}");
        lengths.push(r.duration());
    }
    assert!(lengths.iter().all(|l| *l == lengths[0]), "tracks differ in length: {lengths:?}");
    assert_eq!(tap.lock().unwrap().len() as u32, lengths[0], "the live buffer matches the file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_continued_recording_keeps_true_times_and_its_own_files() {
    use crate::store::{self, Meta, Pause, Session};
    assert_eq!(store::track_file("mic", 1), "mic.wav");
    assert_eq!(store::track_file("system", 3), "system-3.wav");
    // Ten minutes recorded from 10:00 with a five-minute pause at 2:00,
    // continued at 14:30 the same day and again at 09:00 the next.
    let meta = Meta {
        started_at: "2026-12-26T10:00:00".into(),
        pauses: vec![Pause { at: 120.0, secs: 300.0 }, Pause { at: 630.0, secs: 60.0 }],
        sessions: vec![
            Session { started_at: "2026-12-26T14:30:00".into(), offset: 600.0, ..Default::default() },
            Session { started_at: "2026-12-27T09:00:00".into(), offset: 900.0, ..Default::default() },
        ],
        ..Default::default()
    };
    assert_eq!((meta.parts(), meta.offset(1), meta.offset(2), meta.offset(3)), (3, 0.0, 600.0, 900.0));
    let clock = stt::Clock::of(&meta);
    let seg = |start: f64, text: &str| stt::Segment { start, end: start + 2.0, speaker: "Me".into(), text: text.into() };
    let md = stt::to_markdown(&[seg(10.0, "one"), seg(130.0, "two"), seg(598.0, "three"), seg(600.5, "four"), seg(640.0, "five"), seg(905.0, "six")], clock);
    let stamps: Vec<&str> = md.lines().filter(|l| !l.is_empty()).map(|l| &l[3..11]).collect();
    // The second part starts at 14:30:00 whatever was paused before it, a
    // pause inside it moves only what follows, and the third is next day.
    assert_eq!(stamps, ["10:00:10", "10:07:10", "10:14:58", "14:30:00", "14:31:40", "09:00:05"]);
    // Written and read back unchanged; a plain recording has no such field.
    let again: Meta = serde_json::from_str(&serde_json::to_string(&meta).unwrap()).unwrap();
    assert_eq!(again.sessions, meta.sessions);
    assert!(!serde_json::to_string(&Meta::default()).unwrap().contains("sessions"));
}

#[test]
fn a_new_voice_in_a_later_part_gets_a_free_number() {
    let earlier = vec![
        stt::Segment { start: 0.0, end: 5.0, speaker: "Me".into(), text: "a".into() },
        stt::Segment { start: 5.0, end: 9.0, speaker: "Speaker 1".into(), text: "b".into() },
        stt::Segment { start: 9.0, end: 14.0, speaker: "Priya".into(), text: "c".into() },
    ];
    let mut prints = speakers::Fingerprints::new();
    prints.insert("Priya".into(), vec![1.0, 0.0]);
    let (known, taken) = speakers::carry(&prints, &earlier, "Me", &[speakers::Known { name: "Priya".into(), sum: vec![0.0, 1.0] }, speakers::Known { name: "Ravi".into(), sum: vec![0.5, 0.5] }]);
    assert_eq!(taken, ["Priya", "Speaker 1"]);
    // This recording's own Priya comes before the remembered one.
    assert_eq!(known.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Priya", "Ravi"]);
    assert_eq!(known[0].sum, [1.0, 0.0]);
    let mut all = prints.clone();
    let mut later = speakers::Fingerprints::new();
    later.insert("Priya".into(), vec![1.0, 1.0]);
    later.insert("Speaker 2".into(), vec![0.0, 3.0]);
    speakers::merge(&mut all, later);
    assert_eq!(all["Priya"], [2.0, 1.0]);
    assert_eq!(all["Speaker 2"], [0.0, 3.0]);
    // Without voice separation everyone on the other side stays "Others".
    let mut plain = vec![stt::Segment { start: 0.0, end: 30.0, speaker: "Others".into(), text: "x".into() }];
    speakers::finish(&mut plain, "Me", None, &known, &taken);
    assert_eq!(plain[0].speaker, "Others");
}

#[test]
fn playback_mixes_the_tracks_and_parts_into_one_file() {
    use crate::playback::Mix;
    use crate::store::{self, Meta, Session};
    let dir = std::env::temp_dir().join(format!("potluck-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, samples: &[i16]| {
        let spec = hound::WavSpec { channels: 1, sample_rate: audio::RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(dir.join(name), spec).unwrap();
        for s in samples {
            w.write_sample(*s).unwrap();
        }
        w.finalize().unwrap();
    };
    let second = audio::RATE as usize;
    write("mic.wav", &vec![100; second]);
    write("system.wav", &vec![30_000; second]);
    // The second part has one track only, and begins half a second after the first ends.
    write(&store::track_file("mic", 2), &vec![-7; second]);
    let meta = Meta { sessions: vec![Session { offset: 1.5, ..Default::default() }], ..Default::default() };
    let mix = Mix::open(&dir, &meta);
    assert_eq!(mix.secs(), 2.5);
    assert_eq!(mix.len(), 44 + 2 * 40_000);

    // The whole file reads back as a WAV a player understands.
    let whole = mix.read(0, mix.len()).unwrap();
    let mut reader = hound::WavReader::new(std::io::Cursor::new(&whole)).unwrap();
    assert_eq!((reader.spec().channels, reader.spec().sample_rate, reader.spec().bits_per_sample), (1, audio::RATE, 16));
    let samples: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
    assert_eq!(samples.len(), 40_000);
    assert_eq!(samples[0], 30_100, "the two tracks are added");
    assert_eq!(samples[second + 10], 0, "silence between the parts");
    assert_eq!(samples[second + second / 2], -7, "the later part sits at its offset");

    // Any slice of it matches the whole, wherever it begins and ends.
    for (a, b) in [(0, 44), (10, 50), (43, 47), (45, 1001), (32_043, 32_050), (79_999, 80_044)] {
        assert_eq!(mix.read(a, b).unwrap(), whole[a as usize..b as usize], "bytes {a}..{b}");
    }
    assert!(mix.read(mix.len(), mix.len() + 10).is_err());

    // Loud tracks clip rather than wrap around.
    write("mic.wav", &vec![30_000; second]);
    let loud = Mix::open(&dir, &meta).read(44, 46).unwrap();
    assert_eq!(i16::from_le_bytes([loud[0], loud[1]]), i16::MAX);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paragraphs_begin_where_the_transcript_says() {
    let segs = vec![
        stt::Segment { start: 0.0, end: 2.0, speaker: "Me".into(), text: "a".into() },
        stt::Segment { start: 2.2, end: 4.0, speaker: "Me".into(), text: "b".into() },
        stt::Segment { start: 4.5, end: 6.0, speaker: "Others".into(), text: "c".into() },
        stt::Segment { start: 20.0, end: 22.0, speaker: "Others".into(), text: "d".into() },
    ];
    let clock = stt::Clock::from(0.0);
    let starts: Vec<f64> = stt::paragraphs(&segs, &clock).iter().map(|(first, _)| first.start).collect();
    assert_eq!(starts, [0.0, 4.5, 20.0]);
    // One mark for each time-stamped paragraph of the written transcript.
    assert_eq!(stt::to_markdown(&segs, clock).matches("**[").count(), starts.len());
}

#[test]
fn the_window_gets_the_audio_in_the_ranges_it_asks_for() {
    use crate::playback::respond;
    use crate::store::{self, Meta};
    use tauri::http::{header, StatusCode};
    let root = std::env::temp_dir().join(format!("potluck-serve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let meta = Meta { id: "2026-01-01_10-00-00".into(), ..Default::default() };
    store::save(&root, &meta).unwrap();
    let spec = hound::WavSpec { channels: 1, sample_rate: audio::RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(root.join(&meta.id).join("mic.wav"), spec).unwrap();
    for i in 0..audio::RATE {
        w.write_sample((i % 100) as i16).unwrap();
    }
    w.finalize().unwrap();
    let len = 44 + 2 * audio::RATE as u64;
    let text = |r: &tauri::http::Response<Vec<u8>>, name| r.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();

    // A player first asks for the start, then for wherever it seeks to.
    let first = respond(&root, &meta.id, Some("bytes=0-1"));
    assert_eq!(first.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(text(&first, header::CONTENT_RANGE), format!("bytes 0-1/{len}"));
    assert_eq!(first.body(), b"RI");
    let rest = respond(&root, &meta.id, Some("bytes=44-"));
    assert_eq!(text(&rest, header::CONTENT_RANGE), format!("bytes 44-{}/{len}", len - 1));
    assert_eq!(rest.body().len() as u64, len - 44);
    assert_eq!(&rest.body()[2..4], 1i16.to_le_bytes());
    assert_eq!(respond(&root, &meta.id, Some("bytes=-4")).body().len(), 4);
    assert_eq!(respond(&root, &meta.id, None).status(), StatusCode::OK);
    assert_eq!(respond(&root, &meta.id, Some(&format!("bytes={len}-"))).status(), StatusCode::RANGE_NOT_SATISFIABLE);
    // Nothing outside the recordings folder, and nothing for a recording with no audio.
    assert_eq!(respond(&root, "../etc", Some("bytes=0-1")).status(), StatusCode::NOT_FOUND);
    store::save(&root, &Meta { id: "empty".into(), ..Default::default() }).unwrap();
    assert_eq!(respond(&root, "empty", Some("bytes=0-1")).status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_recording_cut_short_is_warned_about_once() {
    use crate::store::{self, Meta};
    let root = std::env::temp_dir().join(format!("potluck-recover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let id = "2026-01-01_10-00-00";
    // Closed mid-processing five times over, as an older version left it.
    let before = Meta { id: id.into(), status: "transcribing".into(), warnings: vec![store::INTERRUPTED.to_string(); 4], ..Default::default() };
    store::save(&root, &before).unwrap();
    store::recover(&root);
    let after = store::load(&root, id).unwrap();
    assert_eq!(after.status, "recorded");
    assert_eq!(after.warnings, vec![store::INTERRUPTED.to_string()]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn parakeet_lines_and_languages() {
    use crate::parakeet::{lines, unknown_languages};
    let t = |s: f64, e: f64, w: &str| (s, e, w.to_string());
    let got = lines(&[t(0.0, 0.2, " Hel"), t(0.2, 0.4, "lo"), t(0.4, 0.5, "."), t(0.6, 0.8, " Next"), t(3.0, 3.2, " Later"), t(3.2, 3.3, " on")]);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], (0.0, 0.8, "Hello. Next".to_string()));
    assert_eq!(got[1], (3.0, 3.3, "Later on".to_string()));
    // A long line ends at the next full stop, not in the middle of a sentence.
    let long = lines(&[t(0.0, 0.5, " One"), t(0.6, 12.5, " two"), t(12.5, 12.6, "."), t(12.7, 12.9, " Three")]);
    assert_eq!(long.iter().map(|l| l.2.as_str()).collect::<Vec<_>>(), ["One two.", "Three"]);
    assert!(unknown_languages("auto").is_empty());
    assert!(unknown_languages("en, fr").is_empty());
    assert_eq!(unknown_languages("hi, en"), ["hi"]);

    // A language Parakeet does not know goes to a downloaded Whisper model.
    let dir = std::env::temp_dir().join(format!("potluck-models-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(stt::model_for(&dir, stt::PARAKEET, "en").unwrap(), stt::PARAKEET);
    assert_eq!(stt::model_for(&dir, "small", "hi").unwrap(), "small");
    assert!(stt::model_for(&dir, stt::PARAKEET, "hi").unwrap_err().to_string().contains("no Whisper model is downloaded"));
    std::fs::write(dir.join("ggml-tiny.bin"), b"x").unwrap();
    std::fs::write(dir.join("ggml-small.bin"), b"x").unwrap();
    assert_eq!(stt::model_for(&dir, stt::PARAKEET, "hi, en").unwrap(), "small");
    assert_eq!(stt::model_name("small"), "Whisper Small");
    assert_eq!(stt::model_name("large-v3-turbo-q5"), "Whisper Large v3 Turbo, compressed");
    assert_eq!(stt::model_name(stt::PARAKEET), "Parakeet v3");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn tinyasr_models_and_languages() {
    use crate::tiny;
    let stems = |setting: &str| tiny::packs_for(setting).iter().map(|p| p.stem).collect::<Vec<_>>();
    // Every model has its own file.
    let files: std::collections::HashSet<_> = tiny::PACKS.iter().map(|p| p.file()).collect();
    assert_eq!(files.len(), tiny::PACKS.len());
    assert_eq!(stt::model_name(tiny::ID), "TinyASR");

    // The models follow the languages spoken: as few as cover them, and
    // the one for English when none is named.
    assert_eq!(stems("auto"), ["en-ru-uk"]);
    assert_eq!(stems("en"), ["en-ru-uk"]);
    assert_eq!(stems("en, es"), ["en-es-it-pt"]);
    assert_eq!(stems("hi"), ["hi-mr-ur"]);
    assert_eq!(stems("en, hi, ta"), ["en-ru-uk", "hi-mr-ur", "ta-te-kn-ml"]);
    assert_eq!(stems("fa, en"), ["en-fa"]);
    // A language no model knows is left out, and reported.
    assert_eq!(stems("mt, en"), ["en-ru-uk"]);
    assert_eq!(stt::unknown_languages(tiny::ID, "mt, en, hi"), ["mt"]);
    assert!(stt::unknown_languages(tiny::ID, "auto").is_empty());
    assert!(stt::unknown_languages("small", "mt").is_empty());

    // Each model's file and the two shared ones, downloaded compressed.
    let files = tiny::downloads("en, hi");
    assert_eq!(files.iter().map(|f| f.1.as_str()).collect::<Vec<_>>(), ["en-ru-uk.tzf", "hi-mr-ur.tzf", "silero_vad.onnx", "tinylid.bin"]);
    assert!(files.iter().all(|f| f.0.starts_with("https://raw.githubusercontent.com/dkaraush/tinyasr/") && f.0.ends_with(&format!("/models/{}.gz", f.1)) && f.2 > 1_000_000));

    // It is ready for a language only with that language's model, and what
    // is still to download is only what is missing.
    let dir = std::env::temp_dir().join(format!("potluck-tiny-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tinyasr")).unwrap();
    for file in ["en-ru-uk.tzf", "silero_vad.onnx", "tinylid.bin"] {
        std::fs::write(dir.join("tinyasr").join(file), b"x").unwrap();
    }
    assert!(stt::downloaded(&dir, tiny::ID, "auto") && stt::downloaded(&dir, tiny::ID, "ru"));
    assert!(!stt::downloaded(&dir, tiny::ID, "en, hi"));
    assert_eq!(stt::to_download(&dir, tiny::ID, "en, hi"), 31_845_599);
    assert_eq!(stt::to_download(&dir, tiny::ID, "en"), 0);
    // A language no model knows goes to a downloaded Whisper model.
    assert_eq!(stt::model_for(&dir, tiny::ID, "ru").unwrap(), tiny::ID);
    assert!(stt::model_for(&dir, tiny::ID, "mt").unwrap_err().to_string().starts_with("TinyASR cannot transcribe \"mt\""));
    std::fs::write(dir.join("ggml-base.bin"), b"x").unwrap();
    assert_eq!(stt::model_for(&dir, tiny::ID, "mt").unwrap(), "base");
    // Deleting it removes every model.
    stt::delete_model(&dir, tiny::ID).unwrap();
    assert!(!dir.join("tinyasr").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Transcribes a WAV file with TinyASR. TINY_DIR is the folder its models
/// are in, TINY_WAV a 16 kHz mono recording and TINY_LANG the languages
/// spoken in it, as in Settings ("en, hi").
#[test]
#[ignore]
fn tinyasr() {
    let dir = PathBuf::from(std::env::var("TINY_DIR").expect("set TINY_DIR"));
    let wav = PathBuf::from(std::env::var("TINY_WAV").expect("set TINY_WAV"));
    let setting = std::env::var("TINY_LANG").unwrap_or("auto".into());
    let allowed: Vec<String> = setting.split(',').map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty() && c != "auto").collect();
    let samples: Vec<i16> = hound::WavReader::open(&wav).unwrap().into_samples::<i16>().map(|s| s.unwrap()).collect();
    let started = std::time::Instant::now();
    let tiny = crate::tiny::Tiny::load(&dir, &setting).unwrap();
    let mut last = None;
    let lines = tiny.transcribe(&samples, &allowed, &mut last, false).unwrap();
    println!("{} lines in {:.1} s, ending in {last:?}", lines.len(), started.elapsed().as_secs_f64());
    let english = lines.iter().filter(|l| l.2.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_ascii())).count();
    println!("{english} of them in Latin letters only");
    for (start, end, text) in lines.iter().take(40) {
        println!("{start:7.2} {end:7.2}  {text}");
    }
    assert!(!lines.is_empty() && lines.windows(2).all(|w| w[0].0 <= w[1].0));
}

/// Transcribes a WAV file with Parakeet. PARAKEET_DIR is the model's
/// folder and PARAKEET_WAV a 16 kHz mono recording.
#[test]
#[ignore]
fn parakeet() {
    let dir = PathBuf::from(std::env::var("PARAKEET_DIR").expect("set PARAKEET_DIR"));
    let wav = PathBuf::from(std::env::var("PARAKEET_WAV").expect("set PARAKEET_WAV"));
    let samples: Vec<i16> = hound::WavReader::open(wav).unwrap().into_samples::<i16>().map(|s| s.unwrap()).collect();
    let started = std::time::Instant::now();
    let mut model = crate::parakeet::Parakeet::load(&dir).unwrap();
    let loaded = started.elapsed();
    let step = crate::audio::RATE as usize * 30;
    for (i, piece) in samples.chunks(step).enumerate() {
        for (s, e, text) in model.transcribe(piece).unwrap() {
            println!("[{:7.2} {:7.2}] {text}", s + i as f64 * 30.0, e + i as f64 * 30.0);
        }
    }
    eprintln!("load {:.1?}, transcribe {:.1?} for {} s", loaded, started.elapsed() - loaded, samples.len() / crate::audio::RATE as usize);
}

#[test]
fn codex_models_are_the_listed_ones_in_order() {
    let text = r#"{"models":[
        {"slug":"hidden","visibility":"hide","priority":1},
        {"slug":"second","visibility":"list","priority":5},
        {"slug":"first","visibility":"list","priority":2},
        {"visibility":"list","priority":3}]}"#;
    assert_eq!(crate::cli::codex_models_in(text), ["first", "second"]);
    assert!(crate::cli::codex_models_in("not json").is_empty());
    assert!(crate::cli::codex_models_in("{}").is_empty());

    let said = r#"ERROR: {"type":"error","status":400,"error":{"type":"invalid_request_error","message":"The 'x' model is \"not\" supported.","code":"model_not_found"}}"#;
    assert_eq!(crate::cli::stated_reason(said).as_deref(), Some("The 'x' model is \"not\" supported."));
    assert_eq!(crate::cli::stated_reason("command not found"), None);
}

/// A streamed reply from a real server: STREAM_MODEL names a model on the
/// local Ollama, or with STREAM_URL on another OpenAI-compatible server.
#[test]
#[ignore]
fn notes_stream() {
    let model = std::env::var("STREAM_MODEL").expect("STREAM_MODEL");
    let mut cfg = crate::config::LlmConfig { model, ..Default::default() };
    if let Ok(url) = std::env::var("STREAM_URL") {
        cfg.base_url = url;
    }
    let seen = std::sync::Mutex::new((0usize, String::new()));
    let on_text = |t: &str| {
        let mut seen = seen.lock().unwrap();
        *seen = (seen.0 + 1, t.to_string());
    };
    let http = reqwest::Client::new();
    let started = std::time::Instant::now();
    let out = tauri::async_runtime::block_on(crate::llm::complete_streamed(crate::llm::Writer { http: &http, cfg: &cfg, cloud: None }, "Answer in Markdown.", "List five fruits, one per bullet, each with a short reason to eat it.", Some(&on_text))).unwrap();
    let (times, last) = seen.lock().unwrap().clone();
    eprintln!("{times} updates in {:.1?}\n{out}", started.elapsed());
    assert!(times > 3, "the reply arrived in {times} pieces");
    assert_eq!(out, last);
}

#[test]
fn streamed_notes_are_read_piece_by_piece() {
    // A chunk can end inside a line, and inside a character.
    let body = "data: {\"choices\":[{\"delta\":{\"content\":\"नम\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"स्ते\"}}]}\n\ndata: [DONE]\n\n".as_bytes();
    let mut sse = crate::llm::Sse::default();
    let mut text = String::new();
    for chunk in body.chunks(7) {
        for v in sse.feed(chunk) {
            text.push_str(v["choices"][0]["delta"]["content"].as_str().unwrap_or(""));
        }
    }
    assert_eq!(text, "नमस्ते");
    assert!(sse.seen);
    let mut plain = crate::llm::Sse::default();
    assert!(plain.feed(b"{\"choices\":[]}\n").is_empty() && !plain.seen);

    use crate::cli::{claude_line, ClaudeLine};
    assert!(matches!(claude_line(r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hi"}}}"#), ClaudeLine::More(t) if t == "Hi"));
    assert!(matches!(claude_line(r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"x"}}}"#), ClaudeLine::Other));
    assert!(matches!(claude_line(r#"{"type":"result","is_error":false,"result":"All of it"}"#), ClaudeLine::Done(t) if t == "All of it"));
    assert!(matches!(claude_line("not json"), ClaudeLine::Other));

    use crate::speakers::draft;
    assert_eq!(draft("# Title\n\n- point"), "# Title\n\n- point");
    assert_eq!(draft("# Title\n\nSPEAK"), "# Title");
    assert_eq!(draft("# Title\n\nSPEAKERS: {\"Speaker 1\": \"As"), "# Title");
    assert_eq!(draft("# Title\n\nSpeakers agreed"), "# Title\n\nSpeakers agreed");
}

#[test]
fn tags_are_kept_clean_and_renamed_everywhere() {
    use crate::store::{self, Meta};
    let given = ["  Client  A ", "#hiring", "client a", "", "Hiring"].map(String::from);
    assert_eq!(store::clean_tags(given), ["Client A", "hiring"]);
    assert_eq!(store::clean_tags((0..20).map(|i| format!("t{i}"))).len(), 12);

    let root = std::env::temp_dir().join(format!("potluck-tags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (id, tags) in [("a", vec!["Work", "Hiring"]), ("b", vec!["work"]), ("c", vec![])] {
        std::fs::create_dir_all(root.join(id)).unwrap();
        store::save(&root, &Meta { id: id.into(), tags: tags.into_iter().map(String::from).collect(), ..Default::default() }).unwrap();
    }
    let (counts, untagged) = store::tag_counts(&store::list(&root));
    // The spelling is the one on the first recording listed.
    assert_eq!(counts.iter().map(|c| (c.0.to_lowercase(), c.1)).collect::<Vec<_>>(), [("work".to_string(), 2), ("hiring".to_string(), 1)]);
    assert_eq!(untagged, 1);
    // Renaming onto a tag the recording already has leaves it once.
    assert_eq!(store::rename_tag(&root, "WORK", "Hiring").unwrap(), 2);
    assert_eq!(store::load(&root, "a").unwrap().tags, ["Hiring"]);
    assert_eq!(store::load(&root, "b").unwrap().tags, ["Hiring"]);
    // An empty name removes the tag, and a file without tags has no "tags" key.
    assert_eq!(store::rename_tag(&root, "hiring", "").unwrap(), 2);
    assert!(store::load(&root, "a").unwrap().tags.is_empty());
    assert!(!std::fs::read_to_string(root.join("a").join("meta.json")).unwrap().contains("tags"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_note_needs_no_recording() {
    use crate::store;
    let root = std::env::temp_dir().join(format!("potluck-note-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap().and_hms_opt(19, 30, 0).unwrap();
    let first = store::new_text(&root, at, "", "New note", true).unwrap();
    assert_eq!((first.id.as_str(), first.title.as_str(), first.status.as_str()), ("2026-12-26_19-30-00", "New note", "done"));
    // A second one in the same second gets a folder of its own.
    let second = store::new_text(&root, at, "  Plan  ", "New note", true).unwrap();
    assert_eq!((second.id.as_str(), second.title.as_str()), ("2026-12-26_19-30-01", "Plan"));
    let saved = store::load(&root, &first.id).unwrap();
    assert!(saved.note && saved.tracks.is_empty());
    // Entries that are not notes do not carry the mark in their file.
    let other = store::new_text(&root, at, "From an assistant", "x", false).unwrap();
    assert!(!std::fs::read_to_string(root.join(&other.id).join("meta.json")).unwrap().contains("\"note\""));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn search_finds_words_in_notes_and_transcripts() {
    use crate::{search, store};
    assert_eq!(search::terms("Pricing  decided \"next  Quarter\" notes"), ["pric", "decid", "next quarter", "note"]);
    // Short words and words in other scripts are looked for as typed.
    assert_eq!(search::terms("bus this बैठक"), ["bus", "this", "बैठक"]);
    let root = std::env::temp_dir().join(format!("potluck-search-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let at = |h| chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap().and_hms_opt(h, 0, 0).unwrap();
    let call = store::new_text(&root, at(9), "Vendor call", "x", false).unwrap();
    std::fs::write(root.join(&call.id).join("notes.md"), "## Decisions\n\n- We **decided** to hold the price until March.\n- İstanbul office opens later.\n").unwrap();
    std::fs::write(root.join(&call.id).join("transcript.md"), "**[00:00:00] Me:** Hello all.\n\n**[00:12:40] Others:** Their prices went up, so pricing is the open question for the next\nquarter.\n\n").unwrap();
    let note = store::new_text(&root, at(10), "Pricing ideas", "x", true).unwrap();
    std::fs::write(root.join(&note.id).join("notes.md"), "Nothing settled.").unwrap();
    let mut tagged = store::new_text(&root, at(11), "Standup", "x", false).unwrap();
    tagged.tags = vec!["Budget".into()];
    store::save(&root, &tagged).unwrap();

    // Every word has to be somewhere in the recording; endings and case do not matter.
    let (terms, hits) = search::find(&root, "PRICE decide", 10, 3);
    assert_eq!(terms, ["pric", "decid"]);
    assert_eq!(hits.iter().map(|h| h.meta.id.as_str()).collect::<Vec<_>>(), [call.id.as_str()]);
    let hit = &hits[0];
    assert_eq!(hit.count, 4);
    let shown: Vec<(&str, Option<&str>, String)> = hit.excerpts.iter().map(|e| (e.place, e.at.as_deref(), e.text())).collect();
    assert_eq!(shown, [
        ("notes", None, "We decided to hold the price until March.".to_string()),
        ("transcript", Some("00:12:40"), "Others: Their prices went up, so pricing is the open question for the next".to_string()),
    ]);
    let marked: Vec<&str> = hit.excerpts.iter().flat_map(|e| &e.parts).filter(|p| p.hit).map(|p| p.text.as_str()).collect();
    assert_eq!(marked, ["decided", "price", "prices", "pricing"]);
    assert_eq!((hit.excerpts[1].n, hit.excerpts[1].total), (0, 2));

    // A title or a tag is enough, and the newest comes first.
    let (_, hits) = search::find(&root, "pricing", 10, 3);
    assert_eq!(hits.iter().map(|h| h.meta.title.as_str()).collect::<Vec<_>>(), ["Pricing ideas", "Vendor call"]);
    assert_eq!(hits[0].title, [search::Piece { text: "Pricing".into(), hit: true }, search::Piece { text: " ideas".into(), hit: false }]);
    assert_eq!(search::find(&root, "budget", 10, 3).1.len(), 1);
    // Words in quotes are found together, also across a line end.
    assert_eq!(search::find(&root, "\"next quarter\"", 10, 3).1.len(), 1);
    assert!(search::find(&root, "\"quarter next\"", 10, 3).1.is_empty());
    // Letters whose small form is longer do not shift what is marked.
    let (_, hits) = search::find(&root, "office", 10, 3);
    assert_eq!(hits[0].excerpts[0].text(), "İstanbul office opens later.");
    assert!(search::find(&root, "  ", 10, 3).1.is_empty());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_note_or_an_import_can_be_given_its_real_date() {
    use crate::store;
    let root = std::env::temp_dir().join(format!("potluck-date-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let at = |d, h| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, 30, 0).unwrap();
    let older = store::new_text(&root, at(28, 9), "Older", "x", true).unwrap();
    let newer = store::new_text(&root, at(29, 9), "Newer", "x", true).unwrap();
    let titles = |root: &std::path::Path| store::list(root).iter().map(|m| m.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&root), ["Newer", "Older"]);
    // The list follows the date that was set; the folder keeps its name.
    let moved = store::set_started(&root, &newer.id, at(15, 14)).unwrap();
    assert_eq!((moved.id.as_str(), moved.started_at.as_str()), (newer.id.as_str(), "2026-12-15T14:30:00"));
    assert_eq!(titles(&root), ["Older", "Newer"]);

    // An imported recording: its title, while still the date, and the times
    // in its transcript move with it.
    let mut file = store::new_text(&root, at(29, 10), "", &crate::pipeline::default_title("2026-12-29T10:30:00"), false).unwrap();
    file.imported = true;
    file.tracks = vec!["system.wav".into()];
    store::save(&root, &file).unwrap();
    let said = [stt::Segment { start: 65.0, end: 67.0, speaker: "Speaker 1".into(), text: "Hello.".into() }];
    std::fs::write(root.join(&file.id).join("transcript.json"), serde_json::to_string(&said).unwrap()).unwrap();
    let moved = store::set_started(&root, &file.id, at(18, 16)).unwrap();
    assert_eq!(moved.title, "Recording - 18 Dec 2026, 16:30");
    assert_eq!(store::read_text(&root, &file.id, "transcript.md"), "**[16:31:05] Speaker 1:** Hello.\n\n");

    // What was recorded here started when it started.
    let mut live = store::new_text(&root, at(29, 11), "Call", "x", false).unwrap();
    live.tracks = vec!["mic.wav".into(), "system.wav".into()];
    store::save(&root, &live).unwrap();
    assert!(store::set_started(&root, &live.id, at(1, 1)).is_err());
    assert!(!live.movable() && older.movable());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn untouched_notes_instructions_move_to_the_new_default() {
    assert!(config::DEFAULT_PROMPT.contains("## Risks and constraints") && config::DEFAULT_PROMPT.contains("each with the reason given for it"));
    let path = std::env::temp_dir().join(format!("potluck-prompt-{}.json", std::process::id()));
    // What 0.12 saved for someone who never edited the instructions.
    assert!(config::DEFAULT_PROMPT.contains("## Action items\nGrouped by owner") && config::DEFAULT_PROMPT.contains("### <owner>\n- [ ] task"));
    assert!(config::DEFAULT_PROMPT.contains("*<date, time and length of the meeting>*\n\n## Attendees\n"));
    let earlier = config::DEFAULT_PROMPT.replace(", without attendee names>\n*<date, time and length of the meeting>*\n\n## Attendees\nBullets, one for each person, named as in the transcript.", ">").replace("Grouped by owner, one heading for each person; tasks nobody took go under \"Unassigned\".\n### <owner>\n- [ ] task", "- [ ] Owner - task").replace(", each with the reason given for it", "").replace("## Risks and constraints\nBullets: limits, costs, dependencies and anything that cannot be undone, or \"None raised\".\n\n", "");
    assert!(!earlier.contains("Risks") && earlier.contains("## Action items\n- [ ] Owner - task (due date if mentioned)"));
    std::fs::write(&path, serde_json::json!({ "notes_prompt": earlier }).to_string()).unwrap();
    assert_eq!(config::Config::load(&path).notes_prompt, config::DEFAULT_PROMPT);
    // Instructions someone wrote themselves are left alone.
    std::fs::write(&path, serde_json::json!({ "notes_prompt": format!("{earlier} Be brief.") }).to_string()).unwrap();
    assert!(config::Config::load(&path).notes_prompt.ends_with("Be brief."));
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn every_page_of_a_pdf_gets_the_date_and_its_number() {
    use lopdf::{dictionary, Document, Object, Stream};
    // A two-page file of the plainest kind.
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let kids: Vec<Object> = (0..2)
        .map(|_| {
            let content = doc.add_object(Stream::new(dictionary! {}, b"q 2 0 0 2 0 0 cm".to_vec()));
            doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "Contents" => content }).into()
        })
        .collect();
    doc.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => 2, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()] }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let mut plain = Vec::new();
    doc.save_to(&mut plain).unwrap();

    // Pages with nothing drawn on them are told apart from a real export.
    assert!(export::is_blank(&plain).unwrap());
    assert!(export::is_blank(b"%PDF-1.5 half written").is_err());
    if let Ok(real) = std::env::var("POTLUCK_PDF") {
        assert!(!export::is_blank(&std::fs::read(real).unwrap()).unwrap());
    }

    let done = export::foot_pages(&plain, "29 Dec 2026 at 11:31\u{202f}AM · 28 min (थ)", 48.0, 28.0).unwrap();
    let doc = Document::load_mem(&done).unwrap();
    let pages = doc.get_pages();
    assert_eq!(pages.len(), 2);
    for (n, id) in pages {
        let text = String::from_utf8_lossy(&doc.get_page_content(id)).into_owned();
        // The page's own drawing is closed off before the line is written.
        assert!(text.starts_with("q\n") && text.contains("cm\nQ\nq\nBT"), "{text}");
        assert!(text.contains(&format!("(Page {n} of 2) Tj")), "{text}");
        assert!(text.contains("1 0 0 1 48.00 28.00 Tm\n(29 Dec 2026 at 11:31 AM "), "{text}");
        // Brackets are escaped, and letters the font cannot write are left out.
        assert!(text.contains("28 min \\(\\)) Tj"), "{text}");
        assert!(doc.get_page_fonts(id).unwrap().contains_key(&b"PotluckFoot"[..]));
    }
    // What is not a PDF is refused, so the file is left as it was.
    assert!(export::foot_pages(b"not a pdf", "x", 48.0, 28.0).is_err());
}

#[test]
fn the_notes_writer_is_told_the_date_and_length() {
    let meta = |secs: f64| crate::store::Meta { started_at: "2026-12-29T11:31:02".into(), duration_secs: secs, ..Default::default() };
    assert!(crate::pipeline::about(&meta(1704.7)).contains("it started on Tuesday, 29 December 2026 at 11:31 and ran for 28 min."));
    assert!(crate::pipeline::about(&meta(3600.0)).contains("ran for 1 h."));
    assert!(crate::pipeline::about(&meta(5400.0)).contains("ran for 1 h 30 min."));
    assert!(crate::pipeline::about(&meta(20.0)).contains("ran for 1 min."));
    // Text an assistant added has a date and no length.
    assert!(crate::pipeline::about(&meta(0.0)).contains("at 11:31. Use this"));
}

#[test]
fn setup_suggests_what_suits_the_computer() {
    use crate::machine::{advise, gigabytes, windows_facts, Machine};
    let mac = |ram_gb| Machine { os: "macOS", cores: 8, ram_gb, apple_silicon: true, ..Default::default() };
    assert_eq!((advise(&mac(24)).local, advise(&mac(24)).model), (true, "large-v3-turbo-q5"));
    assert_eq!(advise(&mac(4)).model, "small");
    // Memory that could not be read does not count against the computer.
    assert_eq!(advise(&mac(0)).model, "large-v3-turbo-q5");
    let pc = |cores, ram_gb| Machine { os: "Windows", cores, ram_gb, ..Default::default() };
    assert_eq!((advise(&pc(12, 16)).local, advise(&pc(12, 16)).model), (true, crate::stt::PARAKEET));
    assert!(!advise(&pc(4, 16)).local);
    assert!(!advise(&pc(12, 8)).local);
    assert!(advise(&pc(4, 8)).why.contains("4 processor threads and 8 GB"));

    assert_eq!(gigabytes(17_179_869_184), 16);
    assert_eq!(gigabytes(16_909_135_872), 16);
    let (cpu, ram, gpu) = windows_facts(r#"{"cpu":"Intel(R) Core(TM) i7-1165G7 ","ram":16909135872,"gpu":["Intel(R) Iris(R) Xe Graphics","NVIDIA GeForce MX450"]}"#);
    assert_eq!((cpu.as_str(), ram, gpu.len()), ("Intel(R) Core(TM) i7-1165G7", 16, 2));
    assert_eq!(windows_facts(r#"{"cpu":"x","ram":8e9,"gpu":"One chip"}"#).2, vec!["One chip".to_string()]);
    assert_eq!(windows_facts("not json"), (String::new(), 0, Vec::new()));
}

#[test]
fn setup_is_offered_only_to_a_fresh_install() {
    use crate::config::Config;
    assert!(!Config::default().setup_done);
    // Settings saved before the setup existed have no such line.
    let old: Config = serde_json::from_str(r#"{"my_name":"Sam"}"#).unwrap();
    assert!(old.setup_done);
    let unfinished: Config = serde_json::from_str(r#"{"setup_done":false}"#).unwrap();
    assert!(!unfinished.setup_done);
}

/// Prints what the setup would show on this computer:
/// cargo test --release this_computer -- --ignored --nocapture
#[test]
#[ignore]
fn this_computer() {
    let m = crate::machine::look();
    println!("{m:?}\n{:?}", crate::machine::advise(&m));
    assert!(m.cores > 0);
}

/// Stamps a PDF from elsewhere, to look at the result:
/// POTLUCK_PDF=in.pdf POTLUCK_PDF_OUT=out.pdf [POTLUCK_PDF_FOOT=text] cargo test stamp_a_pdf -- --ignored
#[test]
#[ignore]
fn stamp_a_pdf() {
    let (Ok(from), Ok(to)) = (std::env::var("POTLUCK_PDF"), std::env::var("POTLUCK_PDF_OUT")) else { return };
    const MM: f32 = 72.0 / 25.4;
    let done = export::foot_pages(&std::fs::read(from).unwrap(), &std::env::var("POTLUCK_PDF_FOOT").unwrap_or("29 Dec 2026 at 11:31\u{202f}AM · 28 min".into()), 17.0 * MM, 10.0 * MM).unwrap();
    std::fs::write(to, done).unwrap();
}

#[test]
fn cloud_address_must_be_https_unless_it_is_this_computer() {
    use crate::cloud::base;
    assert_eq!(base("https://cloud.example.com").unwrap(), "https://cloud.example.com/api");
    // A trailing slash, or the /api part given already, comes to the same address.
    assert_eq!(base(" https://cloud.example.com/api/ ").unwrap(), "https://cloud.example.com/api");
    assert_eq!(base("http://localhost:18080").unwrap(), "http://localhost:18080/api");
    assert_eq!(base("http://127.0.0.1:18080/").unwrap(), "http://127.0.0.1:18080/api");
    // The token would travel in the clear.
    assert!(base("http://cloud.example.com").is_err());
    assert!(base("http://localhost.example.com").is_err());
    assert!(base("cloud.example.com").is_err());
    assert!(base("").is_err());
}

#[test]
fn cloud_refusals_are_read_as_the_contract_gives_them() {
    use crate::cloud::{refusal, signed_out};
    let r = refusal(429, Some("42"), r#"{"detail":{"error":"too_soon","message":"A code was just sent. Wait a moment before asking again."}}"#);
    assert_eq!((r.status, r.error.as_str(), r.wait), (429, "too_soon", 42));
    assert_eq!(r.to_string(), "A code was just sent. Wait a moment before asking again.");
    // The framework's own refusal has a list for its detail, and a gateway may answer with a page.
    for body in [r#"{"detail":[{"loc":["body","email"],"msg":"Field required"}]}"#, "<html>Bad Gateway</html>", ""] {
        let r = refusal(502, None, body);
        assert_eq!((r.error.as_str(), r.wait), ("", 0));
        assert!(r.message.contains("502"), "{}", r.message);
    }
    let ended = refusal(401, None, r#"{"detail":{"error":"signed_out","message":"Sign in to Potluck Cloud."}}"#);
    assert!(signed_out(&ended.into()));
    // A wrong code is also a 401, and must not end a sign-in.
    let wrong = refusal(401, None, r#"{"detail":{"error":"wrong_code","message":"That code is wrong or has expired."}}"#);
    assert!(!signed_out(&wrong.into()));
    assert!(!signed_out(&anyhow::anyhow!("offline")));
}

#[test]
fn cloud_sign_in_never_goes_in_the_settings_file() {
    let dir = std::env::temp_dir().join(format!("potluck-cloud-{}", std::process::id()));
    let path = dir.join("config.json");
    let mut cfg = config::Config::default();
    cfg.cloud.server = "https://cloud.example.com".into();
    cfg.cloud.email = "ana@example.com".into();
    cfg.cloud.token = "pc_secret".into();
    cfg.save(&path).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(!written.contains("pc_secret") && !written.contains("token"), "{written}");
    let back = config::Config::load(&path);
    assert_eq!((back.cloud.server.as_str(), back.cloud.email.as_str(), back.cloud.token.as_str()), ("https://cloud.example.com", "ana@example.com", ""));
    // What the window is given has no token either.
    assert!(!serde_json::to_string(&cfg).unwrap().contains("pc_secret"));
    // A settings file from before Potluck Cloud has no such part, and none is shown.
    std::fs::write(&path, r#"{"my_name":"Ana"}"#).unwrap();
    assert!(config::Config::load(&path).cloud.server.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

fn cloud_ticket(server: &str, seed: &str, kind: char) -> crate::cloud::Ticket {
    let cfg = config::CloudConfig { server: server.into(), email: String::new(), token: "pc_test".into() };
    crate::cloud::Ticket::new(&cfg, "2027-01-01_10-00-00", seed, kind).unwrap()
}

#[test]
fn cloud_work_needs_a_server_and_a_sign_in() {
    use crate::cloud::Ticket;
    let mut cfg = config::CloudConfig::default();
    assert!(Ticket::new(&cfg, "r", "s", 't').err().unwrap().to_string().contains("not available"));
    cfg.server = "https://cloud.example.com".into();
    assert!(Ticket::new(&cfg, "r", "s", 't').err().unwrap().to_string().contains("not signed in"));
    cfg.token = "pc_x".into();
    assert!(Ticket::new(&cfg, "r", "s", 't').is_ok());
}

#[test]
fn cloud_requests_get_the_same_names_when_the_same_work_is_sent_again() {
    let names = |seed: &str, kind: char, work: [&[u8]; 2]| {
        let t = cloud_ticket("https://cloud.example.com", seed, kind);
        work.map(|w| t.key(w))
    };
    let first = names("seed", 't', [b"one", b"two"]);
    // A second try of the same recording: nothing is paid for twice.
    assert_eq!(first, names("seed", 't', [b"one", b"two"]));
    // Two pieces that sound the same are still two pieces.
    let same = names("seed", 't', [b"one", b"one"]);
    assert_ne!(same[0], same[1]);
    // Other work, another kind of work and a later run never share a name.
    assert_ne!(first[1], names("seed", 't', [b"one", b"TWO"])[1]);
    assert_ne!(first, names("seed", 'n', [b"one", b"two"]));
    assert_ne!(first, names(&crate::cloud::fresh(), 't', [b"one", b"two"]));
    assert_ne!(crate::cloud::fresh(), crate::cloud::fresh());
    assert!(cloud_ticket("https://cloud.example.com", &crate::cloud::fresh(), 't').key(b"x").len() <= 200);
}

#[test]
fn cloud_work_is_sent_again_only_when_that_can_help() {
    use crate::cloud::{again, refusal};
    let secs = |status, wait: Option<&str>, error: &str, tries| {
        let body = format!(r#"{{"detail": {{"error": "{error}", "message": "m"}}}}"#);
        again(&anyhow::Error::from(refusal(status, wait, &body)), tries).map(|d| d.as_secs())
    };
    // Too many at once: wait as long as the server says, within reason.
    assert_eq!(secs(429, Some("5"), "busy", 0), Some(5));
    assert_eq!(secs(429, Some("900"), "busy", 0), Some(30));
    // The hour's requests are used up: wait only when the hour is nearly over.
    assert_eq!(secs(429, Some("40"), "too_many", 0), Some(40));
    assert_eq!(secs(429, Some("1800"), "too_many", 0), None);
    assert_eq!(secs(409, None, "in_progress", 3), Some(5));
    assert!(secs(502, None, "failed", 0).is_some());
    assert_eq!(secs(502, None, "failed", 2), None);
    // Nothing is gained by asking again for these.
    for (status, error) in [(402, "no_funds"), (401, "signed_out"), (403, "blocked"), (503, "not_set_up"), (413, "too_big")] {
        assert_eq!(secs(status, None, error, 0), None, "{error}");
    }
    // A connection that failed is tried again, a few times.
    assert!(again(&anyhow::anyhow!("no connection"), 0).is_some());
    assert!(again(&anyhow::anyhow!("no connection"), 2).is_none());
    // A refusal is still found when the error says what was being done.
    let wrapped = anyhow::Error::from(refusal(401, None, r#"{"detail": {"error": "signed_out", "message": "m"}}"#)).context("transcribing mic.wav");
    assert!(crate::cloud::signed_out(&wrapped));
}

/// A stand-in for Potluck Cloud on this computer: answers each request in
/// turn with the next canned answer, and keeps what it was sent.
fn cloud_stand_in(answers: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        let mut got = Vec::new();
        for answer in answers {
            let (mut conn, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0u8; 8192];
            loop {
                let n = conn.read(&mut buf).unwrap();
                request.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&request).to_string();
                let Some(head) = text.find("\r\n\r\n") else { continue };
                let length = text[..head].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                if n == 0 || request.len() >= head + 4 + length {
                    break;
                }
            }
            got.push(String::from_utf8_lossy(&request).to_string());
            conn.write_all(answer.as_bytes()).unwrap();
        }
        got
    });
    (server, served)
}

fn http_answer(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

fn header(request: &str, name: &str) -> String {
    request.lines().find_map(|l| l.to_lowercase().starts_with(&format!("{name}:")).then(|| l[name.len() + 1..].trim().to_string())).unwrap_or_default()
}

#[test]
fn cloud_transcription_waits_when_busy_and_sends_the_piece_again_under_the_same_name() {
    let busy = http_answer("429 Too Many Requests", "Retry-After: 1\r\n", r#"{"detail": {"error": "busy", "message": "Too many requests are running."}}"#);
    let done = http_answer("200 OK", "", r#"{"text": "Good morning. Shall we start?", "segments": [{"id": 0, "start": 0.0, "end": 2.4, "text": "Good morning."}, {"id": 1, "start": 2.4, "end": 5.1, "text": " Shall we start?"}], "duration": 5.1}"#);
    let broke = http_answer("402 Payment Required", "", r#"{"detail": {"error": "no_funds", "message": "Your wallet does not cover this."}}"#);
    let (server, served) = cloud_stand_in(vec![busy, done, broke]);
    let ticket = cloud_ticket(&server, "seed", 't');
    let http = reqwest::Client::new();
    let (v, refused) = tauri::async_runtime::block_on(async {
        let v = crate::cloud::transcribe(&http, &ticket, b"RIFF-one".to_vec(), Some("en".into())).await.unwrap();
        (v, crate::cloud::transcribe(&http, &ticket, b"RIFF-two".to_vec(), None).await.unwrap_err())
    });
    assert_eq!(v["segments"].as_array().unwrap().len(), 2);
    // An empty wallet is told to the person in the server's words, and not tried again.
    assert_eq!(refused.to_string(), "Your wallet does not cover this.");
    let got = served.join().unwrap();
    assert!(got[0].starts_with("POST /api/v1/audio/transcriptions "), "{}", &got[0][..60]);
    assert_eq!(header(&got[0], "authorization"), "Bearer pc_test");
    assert_eq!(header(&got[0], "x-recording-id"), "2027-01-01_10-00-00");
    let name = header(&got[0], "idempotency-key");
    assert!(name.starts_with("seed-t0-"), "{name}");
    assert_eq!(header(&got[1], "idempotency-key"), name);
    assert!(header(&got[2], "idempotency-key").starts_with("seed-t1-"));
    assert!(got[0].contains("name=\"language\"") && !got[2].contains("name=\"language\""));
}

#[test]
fn cloud_notes_are_read_as_they_are_written_and_asked_for_again_when_they_stop_part_way() {
    let piece = |text: &str| format!("data: {{\"choices\": [{{\"index\": 0, \"delta\": {{\"content\": \"{text}\"}}}}]}}\n\n");
    let failed = format!("{}data: {{\"error\": {{\"error\": \"failed\", \"message\": \"The notes stopped part of the way through.\"}}}}\n\n", piece("# Half"));
    let whole = format!(
        "data: {{\"choices\": [{{\"index\": 0, \"delta\": {{\"role\": \"assistant\", \"content\": \"\"}}}}]}}\n\n{}{}data: {{\"choices\": [{{\"index\": 0, \"delta\": {{}}, \"finish_reason\": \"stop\"}}]}}\n\ndata: {{\"choices\": [], \"usage\": {{\"total_tokens\": 12}}}}\n\ndata: [DONE]\n\n",
        piece("# Budget"),
        piece(" review")
    );
    let stream = "Content-Type: text/event-stream\r\n";
    // A stream that simply ends, with no closing count, was cut off on the way.
    let cut = http_answer("200 OK", stream, &piece("# Bud"));
    let (server, served) = cloud_stand_in(vec![http_answer("200 OK", stream, &failed), cut, http_answer("200 OK", stream, &whole)]);
    let ticket = cloud_ticket(&server, "seed", 'n');
    let seen = std::sync::Mutex::new(Vec::<String>::new());
    let on_text = |t: &str| seen.lock().unwrap().push(t.to_string());
    let http = reqwest::Client::new();
    let notes = tauri::async_runtime::block_on(crate::cloud::notes(&http, &ticket, "Write notes.", "Transcript:\n\nHello", Some(&on_text))).unwrap();
    assert_eq!(notes, "# Budget review");
    assert_eq!(seen.lock().unwrap().last().unwrap(), "# Budget review");
    let got = served.join().unwrap();
    assert!(got[0].starts_with("POST /api/v1/chat/completions "));
    let name = header(&got[0], "idempotency-key");
    assert!(name.starts_with("seed-n0-"));
    assert!(got.iter().all(|r| header(r, "idempotency-key") == name));
    // What may be written is always said, so the server sets aside no more than that.
    assert!(got[0].contains("\"max_tokens\":8000") && got[0].contains("\"stream\":true"), "{}", got[0]);
    assert!(!ticket.cut_short());
}

#[test]
fn cloud_notes_that_stop_at_a_limit_are_known_to_be_cut_short() {
    let piece = |text: &str| format!("data: {{\"choices\": [{{\"index\": 0, \"delta\": {{\"content\": \"{text}\"}}}}]}}\n\n");
    let ended = |why: &str| format!("{}data: {{\"choices\": [{{\"index\": 0, \"delta\": {{}}, \"finish_reason\": \"{why}\"}}]}}\n\ndata: {{\"choices\": [], \"usage\": {{\"total_tokens\": 9}}}}\n\ndata: [DONE]\n\n", piece("# Budget"));
    let stream = "Content-Type: text/event-stream\r\n";
    let plain = "{\"choices\": [{\"message\": {\"content\": \"# Budget\"}, \"finish_reason\": \"length\"}]}";
    let (server, served) = cloud_stand_in(vec![http_answer("200 OK", stream, &ended("length")), http_answer("200 OK", stream, &ended("stop")), http_answer("200 OK", "Content-Type: application/json\r\n", plain)]);
    let ticket = cloud_ticket(&server, "seed", 'n');
    let on_text = |_: &str| {};
    let http = reqwest::Client::new();
    let write = |live: bool| tauri::async_runtime::block_on(crate::cloud::notes(&http, &ticket, "Write notes.", "Transcript:\n\nHello", if live { Some(&on_text) } else { None })).unwrap();
    assert_eq!(write(true), "# Budget");
    assert!(ticket.cut_short());
    // Notes written again to their end are no longer marked.
    assert_eq!(write(true), "# Budget");
    assert!(!ticket.cut_short());
    // The same is read from an answer that is not streamed.
    assert_eq!(write(false), "# Budget");
    assert!(ticket.cut_short());
    served.join().unwrap();
}

/// Signs in to a real Potluck Cloud server and out again, as the app does.
/// CLOUD_SERVER is its address, and CLOUD_CODE_FILE a file the server writes
/// each emailed code to, which a test server does in place of sending mail.
#[test]
#[ignore]
fn cloud_sign_in() {
    use crate::cloud;
    let server = std::env::var("CLOUD_SERVER").expect("CLOUD_SERVER");
    let code_file = std::env::var("CLOUD_CODE_FILE").expect("CLOUD_CODE_FILE");
    let email = format!("Tester+{}@Example.com", std::process::id());
    let http = reqwest::Client::new();
    tauri::async_runtime::block_on(async {
        let refused = |e: anyhow::Error| e.downcast::<cloud::Refused>().expect("a refusal from the server");
        let bad = refused(cloud::send_code(&http, &server, "not an email").await.unwrap_err());
        assert_eq!((bad.status, bad.error.as_str()), (422, "bad_email"));

        let sent = cloud::send_code(&http, &server, &email).await.unwrap();
        assert!(sent.expires_in > 0 && sent.retry_in > 0, "{sent:?}");
        // Asking again at once is refused, with how long to wait.
        let soon = refused(cloud::send_code(&http, &server, &email).await.unwrap_err());
        assert_eq!((soon.status, soon.error.as_str()), (429, "too_soon"));
        assert!(soon.wait > 0, "{soon:?}");

        let code = std::fs::read_to_string(&code_file).unwrap().trim().to_string();
        let wrong = if code == "000000" { "111111" } else { "000000" };
        let no = refused(cloud::verify(&http, &server, &email, wrong, "Test computer").await.err().unwrap());
        assert_eq!((no.status, no.error.as_str()), (401, "wrong_code"));

        let signed = cloud::verify(&http, &server, &email, &code, &cloud::device_name()).await.unwrap();
        assert!(signed.token.starts_with("pc_") && signed.new_account);
        // The server spells the address its own way.
        assert_eq!(signed.email, email.to_lowercase());
        assert_eq!(cloud::me(&http, &server, &signed.token).await.unwrap(), signed.email);

        cloud::sign_out(&http, &server, &signed.token).await.unwrap();
        let after = cloud::me(&http, &server, &signed.token).await.unwrap_err();
        assert!(cloud::signed_out(&after), "{after:#}");
        println!("signed in and out as {} from \"{}\"", signed.email, cloud::device_name());
    });
}

#[test]
fn a_recording_keeps_its_cloud_names_until_the_work_is_finished() {
    use crate::{
        pipeline::{cloud_done, cloud_try},
        store,
    };
    let root = std::env::temp_dir().join(format!("potluck-cloud-try-{}", std::process::id()));
    let id = "2027-01-01_10-00-00";
    std::fs::create_dir_all(store::dir(&root, id).unwrap()).unwrap();
    store::save(&root, &store::Meta { id: id.into(), title: "Call".into(), ..Default::default() }).unwrap();
    // A recording that never used Potluck Cloud says nothing about it.
    assert!(!std::fs::read_to_string(store::dir(&root, id).unwrap().join("meta.json")).unwrap().contains("cloud_try"));
    let first = cloud_try(&root, id).unwrap();
    // A try that follows a failed one sends the same names.
    assert_eq!(cloud_try(&root, id).unwrap(), first);
    assert_eq!(store::load(&root, id).unwrap().title, "Call");
    // Once the work is finished, anything sent later is new work.
    cloud_done(&root, id);
    assert!(store::load(&root, id).unwrap().cloud_try.is_none());
    // That it used Potluck Cloud is remembered for good, so its usage can be shown.
    assert!(store::load(&root, id).unwrap().cloud_used);
    assert_ne!(cloud_try(&root, id).unwrap(), first);
    // A call transcribed live is marked the same way, and only a recording that exists.
    let live = "2027-01-01_12-00-00";
    std::fs::create_dir_all(store::dir(&root, live).unwrap()).unwrap();
    store::save(&root, &store::Meta { id: live.into(), title: "Live".into(), ..Default::default() }).unwrap();
    assert!(!std::fs::read_to_string(store::dir(&root, live).unwrap().join("meta.json")).unwrap().contains("cloud_used"));
    crate::pipeline::cloud_used(&root, live);
    crate::pipeline::cloud_used(&root, "2027-01-01_13-00-00");
    let kept = store::load(&root, live).unwrap();
    assert!(kept.cloud_used && kept.cloud_try.is_none() && kept.title == "Live");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn only_a_web_page_is_ever_opened_for_potluck_cloud() {
    use crate::cloud::{encoded, openable};
    for good in ["https://rzp.io/i/AbCdEf", "https://example.com/cloud/terms.html", "http://localhost:18080/pay/1", "http://127.0.0.1:18099/api/payments/done"] {
        assert!(openable(good), "{good}");
    }
    // Anything else could start a program or open a file on this computer.
    for bad in ["", "https://", "https:///etc/passwd", "http://example.com/pay", "file:///Applications/Calculator.app", "/Applications/Calculator.app", "C:\\Windows\\System32\\calc.exe", "javascript:alert(1)", "https://rzp.io/i/a b", "https://rzp.io/i/a\nb", "-a Calculator", "http://localhost.example.com/pay"] {
        assert!(!openable(bad), "{bad}");
    }
    // A time goes into an address whole, with its plus sign and colons.
    assert_eq!(encoded("2026-12-31T10:24:40.123456+00:00"), "2026-12-31T10%3A24%3A40.123456%2B00%3A00");
}

#[test]
fn the_wallet_is_read_and_money_is_added_with_the_sign_in() {
    use crate::cloud;
    let account = http_answer("200 OK", "", r#"{"email": "ana@example.com", "balance_micros": 912500000, "free": {"stt_seconds": 1400, "notes_tokens": 0}, "prices": {"stt_second": 10000}}"#);
    let page = http_answer("200 OK", "", r#"{"items": [{"type": "topup", "at": "2026-12-30T16:02:10Z", "unit": "micros", "amount": 500000000, "topup_id": "5f0c", "receipt_number": "PC/2026-27/000042"}], "next_before": null}"#);
    let made = http_answer("200 OK", "", r#"{"id": "5f0c1d2e-0000-4000-8000-000000000001", "rupees": 500, "status": "created", "url": "https://rzp.io/i/AbCdEf", "expires_at": "2026-12-31T11:00:00Z", "paid_micros": 0, "receipt_number": null}"#);
    let paid = http_answer("200 OK", "", r#"{"id": "5f0c1d2e-0000-4000-8000-000000000001", "rupees": 500, "status": "paid", "url": "", "paid_micros": 500000000, "receipt_number": "PC/2026-27/000042", "balance_micros": 1412500000}"#);
    let receipt = http_answer("200 OK", "Content-Type: text/html\r\n", "<!doctype html><title>Receipt PC/2026-27/000042</title>");
    let refused = http_answer("422 Unprocessable Entity", "", r#"{"detail": {"error": "bad_amount", "message": "Add between ₹100 and ₹10,000."}}"#);
    let used = http_answer("200 OK", "", r#"{"recording_id": "2026-12-31_10-15-00", "charged_micros": 2480000, "first_at": "2026-12-31T10:20:11Z", "last_at": "2026-12-31T10:24:40Z", "transcription": {"requests": 3, "seconds": 1710, "free_seconds": 1400, "charged_micros": 2480000}, "notes": {"requests": 1, "tokens": 5850, "tokens_read": 5210, "tokens_written": 640, "free_tokens": 5850, "charged_micros": 0}}"#);
    let (server, served) = cloud_stand_in(vec![account, page, made, paid, receipt, refused, used]);
    let id = "5f0c1d2e-0000-4000-8000-000000000001";
    tauri::async_runtime::block_on(async {
        let http = reqwest::Client::new();
        assert_eq!(cloud::account(&http, &server, "tok").await.unwrap()["balance_micros"], 912500000i64);
        let listed = cloud::activity(&http, &server, "tok", Some("2026-12-31T10:24:40+00:00")).await.unwrap();
        assert_eq!(listed["items"][0]["receipt_number"], "PC/2026-27/000042");
        assert_eq!(cloud::start_topup(&http, &server, "tok", 500).await.unwrap()["url"], "https://rzp.io/i/AbCdEf");
        assert_eq!(cloud::topup(&http, &server, "tok", id).await.unwrap()["status"], "paid");
        assert!(cloud::receipt(&http, &server, "tok", id).await.unwrap().contains("Receipt PC/2026-27/000042"));
        // A refusal is told in the server's own words.
        let no = cloud::start_topup(&http, &server, "tok", 5).await.unwrap_err();
        assert_eq!(format!("{no:#}"), "Add between ₹100 and ₹10,000.");
        // A recording's id goes into the address encoded, whatever is in it.
        let usage = cloud::recording_usage(&http, &server, "tok", "2026-12-31_10-15-00 &x=1").await.unwrap();
        assert_eq!((usage["charged_micros"].as_i64(), usage["transcription"]["seconds"].as_i64()), (Some(2480000), Some(1710)));
        // An id that is not one the server gives never reaches an address.
        for bad in ["", "../account", "5f0c/receipt?x=1", "5f0c 1"] {
            assert!(cloud::topup(&http, &server, "tok", bad).await.is_err(), "{bad}");
            assert!(cloud::receipt(&http, &server, "tok", bad).await.is_err(), "{bad}");
        }
    });
    let got = served.join().unwrap();
    assert!(got.iter().all(|r| header(r, "authorization") == "Bearer tok"));
    let firsts: Vec<&str> = got.iter().map(|r| r.lines().next().unwrap()).collect();
    assert_eq!(
        firsts,
        [
            "GET /api/v1/account HTTP/1.1",
            "GET /api/v1/activity?limit=20&before=2026-12-31T10%3A24%3A40%2B00%3A00 HTTP/1.1",
            "POST /api/v1/wallet/topups HTTP/1.1",
            &format!("GET /api/v1/wallet/topups/{id} HTTP/1.1"),
            &format!("GET /api/v1/wallet/topups/{id}/receipt?format=html HTTP/1.1"),
            "POST /api/v1/wallet/topups HTTP/1.1",
            "GET /api/v1/usage/recording?id=2026-12-31_10-15-00%20%26x%3D1 HTTP/1.1",
        ]
    );
    assert!(got[2].ends_with(r#"{"rupees":500}"#));
}

#[test]
fn work_refused_for_an_empty_wallet_is_remembered_by_its_step() {
    use crate::{cloud::Refused, pipeline::waiting_for_funds, store};
    let broke = || anyhow::Error::new(Refused { status: 402, error: "no_funds".into(), message: "Your wallet does not cover this.".into(), wait: 0 });
    assert_eq!(waiting_for_funds(&broke()), Some("transcription"));
    assert_eq!(waiting_for_funds(&broke().context("part 2 of 3")), Some("transcription"));
    assert_eq!(waiting_for_funds(&broke().context("writing notes")), Some("notes"));
    // Any other failure is not waiting for money.
    let busy = anyhow::Error::new(Refused { status: 429, error: "busy".into(), message: "Busy.".into(), wait: 3 });
    assert_eq!(waiting_for_funds(&busy), None);
    assert_eq!(waiting_for_funds(&anyhow::anyhow!("no microphone")), None);
    // A recording that is not waiting says nothing about it in its file.
    let root = std::env::temp_dir().join(format!("potluck-needs-funds-{}", std::process::id()));
    let id = "2027-01-01_11-00-00";
    std::fs::create_dir_all(store::dir(&root, id).unwrap()).unwrap();
    let mut meta = store::Meta { id: id.into(), title: "Call".into(), ..Default::default() };
    store::save(&root, &meta).unwrap();
    assert!(!std::fs::read_to_string(store::dir(&root, id).unwrap().join("meta.json")).unwrap().contains("needs_funds"));
    meta.needs_funds = Some("notes".into());
    store::save(&root, &meta).unwrap();
    assert_eq!(store::load(&root, id).unwrap().needs_funds.as_deref(), Some("notes"));
    std::fs::remove_dir_all(&root).ok();
}

/// Transcribes a recording and writes notes through a real Potluck Cloud
/// server, with the app's own code. CLOUD_SERVER and CLOUD_CODE_FILE are as
/// for `cloud_sign_in`; CLOUD_WAV is a 16 kHz mono recording of speech. The
/// account is new, so the server must give new accounts a free allowance
/// that covers the recording at least twice, and no money.
#[test]
#[ignore]
fn cloud_work() {
    use crate::{cloud, llm};
    let server = std::env::var("CLOUD_SERVER").expect("CLOUD_SERVER");
    let code_file = std::env::var("CLOUD_CODE_FILE").expect("CLOUD_CODE_FILE");
    let wav = std::path::PathBuf::from(std::env::var("CLOUD_WAV").expect("CLOUD_WAV"));
    let email = format!("worker+{}@example.com", std::process::id());
    let http = reqwest::Client::new();
    let recording = "2027-01-01_10-00-00";
    tauri::async_runtime::block_on(async {
        cloud::send_code(&http, &server, &email).await.unwrap();
        let code = std::fs::read_to_string(&code_file).unwrap().trim().to_string();
        let token = cloud::verify(&http, &server, &email, &code, "Test computer").await.unwrap().token;
        let account = config::CloudConfig { server: server.clone(), email: email.clone(), token: token.clone() };
        let free = |unit: &'static str| {
            let (http, url, token) = (http.clone(), format!("{}/v1/account", cloud::base(&server).unwrap()), token.clone());
            async move { http.get(url).bearer_auth(token).send().await.unwrap().json::<serde_json::Value>().await.unwrap()["free"][unit].as_i64().unwrap() }
        };
        let heard = |seed: String| {
            let (account, http, wav) = (account.clone(), http.clone(), wav.clone());
            async move {
                let stt = config::SttConfig { service: "cloud".into(), provider: "cloud".into(), model: String::new(), ..Default::default() };
                let t = stt::Transcriber::new(stt, "en".into(), http, std::path::Path::new("/nonexistent")).await?;
                t.with_cloud(cloud::Ticket::new(&account, recording, &seed, 't')?).file(&wav, "Me", |_| {}).await
            }
        };

        let before = free("stt_seconds").await;
        let segments = heard("first".into()).await.unwrap();
        assert!(!segments.is_empty() && segments.iter().all(|s| s.speaker == "Me" && !s.text.is_empty()), "{}", segments.len());
        let used = before - free("stt_seconds").await;
        assert!(used > 0, "the recording was counted");
        println!("transcribed: {:?} ({used} s counted)", segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>());

        // The same work under the same names, as after a failure: done again, not paid again.
        assert_eq!(heard("first".into()).await.unwrap().len(), segments.len());
        assert_eq!(free("stt_seconds").await, before - used);
        // Transcribing it again on purpose is new work.
        heard("second".into()).await.unwrap();
        assert_eq!(free("stt_seconds").await, before - 2 * used);

        // Notes, as they are written.
        let tokens = free("notes_tokens").await;
        let seen = std::sync::Mutex::new(Vec::<String>::new());
        let on_text = |t: &str| seen.lock().unwrap().push(t.to_string());
        let ticket = cloud::Ticket::new(&account, recording, "first", 'n').unwrap();
        let cfg = config::LlmConfig { service: "cloud".into(), provider: "cloud".into(), model: String::new(), ..Default::default() };
        let by = llm::Writer { http: &http, cfg: &cfg, cloud: Some(&ticket) };
        let notes = llm::notes(by, config::DEFAULT_PROMPT, "**[10:00:01] Me:** Good morning everyone.", |_, _| {}, Some(&on_text)).await.unwrap();
        assert!(notes.starts_with("# "), "{notes}");
        assert!(seen.lock().unwrap().len() > 1, "the notes arrived in pieces");
        assert!(free("notes_tokens").await < tokens);
        println!("notes in {} pieces:\n{notes}", seen.lock().unwrap().len());

        // The server shows all of it under the recording.
        let usage = cloud::recording_usage(&http, &server, &token, recording).await.unwrap();
        println!("usage for the recording: {usage}");
        assert_eq!((usage["transcription"]["requests"].as_i64(), usage["notes"]["requests"].as_i64()), (Some(2), Some(1)), "{usage}");
        assert_eq!(usage["transcription"]["seconds"].as_i64(), Some(2 * used));
        assert!(usage["first_at"].is_string() && usage["charged_micros"].is_i64());
        // A recording the server has never heard of answers zeros, not an error.
        let none = cloud::recording_usage(&http, &server, &token, "never sent & odd").await.unwrap();
        assert_eq!((none["transcription"]["requests"].as_i64(), none["first_at"].is_null()), (Some(0), true), "{none}");

        // When the allowance runs out and the wallet is empty, the person is told in the server's words.
        let mut refused = None;
        for n in 0..20 {
            if let Err(e) = heard(format!("more-{n}")).await {
                refused = Some(e);
                break;
            }
        }
        let e = refused.expect("the allowance ran out");
        let no = e.chain().find_map(|c| c.downcast_ref::<cloud::Refused>()).expect("a refusal");
        assert_eq!((no.status, no.error.as_str()), (402, "no_funds"));
        println!("when it ran out: {e:#}");

        // A sign-in that has ended is recognised through the layers of the error.
        cloud::sign_out(&http, &server, &token).await.unwrap();
        let after = heard("after".into()).await.err().unwrap();
        assert!(cloud::signed_out(&after), "{after:#}");
    });
}

/// Reads the wallet, adds money and fetches the receipt through a real
/// Potluck Cloud server, with the app's own code. CLOUD_SERVER and
/// CLOUD_CODE_FILE are as for `cloud_sign_in`. The server's payment service
/// must be a stand-in that counts every page as paid once the file named by
/// CLOUD_PAY_FILE exists.
#[test]
#[ignore]
fn cloud_wallet() {
    use crate::cloud;
    let server = std::env::var("CLOUD_SERVER").expect("CLOUD_SERVER");
    let code_file = std::env::var("CLOUD_CODE_FILE").expect("CLOUD_CODE_FILE");
    let pay_file = std::env::var("CLOUD_PAY_FILE").expect("CLOUD_PAY_FILE");
    let email = format!("payer+{}@example.com", std::process::id());
    let http = reqwest::Client::new();
    tauri::async_runtime::block_on(async {
        cloud::send_code(&http, &server, &email).await.unwrap();
        let code = std::fs::read_to_string(&code_file).unwrap().trim().to_string();
        let token = cloud::verify(&http, &server, &email, &code, "Test computer").await.unwrap().token;

        let account = cloud::account(&http, &server, &token).await.unwrap();
        assert_eq!(account["email"], email.as_str());
        assert_eq!(account["balance_micros"], 0);
        assert!(account["free"]["stt_seconds"].as_i64().unwrap() > 0 && account["prices"]["stt_second"].as_f64().unwrap() > 0.0);
        let options = cloud::topup_options(&http, &server, &token).await.unwrap();
        assert_eq!(options["enabled"], true);
        let (least, most) = (options["min_rupees"].as_u64().unwrap(), options["max_rupees"].as_u64().unwrap());
        println!("wallet: {} micros, free {}, top-ups {least} to {most}, offered {}", account["balance_micros"], account["free"], options["suggested"]);

        // An amount outside the range is refused in words, and nothing is started.
        let no = cloud::start_topup(&http, &server, &token, most + 1).await.unwrap_err();
        assert_eq!(cloud::refused(&no).unwrap().error, "bad_amount");
        println!("refused: {no:#}");

        let made = cloud::start_topup(&http, &server, &token, least).await.unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        assert_eq!(made["status"], "created");
        assert!(cloud::openable(made["url"].as_str().unwrap()), "{}", made["url"]);
        // Unpaid: asking changes nothing, and there is no receipt yet.
        assert_eq!(cloud::topup(&http, &server, &token, &id).await.unwrap()["status"], "created");
        assert_eq!(cloud::refused(&cloud::receipt(&http, &server, &token, &id).await.unwrap_err()).unwrap().status, 404);

        // The person pays on the page. Asking is what brings the money in.
        std::fs::write(&pay_file, "paid").unwrap();
        let paid = cloud::topup(&http, &server, &token, &id).await.unwrap();
        std::fs::remove_file(&pay_file).ok();
        assert_eq!(paid["status"], "paid");
        assert_eq!(paid["balance_micros"].as_u64().unwrap(), least * 1_000_000);
        assert_eq!(cloud::account(&http, &server, &token).await.unwrap()["balance_micros"].as_u64().unwrap(), least * 1_000_000);
        let number = paid["receipt_number"].as_str().unwrap().to_string();
        println!("paid: {} micros in the wallet, receipt {number}", paid["balance_micros"]);

        // The top-up is in the list with what its receipt is asked for by.
        let listed = cloud::activity(&http, &server, &token, None).await.unwrap();
        let line = listed["items"].as_array().unwrap().iter().find(|i| i["type"] == "topup").expect("the top-up is listed");
        assert_eq!((line["topup_id"].as_str(), line["receipt_number"].as_str()), (Some(id.as_str()), Some(number.as_str())));
        let page = cloud::receipt(&http, &server, &token, &id).await.unwrap();
        assert!(page.contains(&number) && page.to_lowercase().contains("<html"), "{}", &page[..page.len().min(200)]);
        println!("receipt: {} bytes, names {number}", page.len());
        // The next page of the list is asked for with a time that has a plus sign in it.
        if let Some(before) = listed["next_before"].as_str() {
            cloud::activity(&http, &server, &token, Some(before)).await.unwrap();
        }
        let old = line["at"].as_str().unwrap();
        assert!(cloud::activity(&http, &server, &token, Some(old)).await.unwrap()["items"].as_array().unwrap().iter().all(|i| i["type"] != "topup"));

        // Someone else cannot see the payment or its receipt.
        let other = format!("other+{}@example.com", std::process::id());
        cloud::send_code(&http, &server, &other).await.unwrap();
        let code = std::fs::read_to_string(&code_file).unwrap().trim().to_string();
        let theirs = cloud::verify(&http, &server, &other, &code, "Test computer").await.unwrap().token;
        assert_eq!(cloud::refused(&cloud::topup(&http, &server, &theirs, &id).await.unwrap_err()).unwrap().status, 404);
        assert_eq!(cloud::refused(&cloud::receipt(&http, &server, &theirs, &id).await.unwrap_err()).unwrap().status, 404);
        // An ended sign-in is recognised from the wallet too.
        cloud::sign_out(&http, &server, &token).await.unwrap();
        assert!(cloud::signed_out(&cloud::account(&http, &server, &token).await.unwrap_err()));
    });
}
