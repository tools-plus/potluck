//! Notes written by an AI assistant already installed on this computer
//! (Claude Code, Codex or Gemini CLI), using whatever sign-in that tool has.
//! The tool is run once per request with its file and command abilities
//! turned off: it is handed text and gives text back.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// How long one request may take before it is given up on.
const LIMIT: Duration = Duration::from_secs(15 * 60);

/// (provider id, program name, what the user calls it)
pub const TOOLS: [(&str, &str, &str); 3] =
    [("claude_cli", "claude", "Claude Code"), ("codex_cli", "codex", "Codex"), ("gemini_cli", "gemini", "Gemini CLI")];

pub fn is_cli(provider: &str) -> bool {
    TOOLS.iter().any(|t| t.0 == provider)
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
pub async fn complete(provider: &str, model: &str, system: &str, user: &str) -> Result<String> {
    let name = TOOLS.iter().find(|t| t.0 == provider).map(|t| t.2).unwrap_or(provider);
    let program = find(provider).ok_or_else(|| anyhow!("{name} was not found on this computer. Install it and sign in, or choose another notes service in Settings."))?;
    let model = model.trim();
    let model = (!model.is_empty() && model != "default").then_some(model);

    // An empty folder of its own: the tool finds no project files or
    // project instructions to pick up, and scratch files stay out of the way.
    let work = std::env::temp_dir().join(format!("potluck-notes-{}-{}", std::process::id(), chrono::Local::now().format("%H%M%S%3f")));
    std::fs::create_dir_all(&work)?;
    let result = ask(provider, name, &program, model, system, user, &work).await;
    let _ = std::fs::remove_dir_all(&work);
    result
}

async fn ask(provider: &str, name: &str, program: &Path, model: Option<&str>, system: &str, user: &str, work: &Path) -> Result<String> {
    let mut cmd = command(program);
    cmd.current_dir(work);
    let answer_file = work.join("answer.txt");
    // The long text always goes in through standard input, never as an
    // argument, so its length and quoting cannot break the command line.
    let input = match provider {
        "claude_cli" => {
            let system_file = work.join("system.txt");
            std::fs::write(&system_file, system)?;
            cmd.args(["-p", "--output-format", "text", "--tools", "", "--strict-mcp-config", "--no-session-persistence"]);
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
        _ => {
            cmd.args(["-p", "Follow the instructions in the text given to you and answer with the text only."]);
            if let Some(m) = model {
                cmd.args(["-m", m]);
            }
            format!("{system}\n\n{user}")
        }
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
    let out = tokio::time::timeout(LIMIT, child.wait_with_output()).await;
    let out = out.map_err(|_| anyhow!("{name} did not answer within {} minutes", LIMIT.as_secs() / 60))??;

    let mut text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if provider == "codex_cli" {
        if let Ok(last) = std::fs::read_to_string(&answer_file) {
            if !last.trim().is_empty() {
                text = last.trim().to_string();
            }
        }
    }
    if !out.status.success() || text.is_empty() {
        let said = String::from_utf8_lossy(&out.stderr);
        let said = if said.trim().is_empty() { text.as_str() } else { said.trim() };
        // The end of the output is where these tools say what went wrong.
        let tail: String = said.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
        bail!("{name} could not write the notes. Check that it is signed in and within its usage limit. It said: {}", tail.trim());
    }
    Ok(text)
}
