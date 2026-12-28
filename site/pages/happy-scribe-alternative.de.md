---
id: happy-scribe-alternative
slug: happy-scribe-alternative
title: Happy-Scribe-Alternative: transkribieren, ohne hochzuladen
description: Happy Scribe transkribiert in der Cloud, Noforgetti auf deinem Rechner, ohne Konto und Bot. Der Vergleich mit Happy Scribe, mit Quellen.
kind: solution
updated: 2026-12-28
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. Happy Scribe ist ein Transkriptionsdienst im Browser mit Speicherung in der EU, einem Notetaker, der als Bot an Besprechungen teilnimmt, und auf Wunsch Transkripten von Menschen. Dafür werden Ton und Text hochgeladen und von verschiedenen Anbietern für Spracherkennung verarbeitet.

## Noforgetti und Happy Scribe im Vergleich

Jede Angabe zu Happy Scribe stammt von den eigenen Seiten von Happy Scribe. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben. Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von Happy Scribe. Die Preise sind Listenpreise in Euro pro Monat.

| | Noforgetti | Happy Scribe |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | In der EU, etwa bei AWS in Irland und Hetzner in Deutschland. Manche KI-Funktionen laufen über Anbieter außerhalb der EU; reine EU-Verarbeitung gibt es nur bei Enterprise [2][4]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Der Notetaker tritt Zoom, Google Meet und Teams als Teilnehmer bei und schreibt einen Hinweis in den Chat. Ohne Bot nimmst du laut Happy Scribe auf dem Mac oder Handy auf [2]. |
| Konto | Keins. | Nötig; Free ohne Kreditkarte [1]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Im Browser, Apps für iOS und Android. Eine Desktop-App für Mac und Windows ist als „bald“ angekündigt [1]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Free mit unbegrenzt vielen Aufnahmen per Notetaker, App oder Browser (je bis 45 Minuten, 30 Tage gespeichert) und einmalig 10 Minuten für hochgeladene Dateien. Basic 17 € oder 8,50 € bei jährlicher Zahlung, Pro 29 € oder 19 €, Business 89 € oder 59 €. Von Menschen geschrieben auf Deutsch ab 3,00 € pro Minute [1][5]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Nur mit Einwilligung, standardmäßig aus, pro Arbeitsbereich; aus eingewilligten Inhalten wird vorher der Personenbezug entfernt [3]. Laut Datenschutzerklärung dürfen sie dann auch Partnern zum Training dienen [7]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | KI über 150 Sprachen und Dialekte, von Menschen über 60, darunter Deutsch [1][5]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | Free TXT und SRT, Basic auch PDF und DOCX, ab Pro über 15 Formate [1]. |

## Wo Happy Scribe besser ist

- **Ein Bot, der für dich beitritt.** Der Notetaker kann Terminen in Zoom, Meet und Teams automatisch beitreten [1][2]. Noforgetti nimmt nur auf dem Rechner auf, auf dem es läuft.
- **Mehr Sprachen.** Über 150 KI-Sprachen [1]; das Standardmodell von Noforgetti erkennt 25.
- **Menschen.** Transkripte und Korrektur durch Menschen in über 60 Sprachen [1][5].
- **Gemeinsam bearbeiten.** Ein Editor im Browser mit Kommentaren, KI-Chat über alle Transkripte und Anbindungen [1][6].
- **Zertifizierung.** Happy Scribe gibt SOC 2 Type II an [2].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm Happy Scribe, wenn ein Bot deine Termine ohne dich aufnehmen soll, wenn du viele Sprachen oder Transkripte von Menschen brauchst oder im Team im Browser daran arbeitest.

## Wechseln von Happy Scribe

Lade deine Transkripte bei Happy Scribe als TXT herunter, ab Basic auch als DOCX [1], und leg sie in deinen Noforgetti-Ordner. Audiodateien ziehst du ins Fenster, siehe [Audiodatei transkribieren](@transcribe-audio-files). Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. Happy Scribe, Pricing. <https://www.happyscribe.com/pricing>. Geprüft am 2026-12-19.
2. Happy Scribe, Security. <https://www.happyscribe.com/security>. Geprüft am 2026-12-19.
3. Happy Scribe Help, Data usage: how AI model training works. <https://help.happyscribe.com/en/articles/11364876-data-usage-how-ai-model-training-works>. Geprüft am 2026-12-19.
4. Happy Scribe Help, EU-only processing. <https://help.happyscribe.com/en/articles/18683658-eu-only-processing-keep-your-workspace-data-in-the-eu>. Geprüft am 2026-12-19.
5. Happy Scribe, Professional services pricing. <https://www.happyscribe.com/pricing-professional-services>. Geprüft am 2026-12-19.
6. Happy Scribe, Research and expert networks. <https://www.happyscribe.com/solutions/research-and-expert-networks>. Geprüft am 2026-12-19.
7. Happy Scribe, Privacy Policy. <https://www.happyscribe.com/privacy>. Geprüft am 2026-12-19.
