"""Writes the documentation pages in docs/docs/ from the text below.

Run from the repository root after editing a page here:

    python3 scripts/docs.py docs/docs

It also writes, for search engines and AI crawlers: a Markdown copy beside
each page (docs/docs/*.md), and docs/llms.txt, docs/llms-full.txt,
docs/sitemap.xml and docs/robots.txt.

The front page (docs/index.html), docs/site.css, docs/docs/site.js,
docs/download.js and the Potluck Cloud pages in docs/cloud/ are edited by hand.
Each Cloud page gets a Markdown copy beside it too, and nothing else: those
pages stay out of the lists for crawlers until the service starts.
"""
import sys, pathlib
out = pathlib.Path(sys.argv[1])
SITE = "https://potluck.mguptahub.com"
REL = "https://github.com/tools-plus/potluck/releases/latest"
SHELL = '''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{desc}">
<link rel="canonical" href="{url}">
<link rel="alternate" type="text/markdown" href="{md}">
<link rel="icon" href="../logo.png">
<link rel="stylesheet" href="../site.css">
</head>
<body>
<div class="topbar"><button class="menu" id="menu">Menu</button><span class="nm">Potluck</span></div>
<div class="wrap">
<aside id="side"><noscript><a href="index.html">Potluck documentation</a> · <a href="../">Potluck</a></noscript></aside>
<main>
{body}
</main>
<div class="toc" id="toc"></div>
</div>
<script src="../download.js"></script>
<script src="site.js"></script>
</body>
</html>
'''
DL = f'''<div class="btns">
  <a class="btn" data-dl="mac" href="{REL}">Download for macOS</a>
  <a class="btn" data-dl="win" href="{REL}">Download for Windows</a>
</div>'''
def S(id, name, default, where, body):
    d = f'<span>Default: <b>{default}</b></span>' if default else ''
    return f'<div class="setting" id="{id}"><h3>{name}</h3><p class="meta">{d}<span>{where}</span></p>{body}</div>'

P = {}

P["index.html"] = ("Documentation: Potluck", "Potluck records any call and has the AI you choose write the notes.", f'''
<h1>Potluck documentation</h1>
<p class="lead">Potluck records any call and has the AI you choose write the notes. These pages cover installing it, using it, and every setting.</p>
{DL}

<h2 id="what">What it is</h2>
<p>Potluck is a small app that lives in the macOS menu bar or the Windows system tray. You start a recording, have your call, and stop. You get:</p>
<ul>
  <li>a <b>transcript</b> with clock times and speaker names;</li>
  <li><b>notes</b>: a summary, key points, decisions and action items;</li>
  <li>the <b>audio</b>, kept as two files: your microphone and the computer's sound.</li>
</ul>
<img class="shot" src="../screenshots/notes.png" alt="A recording's notes in Potluck">
<p>You can also write a <a href="notes.html#new-note">note of your own</a>, with nothing recorded, and keep it beside your recordings.</p>

<h2 id="start">Where to start</h2>
<div class="cards">
  <a class="card" href="install.html"><b>Install</b><span>macOS and Windows, and how updates work.</span></a>
  <a class="card" href="first-recording.html"><b>First recording</b><span>From a fresh install to your first notes.</span></a>
  <a class="card" href="settings.html"><b>Settings</b><span>Every setting, what it does and its default.</span></a>
  <a class="card" href="troubleshooting.html"><b>Troubleshooting</b><span>When something is missing, slow or wrong.</span></a>
</div>

<h2 id="own-model">Use your own model</h2>
<p>The app has no AI service of its own. The notes are written by the model you choose: OpenAI, Anthropic Claude, Google Gemini or OpenRouter with your own API key, any OpenAI-compatible server, a local model through Ollama, or the Claude Code or Codex already installed on your computer. You can change the model and the instructions at any time and rewrite a recording's notes with them. See <a href="notes.html">Notes</a>.</p>

<h2 id="how">How recording works</h2>
<p>The app does not join your call. It records two things on your own computer: your microphone, and the sound the computer is playing. That is why it works with Google Meet, Microsoft Teams, Zoom, WhatsApp, FaceTime or any other app, and why nobody on the call sees a recorder join.</p>
<p>The two sources are kept as separate tracks. Your microphone is you. The computer's sound is everyone else. This is how the transcript knows who said what before any voice matching happens.</p>
<div class="note"><b>Use headphones when you can.</b> With speakers, your microphone also hears the other side. The app removes those repeated words from your track, but headphones give a cleaner result.</div>

<h2 id="where">What runs where</h2>
<table>
  <tr><th>Step</th><th>On your computer</th><th>Cloud options</th></tr>
  <tr><td>Recording</td><td>Always</td><td>None</td></tr>
  <tr><td>Speech to text</td><td>Whisper, Parakeet or TinyASR, downloaded in the app</td><td>OpenAI, Google Gemini, OpenRouter, Groq, any OpenAI-compatible server</td></tr>
  <tr><td>Telling speakers apart</td><td>Always</td><td>None</td></tr>
  <tr><td>Notes</td><td>Ollama, or any local OpenAI-compatible server</td><td>OpenAI, Anthropic Claude, Google Gemini, OpenRouter; or an installed Claude Code or Codex</td></tr>
</table>
<p>For what leaves your computer in each case, see <a href="privacy.html">Privacy and consent</a>.</p>
''')

P["install.html"] = ("Install and update: Potluck", "Install Potluck on macOS or Windows and keep it up to date.", f'''
<h1>Install and update</h1>
<p class="lead">Potluck runs on Apple Silicon Macs and on 64-bit Windows. The buttons below download the newest installer directly.</p>
{DL}
<p class="muted">Latest version: <span data-version>see the release page</span>. All files, including the Windows <code>.msi</code>, are on the <a href="{REL}">release page</a>.</p>

<h2 id="macos">macOS</h2>
<p>Needs an Apple Silicon Mac (M1 or later) with macOS 14.6 or later.</p>
<ol>
  <li>Open the <code>.dmg</code> and drag <b>Potluck</b> to <b>Applications</b>.</li>
  <li>Open the app. A wave icon appears in the menu bar.</li>
  <li>The first time you record, macOS asks for two permissions. Allow both:
    <ul>
      <li><b>Microphone</b>, to record your voice;</li>
      <li><b>System Audio Recording</b>, to record the other side of the call.</li>
    </ul>
  </li>
</ol>
<div class="warn"><b>The app is not signed with an Apple developer certificate.</b> If macOS says the app is damaged or cannot be opened, run this once in Terminal, then open the app again:
<pre><code>xattr -dr com.apple.quarantine "/Applications/Potluck.app"</code></pre></div>
<p>To change a permission later, open <b>System Settings</b>, <b>Privacy &amp; Security</b>. The microphone is under <b>Microphone</b>; the computer's sound is under <b>Screen &amp; System Audio Recording</b>, in the <b>System Audio Recording Only</b> list. Quit and reopen Potluck after changing either.</p>

<h2 id="windows">Windows</h2>
<p>Needs Windows 10 or 11, 64-bit.</p>
<ol>
  <li>Run the <code>-setup.exe</code> installer, or the <code>.msi</code> if you prefer.</li>
  <li>If SmartScreen shows a warning, choose <b>More info</b>, then <b>Run anyway</b>. The installer is not signed with a publisher certificate.</li>
  <li>Open the app. Its icon appears in the system tray.</li>
</ol>

<h2 id="updates">Updates</h2>
<p>When Potluck opens it asks GitHub whether a newer version has been released. If one has, it shows the version and what changed, and offers <b>Update and restart</b>. Nothing is installed unless you choose that.</p>
<ul>
  <li><b>Check by hand:</b> <b>Help → Check for Updates…</b> on macOS, or the <b>Check for updates</b> icon at the bottom of Settings on either system.</li>
  <li><b>Signed:</b> each update is signed, and the app refuses one whose signature does not match the project's key.</li>
  <li><b>Never mid-recording:</b> an update is not installed while a recording is running or being transcribed.</li>
  <li><b>Turn the check off:</b> <a href="settings.html#check_updates">Look for a new version when Potluck opens</a>.</li>
</ul>
<div class="warn"><b>macOS may ask for permissions again after an update.</b> Because the app has no Apple developer certificate, macOS can treat each new version as a different app and ask again for Microphone and System Audio Recording.</div>

<h2 id="remove">Removing Potluck</h2>
<p>Quit the app from its menu bar or tray menu, then delete it from Applications on macOS, or uninstall it from <b>Settings → Apps</b> on Windows. Your recordings, settings, downloaded models and saved keys are separate and stay where they are; <a href="files.html">Files and keys</a> lists each place if you want to remove them too.</p>
''')

