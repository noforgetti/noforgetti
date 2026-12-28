---
id: webex-transcription
slug: webex-transcription
title: Transcribe Webex meetings, also as a participant
description: Take notes in Webex meetings on your own computer, without the host or admin switching on AI. No bot, no upload, free for you.
kind: solution
updated: 2026-12-28
---

In Webex, a participant does not decide whether notes are taken. The admin can switch Cisco's AI Assistant off, and in a meeting the summary and transcript are started by the host and co-hosts only, by default [2][3]. Noforgetti takes notes in Webex meetings on your own computer ({{os}}), no matter who runs the meeting. No bot joins, the audio stays on your computer, and it is free and open source.

## Why you don't always get a transcript in Webex

| What Webex sets | What it means for you |
|---|---|
| IT can switch the AI Assistant off in Control Hub [2]. | If IT has it off, there is no summary, whoever asks. |
| In a meeting the summary is off by default; at first only host and co-hosts may start and stop it [3]. | As a participant you can only ask for it. |
| Summary and transcript go to the host's account [3]. | In other people's meetings you get them only if the host shares them or the meeting belongs to a space you are in. |
| Webex lists German among the spoken languages for transcripts and summaries [1]; an admin help page still says in one place that summaries are English only [2]. | Whether your German meeting gets a German summary depends on the setup. |

## Taking notes in Webex with Noforgetti

Noforgetti notices when the Webex app or Webex in a browser uses your microphone and starts recording. In a browser, a call counts on Windows only while a window title shows it, on a Mac always. Your side and the other side land on two separate tracks: your words are *Me*, the others *Participant 1*, *Participant 2* and so on. Click a name in the note and enter who it is.

In the default **Ask first** mode, recording starts at once and a small card asks whether to keep it. **Discard** deletes everything recorded so far. If nothing may be recorded before a yes, choose **Only by hand**. When you hang up, the note with the full transcript is ready, with a summary, decisions and tasks if you like. The summary is written by the built-in model on your computer, or by ChatGPT or a provider of your choice if you set that up.

If you have a Webex recording as a file, drop it into the window. It becomes a note too, with the voices separated. More under [Transcribe audio files](@transcribe-audio-files).

## On a company computer

Noforgetti runs per user and needs no admin rights. If IT wants to roll it out, set rules or provide the speech models in advance, everything is under [Deploy in your organisation](@deploy). Help by email and an invoice come with a [support package](@business).

## Tell the others

No extra participant appears in Webex, and Webex shows nothing, because Noforgetti has nothing to do with Webex. So the others only learn from you that you are taking notes. In Germany, recording without everyone's consent is a criminal offence (§ 201 StGB), and many other countries require consent too. The card at the start has the link **Copy the notice for the chat** with a ready-made sentence for the Webex chat. More under [Recording calls: what is allowed?](@recording-calls-legal)

## Frequently asked questions

### Do I need a Webex licence with the AI Assistant?

No. Noforgetti uses neither Webex's recording nor its AI Assistant. It records the sound on your computer, so it works with any account you join with, also as a guest.

### How well does German work?

The default model Parakeet recognises German and 24 other European languages by itself, also when a meeting switches. Cohere Transcribe writes the most accurate wording; it uses the graphics chip and needs 16 GB of memory.

### Does the host see that I take notes?

No. That is why you say it yourself before you record.

## Sources

All pages opened and read on 2026-12-19.

1. Webex Help, Languages supported by Cisco AI Assistant. <https://help.webex.com/en-us/article/nhjwwfb/Languages-supported-by-Cisco-AI-Assistant>.
2. Webex Help, Customize Cisco AI Assistant and AI features in Control Hub. <https://help.webex.com/en-us/article/9dofjcb/Customize-Cisco-AI-Assistant-and-AI-features-in-Control-Hub>.
3. Webex Help (German), Webex App: Cisco AI Assistant in meetings. <https://help.webex.com/de-de/article/nyzkuik/Webex-App-%7C-Cisco-AI-Assistant-in-Besprechungen>.
