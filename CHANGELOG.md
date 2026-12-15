# Changelog

All notable changes to Noforgetti are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The text of each version section becomes the notes of its GitHub release.

## [Unreleased]

## [1.0.0] - 2026-12-15

The first release of Noforgetti. It grew out of Ed Andersen's teams-meeting-scribe and turns it into an app you can hand to anyone: one exe that installs and updates itself, a window with your call history and settings, six local speech models, optional summaries, and English and German throughout. An existing teams-meeting-scribe installation is taken over with its settings.

### Added

- **Calls in 21 apps.** Teams, Zoom, Google Meet, Webex and GoTo, plus the phone and chat apps 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram and Discord. Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp are also detected in Edge, Chrome, Firefox and other browsers, but only while a window looks like a call, so dictation never starts a recording. Each app can be switched off on the Recording page.
- **A card when a call starts.** Recording begins at once, so nothing is lost. The card asks *Record* or *Don't record*; the latter deletes everything, even late in the call. *Don't ask again for this meeting* remembers recurring meetings. Without an answer the card shrinks to a small pill with the time, stop and discard. Three start modes: *Ask every time* (default), *Always record* and *Only when I start it*.
- **Main window**, opened with a left click on the tray icon: History, Recording, Speech recognition, Summary, General, Privacy and About. Settings save as you change them. Light and dark follow Windows or your choice. The tray menu keeps only quick actions.
- **History and note view.** Calls grouped by day, a full-text search (`Ctrl+F`), a player for both tracks, and a reading view where a click on a time plays the audio from there. *Copy summary* pastes with formatting into Outlook or Teams; *Edit* opens a plain-text editor that saves as you type. Notes stay ordinary Markdown files, one per call, in any folder (default `Documents\Noforgetti`). *Transcribe a file…* imports an existing recording.
- **Six local speech models**, each rated for accuracy and speed: Parakeet TDT 0.6B Ultra (default; about 670 MB, 25 European languages, fast on any CPU, never invents text), Cohere Transcribe (most accurate; 14 languages, needs 16 GB of RAM), Canary 1B v2 (German, English, Spanish or French), SenseVoice Small (Chinese, Cantonese, Japanese and Korean), Omnilingual ASR 1B (over 1,600 languages) and Whisper (Large V3 Turbo or Small, fast with a graphics card). A model downloads once in the background from a pinned source, with progress in the sidebar. Audio never leaves the PC.
- **Optional summaries**, off by default: decisions, action items and open questions at the top of the note, made with Ollama on this PC, your ChatGPT plan (Go, Plus, Pro or Business, no API key, through OpenAI's *Sign in with ChatGPT*), or an API key for Claude, OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI, OpenRouter or any OpenAI-compatible server. Keys and sign-ins are stored encrypted for your Windows user.
- **Setup and signed updates.** Double-clicking the exe offers *Install* (for your user only, no admin rights) or *Run without installing*. Updates install only after their SHA-256 and ECDSA signature have been verified, and never during a call. `--install --silent` and `--uninstall --silent` for Intune and RMM roll-outs. Uninstalling always keeps your notes.
- **English and German** everywhere: window, menus, notes and speaker labels follow Windows or the language chosen under General.
- **Consent aids.** A reminder when recording starts, and *Copy consent notice for the chat* with a ready-made sentence you can edit.
- **Compressed audio archive.** Kept audio is stored as mono AAC, about 45 MB per hour instead of 1.4 GB of WAV, and deleted after 30 days by default.
- **Crash safety.** Recordings survive a crash or power loss and are transcribed at the next start. A headset that drops out mid-call does not end the recording, and a completely silent microphone triggers a warning.
- **Automation.** `--start-recording`, `--stop-recording` and `--toggle-recording` for hotkeys and Stream Deck; `Notes.AfterNoteCommand` runs your own script after each note (two examples in `examples/`); `--transcribe` and `--summarize` work on files from the command line.
- **Feedback from the app.** *Send feedback* in the window and the tray menu: report a problem or say what you like, without an account, with the version, Windows build and architecture shown before sending; ideas open GitHub Discussions. After a crash or a failed recording or transcription, a card offers an error report with the technical details, cleaned of names, meeting titles and paths. Nothing is sent unless you click.
- **Support Noforgetti.** A button on the About page opens noforgetti.com/donate. The app itself sends nothing.

### Changed

Compared with teams-meeting-scribe:

- Tracks are written as 16-bit mono at the device's sample rate, a quarter of the disk space, and a very long call continues in a new segment of the same note, so calls over 3 hours no longer hit the 4 GB limit of WAV files.
- Whisper defaults to Large V3 Turbo, and the meeting language defaults to the app language.
- Recordings shorter than 30 s are discarded (was 60 s).
- Releases are built and signed by GitHub Actions: one exe per architecture (x64 and ARM64), a signature for each, `SHA256SUMS.txt` and `latest.json`, with the notes taken from this changelog.

### Fixed

- The microphone-consent probe no longer fires on unrelated programs: desktop apps are matched by their exe name, not by a folder named `teams` in their path.
- A call joined in German Teams is no longer saved as "Besprechung beitreten" (the join screen).
- An "in use" marker left behind by a Teams crash no longer keeps a recording running until the 6-hour cut-off.

## Before Noforgetti: teams-meeting-scribe 1.0.0 (2026-07-31)

The original [teams-meeting-scribe](https://github.com/edandersen/teams-meeting-scribe/releases/tag/v1.0.0) by Ed Andersen: a tray app that detects Teams calls through WASAPI audio sessions and the Windows microphone privacy markers, records system output and microphone as two tracks, transcribes them locally with Whisper (Whisper.net / whisper.cpp) and writes a Markdown note with YAML frontmatter into an Obsidian vault. Single self-contained exe, release workflow, `--selftest` and `--transcribe` diagnostics.

Ed Andersen also published an upstream 1.1.0 on 2026-08-03 with better meeting title detection while a call is being joined and echo suppression for speaker bleed. This fork starts from that code and continues as Noforgetti 1.0.0, so its versions never collide with the upstream ones. See the [upstream releases](https://github.com/edandersen/teams-meeting-scribe/releases).

[Unreleased]: https://github.com/noforgetti/noforgetti/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/noforgetti/noforgetti/releases/tag/v1.0.0
