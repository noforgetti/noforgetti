# Architecture

How Noforgetti is built, for people who want to change it. Read [CONTRIBUTING.md](../CONTRIBUTING.md) first for the build and the conventions.

## Principles

- **Local first.** Recording, detection and transcription run on the user's computer and need no network once the models are there. Every connection goes through one module (`http`), which honours Offline mode, so the list of what leaves the computer is short and checkable ([privacy](PRIVACY.md)).
- **The note is the record.** A call ends as a Markdown file in the notes folder. The history, search and the MCP server read those files; there is no database that can drift from them.
- **Never lose a call.** Audio is written to disk while the call runs, in a form that survives a crash. A step that can fail comes after the data is safe.
- **Two tracks, not a mix.** Microphone = "me", what the computer plays = "the others". The speech model needs no guessing who spoke, and one side talking over the other garbles neither.
- **Nothing is locked.** The licence check never stops the app; it only changes what the app says.
- **One codebase for Windows and macOS.** What only one system needs sits behind `cfg(windows)` / `cfg(target_os = "macos")` in its own module, behind the same few functions.

## Crates

The workspace (`Cargo.toml`) has two crates.

| Crate | What |
|---|---|
| `crates/core` (`noforgetti-core`) | Everything that is not a window: recording, detection, transcription, notes, summaries, settings, updates, licence, MCP server. No UI, builds and is tested on every system. |
| `crates/desktop` (`noforgetti`) | The app: GPUI Kit window, icon next to the clock, call card and pill, hotkeys, installer, command line. Depends on `core`. |

### `core` modules

