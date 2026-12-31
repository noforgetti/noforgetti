---
id: privacy-pack
slug: privacy-pack
title: For data protection officers and works councils
description: System description, technical and organisational measures, record of processing, DPIA check, participant notices and a works agreement annex.
kind: privacy
updated: 2026-12-31
---

Noforgetti runs on {{os}}. It records calls on the user's computer, turns them into text there and writes notes as plain text files. This page collects what data protection officers and works councils need before a rollout, one section at a time, ready to copy into your own documents. It describes Noforgetti 0.9 (December 2026) and is taken from the source code, which is public and can be checked. The [app's privacy policy](https://github.com/noforgetti/noforgetti/blob/main/docs/PRIVACY.md) has even more detail. The legal references are German and EU law; a [German version](/de/datenschutz-unterlagen/) of this page exists too.

## System description

### What Noforgetti does

Noforgetti sits in the notification area on Windows and in the menu bar on a Mac, and notices when a call app uses the microphone. On Windows it knows 24 apps: Teams, Zoom, Google Meet, Webex, GoTo, Skype for Business, Jitsi and Whereby, phone systems and messengers such as 3CX, Phone Link, WhatsApp or Slack, and Teams, Google Meet, Zoom, Webex, 3CX and WhatsApp in a browser. On a Mac it knows the apps that exist there, plus FaceTime and any call in a browser, because Noforgetti cannot see there which page is open. Each app can be switched off on its own. To name the note, Noforgetti reads the window title of the meeting app or of the browser tab. From the Teams window it also reads, during a recording, who is there, who is speaking and whether the user is muted; this can be switched off. It reads a calendar only if the user enters its private link. It reads no chats and nothing else.

It records two separate tracks: the user's own microphone ("Me") and the sound the computer plays ("Participants"). After the call a speech model on the computer turns both tracks into text and tells the voices on the participants track apart (Participant 1, Participant 2 and so on). The result is a text file in a notes folder the user chooses. A summary can be added on request. It is written on the computer or by a provider the user picks and uses with their own account.

There is no vendor server that receives call data, no user account and no telemetry. An Offline mode switches off every connection to the outside.

### Data flow

1. A call app uses the microphone, and Noforgetti detects the call. What happens next depends on the start mode. With *Ask first* (the default) recording starts at once, and a card with the red dot and the running time asks *Keep* or *Discard*. Without an answer for 20 seconds the card shrinks to a small display that keeps asking, and recording continues; if the call ends unanswered, the note is written. With *Always record* Noforgetti records without asking, with *Only by hand* only after a click.
2. During the call, Noforgetti writes two WAV files to the computer.
3. After the call the transcript is made on the computer. Noforgetti writes the note to the notes folder. The WAV files stay as long as *Keep audio* says: by default 30 days, with *Never* they are deleted as soon as the note is written.
4. If summaries are set up, the note goes to the chosen model: on the computer (built-in model, Ollama) or to the chosen provider.
5. The note stays in the notes folder. If that folder is in OneDrive, SharePoint or another synced folder, the sync service uploads it.

### What is stored where

The data folder is `%APPDATA%\Noforgetti` on Windows. The notes folder is by default `Documents\Noforgetti`, and the notes lie in `Meetings\<year-month>` below it.

| Data | Location | Retention |
|---|---|---|
| Recording in progress and kept audio: two sound files per call (`mic.wav`, `system.wav`; packed without loss as FLAC after the note). Beside them the title and who was invited (`session.json`), the user's own notes during the call (`notes.txt`) and the words of the transcript with their times (`words.json`) | Data folder, `recordings\<number>\` | After the note is written: for the number of days set under *Keep audio* (default 30; *Never*, 7, 30, 90 days, *Always*). *Discard* deletes at once, and so do detected calls under 20 seconds. A recording without a note, after an error for example, stays until it gets one or the user discards it; it then lies in the recycle bin |
| The words with their times of a transcribed file | `words\` in the data folder | Until its note is deleted |
| Text already written while the call runs (only on strong computers that are plugged in) | `ahead.jsonl` next to the recording | Deleted as soon as the note is written |
| Converted copy while a file is transcribed | Data folder, `recordings\import-<number>\audio.wav` | Deleted after transcription. The original file stays where it is |
| Word-list tokens during transcription, only with a word list | `%TEMP%\noforgetti-hotwords-*.txt` | Deleted right after use |
| Notes with title, date, times, transcript with speakers and timestamps, and if present the summary, the user's own notes and who the calendar says was invited | Notes folder | Noforgetti never deletes notes by itself. With *Keep transcripts* it removes the words after a time and keeps the summary (off out of the box). If a user deletes a note, it goes to the recycle bin with the audio Noforgetti recorded. You set the retention period |
| Settings, including the titles of remembered calls ("always" and "never record"), the word list and the notes folder's path | `settings.json` in the data folder | Until the data folder is deleted |
| How long the speech models take on this computer: numbers only, nothing about the calls | `pace.json` in the data folder | Until the data folder is deleted |
| API keys and the private links of connected calendars, encrypted for the user: on Windows with DPAPI, on a Mac with a key in the login keychain | `secrets.json` in the data folder | Until the user removes the key or disconnects the calendar |
| From the window of Teams, Zoom and Google Meet, only with *Take names from the call* (on by default): the names of the people shown, who is speaking, whether the user is muted | `window.jsonl` next to the recording | As long as the audio |
| ChatGPT sign-in, only if someone uses it: tokens and account email, encrypted in the same way | `chatgpt.json` in the data folder | Until *Sign out* |
| Voiceprints, only with *Recognise voices* (off by default): of named people, and of speakers in new notes who have no name yet | `voices.json` in the data folder | Until *Forget*. Voiceprints from new notes: 90 days at most |
| The user's own summary templates | `templates.json` in the data folder | Until the user deletes them |
| Licence file (support package or supporter): licence ID, name or company, number of people, end date | `license.json` in the data folder, or `C:\ProgramData\Noforgetti\license.json` | Until removed |
| Rules of the organisation | Registry `SOFTWARE\Policies\Noforgetti` or `C:\ProgramData\Noforgetti\policy.json` | Set by IT |
| Log: app, device and error messages, and when a call was noticed in which app and how long a recording ran. No transcript text, keys or tokens. A call's title can appear in file names within error messages | `logs\noforgetti.log` | At 5 MB the file becomes `noforgetti.old.log`, and one older file is kept |
| Connection log: every connection to another computer with time, server, path and result | `logs\connections.log` | Rotates at 0.5 MB, one old file kept |
| Folder that models came from, for example a USB stick | `models-from.txt` in the data folder | Until the models are taken over |
| Crash note after a crash, cleaned | `error-report.json` in the data folder | Removed at the next start, after it was sent (only if the user allowed crash reports) or dropped |
| Notes waiting for their summary (path and title); files of a watched folder that are done (names); typed text that could not be saved | `summaries-waiting.json`, `watched.json`, `unsaved\` in the data folder | Until the summary is written; until the data folder is deleted; until the user deletes it |
| The sound of *Check sound*, and a converted copy while somebody plays a call | `sound-check\` and `playing\` in the data folder | Deleted right after use, after a crash at the next start |
| Speech models and the built-in AI model, no personal data | `models\` in the data folder | Until the data folder is deleted |

If the *Documents* folder is redirected to OneDrive, the default notes folder is in OneDrive too. On a Mac Noforgetti uses `~/Library/Application Support/Noforgetti` as the data folder and `~/Documents/Noforgetti` as the notes folder.

### What leaves the computer

| When | Where to | What |
|---|---|---|
| When a speech model is needed for the first time, and after switching it | `huggingface.co`, `github.com` and their download servers | Download of the model files, the speech detector and, with *Tell speakers apart* on (the default), two speaker models (about 94 MB) |
| When the user switches on summaries on the computer, or clicks **Download** for the built-in AI model | `github.com`, `huggingface.co` | Download of the runtime and the model |
| Once a day, while the update check is on | `github.com`, with beta versions also `api.github.com` | Check for a new version, with the user agent `Noforgetti/<version>` and no personal data |
| When an update is installed | `github.com` | Download of the new version |
| Only with a licence that has an end date: a few minutes after start and then daily, from 45 days before to 60 days after the end date | `license.noforgetti.com` | The licence ID |
| Only after clicking **Send** in the feedback window | Sentry, `ingest.de.sentry.io` (EU) | The message, the version of the app, Windows version and build, the architecture, the speech model and the app language. For a problem, the last 300 log lines only if the user ticks the box; they are cleaned first |
| Only if the user switched on *Send crash reports* (off by default): at the next start after a crash | Sentry, `ingest.de.sentry.io` (EU) | The cleaned error with its place in the program, the same facts as above and the cleaned last 300 log lines |
| Only if the user picks ChatGPT or an API-key provider for summaries | That provider, for example OpenAI, Google, Mistral or OpenRouter | For each note summarised: the note's text (title, date, times, the user's own notes and the transcript), plus the word list, the user's name, the names of the people the calendar says were invited and the user's own template if one is used. *Ask* sends the title, date, people (as in the calendar, sometimes an email address), summary and excerpts of the matching notes, for a question about a single conversation its whole text. *Translate* sends the text to translate. Both use the same provider |
| Only with a calendar connected by link: at the start, every 15 minutes and when a recording starts | The server in the link the user entered, for example `calendar.google.com` | The request for the link, nothing else. The appointments stay in memory |

Like any web server, GitHub, Hugging Face, the licence server and a cloud provider see the IP address of these requests. In Offline mode (**Settings → Privacy**) none of these requests is made. Ollama and your own server are reached at the address set, Ollama on this computer by default. An Ollama or own server on another computer counts as a recipient like a cloud provider, and the app says so. A list of every address for proxies and firewalls is in [Deploying Noforgetti](/deploy/).

### What never leaves the computer

Audio never leaves the computer, not even with cloud summaries, which only get text. Noforgetti sends voiceprints nowhere. Log lines go out only if a user attaches them to feedback or has allowed crash reports, and they are cleaned first. Of the settings, only the name, the word list and the user's own template go along when somebody uses a cloud provider for summaries. Transcripts stay on the computer as long as nobody picks a cloud provider for summaries.

These paths lie outside Noforgetti and belong in your own rules:

- a synced or shared notes folder, whose service copies the notes
- backups of the notes folder, and of the data folder with the kept audio
- an AI assistant that reads notes through the built-in MCP server and passes them to its provider; the server runs only if a user sets it up, talks to the assistant on the same computer and only reads

## Technical and organisational measures

### In the product

- Recording, transcription and speaker separation run on the computer. With the built-in AI model, Ollama on the same computer or your own server on it, so do summaries.
- We, the vendor, have no access to your computers or data. Noforgetti has no remote maintenance access and accepts no connections from outside. It listens on `127.0.0.1` only: for up to five minutes during a ChatGPT sign-in, to receive the browser's return, and for the built-in AI model and the speech model Cohere Transcribe 2, which answer only with a key made at each start. A second start reaches the running copy through a local channel, not a network port.
- Offline mode (under *Privacy*, also by rule) makes Noforgetti open no connection at all except to the computer itself: no update check, no model download, no licence renewal, no feedback, no online summary. Only if a user clicks on a missing model does the app ask whether it may go online once for it. With the rule `privacy.offline` even that is closed.
- With the [offline package](@help-offline) a computer does not go online during setup either: app and models come in one folder, and every model file is checked against its SHA-256 hash.
- Noforgetti installs an update only if its signature matches the public key built into the app. Otherwise it discards the download. An update waits until a recording is done. The automatic update check can be switched off.
- The licence file is signed with ECDSA (P-256) as well and checked on the computer. No feature is locked without a licence.
- Feedback goes out only on a click. Crash reports go out only if the user switched them on, which is off by default. Before sending, Noforgetti removes the user folder, user and computer name, email addresses, everything in quotes and the file names in paths. A report carries a fixed local address instead of the sender's, and Sentry's project is set not to store IP addresses. There are no usage statistics.
- Noforgetti encrypts API keys and the ChatGPT sign-in tokens for the signed-in user, on Windows with DPAPI, on a Mac with a key in the login keychain. A copied data folder or backup does not reveal them, and they never appear in the log.
- Audio is kept for a limited time and then deleted: by default 30 days after the note is written. With *Never* it is deleted as soon as the note is written. You can set the number of days by rule. Detected calls under 20 seconds are deleted without a note (a setting too), and a recording stops by itself after six hours.
- In the default mode a card with *Keep* and *Discard* asks when a call starts. While recording, a small display shows the time, with *Pause* and *Stop*. *Discard* deletes the whole call, even late in it, from the menu at the icon, in the Live view and with the shortcut Ctrl+Alt+F10, each time after a confirmation. The menu at the icon has *Pause auto-record*. Recurring meetings can be set to "never record", and single apps switched off entirely.
- The consent notice for the chat is one click away, on the card and in the menu at the icon under *Copy the notice for the chat*. If you like, the card also shows "Does everyone know?" when recording starts (off by default; policy `privacy.consent_reminder` = `1` switches it on for everyone). You can reword the notice under *Privacy*.
- *Recognise voices* is off by default. Saved voices can be deleted one by one with *Forget*, those of speakers without a name all at once.
- Logs contain no transcript text, no keys and no tokens. Call titles are not logged on purpose; one can still appear inside a file name in an error message.
- Every model file is pinned: Hugging Face files to a fixed commit, all files to a fixed SHA-256 hash and size. A changed upload is rejected.
- Any setting can be fixed by rule, from the registry or from `policy.json`. A fixed setting shows a lock in the app, and users cannot change it (see [Deploying Noforgetti](/deploy/)).
- The source code is public. Every statement on this page can be checked there.

### What Noforgetti leaves to your organisation

Rules fix settings, not what happens to the files. Notes and kept audio are ordinary files that Noforgetti does not encrypt itself. Whoever can read the user's profile, a backup or a synced folder can read them. Noforgetti reads rules at start and then every five minutes. All of this belongs in your organisational rules.

### Recommendations for your organisation

- Encrypt drives with BitLocker.
- Keep the notes folder in the user profile, accessible to that user only. With a synced or shared folder, the sync service or other people hold copies too.
- Fix *Keep audio* to *Never* (`recording.keep_audio_days` set to `0`) unless you need the audio. A transcript is usually enough.
- Fix the start mode to *Only by hand* (`recording.start_mode` set to `Manual`) if recording should begin only after consent. In the default mode *Ask first*, recording already runs while the card asks, so the beginning is not lost.
- Have summaries written on the computer, with the built-in model or with Ollama on it (`summary.provider` set to `local`). If cloud providers are allowed, use only a business account covered by a data processing agreement that does not use inputs for training. The German data protection authorities recommend business accounts over private ones in their [guidance on AI](https://www.datenschutz-bayern.de/dsbk-ent/DSK_OH_KI_und_Datenschutz.pdf) (German). Fixing `summary.provider` stops users from picking another one; block unwanted providers at your proxy as well.
- Leave *Recognise voices* off, or fix it off (`transcription.remember_voices` set to `0`).
- Set a retention period for notes. Noforgetti deletes the words itself if you fix `recording.keep_transcript_days`, for example to `90`: after that transcript and audio go, the summary stays. It does not delete calls without a summary or whole notes.
- Write down when recording is allowed and when never, for example in works council meetings or HR conversations.

## Sample entry for the record of processing activities

A suggestion for the entry under Art. 30 GDPR. Fill in what is in square brackets. Agree the legal basis with your data protection officer.

| Field | Entry |
|---|---|
| Name | Call notes with Noforgetti |
| Controller | [Company, address, contact of the data protection officer] |
| Purpose | Recording and transcribing phone calls and video meetings on the computer of a user who takes part in the conversation, to keep track of content, agreements and tasks. No assessment of performance or behaviour |
| Legal basis | For the recording, the consent of the other participants (Art. 6 (1) (a) GDPR), which also meets the requirement of § 201 StGB in Germany. For further processing of the notes [Art. 6 (1) (b) or (f) GDPR, for employees possibly together with a works agreement under Art. 88 GDPR]. Whether § 26 (1) sentence 1 BDSG can still be applied after the CJEU ruling C-34/21 is disputed |
| Data subjects | Employees who use Noforgetti; employees and external participants in recorded conversations, such as customers, suppliers and partners |
| Categories of data | Audio recording (temporary); transcript with speaker labels and timestamps; call title, date, time, duration; names users give to speakers or the call window shows; people invited according to a connected calendar; summary and the user's own notes; logs, in which a call's title can appear in file names. Conversations may incidentally contain special categories of data under Art. 9 GDPR. Only with *Recognise voices*: voiceprints, which are biometric data under Art. 9 GDPR |
| Recipients | Internally the user and anyone they pass notes to. The vendor of Noforgetti receives no call data. Only if allowed: the chosen summary provider as processor [name] |
| Transfers to third countries | None by Noforgetti. With a cloud summary provider [check per provider] |
| Retention | Audio [x days after the note is written, default 30; 0 means deleted when the note is written]. Transcripts [x days, default: unlimited] where there is a summary. Notes after [period], deleted by the user. Logs: rotated at 5 MB. Voiceprints on request with *Forget*, unnamed ones after 90 days |
| Technical and organisational measures | See the section "Technical and organisational measures" on this page, plus [your own measures such as BitLocker, permissions, usage policy] |

## Why no data processing agreement is needed

You need a data processing agreement (DPA, in German AVV) under Art. 28 GDPR when a service provider processes personal data on your behalf. The German data protection conference (DSK) asks in its [short paper no. 13](https://www.datenschutzkonferenz-online.de/media/kp/dsk_kpnr_13.pdf) (German) whether the provider needs access to personal data or whether such access cannot be ruled out, for example with support or remote maintenance.

We receive no call data. Recordings, transcripts and notes are made on your computers and stay there. Noforgetti has no server that accepts them and no remote access. Buying, the licence server, downloads, updates and feedback serve our own purposes and touch no conversation content. So no DPA is needed between you and us.

### Our service providers

| Service | Used for | Data |
|---|---|---|
| Link, Stripe's checkout (Link, LLC and Stripe Payments Europe, Ltd.) | Takes the payment for the supporter licence, calculates VAT and issues invoices, and handles refunds, under [Link's own privacy policy](https://link.com/privacy) | Purchase data |
| Stripe Payments Europe, Ltd. | Sends the invoice for a support package and takes the payment | Company, address, email address, VAT number, amount, payment details |
| Google (Google Workspace) | Our mailbox hello@noforgetti.com | What you write to us |
| Cloudflare, Inc. | Runs the licence server `license.noforgetti.com` with the order form for us and sends its emails | What you enter in the order form, for two days; name or company on the licence, email address, number of people, subscription period; at renewal the licence ID |
| GitHub, Inc. | Downloads, update check and the website (GitHub Pages) | IP address of the request, the app version in the user agent |
| Hugging Face | Download of speech models from public repositories | IP address of the request |
| Sentry (EU) | Feedback and crash reports, only on a click or if allowed | As described above under "What leaves the computer", with no IP address stored |

None of these services receives call data. Not on the list is the provider a user picks for summaries. You engage that provider yourself and need a DPA with them if you allow them for work conversations.

### When this changes

If you send us recordings, transcripts or logs for support, we process data from your conversations. Logs can contain call titles too. So send us only descriptions and the cleaned reports the app makes itself. If it cannot be done without conversation content, talk to us first.

## DPIA threshold check

A data protection impact assessment (DPIA) is required under Art. 35 GDPR when processing is likely to result in a high risk to the people concerned. The German authorities' list of processing that always needs a DPIA (here the [Berlin commissioner's version](https://www.datenschutz-berlin.de/fileadmin/user_upload/pdf/dokumente/2018-BlnBDI_DSFA-nicht-oeffentlich.pdf), German) names, among others, processing employees' behavioural data to assess them, AI used to assess personal aspects, and automated analysis of audio recordings to assess personality. Transcription for one's own notes is not on it.

Whether you still need a DPIA follows from the threshold check under the criteria of the Article 29 Working Party's DPIA guidelines (WP 248 rev.01), endorsed by the European Data Protection Board. If two or more criteria apply, a DPIA is required in most cases.

### Threshold check

| Criterion | Applies? | Typical for Noforgetti |
|---|---|---|
| 1. Evaluation or scoring of people, including profiling | Yes / No | No, as long as notes are not used to assess people |
| 2. Automated decision with legal or similarly significant effect | Yes / No | No. Noforgetti makes no decisions |
| 3. Systematic monitoring | Yes / No | No for voluntary use for one's own notes. Can apply if recording every call is ordered |
| 4. Sensitive or highly personal data | Yes / No | Often yes: conversation content, incidentally data under Art. 9 GDPR. With *Recognise voices*, biometric data |
| 5. Data processed on a large scale | Yes / No | Depends on the number of users and calls |
| 6. Matching or combining datasets | Yes / No | No. *Ask* searches only the user's own notes |
| 7. Data of vulnerable people, which includes employees | Yes / No | Yes, once employees take part in the calls |
| 8. Innovative use or new technological solutions | Yes / No | Often yes: AI speech recognition, possibly AI summaries |
| 9. People prevented from exercising a right or using a service | Yes / No | No |

Result: [number of criteria that apply]. DPIA [required / not required], because [reason]. Checked by [name] on [date].

In many organisations criteria 4, 7 and 8 apply. Then plan a DPIA, or record in writing why you consider it unnecessary.

### Typical risks and measures

| Risk | Measures |
|---|---|
| Recording without consent | Notices (below), start mode *Only by hand*, *Discard*, user training |
| Unauthorised access to notes, for example after a lost laptop | BitLocker, notes folder in the user profile, no shares |
| Transcripts going to a cloud provider | Summaries on the computer (`summary.provider` fixed), otherwise a business account with a DPA; block unwanted providers at the proxy |
| Use for monitoring performance or behaviour | Works agreement, no central storage of notes |
| Biometric data | Leave *Recognise voices* off |
| Errors in transcript or summary | Check notes before passing them on. Every summary ends with a reminder to review it |
| Keeping data too long | Fix *Keep audio* to *Never*, limit *Keep transcripts*, set a retention period for notes |

## Notices for participants

### What the law says

In Germany, recording the privately spoken word of another person without authorisation is a criminal offence under [§ 201 StGB](https://www.gesetze-im-internet.de/stgb/__201.html). According to the German association for data protection GDD ([short paper no. 4](https://www.gdd.de/wp-content/uploads/2026/01/GDD-Kurzpapier-4-Gespraechstranskription.pdf), German), even temporary storage counts as recording. Under criminal law, tacit agreement after a clear notice may be enough; under data protection law, explicit consent is the safe way. So ask everyone before recording, and do not record if anyone objects. Other countries have their own rules; some allow recording with one party's consent, others need everyone's.

In the default mode *Ask first*, Noforgetti starts recording at once and then asks. If someone says no, *Discard* on the card deletes everything recorded so far, and so does *Discard recording* in the menu at the icon or in the Live view. To record only after a yes, set *Only by hand* and start the recording from the menu at the icon.

Fill in what is in square brackets.

### For the meeting invitation

> About recording: With your consent I will record this conversation and have it turned into text only on my own computer, to take notes. I delete the audio as soon as the text is ready, and the text after [period]. [Only if it applies: For a summary, the text is sent to [provider].] If you do not agree, please tell me before or at the start of the call, and I will not record. Privacy information: [link]

### For the meeting chat

Noforgetti comes with this sentence. Copy it from the card when a call starts, or with *Copy the notice for the chat* in the menu at the icon:

> Heads-up: I'm recording this call and transcribing it on my computer, for my own notes only. Is that OK with everyone?

A more formal version you can enter under *Privacy*:

> A quick note: I would like to record this call and have it turned into text only on my own computer, for my notes. I delete the audio afterwards. Is that all right with everyone? If not, please say so here in the chat and I will not record.

### At the start of the call

> Before we start: is everyone fine with me recording this call for my notes? It is only turned into text on my own computer, and I delete the audio afterwards.

Start recording only once everyone has clearly agreed.

### On the phone

A phone call has no chat, and a caller has not read an invitation. So ask right at the start:

> May I record our call for my notes? It stays on my computer and is turned into text there, and I delete the audio afterwards. If you would rather not, that is completely fine.

If the answer is no, click *Discard* on the card.

## Annex for a works agreement

Under German law ([§ 87 (1) no. 6 BetrVG](https://www.gesetze-im-internet.de/betrvg/__87.html)), the works council has a say when technical equipment is introduced that is suitable for monitoring employees' behaviour or performance. According to the Federal Labour Court (1 ABR 7/15), objective suitability is enough; intent does not matter. Organisations with a works council will therefore almost always conclude a works agreement for Noforgetti.

As a basis we recommend the GDD's [overall concept "KI-Protokoll"](https://www.gdd.de/wp-content/uploads/2026/06/KI-Protokoll_Version_1_2_2026-06-09.pdf) (version 1.2 of 9 June 2026, German). It contains a model works agreement, a policy for organisations without a works council and a code of conduct. We do not copy it here, as the GDD maintains it. The annex below describes Noforgetti so you can attach it to such an agreement.

### System description

| Item | Description |
|---|---|
| System | Noforgetti [version], program for {{os}}, runs per user |
| Vendor | See the [legal notice](https://noforgetti.com/#imprint) |
| Purpose | Notes of conversations the user takes part in |
| Functions | Call detection, recording in two tracks, speech recognition and speaker separation on the computer, note as a text file, an optional summary |
| Where processing happens | The user's computer. Outside it only summaries, if a cloud provider is allowed |
| Storage | The user's notes folder. Audio for a limited time |
| Access | The user. The vendor has no access. Noforgetti itself gives the employer no access; as with any file on a computer, administrator rights, backups or syncing can, so the agreement should cover them |
| Interfaces | None to other company systems by default. A watched folder and a program that runs after each note can be set up (`general.watch_folder`, `general.after_note_command`, both can be fixed as empty). Optionally an MCP server for AI assistants on the same computer |

### Functions that could be used for monitoring

| Function | What it stores or shows | Switch off or limit |
|---|---|---|
| Notes | Who said what when, with timestamps | Core function. Stored only in the user's notes folder |
| History | List of recorded calls with date, time and duration | Reads only the notes in the user's own folder and goes with them |
| Speaking time | Each voice's share of the words spoken, above the summary of a note | Calculated from the note's text when it is opened, stored nowhere and never added up across notes. Cannot be switched off, so exclude it from any evaluation in the agreement |
| Tell speakers apart | Separates the voices on the participants track by voice features, for that call only | Switch *Tell speakers apart* (`transcription.separate_speakers`). When off, there is only "Me" and "Participants" |
| Recognise voices | Voiceprint of named people, whose name then appears in later calls, and for 90 days of speakers without a name | Off by default (`transcription.remember_voices`) |
| Summaries and templates | Short summary, decisions, action items, open questions and what was discussed, by topic. Built in are also the templates *Interview* and *One-on-one*, which apply to titles such as "interview" or "1:1". The interview template only reports what was said and is told not to rate the person | Chosen at the first start, preselected on strong computers; can be fixed by rule (`summary.auto`). The agreement sets for which conversations they are allowed. Automatic summaries with an online provider need the user's consent in a dialog first |
| Ask | Answers from all of the user's own notes | Uses only the user's notes and the same provider as summaries |
| Translate | Translates a note's summary or whole text into another language | Uses the same provider as summaries; the result is shown, not saved into the note |
| MCP server | An AI assistant reads notes | Runs only if the user sets up an assistant for it. Only reads |
| Start mode *Always record* | Every detected call is recorded | The default is *Ask first*. *Only by hand* records only on a click (`recording.start_mode`) |
| Logs | App, device and error messages, and the time and app of every call noticed and the length of the recording; no transcript text | Only on the computer, rotated at 5 MB |
| Live view | Preview of the text of the running call | Only while a recording runs |

IT can fix these settings by rule, except the MCP server, which is not a setting of the app (see [Deploying Noforgetti](/deploy/)). A fixed setting shows a lock in the app, and users cannot change it. What applies for the settings you leave open belongs in the agreement.

### Noforgetti and the GDD concept

Among other things, the GDD concept calls for consent of external participants, an "emergency stop", no-go areas such as works council meetings, HR and reintegration (BEM) meetings, speaker separation only by channel or metadata without voice profiles, and keeping audio for at most 72 hours. This is how Noforgetti fits:

- The separate tracks for the user's microphone and the other side are a separation by channel. *Tell speakers apart* additionally separates the other side by voice features. To follow the concept strictly, switch it off. In Teams, Zoom and Google Meet many lines still carry names, because *Take names from the call* reads from the window who is speaking.
- *Recognise voices* is off by default. Voice profiles exist only if someone switches it on.
- The default keeps audio for 30 days. To follow the concept, set `recording.keep_audio_days` to `0`: audio is then deleted as soon as the note is written. `3` leaves the 72 hours for checking the transcript against the audio.
- *Discard*, the shortcut Ctrl+Alt+F10 and *Pause auto-record* are the emergency stop.
- For no-go areas, use the start mode *Only by hand*, or for recurring meetings the tick "Don't ask again for this title" on the card together with *Discard*.
- The notices above ask external participants for consent.

### What two supervisory authorities say

The Bavarian data protection authority for the private sector (BayLDA) covers the transcription of video conferences in its [activity report for 2025](https://www.lda.bayern.de/media/baylda_report_15.pdf) (section 13.1, in German):

- Telling voices apart for a transcript is, as a rule, not processing of special categories of data under Art. 9 GDPR, even if the program compares voice features to do it. It is not meant to identify anyone.
- Besides consent, a legitimate interest can be the legal basis if you can show how you weighed it up. You still need the consent that § 201 of the German Criminal Code asks for.
- Switching transcription on across the board or permanently is, as a rule, not called for. So fix the start mode to *Only by hand* or *Ask first* (`recording.start_mode`) and not to *Always record*.
- An objection has to take effect during the call. *Pause* holds the recording, *Discard* deletes it. Single contributions can be removed from the note afterwards.

In June 2026 the data protection commissioner of the German state of Baden-Württemberg published a [guide to AI transcription of municipal council meetings](https://www.baden-wuerttemberg.datenschutz.de/wp-content/uploads/2026/06/Leitfaden-Ki-Transkription-Gemeinderat-260611.pdf) (in German). It is written for municipalities, but two of its yardsticks help companies too:

- On technology, it prefers systems on the organisation's own premises or a sealed-off instance. Noforgetti runs on the user's computer.
- It does not regard telling speakers apart as processing biometric data if it happens temporarily and within the session, no profiles are created and nobody is identified by their voice. This is how Noforgetti works out of the box: it assigns numbers for a single call and stores no voiceprints. Names come from the call window, the calendar or the user. With *Recognise voices* this no longer holds, and you will usually need explicit consent.

## EU AI Act

Noforgetti is an AI system under the AI Act, Regulation (EU) 2024/1689: it turns speech into text with AI models, tells voices apart and writes summaries on request.

- Intended purpose: notes of conversations the user takes part in.
- Noforgetti is not intended for assessing employees' performance or behaviour, for decisions on hiring, promotion, termination or task allocation, or for selecting applicants (Annex III no. 4). Anyone who uses it for that changes its intended purpose and may then count as the provider of a high-risk AI system under Art. 25.
- Noforgetti does not recognise emotions. Emotion recognition in the workplace is prohibited under Art. 5 (1) (f). Speaking time only counts words per voice.
- Transcripts reproduce what was said without substantially changing the input or its meaning. In our assessment they therefore fall under the exception in Art. 50 (2).
- Summaries are labelled for people and for machines. They sit in their own "Summary" section, whose last line reads: "AI summary by [model] on [date and time]. Please review before sharing." If the template is not the standard one, its name follows the time. The note's frontmatter also gets `ai-generated: summary` and `ai-model`. Answers to *Ask* and translations carry an AI mark in the window as well. Names from the Teams window are filled in by Noforgetti itself (can be switched off); other names for numbered speakers are only suggested and set with a click.

## Questions and contact

Questions about these documents: [hello@noforgetti.com](mailto:hello@noforgetti.com). Report security issues privately through [GitHub](https://github.com/noforgetti/noforgetti/security/advisories/new). Who is behind Noforgetti is in the [legal notice](https://noforgetti.com/#imprint).

This is information, not legal advice. Whether and how you may use Noforgetti depends on your conversations, contracts and rules. Check with your data protection officer and, where needed, a lawyer.
