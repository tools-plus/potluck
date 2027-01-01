# Troubleshooting

The common problems and what to try. If yours is not here, [open an issue](https://github.com/tools-plus/potluck/issues/new/choose).

## Audio

### The other side is missing from the transcript

- Check that **Record the computer's sound** is on in Settings.
- On macOS, open **System Settings**, **Privacy & Security**, **Screen & System Audio Recording**, and allow Potluck under **System Audio Recording Only**. Quit and reopen the app afterwards.
- Watch the **Others** meter during a call. If it does not move, the computer's sound is not being captured.

### My own voice is missing

- Check that **Record my microphone** is on, and that the app is allowed to use the microphone in your system's privacy settings.
- Check that the right microphone is the system's default input device.

### My words appear twice, once under each speaker

Your microphone is picking up your speakers. Keep **Remove the other side's words from my track** on, or use headphones.

## Transcript

### The transcript is in the wrong language, or was translated

For one recording, open it, click the small arrow beside **Transcribe again** and pick the language that was spoken. The recording is transcribed again in it, and Settings are not changed. See [A language for one recording](https://potluck.mguptahub.com/docs/transcription.md#one-language).

If it keeps happening, set **Spoken language** in Settings to the one language you speak most. Several languages, or **Detect the language**, leave a guess to be made, and the guess can be wrong: some Hindi speech is heard as English and written as an English translation.

Hindi and Urdu sound the same when spoken, so the script can be the wrong one. A recording stays in the script most of it is written in; to force one, pick **Hindi** or **Urdu** for that recording.

### The model download fails or is slow

Models come from Hugging Face. Check your connection and press **Download model** again. A smaller model downloads faster.

### Transcription is slow, or the computer struggles during a call

- Choose a smaller model. On Windows without a graphics card, **Small** or **Base** is a sensible choice.
- Set the live transcript to **About every 30 seconds**, or turn it off.
- Set **Transcribe** to **Only when I ask** and process recordings later, when the computer is free.
- Use a cloud speech service, which moves the work off your computer.

### The app closes during or just after a recording

The audio is kept: reopen Potluck and the recording appears as **Recorded**. Try a smaller model or a cloud speech service, and please [report it](https://github.com/tools-plus/potluck/issues/new/choose) with your processor model and Potluck version.

The recording then shows the warning "The app closed before this recording finished processing". Press **Transcribe again** to finish it; the warning clears when the recording is processed. Any warning on a recording can also be closed with the **✕** at its right.

### Lines are under the wrong speaker

Voice matching is least reliable for short remarks and when people talk over each other. Rename the speaker where it matters; for a one-to-one call, turn off **Tell the other participants apart by voice**.

## Notes

### Notes fail with an error

- Check the API key and that the account has credit.
- Press **Load list** and pick a model from the list, so the model name is one the service accepts.
- For Ollama, make sure it is running and the model has been pulled.
- For Claude Code or Codex, check that the tool is signed in by running it once in a terminal.

The transcript is kept when notes fail. Fix the setting and press **Rewrite notes**.

### A diagram shows an error instead of a picture

The Mermaid text in the notes is not valid. Press **Rewrite notes**, or edit the diagram in `notes.md` in the recording's folder.

## The app

### The shortcut does nothing

Another app may already use those keys. Choose a different shortcut in Settings.

### macOS says the app is damaged

See the command under [Install](https://potluck.mguptahub.com/docs/install.md#macos).

### macOS asks for permissions again after an update

This is expected: see [Updates](https://potluck.mguptahub.com/docs/install.md#updates). Allow them again.

### Checking for updates shows an error

The check needs to reach GitHub. Try again on another connection, or download the newest installer from the [Install](https://potluck.mguptahub.com/docs/install.md) page and install it over the top; your recordings and settings are kept.

### An assistant cannot see my recordings

Check that the setting on the Assistants tab is on and saved, and that you ran the connect command for that assistant. Restart the assistant after connecting it.
