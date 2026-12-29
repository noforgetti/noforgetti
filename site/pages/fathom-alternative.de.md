---
id: fathom-alternative
slug: fathom-alternative
title: Fathom-Alternative: lokal, ohne Bot und ohne Konto
description: Noforgetti transkribiert auf deinem Rechner, ohne Bot, Konto und Upload. Der Vergleich mit Fathom, jede Angabe mit Quelle und Datum.
kind: solution
updated: 2026-12-29
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. Kein Bot tritt dem Gespräch bei, kein Ton wird hochgeladen, und du brauchst kein Konto. Fathom speichert alle Daten in den USA und arbeitet mit einem Bot oder einer Desktop-App ohne Bot. Dafür hat Fathom Video, Clips, Anbindungen ans CRM und Funktionen für Vertriebsteams.

## Noforgetti und Fathom im Vergleich

Jede Angabe zu Fathom stammt von den eigenen Seiten von Fathom. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-28). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von Fathom. Die Preise sind Listenpreise in US-Dollar pro Person und Monat.

| | Noforgetti | Fathom |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | Fathom schreibt: Alle Daten werden in den USA gespeichert. Für Nutzer in der EU bietet Fathom einen Vertrag zur Auftragsverarbeitung an [3]. Als Dienstleister für KI nennt Fathom Anthropic, OpenAI und Google [3]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Der Notetaker tritt Zoom, Google Meet und Teams bei, aber nur, wenn du selbst im Gespräch bist [12]. Ohne Bot nimmt die Desktop-App auf, auch bei Slack Huddles [14]. Laut Hilfe braucht das macOS 14.2 oder Windows 11 und wird schrittweise freigeschaltet [5]; die Preisseite nennt es Beta [1]. |
| Konto | Keins. | Nötig, die Anmeldung läuft über Single Sign-on mit dem Kalender [2]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Zoom, Google Meet, Teams und Slack Huddles [12]. Mac und Windows, dazu eine iOS-App für Gespräche vor Ort. Keine Telefonate, kein Linux, keine hochgeladenen Aufnahmen [4][13]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Free mit unbegrenzten Aufnahmen. Premium 20 $ oder 16 $ bei jährlicher Zahlung, Team 19 $ oder 15 $, Business 34 $ oder 25 $, Enterprise 35 $ nur jährlich. Team und Business ab zwei Personen [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Fathom trainiert eigene KI-Modelle mit anonymisierten Daten aus Meeting-Inhalten. Das lässt sich in den Kontoeinstellungen abschalten. Drittanbietern wie OpenAI oder Anthropic erlaubt Fathom kein Training damit [2][3]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | 38 Sprachen laut Hilfe, sieben laut Funktionsseite, Deutsch bei beiden [6][7]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | In der App lässt sich das Transkript kopieren, über die Schnittstelle (API) in allen Tarifen auch abrufen. Video als MP4 [8][9][15]. |

## Wo Fathom besser ist

- **Video und Clips.** Fathom nimmt Video mit Bildschirm auf und macht Clips und Playlists zum Teilen [11]. Noforgetti nimmt nur Ton auf.
- **CRM.** Fathom schreibt Ergebnisse in Felder von HubSpot und Salesforce und verbindet Slack, Asana, Notion und Zapier [1]. Noforgetti hat keine fertigen Anbindungen.
- **Vertriebsteams.** Gemeinsamer Arbeitsbereich, Deal View, Scorecards und Coaching [1]. Noforgetti hat keine Teamfunktionen.
- **iPhone.** Eine iOS-App nimmt Gespräche vor Ort auf [12]. Noforgetti nimmt auf dem Handy nicht auf.
- **Zertifizierungen.** Fathom gibt HIPAA, SOC 2 Type II und DSGVO-Konformität an [3][10].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm Fathom, wenn du Video und Clips deiner Kundengespräche brauchst, wenn dein Vertrieb mit HubSpot oder Salesforce arbeitet oder wenn ein Team gemeinsam auswerten soll.

## Wechseln von Fathom

Bei Fathom kopierst du das Transkript aus der App oder rufst es über die API ab, Video gibt es als MP4 [8][9][15]. Zieh die MP4-Dateien ins Noforgetti-Fenster, und es schreibt aus dem Ton eine Notiz mit Transkript. Mehr dazu unter [Audiodatei transkribieren](@transcribe-audio-files). Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. Fathom, Pricing. <https://www.fathom.ai/pricing>. Geprüft am 2026-12-28.
2. Fathom, Privacy Policy. <https://www.fathom.ai/privacy>. Geprüft am 2026-12-28.
3. Fathom Help, data storage and GDPR. <https://help.fathom.video/en/articles/296512>. Geprüft am 2026-12-28.
4. Fathom Help, supported devices. <https://help.fathom.video/en/articles/296576>. Geprüft am 2026-12-28.
5. Fathom Help, desktop app (edited 2026-12-15). <https://help.fathom.video/en/articles/11577345>. Geprüft am 2026-12-28.
6. Fathom Help, supported languages. <https://help.fathom.video/en/articles/296192>. Geprüft am 2026-12-28.
7. Fathom, Language support. <https://www.fathom.ai/features/language-support>. Geprüft am 2026-12-28.
8. Fathom Help, transcript copy. <https://help.fathom.video/en/articles/296000>. Geprüft am 2026-12-28.
9. Fathom Help, download video. <https://help.fathom.video/en/articles/7974977>. Geprüft am 2026-12-28.
10. Fathom Help, security and compliance. <https://help.fathom.video/en/articles/5291265>. Geprüft am 2026-12-28.
11. Fathom, Bot-free capture. <https://www.fathom.ai/features/bot-free-capture>. Geprüft am 2026-12-28.
12. Fathom, Flexible capture. <https://www.fathom.ai/features/flexible-capture>. Geprüft am 2026-12-28.
13. Fathom Help, uploaded calls. <https://help.fathom.video/en/articles/6049729>. Geprüft am 2026-12-28.
14. Fathom Help, Slack Huddles. <https://help.fathom.video/en/articles/11870465>. Geprüft am 2026-12-28.
15. Fathom API, FAQ. <https://developers.fathom.ai/faq>. Geprüft am 2026-12-29.
