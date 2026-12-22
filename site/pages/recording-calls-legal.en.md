---
id: recording-calls-legal
slug: recording-calls-legal
title: Recording a call: when is it allowed?
description: Recording a call without everyone's consent is a criminal offence in Germany (§ 201 StGB). How to ask, and what applies to customer calls.
kind: solution
updated: 2026-12-18
---

In Germany you may record a call only if everyone whose words are recorded agrees. Recording the privately spoken word of others without their consent is a criminal offence under § 201 StGB (*Verletzung der Vertraulichkeit des Wortes*). That holds even if all you want in the end is a transcript, because according to the GDD, with most transcription tools even storing the audio briefly counts as recording. So ask at the start, record only after a clear yes, and stop if anyone objects. This applies even if you take part in the conversation yourself, and anyone who uses or passes on a recording made that way can also commit an offence (§ 201 (1) StGB). If the recording or transcript contains identifiable people, the GDPR applies on top. This page explains what that means in practice and how Noforgetti helps you ask. It is information, not legal advice.

## What § 201 StGB says

[§ 201 StGB](https://www.gesetze-im-internet.de/stgb/__201.html) makes it a criminal offence to record the non-public spoken word of another person without authorisation. For a phone call or a video call, that means getting the consent of everyone you record before you start.

## Transcribing without consent?

The GDD (a German association for data protection) published a short paper on transcribing conversations in January 2026 ([GDD Kurzpapier 4](https://www.gdd.de/wp-content/uploads/2026/01/GDD-Kurzpapier-4-Gespraechstranskription.pdf), in German). It makes two points that matter for transcription tools:

- With most transcription tools, even storing the audio temporarily counts as recording. A tool that records, transcribes and then deletes the audio still records.
- Under criminal law, consent by conduct is widely held to be enough, for example when someone keeps talking after a clear notice that the call is recorded (GDD paper, section 4.2). Silence without a prior, clear notice is not consent. Data protection law requires explicit, documented consent or another legal basis under Art. 6 GDPR.

According to this view, even a transcript whose audio is deleted straight away needs the consent of everyone whose words are in it.

## How to ask

At the start of the call, say it out loud and wait for a yes:

> Is everyone OK with me recording this call on my computer for my notes?

In a video meeting, also write it in the chat, so it is on record. Noforgetti's ready-made sentence for the chat reads:

> Heads-up: I'm recording this call and transcribing it on my computer, for my own notes only. Is that OK with everyone?

For planned meetings you can put a notice into the invitation, for example:

> With your consent I will record this conversation and transcribe it only on my own computer to take notes. I delete the recording after transcription and the transcript once I no longer need it. Nothing is passed on to anyone else. If you do not agree, just tell me and I will not record.

The sentence about deletion is true if you set *Keep audio* to *Never*. With the default of 30 days, name the period that applies. On a plain phone call there is no chat, so the spoken question at the start is what counts. If you use a cloud service for summaries, say so in the notice too, because the transcript then goes to that provider.

## How Noforgetti helps you ask

- When a call is detected, a small card says *Meeting detected* and asks **Keep** or **Discard**. Its link **Copy the notice for the chat** puts the sentence above on the clipboard. *Copy the notice for the chat* in the icon's menu does the same.
- You can reword the sentence under *Settings → Privacy*, for example to add a deletion period. The switch *Remind me when a recording starts* is there too (off by default); it puts the line "Does everyone know?" on the card.
- With the mode **Always record** no card appears, only the small display. Tell everyone at the start and wait for a yes.
- If someone says no, **Discard** on the card deletes everything recorded so far. That also works late in the call: *Discard recording…* in the icon's menu, or `Ctrl + Alt + F10`, deletes the whole recording after a confirmation.

One thing to know about the default: in the mode **Ask first**, recording starts as soon as Noforgetti detects a call, that is, before anyone has answered. The part up to the yes is then recorded without consent, even if you discard it afterwards. If you do not answer, the recording goes on, and the note is written at the end. If that is not acceptable for you, choose **Only by hand** under *Auto-record → When a call starts*, and start the recording after the yes with **Record**, with *Start recording* in the icon's menu, or with `Ctrl + Alt + R`.

## Customer calls and the GDPR

Recordings and transcripts of identifiable people are personal data under the GDPR. For customer calls that means:

- You need a legal basis (Art. 6 GDPR), and you have to inform the people concerned (Art. 13).
- Keep the recording and the transcript no longer than necessary (Art. 5 (1) (e)) and delete them when someone asks (Art. 17).
- Check customer contracts and NDAs before you record. Some forbid it.
- A summary with ChatGPT or another cloud provider sends the transcript to that provider. Do that only when the customer and your organisation agree. For an online summary you need a contract with the provider under Art. 28 GDPR. If you are bound to professional secrecy (doctor, lawyer, tax adviser, psychotherapist), passing a conversation text to an online provider is a disclosure to a third party (§ 203 StGB) and is allowed only with consent or with a contract that binds the provider to secrecy (§ 203 (3) and (4) StGB, § 43e BRAO for lawyers, § 62a StBerG for tax advisers). With the built-in model or Ollama, the summary is written on your computer.

By default Noforgetti keeps the audio of a recorded call for 30 days after the note is written, so you can listen again. With *Keep audio* set to *Never*, it deletes the audio as soon as the note is written. The note stays in your folder until you delete it.

## Colleagues and employers

If your company introduces Noforgetti for its staff, the works council usually has a say, because a tool that can monitor behaviour or performance is subject to co-determination (§ 87 (1) no. 6 BetrVG). For systematic recording at work, a data protection impact assessment may be required (Art. 35 GDPR). Details in [AI meeting minutes and the GDPR](/gdpr-meeting-transcription/).

## Recognising voices

Telling speakers apart within one call stores nothing beyond the note. **Recognise voices** is different: it keeps a voiceprint, which is biometric data under Art. 9 GDPR and generally needs the person's explicit consent. It is off by default. Save only voices of people who agreed, and remove a voice with **Forget** under *Settings → Transcription → Stored voices* as soon as someone asks.

## Calls with people in other countries

Rules differ from country to country. Some allow recording with the consent of one party, others need everyone's. Check before you record people in other countries. When in doubt, ask everyone.

## FAQ

### Is it a criminal offence to record a call?

Without the others' consent, yes, in Germany under § 201 StGB. So get the consent of everyone you record beforehand.

### Is it enough to post a notice in the chat?

Under criminal law, consent by conduct is widely held to be enough, for example when someone keeps talking after a clear notice that the call is recorded (the GDD says so in its paper, section 4.2). Silence without a prior, clear notice is not consent. Data protection law requires explicit, documented consent or another legal basis under Art. 6 GDPR. Do not rely on the weaker variant: ask and wait for a yes.

### May I record if I only keep the transcript?

Consent is still needed. According to the GDD, with most transcription tools even temporary storage of the audio counts as recording.

### What if someone says no halfway through?

Click **Discard** on the card while it is still there. After that, use *Discard recording…* in the icon's menu or `Ctrl + Alt + F10`. Both delete the whole recording, also what was recorded before.

### Does anyone see that Noforgetti is recording?

No. No bot joins the call and the meeting app shows nothing. That is why you have to say it yourself, and why Noforgetti gives you the sentence for the chat.

### Is this legal advice?

No. This page describes the legal situation in general and what Noforgetti does. For your own case, ask a lawyer or your data protection officer.

## Download

Get Noforgetti from the [latest release](https://github.com/noforgetti/noforgetti/releases/latest) and follow the [help](/help/). The consent sentence is ready on the first call.
