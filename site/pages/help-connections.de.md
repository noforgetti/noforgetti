---
id: help-connections
slug: hilfe/was-ins-internet-geht
title: Was ins Internet geht
description: Jede Netzwerkverbindung von Noforgetti mit Adresse, Zeitpunkt, Inhalt und Abschaltmöglichkeit. Audio verlässt den Rechner nie.
kind: help
order: 7
updated: 2026-12-30
---

Audio, Transkripte und Notizen bleiben auf deinem Rechner. Die einzige Ausnahme ist der Text einer Notiz, der an den Anbieter für Zusammenfassungen geht, wenn du selbst einen Online-Anbieter wählst. Diese Seite nennt jede Verbindung, die Noforgetti öffnet. Andere gibt es nicht, auch keine Telemetrie und keine Analyse, und niemand zählt deine Nutzer. Dieselbe Liste in Kurzform steht unter Einstellungen → Datenschutz → „Was ins Internet geht“.

Jede Verbindung zeigt dem Server, den sie erreicht, deine IP-Adresse, wie jede Verbindung es tut, und trägt den User-Agent `Noforgetti/<Version>` (bei einem Outlook-Kalender steht der Name eines Browsers dahinter, weil Microsoft andere abweist). Noforgetti nutzt die Proxy-Einstellungen und die Zertifikate des Systems.

## Jede Verbindung

![Die Seite Datenschutz mit der Liste der Verbindungen](/images/app/settings-privacy.png)

*Die Gruppe „Was ins Internet geht“ auf der Seite Datenschutz, mit dem Schalter für den Offline-Modus.*

| Adresse | Wann | Was gesendet wird | Abschalten |
|---|---|---|---|
| `huggingface.co` und die Download-Server, auf die es weiterleitet | Wenn ein Sprachmodell zum ersten Mal gebraucht wird, nach der Wahl eines anderen Modells, für das Modell, das Stimmen wiedererkennt, wenn Sprecher unterschieden werden, und für das eingebaute Modell, wenn du Zusammenfassungen auf deinem Rechner einschaltest | Die Download-Anfrage für die Modelldateien | Offline-Modus, oder den Modell-Ordner kopieren |
| `github.com` und seine Download-Server | Mit der ersten Transkription für das Modell, das Sprecher unterscheidet, und für das Programm, das das eingebaute Zusammenfassungsmodell und Cohere Transcribe 2 ausführt | Die Download-Anfrage | Offline-Modus, oder den Modell-Ordner kopieren |
| `github.com`, mit Beta-Versionen auch `api.github.com` | Einmal täglich und bei „Jetzt prüfen“ unter Einstellungen → Info | Nur die Anfrage | „Nach Updates suchen“ unter Einstellungen → Datenschutz, oder Offline-Modus |
| `license.noforgetti.com` | Nur mit Lizenz, von 45 Tagen vor ihrem Ablaufdatum bis 60 Tage danach: einige Minuten nach dem Start, dann täglich. Die Anfrage lautet `GET /license/latest?id=<Lizenznummer>` | Die Lizenznummer | Offline-Modus |
| `o4512560368779264.ingest.de.sentry.io` (Sentry, EU) | Wenn du im Feedback auf „Senden“ klickst. Ein Absturzbericht geht beim nächsten Start, und nur, wenn „Absturzberichte senden“ an ist | Deine Nachricht, Version, System, Architektur, Sprachmodell und App-Sprache. Auf Wunsch die letzten 300 Zeilen des Protokolls, bereinigt. Beim Absturzbericht: der bereinigte Fehlertext samt Stelle im Programm, dieselben Angaben und die bereinigten Protokollzeilen | Absturzberichte sind standardmäßig aus. Der Offline-Modus stoppt beides |
| `auth.openai.com`, `api.openai.com` | Nur, wenn du „Dein ChatGPT-Abo“ gewählt hast: Anmelden, Modellliste laden, Zusammenfassen, Fragen, Übersetzen, Abmelden | Der Text der Notiz, siehe unten | Unter Einstellungen → Zusammenfassung einen anderen Weg wählen, oder Offline-Modus |
| `api.anthropic.com`, `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` | Nur, wenn du „API-Schlüssel“ und diesen Anbieter gewählt hast | Der Text der Notiz und dein Schlüssel | Genauso |
| Die Adresse, die du für einen eigenen Server einträgst | Nur, wenn du „API-Schlüssel“ mit einem eigenen Server gewählt hast | Der Text der Notiz | Genauso |
| Die Ollama-Adresse, standardmäßig `http://localhost:11434` | Nur mit Ollama | Der Text der Notiz | Genauso |
| Der Server in deinem Kalender-Link, zum Beispiel `calendar.google.com` | Nur, wenn du einen Kalender per Link verbunden hast: beim Start, alle 15 Minuten und wenn eine Aufnahme beginnt | Der Abruf des Links, sonst nichts | „Trennen“ unter Einstellungen → Allgemein, oder Offline-Modus |

