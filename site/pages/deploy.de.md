---
id: deploy
slug: verteilen
title: Noforgetti im Unternehmen verteilen
description: Regeln für die IT, Lizenz für alle Benutzer eines Rechners, Startwerte, Updates, Offline-Modus und alle Netzwerkadressen von Noforgetti.
kind: business
updated: 2026-12-25
---

Noforgetti läuft unter {{os}}. Es läuft pro Benutzer und braucht weder einen Dienst noch einen Treiber. Diese Seite ist für die IT: wie du es startest und entfernst, die Regeln, mit denen du Einstellungen für alle festlegst, die Lizenzdatei für alle Benutzer eines Rechners, Startwerte, Updates, der Offline-Modus, jede Netzwerkverbindung der App und was die fehlende Code-Signatur bedeutet. Sie beschreibt Noforgetti 0.9 (Stand Dezember 2026).

## Auf einen Blick

| Was | Wo oder wie |
|---|---|
| Systeme | Windows 10 und 11, x64 und ARM64 |
| Hardware | Empfohlen 16 GB Arbeitsspeicher und ein Prozessor mit 8 Threads, mindestens 8 GB und 4 Threads. Beim Transkribieren belegt das Sprachmodell rund 1,5 GB, jedes Modell braucht 1 bis 6 GB Platz. Die App zeigt unter *Einstellungen → Info*, wie gut der Rechner passt |
| Programm | Läuft pro Benutzer in dessen Sitzung. Kein Dienst, kein Treiber, nichts unter `HKLM` geschrieben; die App liest dort nur Regeln |
| Einstellungen | `%APPDATA%\Noforgetti\settings.json` |
| Weitere Daten des Benutzers | `%APPDATA%\Noforgetti`: `secrets.json` (API-Schlüssel), `chatgpt.json`, `voices.json`, `templates.json`, `logs\`, `models\`, `recordings\` |
| Notizen | Der Notizen-Ordner, standardmäßig `Dokumente\Noforgetti`. Darin liegen die Notizen unter `Meetings\<Jahr-Monat>` |
| Rechner-Ordner | `C:\ProgramData\Noforgetti`: `policy.json` (Regeln) und `license.json` (Lizenz für alle Benutzer des Rechners) |
| Regeln | Registry `HKLM\SOFTWARE\Policies\Noforgetti` (für einzelne Benutzer auch `HKCU\SOFTWARE\Policies\Noforgetti`) oder `policy.json` im Rechner-Ordner |
| Autostart | Wert `Noforgetti` unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| Fenster | Das eigene Fenster von Noforgetti. Es braucht kein WebView2 und keine Browser-Komponente |

Für einen Mac nutzt der Code diese Orte: `~/Library/Application Support/Noforgetti` für die Daten, `~/Documents/Noforgetti` für die Notizen und `/Library/Application Support/Noforgetti` für `policy.json` und `license.json`. Regeln aus der Registry gibt es nur unter Windows.

`%APPDATA%` ist der Roaming-Ordner. Bei servergespeicherten Profilen oder umgeleiteten Ordnern nimm `Noforgetti\models` und `Noforgetti\recordings` aus dem Profil heraus: Die Modelle brauchen mehrere Gigabyte.

## Herunterladen

Jede Version liegt bei den [GitHub-Releases](https://github.com/noforgetti/noforgetti/releases/latest). Bevor du eine Datei verteilst, berechne ihren Hash, etwa um ihn in deinem Verteilwerkzeug oder für eine Regel der Anwendungssteuerung festzuhalten:

```powershell
Get-FileHash .\<Datei> -Algorithm SHA256
```

## Start, Autostart und Entfernen

Noforgetti läuft einmal pro Benutzer. Ein zweiter Start, etwa aus dem Startmenü oder per Doppelklick auf eine Datei, übergibt an die laufende Kopie und endet.

Kommandozeile:

- `--tray` startet, ohne das Fenster zu öffnen. Das nutzt der Autostart-Eintrag.
- Dateien als Argument bearbeitet die laufende Kopie: Lizenzdateien (`.nflicense` oder `.json`) werden geladen, Audio- und Videodateien transkribiert.
- `--transcribe <Datei oder Ordner>... --out <Ordner>` transkribiert ohne Fenster und endet dann, für Skripte. [Mehr dazu](@whisper-windows).

Der Autostart ist der Wert `Noforgetti` des Benutzers unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, mit dem Pfad des Programms und `--tray`. Die App setzt ihn, wenn **Beim Anmelden starten** (`general.autostart`) an ist, was standardmäßig der Fall ist, und entfernt ihn, wenn die Einstellung aus ist. Du kannst die Einstellung per Regel festlegen.

Um Noforgetti zu entfernen, startest du es mit `--uninstall --silent`; mit `--remove-data` geht auch `%APPDATA%\Noforgetti`. In dem Ordner liegen Einstellungen, Schlüssel, Protokolle, Modelle, behaltenes Audio und Stimmabdrücke. Die Notizen im Notizen-Ordner bleiben. War ein Benutzer mit ChatGPT angemeldet, bleibt der Zugriff von Noforgetti bei OpenAI nach dem Löschen des Ordners bestehen. Widerrufen wird er nur mit **Abmelden** in der App.

## Intune und andere Werkzeuge

Werkzeuge zur Softwareverteilung und RMM-Werkzeuge können alles ausrollen, was auf dieser Seite eine Datei oder ein Registry-Wert ist:

- die Lizenzdatei: ein Skript in einer Win32-App mit dem Installationsverhalten **System** (siehe nächster Abschnitt)
- die Regeln: Registry-Werte unter `HKLM\SOFTWARE\Policies\Noforgetti` oder `policy.json`, ebenfalls aus einem Skript als **System** oder über Gruppenrichtlinien-Einstellungen (siehe [Regeln für die IT](#regeln-für-die-it))
- Startwerte und ein kopierter Modellordner: Beides liegt im Profil des Benutzers, also läuft das Skript im Kontext des angemeldeten Benutzers. Viele Werkzeuge nennen das „als angemeldeter Benutzer ausführen“.

Erkennungsregeln: die Lizenz mit „Datei `C:\ProgramData\Noforgetti\license.json` ist vorhanden“, die Regeln mit „Registry-Wert ist vorhanden“ unter `HKLM\SOFTWARE\Policies\Noforgetti`.

## Lizenz für alle Benutzer eines Rechners

Die Lizenzdatei zu einem Support-Paket kommt per E-Mail, sobald die Rechnung bezahlt ist. Sie heißt `<Name>.nflicense`. Für alle Benutzer eines Rechners kopierst du sie unter dem Namen `license.json` in den Rechner-Ordner. Dieser Schritt darf als SYSTEM oder Admin laufen:

```powershell
New-Item -ItemType Directory -Force "$env:ProgramData\Noforgetti" | Out-Null
Copy-Item .\Muster.nflicense "$env:ProgramData\Noforgetti\license.json" -Force
```

In Intune packst du die beiden Zeilen als Skript in eine Win32-App mit dem Installationsverhalten **System**, mit der Erkennungsregel „Datei `C:\ProgramData\Noforgetti\license.json` ist vorhanden“.

Dann gilt die Lizenz für alle Benutzer des Rechners. Unter **Einstellungen → Lizenz** steht „Von deiner IT bereitgestellt“, und es gibt keine Knöpfe zum Laden einer anderen Datei oder zum Kaufen. Wer ohne IT arbeitet, lädt eine Datei für sich selbst per Doppelklick auf die `.nflicense`-Datei. Sie wird nach `%APPDATA%\Noforgetti\license.json` kopiert.

Hat ein Benutzer zusätzlich eine eigene Lizenz, prüft Noforgetti beide. Eine gültige Lizenz geht vor einer abgelaufenen. Von zwei gültigen gilt die mit dem späteren Enddatum, bei gleichem Datum die des Benutzers. Dateien mit kaputter oder fremder Signatur ignoriert Noforgetti und vermerkt das im Protokoll. Eine Lizenzdatei hat wenige hundert Byte; Dateien über 64 KB liest Noforgetti nicht.

Um Verlängerungen musst du dich nicht kümmern. Von 45 Tagen vor bis 60 Tage nach dem Enddatum fragt die App einige Minuten nach dem Start und danach einmal am Tag beim Lizenz-Server nach der verlängerten Datei und sendet dabei nur die Lizenz-ID (`GET /license/latest?id=<Lizenz-ID>`). Die neue Datei speichert sie im Profil des Benutzers unter `%APPDATA%\Noforgetti\license.json`. Wegen des späteren Enddatums gilt ab dann diese, und sie zeigt sich weiter als von der IT bereitgestellt. Die Datei in `ProgramData` bleibt, wie sie ist. Du kannst sie durch die neue Datei ersetzen, musst es aber nicht. Das Enddatum in der App liegt 30 Tage nach dem Ende der bezahlten Laufzeit, damit eine verspätete Verlängerung nie als abgelaufen erscheint. Sperrt euer Netz `license.noforgetti.com` oder ist der Offline-Modus an, wird nichts gesperrt; dann legst du die verlängerte Datei selbst ab.

Eine Installation, für die es irgendeine Regel gibt, gilt als von der Organisation verwaltet. Dort fragt Noforgetti nie nach einer Unterstützung. Noforgetti ist Open Source (GPL 3.0) und für jede Organisation kostenlos; die Lizenzdatei eines Support-Pakets ist nur ein Nachweis und schaltet nichts frei.

## Regeln für die IT

Noforgetti hat keine ADMX-Vorlagen. Stattdessen lässt sich jede Einstellung per Regel festlegen, aus der Registry oder aus einer Datei. Eine festgelegte Einstellung zeigt in der App ein Schloss und „Von deiner Organisation festgelegt“, und Benutzer können sie nicht ändern. Die Regeln liegen bei jedem Start über der `settings.json` des Benutzers. Eine von Hand geänderte Datei setzt sie nicht außer Kraft.

Woher die Regeln kommen:

- Registry `HKLM\SOFTWARE\Policies\Noforgetti` für alle auf dem Rechner. Gruppenrichtlinien-Einstellungen, Intune-Skripte oder jedes andere Werkzeug können sie schreiben.
- Registry `HKCU\SOFTWARE\Policies\Noforgetti` für einzelne Benutzer.
- `policy.json` im Rechner-Ordner, `C:\ProgramData\Noforgetti\policy.json`, für Werkzeuge, die Dateien leichter ausrollen als Registry-Werte. Der Ordner und die Datei müssen den Administratoren oder dem System gehören, und Benutzer dürfen dort nur lesen; sonst beachtet Noforgetti die Datei nicht und schreibt das ins Fehlerprotokoll.

Steht dieselbe Einstellung an mehreren Stellen, gilt `HKLM` vor `HKCU`, und die Registry geht vor `policy.json`. Die Regeln werden einmal beim Start gelesen, eine geänderte Regel gilt also beim nächsten Start von Noforgetti.

Jeder Wert heißt nach genau einer Einstellung, als `Gruppe.Einstellung`, etwa `recording.start_mode`. Texte sind `REG_SZ` oder `REG_EXPAND_SZ`. Schalter und Zahlen sind `REG_DWORD`: `1` ist an, `0` ist aus. Eine Liste, etwa `recording.disabled_apps`, ist ein Text, dessen Einträge durch Semikolon getrennt sind. In `policy.json` stehen einfache JSON-Werte: `true`, Zahlen, Texte und Listen. Ein Name für eine ganze Gruppe wie `summary`, ein Name, der keine Einstellung ist, und ein Wert der falschen Art werden ignoriert, und das Protokoll nennt den Namen.

```powershell
# Regeln für alle auf diesem Rechner, als Admin oder SYSTEM ausführen
$key = "HKLM:\SOFTWARE\Policies\Noforgetti"
New-Item -Path $key -Force | Out-Null
New-ItemProperty $key -Name "recording.start_mode" -Value "Manual" -PropertyType String -Force | Out-Null
New-ItemProperty $key -Name "recording.disabled_apps" -Value "WhatsApp;Discord" -PropertyType String -Force | Out-Null
New-ItemProperty $key -Name "privacy.offline" -Value 1 -PropertyType DWord -Force | Out-Null
```

Dasselbe als Datei, `C:\ProgramData\Noforgetti\policy.json`. Schreib sie als UTF-8 ohne Byte-Order-Mark, was die Standardkodierung von Windows PowerShell 5.1 nicht tut:

```json
{
  "recording.start_mode": "Manual",
  "recording.disabled_apps": ["WhatsApp", "Discord"],
  "privacy.offline": true
}
```

Eine Auswahl der Einstellungen, die Firmen oft festlegen, jeweils mit dem Standardwert. Jede andere Einstellung nennt eine Regel auf dieselbe Weise.

| Einstellung | Werte | Standard | Wirkung |
|---|---|---|---|
| `recording.start_mode` | `Ask`, `Always`, `Manual` | `Ask` | `Manual` nimmt nur auf, wenn der Benutzer die Aufnahme startet. `Always` nimmt jedes erkannte Gespräch ohne Frage auf |
| `recording.disabled_apps` | Liste von App-IDs | keine | Apps, deren Gespräche nicht erkannt werden: `Teams`, `GoogleMeet`, `Zoom`, `Webex`, `GoTo`, `Jitsi`, `Whereby`, `3CX`, `PhoneLink`, `WhatsApp`, `Slack`, `RingCentral`, `Dialpad`, `Aircall`, `Swyx`, `Cloudya`, `Jabber`, `Zoiper`, `MicroSIP`, `Linphone`, `Signal`, `Telegram`, `Discord` |
| `recording.keep_audio_days` | `0`, Zahl der Tage, `-1` | `30` | Wie lange das Audio nach dem Schreiben der Notiz bleibt. `0` löscht es sofort, `-1` behält es für immer |
| `recording.minimum_seconds` | Sekunden | `20` | Kürzere Aufnahmen werden ohne Notiz verworfen. `0` behält jede Aufnahme |
| `recording.max_hours` | Stunden | `6` | Eine Aufnahme endet nach dieser Zeit von selbst |
| `recording.hide_in_screen_share` | `0`, `1` | `0` | Verbirgt Karte und kleine Anzeige in Bildschirmfreigaben |
| `recording.read_call_window` | `0`, `1` | `1` | Liest im Teams-Fenster, wer dabei ist, wer spricht und ob der Benutzer stumm ist |
| `transcription.model` | `parakeet`, `cohere`, `canary`, `omnilingual`, `whisper` | `parakeet` | Sprachmodell |
| `transcription.separate_speakers` | `0`, `1` | `1` | Trennt die Stimmen auf der Teilnehmerspur |
| `transcription.remember_voices` | `0`, `1` | `0` | Speichert Stimmabdrücke benannter Personen |
| `transcription.verbatim` | `0`, `1` | `0` | Schreibt auch „äh“ und doppelte Wörter mit (nur `cohere`) |
| `summary.provider` | `local`, `chatgpt`, `api`, `ollama` | nicht eingerichtet | Wer Zusammenfassungen schreibt, *Fragen* beantwortet und übersetzt. `local` ist das eingebaute Modell |
| `summary.api_provider` | `anthropic`, `openrouter`, `openai`, `gemini`, `mistral`, `groq`, `deepseek`, `xai`, `custom` | `anthropic` | Anbieter, wenn `summary.provider` `api` ist. `custom` ist euer eigener OpenAI-kompatibler Server |
| `summary.custom_endpoint`, `summary.ollama_url` | Adresse | leer, `http://localhost:11434` | Euer eigener Server für Zusammenfassungen und die Ollama-Adresse |
| `summary.auto` | `0`, `1` | `0` | Jedes Gespräch ohne Klick zusammenfassen |
| `privacy.offline` | `0`, `1` | `0` | Offline-Modus: keine Verbindung verlässt den Rechner (siehe [Netzwerkverbindungen](#netzwerkverbindungen)) |
| `privacy.crash_reports` | `0`, `1` | `0` | Ob Absturzberichte gesendet werden dürfen |
| `privacy.consent_reminder` | `0`, `1` | `0` | Die Zeile „Wissen alle Bescheid?“ auf der Karte |
| `privacy.consent_notice` | Text | leer | Euer Wortlaut für den Hinweis im Chat. Leer heißt: der Standardtext |
| `updates.auto` | `0`, `1` | `1` | Automatisch nach Updates suchen |
| `updates.beta` | `0`, `1` | `0` | Beta-Versionen erhalten |
| `general.language` | `auto`, `de`, `en` | `auto` | Sprache der App und neuer Notizen |
| `general.name` | Text | leer | Name des Benutzers in der Notiz. Leer heißt „Ich“ |
| `general.notes_folder` | vollständiger Pfad | leer | Notizen-Ordner. Leer heißt `Dokumente\Noforgetti`, und das liegt in OneDrive, wenn *Dokumente* dorthin umgeleitet ist |
| `general.watch_folder` | vollständiger Pfad | leer | Beobachteter Ordner: neue Audiodateien darin werden von selbst transkribiert (was beim Einstellen schon da ist, nicht). Leer heißt aus |
| `general.autostart` | `0`, `1` | `1` | Beim Anmelden starten |

Damit Transkripte auf dem Rechner bleiben, lege `summary.provider` auf `local` fest, oder auf `ollama` zusammen mit einer `summary.ollama_url`, die auf diesen Rechner zeigt. Ein Benutzer kann dann keinen Cloud-Anbieter wählen.

### Startwerte

Willst du Benutzern nur einen Ausgangspunkt geben, den sie ändern dürfen, leg vor dem ersten Start eine `settings.json` in `%APPDATA%\Noforgetti`. Fehlende Einstellungen bekommen ihren Standardwert. Die Datei ist verschachteltes JSON: `{ "recording": { "keep_audio_days": 0 } }` setzt `recording.keep_audio_days`. Was du über die Datei wissen musst:

- Schreib vollständige Pfade. Noforgetti löst keine Variablen wie `%USERPROFILE%` auf, leg die Datei also pro Benutzer mit einem Skript an, das als dieser Benutzer läuft.
- Schreib UTF-8 ohne Byte-Order-Mark. Eine Datei, die sich nicht lesen lässt, bleibt als `settings.json.broken` erhalten, und die App startet mit ihren Standardwerten.
- Leg die Datei ab, solange Noforgetti beendet ist. Die App schreibt die ganze Datei neu, sobald ein Benutzer eine Einstellung ändert.
- Änderungen von Hand gelten beim nächsten Start von Noforgetti.

```powershell
# install.ps1: Startwerte für den angemeldeten Benutzer, falls es noch keine gibt
$dir  = Join-Path $env:APPDATA "Noforgetti"
$file = Join-Path $dir "settings.json"
if (-not (Test-Path $file)) {
    New-Item -ItemType Directory -Force $dir | Out-Null
    $json = @{
        general   = @{ notes_folder = Join-Path $env:USERPROFILE "Noforgetti" }
        recording = @{ keep_audio_days = 0 }
    } | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText($file, $json, (New-Object System.Text.UTF8Encoding $false))
}
```

## Updates

Standardmäßig sucht Noforgetti einmal am Tag bei GitHub nach einer neuen Version, ohne persönliche Daten. Gibt es eine, bieten die Seite **Info** und das Menü am Symbol sie an. Der Benutzer installiert sie mit **Installieren**. Ein Update wird nie während einer Aufnahme installiert, es wartet, bis die Aufnahme fertig ist. Vor der Installation prüft Noforgetti die Signatur des Updates gegen den öffentlichen Schlüssel, der in der App steckt, und verwirft den Download, wenn die Prüfung fehlschlägt.

Willst du Versionen selbst steuern, lege `updates.auto` per Regel auf `0` fest, oder Benutzer entfernen auf der Seite *Info* den Haken bei **Automatisch nach Updates suchen**. **Jetzt prüfen** auf der Seite *Info* funktioniert weiterhin von Hand. Der Offline-Modus stoppt jede Prüfung.

## Netzwerkverbindungen

Im Offline-Modus öffnet Noforgetti keine Verbindung, außer zum Rechner selbst (siehe unten). Sonst laufen alle Verbindungen über HTTPS auf Port 443, außer zu Ollama und zu einem eigenen Server für Zusammenfassungen, die die eingestellte Adresse nutzen. Noforgetti nutzt die Proxy-Einstellungen von Windows, auch den Proxy des Benutzers, PAC-Dateien und WPAD. Verlangt der Proxy die Windows-Anmeldung, gibt Noforgetti sie weiter. Die Zertifikate kommen aus dem Windows-Zertifikatspeicher, die TLS-Prüfung einer Firma funktioniert also wie im Browser. Adressen auf dem Rechner selbst erreicht es direkt. Jede Anfrage trägt den User-Agent `Noforgetti/<Version>`. Es gibt keine Telemetrie und keine Analyse. Absturzberichte gehen nur raus, wenn ein Benutzer sie einschaltet.

| Adresse | Wann | Was gesendet wird | Vermeiden |
|---|---|---|---|
| `huggingface.co` und die Download-Server, auf die es weiterleitet | Wenn ein Sprachmodell zum ersten Mal gebraucht wird, nach dem Wechsel des Sprachmodells, für das Modell, das Stimmen wiedererkennt, und für das eingebaute KI-Modell, sobald ein Benutzer Zusammenfassungen damit einschaltet | Abruf von Modelldateien | Modellordner kopieren (unten) |
| `github.com` und die Download-Server von GitHub | Das Modell, das Sprecher unterscheidet, und mit dem eingebauten KI-Modell oder dem Sprachmodell `cohere` deren Laufzeit | Abruf von Dateien | Modellordner kopieren |
| `github.com` und die Download-Server von GitHub, mit `updates.beta` auch `api.github.com` | Update-Prüfung einmal am Tag und **Jetzt prüfen**; Download beim Installieren eines Updates | Nur der User-Agent | `updates.auto` auf `0` oder Offline-Modus |
| `license.noforgetti.com` | Nur mit einer Lizenz mit Enddatum, von 45 Tagen vor bis 60 Tage nach dem Enddatum: einige Minuten nach dem Start und dann täglich (`GET /license/latest?id=<Lizenz-ID>`) | Die Lizenz-ID | Offline-Modus, oder sperren und verlängerte Dateien selbst ablegen |
| `ingest.de.sentry.io` (Sentry, EU) | Wenn ein Benutzer im Feedback bei einem Problem oder Lob auf **Senden** klickt. Ein Absturzbericht geht beim nächsten Start raus, nur wenn `privacy.crash_reports` an ist | Die Nachricht, dazu Version, System (Windows-Version und Build), Architektur, Sprachmodell und App-Sprache. Bei einem Problem auf Wunsch die letzten 300 Protokollzeilen, bereinigt. Ein Absturzbericht: der bereinigte Fehler, dieselben Angaben und die bereinigten letzten 300 Protokollzeilen | Offline-Modus oder sperren; Absturzberichte sind standardmäßig aus |
| `api.openai.com`, `auth.openai.com` | Nur wenn ein Benutzer ChatGPT für Zusammenfassungen wählt: Zusammenfassen, *Fragen*, Übersetzen, Anmelden, Laden der Modelle | Beim Zusammenfassen der Text der Notiz: Titel, Datum, Uhrzeiten, eigene Notizen des Benutzers und Transkript, dazu die Wortliste | `summary.provider` festlegen oder am Proxy sperren |
| `api.anthropic.com`, `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` | Nur wenn ein Benutzer diesen Anbieter mit einem API-Schlüssel wählt | Wie oben, dazu der API-Schlüssel des Benutzers | `summary.provider` festlegen oder am Proxy sperren |
| Die Ollama-Adresse, standardmäßig `http://localhost:11434`, oder die Adresse eures eigenen Servers | Nur mit diesen Anbietern | Wie oben, an diese Adresse | |
| Der Server im Kalender-Link eines Benutzers, etwa `calendar.google.com` oder `outlook.office365.com` | Nur wenn ein Benutzer seinen Kalender verbindet: beim Start, alle 15 Minuten und bei Aufnahmebeginn | Der Abruf des Links | Am Proxy sperren oder Offline-Modus |

Einen Ollama oder eigenen Server auf einem anderen Rechner behandelt Noforgetti wie einen Cloud-Anbieter. Im Offline-Modus erreicht es nur Adressen auf diesem Rechner.

Auf dem Rechner selbst lauscht Noforgetti nur auf `127.0.0.1`: bis zu fünf Minuten während einer ChatGPT-Anmeldung (Port 1455, wenn er frei ist, sonst ein anderer freier Port) und für das eingebaute KI-Modell und das Sprachmodell Cohere Transcribe auf je einem zufälligen Port, der nur mit einem bei jedem Start neu erzeugten Schlüssel antwortet. Ein zweiter Start von Noforgetti erreicht die laufende Kopie über einen lokalen Kanal, nicht über einen Netzwerkport. Links im Fenster, etwa zur Website, zum Lizenz-Shop, zum Kundenportal oder zur Schlüsselseite eines Anbieters, öffnen sich im Browser und sind keine Verbindungen der App.

### Ohne Zugang zu den Modell-Downloads

Manche Filter wie Zscaler blocken große Downloads unbekannter Programme. Noforgetti sagt das dann. Installiere es auf einem Rechner, auf dem der Download klappt, wähle dort dasselbe Sprachmodell, lade bei Bedarf das eingebaute KI-Modell und kopiere dann `%APPDATA%\Noforgetti\models` an dieselbe Stelle auf die anderen Rechner, während Noforgetti dort beendet ist. Es zählen nur vollständige Dateien, ein halb kopierter Ordner wird also nicht für fertig gehalten. Den Ordner kannst du mit Intune oder jeder anderen Softwareverteilung ausrollen. Kopiere zwischen Rechnern derselben Architektur: Die Sprachmodelle passen auf x64 und ARM64, die Laufzeit des eingebauten KI-Modells (Ordner `models\llm`) nicht.

### Ganz ohne Internet

Schalte den Offline-Modus ein (`privacy.offline`, unter **Einstellungen → Datenschutz**, auch per Regel) und kopiere vorher den Modellordner, denn der Offline-Modus stoppt auch die Modell-Downloads. Aufnahme und Transkription brauchen ohnehin kein Internet. Zusammenfassungen laufen dann mit dem eingebauten Modell oder mit Ollama auf demselben Rechner, oder sie bleiben aus. Ein Server im Netz geht im Offline-Modus nicht. Brauchst du einen, lass den Offline-Modus aus und lege stattdessen Regeln fest: `updates.auto` auf `0`, `privacy.crash_reports` auf `0` und `summary.provider` auf den Server, den du erlaubst.

## Code-Signatur, SmartScreen und Anwendungssteuerung

Das Programm hat noch keine Authenticode-Signatur. Updates tragen die eigene ECDSA-Signatur des Projekts, die die App vor der Installation prüft.

- SmartScreen kann beim ersten Start einer heruntergeladenen Datei vor einem unbekannten Herausgeber warnen. Mit **Weitere Informationen** und dann **Trotzdem ausführen** geht es weiter.
- Die Standardregeln von AppLocker erlauben normalen Benutzern nur Programme unter `%WINDIR%` und `%PROGRAMFILES%`. Eine Installation pro Benutzer liegt im Benutzerprofil, Noforgetti braucht deshalb eine eigene Regel. Eine Herausgeberregel geht ohne Signatur nicht, bleiben Hash-Regel und Pfadregel. Die Hash-Regel ist die sicherere Wahl, aber der Hash ändert sich mit jeder Version: Lege `updates.auto` auf `0` fest und trag mit jeder Version, die du ausrollst, den neuen Hash ein. Eine Pfadregel übersteht Updates, zeigt aber ins Benutzerprofil, in das Benutzer schreiben können, und von Pfadregeln für solche Orte rät Microsoft ab. AppLocker versteht nur seine eigenen Pfadvariablen wie `%OSDRIVE%`, nicht `%LOCALAPPDATA%`.
- App Control for Business (WDAC) und Smart App Control können das Programm ebenfalls blockieren. Für App Control funktioniert eine Hash-Regel wie oben.

## Hilfe

Fragen zur Verteilung: [hello@noforgetti.com](mailto:hello@noforgetti.com). Kauf und Lizenz: [Noforgetti für Firmen](/de/firmen/). Datenschutz und Betriebsrat: [Für Datenschutzbeauftragte und Betriebsräte](/de/datenschutz-unterlagen/).