P["first-recording.html"] = ("First recording: Potluck", "From a fresh install to your first transcript and notes.", '''
<h1>First recording</h1>
<p class="lead">The first time Potluck opens, a short setup gets it ready: how to transcribe, and what writes the notes. Then recording is one button.</p>

<h2 id="setup">The setup</h2>
<img class="shot" src="../screenshots/setup.png" alt="The first step of the setup, showing what it found about the computer">
<p>The setup has three steps. Nothing is saved until you press <b>Finish</b>, and <b>Skip setup</b> closes it at any point.</p>
<ol>
  <li><b>Your computer.</b> Potluck reads the processor, its number of threads, the memory and the graphics chip, and says whether transcribing on this computer or with a service is the better start. This is read on your computer and is not sent anywhere.</li>
  <li><b>Transcription.</b> Choose <b>On this computer</b> or <b>With a service</b>. The suggested one is marked.
    <ul>
      <li><b>On this computer:</b> the audio never leaves it. Pick the speech model from the same list as in Settings, grouped into Whisper, Parakeet and TinyASR; the suggested one is already chosen. If it is not downloaded yet, it downloads once when you finish, and you can use the app meanwhile.</li>
      <li><b>Which languages are spoken in your calls:</b> leave it at <b>Detect the language</b>, or press <b>Choose languages</b> and tick yours by name. With TinyASR, tick every language you speak: it downloads one small model for each group of languages, and the size of the download is shown as you tick.</li>
      <li><b>With a service:</b> the same services as in Settings, including an OpenAI-compatible server at an address you enter. Paste your API key and press <b>Check key</b>. That asks the service for its models, which also shows the key works. Then pick a model, or type its name if the server lists none.</li>
    </ul>
  </li>
  <li><b>Notes.</b>
    <ul>
      <li><b>Your Claude Code or Codex subscription:</b> offered first when either is installed. It needs no API key and uses the account it is signed in to. If both are installed, choose which.</li>
      <li><b>An AI service:</b> the same services as in Settings, including Ollama on this computer and an OpenAI-compatible server. If Ollama is running, it is already chosen with its models listed.</li>
      <li><b>No notes for now:</b> keeps the transcript only.</li>
    </ul>
  </li>
</ol>
<p>The suggestion follows what the computer has. On a Mac with Apple Silicon, speech models run on the graphics chip, so transcribing there is suggested. On other computers they run on the processor: with at least 6 processor threads and 12 GB of memory, the Parakeet model is suggested, and below that a cloud service. You can always choose the other one.</p>
<p>To see the setup again, open Settings and press <b>Run setup again</b> beside the heading. Everything it sets can also be changed in <a href="settings.html">Settings</a>. If you updated from an earlier version, the setup does not open by itself, because your settings are already made.</p>

<h3 id="after-setup">Worth setting afterwards</h3>
<ul>
  <li><b>Your name.</b> In Settings, on the <b>Speakers</b> tab, <b>My name in transcripts</b> is the label on your own words.</li>
  <li><b>Another speech model or service.</b> See <a href="transcription.html#choose">which to choose</a>.</li>
</ul>

<h2 id="record">Record</h2>
<ol>
  <li><b>Start recording.</b> Use the button in the window, <b>Start Recording</b> in the menu bar or tray menu, or the shortcut <code>Ctrl+Alt+R</code>. On a Mac, allow the two permissions the first time.</li>
  <li><b>Have your call.</b> The <b>You</b> and <b>Others</b> meters move when each side is heard. The transcript fills in as people speak.</li>
  <li><b>Stop recording.</b> The app asks what to do: stop and process the recording, or discard it.</li>
</ol>
<img class="shot" src="../screenshots/recording.png" alt="A recording in progress with a live transcript">
<div class="note"><b>Check the Others meter in the first minute.</b> If it does not move while people are talking, the computer's sound is not being captured: see <a href="troubleshooting.html#others-missing">Troubleshooting</a>.</div>

<h2 id="after">After you stop</h2>
<p>The full recording is transcribed, speakers are told apart, and then the notes are written. The recording's status in the list shows each stage. A new recording is titled <b>Recording - date and time</b>; when notes are written, the title becomes the subject of the conversation.</p>
<p>Open the recording to read the <b>Notes</b> and <b>Transcript</b> tabs, rename speakers, export, or rewrite the notes.</p>
<img class="shot" src="../screenshots/transcript.png" alt="A transcript with speaker names and clock times">

<h2 id="next">Next</h2>
<ul>
  <li><a href="speakers.html#naming">Name the speakers</a>, so the app recognises them next time.</li>
  <li><a href="notes.html#format">Change the format of your notes</a>.</li>
  <li><a href="notes.html#new-note">Write a note of your own</a>, with nothing recorded.</li>
  <li><a href="settings.html">Go through every setting</a>.</li>
</ul>
''')

P["recording.html"] = ("Recording: Potluck", "Starting, pausing, stopping, continuing and discarding recordings; the shortcut, menu, indicator and sidebar.", '''
<h1>Recording</h1>
<p class="lead">How to start and stop, what the app shows while it records, and what each recording goes through afterwards.</p>

<h2 id="start-stop">Starting and stopping</h2>
<table>
  <tr><th>From</th><th>Start</th><th>Stop</th></tr>
  <tr><td>The window</td><td>The record button</td><td>The same button. Asks whether to process or discard.</td></tr>
  <tr><td>Menu bar or tray menu</td><td><b>Start Recording</b></td><td><b>Stop Recording</b></td></tr>
  <tr><td>The shortcut</td><td><code>Ctrl+Alt+R</code>, from any app</td><td>The same keys. <b>Does not ask</b>: the recording is processed straight away.</td></tr>
</table>
<p>Closing the window does not stop a recording or quit the app. Use <b>Quit</b> in the menu for that.</p>

<h3 id="discard">Stop or discard</h3>
<p>When you stop from the window, the app asks what to do. <b>Stop</b> keeps the recording and processes it. <b>Discard</b> deletes the audio and anything transcribed so far; it cannot be undone.</p>

<h3 id="pause">Pause and resume</h3>
<p>To go off the record for a while without ending the recording, press <b>Pause</b> under the timer, or choose <b>Pause Recording</b> in the menu bar or tray menu. <b>Resume</b> carries on in the same recording.</p>
<ul>
  <li><b>Nothing is captured while paused.</b> The microphone and the computer's sound both stop. What is said during a pause is not in the audio files, the transcript or the notes, and it cannot be recovered.</li>
  <li><b>It stays one recording,</b> with one transcript and one set of notes.</li>
  <li><b>Times stay true.</b> The timer counts recorded time only and stands still during a pause. Lines in the transcript after a pause show the clock time they were really said.</li>
  <li><b>The audio has no long gap.</b> A one-second silence marks where each pause was.</li>
</ul>
<p>While paused, the window says <b>Paused. Nothing is being recorded.</b> and the record button turns amber. You can stop or discard a recording while it is paused. The shortcut does not pause: it starts and stops only.</p>

<h3 id="mute">Mute yourself</h3>
<p>Press <b>Mute</b> under the timer to keep your own voice out of the recording, for example while you speak to someone in the room. The call's sound is still recorded. Press <b>Unmute</b> to record your microphone again.</p>
<ul>
  <li><b>Only the recording is muted.</b> Potluck cannot mute you in the call itself: use the mute button of Meet, Teams or Zoom for that.</li>
  <li><b>The timing is kept.</b> The muted stretch is silence on your track, so the transcript's times still line up.</li>
  <li><b>A new recording starts unmuted</b>, and mute stays on through a pause.</li>
</ul>
<p>If the others' voices reach your microphone through loudspeakers, muting also stops that copy of their words; they are still recorded from the computer's sound.</p>

<h3 id="continue">Continue a recording later</h3>
<p>To add more to a recording after it was stopped, open it and press <b>Continue recording</b> beside its date. This works minutes or days later.</p>
<ul>
  <li><b>The transcript so far is kept as it is.</b> The new part is transcribed by itself and its lines are added at the end, each with the clock time it was said.</li>
  <li><b>Each part has its own audio files.</b> The first part is <code>mic.wav</code> and <code>system.wav</code>; the next is <code>mic-2.wav</code> and <code>system-2.wav</code>, and so on. The earlier files are never written to again.</li>
  <li><b>Voices carry over.</b> Someone named or numbered in an earlier part keeps that name when the app recognises their voice; a new voice gets the next free number.</li>
  <li><b>The notes are written again</b> from the whole transcript when you stop, if notes are on. Changes you made to the notes by hand are replaced, so copy anything you want to keep first.</li>
  <li><b>Discard</b>, while you are adding a part, removes only that part. The recording goes back to how it was, notes included.</li>
</ul>
<p>The timer shows the length of the part being recorded. <b>Transcribe again</b> on a continued recording redoes every part, unless the newest part has no transcript yet; then only that part is transcribed. A recording added as text, which has no audio, cannot be continued.</p>

<h2 id="tracks">What is recorded</h2>
<p>Two tracks, each of which can be switched off in <a href="settings.html#capture_mic">Settings → Recording</a>:</p>
<ul>
  <li><b>Your microphone</b>, saved as <code>mic.wav</code>. It uses the system's default input device.</li>
  <li><b>The computer's sound</b>, saved as <code>system.wav</code>: everything the computer plays, which during a call is the other participants.</li>
</ul>
<p>The computer's sound includes anything else playing at the time, such as music or a video. Notification sounds are captured too.</p>

<h2 id="while">While recording</h2>
<ul>
  <li><b>Meters.</b> <b>You</b> and <b>Others</b> move when each track hears sound.</li>
  <li><b>Timer.</b> Shows how much has been recorded, leaving out any <a href="#pause">pauses</a>. There is no time limit.</li>
  <li><b>Live transcript.</b> Text appears as people speak, if <a href="settings.html#transcribe_when">Transcribe</a> is set to one of the <i>While recording</i> choices.</li>
</ul>

<h3 id="indicator">Recording indicator</h3>
<p>While a recording is running, the menu bar or tray icon shows a red dot. On macOS the Dock icon also carries a REC badge, and on Windows the taskbar button shows a red dot.</p>
<p>While a recording is <a href="#pause">paused</a>, the dot is amber and the Dock badge reads PAUSED.</p>

<h2 id="status">What happens after you stop</h2>
<table>
  <tr><th>Status</th><th>Meaning</th></tr>
  <tr><td>Recording</td><td>Audio is being captured.</td></tr>
  <tr><td>Recorded</td><td>The audio is saved and nothing else has been done. You see this when <a href="settings.html#transcribe_when">Transcribe</a> is set to <b>Only when I ask</b>, or when the app closed before it finished. Open the recording and press <b>Transcribe again</b>.</td></tr>
  <tr><td>Transcribing</td><td>The full recording is being turned into text and speakers are being told apart.</td></tr>
  <tr><td>Writing notes</td><td>The transcript has been sent to your notes service.</td></tr>
  <tr><td>Needs attention</td><td>A step failed. Open the recording to read why. The audio and any finished transcript are kept.</td></tr>
  <tr><td>No label</td><td>Finished.</td></tr>
</table>
<p>If the app or the computer stops in the middle of a recording, the audio up to the last few seconds is still usable. The next time Potluck opens, the recording appears as <b>Recorded</b> with a note that the app closed early.</p>

<h2 id="shortcut">Shortcut</h2>
<p>One shortcut starts and stops a recording from any app, even when the window is closed. The default is <code>Ctrl+Alt+R</code>. To change it, open Settings → Recording, click the shortcut field and press the keys you want. A shortcut needs Ctrl, Alt or Cmd, or a function key. <b>Clear</b> removes it.</p>

<h2 id="tray-menu">Menu bar and tray menu</h2>
<p>Click the icon for <b>Start Recording</b> (or <b>Stop Recording</b>), <b>Open Potluck</b>, <b>Settings</b> and <b>Quit</b>.</p>

<h2 id="window">The window</h2>
<p>The list on the left has two tabs: <b>Recordings</b>, and <b>Notes</b> for <a href="notes.html#new-note">notes written by hand</a>. Each is newest first, and a recording shows its status. Select one to read it; the toolbar above it has <b>Copy</b>, <b>Export</b>, the folder button, <b>Rewrite notes</b>, <b>Transcribe again</b> and delete. The <b>×</b> at the top right closes it, leaving the list with nothing open.</p>
<h3 id="tags">Tags</h3>
<p>Tags keep a long list in order. A recording or note can have several, such as a client and a kind of meeting.</p>
<img class="shot" src="../screenshots/tags.png" alt="The list of recordings with the tag menu open">
<ul>
  <li><b>Add a tag.</b> Open a recording and press <b>+ Tag</b> under its title. Type a name and press Enter, or pick one of your existing tags offered beside the box. Several can be typed at once with commas between them.</li>
  <li><b>Tag from the list.</b> Right-click a recording or note in the list to tick or untick your tags, or type a new one, without opening it. The menu stays open so you can set several.</li>
  <li><b>Remove a tag.</b> Press the cross on it.</li>
  <li><b>Filter the list.</b> The menu beside the two tabs shows <b>All tags</b>, each tag with how many items in that tab carry it, and <b>Untagged</b> for everything you have not filed. The choice is remembered, and applies to whichever tab is open.</li>
  <li><b>Combine tags.</b> Tick more than one tag in that menu to see only what carries all of them, such as a client and a kind of meeting. The menu stays open while you tick; the number beside each tag is how many items the list would then show. <b>All tags</b> clears the choice.</li>
  <li><b>Rename or remove a tag everywhere.</b> In the same menu, press the pencil beside a tag. Type a new name and press Enter, or clear the name to take the tag off every recording. The recordings themselves are not touched.</li>
</ul>
<img class="shot" src="../screenshots/filter.png" alt="The tag menu with two tags ticked, and the list showing what carries both">
<p>While the list shows one tag or several, a recording you start, a file you import or a note you create is given those tags, so it appears in the list you are looking at. A recording that is running or being processed is always listed, whatever tag is chosen. Tags that differ only in capital letters are the same tag. Tags are kept in each recording's <code>meta.json</code>.</p>
<h3 id="date">Changing the date and time</h3>
<img class="shot" src="../screenshots/date.png" alt="A note with its date and time open for editing">
<p>A note, or a recording you imported from a file, gets the date and time at which you added it. To give it the date it really took place, open it and click the date under its title, choose the date and time, and press Enter or click away. <code>Esc</code> leaves it as it was.</p>
<p>The list is ordered by this date, newest first, so the item moves to its place. In an imported recording the times beside the transcript's lines move with it, and a title that was still just the date is updated. A recording made in Potluck keeps the time it was recorded at; its date cannot be changed, and neither can that of an imported recording you have since continued. The folder on disk keeps its name.</p>
<h3 id="search">Search</h3>
<img class="shot" src="../screenshots/search.png" alt="The search window with matches from notes and a transcript">
<p>Press <code>Cmd+K</code> (<code>Ctrl+K</code> on Windows), or the magnifier icon at the top of the sidebar, to open the search. It looks through everything at once: titles, tags, notes and transcripts, whatever tab and tag the list is showing. <code>Cmd+F</code> opens it too.</p>
<ul>
  <li><b>Every word you type has to be there</b>, in any order and anywhere in that recording or note. Capital letters do not matter.</li>
  <li><b>Other endings of a word are found too.</b> <code>decide</code> also finds "decided" and "deciding", and <code>price</code> finds "prices" and "pricing".</li>
  <li><b>Words in double quotes are found side by side</b>, exactly as typed: <code>"next quarter"</code>.</li>
</ul>
<p>What was found is listed newest first, each with a few lines from its notes and transcript and the words marked. A line from a transcript shows its time. Move through the results with the up and down arrow keys and press <code>Enter</code>, or click one, to open the recording at that place. The words stay marked in the text until you click or type in it, press <code>Esc</code> or open something else; in a transcript, click the time beside a line to listen from there. Before you type anything, the search lists your latest recordings and notes, so it also works as a quick way to jump to one. <code>Esc</code> closes it.</p>
<p>Search looks for words, not for meaning: a discussion about cost that never used the word "price" is not found by <code>price</code>. It runs on your computer and sends nothing anywhere.</p>
<h3 id="refresh">Refreshing the list</h3>
<p>The circular arrow at the top of the sidebar, or <code>Cmd+R</code> (<code>Ctrl+R</code> on Windows), reads the recordings folder again. Use it after something changed outside the app, such as an AI assistant adding or renaming a recording. What you have open stays open.</p>
<h3 id="sidebar">Collapsing the sidebar</h3>
<p>The panel icon beside the app name collapses the sidebar to a narrow strip, for when you want the notes to have the room. The strip keeps the record button, the timer while recording, and a Settings icon at the bottom. Pressing stop opens the sidebar again to ask what to do with the recording. The app remembers how you left it.</p>

<h2 id="delete">Deleting a recording</h2>
<p>Deleting a recording in the app deletes its folder: audio, transcript and notes. It is not moved to the Trash or Recycle Bin.</p>
''')

