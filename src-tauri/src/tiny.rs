//! TinyASR, by Dmitry Karaush: small speech models that run on the processor
//! alone. Each model is about 35 MB and knows a few related languages. The
//! models used are the ones that cover the languages the user speaks, and
//! each stretch of speech is written by the model for its language.

use std::path::Path;

use anyhow::{anyhow, Result};

use crate::{audio::RATE, parakeet};

/// The one entry in the list of models.
pub const ID: &str = "tinyasr";
/// The folder the models are kept in, inside the models folder.
pub const FOLDER: &str = "tinyasr";
/// The models as they were at the commit the copy of the library in
/// `vendor/tinyasr` was taken from.
pub const URL: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";
/// Files every model needs: one that tells speech from silence and one that
/// tells languages apart. (file name, size of the download in bytes)
pub const SHARED: &[(&str, u64)] = &[("silero_vad.onnx", 1_936_861), ("tinylid.bin", 3_878_012)];
/// The language used when the user names none.
const USUAL: &str = "en";

/// One model: a group of languages.
pub struct Pack {
    /// Its file is this with ".tzf" after it.
    pub stem: &'static str,
    /// Its languages by name.
    pub label: &'static str,
    /// The size of the download.
    pub bytes: u64,
    pub languages: &'static [&'static str],
}

impl Pack {
    pub fn file(&self) -> String {
        format!("{}.tzf", self.stem)
    }
}

