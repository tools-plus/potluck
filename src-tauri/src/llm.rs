//! Text generation for meeting notes: any OpenAI-compatible server (OpenAI,
//! OpenRouter, Ollama, LM Studio, ...), Anthropic Claude, Google Gemini, or
//! an assistant installed on this computer (see cli.rs).

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};

use crate::config::LlmConfig;

pub const GEMINI_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

pub async fn check(resp: reqwest::Response) -> Result<Value> {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let short: String = body.chars().take(600).collect();
        return Err(anyhow!("HTTP {status}: {short}"));
    }
    serde_json::from_str(&body).with_context(|| format!("unexpected response: {}", body.chars().take(300).collect::<String>()))
}

pub fn openai_text(v: &Value) -> Result<String> {
    let content = &v["choices"][0]["message"]["content"];
    if let Some(s) = content.as_str() {
        return Ok(s.to_string());
    }
    if let Some(parts) = content.as_array() {
        let s: String = parts.iter().filter_map(|p| p["text"].as_str()).collect();
        if !s.is_empty() {
            return Ok(s);
        }
    }
    Err(anyhow!("the model returned no text"))
}

pub fn gemini_text(v: &Value) -> Result<String> {
    let s: String = v["candidates"][0]["content"]["parts"]
        .as_array()
        .map(|parts| parts.iter().filter_map(|p| p["text"].as_str()).collect())
        .unwrap_or_default();
    if s.is_empty() {
        return Err(anyhow!("the model returned no text ({})", v["promptFeedback"]));
    }
    Ok(s)
}

/// Called with the whole text written so far, each time more of it arrives.
pub type OnText<'a> = &'a (dyn Fn(&str) + Send + Sync);

/// Server-sent events, fed as the bytes arrive. A chunk can end in the middle
/// of a line or of a character, so only whole lines are read.
#[derive(Default)]
pub struct Sse {
    pending: Vec<u8>,
    pub seen: bool,
}

impl Sse {
    /// The JSON payloads of the `data:` lines completed by these bytes.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Value> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:") else { continue };
            self.seen = true;
            if let Ok(v) = serde_json::from_str(data.trim()) {
                out.push(v);
            }
        }
        out
    }
}

/// Reads a streamed reply. `piece` gives the new text in one event. A server
/// that ignores the request to stream and answers with one JSON body is read
/// with `whole` instead.
async fn streamed(
    mut resp: reqwest::Response,
    piece: impl Fn(&Value) -> Option<String>,
    whole: impl Fn(&Value) -> Result<String>,
    on_text: OnText<'_>,
) -> Result<String> {
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("HTTP {status}: {}", body.chars().take(600).collect::<String>()));
    }
    let (mut sse, mut raw, mut text) = (Sse::default(), Vec::new(), String::new());
    while let Some(chunk) = resp.chunk().await.context("the connection to the notes model was lost")? {
        if !sse.seen {
            raw.extend_from_slice(&chunk);
        }
        let before = text.len();
        for event in sse.feed(&chunk) {
            if !event["error"].is_null() {
                return Err(anyhow!("the notes model reported an error: {}", event["error"]));
            }
            text.extend(piece(&event));
        }
        if text.len() > before {
            on_text(&text);
        }
    }
    if !sse.seen {
        let body = String::from_utf8_lossy(&raw);
        let v = serde_json::from_str(&body).with_context(|| format!("unexpected response: {}", body.chars().take(300).collect::<String>()))?;
        return whole(&v);
    }
    if text.trim().is_empty() {
        return Err(anyhow!("the model returned no text"));
    }
    Ok(text)
}