P["transcription.html"] = ("Transcription: Potluck", "Local Whisper and Parakeet models, cloud speech services, the live transcript and languages.", '''
<h1>Transcription</h1>
<p class="lead">Speech is turned into text either on your computer with Whisper or Parakeet, or by a cloud service you choose. Everything here is set on the Transcript tab of Settings.</p>

<h2 id="choose">Which to choose</h2>
<table>
  <tr><th>Your computer</th><th>Suggested setup</th></tr>
  <tr><td>Apple Silicon Mac</td><td><b>On this computer</b> with <b>Large v3 Turbo, compressed</b>. Whisper uses the graphics chip.</td></tr>
  <tr><td>Windows PC, speaking English or another <a href="#parakeet">language Parakeet knows</a></td><td><b>On this computer</b> with <b>Parakeet v3</b>. It needs about 2 GB of free memory.</td></tr>
  <tr><td>Windows PC, other languages, recent processor, 16 GB or more</td><td><b>On this computer</b> with <b>Small</b>, or the compressed Turbo model if it keeps up.</td></tr>
  <tr><td>Older or low-memory computer</td><td>A cloud service such as Groq or OpenAI, or <b>Tiny</b> or <b>Base</b> locally with the live transcript set to every 30 seconds.</td></tr>
</table>
<p>On Windows, Whisper runs on the processor, not the graphics card, so the same model is much slower than on a Mac. Parakeet is built for that case. The model list in Settings marks one model as <b>suggested for this computer</b>: the compressed Turbo model on a Mac, Parakeet elsewhere.</p>

<h2 id="local">Local models</h2>
<p>Local transcription uses <a href="https://github.com/ggml-org/whisper.cpp">Whisper</a>, <a href="#parakeet">Parakeet</a> or <a href="#tinyasr">TinyASR</a> and needs no internet connection after the model is downloaded. Pick a model and press <b>Download model</b>; models come from Hugging Face and are kept on your computer (see <a href="files.html#settings">where</a>).</p>
<p>Downloaded models are marked in the list. To remove one you no longer use, select it and press <b>Delete model</b> twice. It can be downloaded again at any time. A model cannot be deleted while a recording is running or being transcribed.</p>
<table>
  <tr><th>Model</th><th>Size</th><th>Use it when</th></tr>
  <tr><td>Tiny</td><td>75 MB</td><td>You need the fastest result and can accept rough text</td></tr>
  <tr><td>Base</td><td>142 MB</td><td>Fast, basic accuracy</td></tr>
  <tr><td>Small</td><td>466 MB</td><td>A Windows PC without a graphics card</td></tr>
  <tr><td>Medium</td><td>1.5 GB</td><td>Better accuracy, slower</td></tr>
  <tr><td>Large v3 Turbo, compressed</td><td>547 MB</td><td>Recommended for most people</td></tr>
  <tr><td>Large v3 Turbo</td><td>1.6 GB</td><td>A little more accurate than the compressed one</td></tr>
  <tr><td>Large v3</td><td>3.1 GB</td><td>The most accurate and the slowest</td></tr>
</table>
<p>A larger model needs more memory as well as more time: roughly its file size again while it runs.</p>

<h3 id="parakeet">Parakeet</h3>
<p><b>Parakeet v3</b> (660 MB) is a second kind of local model, made by NVIDIA. Choose it from the same list.</p>
<ul>
  <li><b>Fast without a graphics card.</b> On a processor alone it is many times faster than Whisper Large v3 Turbo: in our test, ten minutes of speech took under ten seconds on a recent Mac's processor, where Whisper took three minutes.</li>
  <li><b>25 European languages only:</b> Bulgarian, Croatian, Czech, Danish, Dutch, English, Estonian, Finnish, French, German, Greek, Hungarian, Italian, Latvian, Lithuanian, Maltese, Polish, Portuguese, Romanian, Russian, Slovak, Slovenian, Spanish, Swedish and Ukrainian. It cannot transcribe Hindi, Urdu, Tamil, Arabic, Chinese or Japanese; use Whisper for those.</li>
  <li><b>It finds the language itself.</b> <a href="#languages">Spoken language</a> is not passed to it.</li>
  <li><b>Other languages go to Whisper.</b> If Spoken language, or the <a href="#one-language">language chosen for one recording</a>, names a language Parakeet does not know, Potluck uses the best Whisper model you have downloaded for that recording, and a note on the recording says which. Keep one Whisper model downloaded beside Parakeet if you speak such a language. With none downloaded, the language menu shows those languages as unavailable.</li>
  <li><b>Detecting cannot tell.</b> With Spoken language on <b>Detect the language</b>, a recording in a language Parakeet does not know comes out as wrong text. Pick the language for that recording and it is transcribed again with Whisper.</li>
  <li><b>Memory.</b> It uses about 2 GB while it runs, more than the compressed Turbo model.</li>
  <li><b>Text.</b> It writes punctuation and capitals, and keeps fillers such as "uh".</li>
</ul>
<div class="note"><b>New in this version.</b> Parakeet has been tried on English on a Mac. Please <a href="https://github.com/tools-plus/potluck/issues/new/choose">tell us</a> how it does on Windows and in other languages.</div>

<h3 id="tinyasr">TinyASR</h3>
<p><b>TinyASR</b> is a third kind of local model, made by Dmitry Karaush. It is one entry in the list, and behind it are 38 small models of 30 to 40 MB, each for a few related languages: about 70 languages in all.</p>
<ul>
  <li><b>It follows Spoken language.</b> Potluck downloads only the models for the languages ticked in <a href="#languages">Spoken language</a>: English needs one, and English, Hindi and Tamil need three, about 100 MB together. It cannot detect the language, so English is ticked to start with. When you add a language, press <b>Download model</b> again to fetch what is missing.</li>
  <li><b>Small and fast on any computer.</b> It runs on the processor and uses little memory. In our test on a recent Mac, a 28 minute meeting took about 15 seconds for each side of the call.</li>
  <li><b>Several languages in one call.</b> With more than one language set, each stretch of speech between pauses is written in the language heard in it, so a call that moves between English, Hindi and Tamil comes out in all three. A very short stretch takes the language of the speech before it.</li>
  <li><b>Not inside one sentence.</b> A sentence that mixes two languages is written as one of them. Whisper copes with that better.</li>
  <li><b>Other languages go to Whisper,</b> as with Parakeet: a language no TinyASR model knows is transcribed with the best Whisper model you have downloaded.</li>
  <li><b>Text.</b> It writes punctuation and capitals in full sentences.</li>
</ul>
<div class="note"><b>New in this version.</b> TinyASR has been tried on one English meeting on a Mac, where its text was close to Whisper Large v3 Turbo's, and on computer-made speech that moved between English, Hindi and Tamil. Please <a href="https://github.com/tools-plus/potluck/issues/new/choose">tell us</a> how it does on Windows and on real calls in other languages.</div>

<h2 id="cloud">Cloud services</h2>
<p>Choose a service, paste your API key and pick a model. <b>Load list</b> fetches the models your key can use. The service bills you directly.</p>
<table>
  <tr><th>Service</th><th>Notes</th></tr>
  <tr><td>OpenAI</td><td>Its speech-to-text models, such as <code>whisper-1</code>.</td></tr>
  <tr><td>Google Gemini</td><td>A Gemini model that accepts audio.</td></tr>
  <tr><td>OpenRouter</td><td>A chat model that accepts audio. Not every model on OpenRouter does.</td></tr>
  <tr><td>Groq</td><td>Hosted Whisper models; fast.</td></tr>
  <tr><td>OpenAI-compatible server</td><td>Any server with an OpenAI-style transcription endpoint. Enter its address, and a key if it needs one.</td></tr>
</table>
<div class="warn"><b>With a cloud service, the audio is sent to that service.</b> Long recordings are sent in pieces. With the live transcript on, audio is also sent during the call.</div>

<h2 id="live">Live transcript</h2>
<p><a href="settings.html#transcribe_when">Transcribe</a> on the Transcript tab decides when the transcript is made. Two of its choices show text during the call:</p>
<ul>
  <li><b>While recording, after each pause</b>: text within a few seconds of each sentence.</li>
  <li><b>While recording, about every 30 seconds</b>: lighter on the computer, and fewer requests if you use a cloud service.</li>
</ul>
<p>When you stop, the live text is finished off and becomes the transcript. The recording is transcribed again in full only if the live transcript did not keep up. If your computer struggles during calls, choose <b>When I stop</b>: nothing is lost, because the transcript is then made from the saved audio.</p>

<h2 id="languages">Languages</h2>
<p>Set <b>Spoken language</b>:</p>
<table>
  <tr><th>What is ticked</th><th>What happens</th></tr>
  <tr><td>Nothing: <b>Detect the language</b></td><td>The language is detected. Good when you only ever speak one language. TinyASR cannot detect, so it always keeps at least one language and starts with English.</td></tr>
  <tr><td>One language, such as English</td><td>Everything is treated as that language. Most reliable for a single language.</td></tr>
  <tr><td>Several, such as Hindi and English</td><td>The language is chosen from those only. Tick the one that gets mistaken most often first: pills are kept in the order you ticked them.</td></tr>
</table>
<p>Press <b>Choose languages</b> to open the list, and type in its search box to find a language by name. The list holds only what the chosen model knows: about 100 languages for Whisper and for a service, 25 for Parakeet, about 70 for TinyASR. The setup asks the same question when Potluck first opens.</p>
<p>If you change to a model that does not know a language you ticked, its pill stays and is marked <b>transcribed with Whisper</b> when a Whisper model is downloaded to stand in, or <b>not known to this model</b> when none is.</p>
<p>Speech is written in the language it was spoken in. It is not translated. If Hindi or another language comes out in English, tick your languages as in the last row.</p>

<h2 id="listen">Listen to a recording</h2>
<p>When a line of the transcript looks wrong, listen to what was said. A bar at the bottom of an open recording plays its audio.</p>
<ul>
  <li><b>From a line.</b> On the Transcript tab, click the time at the start of any line to play from there. The line being spoken is highlighted as the audio moves on.</li>
  <li><b>From the bar.</b> Press play, drag the slider to move through the recording, or press <b>−10 s</b> to hear the last ten seconds again.</li>
  <li><b>Speed.</b> The button at the right of the bar steps through 1×, 1.25×, 1.5×, 2× and 0.75×.</li>
</ul>
<p>You hear your microphone and the computer's sound together, with every <a href="recording.html#continue">part</a> of a continued recording in order. The time in the bar counts recorded audio, so it does not include time spent <a href="recording.html#pause">paused</a>.</p>
<p>Playback is switched off while a recording is running, because what is played aloud would be recorded too. A recording with no audio of its own, such as one an assistant added from text, has no bar.</p>

<h2 id="again">Transcribe again</h2>
<p>Open a recording and press <b>Transcribe again</b> to redo the transcript with the current settings, for example after changing the model or the language. The audio is kept, so you can do this as often as you like. The notes are written again afterwards if notes are on.</p>

<h3 id="one-language">A language for one recording</h3>
<p>When a transcript comes out in the wrong language, for example Hindi speech written as an English translation or in Urdu script, open the small arrow beside <b>Transcribe again</b> and pick the language that was spoken. The recording is transcribed again in that language straight away.</p>
<ul>
  <li><b>The list</b> holds common languages. For any other, or for more than one, type the codes in the box at the bottom, such as <code>ta</code> or <code>hi, en</code>, and press Return.</li>
  <li><b>The choice stays with that recording.</b> It is shown beside the recording's length, and it is used for later transcriptions and for any part you add with <a href="recording.html#continue">Continue recording</a>.</li>
  <li><b>Pick what was said, not what you want to read.</b> The choice tells the model which language is in the audio. It does not translate, and a language that was not spoken gives unpredictable text.</li>
  <li><b>The model follows the language.</b> With <a href="#parakeet">Parakeet</a> as your model, languages it does not know are marked <b>Whisper</b> in the list and are transcribed with a downloaded Whisper model.</li>
  <li><b>Settings are not changed.</b> Choose <b>As in Settings</b> to go back to the <a href="#languages">language setting</a>.</li>
</ul>
<p>For speech that mixes two languages within a sentence, such as Hindi with English words, choose the main one. The other language's words are still written.</p>

<h2 id="times">Times in the transcript</h2>
<p>Each line carries the clock time it was said, not the minutes since the start, so you can match it to your calendar or chat history. An <a href="import-export.html#import">imported recording</a> has no start time of its own and counts from when it was added.</p>
''')

