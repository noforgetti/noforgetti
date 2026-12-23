---
id: zoom-transcription
slug: zoom-transkription
title: Zoom-Meeting lokal transkribieren, ohne Bot
description: Zoom-Meetings live mitschreiben und Zoom-Aufnahmen nachträglich transkribieren, auf deinem Rechner und ohne Upload. Kostenlos für dich.
kind: solution
updated: 2026-12-18
---

Noforgetti transkribiert Zoom auf deinem eigenen Rechner ({{os}}), und zwar auf zwei Wegen. Während eines Gesprächs merkt es, dass Zoom dein Mikrofon nutzt, nimmt deine Seite und die Gegenseite als zwei Spuren auf und schreibt nach dem Auflegen eine Notiz, in der steht, wer was gesagt hat. Eine Aufnahme, die du schon hast, ziehst du als MP4- oder M4A-Datei ins Fenster. In beiden Fällen arbeiten Sprachmodelle auf dem Rechner, nach dem einmaligen Download auch offline, und kein Bot tritt der Besprechung bei. Der Ton verlässt den Rechner nicht. Für dich ist Noforgetti kostenlos, privat und im Job.

## Zoom-Meetings live mitschreiben

Alle 2 Sekunden fragt Noforgetti das System, ob Zoom gerade ein Mikrofon nutzt. Ist das so, beginnt die Aufnahme etwa 4 Sekunden nach Beginn des Gesprächs und endet meist wenige Sekunden, nachdem du es verlassen hast, spätestens nach etwa einer Minute. Das klappt mit der Zoom-App und mit Zoom in Edge, Chrome, Firefox, Brave, Opera, Vivaldi oder Arc. Ein Browser startet eine Aufnahme nur, wenn eines seiner Fenster nach einem Zoom-Gespräch aussieht.

Die Notiz heißt wie das Zoom-Fenster, mit verbundenem Kalender wie der Termin. Gibt beides nichts her, heißt sie *Zoom-Gespräch*, und eine Zusammenfassung schlägt später einen Titel aus dem Gesagten vor. Im Standardmodus **Erst fragen** läuft die Aufnahme sofort mit, noch bevor jemand geantwortet hat (der Teil bis zum Ja ist dann ohne Einwilligung aufgenommen, auch wenn du ihn verwirfst; wähl **Nur von Hand**, wenn das nicht in Frage kommt), und eine kleine Karte fragt, ob du sie behalten willst. **Verwerfen** löscht alles, was bis dahin aufgenommen wurde.

Dein Mikrofon ist eine eigene Spur, deine Beiträge stehen deshalb immer unter deinem Namen (oder *Ich*, wenn du keinen eingetragen hast). Die Gegenseite wird zu *Teilnehmer 1*, *Teilnehmer 2* und so weiter, eine einzelne Stimme heißt *Teilnehmer*. Ein Klick auf einen Namen in der Notiz, und du trägst ein, wer das ist.

## Zoom-Aufnahme nachträglich transkribieren

Jede Zoom-Aufnahme, die als Datei auf deinem Rechner liegt, kannst du nachträglich transkribieren. Zieh sie ins Noforgetti-Fenster oder klick in den Gesprächen auf **Datei transkribieren…**.

| Was du hast | Was du ablegst |
|---|---|
| Eine lokale Zoom-Aufnahme | Das MP4-Video oder die Datei `audio_only.m4a` daneben. Die M4A enthält nur den Ton und ist kleiner. Leg nur eine der beiden Dateien ab, sonst entstehen zwei Notizen vom selben Gespräch. |
| Eine Audiodatei pro Teilnehmer (eine Option in den Aufnahme-Einstellungen von Zoom) | Den Ordner mit diesen Dateien. Noforgetti nimmt die Dateien, die direkt darin liegen, Unterordner nicht. Jede Datei wird zu einer eigenen Notiz mit dem Dateinamen als Titel, und der beginnt mit dem Namen der Person. Zu einem Gespräch zusammengeführt werden die Dateien nicht. |
| Eine Aufnahme in der Zoom-Cloud | Erst herunterladen, dann die Datei ablegen. |

Eine Aufnahme ist eine gemischte Spur. Jede Stimme bekommt deshalb eine Nummer, deine auch. Als Richtwert dauert eine Stunde Audio mit dem Standardmodell auf einem aktuellen Laptop etwa zwölf Minuten, die App sagt es dir auch selbst, während sie arbeitet. Formate und Grenzen im Detail: [Audiodatei offline transkribieren](/de/audiodatei-transkribieren/).

## Zoom-Transkription und Datenschutz

