---
id: help-start
slug: hilfe/erste-schritte
title: Erste Schritte mit Noforgetti
description: Herunterladen, der erste Start in fünf Schritten, die Freigaben für das Mikrofon, das Symbol neben der Uhr und alle Tastenkürzel.
kind: help
order: 1
updated: 2026-12-30
---

Noforgetti läuft unter {{os}}. {{getStart}} Auf dem Mac ziehst du Noforgetti aus dem Fenster, das aufgeht, in den Ordner „Programme“ und startest es dort. Von einem anderen Ort geöffnet, bietet es an, selbst umzuziehen. Es läuft pro Benutzer und braucht keine Administratorrechte, keinen Dienst und keinen Treiber. Solange das Programm nicht signiert ist, warnt Windows SmartScreen beim ersten Start vielleicht vor einem unbekannten Herausgeber. „Weitere Informationen“ und dann „Trotzdem ausführen“ startet es.

## Wo das Symbol sitzt

Nach dem Start wartet Noforgetti als Symbol neben der Uhr. Windows versteckt es unter Umständen hinter dem Pfeil `^`. Klick auf den Pfeil und zieh das Symbol nach unten in die Taskleiste, dann siehst du immer, ob gerade aufgenommen wird. Auf dem Mac sitzt das Symbol oben in der Menüleiste.

Ein Linksklick auf das Symbol holt das Fenster nach vorn. Ein Rechtsklick öffnet das Menü am Symbol. Auf dem Mac öffnet jeder Klick das Menü.

![Das Menü am Symbol, wenn nichts läuft](/images/app/tray-menu.png)

*Das Menü am Symbol mit „Aufnahme starten“, „Noforgetti öffnen“, „Automatik pausieren“ und „Noforgetti beenden“.*

Wenn du das Fenster schließt, läuft Noforgetti weiter. Beim ersten Mal sagt dir das eine Meldung. Beenden geht über „Noforgetti beenden“ im Menü am Symbol.

## Der erste Start, Schritt für Schritt

Das Fenster zeigt nur den aktuellen Schritt. Unten siehst du, wie weit das Sprachmodell geladen ist. Der Download beginnt mit „Los geht’s“. Wenn du mittendrin abbrichst, geht es beim nächsten Start am selben Schritt weiter.

1. Willkommen. „Du redest. Noforgetti schreibt mit.“ Oben links wählst du Deutsch oder Englisch. Noforgetti nimmt das Sprachmodell, das zu deiner Sprache und deinem Rechner passt, für Deutsch und Englisch meist Cohere Transcribe 2, mit gutem Grafikchip und 16 GB Arbeitsspeicher das große (2,3 GB), sonst das kleine (etwa 500 MB). Es wird einmal geladen, danach braucht die Transkription kein Internet mehr. Mit „Komplett offline“ geht Noforgetti danach gar nicht mehr ins Internet, und mit „Von Stick oder Ordner…“ auch dafür nicht, siehe [Komplett offline nutzen](@help-offline).
2. Kurz zu dir. Dein Name steht dann in der Notiz statt „Ich“. Und wenn du magst, verbindest du deinen Kalender: Gespräche heißen dann wie deine Termine. Auf dem Mac reicht dafür ein Klick auf „Verwenden“, unter Windows fügst du den Link deines Kalenders ein. Beides geht auch später unter Einstellungen → Allgemein.
3. Auf dem Mac: zwei Fragen von macOS. „Erlauben…“ neben „Mikrofon“ und „Ton des Gesprächs“ lässt macOS je einmal fragen. Beides ist nötig, für deine Worte und die der anderen. Unter Windows erscheint dieser Schritt nur, wenn Windows das Mikrofon sperrt. Er zeigt den Weg in den Windows-Einstellungen (Datenschutz und Sicherheit → Mikrofon) und den Knopf „Einstellungen öffnen“. Ohne Zugriff fehlt deine Stimme in der Notiz.
4. Wenn ein Gespräch beginnt. Drei Karten: „Erst fragen“ (Standard), „Immer aufnehmen“ und „Nur von Hand“. Die drei Modi stehen unter [Aufnehmen](/de/hilfe/aufnehmen/).
5. Alles bereit. Hier schaltest du die Zusammenfassung zu jedem Gespräch ein oder aus, holst das Symbol in die Taskleiste (Windows), wählst den Notizen-Ordner und prüfst den Ton mit zwei Pegeln, die sich bewegen sollen, wenn du sprichst und wenn etwas abspielt.

Legt deine IT den Modus per Regel fest, fällt Schritt 4 weg. Ein Konto gibt es nicht. Die Zusammenfassung entsteht auf deinem Rechner und braucht dafür einmal einen größeren Download; wie groß er ist, steht neben dem Schalter.

## Tastenkürzel

Diese Kürzel gelten überall, auch bei geschlossenem Fenster. Du kannst sie unter Einstellungen → Aufnahme ändern.

| Kürzel | Wirkung |
|---|---|
| `Strg + Alt + R` | Aufnahme starten oder beenden |
| `Strg + Alt + F10` | Aufnahme verwerfen, nach einer Rückfrage |

Diese Kürzel gelten im Fenster:

| Kürzel | Wirkung |
|---|---|
| `Strg + F` | Gespräche durchsuchen, in einer Notiz das Transkript |
| `Strg + K` | Suchen, hingehen, erledigen: ein Feld für alles |
| `Strg + 1`, `Strg + 2`, `Strg + 3` | Gespräche, Fragen, Automatik |
| `Strg + ,` | Einstellungen |
| `Esc` | Schließt Dialog oder Menü, sonst zurück aus Notiz oder Einstellungen |
| `Strg + R` | Aufnehmen, oder Stopp |
| `Strg + O` | Datei transkribieren… |
| `↑` `↓` `Pos1` `Ende` | In Listen und in der Seitenleiste |
| `Enter` | Öffnet die Zeile |
| `Leertaste` | In der Notiz: Abspielen und Pause. In Listen: wählt |
| `←` `→` | In der Notiz: fünf Sekunden zurück oder vor |
| `F2` | Titel umbenennen |
| `Entf` | Gespräch löschen, nach einer Rückfrage |
| `Strg + E` | Zwischen Lesen und Bearbeiten wechseln |
| `Umschalt + F10` | Kontextmenü der Zeile |

Auf dem Mac ersetzt `⌘` die Taste `Strg` bei den Kürzeln im Fenster, und `⌘ ⌫` löscht. Die globalen Kürzel heißen dort `⌃ ⌥ R` und `⌃ ⌥ X`. `⌘ W` schließt das Fenster, Noforgetti läuft in der Menüleiste weiter. `⌘ Q` beendet es.
