---
id: help-notes
slug: hilfe/notizen-und-verlauf
title: Gespräche und Notizen in Noforgetti
description: Gespräche und Suche, die Notiz mit Zusammenfassung und Transkript, Sprecher benennen, Export, die Textdatei, Dateien hineinziehen und Löschen.
kind: help
order: 3
updated: 2026-12-31
---

Aus jedem Gespräch wird eine Notiz in deinem Notizen-Ordner. „Gespräche“ listet sie auf, ein Klick öffnet eine.

## Gespräche

„Gespräche“ ist die Startseite. Oben rechts steht der Knopf „Datei transkribieren…“, darunter das große Suchfeld. Darunter ordnet die Liste deine Gespräche nach Tagen: Heute, Gestern, Diese Woche, danach Monate. Jede Zeile zeigt ein Kürzel der App, den Titel, darunter App und Dauer und „mit Zusammenfassung“, falls es eine gibt, rechts die Uhrzeit oder den Tag.

![Die Liste der Gespräche](/images/app/history.png)

*Die Gespräche, nach Tagen geordnet.*

Mit den Pfeiltasten wählst du eine Zeile, Enter öffnet sie, F2 benennt sie um, Entf legt sie in den Papierkorb. Ein Rechtsklick bietet das alles auch als Menü an und kopiert die Zusammenfassung, ohne dass du das Gespräch öffnest. Ein Gespräch, das noch verarbeitet wird, steht oben unter „Wird verarbeitet“. Die Zeile zeigt, wie weit es ist und wie lange es etwa noch dauert, oder „Sprachmodell wird geladen“. „Abbrechen“ hält an; die Aufnahme bleibt, bis du sie verwirfst. Schlägt es fehl, nennt die Zeile den Grund und bietet „Erneut versuchen“ an. Eine Aufnahme, die nach einem Absturz gerettet wurde, trägt die Marke „Wiederhergestellt“. Den Notizen-Ordner öffnest du über das Menü „Noforgetti“ unten in der Seitenleiste.

## Suche

Tipp ins Suchfeld oder drück `Strg + F`. Noforgetti durchsucht Titel, Projekte, Zusammenfassungen, das ganze Transkript und die Namen der Beteiligten. Über der Liste steht zum Beispiel „3 Treffer für ‚Budget‘“, die Treffer sind markiert.

## Projekte

Gespräche kannst du nach Kunde, Projekt oder Thema ordnen. Klick in einer Notiz neben dem Datum auf „Projekt“ und gib einen Namen ein, zum Beispiel „Lindner“. In der Liste geht das mit einem Rechtsklick und „Projekt…“. Ab dann steht über den Gesprächen eine Reihe mit deinen Projekten. Ein Klick zeigt nur die Gespräche von einem davon, „Alle“ zeigt wieder alle. Die Suche bleibt dabei im gewählten Projekt.

Hat das letzte Gespräch mit demselben Titel ein Projekt, bekommt ein neues es von selbst, etwa bei einer wöchentlichen Runde. Umbenennen kannst du ein Projekt mit einem Rechtsklick auf seinen Namen über der Liste. Das ändert alle seine Notizen.

## Die Notiz

Von oben nach unten enthält eine Notiz:

1. den Titel (anklicken oder `F2` zum Umbenennen), darunter Datum, Dauer und App,
2. eine Karte mit der Zusammenfassung, gekennzeichnet als „KI-erstellt“ mit dem Namen des Modells,
3. die Redeanteile als schmalen Balken mit Namen und Prozent,
4. „Meine Notizen“, falls du während des Gesprächs welche gemacht hast,
5. das Transkript mit Zeit, Name und Text. Ein Klick auf die Zeit spielt ab dieser Stelle, ein Klick auf ein Wort springt dorthin. Beim Abspielen ist das Wort hinterlegt, das du gerade hörst,
6. unten den Player mit Abspielen, Position und Tempo (halb bis doppelt so schnell).