/// Where several know a language, the first of them is used for it.
pub const PACKS: &[Pack] = &[
    Pack { stem: "en-ru-uk", label: "English, Russian, Ukrainian", bytes: 33400935, languages: &["en", "ru", "uk"] },
    Pack { stem: "en-km", label: "English, Khmer", bytes: 30127841, languages: &["en", "km"] },
    Pack { stem: "en-fa", label: "English, Persian", bytes: 30111631, languages: &["en", "fa"] },
    Pack { stem: "en-es-it-pt", label: "English, Spanish, Italian, Portuguese", bytes: 32201841, languages: &["en", "es", "it", "pt"] },
    Pack { stem: "hi-mr-ur", label: "Hindi, Marathi, Urdu", bytes: 31845599, languages: &["hi", "mr", "ur"] },
    Pack { stem: "am", label: "Amharic", bytes: 36730123, languages: &["am"] },
    Pack { stem: "ar", label: "Arabic", bytes: 31288207, languages: &["ar"] },
    Pack { stem: "be", label: "Belarusian", bytes: 36771925, languages: &["be"] },
    Pack { stem: "bn", label: "Bengali", bytes: 35834382, languages: &["bn"] },
    Pack { stem: "bg-sr-hr-bs-sl-mk", label: "Bulgarian, Serbian, Croatian, Bosnian, Slovenian, Macedonian", bytes: 36792926, languages: &["bg", "sr", "hr", "bs", "sl", "mk"] },
    Pack { stem: "my", label: "Burmese", bytes: 35838550, languages: &["my"] },
    Pack { stem: "yue", label: "Cantonese", bytes: 39728127, languages: &["yue"] },
    Pack { stem: "zh", label: "Chinese", bytes: 37248441, languages: &["zh"] },
    Pack { stem: "nl-sv-no-da-is-af", label: "Dutch, Swedish, Norwegian, Danish, Icelandic, Afrikaans", bytes: 38278216, languages: &["nl", "sv", "no", "da", "is", "af"] },
    Pack { stem: "fr-de", label: "French, German", bytes: 32274593, languages: &["fr", "de"] },
    Pack { stem: "ka-hy", label: "Georgian, Armenian", bytes: 36813389, languages: &["ka", "hy"] },
    Pack { stem: "el", label: "Greek", bytes: 35845004, languages: &["el"] },
    Pack { stem: "gu-bn-pa-si-or-as", label: "Gujarati, Bengali, Punjabi, Sinhala, Odia, Assamese", bytes: 38290793, languages: &["gu", "bn", "pa", "si", "or", "as"] },
    Pack { stem: "he", label: "Hebrew", bytes: 37799563, languages: &["he"] },
    Pack { stem: "hu-fi-et", label: "Hungarian, Finnish, Estonian", bytes: 37774766, languages: &["hu", "fi", "et"] },
    Pack { stem: "id-ms", label: "Indonesian, Malay", bytes: 31307751, languages: &["id", "ms"] },
    Pack { stem: "ja", label: "Japanese", bytes: 38764152, languages: &["ja"] },
    Pack { stem: "kk-ky", label: "Kazakh, Kyrgyz", bytes: 37766871, languages: &["kk", "ky"] },
    Pack { stem: "ko", label: "Korean", bytes: 37771646, languages: &["ko"] },
    Pack { stem: "ku", label: "Kurdish", bytes: 36787172, languages: &["ku"] },
    Pack { stem: "lt-lv", label: "Lithuanian, Latvian", bytes: 36807639, languages: &["lt", "lv"] },
    Pack { stem: "mn", label: "Mongolian", bytes: 36715471, languages: &["mn"] },
    Pack { stem: "fa", label: "Persian", bytes: 35815700, languages: &["fa"] },
    Pack { stem: "pl-cs-sk", label: "Polish, Czech, Slovak", bytes: 31813790, languages: &["pl", "cs", "sk"] },
    Pack { stem: "ro-sq", label: "Romanian, Albanian", bytes: 36809390, languages: &["ro", "sq"] },
    Pack { stem: "tg", label: "Tajik", bytes: 36742404, languages: &["tg"] },
    Pack { stem: "ta-te-kn-ml", label: "Tamil, Telugu, Kannada, Malayalam", bytes: 38749394, languages: &["ta", "te", "kn", "ml"] },
    Pack { stem: "tt-ba", label: "Tatar, Bashkir", bytes: 37754690, languages: &["tt", "ba"] },
    Pack { stem: "th-lo", label: "Thai, Lao", bytes: 36804890, languages: &["th", "lo"] },
    Pack { stem: "tr-az", label: "Turkish, Azerbaijani", bytes: 31313514, languages: &["tr", "az"] },
    Pack { stem: "tk", label: "Turkmen", bytes: 36778359, languages: &["tk"] },
    Pack { stem: "uz", label: "Uzbek", bytes: 34192850, languages: &["uz"] },
    Pack { stem: "vi", label: "Vietnamese", bytes: 36794081, languages: &["vi"] },
];

/// Every language some model knows.
pub fn languages() -> Vec<&'static str> {
    let mut all: Vec<&str> = PACKS.iter().flat_map(|p| p.languages.iter().copied()).collect();
    all.sort();
    all.dedup();
    all
}

fn codes(setting: &str) -> Vec<String> {
    setting.split(|c: char| c == ',' || c.is_whitespace()).map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty() && c != "auto").collect()
}

/// The codes in a language setting that no model knows.
pub fn unknown_languages(setting: &str) -> Vec<String> {
    let known = languages();
    codes(setting).into_iter().filter(|c| !known.contains(&c.as_str())).collect()
}

/// The models that between them know the languages in a setting, fewest
/// first: "en, ru" needs one and "en, hi, ta" three. With no language named
/// it is the one for English.
pub fn packs_for(setting: &str) -> Vec<&'static Pack> {
    let known = languages();
    let mut wanted: Vec<String> = codes(setting).into_iter().filter(|c| known.contains(&c.as_str())).collect();
    if wanted.is_empty() {
        wanted.push(USUAL.to_string());
    }
    let covers = |p: &Pack, wanted: &[String]| wanted.iter().filter(|c| p.languages.contains(&c.as_str())).count();
    let mut chosen = Vec::new();
    while !wanted.is_empty() {
        // The first of those that cover the most.
        let Some(best) = PACKS.iter().rev().max_by_key(|p| covers(p, &wanted)) else { break };
        wanted.retain(|c| !best.languages.contains(&c.as_str()));
        chosen.push(best);
    }
    chosen
}

