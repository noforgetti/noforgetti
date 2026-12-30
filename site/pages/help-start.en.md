---
id: help-start
slug: help/getting-started
title: Getting started with Noforgetti
description: Download, the first start in five steps, the permissions for the microphone, the icon next to the clock and all keyboard shortcuts.
kind: help
order: 1
updated: 2026-12-30
---

Noforgetti runs on {{os}}. {{getStart}} On the Mac, drag Noforgetti from the window that opens into the Applications folder and start it there; opened from anywhere else, it offers to move itself. It runs per user and needs no administrator rights, no service and no driver. As long as the program is not code-signed, Windows SmartScreen may warn about an unknown publisher on the first start. **More info**, then **Run anyway** starts it.

## Where the icon is

After the start Noforgetti waits as an icon next to the clock. Windows may hide it behind the arrow `^`. Click the arrow and drag the icon down to the taskbar, so you always see whether a recording is running. On the Mac the icon sits in the menu bar at the top.

A left click on the icon brings the window forward. A right click opens the menu at the icon. On the Mac every click opens the menu.

![The menu at the icon when nothing is running](/images/app/tray-menu-en.png)

*The menu at the icon with "Start recording", "Open Noforgetti", "Pause auto-record" and "Quit Noforgetti".*

Closing the window does not quit Noforgetti. The first time you close it, a notification says that it keeps running. To quit it, use **Quit Noforgetti** in the menu at the icon.

## The first start, step by step

The window shows only the current step. At the bottom you see how far the speech model has been downloaded. The download begins with **Let's go**. If you quit in the middle, the next start continues at the same step.

1. Welcome. "You talk. Noforgetti takes notes." In the top left corner you choose English or German. Noforgetti picks the speech model that fits your language and your computer, for English and German mostly Cohere Transcribe 2: the large one (2.3 GB) with a good graphics chip and 16 GB of memory, else the small one (about 500 MB). It is downloaded once. After that, transcription needs no internet. With **Completely offline** Noforgetti never goes online again after that, and with **From a stick or folder…** not even for the model, see [Use it completely offline](@help-offline).
2. A little about you. Your name then stands in the note instead of "Me". And if you like, you connect your calendar: conversations are then called like your appointments. On a Mac one click on "Use" is enough; on Windows you paste the link of your calendar. You can also do both later under Settings → General.
3. On the Mac: two questions from macOS. **Allow…** next to "Microphone" and "Sound of the call" makes macOS ask, once each. Both are needed, your words and those of the others. On Windows this step appears only if Windows blocks the microphone. It shows the way in the Windows settings (Privacy & security → Microphone) and a button **Open settings**. Without access your voice is missing from the note.
4. When a call starts. Three cards: ask first (the default), always record and only by hand. [Recording](/help/recording/) describes the three modes.
5. All set. Here you switch the summary for every conversation on or off, bring the icon into the taskbar (Windows), choose the notes folder and check the sound with two levels that should move when you speak and when something plays.

If your IT fixes the mode by rule, step 4 is skipped. There is no account. The summary is written on your computer and needs one larger download for that; its size stands next to the switch.

## Keyboard shortcuts

These work everywhere, also when the window is closed. You can change them under Settings → Recording.

| Shortcut | What it does |
|---|---|
| `Ctrl + Alt + R` | Start or stop a recording |
| `Ctrl + Alt + F10` | Discard the recording, after a confirmation |

These work in the window:

| Shortcut | What it does |
|---|---|
| `Ctrl + F` | Search the conversations, in a note its transcript |
| `Ctrl + K` | Search, go somewhere, do something: one field for everything |
| `Ctrl + 1`, `Ctrl + 2`, `Ctrl + 3` | Conversations, Ask, Auto-record |
| `Ctrl + ,` | Settings |
| `Esc` | Closes a dialog or menu, otherwise goes back from a note or from the settings |
| `Ctrl + R` | Record, or stop |
| `Ctrl + O` | Transcribe a file… |
| `↑` `↓` `Home` `End` | Move in lists and in the sidebar |
| `Enter` | Opens the row |
| `Space` | In a note: play and pause. In lists: select |
| `←` `→` | In a note: five seconds back or forward |
| `F2` | Rename the title |
| `Del` | Delete the call, after a confirmation |
| `Ctrl + E` | Switch between Read and Edit |
| `Shift + F10` | Context menu of the row |

On the Mac, `⌘` takes the place of `Ctrl` in the window shortcuts, `⌘ ⌫` deletes, and the global ones are `⌃ ⌥ R` and `⌃ ⌥ X`. `⌘ W` closes the window, and Noforgetti goes on in the menu bar; `⌘ Q` ends it.