Der Hauptknopf hängt vom Zustand ab. Mit Zusammenfassung heißt er „Zusammenfassung kopieren“, daneben steht „Neu zusammenfassen“. Ohne Zusammenfassung heißt er „Zusammenfassen“. Wird die Notiz noch transkribiert, siehst du den Fortschritt und kannst das Fenster schließen. Eine Stunde Gespräch dauert auf einem aktuellen Laptop etwa 8 bis 16 Minuten; am Netzteil schreibt Noforgetti vieles davon schon während des Gesprächs.

Kopierter Text kommt ohne Markdown-Zeichen, fertig für eine Mail oder einen Chat.

![Eine Notiz mit Zusammenfassung und Transkript](/images/app/note.png)

*Eine Notiz mit Zusammenfassungskarte, Redeanteilen und Transkript.*

## Sprecher benennen

Noforgetti hört, wer wann spricht, und nennt die Stimmen „Teilnehmer 1“, „Teilnehmer 2“ und so weiter, auch in großen Runden. Sitzt jemand mit an deinem Mikrofon, bekommt auch diese Person eine Nummer. Wechselt jemand mitten im Gespräch das Mikrofon, bleibt es in der Regel dieselbe Person. In Teams, Zoom und Google Meet trägt Noforgetti die Namen aus dem Fenster gleich selbst ein, wo es erkennt, wer spricht. Auf dem Mac schaltest du das unter Einstellungen → Aufnahme → „Namen aus dem Gespräch übernehmen“ erst ein.

Klick im Transkript auf einen Namen:

- „Überall umbenennen…“ ändert ihn in der ganzen Notiz, auch in der Zusammenfassung. Gibst du einen Namen ein, den es in der Notiz schon gibt, legt Noforgetti beide zu einer Person zusammen.
- Unter „Nur diese Zeile“ gibst du eine einzelne Zeile jemand anderem, auch jemandem, der noch nicht in der Notiz steht.

Ist „Stimmen wiedererkennen“ unter Einstellungen → Transkription an, bietet ein Häkchen an, die Stimme in künftigen Gesprächen zu erkennen, aber nur, wenn die Person einverstanden ist. Der Stimmabdruck bleibt auf deinem Rechner und verschwindet mit „Vergessen“. Schlägt Noforgetti selbst einen Namen vor („‚Sprecher 1‘ ist laut Gespräch vermutlich Mia“), übernimmst du ihn mit einem Klick oder verwirfst ihn.

Gelten zwei Personen als eine, wähle „Neu transkribieren“ und gib an, wie viele gesprochen haben. Die Namen, die du vergeben hast, bleiben. Dafür braucht es die aufbewahrte Aufnahme.

## Das Transkript korrigieren

Doppelklick auf eine Zeile, und du schreibst direkt darin. `Enter` speichert, `Umschalt + Enter` teilt die Zeile in zwei, `Esc` verwirft. Mit `Strg + Leertaste` (auf dem Mac `⌘ P`) läuft oder stoppt der Ton, während du tippst. Eine leer gemachte Zeile verschwindet. War vor oder nach dem eigentlichen Gespräch noch etwas zu hören, entfernt ein Rechtsklick auf eine Zeile alles davor oder danach. `Strg + Z` nimmt die letzte Korrektur zurück.

Hast du einen Namen oder Fachbegriff berichtigt, der in der Notiz noch öfter falsch steht, fragt Noforgetti, ob er überall eingesetzt werden soll. Ein Klick, und er kommt auch in die Wortliste (Einstellungen → Transkription), damit er in den nächsten Gesprächen gleich stimmt.

## Bearbeiten, übersetzen und exportieren

Unter „Bearbeiten“ schreibst du direkt in die Zusammenfassung und in deine eigenen Notizen, mit Knöpfen für Überschrift, Fett, Liste und Aufgabe. Ein Klick auf eine Zeile des Transkripts reicht dann, um sie zu ändern. Gespeichert wird von selbst, `Esc` führt zurück zum Lesen. Aufgaben hakst du auch beim Lesen ab.

„Übersetzen“ bietet 14 Sprachen an. Das Ergebnis erscheint im Fenster, als KI-erstellt gekennzeichnet, und ändert die Notiz nicht. „Exportieren“ schreibt ein Word-Dokument (.docx), ein PDF, Untertitel (.srt, .vtt) oder ein Interview-Transkript (.docx): ein Absatz je Beitrag, vorn der Name, hinten die Zeit, so wie es Auswertungsprogramme wie MAXQDA einlesen. Auch die aufbewahrte Aufnahme speicherst du dort als Tondatei (.wav).

