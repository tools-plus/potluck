# Transcription

Speech is turned into text either on your computer with Whisper, or by a cloud service you choose. Everything here is set on the Transcript tab of Settings.

## Which to choose

| Your computer | Suggested setup |
| --- | --- |
| Apple Silicon Mac | **On this computer** with **Large v3 Turbo, compressed**. Whisper uses the graphics chip. |
| Windows PC, recent processor, 16 GB or more | **On this computer** with **Small**, or the compressed Turbo model if it keeps up. |
| Older or low-memory computer | A cloud service such as Groq or OpenAI, or **Tiny** or **Base** locally with the live transcript set to every 30 seconds. |

On Windows, Whisper runs on the processor, not the graphics card, so the same model is much slower than on a Mac.

## Local models

Local transcription uses [Whisper](https://github.com/ggml-org/whisper.cpp) and needs no internet connection after the model is downloaded. Pick a model and press **Download model**; models come from Hugging Face and are kept on your computer (see [where](https://potluck.mguptahub.com/docs/files.md#settings)).

Downloaded models are marked in the list. To remove one you no longer use, select it and press **Delete model** twice. It can be downloaded again at any time. A model cannot be deleted while a recording is running or being transcribed.

| Model | Size | Use it when |
| --- | --- | --- |
| Tiny | 75 MB | You need the fastest result and can accept rough text |
| Base | 142 MB | Fast, basic accuracy |
| Small | 466 MB | A Windows PC without a graphics card |
| Medium | 1.5 GB | Better accuracy, slower |
| Large v3 Turbo, compressed | 547 MB | Recommended for most people |
| Large v3 Turbo | 1.6 GB | A little more accurate than the compressed one |
| Large v3 | 3.1 GB | The most accurate and the slowest |

A larger model needs more memory as well as more time: roughly its file size again while it runs.

## Cloud services

Choose a service, paste your API key and pick a model. **Load list** fetches the models your key can use. The service bills you directly.

| Service | Notes |
| --- | --- |
| OpenAI | Its speech-to-text models, such as `whisper-1`. |
| Google Gemini | A Gemini model that accepts audio. |
| OpenRouter | A chat model that accepts audio. Not every model on OpenRouter does. |
| Groq | Hosted Whisper models; fast. |
| OpenAI-compatible server | Any server with an OpenAI-style transcription endpoint. Enter its address, and a key if it needs one. |

> **With a cloud service, the audio is sent to that service.** Long recordings are sent in pieces. With the live transcript on, audio is also sent during the call.

## Live transcript

[Transcribe](https://potluck.mguptahub.com/docs/settings.md#transcribe_when) on the Transcript tab decides when the transcript is made. Two of its choices show text during the call:

- **While recording, after each pause**: text within a few seconds of each sentence.
- **While recording, about every 30 seconds**: lighter on the computer, and fewer requests if you use a cloud service.

When you stop, the live text is finished off and becomes the transcript. The recording is transcribed again in full only if the live transcript did not keep up. If your computer struggles during calls, choose **When I stop**: nothing is lost, because the transcript is then made from the saved audio.

## Languages

Set **Spoken language**:

| Setting | What happens |
| --- | --- |
| `auto` | The language is detected. Good when you only ever speak one language. |
| `en` | Everything is treated as that language. Most reliable for a single language. |
| `hi, en` | The language is chosen from your list only. Put the one that gets mistaken most often first. |

Codes are the two-letter ones: `en`, `hi`, `es`, `fr`, `de`, `ja` and so on. Speech is written in the language it was spoken in. It is not translated. If Hindi or another language comes out in English, list your languages as in the last row.

## Listen to a recording

When a line of the transcript looks wrong, listen to what was said. A bar at the bottom of an open recording plays its audio.

- **From a line.** On the Transcript tab, click the time at the start of any line to play from there. The line being spoken is highlighted as the audio moves on.
- **From the bar.** Press play, drag the slider to move through the recording, or press **−10 s** to hear the last ten seconds again.
- **Speed.** The button at the right of the bar steps through 1×, 1.25×, 1.5×, 2× and 0.75×.

You hear your microphone and the computer's sound together, with every [part](https://potluck.mguptahub.com/docs/recording.md#continue) of a continued recording in order. The time in the bar counts recorded audio, so it does not include time spent [paused](https://potluck.mguptahub.com/docs/recording.md#pause).

Playback is switched off while a recording is running, because what is played aloud would be recorded too. A recording with no audio of its own, such as one an assistant added from text, has no bar.

## Transcribe again

Open a recording and press **Transcribe again** to redo the transcript with the current settings, for example after changing the model or the language. The audio is kept, so you can do this as often as you like. The notes are written again afterwards if notes are on.

### A language for one recording

When a transcript comes out in the wrong language, for example Hindi speech written as an English translation or in Urdu script, open the small arrow beside **Transcribe again** and pick the language that was spoken. The recording is transcribed again in that language straight away.

- **The list** holds common languages. For any other, or for more than one, type the codes in the box at the bottom, such as `ta` or `hi, en`, and press Return.
- **The choice stays with that recording.** It is shown beside the recording's length, and it is used for later transcriptions and for any part you add with [Continue recording](https://potluck.mguptahub.com/docs/recording.md#continue).
- **Settings are not changed.** Choose **As in Settings** to go back to the [language setting](https://potluck.mguptahub.com/docs/#languages).

For speech that mixes two languages within a sentence, such as Hindi with English words, choose the main one. The other language's words are still written.

## Times in the transcript

Each line carries the clock time it was said, not the minutes since the start, so you can match it to your calendar or chat history. An [imported recording](https://potluck.mguptahub.com/docs/import-export.md#import) has no start time of its own and counts from when it was added.
