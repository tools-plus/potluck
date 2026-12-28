# Install and update

Potluck runs on Apple Silicon Macs and on 64-bit Windows. The buttons below download the newest installer directly.

- [Download for macOS](https://github.com/tools-plus/potluck/releases/latest)
- [Download for Windows](https://github.com/tools-plus/potluck/releases/latest)

Latest version: see the release page . All files, including the Windows `.msi`, are on the [release page](https://github.com/tools-plus/potluck/releases/latest).

## macOS

Needs an Apple Silicon Mac (M1 or later) with macOS 14.6 or later.

1. Open the `.dmg` and drag **Potluck** to **Applications**.
2. Open the app. A wave icon appears in the menu bar.
3. The first time you record, macOS asks for two permissions. Allow both:

   - **Microphone**, to record your voice;
   - **System Audio Recording**, to record the other side of the call.

> **The app is not signed with an Apple developer certificate.** If macOS says the app is damaged or cannot be opened, run this once in Terminal, then open the app again:
>
> ```
> xattr -dr com.apple.quarantine "/Applications/Potluck.app"
> ```

To change a permission later, open **System Settings**, **Privacy & Security**. The microphone is under **Microphone**; the computer's sound is under **Screen & System Audio Recording**, in the **System Audio Recording Only** list. Quit and reopen Potluck after changing either.

## Windows

Needs Windows 10 or 11, 64-bit.

1. Run the `-setup.exe` installer, or the `.msi` if you prefer.
2. If SmartScreen shows a warning, choose **More info**, then **Run anyway**. The installer is not signed with a publisher certificate.
3. Open the app. Its icon appears in the system tray.

## Updates

When Potluck opens it asks GitHub whether a newer version has been released. If one has, it shows the version and what changed, and offers **Update and restart**. Nothing is installed unless you choose that.

- **Check by hand:** **Help → Check for Updates…** on macOS, or the **Check for updates** icon at the bottom of Settings on either system.
- **Signed:** each update is signed, and the app refuses one whose signature does not match the project's key.
- **Never mid-recording:** an update is not installed while a recording is running or being transcribed.
- **Turn the check off:** [Look for a new version when Potluck opens](https://potluck.mguptahub.com/docs/settings.md#check_updates).

> **macOS may ask for permissions again after an update.** Because the app has no Apple developer certificate, macOS can treat each new version as a different app and ask again for Microphone and System Audio Recording.

## Removing Potluck

Quit the app from its menu bar or tray menu, then delete it from Applications on macOS, or uninstall it from **Settings → Apps** on Windows. Your recordings, settings, downloaded models and saved keys are separate and stay where they are; [Files and keys](https://potluck.mguptahub.com/docs/files.md) lists each place if you want to remove them too.
