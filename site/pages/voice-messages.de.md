---
id: voice-messages
slug: sprachnachricht-transkribieren
title: Sprachnachricht in Text umwandeln am Rechner
description: Sprachnachrichten aus WhatsApp und Telegram am Rechner in Text umwandeln: Datei hineinziehen, lokal transkribieren, nichts wird hochgeladen.
kind: solution
updated: 2026-12-18
---

Um eine Sprachnachricht mit Noforgetti in Text umzuwandeln, holst du die Datei auf deinen Rechner ({{os}}) und ziehst sie ins Noforgetti-Fenster. Es liest WhatsApp-Sprachnachrichten (`.opus`), Sprachnachrichten aus Telegram (`.oga` oder `.ogg`), Sprachmemos vom iPhone (`.m4a`) und die Aufnahmen von Rekorder-Apps auf Android (`.m4a`, `.wav`, `.3gp`, `.amr`). Den Text schreibt ein Sprachmodell auf deinem Rechner. Die Nachricht wird also nirgends hochgeladen, und auch eine Nachricht von fünf Sekunden bekommt ihre eigene Notiz. Für dich ist Noforgetti kostenlos, privat und im Job.

## Schritt 1: Die Datei auf den Rechner holen

Noforgetti arbeitet mit Dateien. In WhatsApp oder auf dein Handy kommt es nicht hinein, die Sprachnachricht muss also zuerst als Datei auf dem Rechner landen. Wie das geht, hängt von App und Handy ab, und Menüs ändern sich mit App-Updates. Das hier sind die üblichen Wege.

### WhatsApp

Halt die Sprachnachricht im Chat gedrückt und such nach **Teilen** (auf dem iPhone steckt das hinter **Weiterleiten**). Schick dir die Datei per Mail, leg sie in OneDrive, Google Drive oder iCloud Drive ab, oder nimm den Weg, auf dem du sonst Fotos auf den Rechner bringst.

Für viele Nachrichten auf einmal exportierst du den Chat: Im Menü des Chats erzeugt **Chat exportieren** mit Medien eine ZIP-Datei, in der die Sprachnachrichten als `.opus`-Dateien liegen. Entpack die ZIP-Datei auf dem Rechner und zieh den Ordner auf Noforgetti.

### Telegram

In Telegram Desktop auf dem Rechner klickst du mit der rechten Maustaste auf die Sprachnachricht und speicherst sie als Datei. Auf dem Handy teilst du sie wie jede andere Datei.

### Sprachmemos vom iPhone

Tipp in der App Sprachmemos auf die Aufnahme, dann auf die drei Punkte und auf **Teilen**. Sichere sie in Dateien (zum Beispiel in iCloud Drive oder OneDrive) oder schick sie per Mail. Sprachmemos sind `.m4a`-Dateien, auch mit der Einstellung „Verlustfrei“.

Mehrspurige Aufnahmen, die neuere iPhone-Pro-Modelle machen können, speichert das iPhone als `.qta`. Dieses Format steht nicht auf der Liste von Noforgetti.

### Rekorder-Apps auf Android

Rekorder-Apps auf Android speichern meist `.m4a` oder `.wav`, ältere Handys `.3gp` oder `.amr`. Teil die Aufnahme aus der App heraus, oder schließ das Handy per USB-Kabel an und kopier die Datei aus dem Ordner mit den Aufnahmen. Aufnahmen in Telefonqualität gehen auch. Je klarer die Aufnahme, desto besser der Text.

## Schritt 2: Die Datei auf Noforgetti ziehen

Öffne das Noforgetti-Fenster über das Symbol neben der Uhr und zieh die Datei hinein. Alternativ klickst du in den Gesprächen auf **Datei transkribieren…**. Mehrere Nachrichten oder der Ordner, in dem sie liegen, gehen genauso. Jede wird nacheinander zu einer eigenen Notiz, und in den Gesprächen siehst du sofort eine Zeile mit dem Fortschritt.

Gespräche, die Noforgetti von selbst aufnimmt, verwirft es standardmäßig, wenn sie kürzer als 20 Sekunden sind (*Einstellungen → Aufnahme → Kurze Aufnahmen verwerfen*). So landet eine Sprachnachricht, die du am Rechner aufnimmst, nicht als Gespräch in der Liste. Für Dateien, die du selbst hinzufügst, gilt diese Grenze nicht, deshalb bekommen auch kurze Nachrichten eine Notiz.

