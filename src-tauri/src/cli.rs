//! Notes written by an AI assistant already installed on this computer
//! (Claude Code or Codex), using whatever sign-in that tool has.
//! The tool is run once per request with its file and command abilities
//! turned off: it is handed text and gives text back.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// How long one request may take before it is given up on.
const LIMIT: Duration = Duration::from_secs(15 * 60);

/// (provider id, program name, what the user calls it)
pub const TOOLS: [(&str, &str, &str); 2] = [("claude_cli", "claude", "Claude Code"), ("codex_cli", "codex", "Codex")];

pub fn is_cli(provider: &str) -> bool {
    TOOLS.iter().any(|t| t.0 == provider)
}

/// The models Codex offers in its own picker, read from the list it keeps
/// beside its settings. That file holds model names only, not the sign-in.
pub fn codex_models() -> Vec<String> {
    let home = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| dirs::home_dir().map(|h| h.join(".codex")));
    let text = home.and_then(|h| std::fs::read_to_string(h.join("models_cache.json")).ok());
    text.map(|t| codex_models_in(&t)).unwrap_or_default()
}

pub fn codex_models_in(text: &str) -> Vec<String> {
    let Ok(file) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let mut found: Vec<(i64, String)> = file["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| Some((m["priority"].as_i64().unwrap_or(i64::MAX), m["slug"].as_str()?.to_string())))
        .collect();
    found.sort();
    found.into_iter().map(|(_, slug)| slug).collect()
}

/// The last "message" in a tool's JSON error output, if it gave one.
pub fn stated_reason(output: &str) -> Option<String> {
    let start = output.rfind("\"message\":\"")? + "\"message\":\"".len();
    let rest = &output[start..];
    let mut end = None;
    let mut escaped = false;
    for (i, c) in rest.char_indices() {
        match c {
            '\\' if !escaped => escaped = true,
            '"' if !escaped => {
                end = Some(i);
                break;
            }
            _ => escaped = false,
        }
    }
    let text: String = serde_json::from_str(&format!("\"{}\"", &rest[..end?])).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The folders programs are looked for in. An app started from the Dock or
/// the Start menu does not get the PATH a terminal has, so on macOS and
/// Linux the login shell is asked for its own, once.
fn search_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let mut dirs: Vec<PathBuf> = Vec::new();
        #[cfg(unix)]
        {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
            let asked = std::process::Command::new(shell)
                .args(["-lic", "printf '<<%s>>' \"$PATH\""])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            if let Ok(out) = asked {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(found) = text.rsplit("<<").next().and_then(|t| t.split(">>").next()) {
                    dirs.extend(std::env::split_paths(found));
                }
            }
        }
        dirs.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths));
        if let Some(home) = dirs::home_dir() {
            dirs.extend([".local/bin", ".npm-global/bin", ".bun/bin", ".volta/bin"].iter().map(|d| home.join(d)));
        }
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].iter().map(PathBuf::from));
        let mut seen = std::collections::HashSet::new();
        dirs.retain(|d| !d.as_os_str().is_empty() && seen.insert(d.clone()));
        std::env::join_paths(dirs).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
    })
}

/// Where a tool's program is, if it is installed.
pub fn find(provider: &str) -> Option<PathBuf> {
    let program = TOOLS.iter().find(|t| t.0 == provider)?.1;
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
    std::env::split_paths(search_path())
        .flat_map(|dir| endings.iter().map(move |e| dir.join(format!("{program}{e}"))))
        .find(|p| p.is_file())
}

fn command(program: &Path) -> Command {
    // On Windows, tools installed with npm are .cmd scripts, which only the
    // command interpreter can start.
    let script = program.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    let mut cmd = if script {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program);
        c
    } else {
        Command::new(program)
    };
    // Some of these tools are scripts that need `node` from the same PATH.
    cmd.env("PATH", search_path());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // no console window
    cmd
}

/// Asks the tool one question and returns its answer.
/// With `on_text`, a tool that can print its answer as it writes it hands
/// over the text so far each time more arrives.
pub async fn complete(provider: &str, model: &str, system: &str, user: &str, on_text: Option<crate::llm::OnText<'_>>) -> Result<String> {
    let name = TOOLS.iter().find(|t| t.0 == provider).map(|t| t.2).unwrap_or(provider);
    let program = find(provider).ok_or_else(|| anyhow!("{name} was not found on this computer. Install it and sign in, or choose another notes service in Settings."))?;
    let model = model.trim();
    let model = (!model.is_empty() && model != "default").then_some(model);

    // An empty folder of its own: the tool finds no project files or
    // project instructions to pick up, and scratch files stay out of the way.
    let work = std::env::temp_dir().join(format!("potluck-notes-{}-{}", std::process::id(), chrono::Local::now().format("%H%M%S%3f")));
    std::fs::create_dir_all(&work)?;
    let result = ask(provider, name, &program, model, system, user, &work, on_text).await;
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// What one line of Claude Code's `stream-json` output adds: more text, or
/// the finished answer.
pub enum ClaudeLine {
    More(String),
    Done(String),
    Other,
}

pub fn claude_line(line: &str) -> ClaudeLine {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return ClaudeLine::Other };
    let delta = &v["event"]["delta"];
    match v["type"].as_str() {
        Some("stream_event") if delta["type"] == "text_delta" => delta["text"].as_str().map(|t| ClaudeLine::More(t.into())).unwrap_or(ClaudeLine::Other),
        Some("result") => v["result"].as_str().map(|t| ClaudeLine::Done(t.into())).unwrap_or(ClaudeLine::Other),
        _ => ClaudeLine::Other,
    }
}

