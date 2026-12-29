---
id: local-note-takers
slug: lokale-notetaker-windows
title: Lokale KI-Notetaker unter Windows im Vergleich
description: Meetily, Yogurt, anarlog, Hex, OpenWhispr, meetergo Log, Quill, Talat und Noforgetti: was sie lokal können, was sie kosten und wann welches passt.
kind: solution
updated: 2026-12-29
---

Gesprächsnotizen ohne Cloud gibt es inzwischen von mehreren Seiten: als Open-Source-Projekte auf GitHub, als Programme kleiner Firmen und als Teil größerer Werkzeuge. Alle hier nehmen ohne Bot auf und können auf dem eigenen Rechner transkribieren; bei anarlog hängt das unter Windows von der Einrichtung ab. Sie unterscheiden sich darin, ob sie Anrufe selbst erkennen, wie sie Sprecher trennen, wo die Notizen landen und was sie kosten. Diese Seite vergleicht sie nach den Angaben der Projekte selbst, Stand 2026-12-28. Noforgetti ist unser eigenes Programm; wir sagen deshalb auch, wann ein anderes besser passt.

## Die Werkzeuge im Überblick

| Werkzeug | Lizenz und Preis | Windows | Erkennt Anrufe | Sprecher | Notizen | Konto |
|---|---|---|---|---|---|---|
| Noforgetti | GPL-3.0, kostenlos für alle; Support-Paket für Firmen ab 490 €/Jahr | x64 und ARM64 | In 24 Apps, startet von selbst | Zwei Spuren, Gegenseite getrennt, Stimmen auf Wunsch wiedererkannt | Textdateien in deinem Ordner, Word, PDF, SRT | Keins |
| Meetily | MIT, Pro 10 $/Person/Monat bei Jahreszahlung [1] | x64 [1] | Nur in Pro [1] | Sprechererkennung wird als Pro-Funktion beworben [1] | Lokal; Zusammenfassung als Markdown kopieren, mit Pro Export als Markdown, PDF, Word [1] | Nicht genannt |
| [Yogurt](@yogurt-alternative) | MIT, kostenlos [2] | x64 [2] | Bietet die Aufnahme an: laut Hersteller in Zoom, Teams und Meet, im Quellcode auch Webex, Slack, Discord, WhatsApp [2] | Namen aus Zoom, Teams und Meet, sonst „Them“; vor Ort nach Stimmen [2] | Eigene Bibliothek, auf Wunsch Markdown-Kopien in einem Ordner [2] | Keins [2] |
| anarlog (früher Hyprnote) | MIT mit kommerziellen Teilen, Pro 14 $ im Monat [3] | x64, Beta [3] | Am Mikrofon; automatisches Stoppen laut Doku nicht unter Windows [3] | Von Hand zuordnen; bessere Erkennung in Pro [3] | Lokale Datenbank, Export als Markdown [3] | Für die Synchronisation [3] |
| Hex | MIT, kostenlos [4] | x64 und ARM64 [4] | Erkennt Gespräche in vielen Apps und bietet die Aufnahme an; standardmäßig aus [4] | Zwei Spuren, Namen aus der Anruf-App (Mac, Windows; für manche Apps als Versuch), Stimmentrennung als Versuchsfunktion [4] | Markdown in einem Ordner deiner Wahl [4] | Keins [4] |
| OpenWhispr | MIT, lokal kostenlos, dazu Cloud-Tarife [5] | x64 [5] | Zoom, Teams, FaceTime; Meet im Browser über Mikrofon oder Kalender [5] | Stimmen auf dem Gerät getrennt und wiedererkannt [5] | Markdown, auf Wunsch laufend in einen Ordner [5] | Für die lokale Nutzung keins [5] |
| meetergo Log | Kostenlos, Teil von meetergo [6] | Ja, Architektur nicht genannt [6] | Start per Klick, von selbst ab Tarif Light [6] | Zwei Spuren, Stimmentrennung ab Tarif Light [6] | Export, Formate nicht genannt [6] | Für die Desktop-App keins [6] |
| Quill | Kostenlos lokal, „Unlimited“ 16,99 $ im Monat bei Jahreszahlung (19,99 $ monatlich) [7] | x64 und ARM64 [7] | Zoom, Teams, Slack; Meet im Browser [7] | Erkennt Sprecher [7] | Lokal, auf Wunsch als Markdown [7] | Anmeldung beim ersten Start [7] |
| Talat | 10 Stunden kostenlos, dann 9 $ im Monat, 89 $ im Jahr oder 189 $ einmalig [8] | Windows 10 und 11 [8] | In jeder App und im Browser, auf Wunsch mit Nachfrage [8] | Erkennt Sprecher und merkt sich Stimmen [8] | Lokale Datenbank, Export nach Obsidian [8] | Keins [8] |

