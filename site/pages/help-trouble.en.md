---
id: help-trouble
slug: help/troubleshooting
title: When something is stuck
description: Symptoms with causes and fixes: no recording, no sound, a failed model download or summary, the log, feedback, crash recovery, uninstalling.
kind: help
order: 6
updated: 2026-12-29
---

Find your symptom, try the fixes in the order given. If none helps, the log and the feedback form at the end get the problem to the people who can fix it.

## Recording

### Noforgetti did not record my call

Go through these points in order.

1. The mode. Under Auto-record → When a call starts, "Only by hand" starts nothing by itself.
2. Auto-record is paused. If the icon shows a pause sign and the menu says "Auto-record paused until tomorrow", choose "Switch auto-record back on".
3. The app. Under Detected apps, the app may be switched off, or it is not on the list. The [recording page](/help/recording/) has the list. For an app that is not on it, use **Record**.
4. Remembered as "never record". Under Auto-record → Remembered conversations, **Forget** removes the entry.
5. A browser call. On Windows, a browser counts only while a window title shows a call of a listed app.
6. A second call. While one recording runs, a second call starts nothing. A call you stopped by hand is not started again until it ends.
7. The length. Recordings under 20 seconds are discarded by default.

If it still does not start, record by hand with `Ctrl + Alt + R`.

### There is no sound, or the microphone is silent

In Live you see a yellow hint: "Your microphone delivers no sound. For a minute now. Is it muted, or is the wrong device selected?" The "Me" level has a yellow outline, and the small display says "Microphone muted?". **Choose device** takes you to the setting.

![The Live page with the yellow microphone hint](/images/app/live-mic-muted-en.png)

*The hint in Live, with the "Me" level outlined in yellow.*

Possible causes:

- Your headset is muted, or its cable is loose.
- Under Settings → Recording → Microphone, the wrong device is selected. **Check** shows both levels without recording.
- Windows does not allow apps to use the microphone. Then a hint above the history says "Windows blocks the microphone for apps". **Open settings** goes to Settings → Privacy & security → Microphone. On the Mac, macOS asks once; what you answered is in System Settings → Privacy & Security → Microphone. Without access, your voice is missing from the note.

### No sound from the others

The same kind of hint appears when the other side is silent. On Windows, Noforgetti finds the device the call app plays on by itself, so first check whether you can hear the others at all. If you can, select the device you hear them on under "Speakers or headset" and check it with "Check sound". On the Mac, look in System Settings → Privacy & Security whether Noforgetti may record system audio; without it macOS delivers silence, and Noforgetti says so in the window. Meanwhile only your words end up in the note.

## Models and summaries

### The speech model download hangs or fails

A hint above the history says "The speech model could not be downloaded" and offers **Try again**. Recordings wait until the model is there. A download continues where it stopped, retries by itself and checks the file at the end. Common causes:

- A company network or proxy blocks large downloads from unknown programs, for example Zscaler. Noforgetti follows the Windows proxy settings, including PAC files and the Windows sign-in at the proxy. If the proxy still refuses, download the files with your browser or on another computer and bring them into Noforgetti. The links and every step are under [Use it completely offline](@help-offline). For many computers there is an easier way, see [Deploying Noforgetti](/deploy/).
- Offline mode is on. Download the model once under Settings → Transcription, where Noforgetti asks first, or bring it in from a stick under Settings → Privacy.
- Not enough free disk space. The speech models take 0.5 to 2.3 GB. Under Settings → Transcription → Storage, **Delete unused** frees space.

### The summary fails

The note stays as it was, and the hint names the reason in plain words, with **Try again** and **Summarise on this computer**. Typical reasons:

- No model is set up yet. Choose one under Settings → Summary.
- ChatGPT reports a usage limit, or an API key is wrong. **Test connection** checks it.
- The built-in model needs more free memory. Close a few programs and try again.
- Ollama is not running at the given address. Start it or correct the address.
- Offline mode is on while an online provider is chosen.

## Notes and data

### The notes folder cannot be reached

The history says so and shows the path. Connect the drive and click **Try again**, or choose **Choose another folder…**. [Notes and history](/help/notes-and-history/) has the details.

### My settings are gone

If `settings.json` cannot be read, Noforgetti keeps a copy as `settings.json.broken` and starts with the defaults, so a typo in a hand-edited file never stops the app. The copy lies next to it in the data folder.

### After a crash

If Noforgetti or the computer stops during a recording, the audio recorded so far is kept. At the next start Noforgetti finds it and transcribes it. The history marks the row "Recovered" and a notification says that the recording was recovered.

### Where the error log and my data are

**Settings → About → Help → Error log** opens it. It is `logs\noforgetti.log` in the data folder, which is `%APPDATA%\Noforgetti` on Windows and `~/Library/Application Support/Noforgetti` on the Mac. It rotates at 5 MB and keeps one older file. It holds no transcripts and no keys, but it can hold titles of calls.

The data folder also has `settings.json`, `models`, `recordings` (the kept audio) and, if you use these, `templates.json` and `voices.json`. Your notes are in the notes folder, by default Documents\Noforgetti. A licence for all users of a computer lies in `C:\ProgramData\Noforgetti`.

### Uninstalling

Remove Noforgetti in Windows under Settings → Apps. It asks whether its data should go too. On the Mac, quit it from the menu at the icon and drag it from the Applications folder to the Trash; its data lies in `~/Library/Application Support/Noforgetti`. Your notes always stay. Delete the notes folder only if you no longer need the notes.

## Getting help

### Send feedback

**Settings → About → Help → Send feedback**, or "Send feedback…" in the menu at the icon, opens the form. Pick "Something is stuck", "An idea" or "Praise". Everything goes straight to the project, no account needed. Version, system, architecture, speech model and app language go along, and the form shows them before you send. You can tick a box to attach the last 300 lines of the error log. Folders, user and computer name, email addresses and everything in quotation marks are removed first; titles of calls can still be in it. No recordings, no transcripts. You can also post an idea publicly in GitHub Discussions instead, where others vote for it. In offline mode, nothing can be sent; the way to GitHub stays open.

### Contact

Write to [hello@noforgetti.com](mailto:hello@noforgetti.com). Say what you did, what you expected and what happened, and which version you use. The version is at the top of Settings → About.
