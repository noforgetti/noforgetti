---
id: help-summary
slug: hilfe/zusammenfassung-und-fragen
title: Zusammenfassung und Fragen in Noforgetti
description: Wer die Zusammenfassung schreibt, was den Rechner verlässt, Vorlagen, automatische Zusammenfassungen, die KI-Kennzeichnung, Fragen und Übersetzen.
kind: help
order: 4
updated: 2026-12-30
---

Die Transkription läuft immer auf deinem Rechner. Eine Zusammenfassung, eine Übersetzung und eine Antwort bei „Fragen“ sind anders: Sie brauchen ein Sprachmodell, und du entscheidest, wo es läuft. Ohne deine Wahl geht nichts davon ins Internet.

## Wer die Zusammenfassung schreibt

Unter Einstellungen → Zusammenfassung → „Wer zusammenfasst“ gibt es vier Wege. Die Wahl gilt auch für „Fragen“ und „Übersetzen“.

- „Auf diesem Rechner“. Das eingebaute Modell Qwen 3.5 gibt es in zwei Größen: 4B (etwa 3 GB, braucht 8 GB Arbeitsspeicher) und 9B (etwa 5,7 GB, braucht 16 GB und bis zu doppelt so lange, ist aber bei langen Gesprächen genauer). Du lädst es einmal, dazu ein kleines Programm von GitHub, das es ausführt. Mit Grafikchip und auf einem Mac mit Apple-Chip dauert eine Stunde Gespräch etwa 5 bis 20 Minuten, je nach Rechner und Modell. Ohne Grafikchip dauert es deutlich länger.
- „Dein ChatGPT-Abo“. „Weiter mit ChatGPT“ öffnet den Browser, dort meldest du dich bei OpenAI an. Dein Passwort sieht Noforgetti nie. Die Zusammenfassung kostet nichts extra, denn dein Abo zahlt.
- „API-Schlüssel“. Claude, OpenRouter, OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI (Grok) oder ein eigener Server mit der OpenAI-Schnittstelle, etwa LM Studio. Der Schlüssel wird verschlüsselt für dein Benutzerkonto gespeichert. „Verbindung testen“ sendet kein Transkript.
- „Ollama“. Du gibst die Adresse an (standardmäßig `http://localhost:11434`) und ein Modell. Es bleibt lokal, solange Ollama auf diesem Rechner läuft und du kein Cloud-Modell nimmst (deren Namen enden auf „cloud“).

Noforgetti wechselt den Anbieter nie von selbst. Fällt der gewählte aus, siehst du den Grund, die Notiz bleibt unverändert, und du kannst „Erneut versuchen“ oder „Auf diesem Rechner zusammenfassen“ wählen.

## Was deinen Rechner verlässt

| Wahl | Was verlässt den Rechner | Wohin |
|---|---|---|
| Auf diesem Rechner | Nichts | Bleibt hier |
| Dein ChatGPT-Abo | Der Text der Notiz bei jeder Anfrage | OpenAI |
| API-Schlüssel | Derselbe Text | Der gewählte Anbieter |
| Ollama oder eigener Server | Derselbe Text | An diese Adresse. Auf diesem Rechner bleibt er hier, auf einem anderen Rechner zählt es als online |

Der Text besteht aus Titel, Datum, Zeiten, deinen eigenen Notizen, dem Transkript, deiner Wortliste, deinem Namen und den Namen der Eingeladenen aus dem Kalender. Audio geht nirgends hin. Für einen neuen Titel enthält eine zweite Anfrage nur die Zusammenfassung. Alle Adressen stehen unter [Was ins Internet geht](/de/hilfe/was-ins-internet-geht/).

## Vorlagen und automatische Zusammenfassungen

Die Zusammenfassung folgt einer Vorlage. Unter Einstellungen → Zusammenfassung → Vorlagen findest du sieben eingebaute Vorlagen: Standard, Stand-up, Kundengespräch, Bewerbungsgespräch, Einzelgespräch, Workshop und Nachfass-Mail, einen Mailentwurf an die anderen. „Standard“ ist voreingestellt. Sie beginnt mit Kurzfassung, Entscheidungen, Aufgaben und offenen Fragen. Darunter steht unter „Besprochen“, was gesagt wurde, nach Themen geordnet und mit den Zahlen, Namen und Gründen, die man später nachschlagen will. Mit „Neue Vorlage“ baust du eigene, mit dem Feld „Verwenden, wenn der Titel enthält“, zum Beispiel „Kunde, Angebot“. Ein Gespräch bekommt die erste Vorlage, deren Wort im Titel vorkommt, deine eigenen zuerst, sonst die Standardvorlage. In einer Notiz lässt dich „Neu zusammenfassen“ eine andere wählen.

