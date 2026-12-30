---
id: transcribe-interviews
slug: interview-transkribieren
title: Interview transkribieren, kostenlos auf deinem Rechner
description: Interviews für Abschlussarbeit und Forschung lokal in Text umwandeln: Sprecher getrennt, mit Zeitstempeln, ohne Upload. Kostenlos für Studierende.
kind: solution
updated: 2026-12-25
---

Noforgetti macht aus der Aufnahme eines Interviews ein Transkript, auf deinem eigenen Rechner ({{os}}). Du ziehst die Datei ins Fenster, Noforgetti trennt die Stimmen in *Teilnehmer 1* und *Teilnehmer 2*, setzt an jede Zeile einen Zeitstempel und legt das Ergebnis als Textdatei ab. Die Aufnahme wird nirgends hochgeladen, und du brauchst kein Konto. Für Studierende und privat ist Noforgetti kostenlos.

## So wird aus der Aufnahme ein Transkript

1. Installiere Noforgetti. Beim ersten Start lädt es einmal das Sprachmodell (Parakeet, etwa 670 MB). Danach geht alles offline.
2. Zieh die Aufnahme ins Fenster: vom Diktiergerät, vom Handy (M4A, MP3, WAV) oder aus einer Videokonferenz (MP4). Einen Ordner mit mehreren Interviews kannst du auch hineinziehen.
3. Warte kurz. Als Richtwert braucht eine Stunde Audio mit Parakeet auf einem aktuellen Laptop etwa zwölf Minuten. Die App zeigt den Fortschritt.
4. Öffne die Notiz und klick auf *Teilnehmer 1*. Tipp ein, wer das ist, etwa „Interviewerin“ oder ein Kürzel wie „B1“. Der Name ändert sich in der ganzen Notiz.
5. Hör an den Stellen nach, die du zitieren willst, und korrigier sie direkt in der Notiz.
6. Exportier das Transkript als Word-Dokument oder PDF, oder arbeite mit der Textdatei weiter.

So sieht das Ergebnis aus, hier ein kurzes Testinterview mit zwei Stimmen, aufgenommen mit einem einzigen Gerät:

> **[00:00:00] Teilnehmer 1:** Vielen Dank, dass Sie sich Zeit nehmen. Wie lange arbeiten Sie schon in der Pflege?
>
> **[00:00:07] Teilnehmer 2:** Seit ungefähr zwölf Jahren. Angefangen habe ich auf einer chirurgischen Station in Leipzig.
>
> **[00:00:15] Teilnehmer 1:** Was hat sich in dieser Zeit am stärksten verändert?

Die Minute Audio war auf einem Laptop nach 14 Sekunden fertig. Kleine Fehler kommen vor, im selben Test etwa ein fehlender Punkt und ein großgeschriebenes „Weil“ mitten im Satz. Lies das Transkript deshalb einmal gegen die Aufnahme, bevor du daraus zitierst.

## Was das Transkript ist und was nicht

Noforgetti schreibt ein geglättetes Transkript: ganze Sätze mit Satzzeichen, ohne Pausenangaben, ohne Markierung von Überlappungen oder Lachen. Brauchst du auch jedes „äh“ und jedes doppelte Wort, wählst du unter *Einstellungen → Transkription* das Sprachmodell Cohere Transcribe 2 (braucht 16 GB Arbeitsspeicher) und schaltest „Jedes Wort wie gesprochen“ ein. Für viele Abschlussarbeiten reicht das, wenn deine Methode eine inhaltlich-semantische Transkription erlaubt. Verlangt dein Lehrstuhl Regeln wie Dresing und Pehl oder GAT mit Pausen und Betonungen, nimm das Transkript als Rohfassung und ergänze die Zeichen von Hand.

- **Sprecher:** Noforgetti unterscheidet die Stimmen in der Reihenfolge, in der sie zuerst sprechen. Bei zwei ähnlichen Stimmen oder schlechtem Ton kann es kurze Antworten vertauschen. Am sichersten sind zwei Ansteckmikrofone in einer Stereo-Datei, eins links, eins rechts: Dann hört Noforgetti jede Person für sich.
- **Dialekt und Fachbegriffe:** Parakeet kennt 25 europäische Sprachen und erkennt sie selbst, Cohere Transcribe 2 kennt 14. Starker Dialekt und seltene Fachwörter brauchen mehr Korrektur.
- **Auswertung:** Unter „Exportieren“ gibt es ein Interview-Transkript als Word-Dokument, mit dem Sprecher am Anfang und der Zeit am Ende jedes Absatzes. MAXQDA und ATLAS.ti lesen Word-Dokumente.

