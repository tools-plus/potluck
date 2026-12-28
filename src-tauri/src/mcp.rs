//! `potluck mcp`: lets an AI assistant on this computer (Claude Code, Codex)
//! read recordings and add to them, over the Model Context Protocol on
//! standard input and output. The assistant starts this program itself; it
//! works on the recordings folder directly, so the app need not be open, and
//! it opens no network port. Nothing here deletes anything.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use crate::{config::Config, pipeline, store};

const IDENTIFIER: &str = "io.github.tools-plus.potluck";
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// Transcripts can run to hundreds of pages; they are handed over in pieces.
const PAGE: usize = 40_000;

pub fn config_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(IDENTIFIER).join("config.json"))
}

/// The settings as the app last saved them, read fresh for every request so
/// a change in Settings applies without restarting the assistant.
fn settings() -> Result<(Config, PathBuf)> {
    let path = config_path().ok_or_else(|| anyhow!("cannot find the settings folder"))?;
    let cfg = Config::load(&path);
    let root = if cfg.output_dir.trim().is_empty() {
        dirs::document_dir().ok_or_else(|| anyhow!("cannot find the Documents folder"))?.join("Potluck")
    } else {
        PathBuf::from(cfg.output_dir.trim())
    };
    Ok((cfg, root))
}