P["speakers.html"] = ("Speakers: Potluck", "How Potluck tells who said what, and how to name people.", '''
<h1>Speakers</h1>
<p class="lead">Who said what comes from two things: which track a voice was on, and what the voice sounds like.</p>

<h2 id="tracks">You and everyone else</h2>
<p>Your microphone track is labelled with your name. Set it under <a href="settings.html#my_name">My name in transcripts</a>. Everything on the computer's sound track is the other participants.</p>

<h2 id="separate">Telling the others apart</h2>
<p>With <b>Tell the other participants apart by voice</b> on, the other side is split into <b>Speaker 1</b>, <b>Speaker 2</b> and so on. This runs on your computer. The first time, the app downloads a small voice model (about 30 MB), so that one recording needs an internet connection.</p>
<p>It works best when people speak for more than a few seconds and do not talk over each other. Short interjections and crosstalk are the usual cause of a line landing under the wrong speaker.</p>

<h2 id="naming">Naming people</h2>
<ul>
  <li><b>Rename a speaker</b> in the transcript to give them a real name. Every line by that speaker changes, and the app remembers that voice and uses the name in later recordings.</li>
  <li><b>Names from the conversation.</b> When notes are written, the AI service works out names where the conversation makes them clear, for example when someone is greeted by name. Those names are used in that recording's transcript only. They are not remembered as voices.</li>
</ul>
<p>After renaming, press <b>Rewrite notes</b> if you want the notes to use the new names.</p>

<h2 id="remembered">Remembered voices</h2>
<p>People you have named are listed on the Speakers tab of Settings, where you can remove them. Removing a voice does not change transcripts already written. The voice data never leaves your computer.</p>

<h2 id="echo">Echo from your speakers</h2>
<p>Without headphones, your microphone hears the other side through your speakers, and their words would appear twice: once under them, once under you. <b>Remove the other side's words from my track</b> drops those repeats. Leave it on unless you always use headphones.</p>

<h2 id="imported">Imported recordings</h2>
<p>An imported file has one track, so there is no "you" track: all speakers are told apart by voice, and remembered voices are recognised as usual.</p>
''')