## Datenschutz in der Forschung

Wer Menschen interviewt, verarbeitet personenbezogene Daten und braucht in der Regel ihre informierte Einwilligung (Art. 6 und 7 DSGVO) [1]. Für die Forschung gelten zusätzlich Art. 89 DSGVO und § 27 BDSG [1][2], an öffentlichen Hochschulen oft das Landesdatenschutzgesetz, und die Regeln guter wissenschaftlicher Praxis deiner Hochschule [3].

Eine lokale Transkription macht das Datenschutzkonzept einfacher, weil kein Dienstleister die Aufnahme bekommt und du keinen Vertrag zur Auftragsverarbeitung brauchst. Sie ersetzt das Konzept aber nicht. In die Einwilligungserklärung gehört, dass die Aufnahme auf deinem Rechner automatisch transkribiert wird, wo Aufnahme und Transkript liegen und wann du sie löschst.

Willst du zusätzlich eine KI-Zusammenfassung, wähl das eingebaute Modell, das auf deinem Rechner arbeitet. Mit ChatGPT oder einem API-Schlüssel ginge der Text des Transkripts an diesen Anbieter. Was Noforgetti überhaupt mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections).

## Noforgetti oder noScribe?

noScribe ist ein freies Programm, das Interviews ebenfalls lokal transkribiert und einen eigenen Editor für die Korrektur mitbringt [4]. Wenn du nur Interviews transkribierst und eng nach einem Transkriptionssystem arbeitest, schau es dir an. Noforgetti passt besser, wenn du auch Gespräche in Teams, Zoom oder Google Meet direkt mitschreiben willst, wenn dir eine Suche über alle Notizen hilft oder wenn du nach dem Transkribieren eine Zusammenfassung brauchst.

## Häufige Fragen

### Ist Noforgetti für meine Abschlussarbeit kostenlos?

Ja. Für dich privat und im Studium ist Noforgetti kostenlos, ohne Testzeit und ohne Sperre. Auch für Hochschulen, die es für ihre Leute einsetzen; wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business).

### Kann ich ein Videointerview direkt mitschreiben?

Ja. Führst du das Interview in Teams, Zoom, Google Meet oder Webex, nimmt Noforgetti dein Mikrofon und den Ton der anderen auf zwei Spuren auf. Dann steht deine Stimme als „Ich“ im Transkript. Sag vor dem Start, dass du aufnimmst, und warte auf ein Ja. Mehr dazu unter [Gespräche aufnehmen: Was ist erlaubt?](@recording-calls-legal)

### Welche Formate gehen?

MP3, M4A, WAV, FLAC, OGG, MP4, MOV und viele mehr. Die ganze Liste steht unter [Audiodatei transkribieren](@transcribe-audio-files).

### Wie lange muss ich korrigieren?

Das hängt vom Ton ab. Mit einem Mikrofon nah an beiden Personen und wenig Nebengeräuschen bleiben meist Satzzeichen, Namen und einzelne Fachwörter. Bei Telefonqualität, Hall oder durcheinander redenden Menschen wird es mehr. Plane für das erste Interview Zeit ein und schau, wie viel es bei deinen Aufnahmen ist.

## Andere Werkzeuge

Im Vergleich mit Noforgetti: [noScribe](@noscribe-alternative), [f4x](@f4x-alternative), [Amberscript](@amberscript-alternative) und [Happy Scribe](@happy-scribe-alternative).

## Quellen

1. Verordnung (EU) 2016/679 (DSGVO), Art. 6, 7, 13 und 89. <https://eur-lex.europa.eu/eli/reg/2016/679/oj>. Geprüft am 2026-12-19.
2. Bundesdatenschutzgesetz, § 27 Datenverarbeitung zu wissenschaftlichen oder historischen Forschungszwecken. <https://www.gesetze-im-internet.de/bdsg_2018/__27.html>. Geprüft am 2026-12-19.
3. DFG, Leitlinien zur Sicherung guter wissenschaftlicher Praxis. <https://wissenschaftliche-integritaet.de/kodex/>. Geprüft am 2026-12-19.
4. noScribe auf GitHub. <https://github.com/kaixxx/noScribe>. Geprüft am 2026-12-19.
