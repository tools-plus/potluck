<div align="center">
  <img src="docs/logo.png" alt="Meeting Recorder" width="128">
  <h1>Meeting Recorder</h1>
  <p><strong>Meeting notes written by the model you choose: your own API key, or a model running on your computer.</strong></p>
  <p>
    <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-6d5ef5.svg"></a>
    <a href="https://github.com/tools-plus/meeting-recorder/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/tools-plus/meeting-recorder?color=6d5ef5"></a>
    <img alt="macOS" src="https://img.shields.io/badge/macOS-14.6%2B%20Apple%20Silicon-6d5ef5?logo=apple&logoColor=white">
    <img alt="Windows" src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-6d5ef5">
  </p>
</div>

Meeting Recorder records any call on your computer, transcribes it, and hands the transcript to **your** model to write the notes. Use your own OpenAI, Anthropic, Gemini or OpenRouter key, point it at any OpenAI-compatible server, or run a local model through Ollama so nothing leaves your computer. There is no account, no subscription and no built-in AI service in the middle.

It does not join your call as a bot. It records your microphone and the computer's sound, so it works with Google Meet, Microsoft Teams, Zoom, WhatsApp, FaceTime, a phone call on speaker, or a video you are watching.

![Meeting notes](docs/screenshots/notes.png)

## Why you might want it

- **Use your own model.** You pick the service and the exact model that writes your notes, and you can change it at any time. Pay the provider directly for what you use, or pay nothing with a local model.
- **Your instructions, your format.** The prompt that writes the notes is yours to edit. Rewrite any meeting's notes with a different model or different instructions.
- **Runs offline if you want.** Speech-to-text runs on your computer with Whisper, and notes can come from Ollama.
- **Your recordings stay with you.** Audio, transcripts and notes are plain files in your Documents folder.
- **Works with every calling app.** Nothing to install in Meet, Teams or Zoom, and nobody sees a recorder join.
- **No time limit.** Record a five-minute call or a three-hour workshop.

## Install

Download the latest installer from the [Releases](https://github.com/tools-plus/meeting-recorder/releases) page.

### macOS (Apple Silicon, macOS 14.6 or later)

1. Open the `.dmg` and drag **Meeting Recorder** to **Applications**.
2. Open the app. It asks for **Microphone** and **System Audio Recording** permission the first time you record. Allow both.

The app is not signed with an Apple developer certificate. If macOS says the app is damaged or cannot be opened, run this once in Terminal and open it again:

```bash
xattr -dr com.apple.quarantine "/Applications/Meeting Recorder.app"
```

### Windows 10 or 11 (x64)

Run the `-setup.exe` (or the `.msi`). If SmartScreen shows a warning, choose **More info**, then **Run anyway**.

## Your first recording

1. **Pick a speech model.** Open **Settings**, and under **Transcription** download a Whisper model. *Large v3 Turbo* is a good default. This is the only download you need to work offline.
2. **Pick a notes service.** Under **Meeting notes**, choose a service and model. Paste your API key if the service needs one. Skip this step if you only want transcripts.
3. **Start.** Press **Start recording** in the window, choose **Start Recording** from the menu bar icon, or press `Ctrl+Alt+R` from any app.
4. **Stop.** Press **Stop recording** and confirm. The transcript appears first and the notes follow.

![Recording with a live transcript](docs/screenshots/recording.png)

## What you can do

| | |
|---|---|
| **Live transcript** | Words appear while the call is still going. |
| **Speaker names** | Your voice and the other side are recorded as separate tracks. The other participants are told apart by voice. Rename *Speaker 1* once and the app recognises that voice in later meetings. |
| **Meeting notes** | Summary, key points, decisions and action items. Change the instructions in Settings to get notes in your own format, or press **Rewrite notes** to try again. |
| **Transcript only** | Turn off **Write notes from the transcript** in Settings if you do not want notes. |
| **Many languages** | Leave the language on `auto`, set one such as `en`, or list the ones you speak, for example `hi, en`. Speech is written in the language it was spoken in, not translated. |
| **Import** | Add a recording you already have, from a file or a direct link to an audio file. |
| **Export** | Save notes or a transcript as Word or PDF, or copy them as text. |
| **Shortcut** | One system-wide shortcut starts and stops a recording. Change it in Settings. |
| **Recording indicator** | The menu bar or tray icon shows a red dot while a recording is running. |

![Settings](docs/screenshots/settings.png)

## Choosing services

| Step | Runs on your computer | Cloud options |
|---|---|---|
| Speech to text | Whisper (downloaded in the app) | OpenAI, Google Gemini, OpenRouter, Groq, any OpenAI-compatible server |
| Notes | Ollama, or any local OpenAI-compatible server | OpenAI, Anthropic Claude, Google Gemini, OpenRouter |

Cloud services need your own API key and bill you directly.

## Privacy

- Each meeting is a folder in `Documents/Meeting Recorder/` holding the audio, the transcript and the notes. Delete the folder and the meeting is gone.
- API keys are kept in the system keychain (macOS Keychain, Windows Credential Manager), never in a file.
- Nothing leaves your computer unless you pick a cloud service. If you do, the audio goes to the speech service you chose and the transcript goes to the notes service you chose. Nothing is sent anywhere else, and the app collects no usage data.

Recording a conversation can require the consent of everyone on the call. Check the rules that apply to you, and tell people you are recording.

## Build from source

You need Rust (stable), Node 20 or later, CMake and a C/C++ compiler.

```bash
git clone https://github.com/tools-plus/meeting-recorder && cd meeting-recorder
npm install
npm run dev      # run the app from source
npm run build    # installers in src-tauri/target/release/bundle
```

On Windows, also install the Visual Studio Build Tools (C++ workload) and LLVM (`winget install LLVM.LLVM`), which the Whisper bindings need. Whisper runs on the CPU there by default. For an NVIDIA GPU, add `features = ["cuda"]` to the non-macOS `whisper-rs` line in `src-tauri/Cargo.toml`.

Run the tests:

```bash
cd src-tauri && cargo test
```

The app is [Tauri 2](https://tauri.app) with a Rust core and a plain HTML, CSS and JavaScript window. Audio capture uses a Core Audio tap on macOS and WASAPI loopback on Windows. Transcription uses [whisper.cpp](https://github.com/ggerganov/whisper.cpp) through `whisper-rs`.

| Path | Contents |
|---|---|
| `src-tauri/src/` | recording, transcription, speaker separation, notes, import and export |
| `ui/` | the app window |
| `design/` | icon sources |
| `docs/` | logo and screenshots |
| `.github/workflows/build.yml` | installer builds, run on demand or on a version tag |

## Licence

Meeting Recorder is free software, released under the [GNU General Public License v3.0](LICENSE) or later. It comes with no warranty.
