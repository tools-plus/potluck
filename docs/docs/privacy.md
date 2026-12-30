# Privacy and consent

Potluck has no account, no analytics and no usage reporting. What leaves your computer depends only on the services you choose.

## What stays on your computer

- Recording, speaker matching and local transcription happen on your computer.
- Recordings, transcripts, notes and remembered voices are files on your disk.
- API keys are in the system keychain.

## What is sent, and to whom

| If you choose | What is sent | To |
| --- | --- | --- |
| A cloud speech service | The audio | That service |
| A cloud notes service | The transcript and your instructions | That service |
| An installed assistant for notes (Claude Code, Codex) | The transcript and your instructions | The assistant's provider |
| AI assistant access (MCP) | The notes and transcripts the assistant reads | The assistant's provider |

Nothing is sent anywhere else. Each of those services handles what it receives under its own terms and your account with it.

## Other connections

- The Whisper or Parakeet model you ask for, from Hugging Face, or the TinyASR model you ask for, from GitHub.
- A small voice model, fetched once from GitHub the first time speakers are told apart.
- The update check when the app opens, which asks GitHub for the latest release. It can be [turned off](https://potluck.mguptahub.com/docs/settings.md#check_updates).
- Any link you import.

## A fully offline setup

Use a local speech model with Ollama for notes, or turn notes off, and turn off the update check. After the models are downloaded, the app then makes no connections at all.

## Ask before you record

> **In many places it is against the law to record a conversation unless everyone taking part agrees.** Rules differ by country and state, and workplaces often have their own. Tell people you are recording and check the rules that apply to you.

Because Potluck does not join the call, nobody else sees that a recording is being made. Telling them is up to you.
