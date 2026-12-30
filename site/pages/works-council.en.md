---
id: works-council
slug: works-council-meeting-transcription
title: "Works council and AI notes: what to settle first"
description: Co-determination, no-go areas, deletion periods: a checklist for IT, data protection and works councils when calls are to be transcribed locally.
kind: solution
updated: 2026-12-31
---

In a company with a works council, a tool that records calls and separates the voices is not simply rolled out. This page is for IT, data protection, HR and works councils in Germany and other countries with co-determination. It says where the works council has a say, what Noforgetti stores and who can see it, and what belongs in a works agreement. It is not legal advice.

## Does the works council have a say?

As a rule, yes. Under § 87(1) no. 6 of the German Works Constitution Act (BetrVG), the works council co-determines the introduction and use of technical equipment designed to monitor the behaviour or performance of employees [1]. According to the Federal Labour Court, it is enough that the equipment is objectively suitable for this; whether the employer intends it does not matter [4]. A program that writes down calls with speaker labels can be suitable in this sense, even if it runs locally. The employer must also inform the works council in good time about the use of AI at work (§ 90 BetrVG) [2].

So our advice is simple: involve the works council from the start. That nothing leaves the computer with Noforgetti makes the agreement simpler; it does not replace it.

## What Noforgetti stores and who can see it

| Question | Answer |
|---|---|
| Where are recordings and notes? | On the computer of the person who records: the audio in the data folder, the notes as text files in their notes folder. |
| Does the vendor receive anything? | No. We receive no recordings, transcripts or notes. What the app exchanges with the internet is listed under [What goes online](@help-connections). |
| Is there any central analysis? | No. There is no server, no account, no statistics across conversations and no rating of people. A single note shows how much each voice spoke. |
| Can a manager read along? | Only if the person passes the note on or their folder is shared with others. You handle that as with any other file. |
| What the app does not have | A central admin console and any central record of who recorded when. IT sets the settings by rule, see below. |
| What the log on the computer holds | Errors and technical details, and when a call was noticed in which app and how long a recording ran. No content of calls. Whoever has access to the computer can read it, so rule out any evaluation in the agreement. |

## Checklist for the works agreement

The German data protection association GDD has published an overall concept with a model works agreement for AI-assisted minutes [3]. The points below follow it. The right column shows how to put them into practice in Noforgetti.

| Point | In Noforgetti |
|---|---|
| Define the purpose and the meetings allowed | Rule `recording.start_mode` = `Manual`: recording starts only when someone starts it on purpose. `recording.disabled_apps` excludes single apps. |
| Name the no-go areas: works council meetings, personnel and reintegration (BEM) talks, conversations about health | Settle it in the agreement. With `Manual`, no recording starts by itself. |
| Inform everyone beforehand and ask for consent | The menu at the icon has a ready-made sentence for the chat, and in the mode *Ask first* so does the card at the start; IT can set its wording centrally. **Discard** deletes everything at once. |
| No monitoring of performance or behaviour | The app does not analyse people. The agreement should still say that notes are not used for it. |
| Retention and deletion | `recording.keep_audio_days`: `0` deletes the audio as soon as the note is written, otherwise after that many days. `recording.keep_transcript_days` also deletes the words after a time and keeps the summary. For the notes themselves, set a period as for other documents. |
| No voice profiles | `transcription.remember_voices` = `0` is the default; fix it by rule. |
| Nothing goes to AI services | `summary.provider` = `local`: only the built-in model on the computer writes summaries. Or `privacy.offline` = `1`: the app opens no connection at all. |
| Training and contact person | The help pages and the [privacy documents](@privacy-pack) with system description, technical measures and templates. |

How to roll the rules out by registry or file is under [Deploy in your organisation](@deploy). A setting fixed by rule shows a lock in the app and cannot be changed.

## Frequently asked questions

### Isn't it enough that everything stays local?

For data protection it helps a lot, because no third party processes the calls. Co-determination depends on the suitability for monitoring, though, not on where data is stored. So the works council still belongs at the table.

### May the works council use Noforgetti in its own meetings?

The GDD concept counts works council meetings among the areas where AI transcription should not be used [3]. If you decide otherwise, put it in your agreement explicitly.

### And appraisal talks?

The GDD model also counts personnel and reintegration talks as no-go areas [3]. How managers still get good notes without recording the talk is under [Appraisals and 1:1s](@one-on-one).

### What does it cost our company?

Nothing: Noforgetti is open source and free, in large companies too. If you want help by email and an invoice, take a [support package](@business) from €490 a year for the whole company, plus VAT.

## Sources

All pages opened and read on 2026-12-19.

1. German Works Constitution Act, § 87 Co-determination rights. <https://www.gesetze-im-internet.de/betrvg/__87.html>.
2. German Works Constitution Act, § 90 Information and consultation. <https://www.gesetze-im-internet.de/betrvg/__90.html>.
3. GDD, Overall concept for AI-assisted transcription of video conferences, version 1.2, 9 June 2026. <https://www.gdd.de/wp-content/uploads/2026/06/KI-Protokoll_Version_1_2_2026-06-09.pdf>.
4. betriebsrat.de, Artificial intelligence for better meetings. <https://www.betriebsrat.de/news/kuenstliche-intelligenz/kuenstliche-intelligenz-fuer-bessere-meetings-die-zukunft-der-zusammenarbeit-3814655>.
