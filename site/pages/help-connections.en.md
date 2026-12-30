---
id: help-connections
slug: help/what-goes-online
title: What goes online
description: Every network connection of Noforgetti: address, moment, what is sent and how to switch it off. Audio never leaves the computer.
kind: help
order: 7
updated: 2026-12-30
---

Audio, transcripts and notes stay on your computer. The one exception is the text of a note, which goes to the summary provider you choose yourself, if you choose an online one. This page lists every connection Noforgetti makes. There are no others, no telemetry and no analytics, and nobody counts your users. The same list, shorter, is under Settings → Privacy → "What goes online".

Every connection shows your IP address to the server it reaches, as any connection does, and carries the user agent `Noforgetti/<version>` (for an Outlook calendar followed by the name of a browser, because Microsoft turns away others). Noforgetti uses the proxy settings and the certificates of the system.

## Every connection

![The Privacy page with the list of connections](/images/app/settings-privacy-en.png)

*The group "What goes online" on the Privacy page, with the switch for Offline mode.*

| Address | When | What is sent | Switch off |
|---|---|---|---|
| `huggingface.co` and the download servers it redirects to | When a speech model is needed for the first time, after you pick another model, for the model that recognises voices if speakers are told apart, and for the built-in model when you switch on summaries on your computer | The download request for the model files | Offline mode, or copy the models folder |
| `github.com` and its download servers | With the first transcription for the model that tells speakers apart, and for the program that runs the built-in summary model and Cohere Transcribe 2 | The download request | Offline mode, or copy the models folder |
| `github.com`, with beta versions also `api.github.com` | Once a day, and when you click "Check now" in Settings → About | The request only | "Check for updates" under Settings → Privacy, or Offline mode |
| `license.noforgetti.com` | Only with a licence, from 45 days before its end date until 60 days after it: a few minutes after the start, then daily. The request is `GET /license/latest?id=<licence number>` | The licence number | Offline mode |
| `o4512560368779264.ingest.de.sentry.io` (Sentry, EU) | When you click "Send" in the feedback form. A crash report goes at the next start, and only if "Send crash reports" is on | The message you wrote, version, system, architecture, speech model and app language. Optionally the last 300 lines of the log, cleaned. A crash report: the cleaned error text and place in the program, the same facts and the cleaned log lines | Crash reports are off by default. Offline mode stops both |
| `auth.openai.com`, `api.openai.com` | Only if you chose "Your ChatGPT plan": signing in, loading the model list, summarising, asking, translating, signing out | The text of the note, see below | Choose another way under Settings → Summary, or Offline mode |
| `api.anthropic.com`, `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` | Only if you chose "API key" and that provider | The text of the note and your key | Same |
| The address you enter for an own server | Only if you chose "API key" with an own server | The text of the note | Same |
| The Ollama address, by default `http://localhost:11434` | Only with Ollama | The text of the note | Same |
| The server in your calendar link, for example `calendar.google.com` | Only if you connected a calendar with a link: at the start, every 15 minutes and when a recording starts | The request for the link, nothing else | "Disconnect" under Settings → General, or Offline mode |

The calendars your Mac keeps itself are read without a connection, also in Offline mode.

The text of the note is the title, date, times, your own notes, the transcript, your word list, your name, the names of the people your calendar says were invited and your own template if you use one, in a summary or a translation. For "Ask", the notes that match your question send their title, date, people (as in the calendar, sometimes an email address), summary and excerpts. If you ask about a single conversation, its whole text goes along, as far as it fits. For a new title, a second request carries only the summary. The API key goes only to its provider and is stored encrypted for your user account.

An Ollama or own server on another computer counts as online. So does an Ollama model whose name ends in "cloud": it runs at ollama.com. A server on this computer does not.

## What never goes online

Audio never leaves your computer. Neither do transcripts or notes, apart from the text above. Recording, detecting calls and transcribing need no connection at all, once the speech model is there. There is no account, no activation and no seat counting. A licence is a file that Noforgetti checks on your computer.

## Offline mode

Settings → Privacy → "Offline mode" makes Noforgetti open no connection at all. That stops the update check, model downloads, the licence renewal, the calendar, feedback and crash reports, and every summary, answer and translation through an online provider. The rows under "What goes online" then all show "off". Recording, transcription, the built-in model and Ollama on your own computer keep working. Your IT can fix Offline mode by rule.

There is one exception, and only you can set it off: click on a model that is still missing, and Noforgetti asks whether it may go online once for it. If IT has fixed offline mode, even that is closed. Models then come from a stick or a folder, see [Use it completely offline](@help-offline).

## On your own computer only

Three things listen on `127.0.0.1`. During a ChatGPT sign-in, Noforgetti waits for up to five minutes for the answer of the browser, on port 1455 if it is free. The built-in summary model and the speech model Cohere Transcribe 2 run as small servers on a random port each, which answers only with a key made at each start, and they stop when nobody needs them any more. All of it stays on the computer. Offline mode does not block them. For AI assistants, **Settings → AI assistants** sets up a mode in which an assistant you run reads your notes through a local channel and cannot change them. Whatever the assistant reads goes to its own provider, and Noforgetti itself sends nothing.

## Links that open in the browser

The buy page, the customer portal, a provider's page for API keys, the usage page of ChatGPT, GitHub Discussions for ideas and the help pages open in your browser. These are not connections of the app.

## Checking it yourself

The source code is public, so the addresses above can be found in it. Every connection is written to `logs\connections.log` in the data folder with time, server, path and result, and Settings → Privacy shows the latest eight. A firewall or a proxy log shows the same list. Noforgetti on its own makes only the connections in the table. Which of them happen depends on what you set up.