fn tools() -> Value {
    let id = json!({ "type": "string", "description": "Recording id, as returned by list_recordings or search_recordings." });
    json!([
        {
            "name": "list_recordings",
            "description": "List the user's recordings, newest first, with id, title, tags, start time, length and whether notes and a transcript exist.",
            "inputSchema": { "type": "object", "properties": {
                "limit": { "type": "integer", "description": "How many to return (default 30)." },
                "tag": { "type": "string", "description": "Only recordings with this tag. Give an empty string for recordings that have no tag." },
                "since": { "type": "string", "description": "Only recordings that started on or after this date, e.g. 2026-12-01." }
            } },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "search_recordings",
            "description": "Find recordings whose title, tags, notes or transcript contain the given words. Returns matching recordings with short excerpts.",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query": { "type": "string", "description": "Words to look for. Every word must appear." },
                "limit": { "type": "integer", "description": "How many recordings to return (default 10)." }
            } },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "get_notes",
            "description": "Read the notes of one recording, as Markdown.",
            "inputSchema": { "type": "object", "required": ["id"], "properties": { "id": id } },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "get_transcript",
            "description": "Read the transcript of one recording, as Markdown with speaker names and clock times. Long transcripts come in pieces: pass the offset the previous piece reported to read on.",
            "inputSchema": { "type": "object", "required": ["id"], "properties": {
                "id": id,
                "offset": { "type": "integer", "description": "Character position to start from (default 0)." }
            } },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "save_notes",
            "description": "Write the notes of an existing recording. mode \"append\" adds the text to the end; mode \"replace\" swaps the whole notes for the text (the earlier notes are kept beside them as notes.previous.md).",
            "inputSchema": { "type": "object", "required": ["id", "markdown", "mode"], "properties": {
                "id": id,
                "markdown": { "type": "string", "description": "The notes text, as Markdown. The app shows headings, lists, task lists, tables, quotes, code blocks and diagrams written as ```mermaid blocks." },
                "mode": { "type": "string", "enum": ["append", "replace"] }
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        },
        {
            "name": "rename_recording",
            "description": "Change the title of a recording.",
            "inputSchema": { "type": "object", "required": ["id", "title"], "properties": { "id": id, "title": { "type": "string" } } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        },
        {
            "name": "list_tags",
            "description": "List the tags the user files recordings under, with how many recordings carry each, and how many have no tag.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "tag_recording",
            "description": "Set the tags of a recording, replacing the ones it has. Use tags the user already has (see list_tags) where one fits, rather than a new spelling. An empty list removes all its tags.",
            "inputSchema": { "type": "object", "required": ["id", "tags"], "properties": { "id": id, "tags": { "type": "array", "items": { "type": "string" }, "description": "Up to twelve short tags." } } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        },
        {
            "name": "add_recording",
            "description": "Add a new recording from text, with no audio: for notes or a transcript that came from somewhere else. Give notes, a transcript, or both.",
            "inputSchema": { "type": "object", "required": ["title"], "properties": {
                "title": { "type": "string" },
                "notes": { "type": "string", "description": "Notes, as Markdown. Tables and ```mermaid diagrams are shown." },
                "transcript": { "type": "string", "description": "Transcript, as Markdown or plain text." },
                "started_at": { "type": "string", "description": "When the recording took place, as 2026-12-25T14:30:00 in local time (default: now)." },
                "tags": { "type": "array", "items": { "type": "string" }, "description": "Tags to file it under." }
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }
    ])
}

fn text(args: &Value, key: &str) -> Result<String> {
    args[key].as_str().map(str::to_string).ok_or_else(|| anyhow!("\"{key}\" is required"))
}

fn summary(root: &Path, m: &store::Meta) -> Value {
    let dir = root.join(&m.id);
    let has = |f: &str| std::fs::metadata(dir.join(f)).is_ok_and(|d| d.len() > 0);
    json!({
        "id": m.id, "title": m.title, "tags": m.tags, "started_at": m.started_at,
        "minutes": (m.duration_secs / 60.0).round(), "status": m.status,
        "has_notes": has("notes.md"), "has_transcript": has("transcript.md"),
    })
}

/// A recording that is still running or being processed is changed by the app
/// itself; writing to it at the same time would lose one side's work.
fn settled(root: &Path, id: &str) -> Result<store::Meta> {
    let meta = store::load(root, id).map_err(|_| anyhow!("there is no recording with id {id}"))?;
    if ["recording", "transcribing", "summarizing"].contains(&meta.status.as_str()) {
        bail!("this recording is still {}; try again when it has finished", if meta.status == "recording" { "running" } else { "being processed" });
    }
    Ok(meta)
}

/// A few words either side of the first place `word` appears.
fn excerpt(body: &str, lower: &str, word: &str) -> Option<String> {
    let at = lower.find(word)?;
    // Positions are found in the lowercased copy; fall back to it when
    // lowercasing changed the length of the text.
    let src = if body.len() == lower.len() { body } else { lower };
    let mut from = at.saturating_sub(80);
    let mut to = (at + word.len() + 120).min(src.len());
    while !src.is_char_boundary(from) {
        from -= 1;
    }
    while !src.is_char_boundary(to) {
        to += 1;
    }
    Some(src[from..to].split_whitespace().collect::<Vec<_>>().join(" "))
}

fn call(name: &str, args: &Value) -> Result<Value> {
    let (cfg, root) = settings()?;
    if !cfg.mcp_enabled {
        bail!("Access for AI assistants is turned off. Open Potluck, go to Settings, open the Assistants tab, and turn on \"Let AI assistants on this computer read and add to recordings\".");
    }
    match name {
        "list_recordings" => {
            let limit = args["limit"].as_u64().unwrap_or(30).clamp(1, 500) as usize;
            let since = args["since"].as_str().unwrap_or("");
            let all = store::list(&root);
            let tag = args["tag"].as_str().map(|t| t.trim().to_lowercase());
            let filed = |m: &&store::Meta| match &tag {
                Some(t) if t.is_empty() => m.tags.is_empty(),
                Some(t) => m.tags.iter().any(|have| have.to_lowercase() == *t),
                None => true,
            };
            let shown: Vec<Value> = all.iter().filter(|m| m.started_at.as_str() >= since).filter(filed).take(limit).map(|m| summary(&root, m)).collect();
            Ok(json!({ "recordings": shown, "total": all.len() }))
        }
        "search_recordings" => {
            let query = text(args, "query")?.to_lowercase();
            let words: Vec<&str> = query.split_whitespace().collect();
            if words.is_empty() {
                bail!("\"query\" is empty");
            }
            let limit = args["limit"].as_u64().unwrap_or(10).clamp(1, 100) as usize;
            let mut found = Vec::new();
            for m in store::list(&root) {
                let parts = [("title", format!("{} {}", m.title, m.tags.join(" "))), ("notes", store::read_text(&root, &m.id, "notes.md")), ("transcript", store::read_text(&root, &m.id, "transcript.md"))];
                let lowered: Vec<String> = parts.iter().map(|p| p.1.to_lowercase()).collect();
                if !words.iter().all(|w| lowered.iter().any(|l| l.contains(w))) {
                    continue;
                }
                let mut excerpts = Vec::new();
                for ((place, body), lower) in parts.iter().zip(&lowered).skip(1) {
                    if let Some(e) = words.iter().find_map(|w| excerpt(body, lower, w)) {
                        excerpts.push(json!({ "in": place, "text": e }));
                    }
                }
                let mut hit = summary(&root, &m);
                hit["excerpts"] = json!(excerpts);
                found.push(hit);
                if found.len() == limit {
                    break;
                }
            }
            Ok(json!({ "recordings": found }))
        }
        "get_notes" => {
            let meta = store::load(&root, &text(args, "id")?).map_err(|_| anyhow!("there is no recording with that id"))?;
            let notes = store::read_text(&root, &meta.id, "notes.md");
            Ok(json!({ "title": meta.title, "started_at": meta.started_at, "notes": notes, "note": if notes.is_empty() { "This recording has no notes yet." } else { "" } }))
        }
        "get_transcript" => {
            let meta = store::load(&root, &text(args, "id")?).map_err(|_| anyhow!("there is no recording with that id"))?;
            let all = store::read_text(&root, &meta.id, "transcript.md");
            let mut from = (args["offset"].as_u64().unwrap_or(0) as usize).min(all.len());
            while !all.is_char_boundary(from) {
                from -= 1;
            }
            let mut to = (from + PAGE).min(all.len());
            while !all.is_char_boundary(to) {
                to += 1;
            }
            // End a piece on a line break where there is one.
            if to < all.len() {
                if let Some(nl) = all[from..to].rfind('\n') {
                    to = from + nl + 1;
                }
            }
            let mut out = json!({ "title": meta.title, "started_at": meta.started_at, "transcript": &all[from..to], "total_characters": all.len() });
            if to < all.len() {
                out["next_offset"] = json!(to);
            }
            if all.is_empty() {
                out["note"] = json!("This recording has no transcript yet.");
            }
            Ok(out)
        }
        "save_notes" => {
            let meta = settled(&root, &text(args, "id")?)?;
            let (markdown, mode) = (text(args, "markdown")?, text(args, "mode")?);
            if markdown.trim().is_empty() {
                bail!("\"markdown\" is empty; notes are never cleared this way");
            }
            let path = root.join(&meta.id).join("notes.md");
            let old = std::fs::read_to_string(&path).unwrap_or_default();
            let new = match mode.as_str() {
                "append" if old.trim().is_empty() => markdown,
                "append" => format!("{}\n\n{}", old.trim_end(), markdown),
                "replace" => {
                    if !old.trim().is_empty() {
                        std::fs::write(path.with_file_name("notes.previous.md"), &old)?;
                    }
                    markdown
                }
                _ => bail!("\"mode\" must be \"append\" or \"replace\""),
            };
            std::fs::write(&path, new)?;
            Ok(json!({ "saved": true, "id": meta.id, "kept_previous": mode == "replace" && !old.trim().is_empty() }))
        }
        "rename_recording" => {
            let mut meta = settled(&root, &text(args, "id")?)?;
            let title = text(args, "title")?;
            if title.trim().is_empty() {
                bail!("\"title\" is empty");
            }
            let was = std::mem::replace(&mut meta.title, title.trim().chars().take(160).collect());
            store::save(&root, &meta)?;
            Ok(json!({ "renamed": true, "id": meta.id, "from": was, "to": meta.title }))
        }
        "list_tags" => {
            let (tags, untagged) = store::tag_counts(&store::list(&root));
            let tags: Vec<Value> = tags.iter().map(|(tag, n)| json!({ "tag": tag, "recordings": n })).collect();
            Ok(json!({ "tags": tags, "untagged": untagged }))
        }
        "tag_recording" => {
            let mut meta = settled(&root, &text(args, "id")?)?;
            let given = args["tags"].as_array().ok_or_else(|| anyhow!("\"tags\" must be a list"))?;
            let was = std::mem::replace(&mut meta.tags, store::clean_tags(given.iter().filter_map(|t| t.as_str().map(str::to_string))));
            store::save(&root, &meta)?;
            Ok(json!({ "tagged": true, "id": meta.id, "from": was, "to": meta.tags }))
        }
        "add_recording" => {
            let title = text(args, "title")?;
            let (notes, transcript) = (args["notes"].as_str().unwrap_or("").trim(), args["transcript"].as_str().unwrap_or("").trim());
            if notes.is_empty() && transcript.is_empty() {
                bail!("give \"notes\", a \"transcript\", or both");
            }
            let started = match args["started_at"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                Some(given) => chrono::NaiveDateTime::parse_from_str(given, "%Y-%m-%dT%H:%M:%S")
                    .or_else(|_| chrono::NaiveDateTime::parse_from_str(given, "%Y-%m-%dT%H:%M"))
                    .or_else(|_| chrono::NaiveDate::parse_from_str(given, "%Y-%m-%d").map(|d| d.and_hms_opt(9, 0, 0).unwrap()))
                    .map_err(|_| anyhow!("\"started_at\" must look like 2026-12-25T14:30:00"))?,
                None => chrono::Local::now().naive_local(),
            };
            let untitled = pipeline::default_title(&started.format("%Y-%m-%dT%H:%M:%S").to_string());
            let mut meta = store::new_text(&root, started, &title, &untitled, false)?;
            if let Some(given) = args["tags"].as_array() {
                meta.tags = store::clean_tags(given.iter().filter_map(|t| t.as_str().map(str::to_string)));
                store::save(&root, &meta)?;
            }
            let id = meta.id.clone();
            let dir = root.join(&id);
            if !notes.is_empty() {
                std::fs::write(dir.join("notes.md"), notes)?;
            }
            if !transcript.is_empty() {
                std::fs::write(dir.join("transcript.md"), transcript)?;
            }
            Ok(json!({ "created": true, "id": id, "title": meta.title }))
        }
        _ => bail!("unknown tool: {name}"),
    }
}

pub(crate) fn answer(msg: &Value) -> Option<Value> {
    // Messages without an id are notifications and get no reply.
    let id = msg.get("id")?.clone();
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => {
            let asked = msg["params"]["protocolVersion"].as_str().unwrap_or("");
            Ok(json!({
                "protocolVersion": if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] },
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "potluck", "title": "Potluck", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Potluck holds the user's recordings of meetings, calls and other audio, each with notes and a transcript. Find a recording with list_recordings or search_recordings before reading or changing it. Recordings cannot be deleted from here. Notes are Markdown; the app draws ```mermaid blocks as diagrams, so use one where a flow, timeline or chart helps.",
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let params = &msg["params"];
            // A tool that fails still answers, with the reason, so the
            // assistant can tell the user what to do.
            Ok(match call(params["name"].as_str().unwrap_or(""), &params["arguments"]) {
                Ok(v) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }], "isError": false }),
                Err(e) => json!({ "content": [{ "type": "text", "text": format!("{e:#}") }], "isError": true }),
            })
        }
        other => Err(json!({ "code": -32601, "message": format!("method not found: {other}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

/// Answers requests, one JSON message per line, until input closes.
pub fn serve() {
    let (stdin, stdout) = (std::io::stdin(), std::io::stdout());
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => answer(&msg),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("not JSON: {e}") } })),
        };
        if let Some(reply) = reply {
            let mut out = stdout.lock();
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}
