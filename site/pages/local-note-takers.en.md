---
id: local-note-takers
slug: local-ai-note-takers-windows
title: Local AI note takers for Windows compared
description: Meetily, Yogurt, anarlog, Hex, OpenWhispr, meetergo Log, Quill, Talat and Noforgetti: what they do locally, what they cost and when to pick which.
kind: solution
updated: 2026-12-29
---

Call notes without a cloud now come from several directions: open-source projects on GitHub, programs by small companies, and features of larger tools. All of them record without a bot and can transcribe on your own computer; with anarlog on Windows it depends on the setup. They differ in whether they notice calls by themselves, how they separate speakers, where notes end up and what they cost. This page compares them by the projects' own statements, as of 2026-12-28. Noforgetti is our own program, so we also say when another one fits better.

## The tools at a glance

| Tool | Licence and price | Windows | Notices calls | Speakers | Notes | Account |
|---|---|---|---|---|---|---|
| Noforgetti | GPL-3.0, free for everyone; support package for companies from €490/year | x64 and ARM64 | In 24 apps, starts by itself | Two tracks, other side separated, voices recognised if you like | Text files in your folder, Word, PDF, SRT | None |
| Meetily | MIT, Pro $10/person/month billed yearly [1] | x64 [1] | Pro only [1] | Speaker identification is sold as a Pro feature [1] | Local; copy the summary as Markdown, Pro exports Markdown, PDF, Word [1] | Not stated |
| [Yogurt](@yogurt-alternative) | MIT, free [2] | x64 [2] | Offers to record: Zoom, Teams and Meet according to the maker, in the source code also Webex, Slack, Discord, WhatsApp [2] | Names from Zoom, Teams and Meet, otherwise "Them"; in person by voice [2] | Own library, Markdown copies in a folder if you like [2] | None [2] |
| anarlog (formerly Hyprnote) | MIT with commercial parts, Pro $14 a month [3] | x64, beta [3] | From the microphone; stopping by itself not on Windows, per the docs [3] | Assigned by hand; better identification in Pro [3] | Local database, Markdown export [3] | For sync [3] |
| Hex | MIT, free [4] | x64 and ARM64 [4] | Notices calls in many apps and offers to record; off by default [4] | Two tracks, names from the call app (Mac, Windows; experimental for some apps), voice separation experimental [4] | Markdown in a folder of your choice [4] | None [4] |
| OpenWhispr | MIT, free locally, plus cloud plans [5] | x64 [5] | Zoom, Teams, FaceTime; Meet in a browser via microphone or calendar [5] | Voices separated on the device and recognised again [5] | Markdown, mirrored to a folder if you like [5] | None for local use [5] |
| meetergo Log | Free, part of meetergo [6] | Yes, architecture not stated [6] | Start with a click, by itself from the Light plan [6] | Two tracks, voices separated from the Light plan [6] | Export, formats not stated [6] | None for the desktop app [6] |
| Quill | Free locally, "Unlimited" $16.99 a month billed yearly ($19.99 monthly) [7] | x64 and ARM64 [7] | Zoom, Teams, Slack; Meet in a browser [7] | Identifies speakers [7] | Local, optionally as Markdown [7] | Sign-in at first start [7] |
| Talat | 10 hours free, then $9 a month, $89 a year or $189 once [8] | Windows 10 and 11 [8] | In any app and browser, asking first if you like [8] | Identifies speakers and remembers voices [8] | Local database, export to Obsidian [8] | None [8] |

"Not stated" means the pages we read say nothing about it. It does not mean the tool cannot do it.

## When to pick which

- **You need Linux or an iPhone app:** Meetily and Yogurt run on Linux and offer something for the iPhone: Meetily an app, Yogurt a beta. anarlog (beta), Hex, OpenWhispr and meetergo Log (beta) run on Linux too. OpenWhispr, Talat and Quill also have an iPhone app.
- **You work on a Mac and like to type along:** anarlog. On Windows it is still in beta.
- **You want dictation and call notes in one app:** Yogurt, Hex or OpenWhispr. Like Noforgetti, Hex has an ARM64 build.
- **You would rather pay once:** Talat.
- **You already use meetergo for scheduling:** meetergo Log.
- **You want calls noticed by themselves in many apps, from Teams and Zoom to WhatsApp and Signal, plus ARM64, rules for IT, a silent install, a German interface and privacy documents:** Noforgetti. It is open source and free, at work too, with no Pro tier for single features.

## What Noforgetti does not have

Noforgetti runs on Windows and on Macs with Apple silicon. There is no Linux version and no phone app. If you need exactly that, one of the projects above suits you better.

## Sources

All pages opened and read on 2026-12-28.

1. Meetily, website and README on GitHub. <https://meetily.ai>, <https://github.com/Zackriya-Solutions/meetily>.
2. Yogurt, website, FAQ and README on GitHub, read again on 2026-12-22. <https://yogurt.so>, <https://yogurt.so/faq>, <https://github.com/FrigadeHQ/yogurt>, <https://github.com/FrigadeHQ/yogurt/blob/v0.3.124/app/src/main/detect.ts>.
3. anarlog, pricing, download and docs. <https://anarlog.so/pricing>, <https://anarlog.so/download>, <https://docs.anarlog.so/desktop-installation>, <https://docs.anarlog.so/automatic-capture>.
4. Hex, README and releases on GitHub. <https://github.com/anomalyco/hex>, <https://anoma.ly/hex/changelog>.
5. OpenWhispr, README on GitHub and website. <https://github.com/OpenWhispr/openwhispr>, <https://openwhispr.com>, <https://docs.openwhispr.com/help/notes/export-your-notes>.
6. meetergo, meetergo Log. <https://meetergo.com/en/apps/ai-notes>.
7. Quill Meetings, home, FAQ and download. <https://quillmeetings.com>, <https://quillmeetings.com/download>, <https://www.quillmeetings.com/pricing>.
8. Talat, home, download and FAQ. <https://talat.app>, <https://talat.app/download>, <https://talat.app/faq>.
