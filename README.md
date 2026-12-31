<div align="center">
  <img src="docs/logo.png" alt="Potluck" width="128">
  <h1>Potluck</h1>
  <p><strong>Bring your own model to the meeting. Notes written by the AI you choose: your own API key, a model running on your computer, or the Claude Code or Codex you already pay for.</strong></p>
  <p>
    <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-6d5ef5.svg"></a>
    <a href="https://github.com/tools-plus/potluck/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/tools-plus/potluck?color=6d5ef5"></a>
    <img alt="macOS" src="https://img.shields.io/badge/macOS-14.6%2B%20Apple%20Silicon-6d5ef5?logo=apple&logoColor=white">
    <img alt="Windows" src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-6d5ef5">
  </p>
  <p><a href="https://potluck.mguptahub.com/"><strong>Read the documentation</strong></a> · <a href="https://github.com/tools-plus/potluck/releases/latest">Download</a></p>
</div>

Potluck records any call on your computer, transcribes it, and hands the transcript to **your** model to write the notes. Use your own OpenAI, Anthropic, Gemini or OpenRouter key, point it at any OpenAI-compatible server, run a local model through Ollama so nothing leaves your computer, or let the Claude Code or Codex already installed on your computer write them under its own sign-in. There is no account, no subscription and no built-in AI service in the middle.

It does not join your call as a bot. It records your microphone and the computer's sound, so it works with Google Meet, Microsoft Teams, Zoom, WhatsApp, FaceTime, a phone call on speaker, or a video you are watching.

![Notes](docs/screenshots/notes.png)

## Why you might want it

- **Use your own model.** You pick the service and the exact model that writes your notes, and you can change it at any time. Pay the provider directly for what you use, reuse an assistant subscription you already have, or pay nothing with a local model.
- **Your instructions, your format.** The prompt that writes the notes is yours to edit. Rewrite any recording's notes with a different model or different instructions.
- **Runs offline if you want.** Speech-to-text runs on your computer with Whisper, Parakeet or TinyASR, and notes can come from Ollama.
- **Your recordings stay with you.** Audio, transcripts and notes are plain files in your Documents folder.
- **Works with every calling app.** Nothing to install in Meet, Teams or Zoom, and nobody sees a recorder join.
- **No time limit.** Record a five-minute call or a three-hour workshop.

## Install

