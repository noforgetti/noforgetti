---
id: notta-alternative
slug: notta-alternative
title: Notta-Alternative: lokal transkribieren, auch auf Deutsch
description: Noforgetti transkribiert unter Windows lokal, auch Deutsch, ohne Konto. Der Vergleich mit Notta und seinem Privacy Mode, jede Angabe mit Quelle.
kind: solution
updated: 2026-12-29
---

Noforgetti nimmt deine Gespräche auf, transkribiert sie auf deinem eigenen Rechner und schreibt Notizen als einfache Textdateien. Kein Bot tritt dem Gespräch bei, kein Ton wird hochgeladen, und du brauchst kein Konto. Notta ist vor allem ein Cloud-Dienst mit Rechenzentrum in Tokio. Seit Kurzem hat Notta Desktop auch einen „Privacy Mode“, der auf dem Rechner transkribiert, ab dem Tarif Pro und als Beta. Dafür hat Notta Apps fürs Handy, Übersetzung in Echtzeit und viele Anbindungen.

## Noforgetti und Notta im Vergleich

Jede Angabe zu Notta stammt von den eigenen Seiten von Notta. Sie stehen unter „Quellen“ mit dem Datum, an dem wir sie gelesen haben. Tarife und Preise ändern sich, schau deshalb vor einer Entscheidung auf die Seite von Notta. Die Preise sind Listenpreise in US-Dollar pro Person und Monat.

| | Noforgetti | Notta |
|---|---|---|
| Wo der Ton verarbeitet wird und wo die Notizen liegen | Auf deinem Rechner. Nach dem einmaligen Laden des Sprachmodells braucht die Transkription kein Internet, und der Offline-Modus sperrt jede Verbindung. | Notta nutzt AWS mit einem Rechenzentrum in Tokio [3]. Der Privacy Mode von Notta Desktop transkribiert auf dem Rechner und lässt Aufnahmen und Transkripte in einem lokalen Ordner, ab dem Tarif Pro, als Beta [4][5]. Ohne Privacy Mode geht der Ton an Notta [4]. |
| Bot im Gespräch | Keiner. Noforgetti nimmt dein Mikrofon und den Ton auf, den dein Rechner abspielt, auf zwei getrennten Spuren. | Der Notta Bot tritt Terminen aus dem Kalender bei [6]. Notta Desktop für Mac und Windows nimmt ohne Bot auf [4]. |
| Konto | Keins. | Nötig, auch für den Privacy Mode [4][5]. |
| Gesprächs-Apps und Geräte | Erkennt Gespräche in Teams, Zoom, Google Meet, Webex, GoTo, WhatsApp und weiteren Apps. Läuft unter {{os}}. Nimmt auf dem Handy nicht auf. | Zoom, Google Meet, Teams und Webex, über die Desktop-App auch Slack und WhatsApp [6]. Web, iOS, Android, Chrome-Erweiterung, Desktop-App für Mac und Windows als Beta [1]. |
| Preis | Kostenlos für alle, privat und im Job, in Organisationen jeder Größe; Open Source (GPL 3.0). Firmen, die Hilfe per E-Mail und eine Rechnung wollen, nehmen ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. | Free mit 120 Minuten im Monat und höchstens 3 Minuten pro Gespräch. Pro 13,49 $ oder 8,17 $ bei jährlicher Zahlung, Business 27,99 $ oder 16,67 $, Enterprise ab 51 Plätzen auf Anfrage [1]. |
| Nutzung deiner Daten zum Training | Noforgetti lädt weder Ton noch Transkripte hoch. Nur wenn du für Zusammenfassungen oder Fragen ChatGPT oder einen API-Schlüssel wählst, geht dieser Text an den gewählten Anbieter. | Laut Nottas japanischer Hilfe trainiert ein japanischer Partner, der die Spracherkennung liefert, diese mit zufällig ausgewählten Aufnahmen und Ergebnissen. Für andere KI-Funktionen gibt Notta laut eigener Angabe keine Daten zum Training weiter. Ohne KI-Training gibt es Enterprise, „Business Plus“ und einen Sondertarif für Kanzleiberufe [9][10]. Die Seiten gibt es nur auf Japanisch, die Wiedergabe hier ist unsere Übersetzung. |
| Sprachen | Das Standardmodell erkennt 25 europäische Sprachen von selbst, auch Deutsch. Whisper kennt 99, und Omnilingual deckt Sprachen ab, die die anderen nicht können. | In der Cloud 58 bis 65 Sprachen, darunter Deutsch [6][7]. Das lokale Modell im Privacy Mode nennt automatische Erkennung, Chinesisch, Englisch, Japanisch, Koreanisch und Kantonesisch. Deutsch lokal nur über Apples Spracherkennung ab macOS 26 [5]. |
| Export | Textdatei in deinem Ordner, dazu Word, PDF und Untertitel (SRT, WebVTT) aus jeder Notiz. | TXT, DOCX, SRT, PDF und XLSX, dazu MP3, WAV und MP4, ab Pro [8]. |

