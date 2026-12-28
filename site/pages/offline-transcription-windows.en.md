---
id: offline-transcription-windows
slug: offline-transcription-windows
title: Offline transcription software for Windows
description: Transcribe calls and audio files offline on Windows: no cloud, no account, one switch blocks every connection. Free for you.
kind: solution
updated: 2026-12-28
---

Noforgetti turns speech into text on your Windows computer without the internet. That goes for calls in Teams, Zoom, Google Meet and other apps as much as for audio and video files. After the one-time download of the speech model, recognition runs entirely on your computer, and Offline mode makes sure Noforgetti opens no connection at all. You need no account. It is free for you.

## Set it up to work without the internet

1. Install Noforgetti while you still have the internet. On first start it downloads the Parakeet speech model, about 670 MB.
2. If you want summaries offline, download the built-in model under *Settings → Summary*. Qwen 3.5 comes in two sizes: 4B, about 3 GB, needs 8 GB of RAM; and 9B, about 5.7 GB, needs 16 GB and makes fewer things up.
3. Turn on **Offline mode** under *Settings → Privacy*. It stops updates, model downloads, licence renewal, feedback and crash reports, and switches off ChatGPT and API keys.
4. From now on Noforgetti transcribes calls and files, summarises and answers questions about your notes, all on the computer.

Download every model you need before turning on Offline mode, because it stops downloads too.

## How to check that nothing goes out

Every connection Noforgetti can open at all is listed with its purpose and switch under [What goes online](@help-connections). With Offline mode on you can confirm it in Windows Firewall or a tool such as Resource Monitor. Notes are text files in a folder of your choice, `Documents\Noforgetti` by default.

## What the computer needs

- **Transcription:** runs on the processor; no graphics card needed. As a rule of thumb an hour of audio takes about twelve minutes on a current laptop with Parakeet.
- **Summaries on the computer:** 8 GB of RAM for the smaller model, 16 GB for the larger one.
- **Windows:** Windows 10 and 11.

## Where a cloud service is better

Large cloud models often write smoother summaries than a model running on a laptop. If that matters more for your calls than privacy, you can pick your ChatGPT subscription or an API key in Noforgetti. Then the text of the note goes to that provider, never the recording. Transcription always stays on your computer.

Windows' own dictation (`Windows + H`) is meant for typing, not for recording calls or transcribing files.

## Frequently asked questions

### Which languages work offline?

Parakeet recognises 25 European languages by itself. For other languages pick Whisper (99 languages), Cohere Transcribe (14 languages, needs 16 GB) or Omnilingual (more than 1,600 languages) under *Settings → Transcription → Speech model*. You download these once too and use them offline afterwards.

### Does it work with files?

Yes. Drop MP3, M4A, WAV, MP4 and many more formats into the window. More under [Transcribe audio files](@transcribe-audio-files).

### And on the Mac?

Noforgetti also runs on Macs with Apple silicon, from macOS 14.6, and works offline there in the same way.
