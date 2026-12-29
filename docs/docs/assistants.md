# AI assistant access (MCP)

Claude Code and Codex can work with your recordings directly: "what did we decide about pricing last week?", "add these action items to yesterday's call". It is off until you turn it on.

## Connect an assistant

1. Open Settings and go to the **Assistants** tab.
2. Copy the command for your assistant and run it once in a terminal. It tells the assistant how to start Potluck's helper.
3. Turn on **Let AI assistants on this computer read and add to recordings** and press **Save**.

![The Assistants tab of Settings](https://potluck.mguptahub.com/screenshots/assistants.png)

This uses the [Model Context Protocol](https://modelcontextprotocol.io) (MCP). Any other MCP-capable tool can be connected the same way: point it at the same command the Assistants tab shows.

## What an assistant can do

| An assistant can | An assistant cannot |
| --- | --- |
| List and search recordingsRead notes and transcriptsAdd to or replace a recording's notesRename a recordingList tags and set a recording's tagsAdd a new recording from text | Delete a recording or its filesTouch the audioChange a recording that is still running or being processedRead your API keys or settings |

## The tools it is given

| Tool | What it does |
| --- | --- |
| `list_recordings` | Lists recordings with their titles, dates and status. |
| `search_recordings` | Finds recordings by words in the title, tags, notes or transcript, with short excerpts. |
| `get_notes` | Reads one recording's notes. |
| `get_transcript` | Reads one recording's transcript. |
| `save_notes` | Adds to or replaces a recording's notes. Tables and Mermaid diagrams are shown in the app. |
| `rename_recording` | Changes a recording's title. |
| `list_tags` | Lists your tags with how many recordings carry each, and how many have none. |
| `tag_recording` | Sets a recording's tags, replacing the ones it had. |
| `add_recording` | Creates a new recording from text, with no audio: a place for notes written elsewhere. |

## How it is kept safe

- When notes are replaced, the earlier notes are kept in the recording's folder as `notes.previous.md`.
- The assistant starts the helper only when it needs it. The helper works on the recordings folder directly, so Potluck does not have to be open, and it opens no network port.
- Turning the setting off stops access at once, even if the command is still registered with the assistant.

> **What an assistant reads leaves your computer.** Notes and transcripts it opens are sent to the company that runs that assistant, under your account with them.

## Things to try

- "Search my recordings for the budget discussion and list every number that was agreed."
- "Read yesterday's call and add a flowchart of the rollout plan to its notes."
- "Create a recording called Project kickoff with these notes."
