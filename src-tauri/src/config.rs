use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

pub const DEFAULT_PROMPT: &str = "You write meeting notes from a transcript. The transcript labels the \
user's own microphone with their name and everyone else as \"Others\" (or \"Speaker 1\", \"Speaker 2\" when their voices could be told apart; use a real name instead when the conversation makes clear whose voice it is); it may contain recognition errors, \
so infer sensibly and never invent facts.\n\nWrite Markdown with exactly this structure:\n\n\
# <short descriptive meeting title, without attendee names>\n*<date, time and length of the meeting>*\n\n## Attendees\nBullets, one for each person, named as in the transcript.\n\n## Summary\n3-6 sentences.\n\n## Key points\nBullets grouped by topic.\n\n\
## Decisions\nBullets, each with the reason given for it, or \"None recorded\".\n\n\
## Risks and constraints\nBullets: limits, costs, dependencies and anything that cannot be undone, or \"None raised\".\n\n## Action items\nGrouped by owner, one heading for each person; tasks nobody took go under \"Unassigned\".\n### <owner>\n- [ ] task (due date if mentioned)\n\n\
## Open questions\nBullets, or \"None\".\n\nWrite in the language of the transcript.";

/// Instructions that were once the default. Settings that still hold one of
/// them word for word were never edited, so they move to the current ones.
const EARLIER_PROMPTS: [&str; 3] = [
    // On main after 0.12, never released: before the date line and attendees.
    "You write meeting notes from a transcript. The transcript labels the \
user's own microphone with their name and everyone else as \"Others\" (or \"Speaker 1\", \"Speaker 2\" when their voices could be told apart; use a real name instead when the conversation makes clear whose voice it is); it may contain recognition errors, \
so infer sensibly and never invent facts.\n\nWrite Markdown with exactly this structure:\n\n\
# <short descriptive meeting title>\n\n## Summary\n3-6 sentences.\n\n## Key points\nBullets grouped by topic.\n\n\
## Decisions\nBullets, each with the reason given for it, or \"None recorded\".\n\n\
## Risks and constraints\nBullets: limits, costs, dependencies and anything that cannot be undone, or \"None raised\".\n\n## Action items\nGrouped by owner, one heading for each person; tasks nobody took go under \"Unassigned\".\n### <owner>\n- [ ] task (due date if mentioned)\n\n\
## Open questions\nBullets, or \"None\".\n\nWrite in the language of the transcript.",
    // Up to 0.12.
    "You write meeting notes from a transcript. The transcript labels the \
user's own microphone with their name and everyone else as \"Others\" (or \"Speaker 1\", \"Speaker 2\" when their voices could be told apart; use a real name instead when the conversation makes clear whose voice it is); it may contain recognition errors, \
so infer sensibly and never invent facts.\n\nWrite Markdown with exactly this structure:\n\n\
# <short descriptive meeting title>\n\n## Summary\n3-6 sentences.\n\n## Key points\nBullets grouped by topic.\n\n\
## Decisions\nBullets, or \"None recorded\".\n\n## Action items\n- [ ] Owner - task (due date if mentioned)\n\n\
## Open questions\nBullets, or \"None\".\n\nWrite in the language of the transcript.",
    // On main for a day after 0.12, never released.
    "You write meeting notes from a transcript. The transcript labels the \
user's own microphone with their name and everyone else as \"Others\" (or \"Speaker 1\", \"Speaker 2\" when their voices could be told apart; use a real name instead when the conversation makes clear whose voice it is); it may contain recognition errors, \
so infer sensibly and never invent facts.\n\nWrite Markdown with exactly this structure:\n\n\
# <short descriptive meeting title>\n\n## Summary\n3-6 sentences.\n\n## Key points\nBullets grouped by topic.\n\n\
## Decisions\nBullets, each with the reason given for it, or \"None recorded\".\n\n\
## Risks and constraints\nBullets: limits, costs, dependencies and anything that cannot be undone, or \"None raised\".\n\n## Action items\n- [ ] Owner - task (due date if mentioned)\n\n\
## Open questions\nBullets, or \"None\".\n\nWrite in the language of the transcript.",
];

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct SttConfig {
    /// Which preset the Settings screen shows (openai, groq, custom, ...).
    pub service: String,
    /// local | openai | chat_audio | gemini
    pub provider: String,
    pub local_model: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            service: "local".into(),
            provider: "local".into(),
            local_model: "large-v3-turbo-q5".into(),
            base_url: "https://api.openai.com/v1".into(),
            api_key: String::new(),
            model: "whisper-1".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct LlmConfig {
    /// Which preset the Settings screen shows (openai, ollama, custom, ...).
    pub service: String,
    /// openai (any OpenAI-compatible server) | anthropic | gemini, or an
    /// assistant installed on this computer: claude_cli | codex_cli
    pub provider: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    /// Transcripts longer than this are summarised in parts first.
    pub max_chunk_chars: usize,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            service: "ollama".into(),
            provider: "openai".into(),
            base_url: "http://localhost:11434/v1".into(),
            api_key: String::new(),
            model: String::new(),
            max_chunk_chars: 60_000,
        }
    }
}