async fn anthropic(cfg: &LlmConfig, system: &str, user: &str, on_text: Option<OnText<'_>>) -> Result<String> {
    use anthropic::types::messages::StopReason;
    let client = if cfg.api_key.trim().is_empty() {
        anthropic::Client::from_env().map_err(|e| anyhow!("no Claude API key set ({e})"))?
    } else {
        anthropic::Client::new(cfg.api_key.trim()).map_err(|e| anyhow!("Claude client: {e}"))?
    };
    let m = cfg.model.as_str();
    // Newer models can decline a request with stop_reason "refusal"; the
    // server-side fallback retries on another model instead of failing.
    let supports_fallback = ["claude-opus-5", "claude-sonnet-5-5", "claude-sonnet-5-6", "claude-fable-5-1", "claude-fable-5-2"]
        .iter()
        .any(|p| m.starts_with(p));
    let (text, stop) = if supports_fallback {
        use anthropic::types::beta::messages::{BetaFallbacksParam, BetaMessageParam, MessageCreateParams};
        let params = MessageCreateParams::new(m, [BetaMessageParam::user(user)], 16000)
            .system(system)
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);
        let msg = match on_text {
            Some(on_text) => {
                let mut stream = client.beta().messages().create_stream(params).accumulate().await.map_err(|e| anyhow!("Claude API: {e}"))?;
                let mut so_far = String::new();
                while let Some(event) = stream.try_next().await.map_err(|e| anyhow!("Claude API: {e}"))? {
                    if let Some(more) = event.text_delta() {
                        so_far.push_str(more);
                        on_text(&so_far);
                    }
                }
                stream.final_message().await.map_err(|e| anyhow!("Claude API: {e}"))?
            }
            None => client.beta().messages().create(params).await.map_err(|e| anyhow!("Claude API: {e}"))?,
        };
        (msg.text(), format!("{:?}", msg.stop_reason))
    } else {
        use anthropic::types::messages::{MessageCreateParams, MessageParam};
        let params = MessageCreateParams::new(m, [MessageParam::user(user)], 16000).system(system);
        let msg = match on_text {
            Some(on_text) => {
                let mut stream = client.messages().create_stream(&params).accumulate().await.map_err(|e| anyhow!("Claude API: {e}"))?;
                let mut so_far = String::new();
                while let Some(event) = stream.try_next().await.map_err(|e| anyhow!("Claude API: {e}"))? {
                    if let Some(more) = event.text_delta() {
                        so_far.push_str(more);
                        on_text(&so_far);
                    }
                }
                stream.final_message().await.map_err(|e| anyhow!("Claude API: {e}"))?
            }
            None => client.messages().create(&params).await.map_err(|e| anyhow!("Claude API: {e}"))?,
        };
        let refused = matches!(msg.stop_reason, Some(StopReason::Refusal));
        (msg.text(), if refused { "refusal".into() } else { String::new() })
    };
    if text.trim().is_empty() {
        return Err(anyhow!("Claude returned no text (stop reason: {stop})"));
    }
    Ok(text)
}

/// Which service writes, and what it needs. `cloud` is only used, and must
/// be there, when the service is Potluck Cloud.
#[derive(Clone, Copy)]
pub struct Writer<'a> {
    pub http: &'a reqwest::Client,
    pub cfg: &'a LlmConfig,
    pub cloud: Option<&'a crate::cloud::Ticket>,
}

pub async fn complete(by: Writer<'_>, system: &str, user: &str) -> Result<String> {
    complete_streamed(by, system, user, None).await
}

/// As `complete`; with `on_text`, the reply is also handed over as it is
/// written, where the service can do that.
pub async fn complete_streamed(by: Writer<'_>, system: &str, user: &str, on_text: Option<OnText<'_>>) -> Result<String> {
    let Writer { http, cfg, cloud } = by;
    // Potluck Cloud chooses its own model.
    if cfg.provider == "cloud" {
        let ticket = cloud.ok_or_else(|| anyhow!("Potluck Cloud is not signed in"))?;
        return crate::cloud::notes(http, ticket, system, user, on_text).await;
    }
    if cfg.model.trim().is_empty() {
        return Err(anyhow!("No notes model is set. Choose one in Settings."));
    }
    match cfg.provider.as_str() {
        p if crate::cli::is_cli(p) => crate::cli::complete(p, &cfg.model, system, user, on_text).await,
        // Offered until 0.10.0. Google replaced the tool, so a setting that
        // still names it is answered plainly instead of with a failed request.
        "gemini_cli" => Err(anyhow!("Gemini CLI is no longer supported, because Google has replaced it. Choose another notes service in Settings.")),
        "anthropic" => anthropic(cfg, system, user, on_text).await,
        "gemini" => {
            let how = if on_text.is_some() { "streamGenerateContent?alt=sse" } else { "generateContent" };
            let url = format!("{GEMINI_BASE}/models/{}:{how}", cfg.model.trim().trim_start_matches("models/"));
            let body = json!({
                "systemInstruction": { "parts": [{ "text": system }] },
                "contents": [{ "role": "user", "parts": [{ "text": user }] }],
            });
            let resp = http.post(url).header("x-goog-api-key", cfg.api_key.trim()).json(&body).send().await?;
            match on_text {
                Some(on_text) => streamed(resp, |v| gemini_text(v).ok(), gemini_text, on_text).await,
                None => gemini_text(&check(resp).await?),
            }
        }
        _ => {
            let url = format!("{}/chat/completions", cfg.base_url.trim().trim_end_matches('/'));
            let mut body = json!({
                "model": cfg.model.trim(),
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": user },
                ],
            });
            if on_text.is_some() {
                body["stream"] = json!(true);
            }
            let mut req = http.post(url).json(&body);
            if !cfg.api_key.trim().is_empty() {
                req = req.bearer_auth(cfg.api_key.trim());
            }
            let resp = req.send().await.context("could not reach the notes model server")?;
            match on_text {
                Some(on_text) => streamed(resp, |v| v["choices"][0]["delta"]["content"].as_str().map(str::to_string), openai_text, on_text).await,
                None => openai_text(&check(resp).await?),
            }
        }
    }
}

