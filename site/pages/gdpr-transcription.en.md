---
id: gdpr-transcription
slug: gdpr-meeting-transcription
title: AI meeting minutes and the GDPR: what stays local
description: What stays on your computer with local transcription, what can leave it, and what consent, Art. 13 GDPR and the works council mean.
kind: solution
updated: 2026-12-30
---

Noforgetti records and transcribes calls on the user's own computer ({{os}}). On its own, audio never leaves the computer. There is no Noforgetti server for calls and no account, so the publisher never receives recordings or transcripts. On its own, Noforgetti goes online for three things: the one-time download of the speech models, the daily check for a new version, and, with a licence that has an end date, the renewal shortly before it runs out, which sends nothing but the licence ID. The calendar joins them if someone connects theirs with a link. Whoever wants no connection at all switches on offline mode. A transcript leaves the computer in one case only: when the user picks ChatGPT or another cloud provider for summaries. This page explains what that means for data protection under the GDPR. It is information, not legal advice.

## What stays on the computer

| Data | Where | Leaves the computer? |
|---|---|---|
| Audio of a recording | Two audio tracks in `%APPDATA%\Noforgetti\recordings`. Kept for 30 days after the note is written by default, adjustable to never, 7, 30, 90 days or forever. With *Never*, deleted as soon as the note is written | No, never on its own |
| Transcripts and notes | A notes folder the user chooses, by default `Documents\Noforgetti` | Only if that folder is synced (a synced Documents folder counts too), or the user picks a cloud summary provider |
| Settings | `%APPDATA%\Noforgetti\settings.json` | No. Only the name, the word list and the user's own template go to the cloud provider with a summary, if one is chosen |
| API keys, the ChatGPT sign-in and the links of connected calendars | In the data folder `%APPDATA%\Noforgetti`, encrypted for the signed-in user | A key or link goes only to its own provider |
| Who was shown in the window of Teams, Zoom and Google Meet, who spoke and whether the user was muted (can be switched off) | `window.jsonl` next to the recording, as long as the audio | Never |
| Saved voices (off by default) | `%APPDATA%\Noforgetti\voices.json` | Never |
| Log | `%APPDATA%\Noforgetti\logs`. It holds no transcript text but may hold call titles. Rotated at 5 MB, one older file is kept | Only cleaned, and only if the user attaches it to feedback or has allowed crash reports (off by default) |

Noforgetti's window is part of the program, not a web page. It loads nothing from the internet. Noforgetti reads the title of the meeting window to name the note. In Teams, Zoom and Google Meet it also sees in the window who is speaking and whether you are muted; you can switch that off. It reads your calendar only if you connect it. It does not read chats.

## What can leave the computer, and when

| When | Where to | What is sent |
|---|---|---|
| First start, when another model is chosen, or when the user downloads the built-in summary model | `huggingface.co`, `github.com` | Nothing about the user; the model files are downloaded |
| Once a day, can be switched off | `github.com` | Nothing about the user; a small piece of version information is read |
| Shortly before a licence with an end date runs out | `license.noforgetti.com` | The licence ID |
| Only with a calendar connected by link: at the start, every 15 minutes and when a recording starts | The server in the calendar link | The request for the link, nothing else |
| Only when a summary runs with ChatGPT or an API-key provider | OpenAI, or the provider the user chose | Title, times, the user's own notes, the transcript, the word list, the user's name and the names of the people the calendar says were invited |
| Only when the user clicks **Send** in the feedback window | Sentry, hosted in the EU | The message and the facts shown before sending |
| Only when the user has switched on *Send crash reports* (off by default) | Sentry, hosted in the EU | A crash report without names, recordings or transcripts |

As with any web request, these servers see the computer's IP address. There are no analytics or usage statistics. Translate, Ask and the suggested titles and names use the same provider as summaries, so with a local provider they stay on the computer as well. A question to the notes sends the title, date, people, summary and excerpts of the matching notes to an online provider; a question about a single conversation sends its whole text.

