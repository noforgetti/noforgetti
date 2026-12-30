---
id: whisper-windows
slug: whisper-windows
title: Whisper unter Windows: Spracherkennung lokal, ohne Python
description: Whisper und Parakeet unter Windows mit einem Installer nutzen, ohne Python und Kommandozeile: Dateien und Gespräche lokal transkribieren. Kostenlos.
kind: solution
updated: 2026-12-28
---

Whisper ist ein bekanntes Modell für Spracherkennung, das auf dem eigenen Rechner laufen kann. Unter Windows heißt das aber oft: Python installieren, Pakete laden, Befehle in die Kommandozeile tippen. Noforgetti bringt Whisper und weitere Modelle in einer gewöhnlichen Windows-App mit. Du installierst sie mit einem Doppelklick, ziehst eine Datei ins Fenster oder lässt ein Gespräch in Teams oder Zoom mitschreiben. Alles läuft lokal, ohne Konto, und für dich kostenlos.

## Welches Modell für welche Sprache

Noforgetti hat mehrere Modelle. Du wählst sie unter *Einstellungen → Transkription → Sprachmodell*.

| Modell | Sprachen | Wann es passt |
|---|---|---|
| Parakeet | 25 europäische Sprachen, erkennt die Sprache selbst | Deutsch, Englisch und die anderen europäischen Sprachen. Schnell und zuverlässig. |
| Whisper | 99 Sprachen | Sprachen, die Parakeet nicht kann. Langsamer, und bei schlechtem Ton kann es Text erfinden oder die Sprache wechseln. |
| Cohere Transcribe 2 | 14 Sprachen, darunter Chinesisch, Japanisch, Koreanisch | Der genaueste Wortlaut. Läuft auf dem Grafikchip, braucht 16 GB Arbeitsspeicher und etwa doppelt so lange wie Parakeet. |
| Omnilingual | über 1.600 Sprachen | Seltene Sprachen. Schreibt alles klein und ohne Satzzeichen. |

Für Deutsch ist Parakeet die bessere Wahl als Whisper: Es ist schneller und bleibt auch bei abgehacktem Ton in der richtigen Sprache. Als Richtwert braucht eine Stunde Audio mit Parakeet auf einem aktuellen Laptop etwa zwölf Minuten.

## So legst du los

1. Installiere Noforgetti. Beim ersten Start lädt es das Sprachmodell, das am besten zu deinem Rechner und deiner Sprache passt, 0,5 bis 2,3 GB. Ein anderes Modell lädt es, sobald du es auswählst.
2. Zieh eine Audio- oder Videodatei ins Fenster, oder einen ganzen Ordner.
3. Noforgetti schreibt eine Notiz mit Zeitstempeln und getrennten Sprechern. Daraus exportierst du Word, PDF oder Untertitel (SRT, WebVTT).

Gespräche in Teams, Zoom, Google Meet, Webex und anderen Apps erkennt Noforgetti von selbst und schreibt sie genauso mit, ohne Bot.

## Für die Kommandozeile

Noforgetti transkribiert auch ohne Fenster, eine Datei, viele oder einen ganzen Ordner:

```powershell
Noforgetti.exe --transcribe interview.mp3 vorlesung.mp4 --out C:\Texte --format srt
```

`--format` ist `md` (Vorgabe), `txt`, `srt`, `vtt`, `docx` oder `pdf`. Der Name eines Modells hinter den Dateien wählt dieses Modell. Liegt ein Text schon im Ordner, wird die Datei übersprungen; eine lange Liste macht so dort weiter, wo sie aufgehört hat. Es gelten die Einstellungen aus dem Fenster, etwa Sprache und Sprecher unterscheiden.

Mit `--mcp` stellt Noforgetti deine Notizen einem KI-Assistenten auf deinem Rechner zur Verfügung. Eine Python-Schnittstelle zu den Modellen selbst bietet Noforgetti nicht. Wer die rohen Modelle in eigenen Programmen braucht, ist mit einer Bibliothek wie whisper.cpp besser bedient.

## Ist das wirklich offline?

Ja, nach dem einmaligen Laden der Modelle. Der Offline-Modus unter *Einstellungen → Datenschutz* sperrt dann jede Verbindung. Was Noforgetti überhaupt mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Mehr zum Arbeiten ohne Netz unter [Transkription offline unter Windows](@offline-transcription-windows).

## Häufige Fragen

### Brauche ich eine Grafikkarte?

Nein. Die Spracherkennung läuft auf dem Prozessor.

### Welche Dateien gehen?

MP3, M4A, WAV, FLAC, OGG, MP4, MOV, MKV und viele mehr. Die ganze Liste steht unter [Audiodatei transkribieren](@transcribe-audio-files).

### Was kostet es?

Nichts, für alle, auch im Job und in großen Organisationen; Noforgetti ist Open Source. Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein [Support-Paket](@business) ab 490 € im Jahr.
