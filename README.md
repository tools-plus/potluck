# Meeting Recorder

Records your microphone and the computer's sound during any call (Meet, Teams, Zoom, WhatsApp, FaceTime), then transcribes it and writes meeting notes. Tauri 2 + Rust. Personal tool, not for distribution.

## Build

Needs Rust (stable), Node 20+, CMake and a C/C++ compiler.

```bash
npm install
npm run build        # release app/installer in src-tauri/target/release/bundle
npm run dev          # run from source
```

**macOS** 14.6 or later. First recording asks for Microphone and System Audio Recording permission.

**Windows** 10/11: install Visual Studio Build Tools (C++ workload), CMake and LLVM (`winget install LLVM.LLVM`, needed to build whisper.cpp bindings), then the same commands. System audio uses WASAPI loopback, no extra driver. Whisper runs on CPU by default: choose the Small model, or use a cloud speech service in Settings. For an NVIDIA GPU, add `features = ["cuda"]` to the non-macOS `whisper-rs` line in `src-tauri/Cargo.toml`.

## Where things live

- Meetings: `Documents/Meeting Recorder/<date_time>/` with `mic.wav`, `system.wav`, `transcript.md`, `notes.md`.
- Settings, including API keys in plain text (owner-only file): the app config folder, `config.json`.
- Speech models: the app data folder, `models/`.

## Tests

```bash
cd src-tauri && cargo test
```