/// What to download for a language setting: where each file comes from, the
/// name it is kept under, and the size of the download. Files are
/// downloaded compressed.
pub fn downloads(setting: &str) -> Vec<(String, String, u64)> {
    let own = packs_for(setting).into_iter().map(|p| (p.file(), p.bytes));
    own.chain(SHARED.iter().map(|f| (f.0.to_string(), f.1))).map(|(name, bytes)| (format!("{URL}/{name}.gz"), name, bytes)).collect()
}

/// A language code without the way of writing after it: "uz-Latn" is "uz".
fn plain(code: &str) -> String {
    code.split(['-', '_']).next().unwrap_or(code).to_lowercase()
}

/// Stretches of speech closer together than this are heard as one. Each
/// stretch already has a fifth of a second added at both ends, so this is a
/// pause of about 0.7 seconds.
const JOIN_SECS: f64 = 0.3;
/// A stretch shorter than this is too little to tell its language from, so
/// it takes the language of the speech before it.
const TELL_SECS: f64 = 1.5;
/// How sure the language of a stretch has to be, from 0 to 1: its share
/// among the languages the user speaks.
const SURE: f32 = 0.6;
/// How sure it has to be to leave the language the track is in: a speaker
/// changes language far less often than a short stretch is misheard.
const SURE_TO_SWITCH: f32 = 0.8;

pub struct Tiny {
    /// Each model with its languages, spelled as the model spells them.
    packs: Vec<(tinyasr::Models, Vec<String>)>,
    identifier: tinyasr::lid::Model,
}

