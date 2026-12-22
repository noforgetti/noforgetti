---
id: yogurt-alternative
slug: yogurt-alternative
title: Noforgetti or Yogurt? Two free apps compared
description: Both are free, open source and transcribe on your computer. Where Yogurt is better, where Noforgetti is, every statement with its source.
kind: solution
updated: 2026-12-22
---

Yogurt and Noforgetti are both free and open source, transcribe on your computer and send no bot into the call. Yogurt also runs on Mac, Linux and iPhone, and it can take dictation. Noforgetti is made for Windows: it tells the other voices apart in every calling app, records phone calls by itself too, and saves every note as a plain file in your folder.

## Noforgetti and Yogurt compared

Every statement about Yogurt comes from its own pages and its public source code, read on 2026-12-22 (version 0.3.124). Yogurt publishes something new almost every day, so check there when in doubt.

| | Noforgetti | Yogurt |
|---|---|---|
| Price and licence | Free, open source (GPL 3.0), no account. Organisations can buy a voluntary package with invoice and support. | Free, open source (MIT), no account [1][2]. |
| Who said what | Tells the voices on the other side apart by their sound, in every app and on the phone: "Participant 1", "Participant 2". One click gives them names. In a meeting around one table it tells the voices at the microphone apart. | Takes names from Zoom, Teams and Meet when the app shows who is speaking. Otherwise everyone else is "Them". In a meeting around one table it tells the voices at the microphone apart [3][4]. |
| Noticing calls | In 23 apps, from Teams and Zoom to 3CX, Phone Link, WhatsApp and Signal. Records from the first second and asks whether to keep the recording; without asking if you like. | Offers to record in Zoom, Teams and Meet and starts after your click. You record other apps by hand [2][3]. |
| Where notes are kept | Every note is a text file (Markdown) in your folder. Word, PDF and subtitles too. | In a library in the app's data folder. If you like, it writes a Markdown copy of every call to a folder [2][5]. |
| Size | One program of about 64 MB. The speech model adds 0.7 GB, the model for summaries (3 GB) only if you want it. | A 434 MB installer [6], plus about 5 to 12 GB of models during setup, by the maker's own figure [7]. |
| Languages | The default model recognises 25 European languages by itself, Whisper knows 99. The interface is in English and German. | 99 languages, with English as the default [3]. The interface is in 32 languages [2]. |
| Devices | {{os}}, ARM processors included. | Windows x64, Macs with Apple silicon, Linux x64 [1]. iPhone and Apple Watch as a public beta [8]. |
| What goes to the internet | A log shows every connection with time and address, and offline mode blocks them all. No telemetry. | No telemetry, says the maker, and a check for updates about once a day [9]. |
| For IT | Settings for the whole organisation, silent installation. | Silent installation per user [10]. We found no settings for organisations. |

## Where Yogurt is better

- **Mac, Linux and iPhone.** Yogurt runs on the Mac and on Linux and has a beta for the iPhone [1][8]. Today Noforgetti runs on Windows only.
- **Names from the call.** In Zoom, Teams and Meet, Yogurt takes over the participants' names [3].
- **Dictation.** On Mac and Windows, Yogurt types what you dictate into any app [11]. Noforgetti does not take dictation.
- **Sharing.** Yogurt can create an encrypted link to a call [12]. With Noforgetti you pass on the file.
- **Signed and in the store.** Yogurt's installer is signed, and it is in the Microsoft Store [7][13].

## Which one to pick

Pick Yogurt if you use a Mac, Linux or an iPhone, dictate a lot or want to share calls by link.

Pick Noforgetti if you work on Windows and want to know who said what, on the phone too and in apps that give no names away. Or if your notes should be plain files that open without the app.

## Switching from Yogurt

Turn on the Markdown copies in Yogurt and put the files into the `Meetings` folder inside your Noforgetti notes folder. They then show up in your list of conversations and can be searched. The two apps get along on one computer, so you can compare them at your own pace.

More comparisons: [Local AI note takers for Windows](@local-note-takers).

## Sources

All pages opened and read on 2026-12-22.

1. Yogurt, features, requirements and questions. <https://yogurt.so/llms-full.txt>.
2. Yogurt, README. <https://github.com/FrigadeHQ/yogurt/blob/main/README.md>.
3. Yogurt, FAQ. <https://yogurt.so/faq>.
4. Yogurt, "calls are never numbered". <https://github.com/FrigadeHQ/yogurt/pull/323>.
5. Yogurt, Security. <https://yogurt.so/security>.
6. Yogurt, release 0.3.124. <https://github.com/FrigadeHQ/yogurt/releases/tag/v0.3.124>.
7. Yogurt in the Microsoft Store. <https://apps.microsoft.com/detail/XPFMT61QN6ZWRF>.
8. Yogurt for iPhone. <https://yogurt.so/iphone>.
9. Yogurt, Privacy. <https://yogurt.so/privacy>.
10. Yogurt, installer settings. <https://github.com/FrigadeHQ/yogurt/blob/main/app/electron-builder.yml>.
11. Yogurt, Dictation. <https://yogurt.so/dictation>.
12. Yogurt, Sharing. <https://yogurt.so/sharing>.
13. Yogurt for Windows. <https://yogurt.so/windows>.
