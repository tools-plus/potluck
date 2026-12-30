# Potluck documentation

Potluck records any call and has the AI you choose write the notes. These pages cover installing it, using it, and every setting.

- [Download for macOS](https://github.com/tools-plus/potluck/releases/latest)
- [Download for Windows](https://github.com/tools-plus/potluck/releases/latest)

## What it is

Potluck is a small app that lives in the macOS menu bar or the Windows system tray. You start a recording, have your call, and stop. You get:

- a **transcript** with clock times and speaker names;
- **notes**: a summary, key points, decisions and action items;
- the **audio**, kept as two files: your microphone and the computer's sound.

![A recording's notes in Potluck](https://potluck.mguptahub.com/screenshots/notes.png)

You can also write a [note of your own](https://potluck.mguptahub.com/docs/notes.md#new-note), with nothing recorded, and keep it beside your recordings.

## Where to start

- [Install](https://potluck.mguptahub.com/docs/install.md): macOS and Windows, and how updates work.
- [First recording](https://potluck.mguptahub.com/docs/first-recording.md): From a fresh install to your first notes.
- [Settings](https://potluck.mguptahub.com/docs/settings.md): Every setting, what it does and its default.
- [Troubleshooting](https://potluck.mguptahub.com/docs/troubleshooting.md): When something is missing, slow or wrong.

## Use your own model

The app has no AI service of its own. The notes are written by the model you choose: OpenAI, Anthropic Claude, Google Gemini or OpenRouter with your own API key, any OpenAI-compatible server, a local model through Ollama, or the Claude Code or Codex already installed on your computer. You can change the model and the instructions at any time and rewrite a recording's notes with them. See [Notes](https://potluck.mguptahub.com/docs/notes.md).

## How recording works

The app does not join your call. It records two things on your own computer: your microphone, and the sound the computer is playing. That is why it works with Google Meet, Microsoft Teams, Zoom, WhatsApp, FaceTime or any other app, and why nobody on the call sees a recorder join.

The two sources are kept as separate tracks. Your microphone is you. The computer's sound is everyone else. This is how the transcript knows who said what before any voice matching happens.

> **Use headphones when you can.** With speakers, your microphone also hears the other side. The app removes those repeated words from your track, but headphones give a cleaner result.

## What runs where

| Step | On your computer | Cloud options |
| --- | --- | --- |
| Recording | Always | None |
| Speech to text | Whisper, Parakeet or TinyASR, downloaded in the app | OpenAI, Google Gemini, OpenRouter, Groq, any OpenAI-compatible server |
| Telling speakers apart | Always | None |
| Notes | Ollama, or any local OpenAI-compatible server | OpenAI, Anthropic Claude, Google Gemini, OpenRouter; or an installed Claude Code or Codex |

For what leaves your computer in each case, see [Privacy and consent](https://potluck.mguptahub.com/docs/privacy.md).