P["notes.html"] = ("Notes: Potluck", "Choosing the service that writes your notes, your own format, diagrams, rewriting, and notes without a recording.", '''
<h1>Notes</h1>
<p class="lead">Notes are written from the transcript by the service you choose on the Notes tab of Settings. Potluck has no AI service of its own.</p>

<h2 id="services">Services</h2>
<table>
  <tr><th>Service</th><th>What you need</th></tr>
  <tr><td>OpenAI, Anthropic Claude, Google Gemini, OpenRouter</td><td>Your own API key. The service bills you directly.</td></tr>
  <tr><td>Ollama</td><td><a href="https://ollama.com">Ollama</a> running on your computer with a model pulled. No key, nothing leaves the computer.</td></tr>
  <tr><td>OpenAI-compatible server</td><td>The server's address, and a key if it needs one. Works with LM Studio, vLLM and similar.</td></tr>
  <tr><td>Claude Code, Codex</td><td>The tool installed on this computer and signed in. No key.</td></tr>
</table>
<p>After choosing a service and entering the key, press <b>Load list</b> and pick a model, so the name is one the service accepts.</p>

<h2 id="cli">Using an assistant you already have</h2>
<p>If Claude Code or Codex is installed, choose it on the Notes tab. Potluck runs the tool itself, hands it the transcript and your instructions, and reads back the notes. It uses the account the tool is signed in to, so that account's plan and usage limits apply. Settings shows where the tool was found, or says it was not found.</p>
<p>The tool is run with its file and command abilities turned off: it is given text and gives text back. Potluck never reads the tool's stored sign-in. Leave the model as <code>default</code> to use the tool's own choice, or name one. This is a little slower to start than a direct API key.</p>

<h2 id="format">Your own format</h2>
<p><b>Instructions for the notes</b> is the text sent with every transcript. The default asks for:</p>
<ul>
  <li>a short descriptive title, which becomes the recording's name;</li>
  <li>the date, time and length of the meeting, on a line under the title;</li>
  <li><b>Attendees</b>: the people in the transcript;</li>
  <li><b>Summary</b>: three to six sentences;</li>
  <li><b>Key points</b>, grouped by topic;</li>
  <li><b>Decisions</b>, each with the reason given for it;</li>
  <li><b>Risks and constraints</b>: limits, costs, dependencies and anything that cannot be undone;</li>
  <li><b>Action items</b>, as a checklist grouped under each owner, with a due date if one was mentioned;</li>
  <li><b>Open questions</b>;</li>
</ul>
<p>written in the language of the transcript. The model is also told the day and time the recording started and how long it ran, so your instructions can ask for a date line. Edit the instructions to change the sections, the tone or the language: "write the notes in English whatever the call's language", "add a section listing every number mentioned", "end with a diagram of the process we discussed".</p>
<div class="note"><b>Keep the first heading as the title.</b> The app takes the recording's name from the first <code># heading</code> in the notes.</div>

<h2 id="contain">What notes can contain</h2>
<p>Notes are Markdown. The app shows headings, lists, task lists, tables, quotes, code blocks and diagrams. A diagram is a code block marked <code>mermaid</code>, written in <a href="https://mermaid.js.org">Mermaid</a>: flowcharts, timelines, pie charts and more. Ask for one in your notes instructions, or have an assistant add one through <a href="assistants.html">AI assistant access</a>.</p>
<img class="shot" src="../screenshots/rich-notes.png" alt="Notes with a table and a diagram">
<p>The diagram library is built into the app and fetches nothing. Links in notes are shown but are not clickable. Diagrams are included in PDF export; in a Word export a diagram appears as its text.</p>

<h2 id="new-note">A note without a recording</h2>
<p>Press the <b>New note</b> button, the page-and-pencil beside <b>Start recording</b>, to write a note with nothing recorded: a plan for the day, a to-do list, or notes you take by hand.</p>
<ul>
  <li>The note opens with its title selected. Type a title, then click in the page and write. It saves as you type.</li>
  <li>It is listed on the <b>Notes</b> tab of the sidebar, apart from your recordings, and kept in the same folder on your computer.</li>
  <li>Everything in <a href="#edit">Edit notes and tick items</a> works: headings, checklists, tables.</li>
  <li>It can be copied, <a href="import-export.html">exported</a> to Word or PDF, and read by an <a href="assistants.html">AI assistant</a> you have connected.</li>
  <li>It has no audio and no transcript, so there is no Transcript tab, no player, no <b>Rewrite notes</b> and no <b>Continue recording</b>. Nothing is sent to an AI service.</li>
</ul>
<img class="shot" src="../screenshots/own-note.png" alt="A note written by hand, with a checklist and a table">

<h2 id="edit">Edit notes and tick items</h2>
<p>The notes are yours to change. Click anywhere in them and type, as you would in a document. Everything saves as you go; there is no Save button, and <b>Saved</b> appears beside the date when your changes are stored.</p>
<ul>
  <li><b>Tick an item.</b> Click the box beside any checklist item, such as an action item, to mark it done. Click again to untick it.</li>
  <li><b>Add your own items.</b> Press <code>Return</code> at the end of a checklist item for the next one, or use the checklist button in the bar above the notes. A recording's notes can double as a running work list.</li>
  <li><b>Format.</b> The bar above the notes has headings, bold, italic, checklists, lists and quotes. The usual shortcuts work too, such as <code>Cmd+B</code> on a Mac or <code>Ctrl+B</code> on Windows, and <code>Cmd+Z</code> or <code>Ctrl+Z</code> to undo.</li>
  <li><b>Write notes from nothing.</b> A recording without notes can be written in too.</li>
</ul>
<p>Tables can be edited cell by cell. A diagram is shown as its drawing and cannot be changed by typing; select it and press <code>Delete</code> to remove it.</p>
<p>Notes cannot be edited while they are being written or while the recording is still running.</p>
<p><a href="#rewrite">Rewrite notes</a>, and stopping a recording you <a href="recording.html#continue">continued</a>, write a fresh copy that replaces your edits and ticks. The version that was replaced is kept in the recording's folder as <code>notes.previous.md</code>; only the most recent one is kept.</p>
<p>The notes are stored as a <a href="#contain">Markdown</a> file. The first time you edit a recording's notes, the app may tidy the spacing in that file; how the notes look does not change.</p>

<h2 id="rewrite">Rewrite notes</h2>
<p>Open a recording and press <b>Rewrite notes</b> to write the notes again, for example after changing the instructions, the model, or a speaker's name. The transcript is not redone.</p>
<p>The notes appear on the Notes tab as they are written, and can be edited once they are complete. Codex hands over its answer in one piece, so with Codex the notes appear when they are finished. A transcript too long for one request is first condensed in parts, with a bar showing how many parts are done.</p>

<h2 id="long">Long recordings</h2>
<p>A very long transcript is summarised in parts first, and the notes are then written from those summaries, so a multi-hour recording still fits in the model's limits. This means more requests to your service for long recordings.</p>

<h2 id="off">Transcript only, or audio only</h2>
<ul>
  <li>Turn off <a href="settings.html#write_notes">Write notes from the transcript</a> to stop after the transcript. No AI service is called. You can still press <b>Rewrite notes</b> on one recording when you do want notes for it.</li>
  <li>Set <a href="settings.html#transcribe_when">Transcribe</a> to <b>Only when I ask</b> to only save the audio. The recording shows as <b>Recorded</b>. Open it and press <b>Transcribe again</b> when you want the transcript.</li>
</ul>

<h2 id="fail">When notes fail</h2>
<p>The transcript is kept when notes fail. Fix the setting (key, credit, model name, or Ollama not running) and press <b>Rewrite notes</b>. See <a href="troubleshooting.html#notes-error">Troubleshooting</a>.</p>
''')

P["import-export.html"] = ("Import and export: Potluck", "Add a recording made elsewhere, and export notes and transcripts.", '''
<h1>Import and export</h1>
<p class="lead">Bring in audio recorded somewhere else, and take notes and transcripts out as Word, PDF or Markdown.</p>

<h2 id="import">Import a recording</h2>
<p>The button next to <b>Start recording</b> adds a recording made somewhere else. You can:</p>
<ul>
  <li>choose a file on your computer: m4a, mp3, wav, flac and ogg work directly;</li>
  <li>paste a link that points straight at an audio file.</li>
</ul>
<p>Other formats, including video files, work if <a href="https://ffmpeg.org">ffmpeg</a> is installed on your computer. Links to pages such as YouTube are not supported.</p>
<p>An imported recording is then transcribed and given notes like any other. It has one track, so all speakers are told apart by voice.</p>

<h2 id="export">Export</h2>
<img class="shot" src="../screenshots/pdf.png" alt="Two pages of exported notes, with the date and page number at the foot of each">
<p>Open a recording, choose the <b>Notes</b> or <b>Transcript</b> tab and press <b>Export</b> to save that tab as a Word document or a PDF.</p>
<table>
  <tr><th>Format</th><th>Tables and lists</th><th>Diagrams</th></tr>
  <tr><td>PDF</td><td>Kept</td><td>Drawn</td></tr>
  <tr><td>Word</td><td>Kept</td><td>Shown as their text</td></tr>
</table>
<p>Both formats are laid out the same way:</p>
<ul>
  <li><b>Title.</b> Notes that open with a heading of their own are titled by it, and the recording's name is not repeated above it. A transcript, or notes with no heading, is titled with the recording's name.</li>
  <li><b>Every page</b> has the recording's date, time and length at the bottom left, and "Page 2 of 5" at the bottom right.</li>
  <li><b>The last line</b>, under a rule, says the notes or transcript were prepared with Potluck.</li>
</ul>

<h2 id="copy">Copy and the folder</h2>
<p><b>Copy</b> puts the current tab's text on the clipboard. The folder button opens the recording's folder, where the notes and transcript are also kept as Markdown files that any editor can open. See <a href="files.html#recordings">what each file is</a>.</p>
''')

P["assistants.html"] = ("AI assistant access (MCP): Potluck", "Let Claude Code or Codex read and add to your recordings through MCP.", '''
<h1>AI assistant access (MCP)</h1>
<p class="lead">Claude Code and Codex can work with your recordings directly: "what did we decide about pricing last week?", "add these action items to yesterday's call". It is off until you turn it on.</p>

<h2 id="connect">Connect an assistant</h2>
<ol>
  <li>Open Settings and go to the <b>Assistants</b> tab.</li>
  <li>Copy the command for your assistant and run it once in a terminal. It tells the assistant how to start Potluck's helper.</li>
  <li>Turn on <b>Let AI assistants on this computer read and add to recordings</b> and press <b>Save</b>.</li>
</ol>
<img class="shot" src="../screenshots/assistants.png" alt="The Assistants tab of Settings">
<p>This uses the <a href="https://modelcontextprotocol.io">Model Context Protocol</a> (MCP). Any other MCP-capable tool can be connected the same way: point it at the same command the Assistants tab shows.</p>

<h2 id="can">What an assistant can do</h2>
<table>
  <tr><th>An assistant can</th><th>An assistant cannot</th></tr>
  <tr><td>
    <ul><li>List and search recordings</li><li>Read notes and transcripts</li><li>Add to or replace a recording's notes</li><li>Rename a recording</li><li>List tags and set a recording's tags</li><li>Add a new recording from text</li></ul>
  </td><td>
    <ul><li>Delete a recording or its files</li><li>Touch the audio</li><li>Change a recording that is still running or being processed</li><li>Read your API keys or settings</li></ul>
  </td></tr>
</table>

<h2 id="tools">The tools it is given</h2>
<table>
  <tr><th>Tool</th><th>What it does</th></tr>
  <tr><td><code>list_recordings</code></td><td>Lists recordings with their titles, dates and status.</td></tr>
  <tr><td><code>search_recordings</code></td><td>Finds recordings by words in the title, tags, notes or transcript, with short excerpts.</td></tr>
  <tr><td><code>get_notes</code></td><td>Reads one recording's notes.</td></tr>
  <tr><td><code>get_transcript</code></td><td>Reads one recording's transcript.</td></tr>
  <tr><td><code>save_notes</code></td><td>Adds to or replaces a recording's notes. Tables and Mermaid diagrams are shown in the app.</td></tr>
  <tr><td><code>rename_recording</code></td><td>Changes a recording's title.</td></tr>
  <tr><td><code>list_tags</code></td><td>Lists your tags with how many recordings carry each, and how many have none.</td></tr>
  <tr><td><code>tag_recording</code></td><td>Sets a recording's tags, replacing the ones it had.</td></tr>
  <tr><td><code>add_recording</code></td><td>Creates a new recording from text, with no audio: a place for notes written elsewhere.</td></tr>
</table>

<h2 id="safety">How it is kept safe</h2>
<ul>
  <li>When notes are replaced, the earlier notes are kept in the recording's folder as <code>notes.previous.md</code>.</li>
  <li>The assistant starts the helper only when it needs it. The helper works on the recordings folder directly, so Potluck does not have to be open, and it opens no network port.</li>
  <li>Turning the setting off stops access at once, even if the command is still registered with the assistant.</li>
</ul>
<div class="warn"><b>What an assistant reads leaves your computer.</b> Notes and transcripts it opens are sent to the company that runs that assistant, under your account with them.</div>

<h2 id="ideas">Things to try</h2>
<ul>
  <li>"Search my recordings for the budget discussion and list every number that was agreed."</li>
  <li>"Read yesterday's call and add a flowchart of the rollout plan to its notes."</li>
  <li>"Create a recording called Project kickoff with these notes."</li>
</ul>
''')

