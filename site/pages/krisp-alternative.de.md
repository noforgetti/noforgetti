---
id: krisp-alternative
slug: krisp-alternative
title: "Krisp-Alternative: Notizen auf dem eigenen Rechner"
description: Noforgetti transkribiert auf deinem Rechner, auch Deutsch, ohne Konto. Der Vergleich mit Krisp, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-29
---

Krisp ist vor allem für seine Rauschunterdrückung bekannt und hat einen KI-Notetaker dazubekommen, der ohne Bot aufnimmt. Englisch transkribiert Krisp auf dem Gerät, andere Sprachen auf seinen Servern, und Notizen und Aufnahmen liegen in seiner Cloud in den USA. Noforgetti transkribiert auf deinem Rechner, auch Deutsch, und legt die Notizen als Dateien in deinen Ordner, ohne Konto. Dafür filtert Krisp Lärm und Echo und hat Apps fürs Handy und Anbindungen.

## Noforgetti und Krisp im Vergleich

Jede Angabe zu Krisp stammt von den eigenen Seiten von Krisp. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-28). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von Krisp. Die Preise sind Listenpreise in US-Dollar pro Person und Monat, so wie sie auf der Preisseite von Krisp stehen.

| | Noforgetti | Krisp |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | Englisch wird auf dem Gerät transkribiert, andere Sprachen auf Servern. Nimmst du nicht auf (nur Transkription), löscht Krisp diesen Ton, sobald das Transkript fertig ist [2][3]. Notizen, Transkripte und Aufnahmen liegen in der Cloud von Krisp, bei AWS in Nord-Virginia, USA [4][5]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Nicht nötig, Krisp nimmt den Ton auf dem Gerät auf. Für manche Plattformen gibt es einen Bot als Option, der als Teilnehmer erscheint [2]. |
| Konto | Keins. | Nötig, mit Tarif Core oder Advanced für den Notetaker [5]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Zoom, Teams, Google Meet, Slack Huddles, andere Gesprächs-Apps und Gespräche vor Ort. Windows, macOS, iOS, Android und eine Browser-Erweiterung [2][6]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Core 16 $ oder 8 $ bei jährlicher Zahlung, Advanced 30 $ oder 15 $, Enterprise auf Anfrage. Sieben Tage kostenlos testen [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Laut Krisp werden persönliche Daten nicht zum Training seiner KI-Modelle genutzt, und auch die KI-Anbieter trainieren nicht damit [4][8]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | 16 Sprachen laut Hilfe, darunter Deutsch [5]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | Transkripte als TXT-Datei, Aufnahmen als MP3 [7]. Anbindungen an Salesforce, HubSpot, Pipedrive, Asana, Jira, Slack und Zapier [2][6]. |

## Wo Krisp besser ist

- **Rauschunterdrückung.** Krisp entfernt Lärm und Echo aus deinem Mikrofon und dem der anderen [1][2]. Noforgetti nimmt auf, was ankommt.
- **Handy und Browser.** Apps für iOS und Android und eine Browser-Erweiterung [2][6].
- **Anbindungen.** CRM- und Aufgabenwerkzeuge [2][6]. Noforgetti hat keine fertigen Anbindungen.
- **Teams.** SSO und SCIM ab Advanced [1], SOC 2 Type II laut Trust Center [4].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm Krisp, wenn dir saubere Tonqualität in jedem Gespräch am wichtigsten ist und du Notizen in der Cloud mit deinem CRM verbinden willst.

## Wechseln von Krisp

Lade deine Transkripte bei Krisp als TXT-Datei herunter [7] und leg sie in deinen Noforgetti-Ordner. Aufnahmen, die du noch hast, zieh ins Fenster, dann transkribiert Noforgetti sie neu, siehe [Audiodatei transkribieren](@transcribe-audio-files). Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. Krisp, Pricing. <https://krisp.ai/pricing/>. Geprüft am 2026-12-28.
2. Krisp, AI Meeting Assistant. <https://krisp.ai/ai-meeting-assistant/>. Geprüft am 2026-12-28.
3. Krisp, Privacy Policy. <https://krisp.ai/privacy-policy/>. Geprüft am 2026-12-28.
4. Krisp, Trust Center. <https://trust.krisp.ai/>. Geprüft am 2026-12-28.
5. Krisp Help, Record your meetings with Krisp AI Note Taker. <https://help.krisp.ai/hc/en-us/articles/30146816045980-Record-your-meetings-with-Krisp-AI-Note-Taker>. Geprüft am 2026-12-28.
6. Krisp, AI meeting transcription. <https://krisp.ai/meeting-transcription/>. Geprüft am 2026-12-28.
7. Krisp Help, Access your meetings. <https://help.krisp.ai/hc/en-us/articles/30553368057884-Access-your-meetings>. Geprüft am 2026-12-28.
8. Krisp, Security. <https://krisp.ai/security-for-ai-meeting-assistant/>. Geprüft am 2026-12-29.
