# Contributing

Thanks for your interest in Potluck. Bug reports, fixes and improvements are welcome. Everyone taking part is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting a bug

Open an issue and include:

- your operating system and version (for example macOS 15.2 on Apple Silicon, or Windows 11);
- the app version, shown in the installer name or the release you downloaded;
- the transcription and notes services you had selected;
- what you did, what you expected and what happened;
- the error text, if the app showed one.

Please do not attach recordings or transcripts of real conversations. Describe the problem, or reproduce it with audio you are free to share.

For security problems, do not open an issue. See [SECURITY.md](SECURITY.md).

## Suggesting a feature

Open an issue describing what you want to do and why. For anything large, please discuss it in an issue before writing code, so nobody's work is wasted.

## Setting up

You need Rust (stable), Node 20 or later, CMake and a C/C++ compiler. On Windows, also install the Visual Studio Build Tools (C++ workload) and LLVM.

```bash
git clone https://github.com/tools-plus/potluck
cd potluck
npm install
npm run dev
```

`npm run dev` runs the app from source and reloads the window when files in `ui/` change. `npm run build` produces installers in `src-tauri/target/release/bundle`.

## Where things are

| Path | Contents |
|---|---|
| `src-tauri/src/audio.rs`, `systap.rs` | microphone and system audio capture |
| `src-tauri/src/stt.rs`, `live.rs` | transcription, local and cloud, and the live transcript |
| `src-tauri/src/speakers.rs` | telling speakers apart and remembering voices |
| `src-tauri/src/llm.rs`, `pipeline.rs` | notes, and the steps that run after a recording stops |
| `scripts/notices.mjs` | writes `ui/notices.txt`, the licence notices of everything compiled into the app; runs by itself before every build |
| `ui/vendor/` | third-party code shipped with the app (Mermaid, for diagrams in notes; the notes editor), with its licence |
| `editor/` | source of the notes editor (Tiptap). After changing it, run `npm install && npm run build` there to rewrite `ui/vendor/editor.min.js` |
| `src-tauri/src/cli.rs` | notes through an installed assistant (Claude Code, Codex) |
| `src-tauri/src/mcp.rs` | `potluck mcp`: lets an AI assistant read and add to recordings |
| `src-tauri/src/import.rs`, `export.rs` | importing audio, Word and PDF export |
| `src-tauri/src/config.rs`, `secrets.rs`, `store.rs` | settings, keychain access, recording files |
| `src-tauri/src/lib.rs` | app setup, tray menu, shortcut, commands called by the window |
| `ui/` | the window: plain HTML, CSS and JavaScript, no build step |

## Before you open a pull request

- Run the tests and make sure they pass:

  ```bash
  cd src-tauri && cargo test
  ```

- Match the style of the code around your change, and fix new `cargo clippy` warnings in the code you touched.
- Try the change in the running app. If it touches recording, check both macOS and Windows if you can, and say in the pull request which ones you tested.
- Keep the change focused. One fix or feature per pull request is easier to review.
- Update `README.md` and the documentation when behaviour that users see changes. The pages in `docs/docs/` are written by `scripts/docs.py`: edit the text there and run `python3 scripts/docs.py docs/docs`.

## Guidelines

- **Privacy comes first.** Do not add analytics, crash reporting or any network call the user did not ask for. API keys must stay in the system keychain and must never be logged or written to a file.
- **Write for people who are not developers.** Text in the app should be plain and short, and error messages should say what to do next.
- **Keep it small.** Prefer the standard library and the dependencies already in use over new ones.
- **Commit messages** are a short sentence in plain English saying what changed, such as "Add a Settings item to the tray menu".

## Releases

A release is built when a tag such as `v0.7.0` is pushed. The build signs the update files with the project's update key, held as the `TAURI_SIGNING_PRIVATE_KEY` secret, and publishes `latest.json`, which installed copies read to learn that a new version exists. If `docs/release-notes/<tag>.md` exists, it becomes the release text and what the app shows when it offers the update.

Ordinary builds (`npm run build`) need no key: they skip the update files.

## Licence

Potluck is released under the [GNU General Public License v3.0](LICENSE) or later. 

## Before your first pull request

- **Who can open one.** For now, only collaborators on the repository can open pull requests. If you would like to contribute, open an issue first.
- **Checks.** Every pull request runs the unit tests on macOS and Windows and checks that the window's script parses. A first-time contributor's run starts once a maintainer approves it.
- **Sign the contributor agreement.** Every outside author signs the [Contributor Licence Agreement](CLA.md) once. The project's maintainers and automated accounts such as Dependabot are exempt. A bot asks on your first pull request with a link: sign in with GitHub there, read the agreement and press **I agree**. A new version of the agreement asks again. The pull request cannot be merged until every commit author who has to sign has done so.
- **Sign your commits.** Commits must show as **Verified** on GitHub. [Set up commit signing](https://docs.github.com/authentication/managing-commit-signature-verification) with an SSH or GPG key registered on your account.
