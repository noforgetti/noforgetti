---
id: help-notes
slug: help/notes-and-history
title: Conversations and notes in Noforgetti
description: Conversations and search, the note with summary and transcript, naming speakers, export, the text file, dropped audio files and deleting.
kind: help
order: 3
updated: 2026-12-31
---

Every call becomes one note in your notes folder. Conversations lists them, and a click opens one.

## Conversations

Conversations is the start page. At the top right is the button **Transcribe a file…**, below it the large search field. The list orders your calls by day: Today, Yesterday, This week, then months. Each row shows a mark for the app, the title, below it the app, the length and "with summary" if there is one, and the time or day on the right.

![The list of conversations](/images/app/history-en.png)

*Conversations, by day.*

The arrow keys select a row, Enter opens it, F2 renames it and Del moves it to the bin. A right-click offers the same as a menu and also copies the summary without opening the conversation. A call that is still being processed sits at the top under "Being processed". The row shows how far it is and about how long it will still take, or "Downloading the speech model". **Cancel** stops it; the recording stays until you discard it. If it fails, the row says why and offers **Try again**. A call that was rescued after a crash carries the mark "Recovered". You open the notes folder from the **Noforgetti** menu at the foot of the sidebar.

## Search

Type in the search field, or press `Ctrl + F`. Noforgetti searches titles, projects, summaries, the whole transcript and the names of the people in it. The head of the list says, for example, "3 results for “budget”", and the hits are marked.

## Projects

You can sort conversations by client, project or topic. In a note, click **Project** beside the date and type a name, for example "Lindner". In the list a right-click and **Project…** does the same. From then on a row with your projects stands above the conversations. One click shows only the conversations of one project, **All** shows everything again. The search stays within the chosen project.

If the last conversation with the same title has a project, a new one gets it by itself, as with a weekly call. To rename a project, right-click its name above the list. That changes all its notes.

## The note

From top to bottom, a note holds:

1. The title (click or `F2` to rename), and under it the date, duration and app.
2. A summary card, marked "AI-generated" with the name of the model.
3. The speaking shares as a thin bar with names and percent.
4. "My notes", if you wrote some during the call.
5. The transcript: time, name, text. A click on a time plays from there, a click on a word jumps to it. While it plays, the word you hear is highlighted.
6. The player at the bottom: play, position and speed (half to double).

The main button depends on the state. With a summary it is **Copy summary**, next to it **Summarise again**. Without one it is **Summarise**. A note that is still being transcribed shows the progress, and you can close the window meanwhile. An hour of call takes about 8 to 16 minutes on a current laptop; plugged in, Noforgetti writes much of it during the call already.

Copied text comes without Markdown signs, ready for a mail or a chat.

![A note with summary and transcript](/images/app/note-en.png)

*A note with the summary card, speaking shares and transcript.*

## Naming speakers

Noforgetti hears who speaks when and calls the voices "Participant 1", "Participant 2" and so on, in large rounds too. If somebody shares your microphone, they get a number too. Somebody who changes their microphone in the middle of a call usually stays the same person. In Teams, Zoom and Google Meet, Noforgetti fills in the names from the window by itself where it can see who is speaking. On a Mac you first switch that on under Settings → Recording → "Take names from the call".

Click a name in the transcript:

- **Rename everywhere…** changes it in the whole note, the summary included. If you enter a name that is already in the note, Noforgetti joins the two into one person.
- Under **Only this line** you give a single line to somebody else, also to someone who is not in the note yet.

If **Recognise voices** is on in Settings → Transcription, a tick offers to recognise this voice in future calls, only if the person agrees. The voiceprint stays on your computer and is deleted with **Forget**. If a name is suggested ("Speaker 1" is probably Mia), you take it with one click or dismiss it.

If two people came out as one, choose **Transcribe again** and say how many people spoke. The names you gave stay. That needs the kept recording.

## Correcting the transcript

Double-click a line and type right in it. `Enter` saves, `Shift + Enter` cuts the line in two, `Esc` discards. `Ctrl + Space` (on the Mac `⌘ P`) starts and stops the audio while you type. A line you empty disappears. If something could be heard before or after the actual call, a right-click on a line removes everything before or after it. `Ctrl + Z` takes the last correction back.

If you corrected a name or a term that is wrong in more places of the note, Noforgetti asks whether to put it right everywhere. One click, and it also goes into the word list (Settings → Transcription), so it is spelled right in the next calls.

## Editing, translating and exporting

Under **Edit** you write right in the summary and in your own notes, with buttons for heading, bold, list and task. One click on a line of the transcript is then enough to change it. Everything saves itself, and `Esc` takes you back to reading. You can tick tasks off while reading, too.

**Translate** offers 14 languages, and the result appears in the window, marked as AI-generated, without changing the note. **Export** writes a Word document (.docx), a PDF, subtitles (.srt, .vtt) or an interview transcript (.docx): one paragraph per turn, the name first and the time last, the way programs such as MAXQDA read it. You also save the kept recording there as a sound file (.wav).

## Your notes folder and the text file

Notes are plain files, by default in Documents\Noforgetti. You change the folder under Settings → General → Notes folder. A note lies in `Meetings\2026-12\2026-12-18 1350 Weekly sync.md`. There is no database: the history reads the notes, so you can move, edit or delete them in any file manager or in Obsidian.

The header (frontmatter) holds `type`, `title`, `date`, `start`, `end`, `duration`, `source: noforgetti`, `app`, `project` (your project), `tags`, `audio` (the kept recording, or the file you transcribed) and `recovered: true` for a rescued recording. A summary adds `ai-generated: summary` and `ai-model`. Then follow the headings Summary, My notes and Transcript. Each transcript line starts with its time, such as `**[00:01:02] Mia:**`.

You can bring your notes from Yogurt: put them into the `Meetings` folder and they are in your list. The steps are under [Switching from Yogurt](@yogurt-alternative).

## Dropping in audio and video files

Drag a file or a folder onto the window, or use **Transcribe a file…** (`Ctrl + O`). A folder gives its audio files, without subfolders. Noforgetti reads MP3, M4A, WAV, FLAC, OGG, Opus, WebM, AAC, AIFF, AMR, 3GP, MP4, MOV, MKV and more. WMA, WMV, ASF and AVI also work on Windows. The original stays where it is, and the note points to it. [Transcribe audio files](/transcribe-audio-files/) goes into detail.

You can drop finished transcripts too: files from noScribe (HTML) and subtitles (.vtt, .srt) become notes with speakers and times. If the audio still lies beside them, the note plays it.

For new recordings to be transcribed by themselves, such as those your phone puts into a folder on the computer, choose that folder under Settings → General → "Watched folder". Whatever is already in it when you choose it is left alone.

## Deleting and the bin

**Delete** asks first. The note and the audio Noforgetti recorded go to the Recycle Bin (on the Mac to the Trash), where you can restore them. For a transcribed file, only the note goes, and the file stays where it is.

If the words should not stay for ever, set **Keep transcripts** under Settings → Recording to 7, 30, 90, 180 or 365 days. After that Noforgetti deletes transcript and audio for good. Title, summary, action items, your notes and who was there stay. A conversation without a summary keeps its transcript, or nothing would be left of it. Out of the box the setting is **Forever**.

## When the notes folder cannot be reached

If the folder is on a drive that is not connected, the history says "The notes folder can't be reached" and shows the path. Connect the drive and click **Try again**, or choose **Choose another folder…**. New recordings wait on this computer until then.