„Nicht genannt“ heißt: Die Seiten, die wir gelesen haben, sagen dazu nichts. Es heißt nicht, dass das Werkzeug es nicht kann.

## Wann welches passt

- **Du brauchst Linux oder eine App fürs iPhone:** Meetily und Yogurt laufen unter Linux und haben etwas fürs iPhone, Meetily eine App, Yogurt eine Beta. Unter Linux laufen auch anarlog (Beta), Hex, OpenWhispr und meetergo Log (Beta). Fürs iPhone haben auch OpenWhispr, Talat und Quill eine App.
- **Du arbeitest auf dem Mac und tippst gern selbst mit:** anarlog. Unter Windows ist es noch Beta.
- **Du willst Diktieren und Gesprächsnotizen in einer App:** Yogurt, Hex oder OpenWhispr. Hex hat wie Noforgetti eine ARM64-Version.
- **Du kaufst lieber einmal:** Talat.
- **Ihr nutzt meetergo ohnehin für Termine:** meetergo Log.
- **Du willst, dass Gespräche in vielen Apps von selbst erkannt werden, von Teams und Zoom bis WhatsApp und Signal, dazu ARM64, Regeln für die IT, eine stille Installation, eine deutsche Oberfläche und Datenschutz-Unterlagen:** Noforgetti. Es ist Open Source und kostenlos, auch im Job, ohne Pro-Stufe für einzelne Funktionen.

## Was Noforgetti nicht hat

Noforgetti läuft unter Windows und auf Macs mit Apple-Chip. Es gibt keine Linux-Version und keine App fürs Handy. Wer genau das braucht, ist bei einem der Projekte oben besser aufgehoben.

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. Meetily, Website und README auf GitHub. <https://meetily.ai>, <https://github.com/Zackriya-Solutions/meetily>.
2. Yogurt, Website, FAQ und README auf GitHub, am 2026-12-22 erneut gelesen. <https://yogurt.so>, <https://yogurt.so/faq>, <https://github.com/FrigadeHQ/yogurt>, <https://github.com/FrigadeHQ/yogurt/blob/v0.3.124/app/src/main/detect.ts>.
3. anarlog, Preise, Download und Dokumentation. <https://anarlog.so/pricing>, <https://anarlog.so/download>, <https://docs.anarlog.so/desktop-installation>, <https://docs.anarlog.so/automatic-capture>.
4. Hex, README und Versionen auf GitHub. <https://github.com/anomalyco/hex>, <https://anoma.ly/hex/changelog>.
5. OpenWhispr, README auf GitHub und Website. <https://github.com/OpenWhispr/openwhispr>, <https://openwhispr.com>, <https://docs.openwhispr.com/help/notes/export-your-notes>.
6. meetergo, meetergo Log. <https://meetergo.com/en/apps/ai-notes>.
7. Quill Meetings, Startseite, FAQ und Download. <https://quillmeetings.com>, <https://quillmeetings.com/download>, <https://www.quillmeetings.com/pricing>.
8. Talat, Startseite, Download und FAQ. <https://talat.app>, <https://talat.app/download>, <https://talat.app/faq>.
