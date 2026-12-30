---
id: help-trouble
slug: hilfe/wenn-etwas-klemmt
title: Wenn etwas klemmt
description: Probleme mit Ursache und Lösung: keine Aufnahme, kein Ton, Modell-Download oder Zusammenfassung fehlgeschlagen, Protokoll, Feedback, Absturz.
kind: help
order: 6
updated: 2026-12-29
---

Such dir dein Problem heraus und probiere die Lösungen in der angegebenen Reihenfolge. Hilft nichts davon, bringen dich Protokoll und Feedback-Formular am Ende zu den Leuten, die es beheben können.

## Aufnahme

### Noforgetti hat mein Gespräch nicht aufgenommen

Geh diese Punkte der Reihe nach durch.

1. Der Modus. Unter Automatik → „Wenn ein Gespräch beginnt“ startet „Nur von Hand“ nichts von selbst.
2. Automatik pausiert. Zeigt das Symbol ein Pause-Zeichen und steht im Menü „Automatik pausiert bis morgen“, wähle „Automatik wieder einschalten“.
3. Die App. Unter „Erkannte Apps“ kann die App ausgeschaltet sein, oder sie steht nicht auf der Liste. Die Liste steht auf der Seite [Aufnehmen](/de/hilfe/aufnehmen/). Für eine App, die nicht darauf steht, nimmst du mit „Aufnehmen“ von Hand auf.
4. Als „nie aufnehmen“ gemerkt. Unter Automatik → „Gemerkte Gespräche“ entfernt „Vergessen“ den Eintrag.
5. Ein Gespräch im Browser. Unter Windows zählt es nur, solange ein Fenstertitel ein Gespräch einer gelisteten App zeigt.
6. Ein zweites Gespräch. Läuft schon eine Aufnahme, startet ein zweites Gespräch nichts. Ein Gespräch, das du von Hand gestoppt hast, startet erst wieder, wenn es geendet hat.
7. Die Länge. Aufnahmen unter 20 Sekunden werden standardmäßig verworfen.

Startet es trotzdem nicht, nimm mit `Strg + Alt + R` von Hand auf.

### Es kommt kein Ton, oder das Mikrofon ist still

In Live erscheint ein gelber Hinweis: „Dein Mikrofon liefert keinen Ton. Seit einer Minute. Ist es stumm geschaltet oder das falsche Gerät gewählt?“ Der Pegel „Ich“ ist gelb umrandet, und die kleine Anzeige sagt „Mikrofon stumm?“. „Gerät wählen“ führt zur Einstellung.

![Die Seite Live mit dem gelben Mikrofonhinweis](/images/app/live-mic-muted.png)

*Der Hinweis in Live, der Pegel „Ich“ ist gelb umrandet.*

Mögliche Ursachen:

- Dein Headset ist stumm geschaltet, oder das Kabel sitzt locker.
- Unter Einstellungen → Aufnahme → „Mikrofon“ ist nicht das richtige Gerät gewählt. „Prüfen“ zeigt beide Pegel, ohne aufzunehmen.
- Windows erlaubt Apps den Zugriff aufs Mikrofon nicht. Dann steht über den Gesprächen „Windows sperrt das Mikrofon für Apps“. „Einstellungen öffnen“ führt zu Einstellungen → Datenschutz und Sicherheit → Mikrofon. Auf dem Mac fragt macOS einmal. Deine Antwort steht in den Systemeinstellungen unter Datenschutz & Sicherheit → Mikrofon. Ohne Zugriff fehlt deine Stimme in der Notiz.

### Von den anderen kommt kein Ton

Ein ähnlicher Hinweis erscheint, wenn die Gegenseite still bleibt. Unter Windows findet Noforgetti das Gerät, auf dem die Gesprächs-App spielt, von selbst. Prüf also zuerst, ob du die anderen überhaupt hörst. Wenn ja, wähle unter „Lautsprecher oder Headset“ das Gerät, auf dem du sie hörst, und prüf es mit „Ton prüfen“. Auf dem Mac sieh in den Systemeinstellungen unter Datenschutz & Sicherheit nach, ob Noforgetti den Systemton aufnehmen darf. Ohne die Erlaubnis liefert macOS Stille, und Noforgetti sagt das im Fenster. Solange steht nur deine Seite in der Notiz.

## Modelle und Zusammenfassungen

### Der Download des Sprachmodells hängt oder schlägt fehl

Über den Gesprächen steht „Das Sprachmodell ließ sich nicht laden“ mit dem Knopf „Erneut laden“. Aufnahmen warten, bis das Modell da ist. Ein Download macht dort weiter, wo er stehen blieb, versucht es von selbst noch einmal und prüft die Datei am Ende. Häufige Ursachen:

