//! Signing in to Potluck Cloud, the optional paid service, as described in
//! `cloud-api.md`. Nothing here runs unless a server address is set and the
//! user chooses to sign in: local models and a user's own API key never
//! need an account.

use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::{json, Value};

/// Signing in is a few small requests; none should hang the window.
const WAIT: Duration = Duration::from_secs(30);

/// The server said no. `error` is its code for the app to act on and
/// `message` is written for the person.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub status: u16,
    pub error: String,
    pub message: String,
    /// Seconds to wait before trying again, when the server gave them.
    pub wait: u64,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Refused {}

/// Whether an error is the server saying this computer's sign-in has ended.
pub fn signed_out(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Refused>().is_some_and(|r| r.status == 401 && r.error == "signed_out")
}

/// The address requests go to, or why the one in the settings cannot be used.
/// The token must not travel in the clear, so only a server on this computer
/// may be reached without HTTPS.
pub fn base(server: &str) -> Result<String> {
    let server = server.trim().trim_end_matches('/');
    let server = server.strip_suffix("/api").unwrap_or(server);
    let rest = server.strip_prefix("https://").or_else(|| server.strip_prefix("http://"));
    let host = rest.unwrap_or_default().split(['/', ':']).next().unwrap_or_default();
    let here = matches!(host, "localhost" | "127.0.0.1");
    if host.is_empty() || !(server.starts_with("https://") || here) {
        return Err(anyhow!("The Potluck Cloud address in the settings file must start with https://"));
    }
    Ok(format!("{server}/api"))
}

/// Reads the server's refusal out of an answer that was not a success.
pub fn refusal(status: u16, retry_after: Option<&str>, body: &str) -> Refused {
    let detail = serde_json::from_str::<Value>(body).map(|v| v["detail"].clone()).unwrap_or(Value::Null);
    let text = |name: &str| detail[name].as_str().unwrap_or_default().to_string();
    let (error, mut message) = (text("error"), text("message"));
    if message.is_empty() {
        message = format!("Potluck Cloud could not do that just now (it answered {status}).");
    }
    Refused { status, error, message, wait: retry_after.and_then(|s| s.trim().parse().ok()).unwrap_or(0) }
}

async fn answer(request: reqwest::RequestBuilder) -> Result<Value> {
    let resp = request.timeout(WAIT).send().await.map_err(|_| anyhow!("Potluck Cloud could not be reached. Check your connection and try again."))?;
    let status = resp.status();
    let wait = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(refusal(status.as_u16(), wait.as_deref(), &body).into());
    }
    Ok(serde_json::from_str(&body).unwrap_or(Value::Null))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct CodeSent {
    /// Seconds the code works for.
    pub expires_in: u64,
    /// Seconds before another code can be asked for.
    pub retry_in: u64,
}

/// Asks the server to email a one-time code.
pub async fn send_code(http: &reqwest::Client, server: &str, email: &str) -> Result<CodeSent> {
    let v = answer(http.post(format!("{}/auth/code", base(server)?)).json(&json!({ "email": email }))).await?;
    Ok(CodeSent { expires_in: v["expires_in"].as_u64().unwrap_or(600), retry_in: v["retry_in"].as_u64().unwrap_or(60) })
}

pub struct SignedIn {
    pub token: String,
    /// The address as the server spells it.
    pub email: String,
    pub new_account: bool,
}

/// Trades the code for this computer's token.
pub async fn verify(http: &reqwest::Client, server: &str, email: &str, code: &str, device: &str) -> Result<SignedIn> {
    let body = json!({ "email": email, "code": code, "device": device });
    let v = answer(http.post(format!("{}/auth/verify", base(server)?)).json(&body)).await?;
    let token = v["token"].as_str().unwrap_or_default().to_string();
    if token.is_empty() {
        return Err(anyhow!("Potluck Cloud answered without a sign-in. Try again."));
    }
    Ok(SignedIn { token, email: v["email"].as_str().unwrap_or(email).to_string(), new_account: v["new_account"].as_bool().unwrap_or(false) })
}

/// The email the token belongs to, which also shows the token still works.
pub async fn me(http: &reqwest::Client, server: &str, token: &str) -> Result<String> {
    let v = answer(http.get(format!("{}/auth/me", base(server)?)).bearer_auth(token)).await?;
    Ok(v["email"].as_str().unwrap_or_default().to_string())
}

/// Ends this computer's token on the server.
pub async fn sign_out(http: &reqwest::Client, server: &str, token: &str) -> Result<()> {
    answer(http.post(format!("{}/auth/signout", base(server)?)).bearer_auth(token)).await.map(|_| ())
}

/// What the person calls this computer, so they can tell their sign-ins
/// apart. Sent to Potluck Cloud when signing in, and nowhere else.
pub fn device_name() -> String {
    let named = if cfg!(target_os = "macos") {
        std::process::Command::new("scutil").args(["--get", "ComputerName"]).output().ok().and_then(|o| String::from_utf8(o.stdout).ok())
    } else {
        std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok()
    };
    let name: String = named.unwrap_or_default().trim().chars().take(100).collect();
    if name.is_empty() {
        (if cfg!(target_os = "macos") { "Mac" } else if cfg!(windows) { "Windows PC" } else { "Computer" }).to_string()
    } else {
        name
    }
}
