---
id: local-note-takers
slug: lokale-notetaker-windows
title: Lokale KI-Notetaker unter Windows im Vergleich
description: Meetily, Yogurt, anarlog, Hex, OpenWhispr, meetergo Log, Quill, Talat und Noforgetti: was sie lokal können, was sie kosten und wann welches passt.
kind: solution
updated: 2026-12-25
---

Gesprächsnotizen ohne Cloud gibt es inzwischen von mehreren Seiten: als Open-Source-Projekte auf GitHub, als Programme kleiner Firmen und als Teil größerer Werkzeuge. Alle hier nehmen ohne Bot auf und transkribieren auf dem eigenen Rechner. Sie unterscheiden sich darin, ob sie Anrufe selbst erkennen, wie sie Sprecher trennen, wo die Notizen landen und was sie kosten. Diese Seite vergleicht sie nach den Angaben der Projekte selbst, Stand 2026-12-19. Noforgetti ist unser eigenes Programm; wir sagen deshalb auch, wann ein anderes besser passt.

## Die Werkzeuge im Überblick

| Werkzeug | Lizenz und Preis | Windows | Erkennt Anrufe | Sprecher | Notizen | Konto |
|---|---|---|---|---|---|---|
| Noforgetti | GPL-3.0, kostenlos für alle; Support-Paket für Firmen ab 490 €/Jahr | x64 und ARM64 | In 23 Apps, startet von selbst | Zwei Spuren, Gegenseite getrennt, Stimmen auf Wunsch wiedererkannt | Textdateien in deinem Ordner, Word, PDF, SRT | Keins |
| Meetily | MIT, Pro 10 $/Person/Monat [1] | x64 [1] | Nur in Pro [1] | Sprechererkennung wird als Pro-Funktion beworben [1] | Lokal gespeichert, Format nicht genannt [1] | Nicht genannt |
| [Yogurt](@yogurt-alternative) | MIT, kostenlos [2] | x64 [2] | Bietet die Aufnahme an: laut Hersteller in Zoom, Teams und Meet, im Quellcode auch Webex, Slack, Discord, WhatsApp [2] | Namen aus Zoom, Teams und Meet, sonst „Them“ [2] | Eigene Bibliothek, auf Wunsch Markdown-Kopien in einem Ordner [2] | Keins [2] |
| anarlog (früher Hyprnote) | MIT mit kommerziellen Teilen, Pro 14 $ im Monat [3] | x64, Beta [3] | Unter Windows nicht beschrieben [3] | Nicht genannt | Lokale Datenbank, Export als Markdown [3] | Für die Synchronisation [3] |
| Hex | MIT, kostenlos [4] | x64 und ARM64 [4] | Nicht beschrieben; die Besprechungsfunktion ist standardmäßig aus [4] | Zwei Spuren, „Du“ und „Die anderen“ [4] | Markdown in einem Ordner deiner Wahl [4] | Keins [4] |
| OpenWhispr | MIT, lokal kostenlos, dazu Cloud-Tarife [5] | x64 [5] | Zoom, Teams, FaceTime [5] | Nicht genannt | Nicht genannt | Für die lokale Nutzung keins [5] |
| meetergo Log | Kostenlos, Teil von meetergo [6] | Ja, Architektur nicht genannt [6] | Nicht genannt | Nicht genannt | Markdown, PDF, JSON [6] | Für die Desktop-App keins [6] |
| Quill | Kostenlos lokal, Pro 16,99 $ im Monat [7] | x64 und ARM64 [7] | Zoom, Teams, Slack; Meet im Browser [7] | Nicht genannt | Lokal, auf Wunsch als Markdown [7] | Anmeldung beim ersten Start [7] |
| Talat | 10 Stunden kostenlos, dann 9 $ im Monat, 89 $ im Jahr oder 189 $ einmalig [8] | Windows 10 und 11 [8] | Zoom, Teams, Meet [8] | Nicht genannt | Lokale Datenbank [8] | Keins [8] |

„Nicht genannt“ heißt: Die Seiten, die wir gelesen haben, sagen dazu nichts. Es heißt nicht, dass das Werkzeug es nicht kann.

## Wann welches passt

- **Du brauchst Linux oder eine App fürs iPhone:** Meetily oder Yogurt. Beide laufen unter Linux, Yogurt hat eine Beta fürs iPhone.
- **Du arbeitest auf dem Mac und tippst gern selbst mit:** anarlog. Unter Windows ist es noch Beta.
- **Du willst Diktieren und Gesprächsnotizen in einer App:** Yogurt, Hex oder OpenWhispr. Hex hat wie Noforgetti eine ARM64-Version.
- **Du kaufst lieber einmal:** Talat.
- **Ihr nutzt meetergo ohnehin für Termine:** meetergo Log.
- **Du willst, dass Gespräche in vielen Apps von selbst erkannt werden, von Teams und Zoom bis WhatsApp und Signal, dazu ARM64, Regeln für die IT, eine stille Installation, eine deutsche Oberfläche und Datenschutz-Unterlagen:** Noforgetti. Es ist Open Source und kostenlos, auch im Job, ohne Pro-Stufe für einzelne Funktionen.

## Was Noforgetti nicht hat

Noforgetti läuft heute nur unter Windows, die Mac-Version folgt. Es gibt keine Linux-Version und keine App fürs Handy. Wer genau das braucht, ist bei einem der Projekte oben besser aufgehoben.

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. Meetily, Website und README auf GitHub. <https://meetily.ai>, <https://github.com/Zackriya-Solutions/meetily>.
2. Yogurt, Website, FAQ und README auf GitHub, am 2026-12-22 erneut gelesen. <https://yogurt.so>, <https://yogurt.so/faq>, <https://github.com/FrigadeHQ/yogurt>, <https://github.com/FrigadeHQ/yogurt/blob/v0.3.124/app/src/main/detect.ts>.
3. anarlog, Preise, Download und Dokumentation. <https://anarlog.so/pricing>, <https://anarlog.so/download>, <https://docs.anarlog.so/desktop-installation>.
4. Hex, README und Versionen auf GitHub. <https://github.com/anomalyco/hex>.
5. OpenWhispr, README auf GitHub und Website. <https://github.com/OpenWhispr/openwhispr>, <https://openwhispr.com>.
6. meetergo, meetergo Log. <https://www.meetergo.com/en/features/meetergo-log>.
7. Quill Meetings, Startseite, FAQ und Download. <https://quillmeetings.com>, <https://quillmeetings.com/download>.
8. Talat, Startseite, Download und FAQ. <https://talat.app>, <https://talat.app/download>, <https://talat.app/faq>.
