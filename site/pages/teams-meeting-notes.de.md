---
id: teams-meeting-notes
slug: teams-besprechung-protokollieren
title: Teams-Meeting transkribieren ohne Copilot
description: Noforgetti schreibt Teams-Besprechungen auf deinem Rechner mit: ohne Bot, ohne Teams-Aufzeichnung, ohne Premium- oder Copilot-Lizenz. Kostenlos für dich.
kind: solution
updated: 2026-12-30
---

Noforgetti schreibt deine Besprechungen und Anrufe in Microsoft Teams auf deinem eigenen Rechner ({{os}}) mit. Es merkt, wenn Teams dein Mikrofon nutzt, nimmt deine Seite und die Gegenseite als zwei getrennte Spuren auf und schreibt nach dem Gespräch eine Notiz mit Uhrzeiten und der Angabe, wer was gesagt hat. Kein Bot tritt der Besprechung bei. Noforgetti nutzt weder die Aufzeichnung noch die Transkription von Teams und auch nicht Copilot, braucht also keine dieser Lizenzen und keine Einstellung in Teams. Weil Teams davon nichts weiß, zeigt Teams den anderen auch nichts an: Sag deshalb Bescheid, dass du aufnimmst. Einen fertigen Satz für den Chat liefert Noforgetti mit.

## Warum nicht die Transkription von Teams

Die eingebaute Transkription von Teams hängt an den Lizenzen und Richtlinien deiner Organisation und daran, dass sie in der Besprechung oder vorab in deren Einstellungen eingeschaltet wird. Ein gespeichertes Transkript liegt in der Cloud von Microsoft. Noforgetti funktioniert in jedem Teams-Gespräch, das du an deinem Rechner führst, auch als Gast in der Besprechung einer anderen Firma, und die Notiz ist eine Datei auf deinem Rechner. Eine Zusammenfassung ist freiwillig und kann ebenfalls auf dem Rechner entstehen.

## So erkennt Noforgetti ein Teams-Gespräch

Alle 2 Sekunden fragt Noforgetti das System, ob Teams gerade ein Mikrofon nutzt. Das neue Teams erkennt es am Paketnamen. Auf die Fenster von Teams schaut es dafür nicht, ein Teams-Update macht die Erkennung also nicht kaputt.

- Die Aufnahme beginnt etwa 4 Sekunden nach Beginn des Gesprächs und endet meist wenige Sekunden, nachdem du es verlassen hast, spätestens nach etwa einer Minute.
- Teams im Browser geht auch, in Edge, Chrome, Firefox, Brave, Opera, Vivaldi oder Arc. Weil Browser das Mikrofon auch zum Diktieren nutzen, startet ein Browser unter Windows nur dann eine Aufnahme, wenn eines seiner Fenster nach einem Teams-Gespräch aussieht. Auf dem Mac zählt jedes Gespräch in einem Browser.
- Die Notiz heißt wie dein Termin, wenn du deinen Kalender verbunden hast, sonst wie das Teams-Fenster, ohne Zusätze wie *Microsoft Teams*. Gibt das Fenster keinen brauchbaren Titel her, heißt sie *Teams-Gespräch*, und eine Zusammenfassung gibt ihr später einen Titel aus dem Gesagten.
- Chats liest Noforgetti nicht. Aus dem Teams-Fenster liest es, wer dabei ist, wer spricht und ob du stumm bist; das kannst du unter *Aufnahme → Namen aus dem Gespräch übernehmen* abschalten. Auf dem Mac ist es aus, bis du es dort einschaltest. Deinen Kalender liest es nur, wenn du ihn verbindest.

Sollen Teams-Gespräche nie aufgenommen werden, schalte Teams unter *Automatik → Erkannte Apps* ab.

## Während des Gesprächs

