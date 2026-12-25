# Meeting Recorder

A small desktop app for macOS and Windows that records any call on your computer, transcribes it, and writes meeting notes. It works with Google Meet, Microsoft Teams, Zoom, WhatsApp, FaceTime or anything else that plays sound, because it records the computer's audio rather than joining the call.

Recordings, transcripts and notes stay on your computer. Transcription can run fully offline, and notes are written by the AI service you choose, including a local one.

## Features

- **Records both sides**: your microphone and the computer's sound, as separate tracks, with no time limit.
- **Live transcript** while the call is in progress.
- **Offline transcription** with Whisper models downloaded from inside the app, or a cloud speech service if you prefer.
- **Speaker separation**: tells the other participants apart by voice, lets you name them, and recognises named voices in later meetings.
- **Meeting notes** with a summary, key points, decisions and action items, from OpenAI, Anthropic, Gemini, OpenRouter, Ollama or any OpenAI-compatible server. Notes can be turned off to keep the transcript only.
- **Import** an existing recording from a file or a direct link.
- **Export** notes or transcripts to Word or PDF.
- **Stays out of the way**: lives in the menu bar or system tray, with a system-wide shortcut to start and stop and an indicator while recording.

## Install

Download the latest installer from the [Releases](../../releases) page.

- **macOS** (Apple Silicon, 14.6 or later): open the `.dmg` and drag the app to Applications. The first recording asks for Microphone and System Audio Recording permission.
- **Windows** 10 or 11 (x64): run the `-setup.exe` or the `.msi`.

The builds are not signed with a developer certificate, so the system may warn you the first time you open the app.

## Setup

Open **Settings** to choose:

- the speech model: a local Whisper model (downloaded on request) or a cloud service;
- the notes service and model, with your own API key where one is needed;
- the spoken language, for example `auto`, `en`, or a list such as `hi, en`;
- the shortcut that starts and stops a recording (default `Ctrl+Alt+R`).

## Privacy

- Audio, transcripts and notes are saved in `Documents/Meeting Recorder/`, one folder per meeting.
- API keys are stored in the system keychain (macOS Keychain, Windows Credential Manager), never in a file.
- Nothing leaves your computer unless you choose a cloud service; then audio goes to the speech service and the transcript to the notes service you configured.

Recording a conversation may need the consent of everyone on the call. Check the rules that apply to you.

## Build from source

Requires Rust (stable), Node 20 or later, CMake and a C/C++ compiler.

```bash
npm install
npm run dev      # run from source
npm run build    # installers in src-tauri/target/release/bundle
```

On Windows, also install the Visual Studio Build Tools (C++ workload) and LLVM (`winget install LLVM.LLVM`), which the Whisper bindings need. Whisper runs on the CPU there by default; for an NVIDIA GPU, add `features = ["cuda"]` to the non-macOS `whisper-rs` line in `src-tauri/Cargo.toml`.

Run the tests with:

```bash
cd src-tauri && cargo test
```

## How it is built

[Tauri 2](https://tauri.app) with a Rust core and a plain HTML, CSS and JavaScript interface. Audio capture uses a Core Audio tap on macOS and WASAPI loopback on Windows; transcription uses [whisper.cpp](https://github.com/ggerganov/whisper.cpp) through `whisper-rs`.

| Path | Contents |
|---|---|
| `src-tauri/src/` | recording, transcription, speaker separation, notes, import and export |
| `ui/` | the app window |
| `design/` | icon sources |
| `.github/workflows/build.yml` | installer builds, run on demand or on a version tag |

## Licence

Meeting Recorder is free software, released under the [GNU General Public License v3.0](LICENSE) or later. It comes with no warranty.
