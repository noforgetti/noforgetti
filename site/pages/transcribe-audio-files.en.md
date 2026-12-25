---
id: transcribe-audio-files
slug: transcribe-audio-files
title: Transcribe audio files offline, free
description: Turn MP3, M4A, WAV or MP4 into text, right on your computer and offline too. No upload, no sign-up, free for you.
kind: solution
updated: 2026-12-25
---

Noforgetti turns audio and video files into text on your own computer ({{os}}). Drag a file or a whole folder onto its window, or click **Transcribe a file…** on the Conversations page, and you get a note with timestamps and the speakers told apart. It reads MP3, M4A, WAV, FLAC, OGG, WhatsApp and Telegram voice messages, MP4, MOV, MKV and the other formats listed below. Speech recognition runs on the computer with local models, so the file is never uploaded and you need no account. Noforgetti is free for you, privately and at your job.

## How to transcribe a file

1. Install Noforgetti. On first start it downloads the speech model once in the background (about 670 MB for Parakeet, the default). After that, transcription works offline.
2. Open the window from the Noforgetti icon next to the clock.
3. Drag one or more files onto the window. You can also drop a folder: Noforgetti then takes the audio and video files that sit directly in it, without its subfolders. If you prefer a dialog, click **Transcribe a file…** on the Conversations page and pick a file.
4. A line with the progress appears in Conversations at once, and the X cancels it. The files wait in a queue and are transcribed one after another. While it works, the icon shows an open ring.
5. Each finished file is in Conversations as its own note. A click on the title opens it.

## Which formats work

| Typical source | File types |
|---|---|
| Voice memos and recorder apps | M4A, AAC, WAV (24-bit too), MP3, 3GP, 3G2, AMR |
| WhatsApp and Telegram voice messages | OPUS, OGG, OGA |
| Music, podcasts, audiobooks | MP3, FLAC, OGG, WMA, AIFF, AIF, AIFC, M4B, MKA |
| Videos, screen and meeting recordings | MP4, M4V, MOV, MKV, WebM, AVI, WMV, ASF |

Noforgetti recognises the format by its content, not by its ending, so a voice message saved with an ending like `.ogg`, `.oga` or `.opus` works whichever it is. WMA, WMV, ASF and AVI are read through Windows' own media components, so they work on Windows only. From a video, Noforgetti uses only the sound.

## Transcribing a video

Noforgetti treats a video like an audio file. The note holds the spoken text with timestamps. With **Export** in the note you also get subtitles (SRT or WebVTT) from it, as well as Word and PDF.

## How long it takes

It depends on the computer and the model. As a guide, an hour of audio takes about twelve minutes on a current laptop with Parakeet, and the app tells you so itself while it works. Cohere Transcribe, the model with the most accurate wording, takes about twice as long with the graphics chip of a current laptop, and much longer without one. You can close the window meanwhile, Noforgetti keeps working in the background.

## Who said what

Most files are one mixed recording, so Noforgetti treats everyone in it like the other side of a call. With **Tell speakers apart** (on by default, under *Settings → Transcription*) the voices become *Participant 1*, *Participant 2* and so on, in the order they first speak. Your own voice gets a number too, because a file has no separate microphone track. If Noforgetti hears only one voice, it is called *Participants*. Click a name in the note and type who it is; the name then changes throughout the note.

If the left and the right channel hold one side of the talk each, as with call recorders and interviews with two clip-on microphones, Noforgetti notices it and listens to each side by itself. Then even two people talking at once stay apart.

Two similar voices on a poor phone line can still be mixed up in short replies.

## What you get

One note per file in your notes folder (by default `Documents\Noforgetti`), under `Meetings\<year-month>\`. The note takes the file name as its title and the file's last-changed date as its date, has a timestamp on every line and names the model that did the work. You can open it in the window or in any editor, for example Obsidian. If the end of a file is missing, for example after a broken download, the note says so above the text.

A click on a word plays the recording from there, a double-click on a line opens it for correcting. You can copy the transcript, translate it, export it to Word, PDF, subtitles or an interview transcript, and add a summary with **Summarise**. Summaries are optional and marked as AI-generated in the note. The built-in model and Ollama write them on your computer; if you pick ChatGPT or an API-key provider instead, the transcript goes to that provider. Later, the search box finds the note together with all your calls.

## Where your file stays

Noforgetti reads the file where it is. It does not move, rename or change it, and it never deletes it after transcribing. The note records the file's path in its frontmatter.

**Delete** in Conversations moves only the note to the bin. The file it was made from stays where it is.

## What does not work

- Copy-protected files, such as old iTunes purchases (`.m4p`), Audible audiobooks or protected WMA files.
- Damaged files. Noforgetti then says it could not read the file.
- Videos without a sound track. Noforgetti says the file has no audio.
- Formats that are not in the table, such as DSS and DS2 from dictation devices. Export them as WAV or MP3 in the dictation software first.

## FAQ

### Is it really free?

Yes, for everyone, at work and in large organisations too; Noforgetti is open source. Companies that want help by email and an invoice take a [support package](@business) from €290 a year. Nothing is ever locked. More in [Noforgetti for companies](/business/).

### Do I need an internet connection?

Once, to download the speech model. After that, transcribing files works offline. The file itself is never sent anywhere.

### Which languages does it understand?

Parakeet, the default, covers 25 European languages and detects the language as it goes. For other languages, pick a different model under *Settings → Transcription → Speech model*: Cohere Transcribe knows 14 languages, including Chinese, Japanese, Korean and Arabic, Whisper knows 99, and Omnilingual covers more than 1,600.

### Can I transcribe many files at once?

Yes. Drag them all onto the window at once, or drop the folder they are in. Each file becomes its own note.

### Which computers does Noforgetti run on?

On {{os}}.

### What if other people are on the recording?

Then their consent matters. Only transcribe recordings of people who agreed to being recorded, and pass the notes on only if they are fine with it. More on this in [Recording a call: when is it allowed?](/recording-calls-legal/).

## Download

Get Noforgetti from the [latest release](https://github.com/noforgetti/noforgetti/releases/latest) and follow the [help](/help/). Then drop your first file onto the window.
