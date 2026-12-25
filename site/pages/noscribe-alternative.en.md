---
id: noscribe-alternative
slug: noscribe-alternative
title: noScribe alternative: record calls and transcribe them locally
description: noScribe and Noforgetti both transcribe on your computer. Noforgetti also records your calls. Compared, every statement with its source.
kind: solution
updated: 2026-12-25
---

noScribe and Noforgetti share what matters most: both transcribe on your own computer and nothing goes to a cloud. noScribe is a free program for research interviews that works on audio and video files you already have. Noforgetti records your calls itself, notices Teams, Zoom and other apps, and turns them into notes with tasks and a summary.

## Noforgetti vs noScribe

Every statement about noScribe comes from noScribe's own pages, listed under Sources with the date we read them (2026-12-19). Plans and prices change, so check noScribe's site before you decide. noScribe is free.

| | Noforgetti | noScribe |
|---|---|---|
| Where audio is processed and notes are stored | On your computer. After the one-time download of the speech model, transcription needs no internet, and Offline mode blocks every connection. | On your computer. According to its FAQ, noScribe keeps working with the network switched off [1][4]. |
| Bot in the call | None. Noforgetti records your microphone and the sound your computer plays, on two separate tracks. | None. noScribe does not record calls; it transcribes existing audio and video files [4]. |
| Account | None. | The pages name no account. The installer is about 3 GB because it contains the AI models [2][6]. |
| Meeting apps and devices | Notices calls in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp and other apps. Runs on {{os}}. Does not record on phones. | Windows 10 and later, macOS 14 and later on Apple Silicon, Linux, and a Docker image for servers [1][4][6]. No phones, no detection of meeting apps. |
| Price | Free for everyone, privately and at work, in organisations of any size; open source (GPL 3.0). Companies that want help by email and an invoice take a support package from €490 a year. Nothing is ever locked. | Free, open source under the GPL-3.0; donations welcome [1]. |
| Use of your data for training | Noforgetti uploads no audio and no transcripts. Only if you pick ChatGPT or an API key for summaries or questions, that text goes to the provider you chose. | Nothing leaves the computer [1][4]. |
| Languages | The default model recognises 25 European languages by itself, German included. Whisper knows 99, and Omnilingual covers languages the others miss. | Around 60 languages through Whisper, without a published list. There is a Whisper model tuned for German [1][5]. |
| Correcting | A click on a word jumps there in the audio. A double-click opens the line, `Ctrl + Space` plays the audio while you type, and `Ctrl + Z` takes a change back. A misheard name can be put right in the whole text with one click and is remembered. | An editor of its own that plays the audio while you correct [3][7]. |
| Export | A text file in your folder, plus Word, PDF, subtitles (SRT, WebVTT) and an interview transcript for programs such as MAXQDA. | HTML (opens in Word), TXT and WebVTT, with timestamps that suit MAXQDA [3][4]. |

## Where noScribe is better

- **Pauses and overlaps.** noScribe writes them into the transcript [3]. Noforgetti tells the voices apart and gives times, but marks neither pauses nor people talking at once.
- **Linux and servers.** noScribe runs on Linux and in Docker on a server [1][6]. Noforgetti takes many files at once from the [command line](@whisper-windows) too, but only on {{os}}.
- **Your own models.** You can plug in your own faster-whisper models [5].

## Who should pick which

Pick Noforgetti if your calls with customers, clients or patients should stay on your computer, if you want no bot and no account, and if you work on Windows. It is free and open source, at work and in large organisations too. If you want help by email and an invoice, take a [support package](@business).

Pick noScribe if your transcript has to show pauses and overlaps, or if you work on Linux.

## Switching from noScribe

Drop your finished transcripts (HTML or VTT) into the Noforgetti window. They become notes with speakers and times without being transcribed again, and play the audio if it is still there. Audio files dropped the same way each become a new note, see [Transcribe audio files](@transcribe-audio-files). Noforgetti records calls on your computer itself, which noScribe does not do [4]. Everything Noforgetti itself exchanges with the internet is listed under [What goes online](@help-connections). More comparisons are under [AI note taker without a bot](@ai-note-taker-without-bot).

## Sources

All pages opened and read on 2026-12-19.

1. noScribe, README on GitHub. <https://github.com/kaixxx/noScribe>. Checked 2026-12-19.
2. noScribe, Website. <https://noscribe.de/en/>. Checked 2026-12-19.
3. noScribe Docs, Usage. <https://noscribe.de/en/docs/usage/>. Checked 2026-12-19.
4. noScribe Docs, FAQ. <https://noscribe.de/en/docs/faq/>. Checked 2026-12-19.
5. noScribe Docs, Advanced options. <https://noscribe.de/en/docs/advanced-options/>. Checked 2026-12-19.
6. noScribe Docs, Download and installation. <https://noscribe.de/en/docs/download-installation/>. Checked 2026-12-19.
7. noScribe, Releases on GitHub. <https://github.com/kaixxx/noScribe/releases>. Checked 2026-12-19.
