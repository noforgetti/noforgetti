<h1 align="center">Noforgetti</h1>

<h3 align="center">You talk. Noforgetti takes notes.</h3>

<p align="center">
  It notices your calls, writes down every word on your own computer and, if you like, adds a short summary. No bot joins the call, nothing is uploaded, no account needed.
</p>

<p align="center">
  <a href="https://github.com/noforgetti/noforgetti/releases/latest"><img src="docs/images/readme/button-en.png" alt="Download Noforgetti" width="278"></a>
</p>

<p align="center">
  <sub>Windows 10 and 11 · macOS 14.6 or later on Apple silicon · <a href="https://noforgetti.com">noforgetti.com</a> · <a href="README.de.md">Deutsch</a></sub>
</p>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/note-dark-en.png">
  <img src="docs/images/readme/note-light-en.png" alt="The Noforgetti window after the weekly planning with Mia: the summary on top of the note with what was decided, three action items and an open question." width="100%">
</picture>
<p align="center"><sub>After every call: the short version on top, the whole conversation below.</sub></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/history-dark-en.png">
  <img src="docs/images/readme/history-light-en.png" alt="The list of conversations in Noforgetti: calls grouped by day, each with its title, app, length and time." width="100%">
</picture>
<p align="center"><sub>Every call in one place, searchable, with the audio to play back.</sub></p>

<img src="docs/images/readme/note-mac-en.png" alt="The same note in Noforgetti on a Mac." width="100%">
<p align="center"><sub>The same on a Mac.</sub></p>

## What it does

- **Notices calls and records them** from the first second, and asks whether to keep the recording. Your microphone and what the computer plays are two tracks, and the voices on the other side are told apart, so every line says who spoke.
- **Writes it down on your computer** with one of five speech models: Parakeet, Cohere Transcribe 2, Canary, Omnilingual (1,600+ languages) and Whisper. Works offline once the model is downloaded. Drag in audio or video files too.
- **Plain Markdown notes** in a folder you choose, ready for Obsidian or any editor. History, search, playback, export to Word, PDF and subtitles.
- **Optional summaries** with decisions, action items and open questions: by a built-in model on your computer, Ollama, your ChatGPT plan or an API key. Ask questions across all your calls, translate notes, and let an AI assistant read them through the built-in MCP server.
- **Hard to lose a call:** crash-safe recording, a warning when your microphone is muted, updates that wait until the call is over and are checked against a signature.
- **For IT:** on Windows one command installs it for everyone on a computer (Intune, RMM, Group Policy) and ADMX templates fix any setting; on the Mac a rules file does. An offline mode, a [deployment guide](https://noforgetti.com/deploy/).
- **Completely offline if it has to be:** a package with app and models for computers that never go online, or models downloaded elsewhere and brought in ([how it works](https://noforgetti.com/help/offline/)).

## Works with

Microsoft Teams, Zoom, Google Meet, Webex, GoTo, Skype for Business, Jitsi, Whereby, 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram and Discord. Also in the browser for the big ones. On the Mac: Teams, Zoom, Webex, FaceTime, Slack, WhatsApp and more, and calls in any browser.

**And everything else with one click:** start a recording by hand, from the icon next to the clock or in the menu bar, or with a shortcut.

## Get it

Version 1.0 is coming soon. Every file will then be on the page of the [latest release](https://github.com/noforgetti/noforgetti/releases/latest).

**Windows:** Download `Noforgetti-<version>-x64.exe` (`arm64` for Windows on ARM), double-click it and answer **Yes** to install. No admin rights needed.

**Mac:** Open `Noforgetti-<version>-mac.dmg` and drag Noforgetti into the Applications folder. At the first start macOS asks for the microphone and for the sound of the call; both are needed.

The Windows file has no paid code-signing certificate yet, so SmartScreen may warn on the first start: **More info**, then **Run anyway**. Releases and updates carry the project's own signature; how to check it is in the [code signing policy](CODE_SIGNING_POLICY.md).

## Pricing

**Free for everyone**, privately and at work, in organisations of any size. Open source under the [GNU GPL 3.0](LICENSE). Nothing is ever locked.

**Support packages for companies**, from €490 a year for the whole company: help by email straight from the developer, paid by invoice. The packages also pay for further development. The program is free for companies too. [Packages](https://noforgetti.com/business/#packages) · [Terms](SUPPORT-PACKAGE.md)

I build Noforgetti on my own, without investors. If it helps you, [chip in monthly from €3 or once, at an amount you choose](https://license.noforgetti.com/support): it pays for the server, the Windows code-signing certificate, the Apple developer account and the tools I build with. [Notices](NOTICE.md)

## Privacy

Audio, transcripts and notes stay on your computer. Without your choice, Noforgetti only downloads the speech models you pick and looks once a day for an update (switchable); there is no telemetry. A summary through an online service sends the text, never the audio, to the provider you chose.
[Every connection](https://noforgetti.com/help/what-goes-online/) · [Privacy policy](docs/PRIVACY.md)

## More

- [Help](https://noforgetti.com/help/) ([Deutsch](https://noforgetti.com/de/hilfe/)): getting started, recording, notes, summaries, troubleshooting
- [Deployment and rules for IT](https://noforgetti.com/deploy/) ([Deutsch](https://noforgetti.com/de/verteilen/))
- [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Architecture](docs/ARCHITECTURE.md) · [Third-party notices](THIRD-PARTY-NOTICES.md)

## Building from source

You need [Rust](https://rustup.rs) (stable). On Windows also the Visual Studio Build Tools with the C++ workload and the Windows SDK, on a Mac Apple's command line tools (`xcode-select --install`). On Windows in PowerShell:

```powershell
. .\scripts\rust-env.ps1          # finds the MSVC tools and fxc.exe (GPUI_FXC_PATH) for this shell
cargo test -p noforgetti-core     # unit tests, no audio device or model needed
cargo run -p noforgetti           # the app
```

On a Mac leave out the first line. `scripts/mac-bundle.sh` makes `Noforgetti.app`, which macOS wants before it lets the app hear a call.

On Windows run cargo from PowerShell, not Git Bash: Git's `link.exe` shadows MSVC's. More in [crates/README.md](crates/README.md). The [GPL](LICENSE) lets you read, build, change and pass on the code; a changed version you pass on needs its own name ([NOTICE.md](NOTICE.md)).

## Contributing

Bug, idea or translation? [CONTRIBUTING.md](CONTRIBUTING.md) explains how. Security problems go privately, see [SECURITY.md](SECURITY.md). Ideas and questions: [Discussions](https://github.com/noforgetti/noforgetti/discussions).

## Thanks

Noforgetti grew out of [teams-meeting-scribe](https://github.com/edandersen/teams-meeting-scribe) by [Ed Andersen](https://github.com/edandersen). Speech recognition runs on [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and [llama.cpp](https://github.com/ggml-org/llama.cpp) with models by NVIDIA, Cohere, Meta and OpenAI. Every library, model and licence is listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Copyright (c) 2026 the operator of Noforgetti; parts from teams-meeting-scribe (c) 2026 Ed Andersen, MIT.
