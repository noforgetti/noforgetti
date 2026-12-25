---
id: transcribe-audio-files
slug: audiodatei-transkribieren
title: Audiodatei offline transkribieren, kostenlos
description: MP3, M4A, WAV oder MP4 in Text umwandeln, direkt auf deinem Rechner und auch offline. Ohne Upload, ohne Anmeldung, kostenlos für dich.
kind: solution
updated: 2026-12-25
---

Mit Noforgetti wandelst du Audio- und Videodateien auf deinem eigenen Rechner ({{os}}) in Text um. Du ziehst eine Datei oder einen ganzen Ordner ins Fenster oder klickst in den Gesprächen auf **Datei transkribieren…**, und Noforgetti schreibt daraus eine Notiz mit Zeitstempeln, in der die Sprecher unterschieden sind. Es liest MP3, M4A, WAV, FLAC, OGG, Sprachnachrichten aus WhatsApp und Telegram, MP4, MOV, MKV und die weiteren Formate unten in der Tabelle. Die Spracherkennung läuft lokal auf dem Rechner. Die Datei wird also nirgends hochgeladen, und anmelden musst du dich auch nicht. Für dich ist Noforgetti kostenlos, privat und im Job.

## So transkribierst du eine Datei

1. Installiere Noforgetti. Beim ersten Start lädt es einmal im Hintergrund das Sprachmodell herunter (bei Parakeet, dem Standard, etwa 670 MB). Danach geht das Transkribieren auch offline.
2. Öffne das Fenster über das Noforgetti-Symbol neben der Uhr.
3. Zieh eine oder mehrere Dateien ins Fenster. Ein Ordner geht auch: Dann nimmt Noforgetti die Audio- und Videodateien, die direkt darin liegen, Unterordner nicht. Lieber mit Dialog? Dann klick in den Gesprächen auf **Datei transkribieren…** und wähl eine Datei aus.
4. In den Gesprächen erscheint sofort eine Zeile mit dem Fortschritt, ein Klick auf das X bricht ab. Die Dateien kommen in eine Warteschlange und werden nacheinander transkribiert. Solange das läuft, zeigt das Symbol einen offenen Ring.
5. Jede fertige Datei steht in den Gesprächen als eigene Notiz. Ein Klick auf den Titel öffnet sie.

## Welche Formate gehen

| Woher die Datei oft kommt | Dateitypen |
|---|---|
| Sprachmemos und Diktier-Apps auf dem Handy | M4A, AAC, WAV (auch 24 Bit), MP3, 3GP, 3G2, AMR |
| Sprachnachrichten aus WhatsApp und Telegram | OPUS, OGG, OGA |
| Musik, Podcasts, Hörbücher | MP3, FLAC, OGG, WMA, AIFF, AIF, AIFC, M4B, MKA |
| Videos, Bildschirm- und Besprechungsaufnahmen | MP4, M4V, MOV, MKV, WebM, AVI, WMV, ASF |

Noforgetti erkennt das Format am Inhalt, nicht an der Endung. Eine Sprachnachricht funktioniert deshalb auch dann, wenn sie mit der „falschen“ Endung wie `.ogg`, `.oga` oder `.opus` gespeichert wurde. WMA, WMV, ASF und AVI liest Noforgetti über die Medienkomponenten von Windows, das geht nur unter Windows. Bei Videos nutzt Noforgetti nur den Ton.

## Video transkribieren

Ein Video behandelt Noforgetti wie eine Audiodatei. Die Notiz enthält den gesprochenen Text mit Zeitstempeln. Über **Exportieren** in der Notiz bekommst du daraus auch Untertitel (SRT oder WebVTT), außerdem Word und PDF.

## Wie lange es dauert

Das hängt vom Rechner und vom Modell ab. Als Richtwert dauert eine Stunde Audio mit Parakeet auf einem aktuellen Laptop etwa zwölf Minuten, die App sagt es dir auch selbst, während sie arbeitet. Cohere Transcribe, das Modell mit dem genauesten Wortlaut, braucht mit dem Grafikchip eines aktuellen Laptops etwa doppelt so lange, ohne ihn deutlich länger. Du kannst das Fenster währenddessen schließen, Noforgetti arbeitet im Hintergrund weiter.

## Wer was gesagt hat

Die meisten Dateien sind eine gemischte Aufnahme. Noforgetti behandelt deshalb alle darin wie die Gegenseite eines Gesprächs. Mit **Sprecher unterscheiden** (standardmäßig an, unter *Einstellungen → Transkription*) werden die Stimmen zu *Teilnehmer 1*, *Teilnehmer 2* und so weiter, in der Reihenfolge, in der sie zuerst sprechen. Auch deine eigene Stimme bekommt eine Nummer, denn eine Datei hat keine eigene Mikrofonspur. Hört Noforgetti nur eine Stimme, heißt sie *Teilnehmer*. Klick in der Notiz auf einen Namen und tipp ein, wer das ist. Der Name ändert sich dann in der ganzen Notiz.