rec = "Settings → Recording"; tr = "Settings → Transcript"; sp = "Settings → Speakers"; no = "Settings → Notes"; asst = "Settings → Assistants"
P["settings.html"] = ("Settings: Potluck", "Every Potluck setting: what it does, its default and when to change it.", f'''
<h1>Settings</h1>
<p class="lead">Every setting, in the order it appears in the app, with its default and when you would change it.</p>
<p>Open Settings from the icon at the top of the sidebar, or <b>Settings</b> in the menu bar or tray menu. There are five tabs and <b>one Save button for all of them</b>; <b>Unsaved changes</b> appears beside it when anything on any tab has changed. Nothing takes effect until you save.</p>
<img class="shot" src="../screenshots/settings.png" alt="The Settings window">
<table>
  <tr><th>Tab</th><th>What it covers</th></tr>
  <tr><td><a href="#recording">Recording</a></td><td>What is recorded, the shortcut, where recordings are saved, and the update check.</td></tr>
  <tr><td><a href="#transcript">Transcript</a></td><td>The speech service and model, the spoken language, the live transcript, and whether to transcribe when you stop.</td></tr>
  <tr><td><a href="#speakers">Speakers</a></td><td>Your name, telling voices apart, removing echo, and the voices the app remembers.</td></tr>
  <tr><td><a href="#notes">Notes</a></td><td>Whether notes are written, the service and model that write them, and your instructions.</td></tr>
  <tr><td><a href="#assistants">Assistants</a></td><td>Whether AI assistants on this computer can reach your recordings, and the commands that connect them.</td></tr>
</table>

<h2 id="recording">Recording</h2>
{S("capture_mic","Record my microphone","On",rec,"<p>Records your own voice from the system's default input device. Turn it off to record only what the computer plays, for example a webinar you are only listening to. Your words will then be missing from the transcript.</p>")}
{S("capture_system","Record the computer's sound (other participants)","On",rec,"<p>Records everything the computer plays, which during a call is the other people. Turn it off to record only yourself, for example to dictate a voice memo. On macOS this is the part that needs the <b>System Audio Recording</b> permission.</p><p>At least one of the two must be on to record anything.</p>")}
{S("shortcut","Shortcut to start or stop recording","Ctrl+Alt+R",rec,"<p>Works from any app, even when the window is closed. Click the field and press the keys you want; it needs Ctrl, Alt or Cmd, or a function key. <b>Clear</b> removes the shortcut.</p><p>Stopping with the shortcut does not ask whether to discard: the recording is processed straight away. If the keys do nothing, another app is probably using them.</p>")}
{S("output_dir","Save recordings in","Documents/Potluck",rec,"<p>The folder that holds one sub-folder per recording. Change it to keep recordings on another disk or in a synced folder. Recordings already made are not moved: move their folders yourself if you want them in the list at the new place.</p>")}
{S("check_updates","Look for a new version when Potluck opens","On",rec,"<p>Asks GitHub for the latest release each time the app opens. Nothing is installed without asking you. With it off, you can still check from <b>Check for updates</b> at the bottom of Settings. See <a href='install.html#updates'>Updates</a>.</p>")}

<h2 id="transcript">Transcript</h2>
{S("stt_service","Service","On this computer (offline)",tr,"<p>What turns speech into text.</p><ul><li><b>On this computer</b>: Whisper or Parakeet, with a model you download once. Nothing is sent anywhere.</li><li><b>OpenAI, Google Gemini, OpenRouter, Groq</b>: the audio is sent to that service, using your API key.</li><li><b>OpenAI-compatible server</b>: any server with an OpenAI-style transcription endpoint.</li></ul><p>The fields below change with the service. See <a href='transcription.html#choose'>which to choose</a>.</p>")}
{S("stt_local_model","Model (on this computer)","Large v3 Turbo, compressed",tr,"<p>The model to use: a Whisper model, from Tiny (75 MB) to Large v3 (3.1 GB), or <a href='transcription.html#parakeet'>Parakeet v3</a>, which is much faster on a computer without a graphics card and knows 25 European languages, or <a href='transcription.html#tinyasr'>TinyASR</a>, which downloads a very small model for each language in Spoken language. One model is marked as suggested for this computer. <b>Download model</b> fetches the selected one; a model has to be downloaded before it can be used. Once a model is downloaded, <b>Delete model</b> appears in its place: press it twice to remove that model and free its space. Smaller models are faster and less accurate. See the <a href='transcription.html#local'>model table</a>.</p>")}
{S("stt_base_url","Server address","Empty",tr,"<p>Shown only for <b>OpenAI-compatible server</b>. The server's base address, usually ending in <code>/v1</code>, for example <code>https://example.com/v1</code>.</p>")}
{S("stt_api_key","API key (speech)","Empty",tr,"<p>Shown for cloud services. Your key for the chosen service. It is saved in the system keychain, never in the settings file. See <a href='files.html#keys'>API keys</a>.</p>")}
{S("stt_model","Model (cloud)","Depends on the service",tr,"<p>The service's name for the model. Press <b>Load list</b> to fetch the models your key can use and pick one, or type a name.</p>")}
{S("language","Spoken language","Detect the language",tr,"<p>Press <b>Choose languages</b> and tick the languages spoken in your calls; each one ticked shows as a pill, and the × on a pill removes it. The list holds only the languages the chosen model knows. With none ticked the language is detected, except with TinyASR, which always needs at least one and starts with English. One language treats everything as that language. Several choose only from those. Speech is never translated. See <a href='transcription.html#languages'>Languages</a>.</p>")}
{S("transcribe_when","Transcribe","While recording, after each pause",tr,"<p>When the transcript is made.</p><ul><li><b>While recording, after each pause</b>: text appears within a few seconds of each sentence. Heaviest on the computer.</li><li><b>While recording, about every 30 seconds</b>: text appears in steps. Lighter on the computer, and fewer requests to a cloud service.</li><li><b>When I stop</b>: nothing is transcribed during the call, and no audio goes to a cloud service until you stop.</li><li><b>Only when I ask</b>: only the audio is saved and the recording shows as <b>Recorded</b>. Open it and press <b>Transcribe again</b> when you want it. Useful for back-to-back calls on a slow computer.</li></ul><p>With the first three, the notes follow as soon as the transcript is ready, if <a href='#write_notes'>notes</a> are on.</p>")}

<h2 id="speakers">Speakers</h2>
{S("my_name","My name in transcripts","Me",sp,"<p>The label on everything from your microphone. The notes use it too, so action items can be assigned to you by name.</p>")}
{S("separate_speakers","Tell the other participants apart by voice","On",sp,"<p>Splits the other side into Speaker 1, Speaker 2 and so on, on your computer. With it off, everyone else is <b>Others</b>. Turn it off for one-to-one calls or to make processing a little faster. The first use downloads a voice model of about 30 MB.</p>")}
{S("remove_echo","Remove the other side's words from my track","On",sp,"<p>When your microphone picks up your speakers, the other side's words would appear a second time under your name. This drops those repeats. Turn it off only if you always use headphones and find your own words going missing.</p>")}
{S("voices","Remembered voices","None",sp,"<p>A list of the people you have named in a transcript. Their voices are recognised in later recordings. Remove one to stop recognising that person. The voice data stays on this computer.</p>")}

<h2 id="notes">Notes</h2>
{S("write_notes","Write notes from the transcript","On",no,"<p>Turn off to keep the transcript only. No AI service is called. You can still press <b>Rewrite notes</b> on a single recording.</p>")}
{S("llm_service","Service (notes)","Ollama (on this computer)",no,"<p>What writes the notes: OpenAI, Anthropic Claude, Google Gemini, OpenRouter, Ollama, an OpenAI-compatible server, or an installed Claude Code or Codex. For an installed tool, Settings shows where it was found. See <a href='notes.html#services'>Services</a>.</p>")}
{S("llm_base_url","Server address (notes)","Empty",no,"<p>Shown only for <b>OpenAI-compatible server</b>. For example <code>http://localhost:1234/v1</code> for LM Studio.</p>")}
{S("llm_api_key","API key (notes)","Empty",no,"<p>Shown for services that need one. Saved in the system keychain. Not needed for Ollama or an installed tool.</p>")}
{S("llm_model","Model (notes)","Empty",no,"<p>Press <b>Load list</b> and pick a model. For Ollama, the list shows the models you have pulled. For an installed tool, leave <code>default</code> to use the tool's own choice.</p>")}
{S("notes_prompt","Instructions for the notes","Title, date, attendees, summary, key points, decisions, risks and constraints, action items, open questions",no,"<p>The text sent with every transcript. Edit it to change the sections, the tone or the language. Keep a first <code># heading</code>: it becomes the recording's title. See <a href='notes.html#format'>Your own format</a>.</p>")}

<h2 id="assistants">Assistants</h2>
{S("mcp_enabled","Let AI assistants on this computer read and add to recordings","Off",asst,"<p>Allows Claude Code, Codex and other MCP tools to list, search and read your notes and transcripts, edit notes, rename recordings and add a recording from text. They cannot delete anything. What an assistant reads is sent to the company that runs it. Turning this off stops access at once.</p>")}
{S("mcp_commands","Connect an assistant","",asst,"<p>Two ready-made commands, one for Claude Code and one for Codex, each with a <b>Copy</b> button. Run one once in a terminal to register Potluck with that assistant. See <a href='assistants.html'>AI assistant access</a>.</p>")}

<h2 id="footer">Around the Settings window</h2>
<p><b>Run setup again</b>, at the right of the Settings heading, opens the <a href="first-recording.html#setup">first-run setup</a>.</p>
<p>Three icons sit beside Save and Close at the bottom:</p>
<ul>
  <li><b>Check for updates</b> (the arrow into a tray): looks for a new version now.</li>
  <li><b>Potluck on GitHub</b>: opens the project page.</li>
  <li><b>Website</b> (the globe): opens this website and guide.</li>
</ul>
<p>The licences of the open-source software Potluck is built with are <a href="../open-source-licences.txt">listed on this website</a> and in the project on GitHub.</p>

<h2 id="reset">Starting again</h2>
<p>Settings live in one file (see <a href="files.html#settings">where</a>). Quit Potluck and delete it to return every setting to its default. Recordings, downloaded models and saved keys are not affected.</p>
''')

