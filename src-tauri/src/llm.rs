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

async fn anthropic(cfg: &LlmConfig, system: &str, user: &str) -> Result<String> {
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
        let msg = client.beta().messages().create(params).await.map_err(|e| anyhow!("Claude API: {e}"))?;
        (msg.text(), format!("{:?}", msg.stop_reason))
    } else {
        use anthropic::types::messages::{MessageCreateParams, MessageParam};
        let params = MessageCreateParams::new(m, [MessageParam::user(user)], 16000).system(system);
        let msg = client.messages().create(&params).await.map_err(|e| anyhow!("Claude API: {e}"))?;
        let refused = matches!(msg.stop_reason, Some(StopReason::Refusal));
        (msg.text(), if refused { "refusal".into() } else { String::new() })
    };
    if text.trim().is_empty() {
        return Err(anyhow!("Claude returned no text (stop reason: {stop})"));
    }
    Ok(text)
}

pub async fn complete(http: &reqwest::Client, cfg: &LlmConfig, system: &str, user: &str) -> Result<String> {
    if cfg.model.trim().is_empty() {
        return Err(anyhow!("No notes model is set. Choose one in Settings."));
    }
    match cfg.provider.as_str() {
        p if crate::cli::is_cli(p) => crate::cli::complete(p, &cfg.model, system, user).await,
        "anthropic" => anthropic(cfg, system, user).await,
        "gemini" => {
            let url = format!("{GEMINI_BASE}/models/{}:generateContent", cfg.model.trim().trim_start_matches("models/"));
            let body = json!({
                "systemInstruction": { "parts": [{ "text": system }] },
                "contents": [{ "role": "user", "parts": [{ "text": user }] }],
            });
            let resp = http.post(url).header("x-goog-api-key", cfg.api_key.trim()).json(&body).send().await?;
            gemini_text(&check(resp).await?)
        }
        _ => {
            let url = format!("{}/chat/completions", cfg.base_url.trim().trim_end_matches('/'));
            let body = json!({
                "model": cfg.model.trim(),
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": user },
                ],
            });
            let mut req = http.post(url).json(&body);
            if !cfg.api_key.trim().is_empty() {
                req = req.bearer_auth(cfg.api_key.trim());
            }
            let resp = req.send().await.context("could not reach the notes model server")?;
            openai_text(&check(resp).await?)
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
    http: &reqwest::Client,
    cfg: &LlmConfig,
    prompt: &str,
    transcript: &str,
    progress: impl Fn(f32, String),
) -> Result<String> {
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
            let out = complete(http, cfg, sys, part).await?;
            condensed.push_str(&format!("### Part {} of {}\n{}\n\n", i + 1, parts.len(), out.trim()));
        }
        format!("(The transcript was long, so these are detailed notes of each part in order.)\n\n{condensed}")
    };
    progress(0.9, "Writing notes".into());
    let out = complete(http, cfg, prompt, &format!("Transcript:\n\n{source}")).await?;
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
        "codex_cli" | "gemini_cli" => fixed(&["default"]),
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