Im Standardmodus **Erst fragen** startet die Aufnahme sofort, noch bevor jemand geantwortet hat. Der Teil bis zum Ja ist dann ohne Einwilligung aufgenommen, auch wenn du ihn danach verwirfst; wähl **Nur von Hand**, wenn das nicht in Frage kommt. Eine kleine Karte meldet *Gespräch erkannt · Teams* und fragt **Behalten** oder **Verwerfen**. **Verwerfen** löscht alles, was bis dahin aufgenommen wurde. Antwortest du nicht, schrumpft die Karte nach 20 Sekunden zu einer kleinen Anzeige mit *Behalten?*, die Aufnahme läuft weiter, und am Ende wird die Notiz geschrieben. Bei Serienterminen setzt du den Haken **Bei „…“ nicht mehr fragen**. Gespräche mit demselben Titel werden dann ohne Karte immer oder nie aufgenommen, je nachdem, ob du **Behalten** oder **Verwerfen** gewählt hast. Die gemerkten Gespräche siehst du unter *Automatik → Gemerkte Gespräche*, und dort kannst du sie wieder vergessen.

Die anderen Modi stehen unter *Automatik → Wenn ein Gespräch beginnt*. Bei **Immer aufnehmen** erscheint keine Karte, sondern gleich die kleine Anzeige. Bei **Nur von Hand** startet nichts von selbst.

Über das Notizblatt in der kleinen Anzeige (*Notizen machen*) öffnest du während des Gesprächs die Seite *Live*. Sie zeigt, was gesagt wird, ein paar Sekunden versetzt, als Vorschau. Die fertige Notiz mit getrennten Stimmen kommt nach dem Gespräch. Auf der Seite kannst du eigene Notizen tippen. Die landen in der Notiz im Abschnitt *Meine Notizen*.

## Das Protokoll nach dem Gespräch

Dein Mikrofon ist eine eigene Spur, deine Beiträge stehen deshalb immer unter deinem Namen (oder *Ich*, wenn du keinen eingetragen hast). Die Stimmen der Gegenseite trennt Noforgetti auf deinem Rechner und nimmt die Namen aus dem Teams-Fenster. Wo es keinen findet, steht *Teilnehmer 1*, *Teilnehmer 2* und so weiter. Ein Klick auf einen Namen in der Notiz, und du trägst ein, wer das ist.

Schaltest du Zusammenfassungen ein (*Einstellungen → Zusammenfassung*), bekommt die Notiz eine Kurzfassung mit Entscheidungen, Aufgaben als Checkboxen und offenen Fragen. Sie ist in der Notiz als KI-erstellt gekennzeichnet. Steht *Daily* im Titel, nimmt Noforgetti die Vorlage Stand-up, bei *Kunde* die Vorlage Kundengespräch. **Zusammenfassung kopieren** legt sie in die Zwischenablage, du kannst sie also direkt in den Teams-Chat oder eine Mail einfügen. Die Zusammenfassung schreibt das eingebaute Modell oder Ollama auf deinem Rechner. Wählst du ChatGPT oder einen Anbieter per API-Schlüssel, bekommt dieser das Transkript.

## Teams-Besprechung nachträglich transkribieren

Teams speichert Besprechungsaufzeichnungen als MP4 in OneDrive oder SharePoint. Wenn du sie herunterladen darfst (standardmäßig nur Organisator und Mitorganisatoren), zieh die Datei ins Noforgetti-Fenster. Sie wird zu einer Notiz wie ein Gespräch, die Stimmen sind durchnummeriert. Mehr dazu unter [Audiodatei offline transkribieren](/de/audiodatei-transkribieren/).

## Sag den anderen Bescheid

Da nichts der Besprechung beitritt, sieht niemand, dass du aufnimmst, solange du es nicht sagst. Wer in Deutschland ein Gespräch ohne Einwilligung aller Beteiligten aufnimmt, macht sich strafbar (§ 201 StGB). Auch viele andere Länder schränken das ein.

Die Karte, die beim Beginn des Gesprächs erscheint, hat den Link **Hinweis für den Chat kopieren**. Er legt diesen Satz in die Zwischenablage, fertig zum Einfügen in den Teams-Chat:

> Kurzer Hinweis: Ich nehme dieses Gespräch auf und lasse es nur für meine Notizen auf meinem Rechner transkribieren. Ist das für alle in Ordnung?

