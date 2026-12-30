//! TinyASR, by Dmitry Karaush: small speech models that run on the processor
//! alone. Each model is about 35 MB and knows a few related languages, and a
//! recording is transcribed in exactly one of them.

use std::path::Path;

use anyhow::{anyhow, Result};

use crate::parakeet;

/// The models as they were at the commit the copy of the library in
/// `vendor/tinyasr` was taken from.
pub const URL: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";
/// Files every model needs: one that tells speech from silence and one that
/// tells languages apart. (file name, size of the download in bytes)
pub const SHARED: &[(&str, u64)] = &[("silero_vad.onnx", 1_936_861), ("tinylid.bin", 3_878_012)];

/// One model: a group of languages.
pub struct Pack {
    pub id: &'static str,
    /// Where it is kept, inside the models folder.
    pub file: &'static str,
    pub label: &'static str,
    /// The size of the download.
    pub bytes: u64,
    pub languages: &'static [&'static str],
}

macro_rules! pack {
    ($stem:literal, $label:literal, $bytes:literal, [$($lang:literal),+]) => {
        Pack { id: concat!("tinyasr-", $stem), file: concat!("tinyasr/", $stem, ".tzf"), label: $label, bytes: $bytes, languages: &[$($lang),+] }
    };
}

pub const PACKS: &[Pack] = &[
    pack!("en-km", "TinyASR: English, Khmer", 30127841, ["en", "km"]),
    pack!("en-fa", "TinyASR: English, Persian", 30111631, ["en", "fa"]),
    pack!("en-ru-uk", "TinyASR: English, Russian, Ukrainian", 33400935, ["en", "ru", "uk"]),
    pack!("en-es-it-pt", "TinyASR: English, Spanish, Italian, Portuguese", 32201841, ["en", "es", "it", "pt"]),
    pack!("hi-mr-ur", "TinyASR: Hindi, Marathi, Urdu", 31845599, ["hi", "mr", "ur"]),
    pack!("am", "TinyASR: Amharic", 36730123, ["am"]),
    pack!("ar", "TinyASR: Arabic", 31288207, ["ar"]),
    pack!("be", "TinyASR: Belarusian", 36771925, ["be"]),
    pack!("bn", "TinyASR: Bengali", 35834382, ["bn"]),
    pack!("bg-sr-hr-bs-sl-mk", "TinyASR: Bulgarian, Serbian, Croatian, Bosnian, Slovenian, Macedonian", 36792926, ["bg", "sr", "hr", "bs", "sl", "mk"]),
    pack!("my", "TinyASR: Burmese", 35838550, ["my"]),
    pack!("yue", "TinyASR: Cantonese", 39728127, ["yue"]),
    pack!("zh", "TinyASR: Chinese", 37248441, ["zh"]),
    pack!("nl-sv-no-da-is-af", "TinyASR: Dutch, Swedish, Norwegian, Danish, Icelandic, Afrikaans", 38278216, ["nl", "sv", "no", "da", "is", "af"]),
    pack!("fr-de", "TinyASR: French, German", 32274593, ["fr", "de"]),
    pack!("ka-hy", "TinyASR: Georgian, Armenian", 36813389, ["ka", "hy"]),
    pack!("el", "TinyASR: Greek", 35845004, ["el"]),
    pack!("gu-bn-pa-si-or-as", "TinyASR: Gujarati, Bengali, Punjabi, Sinhala, Odia, Assamese", 38290793, ["gu", "bn", "pa", "si", "or", "as"]),
    pack!("he", "TinyASR: Hebrew", 37799563, ["he"]),
    pack!("hu-fi-et", "TinyASR: Hungarian, Finnish, Estonian", 37774766, ["hu", "fi", "et"]),
    pack!("id-ms", "TinyASR: Indonesian, Malay", 31307751, ["id", "ms"]),
    pack!("ja", "TinyASR: Japanese", 38764152, ["ja"]),
    pack!("kk-ky", "TinyASR: Kazakh, Kyrgyz", 37766871, ["kk", "ky"]),
    pack!("ko", "TinyASR: Korean", 37771646, ["ko"]),
    pack!("ku", "TinyASR: Kurdish", 36787172, ["ku"]),
    pack!("lt-lv", "TinyASR: Lithuanian, Latvian", 36807639, ["lt", "lv"]),
    pack!("mn", "TinyASR: Mongolian", 36715471, ["mn"]),
    pack!("fa", "TinyASR: Persian", 35815700, ["fa"]),
    pack!("pl-cs-sk", "TinyASR: Polish, Czech, Slovak", 31813790, ["pl", "cs", "sk"]),
    pack!("ro-sq", "TinyASR: Romanian, Albanian", 36809390, ["ro", "sq"]),
    pack!("tg", "TinyASR: Tajik", 36742404, ["tg"]),
    pack!("ta-te-kn-ml", "TinyASR: Tamil, Telugu, Kannada, Malayalam", 38749394, ["ta", "te", "kn", "ml"]),
    pack!("tt-ba", "TinyASR: Tatar, Bashkir", 37754690, ["tt", "ba"]),
    pack!("th-lo", "TinyASR: Thai, Lao", 36804890, ["th", "lo"]),
    pack!("tr-az", "TinyASR: Turkish, Azerbaijani", 31313514, ["tr", "az"]),
    pack!("tk", "TinyASR: Turkmen", 36778359, ["tk"]),
    pack!("uz", "TinyASR: Uzbek", 34192850, ["uz"]),
    pack!("vi", "TinyASR: Vietnamese", 36794081, ["vi"]),
];