fn split(text: &str, max: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    for para in text.split("\n\n") {
        if !cur.is_empty() && cur.len() + para.len() > max {
            parts.push(std::mem::take(&mut cur));
        }
        cur.push_str(para);
        cur.push_str("\n\n");
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    parts
}

/// Writes the meeting notes. Long transcripts are condensed part by part
/// first so they fit small local models.
pub async fn notes(
    by: Writer<'_>,
    prompt: &str,
    transcript: &str,
    progress: impl Fn(f32, String),
    on_text: Option<OnText<'_>>,
) -> Result<String> {
    let cfg = by.cfg;
    let max = cfg.max_chunk_chars.max(4_000);
    let source = if transcript.len() <= max {
        transcript.to_string()
    } else {
        let parts = split(transcript, max);
        let mut condensed = String::new();
        for (i, part) in parts.iter().enumerate() {
            progress(i as f32 / (parts.len() + 1) as f32, format!("Condensing part {} of {}", i + 1, parts.len()));
            let sys = "You condense one part of a meeting transcript into detailed notes. Keep every \
decision, action item with its owner, date, number, name and open question. Use bullets. Do not add a title.";
            let out = complete(by, sys, part).await?;
            condensed.push_str(&format!("### Part {} of {}\n{}\n\n", i + 1, parts.len(), out.trim()));
        }
        format!("(The transcript was long, so these are detailed notes of each part in order.)\n\n{condensed}")
    };
    // How long one reply takes cannot be known, so no share is claimed for
    // it: a negative value asks for a bar that only shows work is going on.
    // Codex hands its answer over whole; say so, since nothing appears meanwhile.
    let label = if cfg.provider == "codex_cli" { "Writing notes. Codex shows them when it has finished" } else { "Writing notes" };
    progress(-1.0, label.into());
    let out = complete_streamed(by, prompt, &format!("Transcript:\n\n{source}"), on_text).await?;
    Ok(out.trim().to_string())
}

/// Model names offered by the configured server, for the Settings picker.
/// With `audio_only`, the list is cut down to models that can transcribe:
/// those the server marks as accepting audio (OpenRouter), or, where the
/// server gives no such detail, those named as speech models.
pub async fn list_models(http: &reqwest::Client, provider: &str, base_url: &str, api_key: &str, audio_only: bool) -> Result<Vec<String>> {
    let key = api_key.trim();
    let fixed = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut names: Vec<String> = match provider {
        // "default" leaves the choice to the tool's own setting.
        "claude_cli" => fixed(&["default", "opus", "sonnet", "haiku"]),
        "codex_cli" => std::iter::once("default".to_string()).chain(crate::cli::codex_models()).collect(),
        "anthropic" => ["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5", "claude-fable-5-2"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        "gemini" => {
            let resp = http.get(format!("{GEMINI_BASE}/models?pageSize=200")).header("x-goog-api-key", key).send().await?;
            let v = check(resp).await?;
            v["models"]
                .as_array()
                .map(|a| a.iter().filter_map(|m| m["name"].as_str()).map(|n| n.trim_start_matches("models/").to_string()).collect())
                .unwrap_or_default()
        }
        _ => {
            let mut req = http.get(format!("{}/models", base_url.trim().trim_end_matches('/')));
            if !key.is_empty() {
                req = req.bearer_auth(key);
            }
            let v = check(req.send().await.context("could not reach the server")?).await?;
            let all = v["data"].as_array().cloned().unwrap_or_default();
            let ids = |keep: &dyn Fn(&serde_json::Value) -> bool| -> Vec<String> {
                all.iter().filter(|m| keep(m)).filter_map(|m| m["id"].as_str()).map(String::from).collect()
            };
            let takes_audio = |m: &serde_json::Value| {
                let id = m["id"].as_str().unwrap_or("");
                m["architecture"]["input_modalities"].as_array().is_some_and(|a| a.iter().any(|x| x == "audio"))
                    && !id.ends_with(":batch")
                    && !id.starts_with("openrouter/")
            };
            let speech_name = |m: &serde_json::Value| {
                let id = m["id"].as_str().unwrap_or("").to_lowercase();
                // Live and realtime models stream over a different connection
                // and cannot take a recording; diarize models answer in a
                // format this app does not read.
                ["whisper", "transcribe", "voxtral", "speech"].iter().any(|w| id.contains(w))
                    && !["live", "realtime", "diarize", "tts"].iter().any(|w| id.contains(w))
            };
            let described = all.iter().any(|m| m["architecture"]["input_modalities"].is_array());
            let narrowed = if !audio_only {
                Vec::new()
            } else if described {
                ids(&takes_audio)
            } else {
                ids(&speech_name)
            };
            if narrowed.is_empty() { ids(&|_| true) } else { narrowed }
        }
    };
    if provider != "anthropic" && !crate::cli::is_cli(provider) {
        names.sort();
    }
    Ok(names)
}
