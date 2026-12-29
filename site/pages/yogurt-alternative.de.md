---
id: yogurt-alternative
slug: yogurt-alternative
title: Noforgetti oder Yogurt? Zwei Programme im Vergleich
description: Beide sind kostenlos, Open Source und transkribieren auf deinem Rechner. Wo Yogurt besser ist, wo Noforgetti, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-29
---

Yogurt und Noforgetti sind beide kostenlos und Open Source, transkribieren auf deinem Rechner und schicken keinen Bot ins Gespräch. Beide laufen unter Windows und auf dem Mac. Yogurt gibt es auch für Linux, fürs iPhone als Beta, und es kann diktieren. Noforgetti trennt die Stimmen der anderen in jeder Anruf-App, nimmt auch Telefongespräche von selbst auf und legt jede Notiz als normale Datei in deinen Ordner.

## Noforgetti und Yogurt im Vergleich

Jede Angabe zu Yogurt stammt von den eigenen Seiten und aus dem öffentlichen Quellcode von Yogurt, gelesen am 2026-12-22 (Version 0.3.124), die Größe am 2026-12-29. Yogurt veröffentlicht oft mehrmals pro Woche eine neue Version, schau deshalb im Zweifel dort nach.

| | Noforgetti | Yogurt |
|---|---|---|
| Preis und Lizenz | Kostenlos, Open Source (GPL 3.0), kein Konto. Für Organisationen gibt es ein freiwilliges Paket mit Rechnung und Support. | Kostenlos, Open Source (MIT), kein Konto [1][2]. |
| Wer hat was gesagt | Trennt die Stimmen der Gegenseite an ihrem Klang, in jeder App und am Telefon: „Teilnehmer 1“, „Teilnehmer 2“. Du klickst auf die Nummer und trägst den Namen ein. Wie gut die Trennung klappt, hängt vom Ton ab. Bei einem Treffen im Raum trennt es die Stimmen am Mikrofon. | Übernimmt Namen aus Zoom, Teams und Meet, wenn die App anzeigt, wer spricht. Sonst stehen alle anderen zusammen unter „Them“. Bei einem Treffen im Raum trennt es die Stimmen am Mikrofon [3][4]. |
| Gespräche erkennen | Unter Windows in 24 Programmen, von Teams und Zoom bis 3CX, Phone Link, WhatsApp und Signal. Nimmt ab der ersten Sekunde auf und fragt, ob die Aufnahme bleiben soll; auf Wunsch ohne Frage. | Bietet an aufzunehmen, wenn ein Gespräch beginnt: laut Hersteller bei Zoom, Teams und Meet, im Quellcode auch bei Webex, Slack, Discord, WhatsApp, auf dem Mac bei FaceTime und im Browser rund um einen Kalendertermin mit Gesprächslink [2][3][14]. Die Aufnahme beginnt nach deinem Klick. Andere Programme, etwa die 3CX-App, nimmst du von Hand auf. |
| Wo die Notizen liegen | Jede Notiz ist eine Textdatei (Markdown) in deinem Ordner. Dazu Word, PDF und Untertitel. | In einer Bibliothek im Datenordner des Programms. Auf Wunsch legt es zu jedem Gespräch eine Markdown-Kopie in einen Ordner [2][5]. |
| Größe | Ein Programm von rund 68 MB. Das Sprachmodell kommt mit 0,7 GB dazu. Das Modell für Kurzfassungen (je nach Arbeitsspeicher 3 oder 5,7 GB) ist beim Einrichten ausgewählt, wenn dein Rechner dafür reicht, und lässt sich abwählen. | Installationsprogramm unter Windows 444 MB, am Mac 204 MB [6], dazu die Modelle, die es beim Einrichten lädt. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, Whisper kennt 99. Die Oberfläche gibt es auf Deutsch und Englisch. | 99 Sprachen. Voreingestellt ist Englisch, für andere wählst du „Auto“ oder die Sprache [2][3]. Die Oberfläche gibt es in 32 Sprachen [2]. |
| Geräte | {{os}}, auch mit ARM-Prozessor. | Windows x64, Mac mit Apple-Chip, Linux x64 [1]. iPhone und Apple Watch als öffentliche Beta [8]. |
| Was ins Internet geht | Ein Protokoll zeigt jede Verbindung mit Zeit und Adresse, und der Offline-Modus sperrt alle. Keine Telemetrie. | Laut Hersteller keine Telemetrie. Online geht es zum Laden der Modelle, etwa einmal am Tag für die Suche nach Updates (abschaltbar) und für das, was du einrichtest, etwa einen geteilten Link oder eine Online-KI [9][15]. |
| Für die IT | Vorgaben für den ganzen Betrieb, stille Installation. | Stille Installation je Benutzer [10]. Vorgaben für den Betrieb haben wir nicht gefunden. |