## Was du bekommst

Eine Notiz mit dem Text und einem Zeitstempel an jeder Zeile. Sie heißt wie die Datei, und das ist bei Sprachnachrichten oft eine Folge aus Zahlen und Buchstaben. Benenn die Datei vorher um, oder klick in der Notiz auf den Titel, um ihn zu ändern.

Eine Sprachnachricht hat meist eine Stimme, die als *Teilnehmer* erscheint. Klick auf den Namen und tipp ein, wer das ist. **Transkript kopieren** legt den gesprochenen Text in die Zwischenablage, fertig für eine Antwort, eine Mail oder deine Aufgabenliste.

Die Datei bleibt, wo sie ist, und Noforgetti verändert sie nicht. Die Notiz merkt sich ihren Pfad, damit du die Nachricht von der Notiz aus anhören kannst. **Löschen** in den Gesprächen entfernt nur die Notiz, die Datei bleibt.

## Sprachen

Parakeet, das Standardmodell, kann 25 europäische Sprachen und erkennt die Sprache beim Transkribieren selbst. Für Nachrichten in anderen Sprachen wählst du unter *Einstellungen → Transkription → Sprachmodell* ein anderes Modell:

| Sprache der Nachricht | Modell |
|---|---|
| Deutsch, Englisch, Französisch, Spanisch und weitere europäische Sprachen | Parakeet (Standard) |
| Chinesisch, Japanisch, Koreanisch, Vietnamesisch, Arabisch | Cohere Transcribe (du stellst die Sprache bei *Sprache der Gespräche* ein, braucht 16 GB Arbeitsspeicher) oder Whisper |
| Hindi, Türkisch und viele mehr | Omnilingual (über 1.600 Sprachen) oder Whisper (99 Sprachen) |

Omnilingual schreibt alles klein und ohne Satzzeichen. Whisper ist langsam und kann bei schlechtem Ton Text erfinden.

## Datenschutz

Die Sprachnachricht bleibt auf deinem Rechner. Dort läuft die Spracherkennung, und nichts von der Nachricht geht an Noforgetti oder an jemand anderen. Nur wenn du die Notiz mit ChatGPT oder einem Anbieter per API-Schlüssel zusammenfasst, geht der Text an diesen Anbieter. Das eingebaute Modell und Ollama arbeiten auf dem Rechner.

Die Sprachnachricht eines anderen Menschen enthält seine Worte. Gib den Text nur weiter, wenn die Person damit einverstanden ist.

## Häufige Fragen

### Kann Noforgetti meine WhatsApp-Nachrichten direkt lesen?

Nein. Es liest nur Dateien, die du ihm gibst. Anders ist es bei WhatsApp-Anrufen am Rechner: Die erkennt Noforgetti und nimmt sie auf wie jedes andere Gespräch.

### Warum startete eine Aufnahme, als ich in WhatsApp am Rechner eine Sprachnachricht aufgenommen habe?

WhatsApp nutzt das Mikrofon auch für Sprachnachrichten. Aufnahmen unter 20 Sekunden werden standardmäßig verworfen, und mit **Verwerfen** auf der Karte wirfst du jeden längeren Fehlstart weg. Unter *Automatik → Erkannte Apps* lässt sich außerdem jede App einzeln abschalten.

### Geht das offline?

Ja, sobald das Sprachmodell geladen ist (bei Parakeet etwa 670 MB).

### Was kostet das?

Für dich nichts, privat und im Job in Organisationen mit weniger als 250 Personen. Organisationen ab 250 Personen, Organisationen, die Noforgetti an ihre Leute verteilen, und Selbstständige zahlen 39 € pro Person und Jahr (Business). Mehr dazu unter [Noforgetti für Firmen](/de/firmen/).

### Läuft es auf dem Handy?

Nein, eine App fürs Handy gibt es nicht. Noforgetti läuft unter {{os}}.

## Download

Lade Noforgetti aus der [neuesten Version](https://github.com/noforgetti/noforgetti/releases/latest) herunter und folge der [Hilfe](/de/hilfe/). Mehr zu Formaten, Dauer und Grenzen: [Audiodatei offline transkribieren](/de/audiodatei-transkribieren/).
