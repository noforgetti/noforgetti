---
id: yogurt-alternative
slug: yogurt-alternative
title: Noforgetti or Yogurt? Two free apps compared
description: Both are free, open source and transcribe on your computer. Where Yogurt is better, where Noforgetti is, every statement with its source.
kind: solution
updated: 2026-12-29
---

Yogurt and Noforgetti are both free and open source, transcribe on your computer and send no bot into the call. Both run on Windows and Mac. Yogurt also runs on Linux, has an iPhone beta and can take dictation. Noforgetti tells the other voices apart in every calling app, records phone calls by itself too, and saves every note as a plain file in your folder.

## Noforgetti and Yogurt compared

Every statement about Yogurt comes from its own pages and its public source code, read on 2026-12-22 (version 0.3.124), the size on 2026-12-29. Yogurt often releases several times a week, so check there when in doubt.

| | Noforgetti | Yogurt |
|---|---|---|
| Price and licence | Free, open source (GPL 3.0), no account. Organisations can buy a voluntary package with invoice and support. | Free, open source (MIT), no account [1][2]. |
| Who said what | Tells the voices on the other side apart by their sound, in every app and on the phone: "Participant 1", "Participant 2". You click the number and type the name. How well it works depends on the sound. In a meeting around one table it tells the voices at the microphone apart. | Takes names from Zoom, Teams and Meet when the app shows who is speaking. Otherwise everyone else is "Them". In a meeting around one table it tells the voices at the microphone apart [3][4]. |
| Noticing calls | On Windows in 24 apps, from Teams and Zoom to 3CX, Phone Link, WhatsApp and Signal. Records from the first second and asks whether to keep the recording; without asking if you like. | Offers to record when a call starts: in Zoom, Teams and Meet according to the maker, and in its source code also in Webex, Slack, Discord, WhatsApp, FaceTime on the Mac, and in a browser around a calendar entry with a call link [2][3][14]. Recording starts after your click. Other programs, such as the 3CX app, you record by hand. |
| Where notes are kept | Every note is a text file (Markdown) in your folder. Word, PDF and subtitles too. | In a library in the app's data folder. If you like, it writes a Markdown copy of every call to a folder [2][5]. |
| Size | One program of about 68 MB. The speech model adds 0.7 GB. The model for summaries (3 or 5.7 GB, depending on memory) is selected during setup if your computer can run it, and you can untick it. | A 444 MB installer on Windows, 204 MB on the Mac [6], plus the models it downloads during setup. |
| Languages | The default model recognises 25 European languages by itself, Whisper knows 99. The interface is in English and German. | 99 languages. English is the default; for others you pick "Auto" or the language [2][3]. The interface is in 32 languages [2]. |
| Devices | {{os}}, ARM processors included. | Windows x64, Macs with Apple silicon, Linux x64 [1]. iPhone and Apple Watch as a public beta [8]. |
| What goes to the internet | A log shows every connection with time and address, and offline mode blocks them all. No telemetry. | No telemetry, says the maker. It goes online to download models, about once a day to look for updates (you can turn that off), and for what you set up, such as a share link or an online AI [9][15]. |
| For IT | Settings for the whole organisation, silent installation. | Silent installation per user [10]. We found no settings for organisations. |

## Where Yogurt is better

- **Linux and iPhone.** Yogurt runs on Linux and has a beta for the iPhone [1][8]. Noforgetti runs on {{os}}.
- **Names from the call.** In Zoom, Teams and Meet, Yogurt takes over the participants' names [3].
- **An interface in 32 languages.** Noforgetti comes in English and German [2].
- **Dictation.** On Mac and Windows, Yogurt types what you dictate into any app [11]. Noforgetti does not take dictation.
- **Sharing.** Yogurt can create an encrypted link to a call [12]. With Noforgetti you pass on the file.
- **Moving from Granola.** Yogurt imports your Granola notes [3].
- **Signed and in the store.** Yogurt's installer is signed, and it is in the Microsoft Store [7][13].

## Which one to pick

Pick Yogurt if you use Linux or an iPhone, dictate a lot or want to share calls by link.

Pick Noforgetti if you work on Windows and want to know who said what, on the phone too and in apps that give no names away. Or if your notes should be plain files that open without the app.

## Switching from Yogurt

1. In Yogurt, open "Settings", "Storage & backup" and turn on "Save a copy of each meeting to a folder".
2. Click "Save" next to "Save earlier meetings", so that the old conversations come along too.
3. Put the files into the `Meetings` folder inside your Noforgetti notes folder.

They then stand in your list of conversations, with summary, your own notes and transcript, and can be searched. If the sound lies beside them, you can play it too.

You can use both apps side by side for a while. If both speak up for the same call, record in only one.

More comparisons: [Local AI note takers for Windows](@local-note-takers).

## Sources

All pages opened and read on 2026-12-22.

1. Yogurt, features, requirements and questions. <https://yogurt.so/llms-full.txt>.
2. Yogurt, README. <https://github.com/FrigadeHQ/yogurt/blob/main/README.md>.
3. Yogurt, FAQ. <https://yogurt.so/faq>.
4. Yogurt, "calls are never numbered". <https://github.com/FrigadeHQ/yogurt/pull/323>.
5. Yogurt, Security. <https://yogurt.so/security>.
6. Yogurt, release 0.3.128. <https://github.com/FrigadeHQ/yogurt/releases/tag/v0.3.128>. Checked 2026-12-29.
7. Yogurt in the Microsoft Store. <https://apps.microsoft.com/detail/XPFMT61QN6ZWRF>.
8. Yogurt for iPhone. <https://yogurt.so/iphone>.
9. Yogurt, Privacy. <https://yogurt.so/privacy>.
10. Yogurt, installer settings. <https://github.com/FrigadeHQ/yogurt/blob/main/app/electron-builder.yml>.
11. Yogurt, Dictation. <https://yogurt.so/dictation>.
12. Yogurt, Sharing. <https://yogurt.so/sharing>.
13. Yogurt for Windows. <https://yogurt.so/windows>.
14. Yogurt, source code that notices calls. <https://github.com/FrigadeHQ/yogurt/blob/v0.3.124/app/src/main/detect.ts>.
15. Yogurt, release 0.3.123. <https://github.com/FrigadeHQ/yogurt/releases/tag/v0.3.123>.
