---
id: transcribe-interviews
slug: transcribe-interviews
title: Transcribe interviews on your own computer, free
description: Turn research and thesis interviews into text locally: speakers separated, timestamps, no upload, no account. Free for students.
kind: solution
updated: 2026-12-25
---

Noforgetti turns an interview recording into a transcript on your own computer ({{os}}). You drop the file into the window, Noforgetti separates the voices into *Participant 1* and *Participant 2*, puts a timestamp on every line and saves the result as a text file. The recording is never uploaded and you need no account. For students and private use Noforgetti is free.

## From recording to transcript

1. Install Noforgetti. On first start it downloads the speech model once (Parakeet, about 670 MB). After that everything works offline.
2. Drop the recording into the window: from a recorder, a phone (M4A, MP3, WAV) or a video call (MP4). A folder with several interviews works too.
3. Wait a little. As a rule of thumb, an hour of audio takes about twelve minutes on a current laptop with Parakeet. The app shows the progress.
4. Open the note and click *Participant 1*. Type who it is, for example "Interviewer" or a code like "R1". The name changes throughout the note.
5. Listen again where you want to quote and correct the text right in the note.
6. Export the transcript as a Word document or PDF, or keep working with the text file.

This is what the result looks like, here from a short test interview with two voices recorded on a single device (German, as it came out):

> **[00:00:00] Teilnehmer 1:** Vielen Dank, dass Sie sich Zeit nehmen. Wie lange arbeiten Sie schon in der Pflege?
>
> **[00:00:07] Teilnehmer 2:** Seit ungefähr zwölf Jahren. Angefangen habe ich auf einer chirurgischen Station in Leipzig.

The minute of audio was done after 14 seconds on a laptop. Small mistakes happen: in the same test a full stop went missing and a word in mid-sentence was capitalised. Read the transcript against the recording once before you quote from it.

## What the transcript is, and what it isn't

Noforgetti writes a smoothed transcript: full sentences with punctuation, no pause lengths, no marks for overlaps or laughter. If you also need every "um" and every repeated word, choose the speech model Cohere Transcribe 2 under *Settings → Transcription* (it needs 16 GB of memory) and switch on "Every word as spoken". For many theses that is enough if your method allows a content-focused transcription. If your department asks for a notation system with pauses and stress, use the transcript as a first draft and add the marks by hand.

- **Speakers:** Noforgetti tells voices apart in the order they first speak. With two similar voices or poor audio it can swap short answers. Safest are two clip-on microphones in one stereo file, one left and one right: Noforgetti then listens to each person by themselves.
- **Accents and jargon:** Parakeet knows 25 European languages and detects them by itself, Cohere Transcribe 2 knows 14. Strong accents and rare technical terms need more correction.
- **Analysis:** **Export** offers an interview transcript as a Word document, with the speaker at the start and the time at the end of each paragraph. MAXQDA and ATLAS.ti read Word documents.

## Data protection in research

Interviewing people means processing personal data, and you usually need their informed consent (Art. 6 and 7 GDPR) [1]. Research has its own rules in Art. 89 GDPR [1] and in national law, and your university's rules for good research practice apply [2].

Transcribing locally makes the data management plan simpler: no service provider gets the recording, so there is no processor agreement to sign. It does not replace the plan. Your consent form should say that the recording is transcribed automatically on your computer, where the recording and the transcript are kept, and when you delete them.

If you also want an AI summary, choose the built-in model that runs on your computer. With ChatGPT or an API key the transcript text would go to that provider. Everything Noforgetti exchanges with the internet is listed under [What goes online](@help-connections).

## Noforgetti or noScribe?

noScribe is a free program that also transcribes interviews locally and comes with its own editor for corrections [3]. If you only transcribe interviews and follow a notation system closely, take a look at it. Noforgetti fits better if you also want to take notes in Teams, Zoom or Google Meet calls directly, if a search across all your notes helps, or if you want a summary after transcribing.

## Frequently asked questions

### Is Noforgetti free for my thesis?

Yes. For you privately and for your studies Noforgetti is free, with no trial period and nothing locked. The same for universities that roll it out to their people; if you want help by email and an invoice, take a [support package](@business).

### Can I transcribe a video interview live?

Yes. If you hold the interview in Teams, Zoom, Google Meet or Webex, Noforgetti records your microphone and the others' sound on two tracks, so your voice shows up as "Me". Say that you are recording before you start, and wait for a yes. More under [Is recording calls legal?](@recording-calls-legal)

### Which formats work?

MP3, M4A, WAV, FLAC, OGG, MP4, MOV and many more. The full list is under [Transcribe audio files](@transcribe-audio-files).

### How much will I have to correct?

That depends on the audio. With a microphone close to both people and little background noise, mostly punctuation, names and the odd technical term remain. Phone quality, echo or people talking over each other mean more. Allow time for your first interview and see how much it is with your recordings.

## Other tools

Compared with Noforgetti: [noScribe](@noscribe-alternative), [f4x](@f4x-alternative), [Amberscript](@amberscript-alternative) and [Happy Scribe](@happy-scribe-alternative).

## Sources

1. Regulation (EU) 2016/679 (GDPR), Art. 6, 7, 13 and 89. <https://eur-lex.europa.eu/eli/reg/2016/679/oj>. Checked 2026-12-19.
2. DFG (German Research Foundation), Guidelines for Safeguarding Good Research Practice. <https://wissenschaftliche-integritaet.de/kodex/>. Checked 2026-12-19.
3. noScribe on GitHub. <https://github.com/kaixxx/noScribe>. Checked 2026-12-19.