*Settings → Privacy → What goes online* lists these connections with their state. **Offline mode** there switches all of them off: no update check, no model downloads, no licence renewal, no feedback and no online summary. Requests to the user's own computer, for example to Ollama, stay allowed.

Summaries are optional: everyone decides at the first start, and on strong computers the switch is already on there. IT can fix it by rule. The built-in model and Ollama write them on the computer; an OpenAI-compatible server run by the company keeps them inside the company. Summaries are marked as AI-generated in the note.

## Why local processing matters for the GDPR

Recordings and transcripts of identifiable people are personal data, wherever they are processed. Local processing changes who else handles them. With Noforgetti, no service receives the conversation as long as summaries stay local. There is no copy in a cloud and no transfer to another country.

Your data protection officer will still ask a few questions, and the facts behind the answers are short:

- The publisher has no access to recordings, transcripts or the computer. There is no server that call data passes through and no remote access, and the app sends no telemetry. This is the basis for the question whether a data processing agreement (AVV) is needed.
- Updates are checked against a SHA-256 hash and a signature before they are installed.
- API keys and the ChatGPT sign-in are stored encrypted for the signed-in user.
- If summaries with a cloud provider are allowed, that provider receives the transcript under its own terms. IT can fix the provider by rule or force offline mode. Without such a rule, the requirement belongs in a written instruction.

For the record of processing activities this means: Noforgetti adds no recipients of call content, apart from the provider chosen for summaries, if any.

## Consent and information

Under the GDPR you need a legal basis for recording and transcribing (Art. 6), you have to inform the people concerned (Art. 13), keep the data no longer than necessary (Art. 5 (1) (e)) and delete it on request (Art. 17). The legal basis for processing employee data is Art. 6 GDPR; whether § 26 (1) sentence 1 BDSG can be applied alongside it is disputed after the CJEU ruling C-34/21 and uncertain in practice. In Germany, recording the non-publicly spoken word of others without their consent is also a criminal offence (§ 201 StGB); see [Recording a call: when is it allowed?](/recording-calls-legal/).

Noforgetti helps with the practical part:

- In the mode **Ask first**, recording runs from the start, before anyone has answered, and on every call a card asks whether to keep the recording. **Discard** deletes it at once; the part until then was still recorded without consent. That also works late in the call: *Discard recording…* in the icon's menu, or `Ctrl + Alt + F10`, after a confirmation. Choose **Only by hand** if nothing may be recorded before everyone has said yes.
- The card has a link that copies a ready-made notice for the meeting chat. The wording can be changed under *Settings → Privacy*. The switch *Remind me when a recording starts* (off by default) also puts the line "Does everyone know?" on the card.
- With the mode **Only by hand**, nothing is recorded unless the user starts it. *Pause auto-record* in the icon's menu stops detection for an hour, until tomorrow, or until it is switched back on.
- **Recognise voices** stores a voiceprint, which is biometric data under Art. 9 GDPR and generally needs the person's explicit consent. It is off by default. When it is on, Noforgetti also keeps the voiceprints of a new note's unnamed speakers for 90 days, so they can be saved when you name them. Telling speakers apart within one call stores nothing beyond the note, and it can be switched off as well, leaving only the two tracks *Me* and *Participants*.

