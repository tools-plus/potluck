# Files and keys

Everything Potluck keeps is an ordinary file on your computer, except API keys, which are in the system keychain.

## Recordings

Each recording is a folder in `Documents/Potluck/`, named by its start date and time. You can change the location under [Save recordings in](https://potluck.mguptahub.com/docs/settings.md#output_dir).

| File | Contents |
| --- | --- |
| `mic.wav` | Your microphone |
| `system.wav` | The computer's sound: everyone else. An imported recording has only this file. |
| `transcript.md` | The transcript as readable text |
| `transcript.json` | The transcript with exact timings |
| `notes.md` | The notes |
| `notes.previous.md` | The notes as they were before an AI assistant last replaced them |
| `meta.json`, `voices.json` | Title, status and speaker details used by the app |

The files are ordinary files, so you can back them up, move them or open them in other apps. Deleting a recording in the app deletes its folder.

> **Audio takes the most space.** The audio is uncompressed, so long calls add up. If you only need the text, you can delete the two `.wav` files from a finished recording's folder; you then cannot transcribe it again.

## Settings and models

|  | macOS | Windows |
| --- | --- | --- |
| Settings, remembered voices and downloaded models | `~/Library/Application Support/io.github.tools-plus.potluck/` | `%APPDATA%\io.github.tools-plus.potluck\` |

Downloaded Whisper models are in the `models` folder there. To free the space, delete a model from [Settings → Transcript](https://potluck.mguptahub.com/docs/settings.md#stt_local_model), or delete its file here.

## API keys

API keys are stored in the system keychain: **Keychain** on macOS, **Credential Manager** on Windows, under the name **Potluck**. They are never written to the settings file, and an [AI assistant](https://potluck.mguptahub.com/docs/assistants.md) given access to recordings cannot read them.

To remove a key, clear its field in Settings and save, or delete the **Potluck** entries in Keychain Access or Credential Manager.

## Backing up and moving to another computer

Copy the recordings folder. On the new computer, put it in `Documents/Potluck/`, or point **Save recordings in** at it. Settings and remembered voices can be copied from the settings folder above; API keys have to be entered again.
