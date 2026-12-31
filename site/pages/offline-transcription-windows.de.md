---
id: offline-transcription-windows
slug: transkription-offline-windows
title: Sprache in Text umwandeln, offline unter Windows
description: Gespräche und Audiodateien unter Windows offline transkribieren: keine Cloud, kein Konto, ein Schalter sperrt jede Verbindung. Kostenlos für dich.
kind: solution
updated: 2026-12-29
---

Noforgetti wandelt Sprache auf deinem Windows-Rechner in Text um, ohne Internet. Das gilt für Gespräche in Teams, Zoom, Google Meet und anderen Apps genauso wie für Audio- und Videodateien. Nach dem einmaligen Laden des Sprachmodells läuft die Spracherkennung vollständig auf dem Rechner, und der Offline-Modus sorgt dafür, dass Noforgetti keine einzige Verbindung mehr öffnet. Ein Konto brauchst du nicht. Für dich ist es kostenlos.

## So richtest du es für den Betrieb ohne Internet ein

**Für einen Rechner, der nie online sein soll:** Nimm das Offline-Paket, einen Ordner mit App und Sprachmodell. Bring ihn auf einem USB-Stick mit, öffne darin Noforgetti und klick auf „Los geht’s“. Der Rechner geht dabei kein einziges Mal ins Internet. Die Modelle kannst du auch mit einem Browser woanders herunterladen und in Noforgetti einlesen. Beides steht Schritt für Schritt unter [Komplett offline nutzen](@help-offline).

**Für einen Rechner, der einmal online gehen darf:**

1. Installiere Noforgetti und schalte auf der ersten Seite **Komplett offline** ein. Es lädt einmal das Sprachmodell Parakeet, etwa 670 MB, und danach nichts mehr.
2. Willst du auch Zusammenfassungen, lade unter *Einstellungen → Zusammenfassung* das eingebaute Modell. Noforgetti fragt, ob es dafür einmal ins Internet darf. Qwen 3.5 gibt es in zwei Größen: 4B mit etwa 3 GB, braucht 8 GB Arbeitsspeicher, und 9B mit etwa 5,7 GB, braucht 16 GB, dauert länger und ist bei langen Gesprächen genauer.
3. Ab jetzt transkribiert Noforgetti Gespräche und Dateien, fasst zusammen und beantwortet Fragen zu deinen Notizen, alles auf dem Rechner.

Im Offline-Modus gibt es keine Updates, keine Lizenzverlängerung, kein Feedback und keine Absturzberichte, und ChatGPT und API-Schlüssel sind abgeschaltet. Unten links im Fenster steht „Offline“.

## Wie du prüfst, dass nichts rausgeht

Jede Verbindung, die Noforgetti überhaupt öffnen kann, steht mit Zweck und Schalter unter [Was ins Internet geht](@help-connections). Mit eingeschaltetem Offline-Modus kannst du es in der Windows-Firewall oder mit einem Werkzeug wie dem Ressourcenmonitor nachsehen. Die Notizen sind Textdateien in einem Ordner deiner Wahl, standardmäßig `Dokumente\Noforgetti`.

## Was der Rechner können sollte

- **Transkription:** läuft auf dem Prozessor, eine Grafikkarte ist nicht nötig. Als Richtwert braucht eine Stunde Audio mit Parakeet auf einem aktuellen Laptop etwa zwölf Minuten.
- **Zusammenfassung auf dem Rechner:** 8 GB Arbeitsspeicher für das kleinere Modell, 16 GB für das größere.
- **Windows:** Windows 10 und 11.

## Wo ein Cloud-Dienst besser ist

Große Cloud-Modelle schreiben Zusammenfassungen oft flüssiger als ein Modell, das auf einem Laptop läuft. Wenn das für deine Gespräche wichtiger ist als der Datenschutz, kannst du in Noforgetti dein ChatGPT-Abo oder einen API-Schlüssel wählen. Dann geht der Text der Notiz an diesen Anbieter, die Tonaufnahme nicht. Die Transkription bleibt immer auf deinem Rechner.

Die Diktierfunktion von Windows (`Windows + H`) ist zum Tippen gedacht, nicht für Aufnahmen von Gesprächen oder Dateien.

## Häufige Fragen

### Welche Sprachen gehen offline?

Parakeet erkennt 25 europäische Sprachen von selbst, auch Deutsch. Für andere Sprachen wählst du unter *Einstellungen → Transkription → Sprachmodell* Whisper (99 Sprachen), Cohere Transcribe 2 (14 Sprachen, braucht 16 GB) oder Omnilingual (über 1.600 Sprachen). Auch diese Modelle lädst du einmal und nutzt sie danach offline.

### Geht das auch mit Dateien?

Ja. Zieh MP3, M4A, WAV, MP4 und viele weitere Formate ins Fenster. Mehr unter [Audiodatei transkribieren](@transcribe-audio-files).

### Und auf dem Mac?

Noforgetti läuft auch auf Macs mit Apple-Chip ab macOS 14.6 und transkribiert dort genauso ohne Internet.