Dasselbe tut der Eintrag *Hinweis für den Chat kopieren* im Menü am Symbol. Den Wortlaut änderst du unter *Einstellungen → Datenschutz*. Widerspricht jemand, löscht **Verwerfen** auf der Karte die Aufnahme sofort. Auch spät im Gespräch geht das: *Aufnahme verwerfen…* im Menü am Symbol oder `Strg + Alt + F10` löscht nach einer Rückfrage die ganze Aufnahme. Mehr dazu unter [Gespräche aufnehmen: Was ist erlaubt?](/de/gespraeche-aufnehmen-erlaubt/)

## Im Unternehmen

Noforgetti ist kostenlos und Open Source, für dich und für deine ganze Organisation, egal wie groß. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein Support-Paket ab 490 € im Jahr. Gesperrt wird nie etwas. Mehr dazu unter [Noforgetti für Firmen](/de/firmen/). Die IT kann Einstellungen für alle festlegen, etwa über Gruppenrichtlinie oder Intune. Festgelegte Einstellungen zeigt die App mit einem Schloss an. Die Lizenzdatei eines Support-Pakets legt die IT einmal für alle Benutzer eines Rechners ab.

Die Einführung eines Werkzeugs, das Verhalten oder Leistung von Beschäftigten überwachen kann, ist in Deutschland in der Regel mitbestimmungspflichtig (§ 87 Abs. 1 Nr. 6 BetrVG). Mehr dazu unter [KI-Meetingprotokoll und DSGVO](/de/meeting-transkription-dsgvo/) und in den [Datenschutz-Unterlagen](/de/datenschutz-unterlagen/).

## Grenzen

- Das Gespräch muss auf diesem Rechner laufen. Teams auf dem Handy wird nicht aufgenommen.
- Der Ton des Gesprächs muss auf dem Gerät laufen, das Noforgetti aufnimmt. Liefert dein Mikrofon eine Minute lang keinen Ton, warnt Noforgetti. Hört dein Mikrofon dich, kommt aber 2 Minuten lang nichts von den anderen, warnt es auch.
- Sitzt ihr zu mehreren in einem Raum und kommt aus dem Gespräch fast nichts, unterscheidet Noforgetti auch die Stimmen am Mikrofon. Sonst zählt dein Mikrofon als deine Stimme.
- Noforgetti läuft unter {{os}}.

## Häufige Fragen

### Brauche ich Teams Premium oder eine Copilot-Lizenz?

Nein. Noforgetti nutzt keine Aufzeichnungs-, Transkriptions- oder KI-Funktion von Teams. Es nimmt den Ton auf deinem Rechner auf.

### Geht das auch mit einem privaten Teams-Konto?

Ja. Teams selbst nimmt mit einem privaten Konto nur auf, wenn du ein Microsoft-365-Abo hast, und die Aufzeichnung läuft [nach 30 Tagen ab](https://support.microsoft.com/de-de/teams/personal/meetings-calls/manage-meeting-and-call-recordings-in-microsoft-teams-personal). Noforgetti braucht kein Abo, und deine Notiz bleibt, bis du sie löschst.

### Muss das jemand in Teams erlauben?

In Teams ist dafür keine Einstellung nötig. Die Einwilligung aller, die du aufnimmst, brauchst du trotzdem.

### Sehen die anderen, dass ich aufnehme?

Nein. Teams zeigt nichts an, weil Noforgetti kein Teil von Teams ist. Deshalb bietet die Karte einen Hinweis für den Chat an.

### Geht das auch bei Anrufen in Teams?

Ja. Noforgetti reagiert, sobald Teams dein Mikrofon nutzt, Einzelanrufe werden also genauso aufgenommen wie Besprechungen.

### Geht die Besprechung an Microsoft oder an Noforgetti?

Nein. Aufnahme und Transkript bleiben auf deinem Rechner. Nur eine Zusammenfassung mit ChatGPT oder einem Anbieter per API-Schlüssel schickt das Transkript an diesen Anbieter.

## Download

{{get}} Dann tritt deiner nächsten Teams-Besprechung bei.