## Wo Yogurt besser ist

- **Linux und iPhone.** Yogurt läuft unter Linux und hat eine Beta fürs iPhone [1][8]. Noforgetti läuft unter {{os}}.
- **Namen aus dem Gespräch.** In Zoom, Teams und Meet übernimmt Yogurt die Namen der Teilnehmer [3].
- **32 Sprachen in der Oberfläche.** Noforgetti gibt es auf Deutsch und Englisch [2].
- **Diktieren.** Unter Mac und Windows tippt Yogurt dein Diktat in jede App [11]. Noforgetti diktiert nicht.
- **Teilen.** Yogurt erzeugt auf Wunsch einen verschlüsselten Link zu einem Gespräch [12]. Bei Noforgetti gibst du die Datei weiter.
- **Umzug von Granola.** Yogurt übernimmt deine Notizen aus Granola [3].
- **Signiert und im Store.** Das Installationsprogramm von Yogurt ist signiert und steht im Microsoft Store [7][13].

## Wer was wählen sollte

Nimm Yogurt, wenn du Linux oder das iPhone benutzt, viel diktierst oder Gespräche per Link teilen willst.

Nimm Noforgetti, wenn du unter Windows arbeitest und wissen willst, wer was gesagt hat, auch am Telefon und in Programmen, die keine Namen verraten. Oder wenn deine Notizen normale Dateien sein sollen, die du auch ohne das Programm öffnen kannst.

## Wechseln von Yogurt

1. Schalte in Yogurt unter „Einstellungen“, „Speicher & Sicherung“ die Option „Eine Kopie jedes Meetings in einem Ordner sichern“ ein.
2. Klick bei „Frühere Meetings sichern“ auf „Speichern“, damit auch die alten Gespräche dabei sind.
3. Leg die Dateien in den Ordner `Meetings` in deinem Notizen-Ordner von Noforgetti.

Danach stehen sie in deiner Gesprächsliste, mit Zusammenfassung, eigenen Notizen und Transkript, und lassen sich durchsuchen. Liegt der Ton daneben, kannst du ihn auch abspielen.

Du kannst beide Programme eine Zeit lang nebeneinander benutzen. Melden sich beide beim selben Gespräch, nimm nur in einem auf.

Weitere Vergleiche findest du unter [Lokale KI-Notizprogramme für Windows](@local-note-takers).

## Quellen

Alle Seiten am 2026-12-22 geöffnet und gelesen.

1. Yogurt, Funktionen, Systemvoraussetzungen und Fragen. <https://yogurt.so/llms-full.txt>.
2. Yogurt, README. <https://github.com/FrigadeHQ/yogurt/blob/main/README.md>.
3. Yogurt, FAQ. <https://yogurt.so/faq>.
4. Yogurt, „calls are never numbered“. <https://github.com/FrigadeHQ/yogurt/pull/323>.
5. Yogurt, Security. <https://yogurt.so/security>.
6. Yogurt, Release 0.3.128. <https://github.com/FrigadeHQ/yogurt/releases/tag/v0.3.128>. Geprüft am 2026-12-29.
7. Yogurt im Microsoft Store. <https://apps.microsoft.com/detail/XPFMT61QN6ZWRF>.
8. Yogurt für iPhone. <https://yogurt.so/iphone>.
9. Yogurt, Privacy. <https://yogurt.so/privacy>.
10. Yogurt, Einstellungen des Installationsprogramms. <https://github.com/FrigadeHQ/yogurt/blob/main/app/electron-builder.yml>.
11. Yogurt, Dictation. <https://yogurt.so/dictation>.
12. Yogurt, Sharing. <https://yogurt.so/sharing>.
13. Yogurt für Windows. <https://yogurt.so/windows>.
14. Yogurt, Quellcode der Gesprächserkennung. <https://github.com/FrigadeHQ/yogurt/blob/v0.3.124/app/src/main/detect.ts>.
15. Yogurt, Release 0.3.123. <https://github.com/FrigadeHQ/yogurt/releases/tag/v0.3.123>.
