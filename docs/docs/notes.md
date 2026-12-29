# Notes

Notes are written from the transcript by the service you choose on the Notes tab of Settings. Potluck has no AI service of its own.

## Services

| Service | What you need |
| --- | --- |
| OpenAI, Anthropic Claude, Google Gemini, OpenRouter | Your own API key. The service bills you directly. |
| Ollama | [Ollama](https://ollama.com) running on your computer with a model pulled. No key, nothing leaves the computer. |
| OpenAI-compatible server | The server's address, and a key if it needs one. Works with LM Studio, vLLM and similar. |
| Claude Code, Codex | The tool installed on this computer and signed in. No key. |

After choosing a service and entering the key, press **Load list** and pick a model, so the name is one the service accepts.

## Using an assistant you already have

If Claude Code or Codex is installed, choose it on the Notes tab. Potluck runs the tool itself, hands it the transcript and your instructions, and reads back the notes. It uses the account the tool is signed in to, so that account's plan and usage limits apply. Settings shows where the tool was found, or says it was not found.

The tool is run with its file and command abilities turned off: it is given text and gives text back. Potluck never reads the tool's stored sign-in. Leave the model as `default` to use the tool's own choice, or name one. This is a little slower to start than a direct API key.

## Your own format

**Instructions for the notes** is the text sent with every transcript. The default asks for:

- a short descriptive title, which becomes the recording's name;
- the date, time and length of the meeting, on a line under the title;
- **Attendees**: the people in the transcript;
- **Summary**: three to six sentences;
- **Key points**, grouped by topic;
- **Decisions**, each with the reason given for it;
- **Risks and constraints**: limits, costs, dependencies and anything that cannot be undone;
- **Action items**, as a checklist grouped under each owner, with a due date if one was mentioned;
- **Open questions**;

written in the language of the transcript. The model is also told the day and time the recording started and how long it ran, so your instructions can ask for a date line. Edit the instructions to change the sections, the tone or the language: "write the notes in English whatever the call's language", "add a section listing every number mentioned", "end with a diagram of the process we discussed".

> **Keep the first heading as the title.** The app takes the recording's name from the first `# heading` in the notes.

## What notes can contain

Notes are Markdown. The app shows headings, lists, task lists, tables, quotes, code blocks and diagrams. A diagram is a code block marked `mermaid`, written in [Mermaid](https://mermaid.js.org): flowcharts, timelines, pie charts and more. Ask for one in your notes instructions, or have an assistant add one through [AI assistant access](https://potluck.mguptahub.com/docs/assistants.md).

![Notes with a table and a diagram](https://potluck.mguptahub.com/screenshots/rich-notes.png)

The diagram library is built into the app and fetches nothing. Links in notes are shown but are not clickable. Diagrams are included in PDF export; in a Word export a diagram appears as its text.

## A note without a recording

Press the **New note** button, the page-and-pencil beside **Start recording**, to write a note with nothing recorded: a plan for the day, a to-do list, or notes you take by hand.

- The note opens with its title selected. Type a title, then click in the page and write. It saves as you type.
- It is listed on the **Notes** tab of the sidebar, apart from your recordings, and kept in the same folder on your computer.
- Everything in [Edit notes and tick items](https://potluck.mguptahub.com/docs/#edit) works: headings, checklists, tables.
- It can be copied, [exported](https://potluck.mguptahub.com/docs/import-export.md) to Word or PDF, and read by an [AI assistant](https://potluck.mguptahub.com/docs/assistants.md) you have connected.
- It has no audio and no transcript, so there is no Transcript tab, no player, no **Rewrite notes** and no **Continue recording**. Nothing is sent to an AI service.

![A note written by hand, with a checklist and a table](https://potluck.mguptahub.com/screenshots/own-note.png)

## Edit notes and tick items

The notes are yours to change. Click anywhere in them and type, as you would in a document. Everything saves as you go; there is no Save button, and **Saved** appears beside the date when your changes are stored.

- **Tick an item.** Click the box beside any checklist item, such as an action item, to mark it done. Click again to untick it.
- **Add your own items.** Press `Return` at the end of a checklist item for the next one, or use the checklist button in the bar above the notes. A recording's notes can double as a running work list.
- **Format.** The bar above the notes has headings, bold, italic, checklists, lists and quotes. The usual shortcuts work too, such as `Cmd+B` on a Mac or `Ctrl+B` on Windows, and `Cmd+Z` or `Ctrl+Z` to undo.
- **Write notes from nothing.** A recording without notes can be written in too.

Tables can be edited cell by cell. A diagram is shown as its drawing and cannot be changed by typing; select it and press `Delete` to remove it.

Notes cannot be edited while they are being written or while the recording is still running.

[Rewrite notes](https://potluck.mguptahub.com/docs/#rewrite), and stopping a recording you [continued](https://potluck.mguptahub.com/docs/recording.md#continue), write a fresh copy that replaces your edits and ticks. The version that was replaced is kept in the recording's folder as `notes.previous.md`; only the most recent one is kept.

The notes are stored as a [Markdown](https://potluck.mguptahub.com/docs/#contain) file. The first time you edit a recording's notes, the app may tidy the spacing in that file; how the notes look does not change.

## Rewrite notes

Open a recording and press **Rewrite notes** to write the notes again, for example after changing the instructions, the model, or a speaker's name. The transcript is not redone.

The notes appear on the Notes tab as they are written, and can be edited once they are complete. Codex hands over its answer in one piece, so with Codex the notes appear when they are finished. A transcript too long for one request is first condensed in parts, with a bar showing how many parts are done.

## Long recordings

A very long transcript is summarised in parts first, and the notes are then written from those summaries, so a multi-hour recording still fits in the model's limits. This means more requests to your service for long recordings.

## Transcript only, or audio only

- Turn off [Write notes from the transcript](https://potluck.mguptahub.com/docs/settings.md#write_notes) to stop after the transcript. No AI service is called. You can still press **Rewrite notes** on one recording when you do want notes for it.
- Set [Transcribe](https://potluck.mguptahub.com/docs/settings.md#transcribe_when) to **Only when I ask** to only save the audio. The recording shows as **Recorded**. Open it and press **Transcribe again** when you want the transcript.

## When notes fail

The transcript is kept when notes fail. Fix the setting (key, credit, model name, or Ollama not running) and press **Rewrite notes**. See [Troubleshooting](https://potluck.mguptahub.com/docs/troubleshooting.md#notes-error).
