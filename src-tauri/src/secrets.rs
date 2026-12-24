//! API keys are kept in the operating system's credential store (Keychain
//! on macOS, Credential Manager on Windows), encrypted with the user's
//! login, and never in the settings file.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

use crate::config::Config;

const SERVICE: &str = "Meeting Recorder";
const ACCOUNT: &str = "api-keys";

/// One entry holds both keys, so the system asks for access once.
#[derive(Serialize, Deserialize, Default, PartialEq)]
struct Keys {
    stt: String,
    llm: String,
}

fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| anyhow!("opening the system credential store: {e}"))
}

/// Copies the stored keys into `cfg`.
pub fn fill(cfg: &mut Config) -> Result<()> {
    let keys: Keys = match entry()?.get_password() {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(keyring::Error::NoEntry) => Keys::default(),
        Err(e) => return Err(anyhow!("reading the API keys from the system credential store: {e}")),
    };
    cfg.stt.api_key = keys.stt;
    cfg.llm.api_key = keys.llm;
    Ok(())
}

/// Saves the keys in `cfg`, or removes the entry when there are none.
pub fn store(cfg: &Config) -> Result<()> {
    let keys = Keys { stt: cfg.stt.api_key.trim().to_string(), llm: cfg.llm.api_key.trim().to_string() };
    let entry = entry()?;
    let result = if keys == Keys::default() {
        match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            other => other,
        }
    } else {
        entry.set_password(&serde_json::to_string(&keys)?)
    };
    result.map_err(|e| anyhow!("saving the API keys in the system credential store: {e}"))
}
