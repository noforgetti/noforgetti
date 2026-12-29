---
id: ai-note-taker-without-bot
slug: ai-note-taker-without-bot
title: "AI note taker without a bot: where your audio goes"
description: Bot, browser extension or app on your computer: how bot-free AI note takers work, where the audio goes and what you must tell people. With comparisons.
kind: solution
updated: 2026-12-29
---

Some people would rather not have an extra participant in the call who takes notes. So more and more tools take notes without a bot: they record the sound right on your computer. What happens to that sound afterwards differs a lot, though. This page explains the three ways note takers work and compares the well-known tools. Every statement about another vendor comes with its source on the comparison page for that vendor.

## Three ways to take notes in a call

1. **A bot joins.** The service sends its own participant into Zoom, Teams or Meet, and everyone sees it in the list. Audio and video go to the service, which transcribes in its cloud. Upside: it works even when you are not in the call.
2. **An app on your computer, transcription in the cloud.** No bot: the app records your microphone and the computer's sound and sends it to a speech recognition service. Nobody sees anything, but the recording still leaves your computer. Granola and Jamie work this way, and so do the desktop apps of Fireflies, tl;dv and Read AI.
3. **An app on your computer, transcription on your computer.** No bot, and speech recognition runs on your own machine. The audio goes nowhere. Noforgetti and MacWhisper work this way, as do the open projects Meetily, Yogurt and OpenWhispr, Talat and Quill, and Notta's Privacy Mode on the Pro plan. The table shows what sets them apart: account, Windows build and whether they notice calls themselves.

## No bot doesn't mean nobody needs to know

A visible bot tells everyone that notes are being taken. Without a bot, the call app shows nobody anything. Some programs send a notice themselves; with Noforgetti you say it. In Germany, recording private speech without consent is a criminal offence (§ 201 StGB), and the data protection association GDD holds that even buffering audio for transcription counts as recording. Other countries have their own consent rules. So say that you are taking notes before you start, and wait for a yes. Noforgetti gives you a ready-made sentence for the chat. More under [Is recording calls legal?](@recording-calls-legal)

## The tools at a glance

As of 2026-12-19, from the vendors' own pages. The sources are on the comparison pages linked from each name; for tools without their own page, below the table.

| Tool | Bot-free option | Where transcription runs | Account | Windows |
|---|---|---|---|---|
| Noforgetti | Yes, always | On your computer | No | Yes, x64 and ARM64 |
| [Granola](@granola-alternative) | Yes, always | Cloud | Yes | Yes |
| [Jamie](@jamie-alternative) | Yes, always | Cloud in Europe | Yes | Yes |
| [Tactiq](@tactiq-alternative) | Yes, always | Platform captions or computer audio (desktop app), cloud in the US | Yes | Yes |
| [Bluedot](@bluedot-alternative) | Yes, always | Cloud, Frankfurt by default | Yes | Yes |
| [Fireflies](@fireflies-alternative) | Desktop app and Chrome extension | Cloud in the US | Yes | Yes |
| [tl;dv](@tldv-alternative) | Desktop app, audio only | Cloud, mostly EEA | Yes | Yes |
| [Fathom](@fathom-alternative) | Desktop app | Cloud in the US | Yes | For new users from Windows 11, otherwise early access |
| [Read AI](@read-ai-alternative) | Desktop app, audio only | Cloud, US by default | Yes | Yes |
| [Otter](@otter-alternative) | Desktop app | Cloud | Yes | Yes |
| [Notta](@notta-alternative) | Desktop app (beta) | Cloud in Tokyo, local in Privacy Mode | Yes | Yes |
| [Krisp](@krisp-alternative) | Yes | English on the device, otherwise cloud in the US | Yes | Yes |
| [MeetGeek](@meetgeek-alternative) | Desktop app, browser, phone | Cloud, EU or US | Yes | Yes |
| [Sembly](@sembly-alternative) | Only the mobile app, in person | Cloud on Azure, US or EU | Yes | No program, the bot joins |
| [Notion Notetaker](@notion-ai-meeting-notes-alternative) | Yes, always | Cloud services for transcription | Yes, Business plan | Yes |
| [MacWhisper](@macwhisper-windows) | Yes | On the Mac | No | No |
| Meetily | Yes, always | On your computer [1] | Not stated | Yes, x64 [1] |
| Yogurt | Yes, always | On your computer [2] | No [2] | Yes, x64 [2] |
| anarlog | Yes, always | On the Mac locally; on Windows through your own server or a provider per the docs, or built-in Whisper per the README [3] | No, for local use [3] | Beta, x64 [3] |
| Talat | Yes, always | On your computer [4] | No [4] | Yes, Windows 10 and 11 [4] |
| Quill | Yes, always | On your computer [5] | Sign-in at first start [5] | Yes, x64 and ARM64 [5] |
| OpenWhispr | Yes, always | On your computer or in the cloud, your choice [6] | No, for local use [6] | Yes, x64 [6] |

The local tools are compared in more detail on [Local AI note takers for Windows](@local-note-takers).

Sources for the tools without their own comparison page, all read on 2026-12-19:

1. Meetily, website and README on GitHub. <https://meetily.ai>, <https://github.com/Zackriya-Solutions/meetily>.
2. Yogurt, website and README on GitHub. <https://yogurt.so>, <https://github.com/FrigadeHQ/yogurt>.
3. anarlog, download and docs. <https://anarlog.so/download>, <https://docs.anarlog.so/desktop-installation>.
4. Talat, home, download and FAQ. <https://talat.app>, <https://talat.app/download>, <https://talat.app/faq>.
5. Quill Meetings, FAQ and download. <https://quillmeetings.com>, <https://quillmeetings.com/download>.
6. OpenWhispr, README on GitHub. <https://github.com/OpenWhispr/openwhispr>.

## When a bot is still the better choice

A bot records even when your computer is off or you are not in the call, and it shows everyone that notes are being taken. If a team wants to record and review meetings centrally, a cloud service with a bot fits better than an app on a single computer. Each comparison page says where that tool is ahead of Noforgetti.

## When Noforgetti fits

When your calls are confidential, with customers, clients or patients, and the audio must not leave your computer. When you want no account and would rather keep your notes as plain files. And when you work on Windows, where some note takers run only in beta or only in the cloud. Noforgetti is free and open source, at work and in large organisations too.

## Frequently asked questions

### Will the others notice that Noforgetti is taking notes?

No. No bot joins, and the meeting app shows nothing. That is why you have to say it yourself. Copy the sentence from the card that appears when the call starts.

### May IT allow a note taker without a bot?

That is your organisation's call. A tool that uploads nothing and needs no account is easier to check. Material for IT, data protection and the works council is under [For companies](@business).

### What does Noforgetti send to the internet at all?

The speech model download, the update check and, only if you choose it, summaries through ChatGPT or an API key. The full list is under [What goes online](@help-connections).
