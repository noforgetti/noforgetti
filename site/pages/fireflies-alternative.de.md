---
id: fireflies-alternative
slug: fireflies-alternative
title: Fireflies-Alternative ohne Bot und ohne Cloud
description: Noforgetti transkribiert Gespräche auf deinem Rechner: kein Bot, kein Konto, kein Upload. Der Vergleich mit Fireflies, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-29
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. Kein Bot tritt dem Gespräch bei, kein Ton wird hochgeladen, und du brauchst kein Konto. Fireflies ist ein Cloud-Dienst mit Konto, einem Bot, der Termine aus deinem Kalender betritt, und einer Desktop-App ohne Bot. Dafür hat Fireflies Apps fürs Handy, viele Anbindungen und Funktionen für Teams, die Noforgetti nicht hat.

## Noforgetti und Fireflies im Vergleich

Jede Angabe zu Fireflies stammt von den eigenen Seiten von Fireflies. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben (2026-12-28). Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von Fireflies. Die Preise sind Listenpreise in US-Dollar pro Person und Monat.

| | Noforgetti | Fireflies |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | In der Cloud von Fireflies in den USA, bei AWS und Google Cloud [5]. Die Datenschutzerklärung nennt Server in den USA und anderen Ländern [3]. Bei Enterprise gibt es privaten Speicher an einem wählbaren Ort, verarbeitet wird weiter in den USA [6]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Der Notetaker tritt Terminen aus dem Kalender automatisch bei [7]. Die Desktop-App und die Chrome-Erweiterung für Google Meet nehmen ohne Bot auf [7][8][9]. |
| Konto | Keins. | Nötig. Die Anmeldung läuft über Google oder Microsoft mit Zugriff auf den Kalender, in der Desktop-App auch mit Apple-ID [10]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Zoom, Google Meet, Teams, Webex und weitere [7]. Desktop-App für Windows 10 und macOS 12 oder neuer [9], Apps für iOS und Android, Web-App [1]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Free mit drei Transkripten; unbegrenzt, wenn der Bot allen deinen Meetings beitritt und die Zusammenfassung an alle Eingeladenen geht [14]. 400 Minuten Speicher pro Team. Pro 18 $ oder 10 $ bei jährlicher Zahlung, Business 29 $ oder 19 $, Enterprise 39 $ nur jährlich [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Fireflies schreibt, es trainiere keine KI-Modelle mit den Daten aus Gesprächen und verbiete das auch seinen Dienstleistern [2][4]. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | Über 100 Sprachen, darunter Deutsch [13]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | PDF, DOCX, SRT, CSV, JSON und MD, ab dem Tarif Pro [12]. |

## Wo Fireflies besser ist

- **Ein Bot, der für dich beitritt.** Fireflies betritt Termine aus deinem Kalender auch dann, wenn dein Rechner aus ist [7][10]. Noforgetti nimmt nur auf dem Rechner auf, auf dem es läuft.
- **Anbindungen.** Fireflies listet über 240 Anbindungen, etwa Salesforce, HubSpot, Asana, Jira und Slack [7][11]. Noforgetti hat keine fertigen Anbindungen.
- **Teams.** Gemeinsame Kanäle gibt es schon in Free (drei öffentliche), Gruppen, Auswertungen, SSO und Audit-Logs in den höheren Tarifen [1]. Noforgetti legt Notizen auf einem Rechner ab, eine zentrale Verwaltung hat es nicht.
- **Handy.** Fireflies hat Apps für iOS und Android [1]. Noforgetti nimmt auf dem Handy nicht auf.
- **Zertifizierungen.** Fireflies gibt SOC 2 Type II und ISO 42001 an, HIPAA bei Enterprise mit privater Speicherung [2].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm Fireflies, wenn ein Bot deine Termine ohne dich aufnehmen soll, wenn du Ergebnisse direkt in dein CRM oder deine Projektwerkzeuge schicken willst oder wenn ein ganzes Team gemeinsam auf Aufnahmen zugreifen soll.

## Wechseln von Fireflies

Ab dem Tarif Pro lädst du bei Fireflies Aufnahmen als MP3 herunter [12]. Von Gesprächen, die Fireflies ohne Bot aufgenommen hat, gibt es keine Tondatei [8]. Zieh die Dateien ins Noforgetti-Fenster, und aus jeder wird eine Notiz mit Transkript, in dem die Stimmen getrennt sind. Mehr dazu unter [Audiodatei transkribieren](@transcribe-audio-files). Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-28 geöffnet und gelesen.

1. Fireflies, Pricing. <https://fireflies.ai/pricing>. Geprüft am 2026-12-28.
2. Fireflies, Security. <https://fireflies.ai/security>. Geprüft am 2026-12-28.
3. Fireflies, Privacy Policy. <https://fireflies.ai/privacy-policy>. Geprüft am 2026-12-28.
4. Fireflies, Terms of Service. <https://fireflies.ai/terms-of-service>. Geprüft am 2026-12-28.
5. Fireflies Guide, Learn about data storage and transfer. <https://guide.fireflies.ai/articles/9596505232-learn-about-data-storage-and-transfer>. Geprüft am 2026-12-28.
6. Fireflies Guide, Learn about private storage. <https://guide.fireflies.ai/articles/3687416644-learn-about-private-storage>. Geprüft am 2026-12-28.
7. Fireflies, Notetaker. <https://fireflies.ai/notetaker>. Geprüft am 2026-12-28.
8. Fireflies Guide, How to record meetings without a bot on the Fireflies desktop app. <https://guide.fireflies.ai/articles/6666374717-how-to-record-meetings-without-a-bot-on-the-fireflies-desktop-app>. Geprüft am 2026-12-28.
9. Fireflies, Desktop. <https://fireflies.ai/desktop>. Geprüft am 2026-12-28.
10. Fireflies Guide, How to create a Fireflies account. <https://guide.fireflies.ai/articles/9016807101-how-to-create-a-fireflies-account>. Geprüft am 2026-12-28.
11. Fireflies, Integrations. <https://fireflies.ai/integrations>. Geprüft am 2026-12-28.
12. Fireflies Guide, How to download transcripts, summaries and meeting recordings. <https://guide.fireflies.ai/articles/3319752033-how-to-download-transcripts-summaries-and-meeting-recordings-from-fireflies>. Geprüft am 2026-12-28.
13. Fireflies Guide, Learn about Fireflies supported languages. <https://guide.fireflies.ai/articles/2973706448-learn-about-fireflies-supported-languages>. Geprüft am 2026-12-28.
14. Fireflies Guide, Free tier features. <https://guide.fireflies.ai/articles/6176608577-free-tier-features>. Geprüft am 2026-12-29.
