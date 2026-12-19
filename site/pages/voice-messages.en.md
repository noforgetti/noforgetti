---
id: voice-messages
slug: transcribe-voice-messages
title: Turn voice messages into text on your computer
description: Turn WhatsApp and Telegram voice messages into text on your computer: drop the file in, transcribe it locally, nothing is uploaded.
kind: solution
updated: 2026-12-18
---

To turn a voice message into text with Noforgetti, get the file onto your computer ({{os}}) and drag it onto the Noforgetti window. It reads WhatsApp voice messages (`.opus`), Telegram voice messages (`.oga` or `.ogg`), iPhone voice memos (`.m4a`) and the recordings of Android recorder apps (`.m4a`, `.wav`, `.3gp`, `.amr`). The text is written on your computer with a local speech model, so the message is not uploaded anywhere, and even a five-second message gets its own note. Noforgetti is free for you, privately and at your job.

## Step 1: get the file onto the computer

Noforgetti works with files. It cannot reach into WhatsApp or your phone, so the voice message first has to arrive on the computer as a file. How that works depends on the app and the phone, and menus change with app updates. These are the usual ways.

### WhatsApp

Press and hold the voice message in the chat and look for **Share** (on an iPhone it sits behind **Forward**). Send the file to yourself by email, save it to OneDrive, Google Drive or iCloud Drive, or use whatever you normally use to move photos to the computer.

For many messages at once, export the chat: in the chat's menu, **Export chat** with media creates a ZIP file that holds the voice messages as `.opus` files. Unpack the ZIP on the computer and drop the folder onto Noforgetti.

### Telegram

In Telegram Desktop on the computer, right-click the voice message and save it as a file. On the phone, share it like any other file.

### iPhone voice memos

In the Voice Memos app, tap the recording, then the three dots, then **Share**. Save it to Files (iCloud Drive or OneDrive, for example) or send it by email. Voice memos are `.m4a` files, also with the lossless setting.

Layered recordings with two tracks, which recent iPhone Pro models can make, are saved as `.qta`. That format is not on Noforgetti's list.

### Android recorder apps

Recorder apps on Android usually save `.m4a` or `.wav`, older phones `.3gp` or `.amr`. Share the recording from the app, or connect the phone with a USB cable and copy the file from its recordings folder. Recordings in phone quality work too, though a clearer recording gives a better text.

## Step 2: drag it onto Noforgetti

Open the Noforgetti window from its icon next to the clock and drag the file onto it. You can also click **Transcribe a file…** on the Conversations page. Several messages, or the folder they are in, work as well; each becomes its own note, one after another, and a line with the progress appears in Conversations at once.

Calls that Noforgetti records by itself are discarded by default when they are shorter than 20 seconds (*Settings → Recording → Discard short recordings*), so a voice message recorded on the computer does not end up as a call. Files you add yourself skip that rule, which is why short messages get a note.

## What you get

A note with the text and a timestamp on each line. It is titled with the file name, which for voice messages is often a string of numbers and letters; rename the file before you drop it, or click the title in the note to change it.

A voice message usually has one voice, which appears as *Participants*. Click the name and type who it is. **Copy transcript** puts the spoken text on the clipboard, ready to paste into a reply, an email or a to-do list.

Noforgetti leaves the file where it is and does not change it. The note remembers its path, so you can play the message from the note. **Delete** in Conversations removes only the note; the file stays.

## Languages

Parakeet, the default model, covers 25 European languages and detects the language as it goes. For voice messages in other languages, choose another model under *Settings → Transcription → Speech model*:

| Language of the message | Model |
|---|---|
| English, German, French, Spanish and other European languages | Parakeet (default) |
| Chinese, Japanese, Korean, Vietnamese, Arabic | Cohere Transcribe (you set the language under *Language of your meetings*, needs 16 GB of memory) or Whisper |
| Hindi, Turkish and many more | Omnilingual (more than 1,600 languages) or Whisper (99 languages) |

Omnilingual writes in lower case without punctuation. Whisper is slow and can invent text on a poor recording.

## Privacy

The voice message stays on your computer. Speech recognition runs there, and nothing about the message is sent to Noforgetti or anyone else. Only if you summarise the note with ChatGPT or an API-key provider does the text go to that provider; the built-in model and Ollama work on the computer.

Someone else's voice message is their words. Keep the text to yourself unless the sender is fine with passing it on.

## FAQ

### Can Noforgetti read my WhatsApp messages directly?

No. It only reads files you give it. WhatsApp calls on the computer are a different matter: Noforgetti notices those and records them like any other call.

### Why did a recording start when I recorded a voice message in WhatsApp on the computer?

WhatsApp uses the microphone for voice messages too. Recordings shorter than 20 seconds are discarded by default, and **Discard** on the card throws away any longer false start. Each app can also be switched off under *Auto-record → Detected apps*.

### Does it work offline?

Yes, once the speech model is downloaded (about 670 MB for Parakeet).

### What does it cost?

Nothing for you, privately or at work in organisations with fewer than 250 people. Organisations with 250 or more people, organisations that hand Noforgetti out to their people, and the self-employed pay €39 per person and year (Business). More in [Noforgetti for companies](/business/).

### Does it run on the phone?

No, there is no phone app. Noforgetti runs on {{os}}.

## Download

Get Noforgetti from the [latest release](https://github.com/noforgetti/noforgetti/releases/latest) and follow the [help](/help/). More about formats, speed and limits: [Transcribe audio files offline](/transcribe-audio-files/).