#[allow(clippy::too_many_arguments)]
async fn ask(
    provider: &str,
    name: &str,
    program: &Path,
    model: Option<&str>,
    system: &str,
    user: &str,
    work: &Path,
    on_text: Option<crate::llm::OnText<'_>>,
) -> Result<String> {
    // Only Claude Code prints its answer as it writes it.
    let on_text = on_text.filter(|_| provider == "claude_cli");
    let mut cmd = command(program);
    cmd.current_dir(work);
    let answer_file = work.join("answer.txt");
    // The long text always goes in through standard input, never as an
    // argument, so its length and quoting cannot break the command line.
    let input = match provider {
        "claude_cli" => {
            let system_file = work.join("system.txt");
            std::fs::write(&system_file, system)?;
            cmd.arg("-p");
            if on_text.is_some() {
                cmd.args(["--output-format", "stream-json", "--verbose", "--include-partial-messages"]);
            } else {
                cmd.args(["--output-format", "text"]);
            }
            cmd.args(["--tools", "", "--strict-mcp-config", "--no-session-persistence"]);
            cmd.arg("--system-prompt-file").arg(&system_file);
            if let Some(m) = model {
                cmd.args(["--model", m]);
            }
            user.to_string()
        }
        "codex_cli" => {
            cmd.args(["exec", "--skip-git-repo-check", "--ephemeral", "--sandbox", "read-only", "--color", "never"]);
            cmd.arg("--output-last-message").arg(&answer_file);
            if let Some(m) = model {
                cmd.args(["--model", m]);
            }
            cmd.arg("-");
            format!("{system}\n\nAnswer with the text only. Do not run commands or read files.\n\n{user}")
        }
        other => bail!("{other} is not an assistant Potluck can run"),
    };
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    let mut child = cmd.spawn().with_context(|| format!("could not start {name}"))?;
    let mut stdin = child.stdin.take().context("no input pipe")?;
    // Fed from its own task: a tool that prints while it is still being
    // written to would otherwise leave both sides waiting on each other.
    tauri::async_runtime::spawn(async move {
        let _ = stdin.write_all(input.as_bytes()).await;
        let _ = stdin.shutdown().await;
    });
    let late = || anyhow!("{name} did not answer within {} minutes", LIMIT.as_secs() / 60);
    let (status, mut text, stderr) = match on_text {
        None => {
            let out = tokio::time::timeout(LIMIT, child.wait_with_output()).await.map_err(|_| late())??;
            (out.status, String::from_utf8_lossy(&out.stdout).trim().to_string(), out.stderr)
        }
        Some(on_text) => {
            let mut lines = BufReader::new(child.stdout.take().context("no output pipe")?).lines();
            let mut errors = child.stderr.take().context("no error pipe")?;
            // Read on its own task, so a tool that fills one pipe while the
            // other is being read cannot stall.
            let errors = tauri::async_runtime::spawn(async move {
                let mut all = Vec::new();
                let _ = errors.read_to_end(&mut all).await;
                all
            });
            let read = async {
                let (mut so_far, mut done, mut plain) = (String::new(), None, String::new());
                while let Some(line) = lines.next_line().await? {
                    match claude_line(&line) {
                        ClaudeLine::More(more) => {
                            so_far.push_str(&more);
                            on_text(&so_far);
                        }
                        ClaudeLine::Done(answer) => done = Some(answer),
                        // A line that is not JSON is the tool speaking plainly, as on an error.
                        ClaudeLine::Other if !line.trim_start().starts_with('{') => plain.push_str(&format!("{line}\n")),
                        ClaudeLine::Other => {}
                    }
                }
                let status = child.wait().await?;
                let text = done.filter(|d| !d.trim().is_empty()).unwrap_or(if so_far.trim().is_empty() { plain } else { so_far });
                anyhow::Ok((status, text.trim().to_string()))
            };
            let (status, text) = tokio::time::timeout(LIMIT, read).await.map_err(|_| late())??;
            (status, text, errors.await.unwrap_or_default())
        }
    };

    if provider == "codex_cli" {
        if let Ok(last) = std::fs::read_to_string(&answer_file) {
            if !last.trim().is_empty() {
                text = last.trim().to_string();
            }
        }
    }
    if !status.success() || text.is_empty() {
        let said = String::from_utf8_lossy(&stderr);
        let said = if said.trim().is_empty() { text.as_str() } else { said.trim() };
        // A tool that reports an error as JSON gives the reason in its
        // "message"; that sentence is shown instead of the raw output.
        if let Some(reason) = stated_reason(said) {
            bail!("{name} could not write the notes. It said: {reason} Check the model chosen for notes in Settings.");
        }
        // The end of the output is where these tools say what went wrong.
        let tail: String = said.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
        bail!("{name} could not write the notes. Check that it is signed in and within its usage limit. It said: {}", tail.trim());
    }
    Ok(text)
}
