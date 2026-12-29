---
id: tldv-alternative
slug: tldv-alternative
title: tl;dv-Alternative: Gesprächsnotizen ohne Bot und ohne Cloud
description: Noforgetti transkribiert auf deinem Rechner, ohne Bot, Konto und Upload. Der Vergleich mit tl;dv, jede Angabe mit Quelle und Datum.
kind: solution
updated: 2026-12-29
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. Kein Bot tritt dem Gespräch bei, kein Ton wird hochgeladen, und du brauchst kein Konto. tl;dv speichert Aufnahmen in seiner Cloud, überwiegend im Europäischen Wirtschaftsraum, und arbeitet mit einem Bot oder einer Desktop-App, die nur den Ton aufnimmt. Dafür hat tl;dv Videoaufnahmen, Clips, eine App fürs Handy und Tausende Anbindungen.

## Noforgetti und tl;dv im Vergleich

Jede Angabe zu tl;dv stammt von den eigenen Seiten von tl;dv. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-28). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von tl;dv. Die Preise sind die Listenpreise von tl;dv in Euro pro Person und Monat.

| | Noforgetti | tl;dv |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | In der Cloud von tl;dv, laut Sicherheitsseite in Deutschland [3]; die Datenschutzerklärung nennt überwiegend den EWR, bei Google Cloud, Wasabi und Hetzner [2]. Für KI-Funktionen gehen Teile des Transkripts an Sprachmodelle von Anthropic über Google Cloud, standardmäßig in der EU, je nach Einstellung im Konto in den USA [2]. Als Dienstleister für die Transkription nennt tl;dv AssemblyAI und ElevenLabs [2]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Der Bot tritt Terminen in Zoom, Google Meet und Teams bei und nimmt auf, sobald der Host ihn hereinlässt [5]. Die Desktop-App für Windows und Mac nimmt ohne Bot auf, nur den Ton [4][6]. |
| Konto | Keins. | Nötig, auch für die Desktop-App [6]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Bot für Zoom, Google Meet und Teams, die Desktop-App auch für Slack, Discord und andere Apps mit Gesprächston [5][6]. Apps für iOS und Android, nur Ton, bis drei Stunden [10]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Free mit unbegrenzten Aufnahmen, die 3 Monate aufbewahrt werden, und 10 Gesprächen mit KI-Notizen. Pro 29 € oder 18 € bei jährlicher Zahlung, Business 39 € oder 29 €, Enterprise auf Anfrage [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | tl;dv schreibt, es nutze Inhalte seiner Kunden, auch Aufnahmen und Transkripte, nicht zum Training von KI-Modellen [2][3]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | Über 100 Sprachen laut Preisseite, die Hilfe listet 42 Einträge, darunter Deutsch [1][7]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | Das Transkript lässt sich in bezahlten Tarifen als Text kopieren oder über Anbindungen, API und MCP weitergeben; eine Datei zum Herunterladen gibt es nicht [8]. Aufnahmen als MP4 ab Pro [9][11]. |

## Wo tl;dv besser ist

- **Video und Clips.** tl;dv nimmt mit dem Bot Video auf und macht daraus Clips zum Teilen [1][5]. Noforgetti nimmt nur Ton auf.
- **Ein Bot, der für dich beitritt.** Der Bot betritt Termine aus deinem Kalender [5]. Noforgetti nimmt nur auf dem Rechner auf, auf dem es läuft.
- **Anbindungen.** Über 5.000 Anbindungen über Zapier, dazu CRM, API, Webhooks und ein MCP-Server [1]. Noforgetti hat einen MCP-Server für KI-Assistenten auf deinem Rechner, aber keine fertigen Anbindungen an CRM oder Projektwerkzeuge.
- **Teams.** Gemeinsame Bibliotheken, Ordner, Berichte über mehrere Meetings und Coaching für den Vertrieb [1]. Noforgetti hat keine Teamfunktionen.
- **Handy.** tl;dv hat Apps für iOS und Android für Gespräche vor Ort [10].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm tl;dv, wenn du Videoaufnahmen und Clips brauchst, wenn ein Bot deine Termine ohne dich aufnehmen soll oder wenn ein Vertriebsteam gemeinsam mit Aufnahmen arbeitet.

## Wechseln von tl;dv

Lade bei tl;dv deine Aufnahmen als MP4 herunter, das geht ab Pro [9]. Zieh die Dateien ins Noforgetti-Fenster: Noforgetti nimmt den Ton daraus und schreibt eine Notiz mit Transkript. Mehr dazu unter [Audiodatei transkribieren](@transcribe-audio-files). Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. tl;dv, Pricing. <https://tldv.io/app/pricing/>. Geprüft am 2026-12-28.
2. tl;dv, Privacy Policy. <https://tldv.io/privacy/>. Geprüft am 2026-12-28.
3. tl;dv, Security commitment. <https://tldv.io/features/security-commitment/>. Geprüft am 2026-12-28.
4. tl;dv Help, Recording without a bot. <https://support.tldv.io/en/articles/14433337-recording-without-a-bot>. Geprüft am 2026-12-28.
5. tl;dv, Meeting recorder app and software. <https://tldv.io/meeting-recorder-app-and-software/>. Geprüft am 2026-12-28.
6. tl;dv, Desktop app. <https://tldv.io/desktop-app/>. Geprüft am 2026-12-28.
7. tl;dv Help, How to change transcript language. <https://support.tldv.io/en/articles/6231678-how-to-change-transcript-language>. Geprüft am 2026-12-28.
8. tl;dv Help, Copy or download a transcript. <https://support.tldv.io/en/articles/6122489-copy-or-download-a-transcript>. Geprüft am 2026-12-28.
9. tl;dv Help, How to download your recording. <https://support.tldv.io/en/articles/5946213-how-to-download-your-recording>. Geprüft am 2026-12-28.
10. tl;dv Help, Mobile app. <https://support.tldv.io/en/articles/8490450-mobile-app>. Geprüft am 2026-12-28.
11. tl;dv, Google Meet recording download. <https://tldv.io/google-meet-recording-download/>. Geprüft am 2026-12-28.
