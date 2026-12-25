---
id: noscribe-alternative
slug: noscribe-alternative
title: noScribe-Alternative: Gespräche aufnehmen und lokal transkribieren
description: noScribe und Noforgetti transkribieren beide auf deinem Rechner. Noforgetti nimmt Gespräche auch selbst auf. Der Vergleich, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-25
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
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 290 € im Jahr. Gesperrt wird nie etwas. | Kostenlos, Open Source unter der GPL-3.0, Spenden sind möglich [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Nichts verlässt den Rechner [1][4]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | Rund 60 Sprachen über Whisper, ohne veröffentlichte Liste. Für Deutsch gibt es ein angepasstes Whisper-Modell [1][5]. |
| Korrigieren | Ein Klick auf ein Wort springt im Ton dorthin. Ein Doppelklick öffnet die Zeile, mit `Strg + Leertaste` läuft der Ton beim Tippen mit, `Strg + Z` nimmt zurück. Ein falsch gehörter Name lässt sich mit einem Klick im ganzen Text ersetzen und merken. | Eigener Editor, der beim Korrigieren den Ton mitspielt [3][7]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF, Untertitel (SRT, WebVTT) und ein Interview-Transkript für Programme wie MAXQDA. | HTML (öffnet in Word), TXT und WebVTT, mit Zeitstempeln, die zu MAXQDA passen [3][4]. |

## Wo noScribe besser ist

- **Pausen und Überlappungen.** noScribe schreibt sie ins Transkript [3]. Noforgetti trennt die Stimmen und nennt Zeiten, markiert aber weder Pausen noch gleichzeitiges Reden.
- **Linux und Server.** noScribe läuft unter Linux und in Docker auf einem Server [1][6]. Noforgetti nimmt viele Dateien auf einmal auch über die [Kommandozeile](@whisper-windows), aber nur unter {{os}}.
- **Eigene Modelle.** Du kannst eigene faster-whisper-Modelle einbinden [5].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen, wenn du keinen Bot und kein Konto willst und wenn du unter Windows arbeitest. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm noScribe, wenn dein Transkript Pausen und Überlappungen zeigen muss oder wenn du unter Linux arbeitest.

## Wechseln von noScribe

Zieh deine fertigen Transkripte (HTML oder VTT) ins Noforgetti-Fenster. Sie werden zu Notizen mit Sprechern und Zeiten, ohne neu transkribiert zu werden, und spielen den Ton ab, wenn er noch da ist. Aus Audiodateien wird auf dieselbe Weise je eine neue Notiz, siehe [Audiodatei transkribieren](@transcribe-audio-files). Gespräche am Rechner nimmt Noforgetti selbst auf, das macht noScribe nicht [4]. Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. noScribe, README on GitHub. <https://github.com/kaixxx/noScribe>. Geprüft am 2026-12-19.
2. noScribe, Website. <https://noscribe.de/en/>. Geprüft am 2026-12-19.
3. noScribe Docs, Usage. <https://noscribe.de/en/docs/usage/>. Geprüft am 2026-12-19.
4. noScribe Docs, FAQ. <https://noscribe.de/en/docs/faq/>. Geprüft am 2026-12-19.
5. noScribe Docs, Advanced options. <https://noscribe.de/en/docs/advanced-options/>. Geprüft am 2026-12-19.
6. noScribe Docs, Download and installation. <https://noscribe.de/en/docs/download-installation/>. Geprüft am 2026-12-19.
7. noScribe, Releases on GitHub. <https://github.com/kaixxx/noScribe/releases>. Geprüft am 2026-12-19.