/// Potluck Cloud, the optional paid service. Nothing about it is shown
/// unless `server` is set.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct CloudConfig {
    /// The service's address. Empty in released builds until it opens; set
    /// by hand in the settings file to try it against a server.
    pub server: String,
    /// Who is signed in on this computer, or was last.
    pub email: String,
    /// This computer's sign-in. Kept in the system credential store, never
    /// in the settings file, and never given to the window.
    #[serde(skip)]
    pub token: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub output_dir: String,
    pub capture_mic: bool,
    pub capture_system: bool,
    pub auto_process: bool,
    /// Write notes from the transcript; off keeps the transcript only.
    pub write_notes: bool,
    /// Transcribe in the background while recording.
    pub live_transcribe: bool,
    /// true: text after each pause (a few seconds). false: every ~30 s.
    pub live_fast: bool,
    /// Drop words on my track that are the other side heard through speakers.
    pub remove_echo: bool,
    /// Tell the people on the other side apart by voice.
    pub separate_speakers: bool,
    /// "auto" or an ISO 639-1 code such as "en"
    pub language: String,
    pub my_name: String,
    /// System-wide keys that start or stop a recording, e.g. "Ctrl+Alt+R"; empty for none.
    pub shortcut: String,
    /// Let AI assistants on this computer read and add to meetings (`potluck mcp`).
    pub mcp_enabled: bool,
    /// Look for a newer version on GitHub when the app opens.
    pub check_updates: bool,
    /// The first-run setup has been finished or skipped. A settings file
    /// from before it existed has no such line, and counts as done.
    #[serde(default = "yes")]
    pub setup_done: bool,
    pub stt: SttConfig,
    pub llm: LlmConfig,
    pub notes_prompt: String,
    pub cloud: CloudConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            output_dir: String::new(),
            capture_mic: true,
            capture_system: true,
            auto_process: true,
            write_notes: true,
            live_transcribe: true,
            live_fast: true,
            remove_echo: true,
            separate_speakers: true,
            language: "auto".into(),
            my_name: "Me".into(),
            shortcut: "Ctrl+Alt+R".into(),
            mcp_enabled: false,
            check_updates: true,
            setup_done: false,
            stt: SttConfig::default(),
            llm: LlmConfig::default(),
            notes_prompt: DEFAULT_PROMPT.into(),
            cloud: CloudConfig::default(),
        }
    }
}

fn yes() -> bool {
    true
}

impl Config {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .map(|mut cfg| {
                if EARLIER_PROMPTS.contains(&cfg.notes_prompt.as_str()) {
                    cfg.notes_prompt = DEFAULT_PROMPT.into();
                }
                cfg
            })
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // API keys never go in this file: see secrets.rs.
        let mut on_disk = self.clone();
        on_disk.stt.api_key.clear();
        on_disk.llm.api_key.clear();
        std::fs::write(path, serde_json::to_string_pretty(&on_disk)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}