## Dein Notizen-Ordner und die Textdatei

Notizen sind einfache Dateien, standardmäßig unter Dokumente\Noforgetti. Den Ordner änderst du unter Einstellungen → Allgemein → Notizen-Ordner. Eine Notiz liegt zum Beispiel unter `Meetings\2026-12\2026-12-18 1350 Wochenrunde.md`. Es gibt keine Datenbank: Die Gesprächsliste liest die Notizen. Du kannst sie in jedem Dateimanager oder in Obsidian verschieben, bearbeiten oder löschen.

Der Kopf (Frontmatter) enthält `type`, `title`, `date`, `start`, `end`, `duration`, `source: noforgetti`, `app`, `project` (dein Projekt), `tags`, `audio` (die aufbewahrte Aufnahme oder die transkribierte Datei) und `recovered: true` bei einer geretteten Aufnahme. Eine Zusammenfassung ergänzt `ai-generated: summary` und `ai-model`. Danach folgen die Überschriften Zusammenfassung, Meine Notizen und Transkript. Jede Zeile des Transkripts beginnt mit ihrer Zeit, etwa `**[00:01:02] Mia:**`.

Notizen aus Yogurt kannst du mitnehmen: Leg sie in den Ordner `Meetings`, dann stehen sie in deiner Liste. Wie das geht, steht unter [Wechseln von Yogurt](@yogurt-alternative).

## Audio- und Videodateien hineinziehen

Zieh eine Datei oder einen Ordner ins Fenster, oder nutze „Datei transkribieren…“ (`Strg + O`). Aus einem Ordner nimmt Noforgetti die Audiodateien, ohne Unterordner. Es liest MP3, M4A, WAV, FLAC, OGG, Opus, WebM, AAC, AIFF, AMR, 3GP, MP4, MOV, MKV und weitere. WMA, WMV, ASF und AVI gehen zusätzlich unter Windows. Das Original bleibt, wo es ist, die Notiz verweist darauf. Mehr dazu steht unter [Audiodatei transkribieren](/de/audiodatei-transkribieren/).

Auch fertige Transkripte kannst du hineinziehen: Dateien aus noScribe (HTML) und Untertitel (.vtt, .srt) werden zu Notizen mit Sprechern und Zeiten. Liegt der Ton noch daneben, spielt die Notiz ihn ab.

Damit neue Aufnahmen von selbst dran sind, etwa die, die dein Handy in einen Ordner auf dem Rechner legt: Wähle ihn unter Einstellungen → Allgemein → „Beobachteter Ordner“. Was beim Einstellen schon darin liegt, bleibt unberührt.

## Löschen und der Papierkorb

„Löschen“ fragt zuerst nach. Die Notiz und das Audio, das Noforgetti selbst aufgenommen hat, kommen in den Papierkorb, wo du sie wiederherstellen kannst. Bei einer transkribierten Datei kommt nur die Notiz hinein, die Datei bleibt, wo sie ist.

Soll der Wortlaut nicht für immer bleiben, stell unter Einstellungen → Aufnahme „Transkripte aufbewahren“ auf 7, 30, 90, 180 oder 365 Tage. Danach löscht Noforgetti Transkript und Audio endgültig. Titel, Zusammenfassung, Aufgaben, deine Notizen und die Beteiligten bleiben. Ein Gespräch ohne Zusammenfassung behält sein Transkript, sonst bliebe nichts davon übrig. Ab Werk steht die Einstellung auf „Immer“.

## Wenn der Notizen-Ordner nicht erreichbar ist

Liegt der Ordner auf einem Laufwerk, das nicht verbunden ist, steht über den Gesprächen „Der Notizen-Ordner ist nicht erreichbar“, dazu der Pfad. Verbinde das Laufwerk und klick auf „Erneut versuchen“, oder wähle „Anderen Ordner wählen…“. Neue Aufnahmen warten bis dahin auf diesem Rechner.