The GDD, a German association for data protection, published a [concept for AI meeting minutes](https://www.gdd.de/wp-content/uploads/2026/06/KI-Protokoll_Version_1_2_2026-06-09.pdf) in June 2026 (version 1.2). Among other things, it recommends opt-in for external participants, an emergency stop, no-go zones such as works council meetings and personnel or BEM talks, separating speakers only by channel or metadata, no voice profiles and keeping audio for at most 72 hours. This is how Noforgetti fits: the two tracks are a separation by channel. Noforgetti deletes the audio as soon as the note is written when *Keep audio* is set to *Never*; the default is 30 days. **Discard**, *Discard recording…* and *Pause auto-record* in the icon's menu are the emergency stop. For no-go zones, use **Only by hand**, or for recurring meetings **Don't ask again for "…"** with the answer **Discard**.

In its [guide to AI transcription](https://www.baden-wuerttemberg.datenschutz.de/wp-content/uploads/2026/06/Leitfaden-Ki-Transkription-Gemeinderat-260611.pdf) from June 2026 (in German), the data protection commissioner of Baden-Württemberg prefers systems on the organisation's own premises or a sealed-off instance. The guide is written for municipal council meetings. By its reading, telling speakers apart does not count as biometric processing as long as it happens only within the session, no profiles are created and nobody is identified by their voice. That is Noforgetti's default setting.

## Data protection impact assessment

For systematic recording at work, a DPIA (data protection impact assessment) may be required (Art. 35 GDPR). Plain transcription is not on the supervisory authorities' mandatory list. But when several criteria meet, such as confidential content, employees as data subjects and new technology, a DPIA is often needed (see the [DPIA list of the Berlin data protection commissioner](https://www.datenschutz-berlin.de/fileadmin/user_upload/pdf/dokumente/2018-BlnBDI_DSFA-nicht-oeffentlich.pdf), in German).

## Works council

In Germany, introducing a tool that can monitor employees' behaviour or performance is usually subject to co-determination by the works council (§ 87 (1) no. 6 BetrVG). According to the Federal Labour Court (BAG, 1 ABR 7/15), it is enough that a tool is suitable for monitoring; whether anyone uses it that way does not matter. Companies with a works council will therefore usually want a works agreement before rolling Noforgetti out. A works agreement must not fall short of the GDPR (CJEU C-65/23).

Settings that often go into such an agreement can be fixed by IT as rules, through Group Policy, Intune or a `policy.json` in `C:\ProgramData\Noforgetti`: the start mode, how long audio is kept, offline mode and the update check. The app shows fixed settings with a lock, and users cannot change them. Documents for data protection officers and works councils are collected in the [privacy pack](/privacy-pack/).

## Recommendations for companies

- Write down when Noforgetti may be used, and involve the data protection officer and, in Germany, the works council before the roll-out.
- Inform participants in every call, ideally in writing in the meeting chat, and stop recording if anyone objects.
- Set *Keep audio* to *Never*, or keep the retention short. A transcript is usually enough.
- Decide whether summaries with ChatGPT or an API-key provider are allowed, and which ones.
- Put the notes folder on an encrypted disk (BitLocker), with access limited to the user. A synced or shared folder means the sync service holds copies.
- Check customer contracts and NDAs; some forbid recording.

## FAQ

### Is Noforgetti GDPR compliant?

Compliance depends on how it is used: with a legal basis, informed participants and deletion in time. Noforgetti keeps the technical side simple, because recordings and transcripts stay on the computer unless the user picks a cloud provider for summaries.

### Do I need a data processing agreement (AVV) with Noforgetti?

According to the [short paper no. 13 of the German Data Protection Conference](https://www.datenschutzkonferenz-online.de/media/kp/dsk_kpnr_13.pdf) (in German), data processing on behalf of a controller exists only when access to personal data is necessary or cannot be ruled out, for example with support or remote maintenance. With Noforgetti the publisher has no such access, and call data passes through no third-party server. It is different if you send logs, audio or transcripts to support. For a cloud provider you allow for summaries, its own terms apply.

### Does Noforgetti send telemetry?

No. There are no analytics and no usage statistics. Crash reports go out only if someone has switched on *Send crash reports* (off by default), and feedback only when someone clicks **Send**.

### Can we make sure transcripts never leave the company?

Keep summaries on the built-in model, Ollama or a company-run OpenAI-compatible server. IT can fix the provider by rule and force offline mode, so no online summary runs. If the notes folder is synced to a cloud service, that service holds copies too.

### Where can I read every detail?

In the [privacy documentation](https://github.com/noforgetti/noforgetti/blob/main/docs/PRIVACY.md) on GitHub. The source code is public, so anyone can check what the program does.

## Download

{{get}} For a roll-out in a company, start with the [privacy pack](/privacy-pack/).
