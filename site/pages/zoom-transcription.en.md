---
id: zoom-transcription
slug: zoom-transcription
title: Transcribe Zoom meetings locally, no bot
description: Write Zoom meetings live and transcribe Zoom recordings afterwards, on your computer and without an upload. Free for you.
kind: solution
updated: 2026-12-18
---

Noforgetti transcribes Zoom on your own computer ({{os}}) in two ways. During a call it notices that Zoom uses your microphone, records your side and the other side as two tracks, and writes a note with who said what once you leave. For a recording you already have, you drag the MP4 or M4A file onto its window. Both use speech models that run on the computer, offline after a one-time model download, and no bot joins your meeting. The audio does not leave the computer. Noforgetti is free for you, privately and at your job.

## Writing Zoom meetings live

Noforgetti asks the system every 2 seconds whether Zoom is using a microphone. If so, it starts recording about 4 seconds into the call and usually stops a few seconds after you leave, at the latest after about a minute. This works for the Zoom desktop app and for Zoom in Edge, Chrome, Firefox, Brave, Opera, Vivaldi or Arc; a browser only starts a recording while one of its windows looks like a Zoom call.

The note is named after the Zoom window's title, or after the appointment if you connected your calendar. If neither gives anything usable, it is called *Zoom meeting*, and an optional summary later suggests a title from what was said. In the default mode **Ask first**, recording starts at once, before anyone has answered (so the part up to the yes is recorded without consent, even if you discard it; choose **Only by hand** if that is not acceptable), and a small card asks whether to keep it. **Discard** deletes everything recorded so far.

Your microphone is its own track, so your lines always carry your name (or *Me* if you entered none). The other side becomes *Participant 1*, *Participant 2* and so on; a single voice is called *Participants*. Click a name in the note to type who it is.

## Transcribing a Zoom recording afterwards

Any Zoom recording that is a file on your computer can be transcribed afterwards. Drag it onto the Noforgetti window, or click **Transcribe a file…** on the Conversations page.

| What you have | What to drop |
|---|---|
| A local Zoom recording | The MP4 video or the `audio_only.m4a` file next to it. The M4A holds only the sound and is smaller. Drop only one of the two, or you get two notes of the same call. |
| Separate audio files per participant (an option in Zoom's recording settings) | The folder with those files. Noforgetti takes the files that sit directly in it, without subfolders. Each file becomes its own note, titled with the file name, which starts with the person's name. Noforgetti does not merge them into one conversation. |
| A recording in Zoom's cloud | Download it first, then drop the file. |

A recording is one mixed track, so every voice gets a number, yours included. As a guide, an hour of audio takes about twelve minutes on a current laptop with the default model, and the app tells you so itself while it works. Details on formats and limits: [Transcribe audio files offline](/transcribe-audio-files/).

## Zoom transcription and privacy

Recording and transcription happen on your computer. Nothing is uploaded, there is no Noforgetti account, and Zoom learns nothing about the transcription. By default Noforgetti keeps the audio of a recorded call for 30 days after the note is written, so you can listen again. Under *Settings → Recording → Keep audio* you choose *Never* (then Noforgetti deletes it as soon as the note is written), 7, 30 or 90 days, or *Forever*. A Zoom recording you drag into the window stays where it is and is not changed.

A summary is optional. The built-in model and Ollama write it on the computer, while ChatGPT or an API-key provider receives the transcript if you choose one of them. If the transcript must not leave your computer, stay with the built-in model or Ollama. More in [AI meeting minutes and the GDPR](/gdpr-meeting-transcription/).

## Calls in other languages

Zoom calls are often international. Pick the model under *Settings → Transcription → Speech model* and the language above it under *Language of your meetings*. If you choose a new model, it downloads first, and the previous one stays active until the download has finished.

| Model | Languages | Good to know |
|---|---|---|
| Parakeet (default) | 25 European languages, detected as it goes | Fast on any computer and does not invent text. |
| Cohere Transcribe | 14, you set the language | Most accurate wording, especially in German. Needs 16 GB of memory and takes about four times as long as Parakeet. |
| Canary | German, English, Spanish, French, you set the language | Smooths over unclear passages instead of leaving gaps. |
| Whisper | 99 | Slow. On a bad line it can invent text. It is more reliable when you set the language. |
| Omnilingual | more than 1,600 | Writes lower case without punctuation. |

## Tell the others

No bot and no extra participant appear in the Zoom call, so nobody knows you are recording unless you say it. In Germany, recording without everyone's consent is a criminal offence (§ 201 StGB). The card at the start of the call has the link **Copy the notice for the chat**, which copies a ready-made sentence for the Zoom chat; you can reword it under *Settings → Privacy*. If anyone objects, **Discard** on the card deletes the recording at once. Later in the call, use *Discard recording…* in the icon's menu or `Ctrl + Alt + F10`, after a confirmation. The same applies to recordings you transcribe later: only use recordings of people who agreed to being recorded. More in [Recording a call: when is it allowed?](/recording-calls-legal/).

## FAQ

### Do I need a paid Zoom plan?

No. Noforgetti does not use Zoom's recording or transcription. It records the sound on your computer, so it works with whatever Zoom account you join with.

### Can I transcribe a Zoom recording afterwards?

Yes. Drag the MP4 or M4A file onto the Noforgetti window. The file stays where it is and is not changed.

### Does it work offline?

The transcription does, once the speech model is downloaded (about 670 MB for Parakeet). The Zoom call itself of course needs the internet.

### Which computers does Noforgetti run on?

On {{os}}. There is no phone app.

### What does it cost?

Nothing, for everyone, at work and in large organisations too; Noforgetti is open source. Organisations that want an invoice and support take the [organisation package](@business) for €39 per person and year. More in [Noforgetti for companies](/business/).

## Download

Get Noforgetti from the [latest release](https://github.com/noforgetti/noforgetti/releases/latest) and follow the [help](/help/). Your next Zoom call is then written down by itself.
