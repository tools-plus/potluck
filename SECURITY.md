# Security

## Supported versions

Fixes are made on the latest release only. Please update to the newest version from the [Releases](https://github.com/tools-plus/potluck/releases) page before reporting a problem.

## Reporting a vulnerability

Please do not open a public issue for a security problem.

Report it privately through GitHub: open the repository's **Security** tab and choose **Report a vulnerability**. Include:

- what the problem is and what it lets someone do;
- the steps to reproduce it;
- the app version and your operating system.

You should get a reply within a week. Once a fix is released, the report is published as a security advisory, with credit to you if you would like it.

## What counts

Potluck handles private conversations, so these are treated as security problems:

- API keys being written to a file, a log, or anywhere other than the system keychain;
- audio, transcripts or notes being sent anywhere other than the services the user chose;
- a crafted audio file, link or model list making the app run code or write outside its own folders;
- recording starting without the user asking for it;
- an AI assistant reaching recordings while assistant access is turned off, deleting anything, or reading or writing outside the recordings folder.

## How the app protects your data

- Recordings, transcripts and notes are ordinary files in the folder you choose, by default `Documents/Potluck/`. They are protected by your user account and your disk encryption, and are not encrypted separately by the app.
- API keys are stored in the system keychain (macOS Keychain, Windows Credential Manager) and are not kept in the settings file.
- The app makes network requests only to the speech and notes services you configure, to Potluck Cloud if you have signed in to it, to download the speech model you ask for and a small voice model for telling speakers apart, and to fetch a link you import.
- An installed assistant used for notes (Claude Code, Codex) is run with its file and command abilities turned off, and the app never reads that tool's stored sign-in.
- AI assistant access (`potluck mcp`) is off by default, opens no network port, and cannot delete recordings.
- No account is needed, and there are no analytics and no usage reporting.
- Potluck Cloud is an optional paid service for transcription and notes, and the only part of the app that asks you to sign in. Sign-in is by a one-time code sent to your email address, and the sign-in token is stored in the system keychain. Until you ask to sign in, the app makes no request to it. What it receives and keeps is set out in its [privacy policy](https://potluck.mguptahub.com/cloud/privacy.html).

## Unsigned builds

The installers are not signed with an Apple or Microsoft developer certificate, so your system warns you when you first open them. Download installers only from this repository's Releases page.
