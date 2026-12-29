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

The list on the left has two tabs: **Recordings**, and **Notes** for [notes written by hand](https://potluck.mguptahub.com/docs/notes.md#new-note). Each is newest first, and a recording shows its status. Select one to read it; the toolbar above it has **Copy**, **Export**, the folder button, **Rewrite notes**, **Transcribe again** and delete. The **×** at the top right closes it, leaving the list with nothing open.

### Tags

Tags keep a long list in order. A recording or note can have several, such as a client and a kind of meeting.

![The list of recordings with the tag menu open](https://potluck.mguptahub.com/screenshots/tags.png)

- **Add a tag.** Open a recording and press **+ Tag** under its title. Type a name and press Enter, or pick one of your existing tags offered beside the box. Several can be typed at once with commas between them.
- **Tag from the list.** Right-click a recording or note in the list to tick or untick your tags, or type a new one, without opening it. The menu stays open so you can set several.
- **Remove a tag.** Press the cross on it.
- **Filter the list.** The menu beside the two tabs shows **All tags**, each tag with how many items in that tab carry it, and **Untagged** for everything you have not filed. The choice is remembered, and applies to whichever tab is open.
- **Combine tags.** Tick more than one tag in that menu to see only what carries all of them, such as a client and a kind of meeting. The menu stays open while you tick; the number beside each tag is how many items the list would then show. **All tags** clears the choice.
- **Rename or remove a tag everywhere.** In the same menu, press the pencil beside a tag. Type a new name and press Enter, or clear the name to take the tag off every recording. The recordings themselves are not touched.

![The tag menu with two tags ticked, and the list showing what carries both](https://potluck.mguptahub.com/screenshots/filter.png)

While the list shows one tag or several, a recording you start, a file you import or a note you create is given those tags, so it appears in the list you are looking at. A recording that is running or being processed is always listed, whatever tag is chosen. Tags that differ only in capital letters are the same tag. Tags are kept in each recording's `meta.json`.

### Changing the date and time

![A note with its date and time open for editing](https://potluck.mguptahub.com/screenshots/date.png)

A note, or a recording you imported from a file, gets the date and time at which you added it. To give it the date it really took place, open it and click the date under its title, choose the date and time, and press Enter or click away. `Esc` leaves it as it was.

The list is ordered by this date, newest first, so the item moves to its place. In an imported recording the times beside the transcript's lines move with it, and a title that was still just the date is updated. A recording made in Potluck keeps the time it was recorded at; its date cannot be changed, and neither can that of an imported recording you have since continued. The folder on disk keeps its name.

### Search

![The search window with matches from notes and a transcript](https://potluck.mguptahub.com/screenshots/search.png)

Press `Cmd+K` (`Ctrl+K` on Windows), or the magnifier icon at the top of the sidebar, to open the search. It looks through everything at once: titles, tags, notes and transcripts, whatever tab and tag the list is showing. `Cmd+F` opens it too.

- **Every word you type has to be there**, in any order and anywhere in that recording or note. Capital letters do not matter.
- **Other endings of a word are found too.** `decide` also finds "decided" and "deciding", and `price` finds "prices" and "pricing".
- **Words in double quotes are found side by side**, exactly as typed: `"next quarter"`.

What was found is listed newest first, each with a few lines from its notes and transcript and the words marked. A line from a transcript shows its time. Move through the results with the up and down arrow keys and press `Enter`, or click one, to open the recording at that place. The words stay marked in the text until you click or type in it, press `Esc` or open something else; in a transcript, click the time beside a line to listen from there. Before you type anything, the search lists your latest recordings and notes, so it also works as a quick way to jump to one. `Esc` closes it.

Search looks for words, not for meaning: a discussion about cost that never used the word "price" is not found by `price`. It runs on your computer and sends nothing anywhere.

### Refreshing the list

The circular arrow at the top of the sidebar, or `Cmd+R` (`Ctrl+R` on Windows), reads the recordings folder again. Use it after something changed outside the app, such as an AI assistant adding or renaming a recording. What you have open stays open.

### Collapsing the sidebar

The panel icon beside the app name collapses the sidebar to a narrow strip, for when you want the notes to have the room. The strip keeps the record button, the timer while recording, and a Settings icon at the bottom. Pressing stop opens the sidebar again to ask what to do with the recording. The app remembers how you left it.

## Deleting a recording

Deleting a recording in the app deletes its folder: audio, transcript and notes. It is not moved to the Trash or Recycle Bin.
