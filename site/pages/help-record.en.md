---
id: help-record
slug: help/recording
title: Recording calls with Noforgetti
description: What the card does when a call starts, the three modes, the small display, recording by hand, detected apps, devices and what is kept.
kind: help
order: 2
updated: 2026-12-31
---

Noforgetti starts a recording when an app from its list uses your microphone for a call. The mode under Auto-record → When a call starts decides what happens next.

## What happens when a call starts

A call counts once an app has held the microphone for a few seconds, so a short voice message starts nothing. It ends when the microphone has been free for about twelve seconds.

In the default mode **Ask first**, the recording runs from the first second. A small card appears at the bottom right above the taskbar, on the Mac at the top right under the menu bar, and does not take the focus from your call. It reads "Call detected · Teams" with a red dot and the running time, then the title and two buttons.

![The card when a call is detected](/images/app/card-en.png)

*The card shows the app, the running time, **Keep** and **Discard**.*

- **Keep** turns the card into the small display. With the tick "Don't ask again for this title", the call is remembered as "always record" and Noforgetti no longer asks about it. In the mode "Only by hand" it does not start by itself either.
- **Discard** stops the recording and deletes everything. The card says "Discarded. Nothing was saved." With the tick, the call is remembered as "never record" and not even started next time.
- Without an answer after 20 seconds, the card shrinks to the small display with "Keep?". The recording keeps running. While the mouse rests on the card, it stays.
- If the call ends unanswered, the note is written. Deleting it later takes one click.

The link "Copy the notice for the chat" copies a short sentence for the meeting chat. You can edit it under Settings → Privacy → Consent. Remembered calls are listed under Auto-record → Remembered conversations, with **Forget** for each. While you present, you get the small display right away instead of the card.

## The three modes

- **Ask first** (the default): the recording runs at once, before anyone has answered, a card asks whether to keep it, and "No" deletes everything. The part until then was still recorded without consent; choose **Only by hand** if that is not acceptable.
- **Always record**: every detected call is recorded, the small display shows it.
- **Only by hand**: nothing starts by itself.

Your IT can fix the mode. **Pause auto-record** in the menu at the icon offers "For an hour", "Until tomorrow" and "Until I switch it on again". A running recording is left alone.

## The small display

The small display is a bar, always in front. Drag it where you like, it remembers its corner. It shows the running time, the title, a sheet of paper for notes (opens Live), a microphone, **Pause** and **Stop**. The time starts when sound arrives, before that it says "Starting …". After **Stop** it says that the note is being written and how far it is, then "Note ready · Open". While it writes, the minus hides the display; the note is made all the same. The Conversations page shows how long it will still take.

If you forgot a recording, Noforgetti notices: when nobody has spoken for ten minutes, the small display asks. It never stops a recording by itself just because it is quiet. After ten minutes of pause, a notification reminds you. After three hours of pause, the recording ends and becomes a note.

"Discard" is on the small display only while it asks "Keep?". After that it is in the menu at the icon, in Live and on `Ctrl + Alt + F10`, each with a question first. "Show the small display" under Settings → Recording switches it off.

## Recording by hand

Click **Record** in the sidebar, choose "Start recording" in the menu at the icon, or press `Ctrl + Alt + R`. The sidebar then shows **Live** with two levels, "Me" and "Participants", a transcript preview and a field for your own notes. **Pause** stops the clock, and the note later says "(Recording paused 14:10–14:14)". A recording stops by itself after six hours.

This also records a meeting in one room: put the computer on the table and click **Record**. When no call comes from the computer itself, Noforgetti tells the voices at the microphone apart, and the note says "Participant 1", "Participant 2" and so on.

## Which apps are detected

Detection looks at who uses the microphone, not at windows. Under Auto-record → Detected apps you switch each app on or off.

- Meeting apps: Teams, Zoom, Google Meet, Webex, GoTo, Skype for Business, on the Mac FaceTime too. Teams also counts when it runs through Citrix or a Windows cloud PC.
- Phone and chat: 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram, Discord.

In a browser (Edge, Chrome, Firefox, Brave, Opera, Vivaldi, Arc), a call counts only while a window title shows a meeting of Teams, Google Meet, Zoom, Webex, Jitsi, Whereby, 3CX or WhatsApp. Dictation in a browser starts nothing. Google Meet, Jitsi and Whereby work in the browser only, GoTo as an app only.

This is how it works on Windows. On a Mac, Noforgetti cannot see which page is open: any call in a browser counts there, in Safari too, and also with a service that is not on the list. If you don't want that, switch off "Google Meet, Jitsi, Whereby …" under Auto-record → Detected apps.

If you connected your calendar, the conversation is called like your appointment. Otherwise, for Teams, Webex and Google Meet the title comes from the window; on a Mac only with the Accessibility permission. If no window names the call, it gets a stand-in such as "Teams meeting" or "3CX call", which a summary can later replace.

## Devices, audio and short recordings

Under Settings → Recording you pick the **Microphone** (your voice) and the **Speakers or headset** (the others). **Check** next to "Check sound" shows both levels without recording. On Windows, Noforgetti also records the devices the call app itself uses, and it follows when you change them during the call, for example from the headset to the speakers. On the Mac there is nothing to choose for the others: Noforgetti hears whatever the Mac plays, on whichever device, and leaves out its own sound.

**It works without a headset too.** When you hear the others over the speakers, your microphone picks them up as well. Noforgetti takes that out again, so nothing appears twice. When you talk at the same time, a few of your words are still more likely to go missing than with a headset.

**When you mute yourself in Teams, Zoom or Google Meet, Noforgetti leaves out what you say meanwhile.** On the Mac you allow that once: switch on *Take names from the call* under Settings → Recording, and macOS asks for the permission it calls Accessibility. In other apps, and while the window of the call is minimised, Noforgetti does not notice: the others cannot hear you, but what you say is in your note. If it should not be, click the microphone in the small display.

**Don't record my microphone:** one click on the microphone in the small display or in Live leaves you out of the recording, for example when somebody comes into the room. The display then says "Only the others". What you say is never saved, not even in the audio. The others in the call still hear you; to change that, mute yourself in your call app. A second click records you again. The menu at the icon has the same entry.

- **Hide in screen shares** (Windows, off by default) keeps card and small display out of what others see when you share your screen.
- **Keep audio** keeps the sound for 7, 30 or 90 days, or forever, packed without loss, about 100 MB per hour. The default is 30 days. The note always stays.
- **Keep transcripts** also deletes the words after a time and keeps the summary. Out of the box they always stay. More under [Conversations and notes](@help-notes).
- **Discard short recordings** deletes recordings under 20 seconds, such as test calls.

## Consent

Only record when everyone agrees. In Germany, recording the spoken word of others without consent is a criminal offence under § 201 StGB. [Recording a call: when is it allowed?](/recording-calls-legal/) explains how to ask.