impl Tiny {
    /// Loads the models for a language setting from the folder they are in.
    pub fn load(dir: &Path, setting: &str) -> Result<Self> {
        let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| anyhow!("could not read {}: {e}", dir.join(name).display()));
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let vad = read(SHARED[0].0)?;
        let mut packs = Vec::new();
        for pack in packs_for(setting) {
            let mut models = tinyasr::Models::load(tinyasr::Files { asr: &read(&pack.file())?, vad: &vad }).map_err(|e| anyhow!("could not load the model: {e}"))?;
            models.set_threads(threads);
            let languages = models.langs().iter().map(|l| l.to_string()).collect();
            packs.push((models, languages));
        }
        let mut identifier = tinyasr::lid::Model::from_bytes(&read(SHARED[1].0)?).map_err(|e| anyhow!("could not load the language model: {e}"))?;
        identifier.set_vad(&vad).map_err(|e| anyhow!("could not load the language model: {e}"))?;
        Ok(Self { packs, identifier })
    }

    /// The languages to choose among, each as (which model, the model's
    /// spelling of it): the ones the user allows, or the usual one.
    fn choices(&self, allowed: &[String]) -> Vec<(usize, String)> {
        let find = |code: &str| self.packs.iter().enumerate().find_map(|(i, p)| p.1.iter().find(|l| plain(l) == code).map(|l| (i, l.clone())));
        let mut found: Vec<(usize, String)> = allowed.iter().filter_map(|c| find(c)).collect();
        found.dedup();
        if found.is_empty() {
            found.extend(find(USUAL).or_else(|| self.packs.first().and_then(|p| p.1.first().map(|l| (0, l.clone())))));
        }
        found
    }

    /// Transcribes a stretch of audio into timed lines. With several
    /// languages allowed, each stretch of speech between pauses is written
    /// in the language heard in it. `last` is the language this track was
    /// last heard in. `quick` gives up some accuracy for speed.
    pub fn transcribe(&self, samples: &[i16], allowed: &[String], last: &mut Option<String>, quick: bool) -> Result<Vec<(f64, f64, String)>> {
        let audio: Vec<f32> = samples.iter().map(|s| *s as f32 / 32768.0).collect();
        let choices = self.choices(allowed);
        let Some(first) = choices.first() else { return Ok(Vec::new()) };
        if choices.len() == 1 {
            return self.run(&audio, 0, first, quick);
        }
        let rate = RATE as f64;
        let mut stretches: Vec<(usize, usize)> = Vec::new();
        for (start, end) in self.identifier.speech_ranges(&audio).unwrap_or_default() {
            match stretches.last_mut() {
                Some(before) if (start.saturating_sub(before.1)) as f64 / rate < JOIN_SECS => before.1 = end,
                _ => stretches.push((start, end)),
            }
        }
        let names: Vec<&str> = choices.iter().map(|c| c.1.as_str()).collect();
        let heard: Vec<Option<(usize, f32)>> = stretches
            .iter()
            .map(|&(start, end)| {
                if ((end - start) as f64 / rate) < TELL_SECS {
                    return None;
                }
                self.heard(&audio[start..end], &choices, &names)
            })
            .collect();
        // A stretch whose language could not be told takes the one before
        // it; at the start, the track's last, or else the one after it.
        let mut current = last.as_ref().and_then(|l| choices.iter().position(|c| &c.1 == l)).or_else(|| heard.iter().flatten().next().map(|h| h.0)).unwrap_or(0);
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for (&(start, end), told) in stretches.iter().zip(&heard) {
            current = told.filter(|t| t.0 == current || t.1 >= SURE_TO_SWITCH).map_or(current, |t| t.0);
            match runs.last_mut() {
                Some(run) if run.2 == current => run.1 = end,
                _ => runs.push((start, end, current)),
            }
        }
        let mut lines = Vec::new();
        for (start, end, choice) in runs {
            lines.extend(self.run(&audio[start..end], start, &choices[choice], quick)?);
        }
        if !stretches.is_empty() {
            *last = Some(choices[current].1.clone());
        }
        Ok(lines)
    }

    /// Which of the choices is spoken in a stretch, when that is clear, and
    /// how sure that is from 0 to 1.
    fn heard(&self, audio: &[f32], choices: &[(usize, String)], names: &[&str]) -> Option<(usize, f32)> {
        let speech = self.identifier.speech(audio);
        let speech = speech.as_deref().unwrap_or(audio);
        if speech.is_empty() {
            return None;
        }
        // Likelihoods over the languages allowed and "other". Sounding a
        // little like some other language should not count against the
        // ones the user speaks, so each is judged by its share among them.
        let likely = self.identifier.restrict(&self.identifier.predict(speech, tinyasr::lid::Mode::Fast), names);
        let share: Vec<f32> = choices
            .iter()
            .map(|c| self.identifier.languages().iter().zip(&likely).filter(|(l, _)| plain(l) == plain(&c.1)).map(|(_, p)| *p).sum())
            .collect();
        let total: f32 = share.iter().sum();
        let best = (0..share.len()).max_by(|&a, &b| share[a].total_cmp(&share[b]))?;
        (total > 0.0 && share[best] / total >= SURE).then(|| (best, share[best] / total))
    }

    /// One model on audio in one language. `from` is where the audio starts
    /// in the whole stretch, in samples.
    fn run(&self, audio: &[f32], from: usize, choice: &(usize, String), quick: bool) -> Result<Vec<(f64, f64, String)>> {
        let mut run = tinyasr::Transcription::new(&self.packs[choice.0].0, &choice.1, if quick { 1 } else { tinyasr::DEFAULT_BEAM }).map_err(|e| anyhow!(e))?;
        run.push(audio);
        run.finish();
        let offset = from as f64 / RATE as f64;
        let mut words = Vec::new();
        for piece in run {
            for word in piece {
                // Lines are built as Parakeet's are, where a new word starts with a space.
                words.push((offset + word.start as f64, offset + word.end as f64, if word.join { word.text } else { format!(" {}", word.text) }));
            }
        }
        Ok(parakeet::lines(&words))
    }
}