| Module | Job |
|---|---|
| `config`, `policy`, `paths` | Settings as one JSON file with defaults for everything; the organisation's rules (registry, `policy.json`) laid over it and marking settings as locked; where data, models, notes and the machine folder live (each movable by an environment variable for tests). |
| `i18n` | `t("English", "Deutsch")`, plus plural, duration, clock and size formats. |
| `detect` | `apps` (the catalogue of 25 call apps with process names, bundle ids and browser window titles), `monitor` (told by Windows when a program opens the microphone, looks every 2 s during a call; applies start mode, remembered titles and pause), `windows` and `macos` (what each system can see: which app uses the microphone), `title` (the call's name from the window). |
| `recorder` | `devices` (cpal input and output, follows device changes), `track` (one 16 kHz WAV track, padded by wall clock so both stay equally long), `session` (the `session.json` and header rewrites that make crash recovery possible), `monitor` (levels, muted microphone, silence from the call), `system_windows` / `system_macos` (what the computer plays: WASAPI loopback, Core Audio tap). |
| `pipeline` | One queue for recorded calls and imported files, one job at a time so only one speech model is in memory. Downloads missing models first, reports every step as an event. |
| `models`, `download`, `mend` | The speech models (Parakeet, Cohere Transcribe 2, Canary, Omnilingual, Whisper) and helper models (Nemotron 3 Diarization, WeSpeaker), each pinned with SHA-256 and size; Silero VAD is part of the app; resumable, verified downloads and archive unpacking that never leaves half a model; `mend` corrects 29 coarsely rounded parts of the published Parakeet file after its download. |
| `hardware`, `pace` | What the computer brings: memory, threads and the graphics chip, which Windows names (DXGI) without a driver being loaded. The speech model is chosen by it; `pace` remembers how long each model really took, and one that stays slow is no longer recommended. |
| `audio_file`, `resample` | Opening audio and video from outside (symphonia, Opus, AMR) and resampling to 16 kHz mono. |
| `transcribe`, `ahead`, `vocabulary` | Silero VAD finds speech, the chosen model decodes each passage (sherpa-onnx, or `cohere` on the graphics chip), one track in memory at a time; on a strong computer the passages are decoded while the call still runs; the word list steers Parakeet and fixes spellings. |
| `echo`, `cancel` | What the loudspeakers put into the microphone track: a filter takes it out of the sound, a check takes the rest out of the text. |
| `diarize`, `speakers`, `names`, `transcript` | Who speaks when (Nemotron 3 Diarization through the ONNX Runtime of sherpa-onnx), each line or part of a line given to its voice, the optional saved voices, guessing names and call titles; the timed lines with a speaker. |
| `note`, `history`, `export` | The Markdown note: written once, then changed in place (summary, own notes, renaming, a corrected line); the history read back from the notes folder; Word, PDF, subtitles and the interview transcript. |
| `spoken` | When each word was said, kept beside the audio: play from any word, cut a line in two, exact subtitles. |
| `foreign`, `yogurt` | Transcripts and notes that other programs wrote, taken over without transcribing again. |
| `llama` | llama.cpp's server for the models sherpa-onnx cannot run, on 127.0.0.1 only: one for the built-in language model, one for Cohere Transcribe 2. On Windows the app lays the C++ runtime it needs beside it; on a Mac a small shell watches over the server and ends it with the app. |
| `summary` | One entry point (`chat`) for summaries, "Ask" and translation, over the built-in model (`local`), Ollama, the ChatGPT plan (`chatgpt`) or an API key (`api`); `secrets` keeps keys encrypted per user. The provider never changes by itself. |
| `keep`, `retention` | Packing kept audio as FLAC after the note is written, and the daily clean-up by the user's *keep audio* setting. |
| `update`, `license`, `feedback` | Finding, downloading and verifying updates; the offline check of the licence file (support package or supporter) and the one-time support hint; feedback and crash reports as one envelope to Sentry (EU) without the Sentry SDK. |
| `mcp` | `--mcp`: a read-only Model Context Protocol server over stdin and stdout (`search_meetings`, `list_meetings`, `read_meeting`). |
| `http`, `logging`, `arch` | The one way onto the network (WinHTTP on Windows for PAC, WPAD and Windows sign-in at the proxy; reqwest with rustls elsewhere); a plain log with rotation that never holds transcript text or keys; the machine's real architecture (x64 on ARM64 counts as ARM64). |

### `desktop` modules

| Module | Job |
|---|---|
| `main`, `cli`, `instance` | Start-up; the command line (`--version`, `--start-recording`, `--transcribe`, `--selftest` and the rest); one instance per user, a second start hands its request (a file, a licence, a switch) to the running copy over a local socket. |
| `app` | `Model`: one global entity with the settings and what runs. Every window reads and changes it; changing a setting saves it at once. |
| `recording`, `overlay`, `notify` | The running call: detection starts a recording by the rules, the user starts and stops by hand, events feed the card, the pill, the Live page and the icon; system notifications. |
| `ui/` | The main window: `mod` (sidebar and routes), `history`, `note` (the note view and its editor), `live`, `ask`, `settings*`, `onboarding` (first start), `license`, `about`, `feedback`, `chrome` (shared window parts), `widgets`. `theme` holds the colours. |
| `tray`, `hotkeys`, `autostart`, `capture` | The icon and its menu; shortcuts that work with the window closed; start with the system; keeping the card and pill out of screen sharing. |
| `player` | Plays the note's audio: both tracks mixed, from any point. |
| `install`, `update` | The program installs, updates and removes itself (the exe is its own installer), per user without admin rights or for everyone on the computer; the daily update check and the daily audio clean-up. |

## Data flow: from a call to a note

```
detect::Monitor ──(call starts)──▶ desktop::recording ──▶ recorder::Recording
  told by the system, or every 2 s  start mode: Ask / Always / Manual      mic.wav + system.wav, 16 kHz mono,
  app uses the microphone                                                  session.json, headers every 5 s
                                                                                │ stop
                                                                                ▼
                    pipeline (one job at a time; downloads missing models first)
                      │ transcribe::transcribe_call
                      │   Silero VAD → speech model, per track
                      │   echo filter (my track loses the others' words)
                      │   speakers::separate (others' voices → Participant 1, 2 …)
                      ▼
                    transcript::Line { start, end, speaker, text }
                      │ note::write
                      ▼
          <notes folder>\Meetings\<year-month>\<date time title>.md
                      │                                  │
        summary (if wanted) edits the note in place      after-note command, notification,
        keep::pack audio → FLAC, retention deletes later  history picks the note up
```

1. **Detection.** A call is a catalogued app using the microphone, or a browser while a window title shows a meeting. The monitor reports start and end; `recording` applies the rules (apps switched off, start mode, remembered titles).
2. **Recording.** `Recording` runs on its own thread, because cpal streams must stay on the thread that created them. Both tracks follow the wall clock, so a device that delivers nothing is padded with silence and the files stay aligned. If the headset is pulled, the recording moves to the new default device. After a crash, `find_unfinished` and `recover` turn the folder back into two valid tracks and the call becomes a note marked `recovered`.
3. **Pipeline.** Jobs queue one at a time. An imported file takes the same route, with `audio_file` turning it into one 16 kHz track first.
4. **Transcription.** Silero VAD finds speech with a short lead-in (it reports speech late), the chosen model decodes each passage. The microphone track is "me"; the other track is split into numbered or named voices.
5. **Note.** `note::write` makes the file with a YAML header (title, date, times, app, tags), an info line and the transcript. Later changes (summary, own notes, renaming a speaker or the call) are edits of that file, found by their headings.
6. **Afterwards.** The summary, if on, is added above the transcript (and above the user's own notes) and marked as AI-generated for people (the footer) and machines (`ai-generated` and `ai-model` in the header). Kept audio is packed to FLAC (written beside the WAV, checked, the note pointed at it, only then the WAV removed). The after-note command (`general.after_note_command` in `settings.json`) runs with `{note}`, `{title}` and `{date}`, also given as `NOFORGETTI_NOTE`, `NOFORGETTI_TITLE` and `NOFORGETTI_DATE`; titles never go through a shell.

## Note format

```markdown
---
type: meeting
title: "Weekly sync"
date: 2026-03-04
start: 14:30
end: 15:15
duration: 45m
source: noforgetti
app: "Teams"
tags:
  - meeting
  - teams
  - auto-transcribed
---

# Weekly sync

> [!info] Recorded 2026-03-04 14:30–15:15 (45m) · transcribed locally with `Parakeet`

## Summary          (only with a summary; its footer line "_AI summary by …_" marks it as Noforgetti's)

## Transcript       (German notes: "## Zusammenfassung", "## Transkript")

**[00:00:00] Participant 1:** Hello everyone.
```

A summary the user wrote by hand under `## Summary` is never replaced: only a section with Noforgetti's footer counts as its own. Scripts that read notes (see `examples/`) find the language by the `## Transkript` heading or the German speaker labels.

## Threading

The UI thread never blocks. Work that waits (recording, transcription, downloads, network, summaries) runs on its own threads, reports through channels, and checks a cancel flag between steps. HTTP calls are blocking by design, for worker threads only. The recorder polls nothing on the UI side: the UI polls `Recording::events` about ten times a second for levels and state.

## Settings and rules

`config::Config` is one JSON file with a default for every field; unknown and missing fields are fine, so a newer and an older version can read each other's file. A broken file is kept as `settings.json.broken`. `policy::Policy` is laid over it at start: values named `group.setting` from `HKLM`, then `HKCU\SOFTWARE\Policies\Noforgetti`, and `policy.json` in the machine folder (the registry wins). A fixed setting shows a lock in the window. The full list and the values are in the [deployment guide](https://noforgetti.com/deploy/).

## Updates, install and licence

- **Updates.** Each release publishes `latest.json` (and `latest-beta.json`) with a SHA-256 and an ECDSA P-256 signature per architecture. `update` uses a download only if both check out against the key compiled into the program; `install` replaces the running exe by itself, never during a recording.
- **Install.** The exe is its own installer: it copies itself to `%LOCALAPPDATA%\Programs\Noforgetti`, makes a Start menu entry and registers in *Apps and features*, per user. With `--all-users` (or started by the system account) it does the same in Program Files and HKLM. That copy never updates itself; a user's own copy hands over to it and removes itself. Models in the computer's folder (`paths::computer_models_dir`) are used where they lie, if they belong to an administrator.
- **Licence.** A licence file is signed by the licence server (ECDSA P-256) and verified offline. Nothing is ever locked. The server only issues files and renewals, and holds no Stripe API key.

## Localisation

Every user-facing string is `t("English", "Deutsch")` where it is used, so a missing translation is impossible. The note's language follows the app language when it is written.

## Build and release

`Cargo.toml` holds the version. A push to `main` with a new version triggers the [Release workflow](../.github/workflows/release.yml): test, build x64 and ARM64, optional Authenticode, the updater signatures, tag, release. The [Build workflow](../.github/workflows/rust.yml) tests and builds on Windows x64, Windows ARM64 and macOS on every change to `crates/`, and the [Website workflow](../.github/workflows/pages.yml) publishes `site/`.

## Known constraints

- The x64 build runs emulated on Windows on ARM and moves to the ARM64 build with the next update; the built-in summary model's runtime must match the real architecture, which is why `arch` asks the machine and not the build.
- `sherpa-onnx` is pinned to an exact version: 2.0.3 does not link on Windows ARM64.
- macOS system audio needs macOS 14.6 or later (a Core Audio process tap) and a permission that macOS ties to the bundle id and the signature. Without it the tap delivers silence and no error. The tap covers every device and leaves out this app; it is made anew when the Mac plays on another device or in another format, and when it delivers nothing but zeros although a program plays.
- On a Mac calls are recognised by the programs that have a microphone open; a helper counts as the app it lies in. Names of other apps' windows would need the permission for screen recording, so a call in the browser is told by what the browser keeps the Mac awake for ("WebRTC has active PeerConnections"). Browsers that never say so (Safari, Firefox) are asked about when they use microphone and playback together.
- Teams on the Mac keeps its playback open all day, so an open playback says nothing about a call.
- Loopback delivers nothing while the computer is silent; the recorder pads by wall clock to keep both tracks aligned.
- Local data is not encrypted by Noforgetti except keys and tokens (DPAPI on Windows, a key in the login keychain on a Mac).
