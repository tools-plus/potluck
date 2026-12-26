# Recording

How to start and stop, what the app shows while it records, and what each recording goes through afterwards.

## Starting and stopping

| From | Start | Stop |
| --- | --- | --- |
| The window | The record button | The same button. Asks whether to process or discard. |
| Menu bar or tray menu | **Start Recording** | **Stop Recording** |
| The shortcut | `Ctrl+Alt+R`, from any app | The same keys. **Does not ask**: the recording is processed straight away. |

Closing the window does not stop a recording or quit the app. Use **Quit** in the menu for that.

### Stop or discard

When you stop from the window, the app asks what to do. **Stop** keeps the recording and processes it. **Discard** deletes the audio and anything transcribed so far; it cannot be undone.

### Pause and resume

To go off the record for a while without ending the recording, press **Pause** under the timer, or choose **Pause Recording** in the menu bar or tray menu. **Resume** carries on in the same recording.

- **Nothing is captured while paused.** The microphone and the computer's sound both stop. What is said during a pause is not in the audio files, the transcript or the notes, and it cannot be recovered.
- **It stays one recording,** with one transcript and one set of notes.
- **Times stay true.** The timer counts recorded time only and stands still during a pause. Lines in the transcript after a pause show the clock time they were really said.
- **The audio has no long gap.** A one-second silence marks where each pause was.

While paused, the window says **Paused. Nothing is being recorded.** and the record button turns amber. You can stop or discard a recording while it is paused. The shortcut does not pause: it starts and stops only.

### Mute yourself

Press **Mute** under the timer to keep your own voice out of the recording, for example while you speak to someone in the room. The call's sound is still recorded. Press **Unmute** to record your microphone again.

- **Only the recording is muted.** Potluck cannot mute you in the call itself: use the mute button of Meet, Teams or Zoom for that.
- **The timing is kept.** The muted stretch is silence on your track, so the transcript's times still line up.
- **A new recording starts unmuted**, and mute stays on through a pause.

If the others' voices reach your microphone through loudspeakers, muting also stops that copy of their words; they are still recorded from the computer's sound.

### Continue a recording later

To add more to a recording after it was stopped, open it and press **Continue recording** beside its date. This works minutes or days later.

- **The transcript so far is kept as it is.** The new part is transcribed by itself and its lines are added at the end, each with the clock time it was said.
- **Each part has its own audio files.** The first part is `mic.wav` and `system.wav`; the next is `mic-2.wav` and `system-2.wav`, and so on. The earlier files are never written to again.
- **Voices carry over.** Someone named or numbered in an earlier part keeps that name when the app recognises their voice; a new voice gets the next free number.
- **The notes are written again** from the whole transcript when you stop, if notes are on. Changes you made to the notes by hand are replaced, so copy anything you want to keep first.
- **Discard**, while you are adding a part, removes only that part. The recording goes back to how it was, notes included.

The timer shows the length of the part being recorded. **Transcribe again** on a continued recording redoes every part, unless the newest part has no transcript yet; then only that part is transcribed. A recording added as text, which has no audio, cannot be continued.

## What is recorded

Two tracks, each of which can be switched off in [Settings → Recording](https://potluck.mguptahub.com/docs/settings.md#capture_mic):

- **Your microphone**, saved as `mic.wav`. It uses the system's default input device.
- **The computer's sound**, saved as `system.wav`: everything the computer plays, which during a call is the other participants.

The computer's sound includes anything else playing at the time, such as music or a video. Notification sounds are captured too.

## While recording

- **Meters.** **You** and **Others** move when each track hears sound.
- **Timer.** Shows how much has been recorded, leaving out any [pauses](https://potluck.mguptahub.com/docs/#pause). There is no time limit.
- **Live transcript.** Text appears as people speak, if [Transcribe](https://potluck.mguptahub.com/docs/settings.md#transcribe_when) is set to one of the *While recording* choices.

### Recording indicator

While a recording is running, the menu bar or tray icon shows a red dot. On macOS the Dock icon also carries a REC badge, and on Windows the taskbar button shows a red dot.

While a recording is [paused](https://potluck.mguptahub.com/docs/#pause), the dot is amber and the Dock badge reads PAUSED.

## What happens after you stop

| Status | Meaning |
| --- | --- |
| Recording | Audio is being captured. |
| Recorded | The audio is saved and nothing else has been done. You see this when [Transcribe](https://potluck.mguptahub.com/docs/settings.md#transcribe_when) is set to **Only when I ask**, or when the app closed before it finished. Open the recording and press **Transcribe again**. |
| Transcribing | The full recording is being turned into text and speakers are being told apart. |
| Writing notes | The transcript has been sent to your notes service. |
| Needs attention | A step failed. Open the recording to read why. The audio and any finished transcript are kept. |
| No label | Finished. |

If the app or the computer stops in the middle of a recording, the audio up to the last few seconds is still usable. The next time Potluck opens, the recording appears as **Recorded** with a note that the app closed early.

## Shortcut

One shortcut starts and stops a recording from any app, even when the window is closed. The default is `Ctrl+Alt+R`. To change it, open Settings → Recording, click the shortcut field and press the keys you want. A shortcut needs Ctrl, Alt or Cmd, or a function key. **Clear** removes it.

## Menu bar and tray menu

Click the icon for **Start Recording** (or **Stop Recording**), **Open Potluck**, **Settings** and **Quit**.

## The window

The list on the left holds your recordings, newest first, each with its status. Select one to read it; the toolbar above it has **Copy**, **Export**, the folder button, **Rewrite notes**, **Transcribe again** and delete.

### Collapsing the sidebar

The panel icon beside the app name collapses the sidebar to a narrow strip, for when you want the notes to have the room. The strip keeps the record button, the timer while recording, and a Settings icon at the bottom. Pressing stop opens the sidebar again to ask what to do with the recording. The app remembers how you left it.

## Deleting a recording

Deleting a recording in the app deletes its folder: audio, transcript and notes. It is not moved to the Trash or Recycle Bin.
