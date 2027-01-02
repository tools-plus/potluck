//! Potluck Cloud, the optional paid service, as described in `cloud-api.md`:
//! signing in, and sending audio to be transcribed and transcripts to be
//! written up. Nothing here runs unless a server address is set and the
//! user chooses it: local models and a user's own API key never need an
//! account.

use std::{
    hash::{BuildHasher, Hasher},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::{json, Value};

use crate::{config::CloudConfig, llm};

/// Signing in is a few small requests; none should hang the window.
const WAIT: Duration = Duration::from_secs(30);
/// Transcribing a piece or starting the notes can take minutes.
const WORK_WAIT: Duration = Duration::from_secs(300);
/// The most the notes may run to. The server sets aside the cost of this
/// much before it starts, and charges for what is written.
const NOTES_MAX_TOKENS: u32 = 8000;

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

pub(crate) fn refused(e: &anyhow::Error) -> Option<&Refused> {
    e.chain().find_map(|c| c.downcast_ref::<Refused>())
}

/// Whether an error is the server saying the allowance and the wallet do
/// not cover the work.
pub fn no_funds(e: &anyhow::Error) -> bool {
    refused(e).is_some_and(|r| r.status == 402 && r.error == "no_funds")
}

/// Whether an error is the server saying this computer's sign-in has ended.
pub fn signed_out(e: &anyhow::Error) -> bool {
    refused(e).is_some_and(|r| r.status == 401 && r.error == "signed_out")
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

const UNREACHABLE: &str = "Potluck Cloud could not be reached. Check your connection and try again.";

/// Sends a request and gives back the answer once it is known to be a success.
async fn sent(request: reqwest::RequestBuilder) -> Result<reqwest::Response> {
    let resp = request.send().await.map_err(|_| anyhow!(UNREACHABLE))?;
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let wait = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = resp.text().await.unwrap_or_default();
    Err(refusal(status.as_u16(), wait.as_deref(), &body).into())
}

async fn answer(request: reqwest::RequestBuilder) -> Result<Value> {
    let body = sent(request).await?.text().await.map_err(|_| anyhow!(UNREACHABLE))?;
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
    let v = answer(http.post(format!("{}/auth/code", base(server)?)).json(&json!({ "email": email })).timeout(WAIT)).await?;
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
    let v = answer(http.post(format!("{}/auth/verify", base(server)?)).json(&body).timeout(WAIT)).await?;
    let token = v["token"].as_str().unwrap_or_default().to_string();
    if token.is_empty() {
        return Err(anyhow!("Potluck Cloud answered without a sign-in. Try again."));
    }
    Ok(SignedIn { token, email: v["email"].as_str().unwrap_or(email).to_string(), new_account: v["new_account"].as_bool().unwrap_or(false) })
}

/// The email the token belongs to, which also shows the token still works.
pub async fn me(http: &reqwest::Client, server: &str, token: &str) -> Result<String> {
    let v = answer(http.get(format!("{}/auth/me", base(server)?)).bearer_auth(token).timeout(WAIT)).await?;
    Ok(v["email"].as_str().unwrap_or_default().to_string())
}

/// Ends this computer's token on the server.
pub async fn sign_out(http: &reqwest::Client, server: &str, token: &str) -> Result<()> {
    answer(http.post(format!("{}/auth/signout", base(server)?)).bearer_auth(token).timeout(WAIT)).await.map(|_| ())
}

/// Deletes the account for good. `email` is its address, typed again by the
/// person, which the server checks before it deletes anything.
pub async fn delete_account(http: &reqwest::Client, server: &str, token: &str, email: &str) -> Result<()> {
    let request = http.post(format!("{}/v1/account/delete", base(server)?)).bearer_auth(token).json(&json!({ "email": email }));
    answer(request.timeout(WAIT)).await.map(|_| ())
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

/// A name nothing else has: for work that is sent once, or as the start of
/// the names of a recording's requests.
pub fn fresh() -> String {
    let random = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:016x}{:016x}{:x}", random(), random(), now)
}

/// FNV-1a, which gives the same number for the same bytes in every version
/// of the app, as the standard library's own hasher does not promise to.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// What a paid request needs besides the work itself: where to send it,
/// whose it is, which recording it belongs to and what to call it.
#[derive(Clone)]
pub struct Ticket {
    base: String,
    token: String,
    recording: String,
    seed: String,
    kind: char,
    count: Arc<AtomicU64>,
    /// Set when notes written with this ticket stopped at a limit and not
    /// at their end.
    cut: Arc<AtomicBool>,
}

impl Ticket {
    /// `seed` starts the name of every request made with this ticket, and
    /// `kind` keeps transcription's names apart from the notes'.
    pub fn new(cfg: &CloudConfig, recording: &str, seed: &str, kind: char) -> Result<Self> {
        if cfg.server.trim().is_empty() {
            return Err(anyhow!("Potluck Cloud is not available in this version. Choose another service in Settings."));
        }
        if cfg.token.is_empty() {
            return Err(anyhow!("Potluck Cloud is chosen in Settings, but this computer is not signed in. Open Settings, then Potluck Cloud, and sign in."));
        }
        Ok(Self {
            base: format!("{}/v1", base(&cfg.server)?),
            token: cfg.token.clone(),
            recording: recording.chars().take(200).collect(),
            seed: seed.to_string(),
            kind,
            count: Default::default(),
            cut: Default::default(),
        })
    }

    /// Whether the notes written with this ticket were cut off at a limit:
    /// the most that may be written, or what the account could cover.
    pub fn cut_short(&self) -> bool {
        self.cut.load(Ordering::Relaxed)
    }

    /// The name of the next request. The same work sent in the same order
    /// under the same seed gets the same names, which is what lets a second
    /// try go uncharged for what the first already paid; different work
    /// never shares a name.
    pub(crate) fn key(&self, work: &[u8]) -> String {
        format!("{}-{}{}-{:016x}", self.seed, self.kind, self.count.fetch_add(1, Ordering::Relaxed), fingerprint(work))
    }

    fn sign(&self, request: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
        let request = request.bearer_auth(&self.token).header("Idempotency-Key", key);
        if self.recording.is_empty() { request } else { request.header("X-Recording-Id", &self.recording) }
    }
}

/// Whether a request that failed on its `tries`th try (counted from 0) is
/// worth sending again under the same name, and after how long.
pub fn again(e: &anyhow::Error, tries: u32) -> Option<Duration> {
    let secs = match refused(e) {
        // Too many of the account's requests at once: the server says how long.
        Some(r) if r.error == "busy" && tries < 40 => r.wait.clamp(1, 30),
        // An earlier try under this name has not finished on the server yet.
        Some(r) if r.error == "in_progress" && tries < 60 => 5,
        // The hour's requests are used up: wait only if the hour is nearly over.
        Some(r) if r.error == "too_many" && r.wait <= 120 && tries < 3 => r.wait.max(1),
        Some(r) if r.error == "failed" && tries < 2 => 3 + 6 * tries as u64,
        Some(_) => return None,
        // The connection failed or was cut. If the server did the work and
        // charged for it, the same name is not charged again.
        None if tries < 2 => 3 + 6 * tries as u64,
        None => return None,
    };
    Some(Duration::from_secs(secs))
}

/// The error to show once trying again is given up: the hourly limit's
/// says when the work can go on, which the server's own words do not.
fn last_word(e: anyhow::Error) -> anyhow::Error {
    match refused(&e) {
        Some(r) if r.error == "too_many" && r.wait > 0 => {
            let mins = r.wait.div_ceil(60);
            let message = format!("{} Potluck Cloud will take more in about {mins} minute{}. What is done so far is kept.", r.message, if mins == 1 { "" } else { "s" });
            Refused { message, ..r.clone() }.into()
        }
        _ => e,
    }
}

/// Sends one piece of audio, as a WAV file, and gives back the server's
/// answer: its text and, where the model gives them, timed segments.
pub async fn transcribe(http: &reqwest::Client, ticket: &Ticket, wav: Vec<u8>, language: Option<String>) -> Result<Value> {
    let key = ticket.key(&wav);
    let mut tries = 0;
    loop {
        let part = reqwest::multipart::Part::bytes(wav.clone()).file_name("audio.wav").mime_str("audio/wav")?;
        let mut form = reqwest::multipart::Form::new().part("file", part);
        if let Some(language) = &language {
            form = form.text("language", language.clone());
        }
        let request = ticket.sign(http.post(format!("{}/audio/transcriptions", ticket.base)), &key).multipart(form).timeout(WORK_WAIT);
        match answer(request).await {
            Ok(v) => return Ok(v),
            Err(e) => match again(&e, tries) {
                Some(wait) => tokio::time::sleep(wait).await,
                None => return Err(last_word(e)),
            },
        }
        tries += 1;
    }
}

/// Reads the notes as they are written. A stream that stops before the
/// server's closing count of what was used was cut off on the way.
async fn stream(mut resp: reqwest::Response, on_text: llm::OnText<'_>, cut: &AtomicBool) -> Result<String> {
    let (mut sse, mut raw, mut text, mut whole) = (llm::Sse::default(), Vec::new(), String::new(), false);
    while let Some(chunk) = resp.chunk().await.map_err(|_| anyhow!("The connection to Potluck Cloud was lost while the notes were being written."))? {
        if !sse.seen {
            raw.extend_from_slice(&chunk);
        }
        let before = text.len();
        for event in sse.feed(&chunk) {
            if let Some(problem) = event["error"].as_object() {
                let word = |name: &str| problem.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
                let message = if word("message").is_empty() { "The notes stopped part of the way through. Try again.".to_string() } else { word("message") };
                return Err(Refused { status: 502, error: word("error"), message, wait: 0 }.into());
            }
            whole |= event["usage"].is_object();
            if event["choices"][0]["finish_reason"] == "length" {
                cut.store(true, Ordering::Relaxed);
            }
            text.extend(event["choices"][0]["delta"]["content"].as_str());
        }
        if text.len() > before {
            on_text(&text);
        }
    }
    if !sse.seen {
        let whole: Value = serde_json::from_slice(&raw).map_err(|_| anyhow!("Potluck Cloud gave an answer that could not be read."))?;
        if whole["choices"][0]["finish_reason"] == "length" {
            cut.store(true, Ordering::Relaxed);
        }
        return llm::openai_text(&whole);
    }
    if !whole {
        return Err(anyhow!("The connection to Potluck Cloud was lost while the notes were being written."));
    }
    Ok(text)
}

/// Sends the instructions and the transcript, and gives back what the model
/// wrote. With `on_text`, the text is also handed over as it is written.
pub async fn notes(http: &reqwest::Client, ticket: &Ticket, system: &str, user: &str, on_text: Option<llm::OnText<'_>>) -> Result<String> {
    let body = json!({
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
        "stream": on_text.is_some(),
        "max_tokens": NOTES_MAX_TOKENS,
    });
    let key = ticket.key(body.to_string().as_bytes());
    let mut tries = 0;
    loop {
        ticket.cut.store(false, Ordering::Relaxed);
        let request = ticket.sign(http.post(format!("{}/chat/completions", ticket.base)), &key).json(&body);
        let written = match on_text {
            // No limit on the whole of a stream beyond the app's own: only
            // its start is slow, and long notes take as long as they take.
            Some(on_text) => match sent(request).await {
                Ok(resp) => stream(resp, on_text, &ticket.cut).await,
                Err(e) => Err(e),
            },
            None => match answer(request.timeout(WORK_WAIT)).await {
                Ok(v) => {
                    if v["choices"][0]["finish_reason"] == "length" {
                        ticket.cut.store(true, Ordering::Relaxed);
                    }
                    llm::openai_text(&v)
                }
                Err(e) => Err(e),
            },
        };
        match written {
            Ok(text) if !text.trim().is_empty() => return Ok(text),
            Ok(_) => return Err(anyhow!("Potluck Cloud wrote nothing for this transcript.")),
            Err(e) => match again(&e, tries) {
                Some(wait) => tokio::time::sleep(wait).await,
                None => return Err(last_word(e)),
            },
        }
        tries += 1;
    }
}

/// An address the app may hand to the browser: HTTPS, or a server on this
/// computer. The payment page's address comes from the server, and nothing
/// but a web page should ever be opened from it.
pub fn openable(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://").filter(|r| matches!(r.split(['/', ':']).next(), Some("localhost" | "127.0.0.1"))));
    rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/')) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Part of an address, with everything but plain letters and digits encoded.
pub fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A payment's id as the server gives it, which is all that may go in an address.
fn payment_id(id: &str) -> Result<&str> {
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err(anyhow!("That is not a payment this app started."));
    }
    Ok(id)
}

fn topup_path(id: &str) -> Result<String> {
    Ok(format!("wallet/topups/{}", payment_id(id)?))
}

async fn asked(http: &reqwest::Client, server: &str, token: &str, path: &str) -> Result<Value> {
    answer(http.get(format!("{}/v1/{path}", base(server)?)).bearer_auth(token).timeout(WAIT)).await
}

/// Who is signed in, what they can spend and what things cost.
pub async fn account(http: &reqwest::Client, server: &str, token: &str) -> Result<Value> {
    asked(http, server, token, "account").await
}

/// Recent usage and what was added, newest first. `before` is an earlier
/// answer's `next_before`, for the page after it.
pub async fn activity(http: &reqwest::Client, server: &str, token: &str, before: Option<&str>) -> Result<Value> {
    let more = before.map(|b| format!("&before={}", encoded(b))).unwrap_or_default();
    asked(http, server, token, &format!("activity?limit=20{more}")).await
}

/// Everything charged for one recording: its transcription and its notes.
pub async fn recording_usage(http: &reqwest::Client, server: &str, token: &str, recording: &str) -> Result<Value> {
    asked(http, server, token, &format!("usage/recording?id={}", encoded(recording))).await
}

/// Whether money can be added now, and the amounts to offer.
pub async fn topup_options(http: &reqwest::Client, server: &str, token: &str) -> Result<Value> {
    asked(http, server, token, "wallet/topups/options").await
}

/// Starts a payment of so many whole rupees. The answer has the page to open.
pub async fn start_topup(http: &reqwest::Client, server: &str, token: &str, rupees: u64) -> Result<Value> {
    let request = http.post(format!("{}/v1/wallet/topups", base(server)?)).bearer_auth(token).json(&json!({ "rupees": rupees }));
    answer(request.timeout(WAIT)).await
}

/// Keeps the person's own GSTIN and state for their tax invoices. Both may be empty.
pub async fn set_billing(http: &reqwest::Client, server: &str, token: &str, gstin: &str, state: &str) -> Result<Value> {
    let request = http.put(format!("{}/v1/wallet/billing", base(server)?)).bearer_auth(token).json(&json!({ "gstin": gstin, "state": state }));
    answer(request.timeout(WAIT)).await
}

/// Starts a payment by UPI of so many whole rupees. The answer has the QR code to
/// pay it by. Nothing is added to the wallet until an admin has confirmed the payment.
pub async fn start_upi(http: &reqwest::Client, server: &str, token: &str, rupees: u64) -> Result<Value> {
    let request = http.post(format!("{}/v1/wallet/upi", base(server)?)).bearer_auth(token).json(&json!({ "rupees": rupees }));
    answer(request.timeout(WAIT)).await
}

/// Says a UPI payment was made, with the number the person's UPI app shows for it.
pub async fn upi_paid(http: &reqwest::Client, server: &str, token: &str, id: &str, utr: &str) -> Result<Value> {
    let request = http.post(format!("{}/v1/wallet/upi/{}/utr", base(server)?, payment_id(id)?)).bearer_auth(token).json(&json!({ "utr": utr }));
    answer(request.timeout(WAIT)).await
}

/// The account's latest UPI payments that were sent to be confirmed.
pub async fn upi_requests(http: &reqwest::Client, server: &str, token: &str) -> Result<Value> {
    asked(http, server, token, "wallet/upi").await
}

/// Asks for another way to pay. It is an email to the people who run Potluck Cloud.
pub async fn ask_to_pay(http: &reqwest::Client, server: &str, token: &str, message: &str) -> Result<()> {
    let request = http.post(format!("{}/v1/wallet/ask", base(server)?)).bearer_auth(token).json(&json!({ "message": message }));
    sent(request.timeout(WAIT)).await.map(|_| ())
}

/// How a payment stands, with the wallet as it is now.
pub async fn topup(http: &reqwest::Client, server: &str, token: &str, id: &str) -> Result<Value> {
    asked(http, server, token, &topup_path(id)?).await
}

/// The printable receipt of a paid top-up, as a whole page.
pub async fn receipt(http: &reqwest::Client, server: &str, token: &str, id: &str) -> Result<String> {
    let request = http.get(format!("{}/v1/{}/receipt?format=html", base(server)?, topup_path(id)?)).bearer_auth(token).timeout(WAIT);
    sent(request).await?.text().await.map_err(|_| anyhow!(UNREACHABLE))
}
