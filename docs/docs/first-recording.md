# First recording

The first time Potluck opens, a short setup gets it ready: how to transcribe, and what writes the notes. Then recording is one button.

## The setup

![The first step of the setup, showing what it found about the computer](https://potluck.mguptahub.com/screenshots/setup.png)

The setup has three steps. Nothing is saved until you press **Finish**, and **Skip setup** closes it at any point.

1. **Your computer.** Potluck reads the processor, its number of threads, the memory and the graphics chip, and says whether transcribing on this computer or with a service is the better start. This is read on your computer and is not sent anywhere.
2. **Transcription.** Choose **On this computer** or **With a service**. The suggested one is marked.

   - **On this computer:** the audio never leaves it. Pick the speech model from the same list as in Settings, grouped into Whisper, Parakeet and TinyASR; the suggested one is already chosen. If it is not downloaded yet, it downloads once when you finish, and you can use the app meanwhile.
   - **Which languages are spoken in your calls:** leave it at **Detect the language**, or press **Choose languages** and tick yours by name. With TinyASR, tick every language you speak: it downloads one small model for each group of languages, and the size of the download is shown as you tick.
   - **With a service:** the same services as in Settings, including an OpenAI-compatible server at an address you enter. Paste your API key and press **Check key**. That asks the service for its models, which also shows the key works. Then pick a model, or type its name if the server lists none.
3. **Notes.**

   - **Your Claude Code or Codex subscription:** offered first when either is installed. It needs no API key and uses the account it is signed in to. If both are installed, choose which.
   - **An AI service:** the same services as in Settings, including Ollama on this computer and an OpenAI-compatible server. If Ollama is running, it is already chosen with its models listed.
   - **No notes for now:** keeps the transcript only.

The suggestion follows what the computer has. On a Mac with Apple Silicon, speech models run on the graphics chip, so transcribing there is suggested. On other computers they run on the processor: with at least 6 processor threads and 12 GB of memory, the Parakeet model is suggested, and below that a cloud service. You can always choose the other one.

To see the setup again, open Settings and press **Run setup again** beside the heading. Everything it sets can also be changed in [Settings](https://potluck.mguptahub.com/docs/settings.md). If you updated from an earlier version, the setup does not open by itself, because your settings are already made.

### Worth setting afterwards

- **Your name.** In Settings, on the **Speakers** tab, **My name in transcripts** is the label on your own words.
- **Another speech model or service.** See [which to choose](https://potluck.mguptahub.com/docs/transcription.md#choose).

## Record

1. **Start recording.** Use the button in the window, **Start Recording** in the menu bar or tray menu, or the shortcut `Ctrl+Alt+R`. On a Mac, allow the two permissions the first time.
2. **Have your call.** The **You** and **Others** meters move when each side is heard. The transcript fills in as people speak.
3. **Stop recording.** The app asks what to do: stop and process the recording, or discard it.

![A recording in progress with a live transcript](https://potluck.mguptahub.com/screenshots/recording.png)

> **Check the Others meter in the first minute.** If it does not move while people are talking, the computer's sound is not being captured: see [Troubleshooting](https://potluck.mguptahub.com/docs/troubleshooting.md#others-missing).

## After you stop

The full recording is transcribed, speakers are told apart, and then the notes are written. The recording's status in the list shows each stage. A new recording is titled **Recording - date and time**; when notes are written, the title becomes the subject of the conversation.

Open the recording to read the **Notes** and **Transcript** tabs, rename speakers, export, or rewrite the notes.

![A transcript with speaker names and clock times](https://potluck.mguptahub.com/screenshots/transcript.png)

## Next

- [Name the speakers](https://potluck.mguptahub.com/docs/speakers.md#naming), so the app recognises them next time.
- [Change the format of your notes](https://potluck.mguptahub.com/docs/notes.md#format).
- [Write a note of your own](https://potluck.mguptahub.com/docs/notes.md#new-note), with nothing recorded.
- [Go through every setting](https://potluck.mguptahub.com/docs/settings.md).
