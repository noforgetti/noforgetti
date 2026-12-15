# Noforgetti guide

[← Back to the README](../README.md) · [Deutsch](ANLEITUNG.md)

> [!NOTE]
> Noforgetti is a fork of [**teams-meeting-scribe**](https://github.com/edandersen/teams-meeting-scribe) by **Ed Andersen**. The call detection, two-track recording, Whisper pipeline and echo filter are his work. This fork adds a setup wizard with signed updates, a card that asks before a call is kept, detection of 20 more meeting, phone and chat apps and of calls in the browser, a main window with meeting history, a note view and optional summaries, five more speech models (Parakeet, Cohere Transcribe, Canary, SenseVoice, Omnilingual), a German UI and protection against losing recordings. See [Credits](#credits).

## Why

Built-in meeting transcription depends on licences, tenant policies and the organiser switching it on. Cloud note-takers send your audio to someone else's servers. Noforgetti takes a different route:

- **It runs by itself.** Join a call and recording starts, and a small card asks whether to keep it; leave and the note appears a little later. Nothing to remember.
- **It knows who spoke.** Your microphone and the other participants are recorded as separate tracks, so every line is labelled *Me* or *Participants* without a diarization model.
- **It stays on your PC.** Speech recognition runs locally. After the one-time model download it works offline.
- **You own the output.** Plain Markdown with YAML frontmatter, ready for Obsidian, a wiki or a text editor.

## Features

<table>
<tr>
<td width="33%" valign="top">

**Automatic recording**<br>
Detects calls in the apps of Teams, Zoom, Webex and GoTo, in phone and chat apps (3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram, Discord), and in Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp in Edge, Chrome or Firefox. Each app can be switched off under Recording. Starts after about 4 s, stops about 12 s after the call.

</td>
<td width="33%" valign="top">

**Who said what**<br>
Two tracks, *Me* and *Participants*. Speaker bleed from loudspeakers is filtered out by comparing both transcripts.

</td>
<td width="33%" valign="top">

**Local speech recognition**<br>
Six models: Parakeet Ultra (default, fast on any CPU, 25 European languages), Cohere Transcribe and Canary (locked to the meeting language), Whisper (GPU via Vulkan or CPU, 99 languages), SenseVoice for Chinese, Cantonese, Japanese and Korean, and Omnilingual for languages the others miss.

</td>
</tr>
<tr>
<td valign="top">

**Markdown notes**<br>
One note per call with frontmatter, timestamps and speaker labels, in any folder or Obsidian vault. Long calls stay in one note.

</td>
<td valign="top">

**Hard to lose a meeting**<br>
Crash-safe WAV files, recovery at the next start, resume after a headset drop-out, warning when your mic is muted.

</td>
<td valign="top">

**Installs and updates itself**<br>
One exe with a setup wizard and an uninstall dialog, per user, no admin rights. New releases are checked against a SHA-256 hash and an ECDSA signature, then installed after the meeting.

</td>
</tr>
<tr>
<td valign="top">

**You decide per call**<br>
A small card asks whether to keep the recording, remembers recurring meetings and shrinks to a pill with time, stop and discard. A consent sentence for the chat is one click away.

</td>
<td valign="top">

**Meeting history and notes**<br>
All meetings by day, search through every note, playback, copy, summarise and delete. Notes open in the window with clickable times and an editor. Kept audio is mono AAC, about 45 MB per hour, deleted after 30 days.

</td>
<td valign="top">

**English and German, light and dark**<br>
Menus, windows, notes and speaker labels. Follows the Windows display language and app theme, or pick a language in the app.

</td>
</tr>
<tr>
<td valign="top">

**Remote control**<br>
`--start-recording`, `--stop-recording` and `--toggle-recording` for hotkeys, Stream Deck or AutoHotkey.

</td>
<td valign="top">

**Optional summaries**<br>
Off by default. Decisions, action items and open questions at the top of the note, written on this PC with Ollama, with your ChatGPT plan, or with an API key for Claude, OpenAI, Gemini, Mistral, OpenRouter and others.

</td>
<td valign="top">

**Ready for roll-outs**<br>
Silent `--install` and `--uninstall` for RMM and Intune, pre-seeded settings, updates can be managed centrally.

</td>
</tr>
</table>

## Screenshot

<p align="center">
  <img src="images/app-history-light.png" alt="Noforgetti window, History page: three meetings as separate cards grouped by day, each with time, duration and an excerpt of the transcript; one has a Summary badge, an audio player and, under the mouse, the buttons Summarise again, copy and delete" width="760">
  <br>
  <sub>The Noforgetti window with the meeting history. A left click on the tray icon opens it.</sub>
</p>

<details>
<summary><b>More screenshots</b> (Recording, Speech recognition, Summary, General, Privacy, About)</summary>
<br>

| Recording | Speech recognition |
|---|---|
| <img src="images/window-en-recording.png" alt="Recording, step 1: speakers and microphone, ignore short recordings, keep the audio, delete audio automatically" width="420"> | <img src="images/window-en-speech.png" alt="Speech recognition, step 2: meeting language, then one card per model (Parakeet, Cohere Transcribe, Canary, Whisper) with size and accuracy and speed bars; the chosen model is ringed in blue" width="420"> |
| **Summary** | **General** |
| <img src="images/window-en-summary.png" alt="Summary, step 3: switches for automatic summaries and for opening the summary when it is ready, providers Ollama, ChatGPT and Claude with ChatGPT selected, not signed in, with Continue with ChatGPT and Manage usage" width="420"> | <img src="images/window-en-general.png" alt="General: transcript folder, app language, appearance (System, Light, Dark), start with Windows, notifications" width="420"> |
| **Privacy** | **About** |
| <img src="images/window-en-privacy.png" alt="Privacy: consent warning, reminder when recording starts, notice for the meeting chat" width="420"> | <img src="images/window-en-about.png" alt="About: version, website link, the invitation to support Noforgetti, updates, project website, log, settings file and thanks" width="420"> |

</details>

## Quick start

1. **Download** the file for your PC from the [latest release](https://github.com/noforgetti/noforgetti/releases/latest): `Noforgetti-<version>-x64.exe` for most PCs (Intel or AMD), `Noforgetti-<version>-arm64.exe` for Windows on ARM (for example Snapdragon laptops). Not sure? Take x64: it also runs on ARM, emulated, and moves itself to the faster ARM build with the next update.
2. **Double-click it.** The setup wizard opens. Choose whether Noforgetti starts with Windows (on by default) and whether you want a desktop shortcut, then click **Install**. It copies itself to `%LOCALAPPDATA%\Programs\Noforgetti` and adds a Start menu entry and an entry in *Apps & features*. No admin rights needed. Prefer not to install? Click **Run without installing**.
3. **Click Finish** with *Start Noforgetti now* switched on. On first start the window asks two things, where your notes should go and what should happen when a call starts, then shows the speech model download and how to keep the tray icon visible. Click **Get started** and join a call.

<p align="center">
  <img src="images/setup-en.png" alt="Noforgetti Setup: Install Noforgetti, with switches for Start with Windows and a desktop shortcut, and the buttons Run without installing, Cancel and Install" width="480">
</p>

Already installed? Double-clicking a newer `Noforgetti-<version>-….exe` offers **Update Noforgetti X to Y** in the same window. Settings and transcripts are kept. If a meeting is being recorded or transcribed, the update waits and installs itself once the meeting is done.

> [!IMPORTANT]
> The exe is not code-signed with an Authenticode certificate, so Windows SmartScreen says *Windows protected your PC* / *unknown publisher*. Click **More info**, then **Run anyway**. To make sure you have the genuine file, compare its SHA-256 with the value in the release notes, or [verify its signature](#verify-release-signatures):
>
> ```powershell
> Get-FileHash .\Noforgetti-1.0.0-x64.exe -Algorithm SHA256
> ```

> [!TIP]
> The speech model (about 670 MB for Parakeet) starts downloading in the background as soon as Noforgetti runs. The first-start window and the tray menu's status line show the progress, so the first meeting is not held up by the download.

The tray icon shows the four bars of the logo at full height, like the system's own icons: violet on a light taskbar, lime on a dark one. Each state has its own shape, so you can tell them apart without the colour; hovering shows it in words.

| Icon | State |
|---|---|
| Bars | Ready, waiting for a call |
| Moving bars with a red dot | Recording (the tooltip shows how long) |
| Bars with an open ring | Transcribing or summarising |
| Pause sign | Automatic recording paused |
| Warning triangle | Something needs attention (hover or open the menu for details) |

Left-click it to open the [Noforgetti window](#main-window). Right-click it for the menu:

| Menu item | What it does |
|---|---|
| **Open Noforgetti** | The window with your meeting history. A click on the *Meeting note saved* notice opens it too |
| *Status line* | What Noforgetti is doing right now, including download progress |
| **Install update X.Y.Z** | Appears only when a newer release was found |
| **Start / Stop recording now** | Manual override, independent of detection |
| **Pause automatic recording** | No automatic recording until you untick it |
| **Copy consent notice for the chat** | Puts a ready-made sentence on the clipboard |
| **Open last note** | The last note written since Noforgetti started, in the window; otherwise the transcripts folder |
| **Send feedback…** | Opens the feedback window: report a problem, say what you like, or suggest an idea |
| **Exit** | Offers to stop and transcribe first if a meeting is being recorded |

The menu only holds what you need during or right after a call. The folders (notes on the History page, recordings on the Recording page), importing a file, settings, autostart, updates and the log are in the window.

## When a call starts

What happens is set under **Recording › When a call starts**:

| Mode | What happens |
|---|---|
| **Ask every time** (default) | Recording starts at once, so the beginning is never lost, and a small card in the bottom-right corner asks *Record* or *Don't record*. |
| **Always record** | Every detected call is recorded and transcribed. |
| **Only when I start it** | Nothing is recorded automatically. Use **Start recording now** in the tray menu or [`--start-recording`](#remote-control). |

<p align="center">
  <img src="images/card-en.png" alt="Card in Noforgetti's look: Call detected, Customer call – network drives, Transcribe this meeting? Recording has already started, so nothing is lost. Buttons Record and Don't record, a switch Don't ask again for this meeting and a link Copy a consent notice for the chat" width="360">
</p>

- **Don't record** deletes everything recorded so far, nothing is transcribed. Without an answer the recording continues and the card shrinks after 20 seconds to a pill with the time, **stop** (stop and transcribe) and **discard**, which still deletes the whole call, even late in it.
- **Don't ask again for this meeting** remembers the answer for meetings with the same title: recurring ones are then always or never recorded without a card. **Recording › Remembered meetings** shows how many there are and resets them.
- The card and the pill never take the focus from the meeting app and look like Noforgetti, not like a Windows notification, so they also show in Do Not Disturb and while you present. With **Recording indicator** off, no pill appears once you answered *Record*, nor with *Always record*; the card itself still asks.
- Other notices (*Meeting note saved*, *Summary ready*, updates, problems) use the same small card above the pill. They close after a few seconds, but not while the mouse is on them. **General › Notifications** switches them off.

## Main window

A left click on the tray icon opens the Noforgetti window. It is a web page shown by Microsoft Edge WebView2, which comes with Windows 11, and served from inside the exe (`https://app.noforgetti/`), never from the internet. It follows the Windows light or dark app theme and the app language. Closing it only hides it; Noforgetti keeps running in the tray. Without WebView2 the classic window opens instead, with the same pages but fewer summary providers.

Settings are saved as you change them; there is no OK button. If a meeting is being recorded or transcribed at that moment, the new settings apply once it is done.

After **History**, the pages follow what happens to a meeting, and each page says where its step runs:

| Step | Page | Where it runs |
|---|---|---|
| 1. Record the call as two tracks | **Recording** | On this PC |
| 2. Turn the recording into text | **Speech recognition** | Always on this PC, also offline. The audio never leaves it |
| 3. Summarise (optional) | **Summary** | On this PC with Ollama, with your ChatGPT plan (OpenAI), or with an API key at a provider you choose. The last two send the transcript to that provider, unless it is your own server on this PC |

**General**, **Privacy** and **About** hold the rest: transcript folder, app language, autostart, notifications, the consent notice, updates, the log and the settings file.

**History** lists every meeting Noforgetti wrote a note for, newest first and grouped by day: title, start time, duration, the number of recordings if a call was split, and the first lines of the transcript. Meetings that have a summary carry a *Summary* badge. The list is read from the notes in your transcript folder, so there is no database that could get out of step with your files.

| Control | What it does |
|---|---|
| Search box (top of the sidebar, `Ctrl+F`) | Searches titles and the full text of every note; matches are highlighted |
| **Transcribe a file…** | Turns an existing WAV, MP3, M4A, AIFF or WMA file into a note |
| **Open folder** | Opens the folder with the notes |
| Play button and seek bar | Plays the meeting with both tracks in step; click or drag the bar to jump. Only shown when the audio was kept |
| **Summarise** | Writes a [summary](#summaries) into the note; *Summarise again* replaces it |
| Copy transcript | Puts the spoken text on the clipboard, one line per speaker turn |
| Delete | After asking, moves the note and its audio files to the Recycle Bin |

A click on a meeting's title opens its note in the window. The reading view shows the summary at the top and the conversation with speakers and times below; with kept audio, a click on a time plays the meeting from there. **Copy summary** keeps the formatting for Outlook or Teams. **Edit** switches to a plain-text editor that saves as you type and leaves everything you don't touch as it was, frontmatter and Obsidian callouts included. **Open as file** opens the Markdown file in your default program.

**General › App language** switches the app between *Automatic (Windows)*, *Deutsch* and *English*. See [How do I switch the UI language?](#troubleshooting-and-faq) in the FAQ.

## How it works

```mermaid
flowchart LR
    A["Call detected"] --> B["Record two WAV tracks<br/>system output + microphone"]
    B --> C["Convert each track<br/>to 16 kHz mono"]
    C --> D{"Engine"}
    D -->|"Parakeet, Cohere, Canary"| E["Silero VAD + sherpa-onnx<br/>CPU"]
    D -->|"Whisper"| F["whisper.cpp<br/>GPU or CPU"]
    E --> G["Echo filter<br/>drops mic copies of others"]
    F --> G
    G --> H["Markdown note<br/>in your folder"]
    G -.->|"keep audio on"| I["AAC .m4a<br/>next to the notes"]
    H -.->|"optional"| S["Summary in the note<br/>Ollama, ChatGPT or API key"]
    H -.->|"optional"| J["Your after-note command"]
```

**Detection.** Every 2 seconds Noforgetti asks Windows two questions. Does one of the apps on the list (Teams, Zoom, 3CX, WhatsApp and the others) hold an active capture session on a microphone? Does the Windows microphone privacy indicator say one of them is using the mic right now? Either answer is enough. Store apps such as the new Teams, 3CX or WhatsApp are matched by package name, and the running program then tells which app it is; desktop apps are matched by exe name, and the privacy marker is only trusted while the app is actually running. For the apps, neither check looks at a window, so an app update cannot break it.

Browsers also use the microphone for dictation or voice messages. So a browser (Edge, Chrome, Firefox, Brave, Opera, Vivaldi or Arc) only starts a recording while one of its windows looks like a call in Teams, Google Meet, Zoom, Webex, 3CX or WhatsApp. Once the call runs, the microphone alone keeps it going, even when the meeting tab is no longer the visible one.

```mermaid
stateDiagram-v2
    direction LR
    [*] --> Watching
    Watching --> Recording : a meeting app uses the mic in 2 polls in a row
    Recording --> Watching : mic released for 6 polls in a row
    Recording --> Recording : headset lost, segment saved, resume on new device
    Watching --> Paused : Pause automatic recording
    Paused --> Watching : resume
```

When the call ends, the recording joins a queue and is transcribed in the background while Noforgetti keeps watching for the next call. Back-to-back meetings are processed one after the other.

**Two tracks.** The microphone track is you; the system output (loopback) is everyone else. If you listen on loudspeakers, your microphone picks up the others too, so the same sentence lands on both tracks. Noforgetti compares the two transcripts and drops the microphone copy.

**Meeting title.** Taken from the window caption of the app that uses the microphone, so a Teams window in the background cannot name a Zoom call. Boilerplate such as *Meeting join* or *Microsoft Teams* (and the German equivalents) is skipped; browser titles lose the browser name and profile. If nothing usable is found, the title is *Teams Meeting*, *Zoom-Meeting*, *Webex-Meeting* or, in a browser, *Online meeting*. Phone and chat apps show only their own name in the window, so their calls are always named after the app: *3CX call*, *WhatsApp call* and so on.

### A generated note

Notes are saved as `Meetings\<yyyy-MM>\<yyyy-MM-dd HHmm> <title>.md` inside your transcript folder, one note per call, named after the time the call started. If a call is split into several recordings (a headset drop-out, or a very long call), the later ones are appended to the same note as new sections.

```markdown
---
type: meeting
title: "Website relaunch kickoff"
date: 2026-12-10
start: 14:00
end: 14:31
duration: 31m
source: noforgetti
tags:
  - meeting
  - teams
  - auto-transcribed
---

# Website relaunch kickoff

> [!info] Recorded 2026-12-10 14:00–14:31 (31m) · transcribed locally with `Parakeet TDT 0.6B Ultra`

## Transcript

**[00:00:04] Participants:** Hi everyone, thanks for joining. The goal today is to agree on the scope for the first release.

**[00:00:16] Me:** Sounds good. I have the sitemap draft ready and can share my screen.

**[00:00:31] Participants:** Great. Let's start with the navigation and leave the blog migration for next week.
```

The info line names the model that did the work, for example `Parakeet TDT 0.6B Ultra`, `Cohere Transcribe`, `Canary 1B v2` or `Whisper LargeV3Turbo`. With **keep audio** enabled, the frontmatter also gets an `audio:` list pointing at the `.m4a` files.

## Choosing an engine

The **Speech recognition** page offers six models. Each card rates accuracy and speed from 1 to 5, shown as bars with a word. A model is downloaded once in the background when you pick it; the sidebar shows the progress and speed.

| | **Parakeet** (default) | **Cohere Transcribe** | **Canary** | **Whisper** |
|---|---|---|---|---|
| Label in the app | Recommended | Most accurate | Language locked | Graphics card |
| Model | Parakeet TDT 0.6B Ultra, int8 | Cohere Transcribe, int8 | Canary 1B v2, int8 | OpenAI Whisper Large V3 Turbo or Small |
| Runs on | CPU, via [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | CPU, via sherpa-onnx | CPU, via sherpa-onnx | GPU via Vulkan if available, otherwise CPU, via [Whisper.net](https://github.com/sandrohanea/whisper.net) / whisper.cpp |
| Download | about 670 MB | about 2.9 GB | about 1.4 GB | 1.5 GB (Turbo) or 466 MB (Small) |
| Languages | 25 European languages, detected per segment; cannot be locked | 14: de, en, fr, es, it, nl, pl, pt, el, zh, ja, ko, vi, ar; locked to the meeting language | de, en, es, fr; locked to the meeting language | 99; set one, or detect with `auto` |
| Accuracy / speed | 4 / 5 | 5 / 2 | 4 / 2 | 3 / 3 |
| Good to know | Never invents text. On a bad line a sentence can come out in English. | Never switches language. Needs 16 GB of RAM and is about 4 times slower than Parakeet on a CPU. | Never switches language. Tends to smooth over unclear passages instead of leaving gaps. | Good on clean audio. On a bad connection it can switch language or invent text, even with the language set. |

**For languages the four don't cover** there are two more models:

| | **SenseVoice Small** | **Omnilingual ASR 1B** |
|---|---|---|
| Label in the app | Asian languages | 1,600 languages |
| Made by | Alibaba's Tongyi Lab ([SenseVoice](https://github.com/FunAudioLLM/SenseVoice)) | Meta ([Omnilingual ASR](https://github.com/facebookresearch/omnilingual-asr)) |
| Download | about 240 MB | about 790 MB (an archive Noforgetti unpacks; about 1 GB unpacked) |
| Languages | Chinese, Cantonese, Japanese, Korean, English; detects among these, can be locked to one | over 1,600, e.g. Arabic, Hindi, Turkish, Persian, Thai, Vietnamese; detects itself |
| Accuracy / speed | 4 / 5 | 3 / 3 |
| Good to know | Very fast (real-time factor about 0.04), about 0.4 GB of RAM, with punctuation and digits. Turns European languages into nonsense. | Never invents text, but writes lower case without punctuation and spells out numbers. About 2 GB of RAM, real-time factor about 0.27. The archive's files are checked against fixed SHA-256 hashes. |

**Meeting language.** The setting at the top of the page (`Transcription.Language`) means something different for each model. Parakeet ignores it. Cohere and Canary are locked to it; when it is set to *Detect automatically* or to a language they don't know, they use the app language (German or English). Whisper writes in that language, or detects it with *Detect automatically*. SenseVoice keeps to it when it is one of its own languages and otherwise detects among them; Omnilingual ignores it. The list in the app offers German, English, French, Spanish, Italian, Dutch, Polish, Portuguese, Russian, Ukrainian, Turkish, Arabic, Hindi, Chinese, Japanese and Korean; other codes can be set in `config.json`.

**Cohere needs two adjustments.** sherpa-onnx caps Cohere at 6 tokens per second of audio, which cut fast speech off mid-word, so Noforgetti pads every speech segment with 0.2 s of silence before and 2 s after. Cohere also makes up stock phrases for short noise, so segments shorter than 0.8 s are dropped; a lone short "yes" can go missing that way.

**Downloaded models.** The *Downloaded models* card shows how much space unused models take. **Delete unused** removes every model file the selected engine does not need; the small `silero_vad.onnx` that Parakeet, Cohere and Canary share stays. A deleted model is downloaded again when you pick it.

**Upgrading from Parakeet v3.** Installations set to Parakeet switch to Parakeet TDT 0.6B Ultra automatically and download about 670 MB once. The old `sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8` folder stays until you click **Delete unused**.

**Two real calls.** All four models were run on two real Teams calls, one clean German call and one choppy 85-second call, on one laptop (Intel Core Ultra 7 258V, 4 threads). The real-time factor is processing time divided by audio length: lower is faster, and 0.05 means an hour of audio takes about 3 minutes.

| Model | Real-time factor | What stood out |
|---|---|---|
| Parakeet TDT 0.6B Ultra | 0.05–0.07 | Fewest wrong-language lines of the Parakeet versions (2, 1 and 5 across three tracks, against 6, 1 and 11 for v3). Never invented text. |
| Cohere Transcribe | 0.15–0.23 | No language drift. The most faithful wording on clear speech. |
| Canary 1B v2 | 0.15–0.22 | No language drift, but invented fluent German on the choppy call. |
| Whisper Large V3 Turbo, on the Intel Arc GPU | 0.13–0.31 | Best on the clean call. On the choppy call it switched to Icelandic in 15 of 22 segments, even with German set. |

> [!NOTE]
> Two calls on one machine are not a formal benchmark. Also tested and not offered: Qwen3-ASR 0.6B and 1.7B (without a fixed language they wrote Chinese, Czech, Arabic and others, and had the weakest vocabulary) and Canary 180M Flash (weak vocabulary, loops).

**Which one?** Parakeet suits most meetings: it is fast on any PC and does not invent text. Cohere gives the most accurate wording if you can wait for it and have 16 GB of RAM. Canary locks German, English, Spanish or French at half Cohere's size. For Chinese, Cantonese, Japanese or Korean take SenseVoice; for languages none of these cover, Omnilingual, or Whisper with a graphics card. You can switch at any time.

**Custom Whisper models.** The app offers Large V3 Turbo and Small. `Transcription.Model` also accepts the other ggml names (`Tiny`, `Base`, `Medium`, `LargeV3`, …) or the full path to a ggml `.bin` file, for example a Whisper model fine-tuned for German and converted to ggml.

## Summaries

Noforgetti can add a short summary to a note: two to four sentences, decisions, action items as checkboxes and open questions. This is optional and off by default. Set it up on the **Summary** page of the window and choose where summaries are made:

| Choice | How it runs | Transcript leaves your PC? |
|---|---|---|
| **Local with Ollama** (default) | A local model through [Ollama](https://ollama.com). Defaults: address `http://localhost:11434`, model `qwen2.5:7b`. Install Ollama and run `ollama pull <model>` once. Long meetings are summarised in parts, then combined. | No |
| **ChatGPT** (your plan) | Your ChatGPT plan (Go, Plus, Pro or Business; Business needs your admin's approval), through OpenAI's *Sign in with ChatGPT* for open-source apps that run locally. No API key and no extra cost. See [below](#summaries-with-your-chatgpt-plan). | **Yes, it is sent to OpenAI** |
| **With an API key** | A provider of your choice, paid per use at that provider. See [below](#summaries-with-an-api-key). | **Yes, it is sent to that provider**, unless it is your own server on this PC |

- **Test connection** checks that the provider answers and the model is available. It sends no transcript.
- With **Summarise every meeting automatically** switched on, the summary is written right after each note. Otherwise click **Summarise** next to a meeting in the [History](#main-window).
- **Open the summary when it is ready** opens the note in your default program for `.md` files (Notepad if none is registered) as soon as the summary is written, both for automatic summaries and for **Summarise** in the History. With it off, an automatic summary shows a *Summary ready* notice; a click on it opens the note.
- The summary goes into the note as a `## Summary` section (`## Zusammenfassung` in German notes), right before the transcript, in the language of the note. A last line names the model and asks you to review the text. Running it again replaces that section and leaves the rest of the note as it was. A summary section you wrote by hand is left alone.

> [!CAUTION]
> With ChatGPT or an API-key provider, the whole transcript goes to OpenAI or the provider you chose. Use them only if everyone in the meeting and your organisation agree; for confidential meetings, use Ollama or your own server. Automatic summaries can be wrong in the same way transcripts can, so read them before passing them on.

### Summaries with an API key

Pick the provider, paste its key (**Get key** opens the provider's page for it) and choose a model:

| Provider | Default model | Good to know |
|---|---|---|
| **Claude** (Anthropic) | `claude-opus-5-5` | Through Anthropic's official SDK. Needs an API key from the Claude Console: a Claude Pro or Max subscription cannot be used, because Anthropic does not allow it in other apps. Leave the key empty to use `ANTHROPIC_API_KEY` or a sign-in from `ant auth login`. |
| **OpenRouter** | `openrouter/auto` (picks a model per meeting) | One key for many models. Requests name Noforgetti as the app (`HTTP-Referer: https://noforgetti.com/`, `X-OpenRouter-Title: Noforgetti`), not you. |
| **OpenAI**, **Google Gemini**, **Groq**, **xAI (Grok)** | none, choose one | |
| **Mistral** | `mistral-large-latest` | |
| **DeepSeek** | `deepseek-chat` | |
| **Own server (OpenAI-compatible)** | none, choose one | LM Studio, vLLM or any server that speaks the OpenAI API, for example LM Studio at `http://localhost:1234/v1`. A key only if your server asks for one. On this PC, nothing leaves it. |

- Each provider keeps its own key and model, so you can switch back and forth. Keys are stored in `config.json`, encrypted with Windows DPAPI for your Windows user. The field never shows a stored key again, and keys are never written to the log.
- Once a key is saved (for your own server: its address), the model list is fetched from the provider. For Claude, type the model name.
- **Test connection** checks the key and that the model exists, without sending a transcript or spending tokens.
- The classic window (without WebView2) offers Ollama, ChatGPT and Claude only.

### Summaries with your ChatGPT plan

- **Sign in.** Click **Continue with ChatGPT** on the Summary page. Your browser opens OpenAI's sign-in page; you sign in there and allow Noforgetti. The browser then hands Noforgetti its access through a redirect to `127.0.0.1` on your PC (OAuth with PKCE), so Noforgetti never sees your password. After the first sign-in a short note explains that summaries now use your plan.
- **Usage.** Summaries count towards your plan's usage limits. At the limit, summarising stops with a message; nothing is charged automatically. **Manage usage** opens [chatgpt.com/settings/usage](https://chatgpt.com/settings/usage).
- **Model.** The list shows the models your plan offers. *Automatic* takes the first one.
- **Automatic summaries need your consent.** OpenAI requires express consent before an app uses your plan in the background. When you switch on **Summarise every meeting automatically** with ChatGPT, Noforgetti asks once; **Allow** stores the consent, cancelling switches automatic summaries off again. Without consent, automatic summaries are skipped. **Summarise** in the History works either way.
- **Sign out** revokes Noforgetti's access at OpenAI and deletes the sign-in on this PC. If OpenAI cannot be reached, Noforgetti signs out locally and tells you to disconnect it in your ChatGPT settings.
- **Where the sign-in is kept.** In `%APPDATA%\Noforgetti\chatgpt.json`, separate from `config.json`. The file is created only when you start a ChatGPT sign-in. The tokens and your account's email address are encrypted with Windows DPAPI for your Windows user; the tokens are refreshed automatically. The file also holds a random ID for this PC that OpenAI asks for; it says nothing about you. If you never use ChatGPT, there is no such file and no ID is sent anywhere.

Transcription cannot run through the ChatGPT plan: OpenAI's plan usage does not cover audio, so speech recognition always stays on your PC.

### Your own summary scripts

For your own prompt or further automation, the [after-note hook](#after-note-hook) can run a script on every new note. Two example scripts in [`examples/`](../examples/README.md) do the same job as the built-in summaries and are a starting point: `summarize-with-ollama.ps1` (local) and `summarize-with-claude.ps1` (sends the transcript to Anthropic). Both need PowerShell 7 (`pwsh`).

1. Copy the `examples` folder somewhere permanent, for example `C:\Tools`.
2. For Ollama: install it and run `ollama pull qwen2.5:7b`. For Claude: set `ANTHROPIC_API_KEY` or run `ant auth login`. Test with `-DryRun`, which shows what would be sent without sending it.
3. Set the hook in `config.json` and restart Noforgetti. Do not put quotes around `{note}`; Noforgetti adds them:

   ```json
   "Notes": {
     "AfterNoteCommand": "pwsh -NoProfile -File \"C:\\Tools\\summarize-with-ollama.ps1\" -Note {note}"
   }
   ```

Leave **Summarise every meeting automatically** off when a script does the summarising, so a note is not summarised twice.

## Privacy and consent

- **Nothing is uploaded.** Recording, transcription and note writing all happen on your PC. The only network traffic is the one-time model download (`huggingface.co`, `github.com`) and the daily update check, which reads a small `latest.json` from this repository's releases on `github.com`. The update check sends no personal data and can be switched off.
- **Summaries are optional.** With Ollama or your own server on this PC, the transcript stays local. Only if you choose ChatGPT or another API-key provider is the transcript sent to OpenAI or that provider, for each meeting you summarise. API keys and the ChatGPT sign-in are stored encrypted for your Windows user and never written to the log.
- **The window is local too.** It is served from inside the exe and loads nothing from the internet.
- **You choose where notes go.** If that folder is synced (OneDrive, Dropbox, an Obsidian sync), the sync tool uploads the notes, not Noforgetti. The same applies to anything your [after-note command](#after-note-hook) does.
- **Audio is temporary by default.** WAV files are deleted once the note is written, and *Don't record* deletes them at once. Kept audio is deleted after 30 days unless you change it.
- **Consent reminder.** The card at call start has a link that copies a ready-made sentence for the meeting chat; **Copy consent notice for the chat** in the tray menu does the same. Without a card, a short notice reminds you to tell the others. You can reword the sentence on the Privacy page.

> [!CAUTION]
> Recording a conversation without the consent of everyone involved is a criminal offence in Germany (§ 201 StGB) and is restricted in many other countries. Transcripts of customer or colleague calls are personal data under the GDPR. Tell people you are recording, and check your employer's rules. This is not legal advice.

Details on what is stored where, retention, and recommendations for company use: [docs/PRIVACY.md](PRIVACY.md).

## Verify release signatures

Every release carries one exe per architecture (`Noforgetti-<version>-x64.exe`, `Noforgetti-<version>-arm64.exe`), a `.sig` file for each (an ECDSA P-256 signature over the exe), `SHA256SUMS.txt` and `latest.json`, which tells installed copies which build is theirs. The in-app updater installs a new version only if both the SHA-256 and the signature check out against the public key built into the app. You can run the same check yourself with the public key from [`docs/signing/noforgetti-update.pub.pem`](signing/noforgetti-update.pub.pem).

In **PowerShell 7** (`ImportFromPem` does not exist in Windows PowerShell 5.1), with the three files in the current folder:

```powershell
$pub = [Security.Cryptography.ECDsa]::Create(); $pub.ImportFromPem((Get-Content .\noforgetti-update.pub.pem -Raw))
$exe = ".\Noforgetti-1.0.0-x64.exe"   # the file you downloaded
$sig = [Convert]::FromBase64String((Get-Content "$exe.sig" -Raw).Trim())
$pub.VerifyData([IO.File]::ReadAllBytes((Resolve-Path $exe)), $sig, [Security.Cryptography.HashAlgorithmName]::SHA256)   # True = genuine
```

`True` means the exe was signed with the project's private key and has not been changed since.

## Data safety

| What goes wrong | What Noforgetti does |
|---|---|
| Crash, power loss or the app gets killed | WAV headers are rewritten every 5 s, so at most about 5 s are lost. Unprocessed recordings are transcribed at the next start. |
| Headset battery dies or the dongle is pulled mid-call | The segment so far is saved and recording continues on the new default device. The note gets a second section. |
| Your headset is muted in hardware | After 60 s of digital silence on the mic track you get a warning. |
| Disk fills up with audio | While recording, each track is written as 16-bit mono WAV (about 350 MB per hour at 48 kHz). Kept audio is compressed to mono AAC (about 45 MB per hour and track). The WAV is only deleted after the `.m4a` has been checked for the right length; if compression fails, the WAV is kept as `*.kept.wav`. |
| A very long call | Before a WAV could reach the 4 GB file limit, the recording continues in a new file of the same note. |
| The detector gets stuck | Recording stops 6 hours after the call started (`Recording.MaxMeetingHours`). |
| An update arrives during a meeting | In-app updates wait until recording and transcription are done. A manually started or deployed installer never interrupts a meeting either: an idle copy is replaced at once; a busy one gets the update staged next to it and installs it itself once the meeting is recorded and transcribed. |

## Configuration reference

Most options are in the [Noforgetti window](#main-window) (left-click the tray icon, or tray menu **Open Noforgetti**). Changes apply without a restart, except the app language; if a meeting is being recorded or transcribed, they apply once it is done. Everything else lives in `%APPDATA%\Noforgetti\config.json` (About page, **Settings file** › **Open**). Restart Noforgetti after editing the file by hand. Missing keys are filled in with their defaults.

<details>
<summary><b>All settings with defaults</b></summary>

Defaults marked † depend on the app language at the time the config file is created (German or English).

**General**

| Key | Default | Description |
|---|---|---|
| `UiLanguage` | `auto` | Language of menus, windows and new notes: `auto` (Windows display language), `de` or `en`. Applies after a restart |
| `ShowNotifications` | `true` | Short notices when a note is written, a summary is ready, an update is available or something fails |
| `Updates.CheckAutomatically` | `true` | Look for a newer release 30 s after start and then every 24 hours |

**`Vault`** (where notes go)

| Key | Default | Description |
|---|---|---|
| `Vault.Root` | first Obsidian vault found in your profile or OneDrive, else `Documents\Noforgetti` | Transcript folder |
| `Vault.NotePathTemplate` | `Meetings\{date:yyyy-MM}\{date:yyyy-MM-dd HHmm} {title}.md` | Note path relative to the root. Tokens: `{date:FORMAT}`, `{time:FORMAT}` (both the start of the call), `{title}` |
| `Vault.AppendToExistingNote` | `true` | Append a section to an existing note (further recordings of the same call) instead of creating `Note (2).md` |

**`Detection`**

| Key | Default | Description |
|---|---|---|
| `Detection.ProcessNamePattern` | `^(ms-teams\|Teams\|Teams1\|Zoom\|CiscoCollabHost\|webexmta\|atmgr\|GoTo\|3CXSoftphone\|3CXDMCC\.3CX\|PhoneExperienceHost\|Microsoft\.YourPhone\|WhatsApp\.Root\|WhatsApp\|slack\|RingCentral\|Dialpad\|AircallWorkspace\|SwyxIt!\|Cloudya\|CiscoJabber\|Zoiper5\|Zoiper\|MicroSIP\|Linphone\|Signal\|Telegram\|Discord)$` | Regex over process names of the call apps (Teams, Zoom, Webex, GoTo and the phone and chat apps) whose microphone use counts as a call |
| `Detection.DetectBrowserMeetings` | `true` | Also detect Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp in a browser |
| `Detection.DisabledApps` | `[]` | Apps switched off under **Recording**, by ID (`Teams`, `GoogleMeet`, `Zoom`, `Webex`, `GoTo`, `3CX`, `PhoneLink`, `WhatsApp`, `Slack`, …) |
| `Detection.BrowserProcessPattern` | `^(msedge\|chrome\|firefox\|brave\|opera\|vivaldi\|arc)$` | Browsers whose microphone use is checked against the window titles below |
| `Detection.BrowserMeetingTitlePattern` | `Microsoft Teams\|^Meet\s*[-–—]\|Google Meet\|\bZoom\b\|\bWebex\b\|\b3CX\b\|\bWhatsApp\b` | A browser counts as in a meeting when one of its windows has a title like this. Only checked to start a recording |
| `Detection.PollSeconds` | `2` | Seconds between checks (1–60) |
| `Detection.StartAfterConsecutiveHits` | `2` | Positive checks in a row before recording starts |
| `Detection.StopAfterConsecutiveMisses` | `6` | Negative checks in a row before recording stops |
| `Detection.UseAudioSessions` | `true` | Detect through WASAPI capture sessions |
| `Detection.UseMicrophoneConsentRegistry` | `true` | Detect through the Windows microphone privacy markers |
| `Detection.IgnoredWindowTitlePattern` | `""` | Regex for parts of the meeting window caption that are not the meeting title. Empty = built-in list |

**`Recording`**

| Key | Default | Description |
|---|---|---|
| `Recording.OutputDirectory` | `""` | Where WAV files are written. Empty = `%APPDATA%\Noforgetti\recordings`. Turning on *Keep the audio* in the Noforgetti window sets it to `<transcript folder>\Audio` |
| `Recording.RecordSystemAudio` | `true` | Record the other participants (playback loopback) |
| `Recording.RecordMicrophone` | `true` | Record your microphone |
| `Recording.KeepAudioFiles` | `false` | Keep the audio after the note is written, compressed to `.m4a` |
| `Recording.DeleteAudioAfterDays` | `30` | Delete kept audio older than this. `0` = keep forever |
| `Recording.MinimumMeetingSeconds` | `30` | Shorter recordings are discarded |
| `Recording.StartMode` | `Ask` | What happens when a call starts: `Ask` (record and ask on a card), `Always` or `Manual`. See [When a call starts](#when-a-call-starts) |
| `Recording.AlwaysRecordTitles` | `[]` | Meeting titles recorded without asking (*Don't ask again* answered with *Record*) |
| `Recording.NeverRecordTitles` | `[]` | Meeting titles never recorded (*Don't ask again* answered with *Don't record*) |
| `Recording.ShowRecordingIndicator` | `true` | The pill with time, stop and discard while recording |
| `Recording.MaxMeetingHours` | `6` | Safety cut-off, counted from the start of the call |
| `Recording.SystemAudioDeviceName` | `""` | Part of the playback device name. Empty = Windows default device |
| `Recording.MicrophoneDeviceName` | `""` | Part of the microphone name. Empty = Windows default communications device |

**`Transcription`**

| Key | Default | Description |
|---|---|---|
| `Transcription.Enabled` | `true` | `false` records only; the note then has no transcript |
| `Transcription.Engine` | `Parakeet` | `Parakeet` (Parakeet TDT 0.6B Ultra), `Cohere` (Cohere Transcribe), `Canary` (Canary 1B v2), `SenseVoice` (SenseVoice Small), `Omnilingual` (Omnilingual ASR 1B) or `Whisper`. See [Choosing an engine](#choosing-an-engine) |
| `Transcription.Model` | `LargeV3Turbo` | Whisper only. The app offers `LargeV3Turbo` and `Small`; the file also accepts `Tiny`, `TinyEn`, `Base`, `BaseEn`, `SmallEn`, `Medium`, `MediumEn`, `LargeV3`, or the full path to a ggml `.bin` file |
| `Transcription.Language` | `en` or `de` † | Meeting language code. Parakeet ignores it. Cohere and Canary are locked to it and use the app language for `auto` or a language they don't know. Whisper uses it, or detects the language with `auto` |
| `Transcription.Threads` | `0` | CPU threads. `0` = half the logical processors |
| `Transcription.SelfSpeakerLabel` | `Me` / `Ich` † | Label for your microphone track |
| `Transcription.OthersSpeakerLabel` | `Participants` / `Teilnehmer` † | Label for the system track |
| `Transcription.MergeGapSeconds` | `4` | Joins consecutive lines of one speaker closer than this |
| `Transcription.SilenceRmsThreshold` | `0.004` | Drops segments whose loudest 100 ms are quieter than this |
| `Transcription.MinimumProbability` | `0.25` | Whisper only: drops low-confidence segments |
| `Transcription.SuppressMicrophoneEcho` | `true` | Drops mic lines that repeat the participants track |
| `Transcription.EchoToleranceSeconds` | `2.5` | How far apart the two tracks' segments may be and still be compared |
| `Transcription.EchoSimilarityThreshold` | `0.6` | Share of words that must match to count as echo |

**`Notes`**

| Key | Default | Description |
|---|---|---|
| `Notes.IncludeFrontmatter` | `true` | YAML frontmatter at the top of new notes |
| `Notes.IncludeTimestamps` | `true` | `[hh:mm:ss]` before each line |
| `Notes.Tags` | `["meeting", "teams", "auto-transcribed"]` | Frontmatter tags |
| `Notes.HeaderSnippet` | `""` | Extra text under the heading, e.g. a Dataview query or callout |
| `Notes.AfterNoteCommand` | `""` | Program and arguments run after each note. Placeholders `{note}`, `{title}`, `{date}`. See [After-note hook](#after-note-hook) |

**`Privacy`**

| Key | Default | Description |
|---|---|---|
| `Privacy.ShowConsentReminder` | `true` | Remind you to tell the participants when recording starts |
| `Privacy.ConsentNotice` | English or German sentence † | Text copied by **Copy consent notice for the chat**. Also editable in the settings |

**`Summary`** (see [Summaries](#summaries))

| Key | Default | Description |
|---|---|---|
| `Summary.AutoSummarize` | `false` | Summarise every meeting right after its note is written |
| `Summary.OpenWhenDone` | `false` | Open the note in the default program for `.md` files (Notepad if none) once its summary is written |
| `Summary.Provider` | `Ollama` | `Ollama` (local model), `ChatGPT` (your ChatGPT plan; sends the transcript to OpenAI), or an API-key provider that gets the transcript: `Claude`, `OpenRouter`, `OpenAI`, `Gemini`, `Mistral`, `Groq`, `DeepSeek`, `xAI` or `Custom` (your own server) |
| `Summary.ChatGptModel` | `""` | ChatGPT model slug. Empty = *Automatic*, the first model OpenAI offers for your plan |
| `Summary.ChatGptBackgroundConsent` | `false` | Set when you click **Allow** for automatic summaries with ChatGPT. Without it, automatic summaries with ChatGPT are skipped. Set it in the app, not by hand |
| `Summary.OllamaEndpoint` | `http://localhost:11434` | Address of the Ollama server |
| `Summary.OllamaModel` | `qwen2.5:7b` | Ollama model name, as shown by `ollama list` |
| `Summary.OllamaContextTokens` | `32768` | Context window requested from Ollama (`num_ctx`). Longer transcripts are summarised in parts |
| `Summary.ClaudeModel` | `claude-opus-5-5` | Claude model ID |
| `Summary.ClaudeApiKeyProtected` | `""` | Anthropic API key, encrypted with DPAPI for the current Windows user. Set it on the Summary page, never by hand. Empty = `ANTHROPIC_API_KEY` or an `ant auth login` sign-in |
| `Summary.ApiModels` | `{}` | Model per API-key provider, e.g. `{ "OpenRouter": "openrouter/auto" }`. Missing = the provider's default |
| `Summary.ApiKeysProtected` | `{}` | API key per provider, encrypted like the Claude key. Set them on the Summary page, never by hand |
| `Summary.CustomEndpoint` | `""` | Address of your own OpenAI-compatible server, e.g. `http://localhost:1234/v1` for LM Studio |

</details>

## Command line and automation

<details>
<summary><b>All command-line switches</b></summary>

| Command | What it does |
|---|---|
| `Noforgetti.exe` | Starts in the tray. Started from outside the install folder, it first opens the setup wizard to install or update. |
| `--start-recording` | Tells the running instance to start recording now. |
| `--stop-recording` | Tells the running instance to stop and transcribe. |
| `--toggle-recording` | Starts or stops, whichever applies. |
| `--install [--silent]` | Installs or updates for the current user (start with Windows on, no desktop shortcut) and starts the installed copy. Exit code `0` on success, `1` on failure. |
| `--uninstall [--silent]` | Removes the app. Transcripts are kept. Without `--silent` it opens the uninstall dialog, which can also delete settings, logs and models; silent mode keeps them. |
| `--version` | Prints version, .NET runtime and architecture. No side effects. |
| `--help` | Short usage text. |
| `--selftest [seconds]` | Lists audio devices, checks both detection probes, makes a short two-track test recording (default 6 s), and checks crash safety, mic signal, conversion and compression. |
| `--transcribe <file> [model]` | Runs an audio file through the configured engine, or the one you name (`Parakeet`, `Cohere`, `Canary`, `SenseVoice`, `Omnilingual` or `Whisper`), and prints the segments, the time taken and a preview note (written to a sandbox folder under `%TEMP%`). A missing model is downloaded first. Useful for trying a model on your own recording before you switch. |
| `--summarize <note> [provider]` | Writes a summary into a note, like **Summarise** in the History, with the configured provider or the one you name (`Ollama`, `ChatGPT`, `Claude` or an API-key provider such as `OpenRouter`). |
| `--open-window [page] [png]` | Opens the main window on its own at a page (`history`, `recording`, `speech`, `summary`, `general`, `privacy`, `about` or `onboarding`); with a PNG path it saves a picture of the page and closes. |
| `--open-note <note> [png]` | Opens a note on its own in the note view, or saves a picture of it. |
| `--screenshot <dir> <lang>` | Renders every page of the classic window, the setup wizard and the uninstall dialog to PNG files in `<dir>`, in `en` or `de`, with invented example meetings. |

`--selftest` and `--transcribe` also write their report to `%TEMP%\noforgetti-selftest.txt`.

</details>

### Remote control

For meetings that are not detected automatically (other meeting tools, calls joined without audio), for the *Only when I start it* mode, or for a hotkey of your own, control the running instance from the command line:

```powershell
$ms = "$env:LOCALAPPDATA\Programs\Noforgetti\Noforgetti.exe"
& $ms --start-recording
& $ms --stop-recording
& $ms --toggle-recording
```

If Noforgetti is not running, these print an error and exit with code `1`. A Stream Deck "open application" button or an AutoHotkey v2 line works the same way:

```autohotkey
^!r::Run '"' EnvGet("LOCALAPPDATA") '\Programs\Noforgetti\Noforgetti.exe" --toggle-recording'
```

### After-note hook

Set `Notes.AfterNoteCommand` to a command line, and Noforgetti runs it after each note is written: hidden, in the note's folder, without waiting for it. Its output and exit code go to the log. Placeholders:

| Placeholder | Replaced with | Also available as |
|---|---|---|
| `{note}` | Full path of the note | `%NOFORGETTI_NOTE%` |
| `{title}` | Meeting title | `%NOFORGETTI_TITLE%` |
| `{date}` | Meeting date, `yyyy-MM-dd` | `%NOFORGETTI_DATE%` |

Typical uses: a PowerShell script that sends the note to an LLM for a summary, copies it to SharePoint or OneDrive, or files it in a ticket system. In `config.json` (backslashes doubled for JSON):

```json
"Notes": {
  "AfterNoteCommand": "powershell -NoProfile -File C:\\Scripts\\summarize.ps1 -Note {note}"
}
```

The first word is the program; it is started directly, not through `cmd.exe`. Each placeholder becomes one argument that Noforgetti quotes itself, so **do not put quotes around placeholders**. Meeting titles come from whoever organised the call, which is why they are never pasted into a shell command line unquoted. For pipes or other shell features, put them in a script.

> [!WARNING]
> The command runs with your user rights and gets the path to the transcript. Whatever it does with the note, such as sending it to a cloud LLM, is outside Noforgetti's privacy promise.

### Mass deployment

For roll-outs through an RMM tool or Intune, run the downloaded exe in the context of the signed-in user:

```powershell
# Install or update (during a meeting the update is staged and applied right after it)
.\Noforgetti-1.0.0-x64.exe --install --silent

# Uninstall, keeping settings, logs and models
& "$env:LOCALAPPDATA\Programs\Noforgetti\Noforgetti.exe" --uninstall --silent
```

> [!WARNING]
> Everything is installed per user (`%LOCALAPPDATA%`, `HKCU`). Run these commands **as the signed-in user, not as SYSTEM**, or Noforgetti ends up in the SYSTEM profile where nobody sees it.

- The silent install switches on *Start with Windows*, creates no desktop shortcut and starts the installed copy. On a fresh PC that copy shows the first-run setup to the user.
- To skip the first-run setup, place a prepared `config.json` in `%APPDATA%\Noforgetti\` before the first start. Keys you leave out get their defaults. If you distribute new versions yourself, set `"Updates": { "CheckAutomatically": false }` there.
- Detection rule for your tool: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti`, value `DisplayVersion`.

## Known limitations

- **Calls joined without audio** and **apps that are not on the list under Recording** are not detected automatically. Use **Start recording now** in the tray or [`--start-recording`](#remote-control).
- **The main window needs WebView2.** Without it the classic window opens, which offers Ollama, ChatGPT and Claude for summaries but not the other API-key providers, and notes open in your default program.
- **Bluetooth headsets** switch to the low-quality hands-free profile while the microphone is open. That affects everything you hear in the call and lowers transcript quality. A USB or wired headset gives better results.
- **Speaker separation is only "me versus everyone else".** Several remote participants all appear as *Participants*.
- **The exe is not code-signed** with an Authenticode certificate, so SmartScreen warns on first start. Releases are signed with the project's own key; see [Verify release signatures](#verify-release-signatures).
- **Windows only for now** (10 and 11, x64 and ARM64). macOS and Linux are on the [roadmap](../ROADMAP.md).

## Troubleshooting and FAQ

<details>
<summary><b>Recording never starts</b></summary>

Check the mode under **Recording › When a call starts** (*Only when I start it* records nothing by itself), whether the meeting is on the never-record list (**Remembered meetings › Reset**), and that automatic recording is not paused in the tray menu. Then run `Noforgetti.exe --selftest` while you are in a call and look at the probe lines under *Call detection*. If they say `False`, the app may run under a different process name: check Task Manager and adjust `Detection.ProcessNamePattern`. Make sure the app really uses the microphone (calls joined without audio cannot be detected). You can always use **Start recording now** or `--start-recording`.
</details>

<details>
<summary><b>Only my side is transcribed / the participants track is silent</b></summary>

The meeting app is probably playing to a different device than the Windows default. Pick the device the app uses on the Recording page, or set `Recording.SystemAudioDeviceName` to part of its name. `--selftest` lists all devices.
</details>

<details>
<summary><b>"Your microphone track is completely silent"</b></summary>

Your mic delivered nothing but digital silence for a minute, which usually means a hardware mute switch or the wrong microphone. Unmute, or pick the right microphone in the settings. The other participants are still being recorded.
</details>

<details>
<summary><b>Every sentence appears twice, once as Me and once as Participants</b></summary>

You are listening on loudspeakers and your microphone records the meeting a second time. The echo filter removes most of these. If some slip through, lower `Transcription.EchoSimilarityThreshold` (try `0.45`) or raise `Transcription.EchoToleranceSeconds`. If it removes things you actually said, raise the threshold. A headset avoids the problem entirely.
</details>

<details>
<summary><b>Whisper writes "Thank you.", repeats lines or switches language</b></summary>

That is Whisper hallucinating on silence or poor audio. Switch to Parakeet, which does not invent text, or to Cohere or Canary, which stay in the meeting language. If you need Whisper, raise `Transcription.SilenceRmsThreshold` (try `0.01`) and set the meeting language rather than *Detect automatically*. On a bad line Whisper can still switch language.
</details>

<details>
<summary><b>Transcription is slow</b></summary>

Parakeet is the fastest option on a CPU by a wide margin; Cohere and Canary take about three to four times as long. With Whisper, choose Small instead of Large V3 Turbo; Whisper is much faster when Vulkan can use your GPU. By default all engines use half the logical processors, which on CPUs with performance and efficiency cores means the performance cores. For Parakeet, Cohere and Canary, more threads (`Transcription.Threads`) measured slower, not faster.
</details>

<details>
<summary><b>Manual model installation (proxy, restricted networks)</b></summary>

Noforgetti retries a failed download before the next transcription and uses the Windows proxy settings. If `huggingface.co` or `github.com` is blocked, download the files on another machine and copy them into place:

| Engine | Files | Source |
|---|---|---|
| Parakeet | `%APPDATA%\Noforgetti\models\sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8\` with `encoder.int8.onnx`, `decoder.int8.onnx`, `joiner.int8.onnx`, `tokens.txt` | [csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/tree/402e1190ce85b9793118ee223db21fb0d12f52db) |
| Cohere | `%APPDATA%\Noforgetti\models\sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01\` with `encoder.int8.onnx`, `encoder.int8.onnx.data`, `decoder.int8.onnx`, `tokens.txt`. The `.data` file holds the encoder weights and must sit next to `encoder.int8.onnx` | [csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01](https://huggingface.co/csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01/tree/156a470cf08eefe706a0004f3c52d9ee567ca7a0) |
| Canary | `%APPDATA%\Noforgetti\models\canary-1b-v2-sherpa-onnx-int8\` with `encoder.int8.onnx`, `decoder.int8.onnx`, `tokens.txt` | [fussraider/canary-1b-v2-sherpa-onnx-int8](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/tree/4651944c4e30d708a566cd561867925ea0dccfa9) |
| SenseVoice | `%APPDATA%\Noforgetti\models\sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17\` with `model.int8.onnx`, `tokens.txt` | [csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/tree/2365baeacb507f821a0c8120fcee3d484dba7a07) |
| Omnilingual | `%APPDATA%\Noforgetti\models\sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05\` with `model.int8.onnx`, `tokens.txt`, unpacked from the archive | [sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2) |
| All except Whisper | `%APPDATA%\Noforgetti\models\silero_vad.onnx` (directly in `models`, shared by all of them) | [silero_vad.onnx](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx) |
| Whisper | `%APPDATA%\Noforgetti\models\ggml-<Model>.bin`, e.g. `ggml-LargeV3Turbo.bin` or `ggml-Small.bin` | [huggingface.co/ggerganov/whisper.cpp](https://huggingface.co/ggerganov/whisper.cpp/tree/main) (rename to the model name used in the settings) |

The Hugging Face links point at the exact commit Noforgetti downloads from. Take the files from there, not from a newer upload.
</details>

<details>
<summary><b>How do updates work? Can I turn them off?</b></summary>

About 30 seconds after start, and then once a day, Noforgetti downloads a small `latest.json` from this repository's latest release on GitHub. The request carries no personal data. If a newer version is listed, a notification and an **Install update X.Y.Z** item at the top of the tray menu offer it; the Noforgetti window shows the status at the bottom of its navigation and on the About page.

Installing downloads the new `Noforgetti.exe`, checks its SHA-256 and its ECDSA signature against the public key built into the app, and runs it with `--install --silent`. If either check fails, the download is discarded. Noforgetti then restarts as the new version. If a meeting is being recorded or transcribed, the update waits until it is done. Settings and transcripts are kept.

To switch automatic checks off, untick **Check for updates automatically** on the About page, or set `Updates.CheckAutomatically` to `false` (useful when you roll out versions centrally). **Check now** on the About page still works on demand.
</details>

<details>
<summary><b>My company blocks the exe</b></summary>

The binary has no Authenticode signature. Application control (AppLocker, WDAC, Smart App Control) may block it regardless of SmartScreen. Ask your IT to allow it by file hash, or build it yourself from source.
</details>

<details>
<summary><b>Which meeting tools are detected? What about Slack?</b></summary>

Detected automatically: Teams, Zoom, Webex and GoTo, the phone and chat apps 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram, Discord, and Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp in Edge, Chrome, Firefox, Brave, Opera, Vivaldi or Arc. Every app can be switched off under **Recording**. In chat apps the microphone is also used for voice messages: recordings shorter than 30 seconds are dropped, and with *Ask every time* **Don't record** on the card throws any other false start away. For anything else use **Start recording now** or [`--start-recording`](#remote-control). `Detection.ProcessNamePattern` is a regex over process names, so you can add another desktop app; every use of the microphone by that app then counts as a call.
</details>

<details>
<summary><b>Can I transcribe a recording I already have?</b></summary>

Yes: **Transcribe a file…** on the History page (WAV, MP3, M4A, AIFF, WMA). The file is not moved or deleted.
</details>

<details>
<summary><b>Where are my files?</b></summary>

| What | Where |
|---|---|
| Notes | Your transcript folder, `Meetings\<yyyy-MM>\` |
| Kept audio | `<transcript folder>\Audio` when enabled in the settings |
| Recordings in progress | Same as kept audio, otherwise `%APPDATA%\Noforgetti\recordings` |
| Settings | `%APPDATA%\Noforgetti\config.json` |
| ChatGPT sign-in | `%APPDATA%\Noforgetti\chatgpt.json`, only after a ChatGPT sign-in (tokens and email encrypted) |
| Logs (14 days) | `%APPDATA%\Noforgetti\logs` |
| Speech models | `%APPDATA%\Noforgetti\models` |
| Program | `%LOCALAPPDATA%\Programs\Noforgetti` |
| Working data of the window (WebView2) | `%LOCALAPPDATA%\Noforgetti\WebView2` |
</details>

<details>
<summary><b>How do I switch the UI language?</b></summary>

Open the Noforgetti window and go to **General › App language**. *Automatic (Windows)* follows the Windows display language (German or English); *Deutsch* and *English* set it regardless of Windows. The choice covers menus, windows and new notes and takes effect after a restart: click **Restart now** on the same page. If a meeting is being recorded or transcribed, Noforgetti waits until it is saved and then restarts. In `config.json` the key is `UiLanguage` (`auto`, `de` or `en`).

Speaker labels, the meeting language and the consent sentence are saved in `config.json` when it is first created, so change them there (or in the window: meeting language on the Speech recognition page, consent sentence on the Privacy page) if you switch later.
</details>

## Uninstall

**Windows Settings › Apps › Installed apps › Noforgetti › Uninstall** opens the uninstall dialog. Running `"%LOCALAPPDATA%\Programs\Noforgetti\Noforgetti.exe" --uninstall` opens the same dialog.

<p align="center">
  <img src="images/uninstall-en.png" alt="Uninstall Noforgetti: Remove Noforgetti?, a note that the transcripts stay where they are, and a switch to also delete settings, logs and speech models" width="480">
</p>

**Uninstall** removes the program folder, the Start menu and desktop shortcuts, the autostart entry and the *Apps & features* entry. Switch on **Also delete settings, logs and speech models** to remove `%APPDATA%\Noforgetti` too, including the default recordings folder; the dialog shows how much space that frees. If you are signed in with ChatGPT, the uninstaller then signs you out first, which revokes Noforgetti's access at OpenAI (it waits up to 20 s). If OpenAI cannot be reached, the sign-in is deleted anyway; to be sure, disconnect Noforgetti in your ChatGPT settings. Without the switch, the ChatGPT sign-in stays with the other settings for a later reinstall. If a meeting is being recorded or transcribed, the uninstaller waits up to 3 minutes for it to finish, otherwise it asks you to try again later.

For scripts and RMM tools, `--uninstall --silent` removes the program without a dialog and keeps settings, logs and models.

> [!NOTE]
> Your transcripts, and kept audio in `<transcript folder>\Audio`, are never deleted by the uninstaller. Neither is the window's working data in `%LOCALAPPDATA%\Noforgetti\WebView2`; delete that folder by hand if you like.

Ran it without installing? Switch off **Start with Windows** on the General page (it is on by default in the setup), exit, then delete the exe and `%APPDATA%\Noforgetti`.

## Build from source

Requirements: Windows 10/11 x64 and the [.NET 10 SDK](https://dotnet.microsoft.com/download).

```powershell
git clone https://github.com/noforgetti/noforgetti.git
cd Noforgetti
dotnet build                                 # quick compile
dotnet run --project src\Noforgetti       # run from source (Debug builds skip the install offer)
dotnet test                                  # unit tests
.\build.ps1                                  # self-contained single file: publish\Noforgetti-<version>-x64.exe
.\build.ps1 -Runtime all                     # x64 and arm64, as a release ships them
```

`build.ps1` publishes one self-contained exe (the .NET runtime and all native libraries are bundled) and smoke-tests it with `--version` from a temporary folder. Useful switches: `-OutputPath D:\tools`, `-Configuration Debug`, `-Version 1.2.3`, `-SkipTest`.

The main window's web UI is checked in already built (`src/Noforgetti/App`), so the steps above need no Node.js. To change it, edit `web/app/src` and rebuild with Node.js: `npm install`, then `npm run build` in `web/app` (`npm run dev` previews it in a browser with a fake host).

Noforgetti releases itself. When a commit that raises the version in `src/Noforgetti/Noforgetti.csproj` reaches `main` (prepared with `.\release.ps1 X.Y.Z -FromUnreleased`), GitHub Actions runs the tests, builds one exe per architecture (x64 and ARM64), signs them and publishes them as the latest release, with the notes taken from `CHANGELOG.md`. Installed copies find the new version within a day and offer it; they install it only after its SHA-256 and ECDSA signature have been verified, and never during a meeting. Test builds are draft pre-releases that installed copies never see; details are in [CONTRIBUTING.md](../CONTRIBUTING.md#releasing).

Architecture notes for contributors: [docs/ARCHITECTURE.md](ARCHITECTURE.md).

## Contributing

Bug reports, ideas and pull requests are welcome. Please read [CONTRIBUTING.md](../CONTRIBUTING.md) first. It covers the dev setup, code conventions and how to add UI text in both languages. This project follows the [Contributor Covenant](../CODE_OF_CONDUCT.md). Found a security problem? Report it privately as described in [SECURITY.md](../SECURITY.md).

## Credits

- **[Ed Andersen](https://github.com/edandersen)** wrote the original [teams-meeting-scribe](https://github.com/edandersen/teams-meeting-scribe) (MIT), which this project is built on: call detection, two-track recording, the Whisper pipeline, echo suppression and the Markdown notes.
- **[Parakeet Ultra](https://huggingface.co/moondream/parakeet-ultra)** by Moondream, the default speech model, a post-training of **[NVIDIA Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3)**. Licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Noforgetti uses the [sherpa-onnx export](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8) by csukuangfj, converted to ONNX and quantised to int8.
- **[Cohere Transcribe](https://huggingface.co/CohereLabs/cohere-transcribe-03-2026)** by Cohere and Cohere Labs, licensed under [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0), in the [int8 sherpa-onnx conversion](https://huggingface.co/csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01) by csukuangfj2.
- **[NVIDIA Canary 1B v2](https://huggingface.co/nvidia/canary-1b-v2)**, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), in a [community conversion](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8) by fussraider: exported to the sherpa-onnx format and quantised to int8, under the same licence.
- **[SenseVoice Small](https://github.com/FunAudioLLM/SenseVoice)** by Tongyi Lab, Alibaba Group, licensed under the [FunASR Model License](https://github.com/modelscope/FunASR/blob/main/MODEL_LICENSE), in the [sherpa-onnx conversion](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17).
- **[Omnilingual ASR](https://github.com/facebookresearch/omnilingual-asr)** (CTC 1B v2) by Meta, licensed under [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0), in the sherpa-onnx conversion.
- **[k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)** (Apache 2.0) runs Parakeet, Cohere Transcribe, Canary, SenseVoice, Omnilingual and the VAD on ONNX Runtime.
- **[Silero VAD](https://github.com/snakers4/silero-vad)** finds the speech regions for these three models.
- **[Whisper.net](https://github.com/sandrohanea/whisper.net)** and **[whisper.cpp](https://github.com/ggml-org/whisper.cpp)** run Whisper locally on CPU and GPU.
- **[OpenAI Whisper](https://github.com/openai/whisper)** (MIT), the Whisper models.
- **[NAudio](https://github.com/naudio/NAudio)** does all WASAPI capture, conversion and AAC encoding.
- **[Preact](https://preactjs.com)**, **[CodeMirror](https://codemirror.net)** and **[markdown-it](https://github.com/markdown-it/markdown-it)** (MIT) power the main window and the note view; the full list is in [`web/app/THIRD-PARTY-NOTICES.md`](../web/app/THIRD-PARTY-NOTICES.md).
- **[Handy](https://github.com/cjpais/handy)** by CJ Pais inspired the signed self-updater, the remote-control command line and parts of the window, such as the model list.

Speech models are downloaded at runtime from the repositories linked above and keep their own licences. Their authors do not endorse Noforgetti.

Sign in with ChatGPT is implemented from OpenAI's public documentation ([developers.openai.com/siwc](https://developers.openai.com/siwc)); no OpenAI devkit code is included. ChatGPT and OpenAI are trademarks of OpenAI.

## License

[MIT](../LICENSE). Copyright (c) 2026 Ed Andersen. Copyright (c) 2026 Noforgetti contributors.

## Contributors

Thanks to everyone who makes Noforgetti better with code, translations, bug reports and ideas. Special thanks to Ed Andersen, whose teams-meeting-scribe Noforgetti grew out of, and to the Handy project for many ideas (see [Credits](#credits)). Want to join in? Start with [CONTRIBUTING.md](../CONTRIBUTING.md) or an issue labelled [`good first issue`](https://github.com/noforgetti/noforgetti/labels/good%20first%20issue).

<a href="https://github.com/noforgetti/noforgetti/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=noforgetti/noforgetti" alt="Profile pictures of everyone who has contributed to Noforgetti" />
</a>

The picture updates itself after merged pull requests.
