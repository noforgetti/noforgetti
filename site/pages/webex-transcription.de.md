---
id: webex-transcription
slug: webex-transkribieren
title: Webex-Besprechung transkribieren, auch als Teilnehmer
description: Webex-Besprechungen auf deinem Rechner mitschreiben, ohne dass Gastgeber oder Admin die KI freischalten müssen. Kein Bot, kein Upload, kostenlos für dich.
kind: solution
updated: 2026-12-29
---

In Webex entscheidest du als Teilnehmer nicht, ob mitgeschrieben wird. Den KI-Assistenten von Cisco kann die Administration abschalten, und in der Besprechung starten Zusammenfassung und Transkript standardmäßig nur Gastgeber und Co-Gastgeber [2][3]. Noforgetti schreibt Webex-Besprechungen auf deinem eigenen Rechner mit ({{os}}), ganz gleich, wer die Besprechung leitet. Kein Bot tritt bei, der Ton verlässt den Rechner nicht, und es ist kostenlos und Open Source.

## Warum du in Webex nicht immer ein Transkript bekommst

| Was Webex vorgibt | Was das für dich heißt |
|---|---|
| Die IT kann den KI-Assistenten im Control Hub abschalten [2]. | Hat die IT ihn aus, gibt es keine Zusammenfassung, egal wer fragt. |
| In der Besprechung ist die Zusammenfassung standardmäßig aus; starten und stoppen dürfen sie zunächst nur Gastgeber und Co-Gastgeber [3]. | Als Teilnehmer kannst du nur darum bitten. |
| Zusammenfassung und Transkript landen im Konto des Gastgebers [3]. | Bei fremden Besprechungen bekommst du sie nur, wenn der Gastgeber sie teilt oder die Besprechung zu einem Bereich gehört, in dem du bist. |
| Webex nennt Deutsch unter den gesprochenen Sprachen für Transkript und Zusammenfassung [1]; eine Hilfeseite für Admins sagt an einer Stelle noch, Zusammenfassungen gebe es nur auf Englisch [2]. | Ob deine deutsche Besprechung eine deutsche Zusammenfassung bekommt, hängt von der Einrichtung ab. |

## Webex mit Noforgetti mitschreiben

Noforgetti merkt, wenn die Webex-App oder Webex im Browser dein Mikrofon nutzt, und beginnt die Aufnahme. Im Browser zählt ein Gespräch unter Windows nur, solange ein Fenstertitel es zeigt, auf dem Mac immer. Deine Seite und die Gegenseite landen auf zwei getrennten Spuren: deine Beiträge heißen *Ich*, die anderen *Teilnehmer 1*, *Teilnehmer 2* und so weiter. Ein Klick auf einen Namen in der Notiz, und du trägst ein, wer das ist.

Im Standardmodus **Erst fragen** läuft die Aufnahme sofort mit, und eine kleine Karte fragt, ob du sie behalten willst. **Verwerfen** löscht alles bisher Aufgenommene. Soll vor dem Ja gar nichts aufgenommen werden, wähl **Nur von Hand**. Nach dem Auflegen liegt die Notiz mit dem ganzen Transkript bereit, auf Wunsch mit Zusammenfassung, Entscheidungen und Aufgaben. Die Zusammenfassung schreibt das eingebaute Modell auf deinem Rechner, oder ChatGPT oder ein Anbieter deiner Wahl, wenn du das einstellst.

Hast du eine Webex-Aufnahme als Datei, zieh sie ins Fenster. Daraus wird ebenfalls eine Notiz, die Stimmen getrennt. Mehr dazu unter [Audiodatei transkribieren](@transcribe-audio-files).

## Auf dem Firmenrechner

Noforgetti läuft pro Benutzer und braucht keine Adminrechte. Soll die IT es verteilen, Regeln festlegen oder die Sprachmodelle vorab bereitstellen, steht alles Nötige unter [Im Unternehmen verteilen](@deploy). Hilfe per E-Mail und eine Rechnung gibt es mit einem [Support-Paket](@business).

## Sag den anderen Bescheid

In Webex erscheint kein zusätzlicher Teilnehmer, und Webex zeigt nichts an, weil Noforgetti nichts mit Webex zu tun hat. Dass du mitschreibst, erfahren die anderen also nur von dir. Wer in Deutschland ohne Einwilligung aller Beteiligten aufnimmt, macht sich strafbar (§ 201 StGB), und auch viele andere Länder verlangen eine Einwilligung. Die Karte zu Beginn hat den Link **Hinweis für den Chat kopieren** mit einem fertigen Satz für den Webex-Chat. Mehr dazu unter [Gespräche aufnehmen: Was ist erlaubt?](@recording-calls-legal)

## Häufige Fragen

### Brauche ich eine Webex-Lizenz mit KI-Assistent?

Nein. Noforgetti nutzt weder die Aufzeichnung noch den KI-Assistenten von Webex. Es nimmt den Ton auf deinem Rechner auf und funktioniert deshalb mit jedem Konto, mit dem du teilnimmst, auch als Gast.

### Wie gut klappt Deutsch?

Das Standardmodell Parakeet erkennt Deutsch und 24 weitere europäische Sprachen von selbst, auch wenn in einer Besprechung gewechselt wird. Den genauesten Wortlaut schreibt Cohere Transcribe, das den Grafikchip nutzt und 16 GB Arbeitsspeicher braucht.

### Sieht der Gastgeber, dass ich mitschreibe?

Nein. Deshalb sagst du es selbst, bevor du aufnimmst.

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. Webex Help, Languages supported by Cisco AI Assistant. <https://help.webex.com/en-us/article/nhjwwfb/Languages-supported-by-Cisco-AI-Assistant>.
2. Webex Help, Customize Cisco AI Assistant and AI features in Control Hub. <https://help.webex.com/en-us/article/9dofjcb/Customize-Cisco-AI-Assistant-and-AI-features-in-Control-Hub>.
3. Webex-Hilfe, Webex-App: Cisco AI Assistant in Besprechungen. <https://help.webex.com/de-de/article/nyzkuik/Webex-App-%7C-Cisco-AI-Assistant-in-Besprechungen>.