Aufnahme und Transkription laufen auf deinem Rechner. Hochgeladen wird nichts, ein Konto bei Noforgetti gibt es nicht, und Zoom bekommt von der Transkription nichts mit. Den Ton eines aufgenommenen Gesprächs hebt Noforgetti standardmäßig 30 Tage nach dem Schreiben der Notiz auf, damit du nachhören kannst. Unter *Einstellungen → Aufnahme → Audio aufbewahren* wählst du *Nie* (dann löscht Noforgetti ihn, sobald die Notiz geschrieben ist), 7, 30 oder 90 Tage oder *Immer*. Eine Zoom-Aufnahme, die du ins Fenster ziehst, bleibt, wo sie ist, und wird nicht verändert.

Eine Zusammenfassung ist freiwillig. Das eingebaute Modell und Ollama schreiben sie auf dem Rechner. Wählst du ChatGPT oder einen Anbieter per API-Schlüssel, bekommt dieser das Transkript. Darf das Transkript den Rechner nicht verlassen, bleib beim eingebauten Modell oder bei Ollama. Mehr dazu unter [KI-Meetingprotokoll und DSGVO](/de/meeting-transkription-dsgvo/).

## Gespräche in anderen Sprachen

Zoom-Gespräche sind oft international. Das Modell wählst du unter *Einstellungen → Transkription → Sprachmodell*, die Sprache darüber bei *Sprache der Gespräche*. Wählst du ein neues Modell, lädt es zuerst, und das bisherige bleibt aktiv, bis der Download fertig ist.

| Modell | Sprachen | Gut zu wissen |
|---|---|---|
| Parakeet (Standard) | 25 europäische Sprachen, erkennt sie selbst | Schnell auf jedem Rechner und erfindet keinen Text. |
| Cohere Transcribe | 14, du stellst die Sprache ein | Genauester Wortlaut, gerade auf Deutsch. Braucht 16 GB Arbeitsspeicher und etwa viermal so lange wie Parakeet. |
| Canary | Deutsch, Englisch, Spanisch, Französisch, du stellst die Sprache ein | Glättet undeutliche Stellen, statt Lücken zu lassen. |
| Whisper | 99 | Langsam. Erfindet bei schlechter Leitung manchmal Text. Mit eingestellter Sprache arbeitet es verlässlicher. |
| Omnilingual | über 1.600 | Schreibt alles klein und ohne Satzzeichen. |

## Sag den anderen Bescheid

Im Zoom-Gespräch erscheint kein Bot und kein zusätzlicher Teilnehmer. Dass du aufnimmst, erfahren die anderen also nur von dir. Wer in Deutschland ohne Einwilligung aller Beteiligten aufnimmt, macht sich strafbar (§ 201 StGB). Die Karte beim Beginn des Gesprächs hat den Link **Hinweis für den Chat kopieren**, der einen fertigen Satz für den Zoom-Chat kopiert. Den Wortlaut passt du unter *Einstellungen → Datenschutz* an. Widerspricht jemand, löscht **Verwerfen** auf der Karte die Aufnahme sofort. Später im Gespräch geht das über *Aufnahme verwerfen…* im Menü am Symbol oder mit `Strg + Alt + F10`, nach einer Rückfrage. Für Aufnahmen, die du später transkribierst, gilt dasselbe: Transkribier nur Aufnahmen von Menschen, die der Aufnahme zugestimmt haben. Mehr dazu unter [Gespräche aufnehmen: Was ist erlaubt?](/de/gespraeche-aufnehmen-erlaubt/)

## Häufige Fragen

### Brauche ich ein kostenpflichtiges Zoom-Abo?

Nein. Noforgetti nutzt weder die Aufzeichnung noch die Transkription von Zoom. Es nimmt den Ton auf deinem Rechner auf und funktioniert deshalb mit jedem Zoom-Konto, mit dem du teilnimmst.

### Kann ich eine Zoom-Aufnahme nachträglich transkribieren?

Ja. Zieh die MP4- oder M4A-Datei ins Noforgetti-Fenster. Die Datei bleibt, wo sie ist, und wird nicht verändert.

### Geht das offline?

Die Transkription ja, sobald das Sprachmodell geladen ist (bei Parakeet etwa 670 MB). Das Gespräch in Zoom selbst braucht natürlich Internet.

### Auf welchen Rechnern läuft Noforgetti?

Unter {{os}}. Eine App fürs Handy gibt es nicht.

### Was kostet das?

Nichts, für alle, auch im Job und in großen Organisationen; Noforgetti ist Open Source. Organisationen, die eine Rechnung und Support wollen, nehmen das [Organisationspaket](@business) für 39 € pro Person und Jahr. Mehr dazu unter [Noforgetti für Firmen](/de/firmen/).

## Download

Lade Noforgetti aus der [neuesten Version](https://github.com/noforgetti/noforgetti/releases/latest) herunter und folge der [Hilfe](/de/hilfe/). Dein nächstes Zoom-Gespräch schreibt Noforgetti dann von selbst mit.