Ob „Jedes Gespräch zusammenfassen“ an ist, entscheidest du beim ersten Start; auf einem Rechner, der stark genug ist, ist der Schalter dort schon an, und die Zusammenfassung entsteht auf dem Rechner. Ist er aus, drückst du in der Notiz „Zusammenfassen“. Schaltest du es ein, während ChatGPT oder ein API-Schlüssel gewählt ist, fragt ein Dialog einmal nach, denn jedes Gespräch geht dann im Hintergrund an diesen Anbieter. „Erlauben“ bestätigt das.

## So sieht die Zusammenfassung in der Notiz aus

Die Zusammenfassung steht oben in der Notiz, über dem Transkript. Als KI-erstellt gekennzeichnet ist sie an drei Stellen: auf der Karte im Fenster, in einer Zeile unter der Zusammenfassung mit Modell, Datum und der Bitte, sie vor dem Weitergeben zu prüfen, und in den Frontmatter-Schlüsseln `ai-generated` und `ai-model`. Fasst du neu zusammen, ersetzt Noforgetti nur diesen Abschnitt. Nennt der Titel nur die App, etwa „Teams-Gespräch“, kann die Zusammenfassung ihn durch einen kurzen Titel ersetzen.

Hinter den Punkten steht, wann es gesagt wurde, zum Beispiel `[02:30]`. Im Fenster ist diese Zeit ein Link: Ein Klick führt zu der Stelle im Transkript und spielt sie ab, solange die Aufnahme noch da ist. Noforgetti prüft jede Zeit am Transkript. Findet es keine Stelle, die zum Punkt passt, lässt es sie weg, und du weißt, wo ein zweiter Blick lohnt. „Zusammenfassung kopieren“ nimmt die Zeiten nicht mit.

Das eingebaute Modell arbeitet in Schritten. Zuerst schreibt es auf, was besprochen wurde. Dann geht es das Gespräch noch einmal Zeile für Zeile durch und sagt zu jeder, was sie ist: eine Zusage, eine Einigung, eine Bitte, ein Tipp oder nur Erzähltes. Aufgaben entstehen nur aus Zusagen und aus dem, was noch jemand tun muss, und sie gehören der Person, die in dieser Zeile spricht. Fehlerfrei ist das nicht, deshalb die Bitte, sie vor dem Weitergeben zu prüfen.

## Fragen

„Fragen“ steht in der Seitenleiste (`Strg + 2`). Tipp eine Frage ein oder klick auf eines der drei Beispiele, zum Beispiel „Was habe ich diese Woche zugesagt?“.

![Fragen mit einer Antwort und ihren Quellen](/images/app/ask.png)

*Eine Antwortkarte mit den Quellen darunter und der Zeile, die sagt, wohin die Frage geht.*

Noforgetti sucht die passenden Notizen auf deinem Rechner anhand von Stichwörtern. An das Modell, das du gewählt hast, gehen von diesen Notizen Titel, Datum, Beteiligte, die Zusammenfassung und passende Auszüge. Die Antwort nennt ihre Quellen als Zeilen mit Notiz und Zeit. Ein Klick öffnet die Notiz an dieser Stelle, „‹ Fragen“ führt zurück.

Geht es dir nur um ein Gespräch, öffne seine Notiz und wähle „Mehr“ → „Dieses Gespräch fragen“. Dann liest das Modell dessen ganzen Text, bei sehr langen Gesprächen die passenden Teile.

Unter jeder Antwort steht „KI-Antwort. Bitte an den Notizen prüfen.“

Ganz unten sagt eine Zeile, wohin die Frage geht: „Antwortet auf diesem Rechner. Nichts geht ins Internet.“ oder der Hinweis, dass Auszüge an OpenAI gehen. Ohne Modell bietet „Fragen“ den Knopf „Einrichten“ an.

## Übersetzen

In einer Notiz bietet „Übersetzen“ 14 Sprachen an, darunter Englisch, Deutsch, Französisch, Spanisch, Italienisch, Polnisch, Türkisch, Ukrainisch, Chinesisch und Japanisch. Das gewählte Modell übersetzt die Zusammenfassung oder die ganze Notiz. Das Ergebnis erscheint im Fenster, als KI-erstellt gekennzeichnet, die Notiz bleibt unverändert.

## Zusammenfassen ohne Internet

Das eingebaute Modell und Ollama auf deinem eigenen Rechner arbeiten ohne Verbindung, sobald sie eingerichtet sind. Der „Offline-Modus“ unter Einstellungen → Datenschutz schaltet die Online-Wege ab, ChatGPT und API-Schlüssel, und sperrt Ollama auf einem anderen Rechner. Die Transkription bleibt davon unberührt.
