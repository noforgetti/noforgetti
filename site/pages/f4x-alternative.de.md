---
id: f4x-alternative
slug: f4x-alternative
title: f4x-Alternative: Transkription auf deinem Rechner statt auf dem Server
description: f4x lädt Aufnahmen auf einen Server in Deutschland, Noforgetti transkribiert auf deinem Rechner. Der Vergleich, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-28
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. f4x heißt heute „automatische Transkription“ und steckt im Programm f4 von audiotranskription.de: Du lädst Dateien verschlüsselt auf einen Server des Anbieters in Deutschland, korrigierst und codierst das Ergebnis dann in f4. Für Interviews in der Forschung ist f4 ein eingeführtes Werkzeug, Gespräche aufnehmen kann es nicht.

## Noforgetti und f4x im Vergleich

Jede Angabe zu f4x stammt von den eigenen Seiten von f4x. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-28). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von f4x. Die Preise sind Listenpreise in Euro einschließlich Mehrwertsteuer, ohne Abo.

| | Noforgetti | f4x |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | Auf einem Server des Anbieters in Deutschland, bei Hetzner in einem nach ISO 27001 zertifizierten Rechenzentrum. Der Ton wird nach der Erkennung gelöscht, das Rohtranskript eine Stunde nach dem Abholen [1][2]. Korrigieren und Auswerten laufen lokal in f4 [1]. Ab April 2027 bietet f4 laut Anbieter auch eine Spracherkennung auf dem eigenen Rechner an [2]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Keiner. f4 verarbeitet vorhandene Audio- und Videodateien [1][3]. |
| Konto | Keins. | Ein kostenloses f4-Konto, mit 15 Minuten Guthaben zum Ausprobieren [3][4]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | f4 für Windows und macOS, dazu ein Zugang im Browser; nicht auf Handy oder Tablet [1][4]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Guthaben pro Minute: 2 Stunden 23 €, 6 Stunden 45 €, 12 Stunden 79 €, 50 Stunden 329 €. Zum Korrigieren und Auswerten in f4 dazu eine Lizenz, regulär ab 149 € für 6 Monate, für Studierende ab 29 € für 3 Monate [3]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Laut Anbieter werden die Dateien nie zum Training verwendet [1][2]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | 46 Sprachen, darunter Deutsch, eine Sprache pro Datei [1][2]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF, Untertitel (SRT, WebVTT) und ein Interview-Transkript für Programme wie MAXQDA. | Word und SRT, RTF im Webportal, ganze Projekte über REFI-QDA an MAXQDA, ATLAS.ti und NVivo [1][2]. |

## Wo f4x besser ist

- **Auswerten im selben Programm.** In f4 korrigierst du mit Zeitstempeln für jedes Wort, dann codierst und vergleichst du Fälle im selben Programm [2][4]. Noforgetti hat keine Funktionen zum Codieren.
- **MAXQDA, ATLAS.ti, NVivo.** f4 übergibt ganze Projekte über REFI-QDA [1].
- **Regeln nach Dresing und Pehl.** Die Transkriptionsregeln, die in der deutschen Sozialforschung üblich sind, mit kostenlosem Leitfaden [5].
- **Lizenzen für Hochschulen.** Netzwerk- und Campuslizenzen, kostenlose Lizenzen für die Lehre und ein Vertrag zur Auftragsverarbeitung im Konto [1][3].
- **Kein starker Rechner nötig.** Die Erkennung läuft auf dem Server, für das Rohtranskript reicht der Browser [1].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm f4, wenn du Interviews nach Dresing und Pehl transkribierst und sie im selben Programm oder in MAXQDA, ATLAS.ti oder NVivo auswertest.

## Wechseln von f4x

Deine Audiodateien ziehst du ins Noforgetti-Fenster, dann wird aus jeder eine Notiz, siehe [Audiodatei transkribieren](@transcribe-audio-files). Ein fertiges Transkript als SRT-Datei übernimmt es genauso, ohne neu zu transkribieren. Der Ton bleibt dabei auf deinem Rechner. Gespräche am Rechner nimmt Noforgetti selbst auf. Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. audiotranskription.de, f4x. <https://www.audiotranskription.de/f4/automatische-transkription/>. Geprüft am 2026-12-28.
2. audiotranskription.de, Automatic transcription in f4. <https://www.audiotranskription.de/en/ai/automatic-transcription/>. Geprüft am 2026-12-28.
3. audiotranskription.de, Prices. <https://www.audiotranskription.de/en/f4-features/prices/>. Geprüft am 2026-12-28.
4. audiotranskription.de, f4transkript, f4analyse und f4x. <https://www.audiotranskription.de/f4transkript-f4analyse-und-f4x/>. Geprüft am 2026-12-28.
5. audiotranskription.de, Home. <https://www.audiotranskription.de/en/>. Geprüft am 2026-12-28.