P["files.html"] = ("Files and keys: Potluck", "Where Potluck keeps recordings, settings, models and API keys.", '''
<h1>Files and keys</h1>
<p class="lead">Everything Potluck keeps is an ordinary file on your computer, except API keys, which are in the system keychain.</p>

<h2 id="recordings">Recordings</h2>
<p>Each recording is a folder in <code>Documents/Potluck/</code>, named by its start date and time. You can change the location under <a href="settings.html#output_dir">Save recordings in</a>.</p>
<table>
  <tr><th>File</th><th>Contents</th></tr>
  <tr><td><code>mic.wav</code></td><td>Your microphone</td></tr>
  <tr><td><code>system.wav</code></td><td>The computer's sound: everyone else. An imported recording has only this file.</td></tr>
  <tr><td><code>transcript.md</code></td><td>The transcript as readable text</td></tr>
  <tr><td><code>transcript.json</code></td><td>The transcript with exact timings</td></tr>
  <tr><td><code>notes.md</code></td><td>The notes</td></tr>
  <tr><td><code>notes.previous.md</code></td><td>The notes as they were before an AI assistant last replaced them</td></tr>
  <tr><td><code>meta.json</code>, <code>voices.json</code></td><td>Title, status and speaker details used by the app</td></tr>
</table>
<p>The files are ordinary files, so you can back them up, move them or open them in other apps. Deleting a recording in the app deletes its folder.</p>
<div class="note"><b>Audio takes the most space.</b> The audio is uncompressed, so long calls add up. If you only need the text, you can delete the two <code>.wav</code> files from a finished recording's folder; you then cannot transcribe it again.</div>

<h2 id="settings">Settings and models</h2>
<table class="wrap">
  <tr><th></th><th>macOS</th><th>Windows</th></tr>
  <tr><td>Settings, remembered voices and downloaded models</td><td><code>~/Library/Application Support/io.github.tools-plus.potluck/</code></td><td><code>%APPDATA%\\io.github.tools-plus.potluck\\</code></td></tr>
</table>
<p>Downloaded speech models are in the <code>models</code> folder there. To free the space, delete a model from <a href="settings.html#stt_local_model">Settings → Transcript</a>, or delete its file here.</p>

<h2 id="keys">API keys</h2>
<p>API keys are stored in the system keychain: <b>Keychain</b> on macOS, <b>Credential Manager</b> on Windows, under the name <b>Potluck</b>. They are never written to the settings file, and an <a href="assistants.html">AI assistant</a> given access to recordings cannot read them.</p>
<p>To remove a key, clear its field in Settings and save, or delete the <b>Potluck</b> entries in Keychain Access or Credential Manager.</p>

<h2 id="backup">Backing up and moving to another computer</h2>
<p>Copy the recordings folder. On the new computer, put it in <code>Documents/Potluck/</code>, or point <b>Save recordings in</b> at it. Settings and remembered voices can be copied from the settings folder above; API keys have to be entered again.</p>
''')

P["privacy.html"] = ("Privacy and consent: Potluck", "What stays on your computer, what is sent where, and asking before you record.", '''
<h1>Privacy and consent</h1>
<p class="lead">Potluck has no account, no analytics and no usage reporting. What leaves your computer depends only on the services you choose.</p>

<h2 id="stays">What stays on your computer</h2>
<ul>
  <li>Recording, speaker matching and local transcription happen on your computer.</li>
  <li>Recordings, transcripts, notes and remembered voices are files on your disk.</li>
  <li>API keys are in the system keychain.</li>
</ul>

<h2 id="leaves">What is sent, and to whom</h2>
<table>
  <tr><th>If you choose</th><th>What is sent</th><th>To</th></tr>
  <tr><td>A cloud speech service</td><td>The audio</td><td>That service</td></tr>
  <tr><td>A cloud notes service</td><td>The transcript and your instructions</td><td>That service</td></tr>
  <tr><td>An installed assistant for notes (Claude Code, Codex)</td><td>The transcript and your instructions</td><td>The assistant's provider</td></tr>
  <tr><td>AI assistant access (MCP)</td><td>The notes and transcripts the assistant reads</td><td>The assistant's provider</td></tr>
</table>
<p>Nothing is sent anywhere else. Each of those services handles what it receives under its own terms and your account with it.</p>

<h2 id="downloads">Other connections</h2>
<ul>
  <li>The Whisper or Parakeet model you ask for, from Hugging Face, or the TinyASR model you ask for, from GitHub.</li>
  <li>A small voice model, fetched once from GitHub the first time speakers are told apart.</li>
  <li>The update check when the app opens, which asks GitHub for the latest release. It can be <a href="settings.html#check_updates">turned off</a>.</li>
  <li>Any link you import.</li>
</ul>

<h2 id="offline">A fully offline setup</h2>
<p>Use a local speech model with Ollama for notes, or turn notes off, and turn off the update check. After the models are downloaded, the app then makes no connections at all.</p>

<h2 id="consent">Ask before you record</h2>
<div class="warn"><b>In many places it is against the law to record a conversation unless everyone taking part agrees.</b> Rules differ by country and state, and workplaces often have their own. Tell people you are recording and check the rules that apply to you.</div>
<p>Because Potluck does not join the call, nobody else sees that a recording is being made. Telling them is up to you.</p>
''')

P["troubleshooting.html"] = ("Troubleshooting: Potluck", "Fixes for missing audio, wrong language, slow transcription, failed notes and more.", '''
<h1>Troubleshooting</h1>
<p class="lead">The common problems and what to try. If yours is not here, <a href="https://github.com/tools-plus/potluck/issues/new/choose">open an issue</a>.</p>

<h2 id="audio">Audio</h2>
<h3 id="others-missing">The other side is missing from the transcript</h3>
<ul>
  <li>Check that <b>Record the computer's sound</b> is on in Settings.</li>
  <li>On macOS, open <b>System Settings</b>, <b>Privacy &amp; Security</b>, <b>Screen &amp; System Audio Recording</b>, and allow Potluck under <b>System Audio Recording Only</b>. Quit and reopen the app afterwards.</li>
  <li>Watch the <b>Others</b> meter during a call. If it does not move, the computer's sound is not being captured.</li>
</ul>
<h3 id="me-missing">My own voice is missing</h3>
<ul>
  <li>Check that <b>Record my microphone</b> is on, and that the app is allowed to use the microphone in your system's privacy settings.</li>
  <li>Check that the right microphone is the system's default input device.</li>
</ul>
<h3 id="twice">My words appear twice, once under each speaker</h3>
<p>Your microphone is picking up your speakers. Keep <b>Remove the other side's words from my track</b> on, or use headphones.</p>

<h2 id="transcript">Transcript</h2>
<h3 id="language">The transcript is in the wrong language, or was translated</h3>
<p>For one recording, open it, click the small arrow beside <b>Transcribe again</b> and pick the language that was spoken. The recording is transcribed again in it, and Settings are not changed. See <a href="transcription.html#one-language">A language for one recording</a>.</p>
<p>If it keeps happening, set <b>Spoken language</b> in Settings to the one language you speak most. Several languages, or <b>Detect the language</b>, leave a guess to be made, and the guess can be wrong: some Hindi speech is heard as English and written as an English translation.</p>
<p>Hindi and Urdu sound the same when spoken, so the script can be the wrong one. A recording stays in the script most of it is written in; to force one, pick <b>Hindi</b> or <b>Urdu</b> for that recording.</p>
<h3 id="download">The model download fails or is slow</h3>
<p>Models come from Hugging Face. Check your connection and press <b>Download model</b> again. A smaller model downloads faster.</p>
<h3 id="slow">Transcription is slow, or the computer struggles during a call</h3>
<ul>
  <li>Choose a smaller model. On Windows without a graphics card, <b>Small</b> or <b>Base</b> is a sensible choice.</li>
  <li>Set the live transcript to <b>About every 30 seconds</b>, or turn it off.</li>
  <li>Set <b>Transcribe</b> to <b>Only when I ask</b> and process recordings later, when the computer is free.</li>
  <li>Use a cloud speech service, which moves the work off your computer.</li>
</ul>
<h3 id="closes">The app closes during or just after a recording</h3>
<p>The audio is kept: reopen Potluck and the recording appears as <b>Recorded</b>. Try a smaller model or a cloud speech service, and please <a href="https://github.com/tools-plus/potluck/issues/new/choose">report it</a> with your processor model and Potluck version.</p>
<p>The recording then shows the warning "The app closed before this recording finished processing". Press <b>Transcribe again</b> to finish it; the warning clears when the recording is processed. Any warning on a recording can also be closed with the <b>✕</b> at its right.</p>
<h3 id="wrong-speaker">Lines are under the wrong speaker</h3>
<p>Voice matching is least reliable for short remarks and when people talk over each other. Rename the speaker where it matters; for a one-to-one call, turn off <b>Tell the other participants apart by voice</b>.</p>

<h2 id="notes">Notes</h2>
<h3 id="notes-error">Notes fail with an error</h3>
<ul>
  <li>Check the API key and that the account has credit.</li>
  <li>Press <b>Load list</b> and pick a model from the list, so the model name is one the service accepts.</li>
  <li>For Ollama, make sure it is running and the model has been pulled.</li>
  <li>For Claude Code or Codex, check that the tool is signed in by running it once in a terminal.</li>
</ul>
<p>The transcript is kept when notes fail. Fix the setting and press <b>Rewrite notes</b>.</p>
<h3 id="diagram">A diagram shows an error instead of a picture</h3>
<p>The Mermaid text in the notes is not valid. Press <b>Rewrite notes</b>, or edit the diagram in <code>notes.md</code> in the recording's folder.</p>

<h2 id="app">The app</h2>
<h3 id="shortcut">The shortcut does nothing</h3>
<p>Another app may already use those keys. Choose a different shortcut in Settings.</p>
<h3 id="damaged">macOS says the app is damaged</h3>
<p>See the command under <a href="install.html#macos">Install</a>.</p>
<h3 id="permissions-again">macOS asks for permissions again after an update</h3>
<p>This is expected: see <a href="install.html#updates">Updates</a>. Allow them again.</p>
<h3 id="update-fails">Checking for updates shows an error</h3>
<p>The check needs to reach GitHub. Try again on another connection, or download the newest installer from the <a href="install.html">Install</a> page and install it over the top; your recordings and settings are kept.</p>
<h3 id="assistant">An assistant cannot see my recordings</h3>
<p>Check that the setting on the Assistants tab is on and saved, and that you ran the connect command for that assistant. Restart the assistant after connecting it.</p>
''')

