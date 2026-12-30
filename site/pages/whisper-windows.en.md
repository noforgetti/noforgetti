---
id: whisper-windows
slug: whisper-windows
title: Whisper on Windows without Python or the command line
description: Use Whisper and Parakeet on Windows with one installer, no Python and no command line: transcribe files and calls locally. Free.
kind: solution
updated: 2026-12-28
---

Whisper is a well-known speech recognition model that can run on your own computer. On Windows, though, that often means installing Python, fetching packages and typing commands. Noforgetti ships Whisper and other models in an ordinary Windows app. You install it with a double click, drop a file into the window, or let it take notes in a Teams or Zoom call. Everything runs locally, with no account, and it is free for you.

## Which model for which language

Noforgetti has several models. Pick one under *Settings → Transcription → Speech model*.

| Model | Languages | When it fits |
|---|---|---|
| Parakeet | 25 European languages, detects the language itself | English, German and the other European languages. Fast and reliable. |
| Whisper | 99 languages | Languages Parakeet doesn't cover. Slower, and with poor audio it can make up text or switch language. |
| Cohere Transcribe 2 | 14 languages, including Chinese, Japanese, Korean | The most accurate wording. Runs on the graphics chip, needs 16 GB of RAM and takes about twice as long as Parakeet. |
| Omnilingual | more than 1,600 languages | Rare languages. Writes everything lower case and without punctuation. |

For European languages Parakeet is the better choice than Whisper: it is faster and stays in the right language even when the audio is choppy. As a rule of thumb an hour of audio takes about twelve minutes on a current laptop with Parakeet.

## Getting started

1. Install Noforgetti. On first start it downloads the speech model that suits your computer and your language best, 0.5 to 2.3 GB. Another model downloads as soon as you choose it.
2. Drop an audio or video file into the window, or a whole folder.
3. Noforgetti writes a note with timestamps and separated speakers. Export it as Word, PDF or subtitles (SRT, WebVTT).

Calls in Teams, Zoom, Google Meet, Webex and other apps are noticed by themselves and transcribed the same way, with no bot.

## For the command line

Noforgetti transcribes without a window too, one file, many, or a whole folder:

```powershell
Noforgetti.exe --transcribe interview.mp3 lecture.mp4 --out C:\Texts --format srt
```

`--format` is `md` (the default), `txt`, `srt`, `vtt`, `docx` or `pdf`. The name of a model after the files picks that model. A text that is already in the folder is skipped, so a long list can go on where it stopped. It uses the settings from the window, such as the language and telling speakers apart.

With `--mcp` Noforgetti offers your notes to an AI assistant on your computer. Noforgetti has no Python interface to the models themselves. If you need the raw models in your own programs, a library such as whisper.cpp serves you better.

## Is it really offline?

Yes, after the one-time model download. Offline mode under *Settings → Privacy* then blocks every connection. Everything Noforgetti exchanges with the internet is listed under [What goes online](@help-connections). More on working without a network under [Offline transcription on Windows](@offline-transcription-windows).

## Frequently asked questions

### Do I need a graphics card?

No. Speech recognition runs on the processor.

### Which files work?

MP3, M4A, WAV, FLAC, OGG, MP4, MOV, MKV and many more. The full list is under [Transcribe audio files](@transcribe-audio-files).

### What does it cost?

Nothing, for everyone, at work and in large organisations too; Noforgetti is open source. Companies that want help by email and an invoice take a [support package](@business) from €490 a year.
