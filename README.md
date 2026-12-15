<img src="docs/images/banner.gif" alt="Noforgetti: your call with Mia just ended, your memory runs from 100 to 3 percent and her three requests fall apart letter by letter. What did she want again? Rewind: good thing Noforgetti took notes. It shows every word and who said it, all on your PC, and a summary with what Mia actually wants from you." width="100%">

<h3 align="center">Every call, written down. Right on your own PC.</h3>

<p align="center">
  Noforgetti is a free, open-source Windows app that notices your calls in Teams, Zoom, Google Meet, 3CX, WhatsApp and many more apps, writes down every word on your own computer and, if you like, tells you what it all means.
</p>

<p align="center">
  <a href="https://github.com/noforgetti/noforgetti/releases/latest"><img src="docs/images/readme/button-en.png" alt="Download for Windows" width="300"></a>
</p>

<p align="center">
  <sub>Windows 10 and 11 · x64 and ARM64 · <a href="#questions">Questions</a> · <a href="docs/GUIDE.md">Full guide</a> · <a href="README.de.md">Deutsch</a></sub>
</p>

<p align="center">
  <a href="https://github.com/noforgetti/noforgetti/releases/latest"><img src="https://img.shields.io/github/v/release/noforgetti/noforgetti?sort=semver&label=release&color=6A428D&style=flat-square" alt="Latest release"></a>
  <a href="https://github.com/noforgetti/noforgetti/releases"><img src="https://img.shields.io/github/downloads/noforgetti/noforgetti/total?label=downloads&color=362344&style=flat-square" alt="Downloads"></a>
  <a href="https://github.com/noforgetti/noforgetti/commits/main"><img src="https://img.shields.io/github/last-commit/noforgetti/noforgetti?label=last%20update&color=6A428D&style=flat-square" alt="Last update"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-D7F477?labelColor=362344&style=flat-square" alt="License: MIT"></a>
</p>

<br>

Ever finished a Teams call with your boss and, two minutes later, had no idea what they actually wanted from you?

Us too. That's why Noforgetti exists. It sits quietly next to your clock, notices when a call starts and writes the whole conversation down, line by line, with who said what. If you like, it puts the short version on top: what was decided and what you said you'd do. No bot joins your call, no audio leaves your PC, and there's no account, subscription or "free trial" anywhere.

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/note-dark-en.png">
  <img src="docs/images/readme/note-light-en.png" alt="The Noforgetti window after a 1:1 with Mia: the summary on top of the note, with what was decided, three action items and an open question." width="100%">
</picture>
<p align="center"><sub>After every call: the short version on top, the whole conversation below.</sub></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/history-dark-en.png">
  <img src="docs/images/readme/history-light-en.png" alt="The Noforgetti history: meetings grouped by day, each with time, length, the first lines of the transcript and a player." width="100%">
</picture>
<p align="center"><sub>Every meeting in one place, searchable and ready to play back.</sub></p>

## Everything it does

<img src="docs/images/readme/bento-en.png" alt="Everything Noforgetti does. Every word, and who said it: mic and call are recorded apart, so each line says Me or Participants, and a click plays it again. Starts when your call does, in Teams, Zoom, Google Meet and Webex, in the app or the browser. 6 speech models. Stays on your PC: transcribes offline, no bot joins your call. The short version on top of the note, with your ChatGPT plan, an API key or Ollama. 1,600+ languages. Asks before it keeps a recording and remembers repeating meetings. Plain Markdown, ready for Obsidian. Hard to lose a meeting: crash-safe, resumes after headset drop-outs, warns when the mic is muted. Every meeting one search away; audio is deleted after 30 days unless you say otherwise. Updates itself, signed, after your meeting, and rolls out with Intune. Light or dark, English or German. Hotkeys and Stream Deck. Free: no accounts, subscriptions or ads." width="100%">
<details>
<summary><b>All features as a list</b></summary>
<br>

- **Automatic recording** of calls in Microsoft Teams, Zoom, Google Meet, Webex and GoTo, and in phone and chat apps: 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram and Discord. In the desktop apps, and for Teams, Meet, Zoom, Webex, 3CX and WhatsApp also in Edge, Chrome or Firefox. A small card asks whether to keep each recording and remembers repeating meetings.
- **Who said what:** your microphone and the other participants are recorded as two tracks, so every line says *Me* or *Participants*. Echo from loudspeakers is filtered out.
- **Local speech recognition** with six models: Parakeet (default, 25 European languages, never invents text), Cohere Transcribe (most exact wording), Canary, Whisper (99 languages, uses a graphics card), SenseVoice (Chinese, Cantonese, Japanese, Korean) and Omnilingual (1,600+ languages). Works offline after the one-time model download.
- **Markdown notes** with YAML frontmatter and timestamps, in a folder you choose; ready for Obsidian.
- **Meeting history** with search, playback, copy, delete and a note editor; click a line to hear it again. Transcribe recordings you already have.
- **Optional summaries** (decisions, action items, open questions) with your ChatGPT plan, an API key for Claude, OpenAI, Gemini, Mistral, OpenRouter and others, or fully offline with Ollama.
- **Hard to lose a meeting:** crash-safe recording, recovery at the next start, resumes after a headset drop-out, warns when your mic is muted.
- **Your rules for audio:** keep it for 7, 30, 90 or 365 days, forever, or not at all.
- **Installs and updates itself** per user without admin rights; every update is checked against a hash and a signature and waits until your meeting is over. Silent install for Intune and RMM tools.
- **Remote control** for hotkeys, Stream Deck or AutoHotkey (`--start-recording`, `--stop-recording`, `--toggle-recording`).
- **English and German, light and dark**, following Windows or your choice.
- **Free and open source** under the MIT licence: no account, no subscription, no ads, no telemetry.

