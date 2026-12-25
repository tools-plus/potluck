# Accessibility

We want Potluck to be usable by as many people as possible. This page says honestly where it stands today.

## Where it stands

Potluck has **not yet had an accessibility audit**, and it has not been tested with a screen reader. Treat the points below as what the design aims for, not as verified claims.

- **Appearance.** The app follows your system's light or dark appearance.
- **Keyboard.** A system-wide shortcut starts and stops a recording without opening the window. Buttons, tabs and form fields in the window are standard controls and can be reached with the Tab key.
- **Text.** Notes and transcripts are ordinary text: they can be selected, copied, and exported to Word or PDF for use in other tools.
- **Recording indicator.** A recording is shown by a red dot on the menu bar or tray icon and by a timer in the window, so it does not rely on colour alone.

## Known limitations

- Screen reader support (VoiceOver, Narrator, NVDA) is untested. Some icon-only buttons may not be announced well.
- Diagrams in notes are drawn as pictures without a text description. The text they were drawn from is in the notes file.
- The live transcript updates often, which may be noisy with a screen reader.
- There is no setting inside the app for text size or contrast.

## Supported systems

macOS 14.6 or later on Apple Silicon, and 64-bit Windows 10 or 11.

## Reporting a barrier

If something in Potluck is hard or impossible for you to use, please [open an issue](https://github.com/tools-plus/potluck/issues/new/choose) and say what you were trying to do, what got in the way, and the assistive technology you use, if any. Accessibility problems are treated as bugs.
