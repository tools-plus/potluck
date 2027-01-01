# Settings

Every setting, in the order it appears in the app, with its default and when you would change it.

Open Settings from the icon at the top of the sidebar, or **Settings** in the menu bar or tray menu. There are five tabs and **one Save button for all of them**; **Unsaved changes** appears beside it when anything on any tab has changed. Nothing takes effect until you save.

![The Settings window](https://potluck.mguptahub.com/screenshots/settings.png)

| Tab | What it covers |
| --- | --- |
| [Recording](https://potluck.mguptahub.com/docs/#recording) | What is recorded, the shortcut, where recordings are saved, and the update check. |
| [Transcript](https://potluck.mguptahub.com/docs/#transcript) | The speech service and model, the spoken language, the live transcript, and whether to transcribe when you stop. |
| [Speakers](https://potluck.mguptahub.com/docs/#speakers) | Your name, telling voices apart, removing echo, and the voices the app remembers. |
| [Notes](https://potluck.mguptahub.com/docs/#notes) | Whether notes are written, the service and model that write them, and your instructions. |
| [Assistants](https://potluck.mguptahub.com/docs/#assistants) | Whether AI assistants on this computer can reach your recordings, and the commands that connect them. |

## Recording

### Record my microphone

Default: **On** · Settings → Recording

Records your own voice from the system's default input device. Turn it off to record only what the computer plays, for example a webinar you are only listening to. Your words will then be missing from the transcript.

### Record the computer's sound (other participants)

Default: **On** · Settings → Recording

Records everything the computer plays, which during a call is the other people. Turn it off to record only yourself, for example to dictate a voice memo. On macOS this is the part that needs the **System Audio Recording** permission.

At least one of the two must be on to record anything.

### Shortcut to start or stop recording

Default: **Ctrl+Alt+R** · Settings → Recording

Works from any app, even when the window is closed. Click the field and press the keys you want; it needs Ctrl, Alt or Cmd, or a function key. **Clear** removes the shortcut.

Stopping with the shortcut does not ask whether to discard: the recording is processed straight away. If the keys do nothing, another app is probably using them.

### Save recordings in

Default: **Documents/Potluck** · Settings → Recording

The folder that holds one sub-folder per recording. Change it to keep recordings on another disk or in a synced folder. Recordings already made are not moved: move their folders yourself if you want them in the list at the new place.

### Look for a new version when Potluck opens

Default: **On** · Settings → Recording

Asks GitHub for the latest release each time the app opens. Nothing is installed without asking you. With it off, you can still check from **Check for updates** at the bottom of Settings. See [Updates](https://potluck.mguptahub.com/docs/install.md#updates).

## Transcript

### Service

Default: **On this computer (offline)** · Settings → Transcript

What turns speech into text.

- **On this computer**: Whisper or Parakeet, with a model you download once. Nothing is sent anywhere.
- **OpenAI, Google Gemini, OpenRouter, Groq**: the audio is sent to that service, using your API key.
- **OpenAI-compatible server**: any server with an OpenAI-style transcription endpoint.

The fields below change with the service. See [which to choose](https://potluck.mguptahub.com/docs/transcription.md#choose).

### Model (on this computer)

Default: **Large v3 Turbo, compressed** · Settings → Transcript

The model to use: a Whisper model, from Tiny (75 MB) to Large v3 (3.1 GB), or [Parakeet v3](https://potluck.mguptahub.com/docs/transcription.md#parakeet), which is much faster on a computer without a graphics card and knows 25 European languages, or [TinyASR](https://potluck.mguptahub.com/docs/transcription.md#tinyasr), which downloads a very small model for each language in Spoken language. One model is marked as suggested for this computer. **Download model** fetches the selected one; a model has to be downloaded before it can be used. Once a model is downloaded, **Delete model** appears in its place: press it twice to remove that model and free its space. Smaller models are faster and less accurate. See the [model table](https://potluck.mguptahub.com/docs/transcription.md#local).

### Server address

Default: **Empty** · Settings → Transcript

Shown only for **OpenAI-compatible server**. The server's base address, usually ending in `/v1`, for example `https://example.com/v1`.

### API key (speech)

Default: **Empty** · Settings → Transcript

Shown for cloud services. Your key for the chosen service. It is saved in the system keychain, never in the settings file. See [API keys](https://potluck.mguptahub.com/docs/files.md#keys).

### Model (cloud)

Default: **Depends on the service** · Settings → Transcript

The service's name for the model. Press **Load list** to fetch the models your key can use and pick one, or type a name.

### Spoken language

Default: **Detect the language** · Settings → Transcript

Press **Choose languages** and tick the languages spoken in your calls; each one ticked shows as a pill, and the × on a pill removes it. The list holds only the languages the chosen model knows. With none ticked the language is detected, except with TinyASR, which always needs at least one and starts with English. One language treats everything as that language. Several choose only from those. Speech is never translated. See [Languages](https://potluck.mguptahub.com/docs/transcription.md#languages).

### Transcribe

Default: **While recording, after each pause** · Settings → Transcript

When the transcript is made.

- **While recording, after each pause**: text appears within a few seconds of each sentence. Heaviest on the computer.
- **While recording, about every 30 seconds**: text appears in steps. Lighter on the computer, and fewer requests to a cloud service.
- **When I stop**: nothing is transcribed during the call, and no audio goes to a cloud service until you stop.
- **Only when I ask**: only the audio is saved and the recording shows as **Recorded**. Open it and press **Transcribe again** when you want it. Useful for back-to-back calls on a slow computer.

With the first three, the notes follow as soon as the transcript is ready, if [notes](https://potluck.mguptahub.com/docs/#write_notes) are on.

## Speakers

### My name in transcripts

Default: **Me** · Settings → Speakers

The label on everything from your microphone. The notes use it too, so action items can be assigned to you by name.

### Tell the other participants apart by voice

Default: **On** · Settings → Speakers

Splits the other side into Speaker 1, Speaker 2 and so on, on your computer. With it off, everyone else is **Others**. Turn it off for one-to-one calls or to make processing a little faster. The first use downloads a voice model of about 30 MB.

### Remove the other side's words from my track

Default: **On** · Settings → Speakers

When your microphone picks up your speakers, the other side's words would appear a second time under your name. This drops those repeats. Turn it off only if you always use headphones and find your own words going missing.

### Remembered voices

Default: **None** · Settings → Speakers

A list of the people you have named in a transcript. Their voices are recognised in later recordings. Remove one to stop recognising that person. The voice data stays on this computer.

## Notes

### Write notes from the transcript

Default: **On** · Settings → Notes

Turn off to keep the transcript only. No AI service is called. You can still press **Rewrite notes** on a single recording.

### Service (notes)

Default: **Ollama (on this computer)** · Settings → Notes

What writes the notes: OpenAI, Anthropic Claude, Google Gemini, OpenRouter, Ollama, an OpenAI-compatible server, or an installed Claude Code or Codex. For an installed tool, Settings shows where it was found. See [Services](https://potluck.mguptahub.com/docs/notes.md#services).

### Server address (notes)

Default: **Empty** · Settings → Notes

Shown only for **OpenAI-compatible server**. For example `http://localhost:1234/v1` for LM Studio.

### API key (notes)

Default: **Empty** · Settings → Notes

Shown for services that need one. Saved in the system keychain. Not needed for Ollama or an installed tool.

### Model (notes)

Default: **Empty** · Settings → Notes

Press **Load list** and pick a model. For Ollama, the list shows the models you have pulled. For an installed tool, leave `default` to use the tool's own choice.

### Instructions for the notes

Default: **Title, date, attendees, summary, key points, decisions, risks and constraints, action items, open questions** · Settings → Notes

The text sent with every transcript. Edit it to change the sections, the tone or the language. Keep a first `# heading`: it becomes the recording's title. See [Your own format](https://potluck.mguptahub.com/docs/notes.md#format).

## Assistants

### Let AI assistants on this computer read and add to recordings

Default: **Off** · Settings → Assistants

Allows Claude Code, Codex and other MCP tools to list, search and read your notes and transcripts, edit notes, rename recordings and add a recording from text. They cannot delete anything. What an assistant reads is sent to the company that runs it. Turning this off stops access at once.

### Connect an assistant

Settings → Assistants

Two ready-made commands, one for Claude Code and one for Codex, each with a **Copy** button. Run one once in a terminal to register Potluck with that assistant. See [AI assistant access](https://potluck.mguptahub.com/docs/assistants.md).

## Around the Settings window

**Run setup again**, at the right of the Settings heading, opens the [first-run setup](https://potluck.mguptahub.com/docs/first-recording.md#setup).

Three icons sit beside Save and Close at the bottom:

- **Check for updates** (the arrow into a tray): looks for a new version now.
- **Potluck on GitHub**: opens the project page.
- **Website** (the globe): opens this website and guide.

The licences of the open-source software Potluck is built with are [listed on this website](https://potluck.mguptahub.com/open-source-licences.txt) and in the project on GitHub.

## Starting again

Settings live in one file (see [where](https://potluck.mguptahub.com/docs/files.md#settings)). Quit Potluck and delete it to return every setting to its default. Recordings, downloaded models and saved keys are not affected.