</details>

## Get it

1. **Download** `Noforgetti-<version>-x64.exe` from the [latest release](https://github.com/noforgetti/noforgetti/releases/latest). On a Windows on ARM laptop (Snapdragon, for example) take the `arm64` file.
2. **Double-click it** and click **Install**. No admin rights needed.
3. **Join your next call.** That's it.

Updates arrive by themselves and wait until your meeting is over.

> [!NOTE]
> The exe doesn't carry a paid code-signing certificate yet, so Windows SmartScreen may say *Windows protected your PC*. Click **More info**, then **Run anyway**. Want to be sure the file is genuine? Each release is signed with the project's own key; [here's how to check it](docs/GUIDE.md#verify-release-signatures). [Code signing policy](CODE_SIGNING_POLICY.md)

## Questions

<details>
<summary><b>Is it okay to record my colleagues?</b></summary>
<br>
That depends on where you are, and in many places everyone in the call has to agree. Noforgetti helps: it can remind you when a recording starts, and a ready-made sentence for the meeting chat is one click away. Telling people is still up to you.
</details>

<details>
<summary><b>Does anything get uploaded?</b></summary>
<br>
No. Recording and transcription stay on your PC. The only exception is a summary you ask for with ChatGPT or an API key: then the <i>text</i> of that meeting goes to the provider you picked. Never the audio. With Ollama even that stays local.
</details>

<details>
<summary><b>How is it different from Otter.ai, Fireflies.ai or tl;dv?</b></summary>
<br>
Cloud note-takers typically join your call as a bot or upload the audio to their servers, and you need an account with them. Noforgetti records on your own PC, transcribes there with local models, and nobody else sees the audio. It is free and open source. In exchange it runs on Windows only for now, and it tells your own voice apart from everyone else's rather than naming each speaker.
</details>

<details>
<summary><b>Teams can transcribe too. Why bother?</b></summary>
<br>
Teams only does it when your licence, your admin and the organiser all allow it, and the transcript lives in someone else's cloud. Noforgetti works in every call you join, whatever the app, and the notes are files on your own disk.
</details>

<details>
<summary><b>Will it run on my PC?</b></summary>
<br>
Very likely. You need Windows 10 (version 1809 or later) or Windows 11. The default model is happy on an ordinary laptop; the most exact one wants 16 GB of memory, and Whisper likes a graphics card.
</details>

<details>
<summary><b>Which languages?</b></summary>
<br>
For transcription: 25 European languages with the default model, 99 with Whisper, Chinese, Cantonese, Japanese and Korean with SenseVoice, and more than 1,600 with Omnilingual. The app itself speaks English and German.
</details>

<details>
<summary><b>Mac? Linux?</b></summary>
<br>
Not yet, but it's coming, Mac first. The window is already built so it can move to other systems. See the <a href="ROADMAP.md">roadmap</a>.
</details>

<details>
<summary><b>Is Noforgetti actively maintained?</b></summary>
<br>
Yes. It is actively developed, with regular releases that the app installs by itself. The <a href="CHANGELOG.md">changelog</a> lists what shipped, the <a href="ROADMAP.md">roadmap</a> what comes next, and bugs and ideas go to the <a href="https://github.com/noforgetti/noforgetti/issues">issues</a>.
</details>

<details>
<summary><b>How do I report a problem or suggest a feature?</b></summary>
<br>
In the app: <b>Send feedback</b> in the window or the tray menu. A problem or praise goes straight to us, no account needed, with the app version, Windows version and architecture attached so we can help faster. Ideas go to <a href="https://github.com/noforgetti/noforgetti/discussions/categories/ideas">GitHub Discussions</a>, where everyone can vote; the most wanted ones go on the <a href="ROADMAP.md">roadmap</a>.
</details>

<details>
<summary><b>Does it cost anything?</b></summary>
<br>
No. If you use summaries through ChatGPT or an API key, that runs on your own plan or account, so any costs there are between you and the provider.
</details>

More answers, every setting and the command line are in the [full guide](docs/GUIDE.md).

## Join in

Found a bug, have an idea, want to translate? Very welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to get started, and issues labelled [`good first issue`](https://github.com/noforgetti/noforgetti/labels/good%20first%20issue) are a nice way in. Security problems please go privately, as described in [SECURITY.md](SECURITY.md).

Noforgetti is free and open source, with no ads, no account and no investor behind it, because good tools should belong to everyone. If it has ever cleared your head after a call, [give something back](https://noforgetti.com/donate) and help it grow, for everyone who uses it.

<a href="https://github.com/noforgetti/noforgetti/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=noforgetti/noforgetti" alt="Everyone who has contributed to Noforgetti" />
</a>

<br><br>

<a href="https://star-history.com/#noforgetti/noforgetti&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=noforgetti/noforgetti&type=Date&theme=dark">
    <img src="https://api.star-history.com/svg?repos=noforgetti/noforgetti&type=Date" alt="Star history of Noforgetti" width="600">
  </picture>
</a>

## Thanks

Noforgetti grew out of **[teams-meeting-scribe](https://github.com/edandersen/teams-meeting-scribe)** by [Ed Andersen](https://github.com/edandersen), who wrote the call detection, the two-track recording and the first transcription pipeline. The model list and the self-updater took ideas from **[Handy](https://github.com/cjpais/handy)** by CJ Pais. Speech recognition runs on [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and [whisper.cpp](https://github.com/ggml-org/whisper.cpp), with models by Moondream and NVIDIA, Cohere, Alibaba's Tongyi Lab, Meta and OpenAI. The [full credits](docs/GUIDE.md#credits) list every project and licence.

[MIT](LICENSE). Copyright (c) 2026 Ed Andersen. Copyright (c) 2026 Noforgetti contributors.