- Ein Firmennetz oder Proxy blockiert große Downloads unbekannter Programme, etwa Zscaler. Noforgetti nutzt die Proxy-Einstellungen von Windows, auch PAC-Dateien und die Windows-Anmeldung am Proxy. Lehnt der Proxy trotzdem ab, lade die Dateien mit dem Browser oder auf einem anderen Rechner und lies sie in Noforgetti ein. Die Links und jeder Schritt stehen unter [Komplett offline nutzen](@help-offline). Für viele Rechner geht es einfacher, siehe [Noforgetti im Unternehmen verteilen](/de/verteilen/).
- Der Offline-Modus ist an. Lade das Modell einmal unter Einstellungen → Transkription, Noforgetti fragt dann nach, oder lies es unter Einstellungen → Datenschutz von einem Stick ein.
- Zu wenig freier Speicherplatz. Die Sprachmodelle sind 0,5 bis 2,3 GB groß. Unter Einstellungen → Transkription → „Speicher“ gibt „Ungenutzte löschen“ Platz frei.

### Die Zusammenfassung schlägt fehl

Die Notiz bleibt, wie sie war. Der Hinweis nennt den Grund in einfachen Worten, dazu „Erneut versuchen“ und „Auf diesem Rechner zusammenfassen“. Typische Gründe:

- Es ist noch kein Modell eingerichtet. Wähle eines unter Einstellungen → Zusammenfassung.
- ChatGPT meldet ein Nutzungslimit, oder ein API-Schlüssel stimmt nicht. „Verbindung testen“ prüft ihn.
- Das eingebaute Modell braucht mehr freien Arbeitsspeicher. Schließ ein paar Programme und versuch es noch einmal.
- Ollama läuft unter der angegebenen Adresse nicht. Starte es oder korrigiere die Adresse.
- Der Offline-Modus ist an, während ein Online-Anbieter gewählt ist.

## Notizen und Daten

### Der Notizen-Ordner ist nicht erreichbar

Die Gesprächsliste sagt es und zeigt den Pfad. Verbinde das Laufwerk und klick auf „Erneut versuchen“, oder wähle „Anderen Ordner wählen…“. Die Einzelheiten stehen unter [Gespräche und Notizen](/de/hilfe/notizen-und-verlauf/).

### Meine Einstellungen sind weg

Lässt sich `settings.json` nicht lesen, behält Noforgetti eine Kopie als `settings.json.broken` und startet mit den Standardwerten. Ein Tippfehler in einer von Hand bearbeiteten Datei hält die App also nie vom Start ab. Die Kopie liegt daneben im Datenordner.

### Nach einem Absturz

Hören Noforgetti oder der Rechner mitten in einer Aufnahme auf zu arbeiten, bleibt der bisher aufgenommene Ton erhalten. Beim nächsten Start findet Noforgetti ihn und transkribiert ihn. In den Gesprächen trägt die Zeile die Marke „Wiederhergestellt“, und eine Systemmeldung sagt, dass die Aufnahme wiederhergestellt wurde.

### Wo Fehlerprotokoll und Daten liegen

Einstellungen → Info → Hilfe → „Fehlerprotokoll“ öffnet es. Es ist die Datei `logs\noforgetti.log` im Datenordner, unter Windows `%APPDATA%\Noforgetti`, auf dem Mac `~/Library/Application Support/Noforgetti`. Bei 5 MB beginnt eine neue Datei, eine ältere bleibt erhalten. Das Protokoll enthält keine Transkripte und keine Schlüssel, kann aber Titel von Gesprächen enthalten.

Im Datenordner liegen außerdem `settings.json`, `models`, `recordings` (der aufbewahrte Ton) und, falls du sie nutzt, `templates.json` und `voices.json`. Deine Notizen liegen im Notizen-Ordner, standardmäßig Dokumente\Noforgetti. Eine Lizenz für alle Benutzer eines Rechners liegt unter `C:\ProgramData\Noforgetti`, auf dem Mac unter `/Library/Application Support/Noforgetti`.

### Deinstallieren

Entferne Noforgetti in Windows unter Einstellungen → Apps. Dabei fragt es, ob auch seine Daten gelöscht werden sollen. Auf dem Mac beendest du es über das Menü am Symbol und ziehst es aus dem Ordner „Programme“ in den Papierkorb, seine Daten liegen in `~/Library/Application Support/Noforgetti`. Deine Notizen bleiben immer. Lösche den Notizen-Ordner nur, wenn du die Notizen nicht mehr brauchst.

## Hilfe holen

### Feedback senden

Einstellungen → Info → Hilfe → „Feedback senden“ oder „Feedback senden…“ im Menü am Symbol öffnet das Formular. Wähle „Etwas klemmt“, „Eine Idee“ oder „Lob“. Alles geht direkt an das Projekt, ohne Konto. Version, System, Architektur, Sprachmodell und App-Sprache gehen mit, und das Formular zeigt sie vor dem Senden. Mit einem Häkchen hängst du die letzten 300 Zeilen des Fehlerprotokolls an. Ordner, Benutzer- und Rechnername, E-Mail-Adressen und alles in Anführungszeichen werden vorher entfernt; Titel von Gesprächen können trotzdem darin stehen. Keine Aufnahmen, keine Transkripte. Eine Idee kannst du stattdessen auch öffentlich in GitHub Discussions stellen, dort stimmen andere dafür. Im Offline-Modus lässt sich nichts senden, der Weg zu GitHub bleibt offen.

### Kontakt

Schreib an [hello@noforgetti.com](mailto:hello@noforgetti.com). Nenne, was du gemacht hast, was du erwartet hast, was passiert ist und welche Version du nutzt. Die Version steht ganz oben unter Einstellungen → Info.
