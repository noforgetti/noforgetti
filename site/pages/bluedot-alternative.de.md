---
id: bluedot-alternative
slug: bluedot-alternative
title: Bluedot-Alternative: ohne Bot, ohne Konto, ohne Cloud
description: Wie Bluedot ohne Bot, aber ohne Konto und ohne Upload: Noforgetti transkribiert auf deinem Rechner. Der Vergleich mit Bluedot, mit Quellen.
kind: solution
updated: 2026-12-29
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. Bluedot nimmt ebenfalls ohne Bot auf, über eine Chrome-Erweiterung oder eine Desktop-App, auf Wunsch auch mit Bot. Aufnahmen, Transkripte und Notizen liegen dann in der Cloud von Bluedot, standardmäßig bei AWS in Frankfurt. Dafür hat Bluedot Apps fürs Handy, Videoaufnahmen und Anbindungen an CRM-Systeme.

## Noforgetti und Bluedot im Vergleich

Jede Angabe zu Bluedot stammt von den eigenen Seiten von Bluedot. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-28). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von Bluedot. Die Preise sind Listenpreise in US-Dollar pro Person und Monat; die Seite zeigt je nach Abrechnungszeitraum zwei Preise.

| | Noforgetti | Bluedot |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | In der Cloud von Bluedot bei AWS in Frankfurt, auf Wunsch in den USA [2][3]. Welche Anbieter Transkription und KI übernehmen, nennt Bluedot nicht; sie behalten die Daten laut Bluedot nicht [2][3]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Standardmäßig keiner. Die Chrome-Erweiterung nimmt den Ton des Tabs und das Mikrofon auf, die Desktop-App erkennt Gespräche und fragt, ob sie aufnehmen soll [4][5]. Wer will, kann auch einen Bot einladen, aus dem Kalender oder per Link [10]. |
| Konto | Keins. | Nötig [4][5]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Google Meet, Zoom, Teams, Webex, Slack-Huddles, Telefonate und Gespräche vor Ort. Chrome-Erweiterung, Desktop-App für Mac und Windows, Apps für iOS, Android und Apple Watch [1]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Free mit 5 Gesprächen insgesamt. Basic ab 14 $ (nur Ton, höchstens eine Stunde pro Aufnahme), Pro ab 20 $, Business ab 32 $; bezahlt wird nur für Personen, die aufnehmen [6]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Bluedot schreibt, es nutze Kundeninhalte nicht zum Training von KI-Modellen und verbiete das auch seinen Dienstleistern [2][7]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | Über 100 Sprachen, darunter Deutsch [1][8]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | Transkript als PDF oder TXT [9]. Dazu Anbindungen an Notion, Slack, Google Drive, Salesforce, HubSpot und weitere [1]. |

## Wo Bluedot besser ist

- **Handy und Uhr.** Bluedot nimmt mit Apps für iOS, Android und Apple Watch auch Gespräche vor Ort auf [1]. Noforgetti läuft nur auf dem Computer.
- **Video.** Ab Pro nimmt Bluedot auch das Bild auf [6]. Noforgetti nimmt nur Ton auf.
- **Anbindungen.** CRM- und Recruiting-Systeme wie Salesforce, HubSpot und Greenhouse im Tarif Business [1]. Noforgetti hat keine fertigen Anbindungen.
- **Teams.** Teilen und Kommentare; SSO, SCIM und Admin-Einstellungen im Tarif Business [6]. Bluedot gibt SOC 2 Type II an [3].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm Bluedot, wenn du auch unterwegs mit dem Handy aufnehmen willst, Videoaufnahmen brauchst oder Notizen direkt im CRM landen sollen.

## Wechseln von Bluedot

Lade deine Transkripte bei Bluedot als TXT herunter [9] und leg sie in deinen Noforgetti-Ordner. Aufnahmen, die du noch hast, ziehst du ins Fenster, dann transkribiert Noforgetti sie neu, siehe [Audiodatei transkribieren](@transcribe-audio-files). Wer kündigt, verliert laut Bluedot den Zugang zu den Aufnahmen; innerhalb eines Monats lässt sich das Abo wiederherstellen, danach werden sie gelöscht [6]. Die Sicherheitsseite nennt für die Daten drei Monate [3]. Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. Bluedot, Home. <https://www.bluedothq.com/>. Geprüft am 2026-12-28.
2. Bluedot, Privacy Policy. <https://www.bluedothq.com/privacy>. Geprüft am 2026-12-28.
3. Bluedot, Security. <https://www.bluedothq.com/security>. Geprüft am 2026-12-28.
4. Bluedot, Chrome extension. <https://www.bluedothq.com/chrome-extension>. Geprüft am 2026-12-28.
5. Bluedot Help, Desktop app FAQ. <https://help.bluedothq.com/en/articles/12818713-bluedot-desktop-app-faq>. Geprüft am 2026-12-28.
6. Bluedot, Pricing. <https://www.bluedothq.com/pricing>. Geprüft am 2026-12-28.
7. Bluedot, Terms. <https://www.bluedothq.com/terms>. Geprüft am 2026-12-28.
8. Bluedot, Meeting transcription. <https://www.bluedothq.com/tools/meeting-transcription>. Geprüft am 2026-12-28.
9. Bluedot Help, How to export a transcript as PDF or TXT. <https://help.bluedothq.com/en/articles/12497819-how-to-export-a-transcript-as-pdf-or-txt>. Geprüft am 2026-12-28.
10. Bluedot Help, How to record meetings with a bot. <https://help.bluedothq.com/en/articles/11407172-how-to-record-meetings-with-a-bot>. Geprüft am 2026-12-28.