Die Kalender, die dein Mac selbst kennt, liest Noforgetti ohne Verbindung ins Internet, auch im Offline-Modus.

Der Text der Notiz besteht bei einer Zusammenfassung oder Übersetzung aus Titel, Datum, Zeiten, deinen eigenen Notizen, dem Transkript, deiner Wortliste, deinem Namen, den Namen der Eingeladenen aus dem Kalender und deiner eigenen Vorlage, wenn du eine benutzt. Bei „Fragen“ gehen von den Notizen, die zu deiner Frage passen, Titel, Datum, Beteiligte (wie im Kalender, auch als E-Mail-Adresse), die Zusammenfassung und Auszüge. Fragst du ein einzelnes Gespräch, geht dessen Text ganz mit, soweit er passt. Für einen neuen Titel enthält eine zweite Anfrage nur die Zusammenfassung. Der API-Schlüssel geht nur an seinen Anbieter und wird verschlüsselt für dein Benutzerkonto gespeichert.

Ein Ollama oder eigener Server auf einem anderen Rechner zählt als online. Ein Ollama-Modell, dessen Name auf „cloud“ endet, auch: Es rechnet bei ollama.com. Einer auf diesem Rechner nicht.

## Was nie ins Internet geht

Audio verlässt deinen Rechner nie. Transkripte und Notizen auch nicht, abgesehen vom Text oben. Aufnehmen, Gespräche erkennen und transkribieren brauchen gar keine Verbindung, sobald das Sprachmodell da ist. Es gibt kein Konto, keine Aktivierung und keine Platzzählung. Eine Lizenz ist eine Datei, die Noforgetti auf deinem Rechner prüft.

## Offline-Modus

Einstellungen → Datenschutz → „Offline-Modus“ sorgt dafür, dass Noforgetti keine einzige Verbindung öffnet. Das stoppt die Suche nach Updates, die Modell-Downloads, die Lizenzverlängerung, den Kalender, Feedback und Absturzberichte sowie jede Zusammenfassung, Antwort und Übersetzung über einen Online-Anbieter. Die Zeilen unter „Was ins Internet geht“ zeigen dann alle „aus“. Aufnahme, Transkription, das eingebaute Modell und Ollama auf deinem eigenen Rechner laufen weiter. Deine IT kann den Offline-Modus per Regel festlegen.

Eine Ausnahme gibt es, und die löst nur du aus: Klickst du auf ein Modell, das noch fehlt, fragt Noforgetti, ob es dafür einmal ins Internet darf. Hat die IT den Offline-Modus festgelegt, entfällt auch das. Modelle kommen dann von einem Stick oder aus einem Ordner, siehe [Komplett offline nutzen](@help-offline).

## Nur auf deinem eigenen Rechner

Drei Dinge horchen auf `127.0.0.1`. Bei der Anmeldung mit ChatGPT wartet Noforgetti bis zu fünf Minuten auf die Antwort des Browsers, auf Port 1455, wenn er frei ist. Das eingebaute Zusammenfassungsmodell und das Sprachmodell Cohere Transcribe 2 laufen als kleine Server auf je einem zufälligen Port, der nur mit einem bei jedem Start neu erzeugten Schlüssel antwortet, und sie enden, wenn sie niemand mehr braucht. Alles bleibt auf dem Rechner. Der Offline-Modus sperrt es nicht. Für KI-Assistenten richtest du unter Einstellungen → KI-Assistenten einen Modus ein, in dem ein Assistent, den du selbst startest, deine Notizen über einen lokalen Kanal liest und nichts ändern kann. Was der Assistent liest, geht an dessen eigenen Anbieter. Noforgetti selbst sendet nichts.

## Links, die im Browser öffnen

Die Kaufseite, das Kundenportal, die Seite eines Anbieters für API-Schlüssel, die Nutzungsseite von ChatGPT, GitHub Discussions für Ideen und die Hilfeseiten öffnen sich in deinem Browser. Das sind keine Verbindungen der App.

## Selbst prüfen

Der Quellcode ist öffentlich, die Adressen oben lassen sich darin finden. Jede Verbindung steht mit Zeit, Server, Pfad und Ergebnis in `logs\connections.log` im Datenordner, und Einstellungen → Datenschutz zeigt die letzten acht. Eine Firewall oder ein Proxy-Protokoll zeigt dieselbe Liste. Von sich aus macht Noforgetti nur die Verbindungen der Tabelle. Welche davon vorkommen, hängt davon ab, was du eingerichtet hast.
