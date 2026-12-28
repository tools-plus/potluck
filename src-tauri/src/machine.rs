//! What this computer has, and what to suggest for transcription on it.
//! Used by the first-run setup. Nothing here leaves the computer.

use std::process::Command;

use serde::Serialize;
use serde_json::Value;

use crate::stt;

#[derive(Serialize, Default, Clone, PartialEq, Debug)]
pub struct Machine {
    /// "macOS", "Windows" or "Linux"
    pub os: &'static str,
    /// The processor's name, or empty when it could not be read.
    pub cpu: String,
    /// Logical processors.
    pub cores: usize,
    /// Memory in whole gigabytes; 0 when it could not be read.
    pub ram_gb: u64,
    /// Graphics chips, or empty when they could not be read.
    pub gpu: Vec<String>,
    pub apple_silicon: bool,
}

#[derive(Serialize, PartialEq, Debug)]
pub struct Advice {
    /// Transcribe on this computer; false suggests a cloud service.
    pub local: bool,
    /// The speech model to start with when transcribing here.
    pub model: &'static str,
    pub why: String,
}

/// Which way to transcribe is the better start on a computer like this.
/// Whisper uses the graphics chip only on Apple Silicon; everywhere else
/// both engines run on the processor, where Parakeet is the fast one.
pub fn advise(m: &Machine) -> Advice {
    let known = m.ram_gb > 0;
    if m.apple_silicon {
        return if known && m.ram_gb < 8 {
            Advice { local: true, model: "small", why: format!("Apple Silicon runs speech models on its graphics chip. With {} GB of memory, the small Whisper model is the safe start.", m.ram_gb) }
        } else {
            Advice { local: true, model: "large-v3-turbo-q5", why: "Apple Silicon runs speech models on its graphics chip, so transcribing here is fast and nothing leaves your computer.".into() }
        };
    }
    if m.cores >= 6 && (!known || m.ram_gb >= 12) {
        Advice { local: true, model: stt::PARAKEET, why: format!("On this computer speech models run on the processor, not the graphics chip. With {} processor threads{} the Parakeet model should keep up, and nothing leaves your computer.", m.cores, if known { format!(" and {} GB of memory", m.ram_gb) } else { String::new() }) }
    } else {
        Advice { local: false, model: stt::PARAKEET, why: format!("On this computer speech models run on the processor, not the graphics chip. With {} processor threads{} that is likely to be slow, so a cloud service is the better start. You can still choose to transcribe here.", m.cores, if known { format!(" and {} GB of memory", m.ram_gb) } else { String::new() }) }
    }
}

/// Bytes to whole gigabytes, rounded: 17 179 869 184 is 16.
pub fn gigabytes(bytes: u64) -> u64 {
    (bytes as f64 / 1_073_741_824.0).round() as u64
}

/// Reads what Windows reports about itself, as written by `WINDOWS_QUERY`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_facts(text: &str) -> (String, u64, Vec<String>) {
    let v: Value = serde_json::from_str(text.trim()).unwrap_or(Value::Null);
    let cpu = v["cpu"].as_str().unwrap_or("").trim().to_string();
    let ram = v["ram"].as_u64().or_else(|| v["ram"].as_f64().map(|f| f as u64)).unwrap_or(0);
    // One chip comes as a string, several as a list.
    let mut gpu: Vec<String> = match &v["gpu"] {
        Value::String(s) => vec![s.clone()],
        Value::Array(list) => list.iter().filter_map(|g| g.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    gpu.iter_mut().for_each(|g| *g = g.trim().to_string());
    gpu.retain(|g| !g.is_empty());
    gpu.dedup();
    (cpu, gigabytes(ram), gpu)
}

#[cfg(windows)]
const WINDOWS_QUERY: &str = "@{cpu=(Get-CimInstance Win32_Processor | Select-Object -First 1).Name; ram=(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory; gpu=@(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name })} | ConvertTo-Json -Compress";

/// The first line a command prints, or nothing if it cannot be run.
#[allow(dead_code)]
fn said(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Looks at this computer. Anything that cannot be read is left empty.
pub fn look() -> Machine {
    let mut m = Machine {
        os: if cfg!(target_os = "macos") { "macOS" } else if cfg!(windows) { "Windows" } else { "Linux" },
        cores: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    {
        m.apple_silicon = cfg!(target_arch = "aarch64") || said("sysctl", &["-n", "hw.optional.arm64"]).as_deref() == Some("1");
        m.cpu = said("sysctl", &["-n", "machdep.cpu.brand_string"]).unwrap_or_default();
        m.ram_gb = said("sysctl", &["-n", "hw.memsize"]).and_then(|s| s.parse().ok()).map(gigabytes).unwrap_or(0);
        if m.apple_silicon && !m.cpu.is_empty() {
            m.gpu = vec![format!("{} (built in)", m.cpu)];
        }
    }
    #[cfg(windows)]
    {
        if let Some(text) = said("powershell", &["-NoProfile", "-NonInteractive", "-Command", WINDOWS_QUERY]) {
            (m.cpu, m.ram_gb, m.gpu) = windows_facts(&text);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let field = |text: &str, key: &str| text.lines().find(|l| l.starts_with(key)).and_then(|l| l.split(':').nth(1)).map(|v| v.trim().to_string());
        m.cpu = std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|t| field(&t, "model name")).unwrap_or_default();
        m.ram_gb = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|t| field(&t, "MemTotal"))
            .and_then(|v| v.split_whitespace().next().and_then(|kb| kb.parse::<u64>().ok()))
            .map(|kb| gigabytes(kb * 1024))
            .unwrap_or(0);
    }
    m
}