Download the latest installer from the [Releases](https://github.com/tools-plus/potluck/releases) page.

### macOS (Apple Silicon, macOS 14.6 or later)

1. Open the `.dmg` and drag **Potluck** to **Applications**.
2. Open the app. It asks for **Microphone** and **System Audio Recording** permission the first time you record. Allow both.

The app is not signed with an Apple developer certificate. If macOS says the app is damaged or cannot be opened, run this once in Terminal and open it again:

```bash
xattr -dr com.apple.quarantine "/Applications/Potluck.app"
```

### Windows 10 or 11 (x64)

Run the `-setup.exe` (or the `.msi`). If SmartScreen shows a warning, choose **More info**, then **Run anyway**.

## Your first recording

1. **Follow the setup.** The first time Potluck opens, a short setup looks at your computer (processor, memory, graphics) and suggests transcribing on it or with a cloud service. On a Mac with Apple Silicon it suggests the *Large v3 Turbo* speech model, a one-time download.
2. **Choose what writes the notes.** In the same setup, Claude Code or Codex is offered if it is installed, and needs no API key. Otherwise pick a cloud service and paste its key. You can also keep transcripts only. Everything can be changed later in **Settings**.
3. **Start.** Press **Start recording** in the window, choose **Start Recording** from the menu bar icon, or press `Ctrl+Alt+R` from any app.
4. **Stop.** Press **Stop recording** and confirm. The transcript appears first and the notes follow.

![Recording with a live transcript](docs/screenshots/recording.png)

## What you can do

| | |
|---|---|
| **Live transcript** | Words appear while the call is still going. |
| **Speaker names** | Your voice and the other side are recorded as separate tracks. The other participants are told apart by voice. Rename *Speaker 1* once and the app recognises that voice in later recordings. |
| **Notes** | Summary, key points, decisions and action items. Change the instructions in Settings to get notes in your own format, or press **Rewrite notes** to try again. |
| **Edit notes** | Click in the notes and type, as in a document, and tick off action items. Changes save as you make them. |
| **Pause and resume** | Pause for the parts of a call that should stay off the record, then carry on in the same recording. |
| **Continue later** | Add a new part to a recording after it was stopped; the earlier transcript is kept and the new part is added to it. |
| **Mute yourself** | Keep your own voice out of the recording for a while; the call's sound is still recorded. |
| **Search** | `Cmd+K` (`Ctrl+K` on Windows) searches every title, tag, note and transcript. Arrow keys move through the results, and Enter opens one at the place the words were found. |
| **Tags** | File recordings and notes under tags, and filter the list by tag or to what is still untagged. Recordings and notes each have their own tab. |
| **Notes without a recording** | Press New note to write a plan or a to-do list by hand, kept beside your recordings. |
| **Listen back** | Play a recording, or click the time on any transcript line to hear what was said there. |
| **A language per recording** | When a transcript comes out in the wrong language, transcribe that recording again in the one that was spoken. |
| **Transcript only** | Turn off **Write notes from the transcript** in Settings if you do not want notes. |
| **Many languages** | Leave the language on `auto`, set one such as `en`, or list the ones you speak, for example `hi, en`. Speech is written in the language it was spoken in, not translated. |
| **Import** | Add a recording you already have, from a file or a direct link to an audio file. |
| **Export** | Save notes or a transcript as Word or PDF, with the date and page number on every page, or copy them as text. |
| **Shortcut** | One system-wide shortcut starts and stops a recording. Change it in Settings. |
| **Rich notes** | Notes show tables, task lists, code blocks and diagrams written as Mermaid, so an assistant can add a flow or a chart. |
| **AI assistant access** | Let Claude Code or Codex on your computer search and read your recordings, edit notes and add a recording from text, over MCP. Off until you turn it on under **Settings → Assistants**, which also gives the one-line command to connect each assistant. |
| **Room for your notes** | Collapse the sidebar to a narrow strip that keeps only the record button and Settings. |
| **Updates itself** | Potluck tells you when a new version is out and installs it when you say so. Every update is checked against the project's signing key first. |
| **Recording indicator** | The menu bar or tray icon shows a red dot while a recording is running. |

![Notes with a table and a diagram](docs/screenshots/rich-notes.png)

![Settings](docs/screenshots/settings.png)

## Choosing services

| Step | Runs on your computer | Cloud options |
|---|---|---|
| Speech to text | Whisper, Parakeet or TinyASR (downloaded in the app) | OpenAI, Google Gemini, OpenRouter, Groq, any OpenAI-compatible server |
| Notes | Ollama, or any local OpenAI-compatible server | OpenAI, Anthropic Claude, Google Gemini, OpenRouter; or an installed Claude Code or Codex |

Cloud services need your own API key and bill you directly. An installed assistant needs no key: it runs under the account it is signed in to, within that account's usage limits.

## Use it from Claude Code or Codex (MCP)

Potluck includes an MCP server, so an assistant on your computer can work with your recordings: *"what did we decide about pricing last week?"*, *"add these action items to yesterday's call"*, *"save this as a note with a diagram"*.

1. Open **Settings → Assistants** and copy the command for your assistant. It already contains the right path for your computer.
2. Run it once in a terminal. On macOS it looks like this:

   ```bash
   claude mcp add --scope user potluck -- "/Applications/Potluck.app/Contents/MacOS/potluck" mcp
   ```

   ```bash
   codex mcp add potluck -- "/Applications/Potluck.app/Contents/MacOS/potluck" mcp
   ```

3. Back in **Settings → Assistants**, turn on **Let AI assistants on this computer read and add to recordings** and press **Save**.

| Tool | What it does |
|---|---|
| `list_recordings` | Lists recordings, newest first |
| `search_recordings` | Finds recordings by words in the title, tags, notes or transcript |
| `get_notes` | Reads a recording's notes |
| `get_transcript` | Reads a recording's transcript, in pieces if it is long |
| `save_notes` | Adds to or replaces a recording's notes |
| `rename_recording` | Changes a recording's title |
| `list_tags` | Lists your tags and how many recordings carry each |
| `tag_recording` | Sets a recording's tags |
| `add_recording` | Adds a new recording from text, with no audio |

- **Nothing can be deleted.** There is no delete tool, the audio is never touched, and a recording that is still running or being processed cannot be changed. Replaced notes are kept as `notes.previous.md`.
- **Off by default.** While the setting is off, every tool is refused. Turning it off stops access at once.
- **No server left running.** The assistant starts Potluck's helper only when it needs it. It reads the recordings folder directly, so the app does not have to be open, and it opens no network port.
- **Notes can be rich.** Assistants can write tables and Mermaid diagrams, and Potluck draws them.
- **What an assistant reads leaves your computer.** It goes to the company that runs that assistant, under your account with them.

## Privacy

- Each recording is a folder in `Documents/Potluck/` holding the audio, the transcript and the notes. Delete the folder and the recording is gone.
- API keys are kept in the system keychain (macOS Keychain, Windows Credential Manager), never in a file.
- Nothing leaves your computer unless you pick a cloud service. If you do, the audio goes to the speech service you chose and the transcript goes to the notes service you chose. Nothing is sent anywhere else, and the app collects no usage data.
- When it opens, Potluck asks GitHub whether a newer version exists. Only that question is sent, nothing about you or your recordings. Turn it off under **Settings → Recording**.
- AI assistant access is off by default. When you turn it on, whatever an assistant reads from your recordings goes to the company that runs that assistant. Assistants can never delete a recording.

Recording a conversation can require the consent of everyone on the call. Check the rules that apply to you, and tell people you are recording.

## Build from source

You need Rust (stable), Node 20 or later, CMake and a C/C++ compiler.

```bash
git clone https://github.com/tools-plus/potluck && cd potluck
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
| `src-tauri/cloud-api.md` | what the app may ask of Potluck Cloud, the optional paid service |
| `ui/` | the app window |
| `design/` | icon sources |
| `docs/` | the documentation site, with the logo, screenshots and release notes |
| `.github/workflows/build.yml` | installer builds, run on demand or on a version tag |

## Licence

Potluck is built with open-source software. Their licence notices are in [docs/open-source-licences.txt](docs/open-source-licences.txt), which is also on the website, and a copy for each platform ships inside the app.

Potluck is free software, released under the [GNU General Public License v3.0](LICENSE) or later. It comes with no warranty.