## Wo Notta besser ist

- **Handy und Web.** Notta läuft im Browser, auf iOS und Android und synchronisiert über alle Geräte [1]. Noforgetti nimmt nur auf dem Rechner auf.
- **Übersetzung in Echtzeit.** Zweisprachige Transkription in 26 Sprachen [7]. Noforgetti übersetzt eine fertige Notiz in 14 Sprachen, nicht live.
- **Anbindungen.** Salesforce, HubSpot, Notion, Slack, Google Drive, SharePoint, Zapier und MCP [1]. Noforgetti hat keine fertigen Anbindungen.
- **Teams.** Arbeitsbereiche, Rollen, Freigabelinks und Berichte [1].

## Wer was wählen sollte

Nimm Noforgetti, wenn deine Gespräche mit Kunden, Mandanten oder Patienten auf deinem Rechner bleiben sollen und wenn du keinen Bot und kein Konto willst. Es ist kostenlos und Open Source, auch im Job und in großen Organisationen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

Nimm Notta, wenn du auf dem Handy und im Browser aufnehmen willst, Übersetzung in Echtzeit brauchst oder asiatische Sprachen wie Japanisch oder Koreanisch lokal transkribieren willst.

## Wechseln von Notta

Ab Pro lädst du bei Notta Aufnahmen als MP3, WAV oder MP4 herunter [8]. Zieh sie ins Noforgetti-Fenster, und aus jeder wird eine Notiz mit Transkript. Mehr dazu unter [Audiodatei transkribieren](@transcribe-audio-files). Was Noforgetti selbst mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). Weitere Vergleiche findest du unter [KI-Notetaker ohne Bot](@ai-note-taker-without-bot).

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. Notta, Pricing. <https://www.notta.ai/en/pricing>. Geprüft am 2026-12-19.
2. Notta, Security. <https://www.notta.ai/en/security>. Geprüft am 2026-12-19.
3. Notta Help, Data security and privacy policy. <https://support.notta.ai/hc/en-us/articles/4403031459355-Data-security-and-privacy-policy>. Geprüft am 2026-12-19.
4. Notta, Notta Desktop. <https://www.notta.ai/en/features/notta-desktop>. Geprüft am 2026-12-19.
5. Notta, Privacy Mode. <https://www.notta.ai/en/features/privacy-mode>. Geprüft am 2026-12-19.
6. Notta, Startseite. <https://www.notta.ai/en>. Geprüft am 2026-12-19.
7. Notta Help, What languages does Notta support for transcription and translation. <https://support.notta.ai/hc/en-us/articles/4403155631131-What-languages-does-Notta-support-for-transcription-and-translation>. Geprüft am 2026-12-19.
8. Notta Help, Download transcription file. <https://support.notta.ai/hc/en-us/articles/15289070397851-Download-transcription-file>. Geprüft am 2026-12-19.
9. Notta Help (Japanisch), Zum KI-Training. <https://support.notta.ai/hc/ja/articles/25948519611291>. Geprüft am 2026-12-19.
10. Notta, Unterschiede der Tarife beim KI-Training (japanisch). <https://www.notta.ai/business/media/articles/ai-training-plan-differences>. Geprüft am 2026-12-29.
