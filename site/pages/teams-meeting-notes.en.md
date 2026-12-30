---
id: teams-meeting-notes
slug: teams-meeting-notes
title: Transcribe Teams meetings without Copilot
description: Noforgetti writes Teams meetings on your computer: no bot, no Teams recording, no Premium or Copilot licence. Free for you.
kind: solution
updated: 2026-12-30
---

Noforgetti writes notes of your Microsoft Teams meetings and calls on your own computer ({{os}}). It notices when Teams uses your microphone, records your side and the other side as two separate tracks, and after the call writes a note with timestamps and who said what. No bot joins the meeting, and Noforgetti does not use Teams' recording, transcription or Copilot, so it needs none of their licences and no setting from the organiser. Because Teams knows nothing about it, Teams also tells nobody: say that you are recording, and Noforgetti gives you a sentence for the chat.

## Why not use Teams' own transcript

Teams' built-in transcription depends on your organisation's licences and policies and on someone switching it on, in the meeting or beforehand in its settings. A saved transcript is kept in Microsoft's cloud. Noforgetti works in every Teams call you take on your computer, also as a guest in another company's meeting, and the note is a file on your computer. Summaries are optional and can be written on your computer too.

## How Noforgetti notices a Teams call

Every 2 seconds Noforgetti asks the system whether Teams is using a microphone right now. The new Teams app is recognised by its package name. Noforgetti does not look at Teams' windows for this, so a Teams update does not break detection.

- Recording starts about 4 seconds into the call and usually stops a few seconds after you leave, at the latest after about a minute.
- Teams in Edge, Chrome, Firefox, Brave, Opera, Vivaldi or Arc works too. Because browsers also use the microphone for dictation, on Windows a browser only starts a recording while one of its windows looks like a Teams call. On a Mac, any call in a browser counts.
- The note is named after your appointment if you connected your calendar, otherwise after the title of the Teams window, without extras like *Microsoft Teams*. If no usable title is there, the note is called *Teams meeting*, and a summary later gives it a title from what was said.
- Noforgetti reads no chats. From the Teams window it reads who is there, who is speaking and whether you are muted; you can switch that off under *Recording → Take names from the call*. On a Mac it is off until you switch it on there. It reads your calendar only if you connect it.

If you never want Teams calls recorded, switch Teams off under *Auto-record → Detected apps*.

## During the call

In the default mode **Ask first**, recording starts at once, before anyone has answered. The part up to the yes is then recorded without consent, even if you discard it afterwards; choose **Only by hand** if that is not acceptable. A small card says *Call detected · Teams* and asks **Keep** or **Discard**. **Discard** deletes everything recorded so far. If you do not answer, the card shrinks to a small display saying *Keep?* after 20 seconds, the recording goes on, and the note is written at the end. For a recurring meeting, tick **Don't ask again for "…"**: meetings with the same title are then always or never recorded without the card, depending on whether you chose **Keep** or **Discard**. You can see the remembered calls under *Auto-record → Remembered conversations* and forget them there.

The other modes are under *Auto-record → When a call starts*. With **Always record** no card appears, only the small display. With **Only by hand** nothing starts by itself.

The sheet of paper on the small display (*Take notes*) opens the Live page during the call. It shows what is being said a few seconds behind, as a preview. The finished note, with everyone told apart, comes after the call. You can type your own notes on that page. They end up in the note as a *My notes* section.

## The note after the call

Your microphone is its own track, so your lines always carry your name (or *Me* if you entered none). Noforgetti tells the voices on the other side apart on your computer and takes their names from the Teams window. Where it finds none, it writes *Participant 1*, *Participant 2* and so on. Click a name in the note to type who it is.

If you switch on summaries (*Settings → Summary*), the note gets a short summary with decisions, action items as checkboxes and open questions. The note marks it as AI-generated. A meeting with *Daily* in its title gets the stand-up template, one with *customer* the customer-call template. **Copy summary** puts it on the clipboard, so you can paste it into the Teams chat or an email. The summary is written on your computer with the built-in model or Ollama. If you choose ChatGPT or an API-key provider, that provider receives the transcript.

## Already have a Teams recording?

Teams saves meeting recordings as MP4 files in OneDrive or SharePoint. If you are allowed to download it (by default only organisers and co-organisers), drag the file onto the Noforgetti window. It becomes a note like a call, with the voices numbered. More in [Transcribe audio files offline](/transcribe-audio-files/).

## Tell the others

Nothing joins the meeting, so nobody sees that you are recording unless you say it. In Germany, recording a conversation without everyone's consent is a criminal offence (§ 201 StGB), and many other countries restrict it too.

The card that appears when the call starts has a link, **Copy the notice for the chat**. It puts this sentence on the clipboard, ready to paste into the Teams chat:

> Heads-up: I'm recording this call and transcribing it on my computer, for my own notes only. Is that OK with everyone?

The entry *Copy the notice for the chat* in the icon's menu does the same. You can reword the sentence under *Settings → Privacy*. If someone objects, **Discard** on the card deletes the recording at once. That also works late in the call: *Discard recording…* in the icon's menu, or `Ctrl + Alt + F10`, deletes the whole recording after a confirmation. More in [Recording a call: when is it allowed?](/recording-calls-legal/).

## Using it at work

Noforgetti is free and open source, for you and for your whole organisation, whatever its size. If you want help by email and an invoice, take a support package from €490 a year. Nothing is ever locked. More in [Noforgetti for companies](/business/). IT can fix settings for everyone, for example through Group Policy or Intune; the app shows a lock on fixed settings. IT can also place a support package's licence file once for all users of a computer.

In Germany, introducing a tool that can monitor employees' behaviour or performance usually needs the works council's agreement (§ 87 (1) no. 6 BetrVG). See [AI meeting minutes and the GDPR](/gdpr-meeting-transcription/) and the [privacy pack](/privacy-pack/).

## Limits

- The call has to run on this computer. Teams on your phone is not recorded.
- The sound of the call has to play on the device Noforgetti records. If your microphone delivers nothing for a minute, you get a warning. If your microphone hears you but nothing arrives from the others for 2 minutes, you get one too.
- If several of you sit in one room and hardly anything comes from the call, Noforgetti also tells the voices at the microphone apart. Otherwise your microphone counts as you.
- Noforgetti runs on {{os}}.

## FAQ

### Do I need Teams Premium or a Copilot licence?

No. Noforgetti uses none of Teams' recording, transcription or AI features. It records the sound on your computer.

### Does it work with a personal Teams account?

Yes. Teams itself records with a personal account only if you have a Microsoft 365 subscription, and the recording [expires after 30 days](https://support.microsoft.com/en-us/teams/personal/meetings-calls/manage-meeting-and-call-recordings-in-microsoft-teams-personal). Noforgetti needs no subscription, and your note stays until you delete it.

### Does the organiser have to allow it?

No setting in Teams is involved. You still need everyone's consent to record.

### Do the others see that I am recording?

No. Teams shows nothing, because Noforgetti is not part of Teams. That is why the card offers a notice for the chat.

### Does it work with Teams calls as well as meetings?

Yes. Noforgetti reacts whenever Teams uses your microphone, so one-to-one calls are recorded like meetings.

### Does the meeting go to Microsoft or to Noforgetti?

No. The recording and the transcript stay on your computer. Only a summary with ChatGPT or an API-key provider sends the transcript to that provider.

## Download

{{get}} Then join your next Teams meeting.