pub fn pack(id: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|p| p.id == id)
}

/// Where a model's files come from, and the name each is kept under next
/// to the others. They are downloaded compressed.
pub fn downloads(pack: &Pack) -> Vec<(String, String)> {
    let own = pack.file.rsplit('/').next().unwrap_or(pack.file);
    std::iter::once(own).chain(SHARED.iter().map(|f| f.0)).map(|f| (format!("{URL}/{f}.gz"), f.to_string())).collect()
}

/// The codes in a language setting that a model does not know.
pub fn unknown_languages(pack: &Pack, setting: &str) -> Vec<String> {
    setting
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty() && c != "auto" && !pack.languages.contains(&c.as_str()))
        .collect()
}

/// A language code without the way of writing after it: "uz-Latn" is "uz".
fn plain(code: &str) -> String {
    code.split(['-', '_']).next().unwrap_or(code).to_lowercase()
}

pub struct Tiny {
    models: tinyasr::Models,
    identifier: tinyasr::lid::Model,
}

impl Tiny {
    /// `path` is the model's own file; the shared files are beside it.
    pub fn load(path: &Path) -> Result<Self> {
        let dir = path.parent().ok_or_else(|| anyhow!("the model has no folder"))?;
        let read = |p: &Path| std::fs::read(p).map_err(|e| anyhow!("could not read {}: {e}", p.display()));
        let (asr, vad) = (read(path)?, read(&dir.join(SHARED[0].0))?);
        let mut models = tinyasr::Models::load(tinyasr::Files { asr: &asr, vad: &vad }).map_err(|e| anyhow!("could not load the model: {e}"))?;
        models.set_threads(std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8));
        let mut identifier = tinyasr::lid::Model::from_bytes(&read(&dir.join(SHARED[1].0))?).map_err(|e| anyhow!("could not load the language model: {e}"))?;
        identifier.set_vad(&vad).map_err(|e| anyhow!("could not load the language model: {e}"))?;
        Ok(Self { models, identifier })
    }

    /// The model's languages that the user allows, in the model's own
    /// spelling; all of them when the user allows any, or none of these.
    pub fn candidates(&self, allowed: &[String]) -> Vec<String> {
        let all: Vec<String> = self.models.langs().iter().map(|l| l.to_string()).collect();
        let wanted: Vec<String> = all.iter().filter(|l| allowed.contains(&plain(l))).cloned().collect();
        if wanted.is_empty() { all } else { wanted }
    }

    /// Which of the candidates is spoken, and how sure that is from 0 to 1.
    /// None when no speech is heard.
    pub fn language(&self, samples: &[i16], candidates: &[String]) -> Option<(String, f32)> {
        let audio = floats(samples);
        let among: Vec<&str> = candidates.iter().map(String::as_str).collect();
        self.identifier.detect(&audio, &among)
    }

    /// Transcribes a stretch of audio in one language into timed lines.
    /// `quick` gives up some accuracy for speed.
    pub fn transcribe(&self, samples: &[i16], language: &str, quick: bool) -> Result<Vec<(f64, f64, String)>> {
        let mut run = tinyasr::Transcription::new(&self.models, language, if quick { 1 } else { tinyasr::DEFAULT_BEAM }).map_err(|e| anyhow!(e))?;
        run.push(&floats(samples));
        run.finish();
        let mut words = Vec::new();
        for piece in run {
            for word in piece {
                // Lines are built as Parakeet's are, where a new word starts with a space.
                words.push((word.start as f64, word.end as f64, if word.join { word.text } else { format!(" {}", word.text) }));
            }
        }
        Ok(parakeet::lines(&words))
    }
}

fn floats(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|s| *s as f32 / 32768.0).collect()
}