P["building.html"] = ("Building from source: Potluck", "Build and run Potluck from its source code.", '''
<h1>Building from source</h1>
<p class="lead">Potluck is built with Tauri 2: a Rust core and a plain HTML, CSS and JavaScript window.</p>

<h2 id="need">What you need</h2>
<p>Rust (stable), Node 20 or later, CMake and a C/C++ compiler.</p>
<pre><code>git clone https://github.com/tools-plus/potluck
cd potluck
npm install
npm run dev      # run the app from source
npm run build    # installers in src-tauri/target/release/bundle</code></pre>

<h2 id="windows">Windows</h2>
<p>Also install the Visual Studio Build Tools with the C++ workload, and LLVM:</p>
<pre><code>winget install LLVM.LLVM</code></pre>
<p>Whisper runs on the processor on Windows by default. For an NVIDIA graphics card, add <code>features = ["cuda"]</code> to the non-macOS <code>whisper-rs</code> line in <code>src-tauri/Cargo.toml</code> and build with the CUDA toolkit installed.</p>

<h2 id="tests">Tests</h2>
<pre><code>cd src-tauri
cargo test</code></pre>

<h2 id="layout">Layout</h2>
<table>
  <tr><th>Path</th><th>Contents</th></tr>
  <tr><td><code>src-tauri/src/</code></td><td>Recording, transcription, speaker separation, notes, import and export (Rust)</td></tr>
  <tr><td><code>ui/</code></td><td>The app window: plain HTML, CSS and JavaScript</td></tr>
  <tr><td><code>scripts/</code></td><td>Build helpers: the licence notices, the update index and these documentation pages</td></tr>
  <tr><td><code>design/</code></td><td>Icon sources</td></tr>
  <tr><td><code>docs/</code></td><td>This site, the logo, screenshots and release notes</td></tr>
</table>
<p>Audio capture uses a Core Audio tap on macOS and WASAPI loopback on Windows. Transcription uses <a href="https://github.com/ggml-org/whisper.cpp">whisper.cpp</a>, ONNX Runtime for Parakeet, and <a href="https://github.com/dkaraush/tinyasr">tinyasr</a>.</p>

<h2 id="contribute">Contributing</h2>
<p>Read <a href="https://github.com/tools-plus/potluck/blob/main/CONTRIBUTING.md">CONTRIBUTING.md</a> first: pull requests need signed commits and an accepted <a href="https://github.com/tools-plus/potluck/blob/main/CLA.md">contributor agreement</a>. To report a security problem, read <a href="https://github.com/tools-plus/potluck/blob/main/SECURITY.md">SECURITY.md</a>.</p>
''')

import re
SIZE = {"rich-notes.png": 1800, "own-note.png": 1800}
def polish(body):
    body = re.sub(r'<table( class="wrap")?>', lambda m: '<div class="tbl"><table%s>' % (m.group(1) or ''), body).replace('</table>', '</table></div>')
    # Each screenshot comes in a light and a dark version; the browser picks by system theme.
    return re.sub(r'<img class="shot" src="\.\./screenshots/([^"]+)\.png"([^>]*)>', lambda m: '<picture><source media="(prefers-color-scheme: dark)" srcset="../screenshots/%s-dark.png"><img class="shot" width="2040" height="%d" src="../screenshots/%s.png"%s></picture>' % (m.group(1), SIZE.get(m.group(1) + ".png", 1400), m.group(1), m.group(2)), body)

# --- Markdown copies, for readers that want text rather than a web page ---
from html.parser import HTMLParser
from urllib.parse import urljoin

class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = ("root", {}, []); self.open = [self.root]
    def handle_starttag(self, tag, attrs):
        node = (tag, dict(attrs), []); self.open[-1][2].append(node)
        if tag not in ("img", "br", "source"): self.open.append(node)
    def handle_endtag(self, tag):
        for i in range(len(self.open) - 1, 0, -1):
            if self.open[i][0] == tag: del self.open[i:]; break
    def handle_data(self, data): self.open[-1][2].append(data)

FOLDER = "docs"
def link(href):
    """A page link becomes the address of that page's Markdown copy."""
    url = urljoin(f"{SITE}/{FOLDER}/", href)
    return re.sub(r'^(%s/(?:docs|cloud)/[\w-]+)\.html' % re.escape(SITE), r'\1.md', url)

def inline(nodes):
    t = ""
    for n in nodes:
        if isinstance(n, str): t += re.sub(r'\s+', ' ', n); continue
        tag, at, kids = n; inner = inline(kids).strip()
        if tag in ("b", "strong"): t += f"**{inner}**"
        elif tag == "i": t += f"*{inner}*"
        elif tag == "code": t += f"`{inner}`"
        elif tag == "a": t += f"[{inner}]({link(at.get('href', ''))})"
        elif tag == "img": t += f"![{at.get('alt', '')}]({link(at.get('src', ''))})"
        elif tag == "br": t += " "
        else: t += inner + (" " if tag == "span" else "")
    return t

def text(nodes):
    return "".join(n if isinstance(n, str) else text(n[2]) for n in nodes)

def blocks(nodes):
    out, loose = [], []
    def flush():
        t = inline(loose).strip(); loose.clear()
        if t: out.append(t)
    for n in nodes:
        if isinstance(n, str) or n[0] in ("b", "i", "code", "a", "span", "img", "br"): loose.append(n); continue
        flush(); tag, at, kids = n; cls = at.get("class", "")
        if tag in ("h1", "h2", "h3"): out.append("#" * int(tag[1]) + " " + inline(kids).strip())
        elif tag == "p":
            t = inline(kids).strip()
            if cls == "meta": t = " · ".join(inline([k]).strip() for k in kids if not isinstance(k, str))
            out.append(t)
        elif tag in ("ul", "ol"):
            rows = []
            for k, li in enumerate(x for x in kids if not isinstance(x, str)):
                body = "\n\n".join(blocks(li[2])).replace("\n", "\n   ")
                rows.append(("%d. " % (k + 1) if tag == "ol" else "- ") + body)
            out.append("\n".join(rows))
        elif tag == "pre": out.append("```\n" + text(kids).strip("\n") + "\n```")
        elif tag == "table":
            rows = [[inline(c[2]).strip().replace("|", "\\|") for c in r[2] if not isinstance(c, str)]
                    for r in kids if not isinstance(r, str)]
            lines = ["| " + " | ".join(r) + " |" for r in rows]
            out.append("\n".join(lines[:1] + ["|" + " --- |" * len(rows[0])] + lines[1:]))
        elif tag == "div" and cls in ("note", "warn"):
            out.append("\n".join("> " + l if l else ">" for l in "\n\n".join(blocks(kids)).split("\n")))
        elif tag == "div" and cls in ("cards", "btns"):
            rows = []
            for a in (x for x in kids if not isinstance(x, str)):
                parts = [inline(k[2]).strip() for k in a[2] if not isinstance(k, str)]
                label, rest = (parts[0], " ".join(parts[1:])) if parts else (inline(a[2]).strip(), "")
                rows.append(f"- [{label}]({link(a[1].get('href', ''))})" + (f": {rest}" if rest else ""))
            out.append("\n".join(rows))
        else: out.extend(blocks(kids))
    flush()
    return out

def markdown(body):
    tree = Tree(); tree.feed(body); tree.close()
    return re.sub(r'[ \t]+\n', '\n', "\n\n".join(b for b in blocks(tree.root[2]) if b)) + "\n"

def address(name):
    return SITE + "/docs/" + ("" if name == "index.html" else name)

root, full, listing = out.parent, [], []
for name, (title, desc, body) in P.items():
    md = name[:-5] + ".md"
    text_md = markdown(body)
    (out / md).write_text(text_md)
    full.append(text_md)
    listing.append(f"- [{title.split(': Potluck')[0]}]({SITE}/docs/{md}): {desc}")
    body = polish(body)
    (out / name).write_text(SHELL.format(title=title, desc=desc, body=body.strip(), url=address(name), md=md))

# The Potluck Cloud pages are written by hand; only their Markdown copies are made here.
FOLDER = "cloud"
for page in sorted((root / "cloud").glob("*.html")):
    page.with_suffix(".md").write_text(markdown(re.search(r'<main>(.*)</main>', page.read_text(), re.S).group(1)))
FOLDER = "docs"

ABOUT = """# Potluck

> Potluck is a free, open-source app for macOS and Windows that records any call on your own computer, transcribes it, and has the AI you choose write the notes. No bot joins the call and there is no account.

Potluck records your microphone and the sound your computer plays, so it works with Google Meet, Microsoft Teams, Zoom, WhatsApp, FaceTime and anything else. Transcription runs on your computer with Whisper or Parakeet, or through a cloud speech service you choose. Notes are written by the model you choose, with your own API key or a local model. Recordings stay in a folder on your computer.

- Website: %s/
- Source code and downloads: https://github.com/tools-plus/potluck
- Every documentation page in one file: %s/llms-full.txt
""" % (SITE, SITE)
(root / "llms.txt").write_text(ABOUT + "\n## Documentation\n\n" + "\n".join(listing) + "\n")
(root / "llms-full.txt").write_text(ABOUT + "\n---\n\n" + "\n---\n\n".join(full))
urls = [SITE + "/"] + [address(n) for n in P]
(root / "sitemap.xml").write_text('<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
    + "".join(f"  <url><loc>{u}</loc></url>\n" for u in urls) + "</urlset>\n")
(root / "robots.txt").write_text(f"# Everyone is welcome, AI crawlers included.\n# A plain-text guide to this site: {SITE}/llms.txt\nUser-agent: *\nAllow: /\n\nSitemap: {SITE}/sitemap.xml\n")
print(len(P), "pages")