Liegt links und rechts je eine Seite des Gesprächs, wie bei Anrufrekordern und Interviews mit zwei Ansteckmikrofonen, merkt Noforgetti das und hört jede Seite für sich. Dann bleiben auch zwei Leute auseinander, die gleichzeitig reden.

Zwei ähnliche Stimmen auf einer schlechten Telefonleitung können bei kurzen Antworten noch verwechselt werden.

## Was du bekommst

Pro Datei eine Notiz in deinem Notizen-Ordner (standardmäßig `Dokumente\Noforgetti`) unter `Meetings\<Jahr-Monat>\`. Die Notiz trägt den Dateinamen als Titel und das Änderungsdatum der Datei als Datum, hat an jeder Zeile einen Zeitstempel und nennt das Modell, das transkribiert hat. Du öffnest sie im Fenster oder in jedem Editor, etwa in Obsidian. Fehlt einer Datei das Ende, etwa nach einem abgebrochenen Download, steht das über dem Text.

Ein Klick auf ein Wort spielt die Aufnahme ab dort, ein Doppelklick auf eine Zeile öffnet sie zum Korrigieren. Du kannst das Transkript kopieren, übersetzen, als Word-Dokument, PDF, Untertitel oder Interview-Transkript exportieren und mit **Zusammenfassen** eine Zusammenfassung ergänzen. Die ist freiwillig und in der Notiz als KI-erstellt gekennzeichnet. Das eingebaute Modell und Ollama schreiben sie auf deinem Rechner. Wählst du stattdessen ChatGPT oder einen Anbieter per API-Schlüssel, geht das Transkript an diesen Anbieter. Später findet die Suche die Notiz zusammen mit all deinen Gesprächen.

## Wo deine Datei bleibt

Noforgetti liest die Datei dort, wo sie liegt. Es verschiebt sie nicht, benennt sie nicht um, verändert sie nicht und löscht sie nach dem Transkribieren auch nicht. Die Notiz vermerkt den Pfad der Datei im Frontmatter.

**Löschen** in den Gesprächen verschiebt nur die Notiz in den Papierkorb. Die Datei, aus der sie entstanden ist, bleibt, wo sie ist.

## Was nicht geht

- Kopiergeschützte Dateien, etwa alte iTunes-Käufe (`.m4p`), Hörbücher von Audible oder geschützte WMA-Dateien.
- Beschädigte Dateien. Noforgetti meldet dann, dass sich die Datei nicht lesen ließ.
- Videos ohne Tonspur. Noforgetti meldet, dass die Datei keinen Ton enthält.
- Formate, die nicht in der Tabelle stehen, etwa DSS und DS2 von Diktiergeräten. Exportier sie vorher in der Diktiersoftware als WAV oder MP3.

## Häufige Fragen

### Ist das wirklich kostenlos?

Ja, für alle, auch im Job und in großen Organisationen; Noforgetti ist Open Source. Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein [Support-Paket](@business) ab 290 € im Jahr. Gesperrt wird nie etwas. Mehr dazu unter [Noforgetti für Firmen](/de/firmen/).

### Brauche ich Internet?

Einmal, für den Download des Sprachmodells. Danach transkribiert Noforgetti Dateien auch offline. Die Datei selbst wird nie verschickt.

### Welche Sprachen versteht es?

Parakeet, der Standard, kann 25 europäische Sprachen und erkennt die Sprache beim Transkribieren selbst. Für andere Sprachen wählst du unter *Einstellungen → Transkription → Sprachmodell* ein anderes Modell: Cohere Transcribe kennt 14 Sprachen, darunter Chinesisch, Japanisch, Koreanisch und Arabisch, Whisper 99 Sprachen und Omnilingual mehr als 1.600 Sprachen.

### Kann ich viele Dateien auf einmal transkribieren?

Ja. Zieh alle zusammen ins Fenster oder leg den Ordner ab, in dem sie liegen. Aus jeder Datei wird eine eigene Notiz.

### Auf welchen Rechnern läuft Noforgetti?

Unter {{os}}.

### Und wenn andere Leute auf der Aufnahme sind?

Dann kommt es auch auf deren Einverständnis an. Transkribier nur Aufnahmen von Menschen, die der Aufnahme zugestimmt haben, und gib die Notizen nur weiter, wenn sie nichts dagegen haben. Mehr dazu unter [Gespräche aufnehmen: Was ist erlaubt?](/de/gespraeche-aufnehmen-erlaubt/)

## Download

Lade Noforgetti aus der [neuesten Version](https://github.com/noforgetti/noforgetti/releases/latest) herunter und folge der [Hilfe](/de/hilfe/). Dann zieh deine erste Datei ins Fenster.
