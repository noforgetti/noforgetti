# Privacy and data protection

[English](#english) | [Deutsch](#deutsch)

> [!IMPORTANT]
> This page describes what Noforgetti does with data. It is not legal advice. Whether you may record a particular call depends on where you and the other participants are, and on your employer's rules. The website has the details for [data protection officers and works councils](https://noforgetti.com/privacy-pack/), [what goes online](https://noforgetti.com/help/what-goes-online/) and [whether recording is allowed](https://noforgetti.com/recording-calls-legal/).

## English

### In short

Noforgetti records and transcribes on your computer. It has no account and no telemetry, and it never uploads audio. On its own it connects to the internet only to download the models it needs (for speech, and for summaries if you switched them on for your computer), to look once a day for a new version (you can switch this off), to read your calendar if you connected it with a link and, with a licence that has an end date, to renew its file. Transcripts leave the computer in one case: you choose an online service for summaries, questions or translations, and then the text of that note goes to the provider you chose. The built-in model and Ollama on your own computer keep everything local, and Offline mode stops every connection.

### What is stored where

On Windows the data folder is `%APPDATA%\Noforgetti`. The notes folder is by default `Documents\Noforgetti`, with the notes in `Meetings\<year-month>`. On a Mac the data folder is `~/Library/Application Support/Noforgetti` and the notes folder `~/Documents/Noforgetti`. If *Documents* is redirected to OneDrive, so is the default notes folder.

| Data | Location | Kept |
|---|---|---|
| Notes: title, date, times, transcript with speakers, and if present the summary, your own notes and who your calendar says was invited | Notes folder | Until you delete them (they go to the recycle bin, on a Mac to the Trash). Noforgetti never deletes a note by itself. If you limit *Keep transcripts*, it removes transcript and audio after that time and keeps the summary (off out of the box). When you remove a large part of one, the version before goes to the bin |
| Recording in progress and kept audio: two tracks per call (`mic.wav`, `system.wav`, packed as FLAC after the note is written). Beside them the call's title and who was invited (`session.json`), your notes while it runs (`notes.txt`) and the words of the transcript with their times (`words.json`) | Data folder, `recordings\<number>\` | For the days set under *Keep audio* (default 30; *Never*, 7, 30, 90 days, *Forever*). *Discard* deletes at once, and so do detected calls under 20 seconds. A recording without a note stays until it gets one or you discard it |
| The words with their times of a file you had transcribed | `words\` | Until its note is deleted |
| Converted copy while a file is transcribed | Data folder, `recordings\import-<number>\` | Deleted after transcription; the original is not touched |
| Settings, including the titles of calls you chose to always or never record, your word list and the notes folder's path | `settings.json` | Until the data folder is deleted |
| How long the speech models take on this computer: numbers only, nothing about the calls | `pace.json` | Until the data folder is deleted |
| API keys and the private links of connected calendars, encrypted for your user account (Windows: DPAPI, Mac: a key in your login keychain) | `secrets.json` | Until you remove the key or disconnect the calendar |
| Text already written while the call runs (only on strong computers that are plugged in) | `ahead.jsonl` next to the recording | Deleted as soon as the note is written |
| From the window of Teams, Zoom and Google Meet while a call is recorded, if *Take names from the call* is on: the names of the people shown, who is speaking and whether you are muted | `window.jsonl` next to the recording | As long as the recording |
| ChatGPT sign-in, only if used: tokens and account email, encrypted in the same way | `chatgpt.json` | Until *Sign out* |
| Voiceprints, only with *Recognise voices* (off by default): of the people you named, and of speakers in new notes who have no name yet | `voices.json` | Until *Forget*; those of recent notes for 90 days at most |
| Your own summary templates | `templates.json` | Until you delete them |
| Licence file (support package or supporter): licence ID, name or company, seats, end date | `license.json` in the data folder, or `C:\ProgramData\Noforgetti\license.json` (Mac: `/Library/Application Support/Noforgetti/license.json`) if IT placed it | Until removed |
| Rules of your organisation | Registry `SOFTWARE\Policies\Noforgetti` or `C:\ProgramData\Noforgetti\policy.json`; on a Mac `/Library/Application Support/Noforgetti/policy.json` | Set by IT |
| Log: messages of the app and the devices, errors, and when a call was noticed in which app and how long a recording ran. Never transcript text, keys or tokens (a call's title can appear in a file name within an error message) | `logs\noforgetti.log` | Rotates at 5 MB, one old file kept |
| Connection log: every connection to another computer with time, server, path and result | `logs\connections.log` | Rotates at 0.5 MB, one old file kept |
| Folder that models came from, for example a USB stick | `models-from.txt` | Until the models are taken over |
| A crash that happened and waits for the next start; when feedback and crash reports went out (so that not too many do) | `error-report.json`, `reports-sent.txt` | Sent or dropped at the next start; the times until the data folder is deleted |
| Which notes still wait for their summary (path and title) | `summaries-waiting.json` | Until the summary is written |
| What you typed in a note that could not be saved in its folder | `unsaved\` | Until you delete it |
| Which files of a watched folder are done (their names), if you set one | `watched.json` | Until the data folder is deleted |
| Your word list while a transcription runs; the sound of *Check sound*; a converted copy while you play a call | Temp folder, `sound-check\`, `playing\` | Deleted right after use, after a crash at the next start |
| Settings, templates or voices that could not be read, kept under another name | `*.broken` | Until you delete them; *Forget* also removes the one with voices |
| Speech models and the built-in summary model, no personal data | `models\` | Until the data folder is deleted |

When a note is ready, a system notification shows its title. Windows and macOS keep it in their own list until you clear it; you can switch notifications off under *Settings → General*.

Voiceprints are 256 numbers computed from a voice. The voice cannot be played back from them, but they identify a person, so they are biometric data under Art. 9 GDPR. They are saved only if you switch on *Recognise voices*, and then also for speakers without a name, so that you can save a voice when you name it. You can delete both kinds under *Settings → Transcription*.

### Permissions on a Mac

macOS asks before Noforgetti may use the microphone and before it may record the sound other programs play. It uses both only while a recording runs or you check the sound in the settings. To notice a call it looks at which programs have a microphone open and what keeps the Mac awake; that needs no permission, and Noforgetti never asks for access to your screen. Only if you switch on *Take names from the call* does it ask for a third permission, which macOS calls *Accessibility*. With it Noforgetti reads the window of Teams, Zoom and Google Meet during a call, and the window titles of call apps to name the note. You can take a permission back at any time in System Settings under *Privacy & Security*.

### Network connections

| When | Where to | What is sent |
|---|---|---|
| A speech model is needed for the first time, after switching it, for the speaker models, and for the built-in summary model once you switch on summaries on your computer | `huggingface.co`, `github.com` and their download servers | The download request |
| Once a day while the update check is on (every half hour while it fails), and with *Check now*; again when an update is installed | `github.com`; with beta versions also `api.github.com` | The request with the user agent `Noforgetti/<version>`, no personal data |
| Only with a licence that has an end date, from 45 days before its end date until 60 days after it | `license.noforgetti.com` | `GET /license/latest?id=<licence ID>`: the licence ID |
| When you click *Send* for feedback; a crash report at the next start, only if you allowed crash reports (off by default) | Sentry, EU (Frankfurt), `ingest.de.sentry.io`, configured not to store IP addresses | Your message, version, system, architecture, speech model and app language; optionally the last 300 log lines, cleaned. A crash report: the cleaned error text and place in the program, the same facts and the cleaned log lines |
| Only if you chose an online way for summaries, questions or translations | `api.openai.com`, `auth.openai.com` (ChatGPT plan); `api.anthropic.com`, `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` (API key); or the address of your own server | The text of the note (title, date, times, your own notes, transcript), your word list, your name, the names of the people your calendar says were invited and your own template if you use one; for *Ask* the title, date, people (as in the calendar, sometimes an email address), summary and matching excerpts of the notes that fit, for a question about a single conversation its text. With an API key, the key to its provider. Signing in with ChatGPT also sends a random ID of this installation |
| Only with Ollama or your own server | The address you set (by default `http://localhost:11434`) | The text of the note |
| Only with a calendar connected by link: at the start, every 15 minutes and when a recording starts | The server in the link you pasted, for example `calendar.google.com` | The request for the link, nothing else. The appointments stay in memory. The calendars a Mac keeps itself are read without any connection, once you allow it |

There is no other connection, no telemetry and no analytics. Every connection shows your IP address to the server it reaches and carries the user agent `Noforgetti/<version>` (for an Outlook calendar followed by the name of a browser, because Microsoft turns away others). Noforgetti uses the proxy and the certificates of the system. Three things listen on `127.0.0.1` only: the browser answer of a ChatGPT sign-in for up to five minutes, and the built-in summary model and the speech model Cohere Transcribe 2 on a random port each with a key made at each start. An Ollama or own server on another computer counts as online, and so do the models that Ollama itself runs in its cloud (their names end in “cloud”).

**Offline mode** (Settings, Privacy, also fixable by rule) stops all connections except to this computer. If you click on a model that is still missing, Noforgetti asks whether it may go online once for it; with a rule even that is closed. Models can also come from a stick or a folder, and there is a package with app and models for computers that never go online ([guide](https://noforgetti.com/help/offline/)).

### Summaries and online services

With the built-in model or Ollama on your own computer, nothing leaves it. With an online way, the text goes to a third party under your own agreement with them (the ChatGPT plan or the API account is yours). For people bound to professional secrecy (for example section 203 of the German Criminal Code) that can be a disclosure to a third party: use the built-in model or Ollama unless your clients agreed. A summary made by a model is marked in the note (footer and the header keys `ai-generated` and `ai-model`) and should be read before it is shared.

### The MCP server

`noforgetti --mcp` lets an AI assistant you run (such as Claude Desktop) search and read your notes through a local channel. It cannot change them. Whatever the assistant reads goes to that assistant's provider; Noforgetti itself sends nothing.

### After-note command

`general.after_note_command` in `settings.json` runs a program of your choice once a note is written, for example to file it. Whatever that program does with the note is outside Noforgetti's control. Titles are given as separate arguments and never go through a shell.

### Who is responsible

Noforgetti's operator is named in the [legal notice](https://noforgetti.com/#imprint). For the notes on your computer, **you** (or your organisation) are the controller: the operator never receives them. The operator receives only what you send (feedback, crash reports), what a licence renewal carries (the licence ID) and what the licence shop collects when you buy.

### Consent and the law

Recording a call without the consent of everyone on it is a criminal offence in Germany (section 201 of the Criminal Code) and restricted in many other countries; in the EU the GDPR also applies to the transcript. Noforgetti helps: in the default mode it records at once and asks whether to keep the recording; if you say no, everything is deleted. The icon and the call card show a running recording, and a ready-made notice for the call chat is one click away. Telling people remains your job.

### For companies

Choose the built-in model or Ollama, or fix `summary.provider` by rule; set a retention period for audio (`recording.keep_audio_days`); keep the notes folder where your retention rules apply; consider Offline mode (`privacy.offline`). The [deployment guide](https://noforgetti.com/deploy/) lists every rule and every address, and the [privacy pack](https://noforgetti.com/privacy-pack/) has templates for the records of processing and the data protection impact assessment.

### Deleting your data

Delete a note in the window (it goes to the recycle bin with the audio Noforgetti recorded for it). To remove everything else, close Noforgetti and delete the data folder; `--uninstall --remove-data` on the command line does it with the program. Signing out of ChatGPT in the app revokes Noforgetti's access at OpenAI; deleting the folder alone does not.

## Deutsch

### Kurz gesagt

Noforgetti nimmt auf deinem Rechner auf und schreibt dort mit. Es gibt kein Konto und keine Telemetrie, und es lädt nie Ton hoch. Von selbst verbindet es sich nur, um die nötigen Modelle zu laden (für die Sprache, und für Zusammenfassungen, wenn du sie auf deinem Rechner eingeschaltet hast), um einmal am Tag nach einer neuen Version zu sehen (abschaltbar), um deinen Kalender zu lesen, wenn du ihn per Link verbunden hast, und, mit einer Lizenz mit Enddatum, um deren Datei zu erneuern. Transkripte verlassen den Rechner in einem Fall: Du wählst einen Online-Dienst für Zusammenfassungen, Fragen oder Übersetzungen, dann geht der Text dieser Notiz an den Anbieter, den du gewählt hast. Mit dem eingebauten Modell oder Ollama auf deinem eigenen Rechner bleibt alles lokal, und der Offline-Modus stoppt jede Verbindung.

### Was wo gespeichert wird

Unter Windows liegt der Datenordner in `%APPDATA%\Noforgetti`. Der Notizordner ist standardmäßig `Documents\Noforgetti`, die Notizen liegen in `Meetings\<Jahr-Monat>`. Auf dem Mac ist der Datenordner `~/Library/Application Support/Noforgetti` und der Notizordner `~/Documents/Noforgetti`. Wird *Dokumente* nach OneDrive umgeleitet, liegt auch der Standard-Notizordner dort.

| Daten | Ort | Aufbewahrung |
|---|---|---|
| Notizen: Titel, Datum, Zeiten, Transkript mit Sprechern und, falls vorhanden, Zusammenfassung, eigene Notizen und wer laut deinem Kalender eingeladen war | Notizordner | Bis du sie löschst (sie landen im Papierkorb). Noforgetti löscht nie von selbst eine Notiz. Begrenzt du *Transkripte aufbewahren*, entfernt es nach dieser Zeit Transkript und Audio und behält die Zusammenfassung (ab Werk aus). Entfernst du einen großen Teil, kommt die Fassung davor in den Papierkorb |
| Laufende Aufnahme und behaltener Ton: zwei Spuren je Gespräch (`mic.wav`, `system.wav`, nach der Notiz als FLAC gepackt). Daneben der Titel und die Eingeladenen (`session.json`), was du währenddessen notierst (`notes.txt`), und die Wörter des Transkripts mit ihren Zeiten (`words.json`) | Datenordner, `recordings\<Nummer>\` | So viele Tage, wie unter *Audio behalten* steht (Standard 30; *Nie*, 7, 30, 90 Tage, *Immer*). *Verwerfen* löscht sofort, ebenso erkannte Gespräche unter 20 Sekunden. Eine Aufnahme ohne Notiz bleibt, bis sie eine bekommt oder du sie verwirfst |
| Die Wörter mit ihren Zeiten aus einer Datei, die du transkribiert hast | `words\` | Bis ihre Notiz gelöscht wird |
| Umgewandelte Kopie, während eine Datei transkribiert wird | Datenordner, `recordings\import-<Nummer>\` | Nach dem Transkribieren gelöscht; das Original bleibt unberührt |
| Einstellungen, auch die Titel von Gesprächen, die du immer oder nie aufnehmen willst, deine Wortliste und der Pfad des Notizordners | `settings.json` | Bis der Datenordner gelöscht wird |
| Wie lange die Sprachmodelle auf diesem Rechner brauchen: nur Zahlen, nichts über die Gespräche | `pace.json` | Bis der Datenordner gelöscht wird |
| API-Schlüssel und die privaten Links verbundener Kalender, für dein Benutzerkonto verschlüsselt (Windows: DPAPI, Mac: ein Schlüssel in deinem Anmelde-Schlüsselbund) | `secrets.json` | Bis du den Schlüssel entfernst oder den Kalender trennst |
| Text, der schon während des Gesprächs entsteht (nur auf starken Rechnern am Netzteil) | `ahead.jsonl` neben der Aufnahme | Gelöscht, sobald die Notiz geschrieben ist |
| Aus dem Fenster von Teams, Zoom und Google Meet, während ein Gespräch aufgenommen wird, wenn *Namen aus dem Gespräch übernehmen* an ist: die Namen der gezeigten Personen, wer gerade spricht und ob du stumm bist | `window.jsonl` neben der Aufnahme | So lange wie die Aufnahme |
| ChatGPT-Anmeldung, nur bei Nutzung: Tokens und E-Mail-Adresse des Kontos, genauso verschlüsselt | `chatgpt.json` | Bis *Abmelden* |
| Stimmprofile, nur mit *Stimmen wiedererkennen* (standardmäßig aus): von Menschen, die du benannt hast, und von Sprechern neuer Notizen, die noch keinen Namen haben | `voices.json` | Bis *Vergessen*; die aus neuen Notizen höchstens 90 Tage |
| Deine eigenen Vorlagen für Zusammenfassungen | `templates.json` | Bis du sie löschst |
| Lizenzdatei (Support-Paket oder Unterstützer): Lizenz-ID, Name oder Firma, Plätze, Ablaufdatum | `license.json` im Datenordner oder `C:\ProgramData\Noforgetti\license.json` (Mac: `/Library/Application Support/Noforgetti/license.json`), wenn die IT sie dort ablegt | Bis zum Entfernen |
| Regeln deiner Organisation | Registry `SOFTWARE\Policies\Noforgetti` oder `C:\ProgramData\Noforgetti\policy.json`, auf dem Mac `/Library/Application Support/Noforgetti/policy.json` | Von der IT gesetzt |
| Protokoll: Meldungen der App und der Geräte, Fehler und wann in welcher App ein Gespräch bemerkt wurde und wie lange eine Aufnahme lief. Nie Transkripttext, Schlüssel oder Tokens (der Titel eines Gesprächs kann in einem Dateinamen in einer Fehlermeldung vorkommen) | `logs\noforgetti.log` | Wechselt bei 5 MB, eine alte Datei bleibt |
| Verbindungsprotokoll: jede Verbindung zu einem anderen Rechner mit Zeit, Server, Pfad und Ergebnis | `logs\connections.log` | Wechselt bei 0,5 MB, eine alte Datei bleibt |
| Ordner, aus dem Modelle kommen, etwa ein USB-Stick | `models-from.txt` | Bis die Modelle übernommen sind |
| Ein Absturz, der auf den nächsten Start wartet; wann Feedback und Absturzberichte rausgingen (damit es nicht zu viele werden) | `error-report.json`, `reports-sent.txt` | Beim nächsten Start gesendet oder verworfen; die Zeiten, bis der Datenordner gelöscht wird |
| Welche Notizen noch auf ihre Zusammenfassung warten (Pfad und Titel) | `summaries-waiting.json` | Bis die Zusammenfassung geschrieben ist |
| Was du in einer Notiz getippt hast, die sich in ihrem Ordner nicht speichern ließ | `unsaved\` | Bis du es löschst |
| Welche Dateien eines beobachteten Ordners erledigt sind (ihre Namen), wenn du einen eingestellt hast | `watched.json` | Bis der Datenordner gelöscht wird |
| Deine Wortliste, während transkribiert wird; der Ton von *Ton prüfen*; eine umgewandelte Kopie, während du ein Gespräch anhörst | Temp-Ordner, `sound-check\`, `playing\` | Gleich nach der Nutzung gelöscht, nach einem Absturz beim nächsten Start |
| Einstellungen, Vorlagen oder Stimmen, die sich nicht lesen ließen, unter anderem Namen aufgehoben | `*.broken` | Bis du sie löschst; *Vergessen* entfernt auch die mit den Stimmen |
| Sprachmodelle und das eingebaute Zusammenfassungsmodell, keine personenbezogenen Daten | `models\` | Bis der Datenordner gelöscht wird |

Ist eine Notiz fertig, zeigt eine Mitteilung des Systems ihren Titel. Windows und macOS behalten sie in ihrer eigenen Liste, bis du sie leerst; abschalten lassen sich Mitteilungen unter *Einstellungen → Allgemein*.

Ein Stimmprofil sind 256 Zahlen, die aus einer Stimme berechnet werden. Die Stimme lässt sich daraus nicht abspielen, aber die Zahlen identifizieren eine Person; es sind also biometrische Daten nach Art. 9 DSGVO. Gespeichert werden sie nur, wenn du *Stimmen wiedererkennen* einschaltest, dann auch von Sprechern ohne Namen, damit du eine Stimme beim Benennen merken kannst. Beides löschst du unter *Einstellungen → Transkription*.

### Berechtigungen auf dem Mac

macOS fragt, bevor Noforgetti das Mikrofon benutzen und den Ton anderer Programme aufnehmen darf. Beides nutzt es nur, solange eine Aufnahme läuft oder du in den Einstellungen den Ton prüfst. Um ein Gespräch zu bemerken, sieht es nach, welche Programme ein Mikrofon geöffnet haben und was den Mac wachhält. Dafür braucht es keine Berechtigung, und Zugriff auf deinen Bildschirm verlangt Noforgetti nie. Nur wenn du *Namen aus dem Gespräch übernehmen* einschaltest, fragt es nach einer dritten Berechtigung, die in macOS *Bedienungshilfen* heißt. Damit liest es während eines Gesprächs das Fenster von Teams, Zoom und Google Meet und die Fenstertitel der Anruf-Apps, um die Notiz zu benennen. Eine Berechtigung nimmst du jederzeit in den Systemeinstellungen unter *Datenschutz & Sicherheit* zurück.

### Netzwerkverbindungen

| Wann | Wohin | Was geht raus |
|---|---|---|
| Ein Sprachmodell wird zum ersten Mal gebraucht, nach dem Wechseln, für die Sprechermodelle und für das eingebaute Zusammenfassungsmodell, sobald du Zusammenfassungen auf deinem Rechner einschaltest | `huggingface.co`, `github.com` und deren Download-Server | Die Download-Anfrage |
| Einmal am Tag, solange die Update-Prüfung an ist (schlägt sie fehl, jede halbe Stunde), und bei *Jetzt prüfen*; erneut, wenn ein Update installiert wird | `github.com`; mit Beta-Versionen auch `api.github.com` | Die Anfrage mit dem User-Agent `Noforgetti/<Version>`, keine personenbezogenen Daten |
| Nur mit einer Lizenz mit Enddatum, von 45 Tagen vor bis 60 Tage nach dem Ablaufdatum | `license.noforgetti.com` | `GET /license/latest?id=<Lizenz-ID>`: die Lizenz-ID |
| Wenn du bei Feedback auf *Senden* klickst; ein Absturzbericht beim nächsten Start, nur wenn du Absturzberichte erlaubt hast (standardmäßig aus) | Sentry, EU (Frankfurt), `ingest.de.sentry.io`, so eingestellt, dass keine IP-Adressen gespeichert werden | Deine Nachricht, Version, System, Architektur, Sprachmodell und App-Sprache; auf Wunsch die letzten 300 Protokollzeilen, bereinigt. Ein Absturzbericht: der bereinigte Fehlertext und die Stelle im Programm, dieselben Angaben und die bereinigten Protokollzeilen |
| Nur wenn du einen Online-Weg für Zusammenfassungen, Fragen oder Übersetzungen gewählt hast | `api.openai.com`, `auth.openai.com` (ChatGPT-Tarif); `api.anthropic.com`, `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` (API-Schlüssel); oder die Adresse deines eigenen Servers | Der Text der Notiz (Titel, Datum, Zeiten, deine eigenen Notizen, Transkript), deine Wortliste, dein Name, die Namen der Eingeladenen aus dem Kalender und deine eigene Vorlage, wenn du eine benutzt; bei *Fragen* Titel, Datum, Beteiligte (wie im Kalender, auch als E-Mail-Adresse), Zusammenfassung und passende Auszüge der Notizen, die passen, bei einer Frage an ein einzelnes Gespräch dessen Text. Mit API-Schlüssel der Schlüssel an seinen Anbieter. Die Anmeldung mit ChatGPT sendet außerdem eine zufällige Kennung dieser Installation |
| Nur mit Ollama oder deinem eigenen Server | Die Adresse, die du einstellst (standardmäßig `http://localhost:11434`) | Der Text der Notiz |
| Nur mit einem per Link verbundenen Kalender: beim Start, alle 15 Minuten und wenn eine Aufnahme beginnt | Der Server in dem Link, den du eingefügt hast, zum Beispiel `calendar.google.com` | Die Anfrage nach dem Link, sonst nichts. Die Termine bleiben im Arbeitsspeicher. Die Kalender, die ein Mac selbst kennt, werden ganz ohne Verbindung gelesen, sobald du es erlaubst |

Weitere Verbindungen gibt es nicht, auch keine Telemetrie und keine Analyse. Jede Verbindung zeigt dem Server deine IP-Adresse und trägt den User-Agent `Noforgetti/<Version>` (bei einem Outlook-Kalender steht der Name eines Browsers dahinter, weil Microsoft andere abweist). Noforgetti nutzt den Proxy und die Zertifikate des Systems. Drei Dinge hören nur auf `127.0.0.1`: die Antwort des Browsers bei einer ChatGPT-Anmeldung, bis zu fünf Minuten, und das eingebaute Zusammenfassungsmodell und das Sprachmodell Cohere Transcribe 2 auf je einem zufälligen Port mit einem bei jedem Start neu erzeugten Schlüssel. Ein Ollama- oder eigener Server auf einem anderen Rechner gilt als online, ebenso die Modelle, die Ollama selbst in seiner Cloud ausführt (ihr Name endet auf „cloud“).

Der **Offline-Modus** (Einstellungen, Datenschutz, auch per Regel festlegbar) stoppt alle Verbindungen außer zu diesem Rechner. Klickst du auf ein Modell, das noch fehlt, fragt Noforgetti, ob es dafür einmal ins Internet darf; mit einer Regel entfällt auch das. Modelle können auch von einem Stick oder aus einem Ordner kommen, und es gibt ein Paket mit App und Modellen für Rechner, die nie online gehen ([Anleitung](https://noforgetti.com/de/hilfe/offline/)).

### Zusammenfassungen und Online-Dienste

Mit dem eingebauten Modell oder Ollama auf deinem eigenen Rechner verlässt nichts den Rechner. Bei einem Online-Weg geht der Text an einen Dritten, auf Grundlage deines eigenen Vertrags mit ihm (der ChatGPT-Tarif oder das API-Konto gehört dir). Für Berufsgeheimnisträger (zum Beispiel § 203 StGB) kann das ein Offenbaren gegenüber Dritten sein: Nimm das eingebaute Modell oder Ollama, es sei denn, deine Mandanten oder Patienten haben zugestimmt. Eine von einem Modell erstellte Zusammenfassung ist in der Notiz gekennzeichnet (Fußzeile und die Kopfzeilen-Schlüssel `ai-generated` und `ai-model`) und sollte gelesen werden, bevor du sie weitergibst.

### Der MCP-Server

`noforgetti --mcp` lässt einen KI-Assistenten, den du selbst startest (etwa Claude Desktop), deine Notizen über einen lokalen Kanal durchsuchen und lesen. Er kann sie nicht ändern. Was der Assistent liest, geht an dessen Anbieter; Noforgetti selbst sendet nichts.

### Befehl nach der Notiz

`general.after_note_command` in der `settings.json` startet ein Programm deiner Wahl, sobald eine Notiz geschrieben ist, etwa um sie abzulegen. Was dieses Programm mit der Notiz macht, liegt außerhalb von Noforgettis Einfluss. Titel werden als einzelne Argumente übergeben und laufen nie durch eine Shell.

### Wer verantwortlich ist

Der Betreiber von Noforgetti steht im [Impressum](https://noforgetti.com/de/#imprint). Für die Notizen auf deinem Rechner bist **du** (oder deine Organisation) der Verantwortliche: Der Betreiber erhält sie nie. Er erhält nur, was du sendest (Feedback, Absturzberichte), was eine Lizenzerneuerung trägt (die Lizenz-ID) und was der Lizenz-Shop beim Kauf erhebt.

### Einwilligung und Recht

Ein Gespräch ohne Einwilligung aller Beteiligten aufzunehmen, ist in Deutschland strafbar (§ 201 StGB) und in vielen anderen Ländern eingeschränkt; in der EU gilt für das Transkript außerdem die DSGVO. Noforgetti hilft dabei: Im Standardmodus nimmt es sofort auf und fragt, ob du die Aufnahme behalten willst; bei Nein wird alles gelöscht. Das Symbol und die Anrufkarte zeigen eine laufende Aufnahme, und ein fertiger Hinweis für den Chat des Gesprächs ist einen Klick entfernt. Den Teilnehmern Bescheid zu sagen, bleibt deine Aufgabe.

### Für Unternehmen

Wähle das eingebaute Modell oder Ollama oder lege `summary.provider` per Regel fest; setze eine Aufbewahrungsdauer für Ton (`recording.keep_audio_days`); lege den Notizordner dorthin, wo deine Löschfristen gelten; erwäge den Offline-Modus (`privacy.offline`). Die [Anleitung zum Verteilen](https://noforgetti.com/de/verteilen/) nennt jede Regel und jede Adresse, die [Datenschutz-Unterlagen](https://noforgetti.com/de/datenschutz-unterlagen/) enthalten Vorlagen für das Verzeichnis der Verarbeitungstätigkeiten und die Datenschutz-Folgenabschätzung.

### Daten löschen

Lösche eine Notiz im Fenster (sie landet mit dem Ton, den Noforgetti dafür aufgenommen hat, im Papierkorb). Um alles andere zu entfernen, beende Noforgetti und lösche den Datenordner; auf der Befehlszeile erledigt `--uninstall --remove-data` das zusammen mit dem Programm. Das Abmelden von ChatGPT in der App widerruft Noforgettis Zugriff bei OpenAI; das Löschen des Ordners allein tut das nicht.
