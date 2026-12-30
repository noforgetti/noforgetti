# Changelog

All notable changes to Noforgetti are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The text of each version section becomes the notes of its GitHub release.

## [Unreleased]

The first release of the new Noforgetti, for Windows 10 and 11 (x64 and ARM64) and for Macs with Apple silicon (macOS 14.6 or later).

### Added

- **Notices your calls** in Microsoft Teams, Zoom, Google Meet, Webex, GoTo, Skype for Business, Jitsi and Whereby, also when Teams runs through Citrix or a Windows cloud PC, and in 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram and Discord; the big ones also in the browser. On the Mac it notices Teams, Zoom, Webex, FaceTime, WhatsApp, Slack and the other chat and phone apps that exist there, and calls in any browser. No bot joins. A small card asks whether to keep the recording, and any other call starts with one click.
- **Who said what:** your microphone and what the computer plays are recorded as two tracks, and the voices in the call are told apart into *Participant 1*, *Participant 2* … on your computer. One click names a person, and a line that went to the wrong voice can be given to the right one. The note's header lists the speakers.
- **Transcribed on your computer** with five speech models: Parakeet, Cohere Transcribe 2, Canary, Omnilingual (1,600+ languages) and Whisper. The first start picks the one that suits your language, graphics chip and memory, and one that turns out to be slow on your computer is no longer recommended. Cohere Transcribe 2 comes in two sizes. A word list gets names and terms right. Works offline after the one-time model download. Audio and video files you drag into the window are transcribed too, and so are new recordings in a folder you choose to watch, such as one your phone syncs to. A stereo file with one side of the talk per channel is heard side by side. A conversation can be transcribed again from its recording with a newer model.
- **You see how far it is:** while a note is written, the small display and the list show the progress and about how long it will still take, also for calls of several hours. It can be cancelled, and the recording stays.
- **Soon after you hang up:** on a strong computer that is plugged in, the text is already written and the voices are told apart while the call runs, behind every other program.
- **Correct it where it stands:** click a word to hear it, double-click a line to change it while the sound plays, and take it back with `Ctrl+Z`. A name you corrected once is put right in the whole note with one click, and remembered for the next calls. What was heard before or after the actual call goes with a right-click on a line.
- **Bring your notes along:** the Markdown copies that Yogurt saves are read like notes of your own, with summary, transcript and sound. Finished transcripts from noScribe (HTML) and subtitles (VTT, SRT) become notes with speakers and times.
- **Completely offline, from the first start:** one switch on the first page, and Noforgetti loads its speech model once and never goes online again. For computers without internet there is a package with app and models in one folder; Noforgetti packs one itself under Settings → Privacy. Models downloaded elsewhere are brought in from a folder or a stick, and every file is checked. IT installs it for everyone with offline mode fixed (`--install --all-users --offline`).
- **Leave yourself out for a moment:** one click on the microphone in the small display, and only the others are recorded. What you say meanwhile is never saved.
- **At home on 8 GB:** one track and one model at a time, and while a call is recorded and memory is short, earlier ones wait until it is over.
- **Ready to share:** a summary or transcript is copied as clean text for a mail or a chat, and the *Follow-up email* template drafts the mail to the others.
- **Markdown notes** with a header for Obsidian and timestamps, in a folder you choose; a history with search and playback, where the text follows the sound and `Ctrl+F` finds a word in the transcript; export to subtitles, to an interview transcript for programs such as MAXQDA, and to Word and PDF, set in the Noforgetti typefaces with a quiet footer. The kept recording can be saved as a WAV file.
- **Optional summaries** with decisions, action items and open questions, by a built-in model on your computer, Ollama, your ChatGPT plan or an API key (Claude, OpenAI, Gemini, Mistral, OpenRouter and more). Ask questions across your calls or about a single one, translate notes, and let an AI assistant read your notes and list open tasks through the built-in MCP server (`--mcp`).
- **Hard to lose a call:** crash-safe recording that comes back at the next start, a warning when the microphone is muted or the system blocks it, and live notes during the call. When nobody has spoken for ten minutes, the small display asks whether the recording is still wanted. The recording follows the microphone and speakers the call app really uses, also when you switch them in the middle of a call, and stays complete when the computer is busy. A deleted note goes to the recycle bin (on the Mac to the Trash) with its sound, and what you typed is kept even when the notes folder cannot be reached.
- **Quiet recordings are understood too:** a call recorded from far away is made louder before it is transcribed.
- **Installs and updates itself** per user without admin rights. Every update is checked against a hash and the project's signature and waits until your call is over. It brings everything it needs and also starts on a freshly installed Windows, on Windows N and on virtual desktops without a graphics chip.
- **At home on the Mac:** it sits in the menu bar, hears what the Mac plays on any device without a virtual sound driver, and shows its place in the Dock only while its window is open. The first start explains the two questions macOS asks. Speech and summary models run on the graphics part of the Apple chip.
- **For IT:** one command installs Noforgetti for everyone on a computer, with the models there once for all; rules that fix any setting (ADMX templates for Group Policy and Intune, registry, `policy.json`), and `--policy` shows which ones count, and a changed rule applies within minutes; a licence file for every user of a computer, an offline mode, and the command line `--start-recording`, `--stop-recording`, `--toggle-recording`, `--transcribe` (many files into a folder, as Markdown, text, subtitles, Word or PDF), `--summarize`, `--selftest`.
- **Connection log:** every connection that leaves the computer is written to `logs\connections.log` with time, server, path and result; Settings → Privacy shows the latest eight and their purpose.
- **Without a mouse, and with a screen reader:** every page, list and dialog works from the keyboard, and every button, switch and field has a name. The text size set in Windows applies here too, up to 150 %.
- **Name suggestions:** a call whose window is named after one person suggests that name for the other side, and after a summary the model suggests names for numbered speakers (only names that were actually said). One click takes a suggestion.
- English and German, light and dark.

### Licence

- **Free and open source** under the GNU GPL 3.0 or later, for everyone: privately, at work and in organisations of any size. Nothing is ever locked. Name and logo stay protected ([NOTICE.md](NOTICE.md)).
- **Support it if you like:** monthly from 3 € or once, at an amount you choose, with a supporter licence the app says thank you for; 30 days after the first start the app asks once. Companies that want help by email and an invoice can take a **support package** (from 490 € a year for the whole company, [terms](SUPPORT-PACKAGE.md)); it unlocks nothing.

[Unreleased]: https://github.com/noforgetti/noforgetti/commits/main
