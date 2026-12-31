---
id: help-summary
slug: help/summary-and-questions
title: Summary and questions in Noforgetti
description: Who writes the summary, what leaves your computer for each choice, templates, automatic summaries, the AI marking, Ask and translation.
kind: help
order: 4
updated: 2026-12-30
---

Transcription always runs on your computer. A summary, a translation and an answer in **Ask** are different: they need a language model, and you choose where it runs. Without a choice, Noforgetti writes no summary and sends nothing anywhere.

## Who writes the summary

Settings → Summary → "Who writes the summary" offers four ways. The choice also applies to "Ask" and "Translate".

- On this computer. The built-in model, Qwen 3.5, comes in two sizes: 4B (about 3 GB, needs 8 GB of memory) and 9B (about 5.7 GB, needs 16 GB and up to twice the time, but is more accurate with long calls). You download it once, plus a small program from GitHub that runs it. With a graphics chip, or on a Mac with Apple silicon, an hour of call takes about 5 to 20 minutes, depending on the computer and the model. Without a graphics chip it takes much longer.
- Your ChatGPT plan. **Continue with ChatGPT** opens the browser, and you sign in at OpenAI. Noforgetti never sees your password. Summaries cost nothing extra, because your plan pays.
- API key. Claude, OpenRouter, OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI (Grok), or an own server that speaks the OpenAI interface, such as LM Studio. The key is stored encrypted for your user account. **Test connection** sends no transcript.
- Ollama. You give the address (by default `http://localhost:11434`) and a model. It stays local as long as Ollama runs on this computer and you pick no cloud model (their names end in "cloud").

Noforgetti never switches the provider by itself. If the chosen one fails, you see the reason, the note stays unchanged, and you can **Try again** or **Summarise on this computer**.

## What leaves your computer

| Choice | What leaves | Where to |
|---|---|---|
| On this computer | Nothing | Stays here |
| Your ChatGPT plan | The text of the note for each request | OpenAI |
| API key | The same text | The provider you chose |
| Ollama or own server | The same text | That address. On this computer it stays here; on another computer it counts as online |

The text is the title, date, times, your own notes, the transcript, your word list, your name and the names of the people your calendar says were invited. Audio never goes anywhere. For a new title, a second request carries only the summary. The page [What goes online](/help/what-goes-online/) lists every address.

## Templates and automatic summaries

The summary follows a template. Under Settings → Summary → Templates you find seven built-in templates: Standard, Stand-up, Customer call, Interview, One-on-one, Workshop and Follow-up email, a draft to send to the others. Standard is the default. It begins with a short version, decisions, action items and open questions. Below, under "Discussed", stands what was said, by topic, with the numbers, names and reasons people look up later. **New template** makes your own, with the field "Use when the title contains", for example "client, offer". A call gets the first template whose word appears in its title, your own templates first, otherwise the default. In a note, **Summarise again** lets you pick another one.

You decide on **Summarise every call** at the first start; on a computer that is strong enough the switch is already on there, and the summary is written on the computer. When it is off, you press **Summarise** in the note. If you switch it on while ChatGPT or an API key is chosen, a dialog asks once, because every call then goes to that provider in the background. **Allow** confirms it.

## How a summary looks in the note

The summary sits at the top of the note, above the transcript. It is marked as AI-generated in three places: the card in the window, a line under the summary with the model, date and "Please review before sharing", and the frontmatter keys `ai-generated` and `ai-model`. Summarising again replaces only that section. If the title only names the app, such as "Teams meeting", the summary can replace it with a short title.

Each point says when it was said, for example `[02:30]`. In the window that time is a link: one click leads to the place in the transcript and plays it, as long as the recording is still there. Noforgetti checks every time against the transcript. If no place fits the point, it leaves the time out, and you know where a second look is worth it. **Copy summary** leaves the times behind.

The built-in model works in steps. First it writes down what was talked about. Then it goes through the call once more, line by line, and says what each line is: a promise, an agreement, a request, a tip, or just a story. Action items only come from promises and from what somebody still has to do, and they belong to whoever speaks in that line. It is not free of mistakes, hence the request to check it before you pass it on.

## Ask

**Ask** is in the sidebar (`Ctrl + 2`). Type a question, or click one of the three examples, for instance "What did I promise this week?".

![Ask with an answer and its sources](/images/app/ask-en.png)

*An answer card with the sources below it, and the line saying where the question goes.*

Noforgetti finds the matching notes on your computer by keywords. The model you chose gets the title, date, people, summary and matching excerpts of those notes. The answer lists its sources as lines with the note and the time. A click opens the note at that spot, and "‹ Ask" brings you back.

If you care about one conversation only, open its note and choose **More** → **Ask about this conversation**. The model then reads its whole text, for very long calls the parts that fit.

Under every answer it says "AI answer. Please check it against the notes."

At the bottom, one line tells where the question goes: "Answers on this computer. Nothing goes online." or the note that excerpts go to OpenAI. Without a model, Ask offers **Set up**.

## Translating

In a note, **Translate** offers 14 languages, among them English, German, French, Spanish, Italian, Polish, Turkish, Ukrainian, Chinese and Japanese. The model you chose translates the summary or the whole note. The result is shown in the window, marked AI-generated, and the note stays as it is.

## Summaries without the internet

The built-in model and Ollama on your own computer work without any connection once they are set up. **Offline mode** under Settings → Privacy switches off the online ways, ChatGPT and API keys, and blocks Ollama on another computer. Transcription is not affected.
