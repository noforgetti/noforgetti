---
id: yogurt-alternative
slug: yogurt-alternative
title: Noforgetti oder Yogurt? Zwei kostenlose Programme im Vergleich
description: Beide sind kostenlos, Open Source und transkribieren auf deinem Rechner. Wo Yogurt besser ist, wo Noforgetti, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-22
---

Yogurt und Noforgetti sind beide kostenlos und Open Source, transkribieren auf deinem Rechner und schicken keinen Bot ins Gespräch. Yogurt gibt es auch für Mac, Linux und iPhone, und es kann diktieren. Noforgetti ist für Windows gemacht: Es trennt die Stimmen der anderen in jeder Anruf-App, nimmt auch Telefongespräche von selbst auf und legt jede Notiz als normale Datei in deinen Ordner.

## Noforgetti und Yogurt im Vergleich

Jede Angabe zu Yogurt stammt von den eigenen Seiten und aus dem öffentlichen Quellcode von Yogurt, gelesen am 2026-12-22 (Version 0.3.124). Yogurt veröffentlicht fast täglich etwas Neues, schau deshalb im Zweifel dort nach.

| | Noforgetti | Yogurt |
|---|---|---|
| Preis und Lizenz | Kostenlos, Open Source (GPL 3.0), kein Konto. Für Organisationen gibt es ein freiwilliges Paket mit Rechnung und Support. | Kostenlos, Open Source (MIT), kein Konto [1][2]. |
| Wer hat was gesagt | Trennt die Stimmen der Gegenseite an ihrem Klang, in jeder App und am Telefon: „Teilnehmer 1“, „Teilnehmer 2“. Ein Klick gibt ihnen Namen. Bei einem Treffen im Raum trennt es die Stimmen am Mikrofon. | Übernimmt Namen aus Zoom, Teams und Meet, wenn die App anzeigt, wer spricht. Sonst stehen alle anderen zusammen unter „Them“. Bei einem Treffen im Raum trennt es die Stimmen am Mikrofon [3][4]. |
| Gespräche erkennen | In 23 Programmen, von Teams und Zoom bis 3CX, Phone Link, WhatsApp und Signal. Nimmt ab der ersten Sekunde auf und fragt, ob die Aufnahme bleiben soll; auf Wunsch ohne Frage. | Bietet bei Zoom, Teams und Meet an aufzunehmen und beginnt nach deinem Klick. Andere Programme nimmst du von Hand auf [2][3]. |
| Wo die Notizen liegen | Jede Notiz ist eine Textdatei (Markdown) in deinem Ordner. Dazu Word, PDF und Untertitel. | In einer Bibliothek im Datenordner des Programms. Auf Wunsch legt es zu jedem Gespräch eine Markdown-Kopie in einen Ordner [2][5]. |
| Größe | Ein Programm von rund 64 MB. Das Sprachmodell kommt mit 0,7 GB dazu, das Modell für Kurzfassungen (3 GB) nur, wenn du es willst. | Installationsprogramm 434 MB [6], dazu beim Einrichten laut Hersteller etwa 5 bis 12 GB Modelle [7]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, Whisper kennt 99. Die Oberfläche gibt es auf Deutsch und Englisch. | 99 Sprachen, voreingestellt ist Englisch [3]. Die Oberfläche gibt es in 32 Sprachen [2]. |
| Geräte | {{os}}, auch mit ARM-Prozessor. | Windows x64, Mac mit Apple-Chip, Linux x64 [1]. iPhone und Apple Watch als öffentliche Beta [8]. |
| Was ins Internet geht | Ein Protokoll zeigt jede Verbindung mit Zeit und Adresse, und der Offline-Modus sperrt alle. Keine Telemetrie. | Keine Telemetrie laut Hersteller, etwa einmal am Tag die Frage nach Updates [9]. |
| Für die IT | Vorgaben für den ganzen Betrieb, stille Installation. | Stille Installation je Benutzer [10]. Vorgaben für den Betrieb haben wir nicht gefunden. |

## Wo Yogurt besser ist

- **Mac, Linux und iPhone.** Yogurt läuft auf dem Mac und unter Linux und hat eine Beta fürs iPhone [1][8]. Noforgetti läuft heute nur unter Windows.
- **Namen aus dem Gespräch.** In Zoom, Teams und Meet übernimmt Yogurt die Namen der Teilnehmer [3].
- **Diktieren.** Unter Mac und Windows tippt Yogurt dein Diktat in jede App [11]. Noforgetti diktiert nicht.
- **Teilen.** Yogurt erzeugt auf Wunsch einen verschlüsselten Link zu einem Gespräch [12]. Bei Noforgetti gibst du die Datei weiter.
- **Signiert und im Store.** Das Installationsprogramm von Yogurt ist signiert und steht im Microsoft Store [7][13].

## Wer was wählen sollte

Nimm Yogurt, wenn du einen Mac, Linux oder das iPhone benutzt, viel diktierst oder Gespräche per Link teilen willst.

Nimm Noforgetti, wenn du unter Windows arbeitest und wissen willst, wer was gesagt hat, auch am Telefon und in Programmen, die keine Namen verraten. Oder wenn deine Notizen normale Dateien sein sollen, die du auch ohne das Programm öffnen kannst.

## Wechseln von Yogurt

Schalte in Yogurt die Markdown-Kopien ein und leg die Dateien in den Ordner `Meetings` in deinem Notizordner von Noforgetti. Sie erscheinen dann in deiner Gesprächsliste und lassen sich durchsuchen. Beide Programme vertragen sich auf einem Rechner, du kannst also in Ruhe vergleichen.

Weitere Vergleiche findest du unter [Lokale KI-Notizprogramme für Windows](@local-note-takers).

## Quellen

Alle Seiten am 2026-12-22 geöffnet und gelesen.

1. Yogurt, Funktionen, Systemvoraussetzungen und Fragen. <https://yogurt.so/llms-full.txt>.
2. Yogurt, README. <https://github.com/FrigadeHQ/yogurt/blob/main/README.md>.
3. Yogurt, FAQ. <https://yogurt.so/faq>.
4. Yogurt, „calls are never numbered“. <https://github.com/FrigadeHQ/yogurt/pull/323>.
5. Yogurt, Security. <https://yogurt.so/security>.
6. Yogurt, Release 0.3.124. <https://github.com/FrigadeHQ/yogurt/releases/tag/v0.3.124>.
7. Yogurt im Microsoft Store. <https://apps.microsoft.com/detail/XPFMT61QN6ZWRF>.
8. Yogurt für iPhone. <https://yogurt.so/iphone>.
9. Yogurt, Privacy. <https://yogurt.so/privacy>.
10. Yogurt, Einstellungen des Installationsprogramms. <https://github.com/FrigadeHQ/yogurt/blob/main/app/electron-builder.yml>.
11. Yogurt, Dictation. <https://yogurt.so/dictation>.
12. Yogurt, Sharing. <https://yogurt.so/sharing>.
13. Yogurt für Windows. <https://yogurt.so/windows>.
