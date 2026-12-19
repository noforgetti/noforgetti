---
id: noscribe-alternative
slug: noscribe-alternative
title: noScribe-Alternative: Gespräche aufnehmen und lokal transkribieren
description: noScribe und Noforgetti transkribieren beide auf deinem Rechner. Noforgetti nimmt Gespräche auch selbst auf. Der Vergleich, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-19
---

noScribe und Noforgetti haben das Wichtigste gemeinsam: Beide transkribieren auf deinem eigenen Rechner, nichts geht in eine Cloud. noScribe ist ein freies Programm für Interviews in der Forschung und verarbeitet Audio- und Videodateien, die du schon hast. Noforgetti nimmt deine Gespräche am Rechner selbst auf, erkennt Teams, Zoom und andere Apps und schreibt daraus Notizen mit Aufgaben und Zusammenfassung.

## Noforgetti und noScribe im Vergleich

Jede Angabe zu noScribe stammt von den eigenen Seiten von noScribe. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-19). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von noScribe. noScribe ist kostenlos.

| | Noforgetti | noScribe |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | Auf deinem Rechner. Laut FAQ arbeitet noScribe auch mit abgeschaltetem Netz weiter [1][4]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Keiner. noScribe nimmt keine Gespräche auf, es transkribiert vorhandene Audio- und Videodateien [4]. |
| Konto | Keins. | Die Seiten nennen kein Konto. Das Installationsprogramm ist etwa 3 GB groß, weil es die KI-Modelle enthält [2][6]. |
| Meeting-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Windows ab 10, macOS ab 14 auf Apple Silicon, Linux und ein Docker-Image für Server [1][4][6]. Kein Handy, keine Erkennung von Meeting-Apps. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Für Organisationen gibt es ein Paket mit Rechnung und Support für 39 € pro Person und Jahr. Gesperrt wird nie etwas. | Kostenlos, Open Source unter der GPL-3.0, Spenden sind möglich [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Nichts verlässt den Rechner [1][4]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | Rund 60 Sprachen über Whisper, ohne veröffentlichte Liste. Für Deutsch gibt es ein angepasstes Whisper-Modell [1][5]. |
| Export | Markdown-Datei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | HTML (öffnet in Word), TXT und WebVTT, mit Zeitstempeln, die zu MAXQDA passen [3][4]. |

## Wo noScribe besser ist

- **Für die Forschung gebaut.** noScribe markiert Pausen und überlappende Rede, setzt Zeitstempel nach festen Regeln und hat einen Editor, der beim Korrigieren den Ton mitspielt [3][7]. Noforgetti schreibt Gesprächsnotizen, keine Transkripte nach Forschungsregeln.
- **Linux und Server.** noScribe läuft unter Linux und ohne Fenster in Docker für viele Dateien auf einmal [1][6].
- **Eigene Modelle.** Du kannst eigene faster-whisper-Modelle einbinden [5].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen, wenn du keinen Bot und kein Konto willst und wenn du unter Windows arbeitest. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer eine Rechnung und Support will, nimmt das [Organisationspaket](@business).

Nimm noScribe, wenn du Interviews für eine wissenschaftliche Arbeit transkribierst und Pausen, Überlappungen und Zeitstempel für MAXQDA brauchst, oder wenn du unter Linux arbeitest.

## Wechseln von noScribe

Deine Audiodateien ziehst du ins Noforgetti-Fenster, dann wird aus jeder eine Notiz, siehe [Audiodatei transkribieren](@transcribe-audio-files). Gespräche am Rechner nimmt Noforgetti selbst auf, das macht noScribe nicht [4]. Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. noScribe, README on GitHub. <https://github.com/kaixxx/noScribe>. Geprüft am 2026-12-19.
2. noScribe, Website. <https://noscribe.de/en/>. Geprüft am 2026-12-19.
3. noScribe Docs, Usage. <https://noscribe.de/en/docs/usage/>. Geprüft am 2026-12-19.
4. noScribe Docs, FAQ. <https://noscribe.de/en/docs/faq/>. Geprüft am 2026-12-19.
5. noScribe Docs, Advanced options. <https://noscribe.de/en/docs/advanced-options/>. Geprüft am 2026-12-19.
6. noScribe Docs, Download and installation. <https://noscribe.de/en/docs/download-installation/>. Geprüft am 2026-12-19.
7. noScribe, Releases on GitHub. <https://github.com/kaixxx/noScribe/releases>. Geprüft am 2026-12-19.
