# Privacy and data protection

[English](#english) | [Deutsch](#deutsch)

> [!IMPORTANT]
> This page describes what Noforgetti does with data. It is not legal advice. Whether you may record a particular call depends on where you and the other participants are, and on your employer's rules.

## English

### In short

Noforgetti records and transcribes on your PC. It has no server, no account and no telemetry. It never uploads audio or settings. On its own it connects to the internet for two things only: downloading the speech model once, and checking GitHub for a new version (which you can switch off). The main window is served from inside the exe and loads nothing from the internet. Transcripts leave the PC in one case only: if you use [summaries](#summaries) with ChatGPT or an API-key provider, the transcript of each meeting you summarise is sent to OpenAI or to that provider. Audio never leaves the PC. With Ollama, the default provider, or your own server on this PC, summaries are written on your PC. If you configure an [after-note command](#after-note-command), that command is yours and may do more.

### What is stored where

| Data | Location | Contains |
|---|---|---|
| Notes | Your transcript folder, `Meetings\<yyyy-MM>\` by default | Meeting title, date, times, the transcript with speaker labels, and the summary if you created one |
| Recordings in progress | `<transcript folder>\Audio` once *keep audio* has been switched on in the settings, otherwise `%APPDATA%\Noforgetti\recordings` | Two WAV files per meeting (`…_system.wav`, `…_mic.wav`); file names start with date, time and title |
| Kept audio (optional) | Same folder as above | Mono AAC `.m4a` files, or `*.kept.wav` if compression failed |
| Temporary audio | `%TEMP%\ms-*.wav` | 16 kHz copies of each track while it is being transcribed |
| Settings | `%APPDATA%\Noforgetti\config.json` | Folder paths, device names, engine, your consent sentence, the titles of meetings you chose to always or never record, summary settings (provider, models, your own server's address) and, if you entered them, API keys, one per provider, each encrypted with DPAPI |
| ChatGPT sign-in | `%APPDATA%\Noforgetti\chatgpt.json`, created only when you start a ChatGPT sign-in | A random ID for this PC and the client ID OpenAI issued to Noforgetti on this PC. The access and refresh tokens and the account's email address are encrypted together with DPAPI for the current Windows user. No password. |
| Logs | `%APPDATA%\Noforgetti\logs\` | Meeting titles, file paths (which include your Windows user name), device names, which provider and model summarised which note, errors. No transcript or summary text, no API key, no sign-in tokens. |
| Window working data | `%LOCALAPPDATA%\Noforgetti\WebView2\` | Working files of the WebView2 (Edge) engine that shows the main window and notes, such as its cache. Noforgetti keeps no settings or notes there. Not removed by the uninstaller |
| Speech models | `%APPDATA%\Noforgetti\models\` | Downloaded model files, no personal data |
| Diagnostics report | `%TEMP%\noforgetti-selftest.txt`, `%TEMP%\noforgetti-selftest\` | Only when you run `--selftest` or `--transcribe`. `--transcribe` includes the transcript of the file you passed. |
| Update downloads | `%TEMP%\Noforgetti-update-<version>\` | The new `Noforgetti.exe`; removed at the next start |
| Program | `%LOCALAPPDATA%\Programs\Noforgetti\`, Start menu shortcut, `HKCU\…\Run` and `HKCU\…\Uninstall\Noforgetti` registry entries | No personal data |

Noforgetti reads window captions: of the meeting app that uses the microphone, to name the note, and of browser windows while a browser uses the microphone, to tell a meeting from dictation. It does not read chats, participant lists, calendars, page contents or anything inside the meeting app.

### Network connections

| When | Host | Purpose |
|---|---|---|
| First start, or after picking another model, until the model is complete | `huggingface.co` (and the download servers it redirects to); for Omnilingual `github.com` (release download of `k2-fsa/sherpa-onnx`) | The model files. Parakeet, Cohere Transcribe, Canary and SenseVoice come from fixed commits of the repositories `csukuangfj/…`, `csukuangfj2/…` and `fussraider/…`; Omnilingual is an archive whose files are checked against fixed SHA-256 hashes; Whisper models come through Whisper.net from `sandrohanea/whisper.net` |
| Same, for Parakeet, Cohere Transcribe and Canary | `github.com` (and GitHub's download servers) | `silero_vad.onnx` from the sherpa-onnx releases, once |
| 30 s after start and every 24 h, if *Check for updates automatically* is on, or when you click *Check now* on the About page | `github.com` (and GitHub's download servers) | Reads `latest.json` from the latest Noforgetti release |
| Only when you install an update | `github.com` (and GitHub's download servers) | The new `Noforgetti.exe` and its signature |
| Only when you summarise with Ollama, or click *Test connection* | The Ollama address, `http://localhost:11434` (this PC) by default | Summary: the note without its frontmatter. Test: lists the installed models, no transcript |
| Only when you summarise with Claude, or click *Test connection* | Anthropic's API (`api.anthropic.com`) | Summary: the note without its frontmatter, that is title, date, times and transcript. Test: checks the key and the model name, no transcript |
| Only when you summarise with another API-key provider, click *Test connection*, or Noforgetti loads that provider's model list (after you save a key or an address, choose the provider, or open the window with it selected) | The provider you chose: `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com` (Google Gemini), `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai`, or the address of your own server | Summary: the note without its frontmatter, that is title, date, times and transcript. Model list and test: your key, no transcript. Requests to OpenRouter also carry `HTTP-Referer: https://noforgetti.com/` and `X-OpenRouter-Title: Noforgetti`, which name the app, not you |
| Only when you sign in or out with ChatGPT, and when a ChatGPT request needs a fresh token | `auth.openai.com`, and OpenAI's sign-in pages in your browser | Sign-in (OAuth with PKCE, the browser returns to `127.0.0.1` on this PC), token refresh, and revocation when you sign out. Sends the random ID for this PC, no transcript |
| Only when you summarise with ChatGPT, click *Test connection*, or the Summary page loads your plan's models | OpenAI's API (`api.openai.com`) | Summary: the note without its frontmatter, that is title, date, times and transcript, sent to the Responses API with `store: false`. Model list and test: no transcript |
| Only when you click *Send* in *Send feedback*, or *Send report* on an error card | Sentry (`ingest.de.sentry.io`, EU) | Your message and the facts shown before sending, or the cleaned error report; see [Feedback](#feedback) below |
| Only when you click *Project website*, *Website*, *Support*, *Manage usage* or *Get key* | `github.com`, `noforgetti.com`, `chatgpt.com` or the provider's key page, in your browser | Opens the project page, the publisher's website, your ChatGPT usage page or the page where you create an API key |

These are ordinary HTTPS requests, except those to Ollama and your own server, which use the address you set (for Ollama plain HTTP on this PC by default). During a ChatGPT sign-in Noforgetti also listens on `127.0.0.1` (port 1455 if it is free) for up to 5 minutes to receive the browser's redirect; nothing outside the PC can connect to it. The update check sends the user agent `Noforgetti/<version>` and nothing else about you. Like any web request, GitHub, Hugging Face and the summary provider you use see your IP address; their own privacy policies apply. There is no analytics and no crash reporting. The only identifier is the random ID for this PC in `chatgpt.json`. It is created when you start a ChatGPT sign-in and sent only to OpenAI; if you never use ChatGPT, it does not exist.

### Summaries

Summaries are off until you switch on *Summarise every meeting automatically* or click *Summarise* in the history.

- **Ollama** (the default provider): Noforgetti sends the note to the Ollama server at `Summary.OllamaEndpoint`. With the default `http://localhost:11434` that server runs on your PC and nothing leaves it. If you point the address at another machine, the transcript goes to that machine.
- **ChatGPT**: for each meeting you summarise, the note without its frontmatter (title, date, times and transcript) is sent to OpenAI's Responses API, paid from your ChatGPT plan, with `store: false`. OpenAI's own terms and privacy policy apply. Automatic summaries with ChatGPT run only after you clicked **Allow** once (`Summary.ChatGptBackgroundConsent`), because OpenAI requires express consent for background use; without it they are skipped. Choose ChatGPT only when everyone in the meeting agrees and your organisation allows it.
- **ChatGPT sign-in**: you sign in on OpenAI's pages in your browser, so Noforgetti never sees your password. Noforgetti keeps the tokens and the account's email address in `chatgpt.json`, encrypted with Windows DPAPI for the current Windows user, refreshes the tokens when needed and never logs them. **Sign out** on the Summary page revokes the access at OpenAI and deletes the tokens, the email address and the client ID here. If OpenAI cannot be reached, the sign-in is deleted here only, and Noforgetti tells you to disconnect it in your ChatGPT settings.
- **With an API key** (Claude, OpenRouter, OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI): for each meeting you summarise, automatically or by hand, the note without its frontmatter (title, date, times and transcript) is sent to the provider you chose, and only to that one. Its own terms and privacy policy apply. Choose a cloud provider only when everyone in the meeting agrees and your organisation allows it. OpenRouter passes the request on to the company that runs the model.
- **Your own server** (OpenAI-compatible, e.g. LM Studio): the note goes to the address you set in `Summary.CustomEndpoint`. With an address on this PC, such as `http://localhost:1234/v1`, nothing leaves it. If you point the address at another machine, the transcript goes to that machine.
- **API keys**: entered on the Summary page and stored in `config.json`, the Claude key as `Summary.ClaudeApiKeyProtected`, the others per provider in `Summary.ApiKeysProtected`, each encrypted with Windows DPAPI for the current Windows user. Only that user can decrypt them, so a copied `config.json` or backup does not reveal them. A key is sent only to its own provider, never shown again in the window, and never appears in the log. Without a stored Claude key, Noforgetti uses `ANTHROPIC_API_KEY` or an `ant auth login` sign-in.
- **Test connection** sends no transcript.
- The summary is written into the note itself. Noforgetti keeps no other copy.

### Feedback

Only when you send it yourself, from **Send feedback** in the window or the tray menu:

- **A problem or praise** goes to us through [Sentry](https://sentry.io) (hosted in the EU). It contains your message, the email address if you entered one, and the facts the window shows before you send: Noforgetti version, Windows version and build, architecture, speech model and app language, plus the operating system and .NET version. No name, no computer name, no installation ID, no IP address (Sentry is set not to store it), no recordings, no transcripts. The last 300 lines of the log go along only if you switch that on; they can contain meeting titles.
- **An idea** opens GitHub Discussions in your browser; what you post there is public and follows GitHub's privacy policy.
- **Support** (About page) opens the project website in your browser. If you pay there, that happens on Stripe's page and follows Stripe's privacy policy; Noforgetti itself sends nothing.

- **An error report**: when Noforgetti crashes, or a recording or transcription fails, a small card asks **Send an error report?** Only if you click **Send report** does it go to us the same way, with the error type, the technical stack trace and the last lines of the log. Before that, Noforgetti removes your user folder, user and computer name, email addresses, everything in quotes (that is how the log names meetings) and the file names in paths. Without a click nothing is sent, and the question does not come back for the same error.

Noforgetti starts the feedback connection only at the moment you click **Send** and closes it afterwards. There are no automatic crash reports and no usage statistics.

### Who is responsible

For feedback and error reports, and for the project website, the developer named in the [legal notice](https://noforgetti.com/#imprint) is responsible (the controller under the GDPR). Questions about your data: open a [private security advisory](https://github.com/noforgetti/noforgetti/security/advisories/new) or use the contact in the imprint.

### After-note command

`Notes.AfterNoteCommand` is empty by default. If you set it, Noforgetti runs that command after each note and passes it the note's path, title and date. What the command does with the note, for example sending it to a cloud LLM for a summary or copying it to SharePoint, is up to you and outside what this page describes. Of the two [example summary scripts](../examples/README.md), `summarize-with-ollama.ps1` stays on the PC, while `summarize-with-claude.ps1` sends the whole transcript to Anthropic. Check that your choice fits your data protection rules before you set it up.

To run fully offline: switch off automatic update checks, copy the model files into `%APPDATA%\Noforgetti\models\` yourself (see [Troubleshooting and FAQ](GUIDE.md#troubleshooting-and-faq)), and leave summaries off or use Ollama on this PC.

### How long data is kept

| Data | Retention |
|---|---|
| WAV recordings | Deleted as soon as the note is written, or at once when you choose *Don't record* on the card or the pill. If the app crashes first, they are transcribed and deleted at the next start. |
| Kept audio | Deleted after `Recording.DeleteAudioAfterDays` days (default 30, `0` = never), checked at every start and after every note |
| Recordings shorter than `Recording.MinimumMeetingSeconds` (default 30 s) | Deleted right away, no note |
| Notes | Never deleted by Noforgetti. They are yours to manage. |
| Logs | 14 days |
| Temporary audio | Deleted after transcription |
| Models, settings | Until you uninstall and choose to delete settings, logs and models. Models you no longer use can be removed earlier with *Delete unused* on the Speech recognition page |
| Remembered meetings (titles) | Until you click *Reset* next to *Remembered meetings* on the Recording page |
| Window working data | Until you delete `%LOCALAPPDATA%\Noforgetti\WebView2` by hand |
| ChatGPT sign-in | Until you click *Sign out* (the random ID for this PC stays), or until you uninstall and choose to delete settings, logs and speech models; the uninstaller then signs out first. An uninstall that keeps the data keeps the sign-in too, for a later reinstall |

### Consent and the law

- **Germany:** recording the privately spoken word of others without their consent is a criminal offence under [§ 201 StGB](https://www.gesetze-im-internet.de/stgb/__201.html) (*Verletzung der Vertraulichkeit des Wortes*). Get everyone's consent before you record.
- **EU, GDPR:** recordings and transcripts of identifiable people are personal data. You need a legal basis ([Art. 6](https://eur-lex.europa.eu/eli/reg/2016/679/oj)), must inform the people concerned (Art. 13), keep the data no longer than necessary (Art. 5(1)(e)) and delete it on request (Art. 17). For systematic recording at work, a data protection impact assessment (Art. 35) may be required.
- **Works councils:** in Germany, introducing a tool that can monitor employees' behaviour or performance is usually subject to co-determination ([§ 87 (1) no. 6 BetrVG](https://www.gesetze-im-internet.de/betrvg/__87.html)).
- **Elsewhere:** rules differ. Some places allow recording with the consent of one party, others need everyone's. Check before you record people in other countries.

Noforgetti helps you ask: the card that appears when a call starts has a link that copies a ready-made sentence for the meeting chat, and so does **Copy consent notice for the chat** in the tray menu. Without a card, a short notice reminds you when recording starts. You can reword the sentence on the Privacy page. If someone objects, **Don't record** on the card, or discard on the pill, deletes the recording at once, even late in the call.

### Recommendations for company use

- Write down when Noforgetti may be used, and involve your data protection officer and, in Germany, the works council before rolling it out.
- Inform participants in every meeting, ideally in writing in the meeting chat, and stop recording if anyone objects.
- Leave *keep audio* off, or keep the retention short. A transcript is usually enough.
- Decide whether summaries with ChatGPT or an API-key provider are allowed, and which providers. If transcripts must not leave the company, tell users to keep the provider on Ollama or a company-run OpenAI-compatible server; Noforgetti has no setting that locks the provider.
- Consider *Only when I start it* as the start mode if recordings should be the exception (`Recording.StartMode` in a pre-seeded `config.json`).
- Put the transcript folder on an encrypted disk (BitLocker) with access limited to the user. Think twice before pointing it at a synced or shared folder; the sync service will then hold copies.
- Check customer contracts and NDAs; some forbid recording.
- If you manage versions centrally, set `Updates.CheckAutomatically` to `false` and distribute releases with `--install --silent` (see [Mass deployment](GUIDE.md#mass-deployment)).
- Remember that logs contain meeting titles. Remove them before sharing logs in bug reports.

### Deleting your data

- Delete notes and audio from your transcript folder like any other files. *Delete* in the history moves a note and its audio files to the Recycle Bin; empty the Recycle Bin to remove them for good.
- To end the ChatGPT sign-in without uninstalling, click *Sign out* on the Summary page; it revokes the access at OpenAI. Deleting `chatgpt.json` by hand does not.
- Uninstall and switch on *Also delete settings, logs and speech models* to remove `%APPDATA%\Noforgetti` completely (including the default recordings folder, the encrypted API keys, the remembered meetings and the ChatGPT sign-in). If you are signed in with ChatGPT, the uninstaller signs out first and so revokes the access at OpenAI, waiting up to 20 seconds. If OpenAI cannot be reached, the sign-in is deleted anyway; disconnect Noforgetti in your ChatGPT settings to be sure. The window's working data in `%LOCALAPPDATA%\Noforgetti\WebView2` stays; delete that folder by hand.
- Without the installer: quit Noforgetti and delete `%APPDATA%\Noforgetti`, `%LOCALAPPDATA%\Noforgetti` and the exe.
- API keys you no longer want stored can be revoked at the provider; that also makes the copy in `config.json` useless.

---

## Deutsch

> [!IMPORTANT]
> Diese Seite beschreibt, was Noforgetti mit Daten macht. Sie ist keine Rechtsberatung. Ob du ein bestimmtes Gespräch aufnehmen darfst, hängt davon ab, wo du und die anderen Beteiligten seid, und von den Regeln deines Arbeitgebers.

### Kurz gesagt

Noforgetti nimmt auf deinem PC auf und transkribiert dort. Es gibt keinen Server, kein Konto und keine Telemetrie. Audio und Einstellungen werden nie hochgeladen. Von sich aus geht Noforgetti nur für zwei Dinge ins Internet: den einmaligen Download des Sprachmodells und die Frage an GitHub, ob es eine neue Version gibt (abschaltbar). Das Hauptfenster kommt aus der EXE selbst und lädt nichts aus dem Internet. Transkripte verlassen den PC nur in einem Fall: Nutzt du [Zusammenfassungen](#zusammenfassungen) mit ChatGPT oder einem Anbieter per API-Schlüssel, geht das Transkript jedes zusammengefassten Meetings an OpenAI bzw. an diesen Anbieter. Audio verlässt den PC nie. Mit Ollama, dem Standard, oder einem eigenen Server auf diesem PC entsteht die Zusammenfassung auf deinem PC. Richtest du einen [Befehl nach der Notiz](#befehl-nach-der-notiz) ein, ist das dein eigener Befehl, und der kann mehr tun.

### Was wo gespeichert wird

| Daten | Ort | Inhalt |
|---|---|---|
| Notizen | Dein Transkript-Ordner, standardmäßig `Meetings\<yyyy-MM>\` | Titel, Datum, Uhrzeiten, das Transkript mit Sprecherbezeichnungen und gegebenenfalls die Zusammenfassung |
| Laufende Aufnahmen | `<Transkript-Ordner>\Audio`, sobald *Audio behalten* in den Einstellungen eingeschaltet wurde, sonst `%APPDATA%\Noforgetti\recordings` | Zwei WAV-Dateien pro Meeting (`…_system.wav`, `…_mic.wav`). Die Dateinamen beginnen mit Datum, Uhrzeit und Titel. |
| Behaltenes Audio (optional) | Wie oben | Mono-AAC als `.m4a`, oder `*.kept.wav`, falls die Komprimierung scheiterte |
| Temporäres Audio | `%TEMP%\ms-*.wav` | 16-kHz-Kopien der Spuren, solange sie transkribiert werden |
| Einstellungen | `%APPDATA%\Noforgetti\config.json` | Ordnerpfade, Gerätenamen, Modell, dein Satz für den Chat, die Titel der Meetings, die du immer oder nie aufnehmen lässt, die Einstellungen für Zusammenfassungen (Anbieter, Modelle, Adresse deines eigenen Servers) und, falls eingetragen, die API-Schlüssel, je Anbieter einer und jeweils per DPAPI verschlüsselt |
| ChatGPT-Anmeldung | `%APPDATA%\Noforgetti\chatgpt.json`, angelegt erst beim Start einer Anmeldung mit ChatGPT | Eine zufällige Kennung für diesen PC und die Client-ID, die OpenAI Noforgetti auf diesem PC zugeteilt hat. Access- und Refresh-Token und die E-Mail-Adresse des Kontos sind gemeinsam per DPAPI für den angemeldeten Windows-Benutzer verschlüsselt. Kein Passwort. |
| Protokolle | `%APPDATA%\Noforgetti\logs\` | Meeting-Titel, Dateipfade (darin dein Windows-Benutzername), Gerätenamen, welcher Anbieter mit welchem Modell welche Notiz zusammengefasst hat, Fehler. Kein Text aus Transkript oder Zusammenfassung, kein API-Schlüssel, keine Anmelde-Tokens. |
| Arbeitsdaten des Fensters | `%LOCALAPPDATA%\Noforgetti\WebView2\` | Arbeitsdateien der WebView2-Engine (Edge), die das Hauptfenster und die Notizen anzeigt, etwa ihr Cache. Einstellungen oder Notizen legt Noforgetti dort nicht ab. Die Deinstallation entfernt den Ordner nicht |
| Sprachmodelle | `%APPDATA%\Noforgetti\models\` | Geladene Modelldateien, keine persönlichen Daten |
| Diagnosebericht | `%TEMP%\noforgetti-selftest.txt`, `%TEMP%\noforgetti-selftest\` | Nur wenn du `--selftest` oder `--transcribe` startest. Bei `--transcribe` steht das Transkript der übergebenen Datei darin. |
| Update-Downloads | `%TEMP%\Noforgetti-update-<Version>\` | Die neue `Noforgetti.exe`, wird beim nächsten Start entfernt |
| Programm | `%LOCALAPPDATA%\Programs\Noforgetti\`, Verknüpfung im Startmenü, Registry-Einträge unter `HKCU\…\Run` und `HKCU\…\Uninstall\Noforgetti` | Keine persönlichen Daten |

Noforgetti liest Fenstertitel: die der Meeting-App, die das Mikrofon nutzt, für den Namen der Notiz, und die von Browserfenstern, solange ein Browser das Mikrofon nutzt, um ein Meeting vom Diktieren zu unterscheiden. Chats, Teilnehmerlisten, Kalender, Seiteninhalte oder andere Inhalte der Meeting-App liest es nicht.

### Netzwerkverbindungen

| Wann | Ziel | Zweck |
|---|---|---|
| Beim ersten Start oder nach der Wahl eines anderen Modells, bis das Modell vollständig ist | `huggingface.co` (und die Download-Server, auf die es weiterleitet), für Omnilingual `github.com` (Release-Download von `k2-fsa/sherpa-onnx`) | Die Modelldateien. Parakeet, Cohere Transcribe, Canary und SenseVoice stammen aus festen Commits der Repositorys `csukuangfj/…`, `csukuangfj2/…` und `fussraider/…`, Omnilingual ist ein Archiv, dessen Dateien gegen feste SHA-256-Werte geprüft werden, Whisper-Modelle kommen über Whisper.net aus `sandrohanea/whisper.net` |
| Ebenso, bei Parakeet, Cohere Transcribe und Canary | `github.com` (und die Download-Server von GitHub) | `silero_vad.onnx` aus den Releases von sherpa-onnx, einmalig |
| 30 s nach dem Start und alle 24 h, wenn *Automatisch nach Updates suchen* an ist, oder bei Klick auf *Jetzt prüfen* auf der Seite *Info* | `github.com` (und die Download-Server von GitHub) | Liest `latest.json` aus der neuesten Version von Noforgetti |
| Nur wenn du ein Update installierst | `github.com` (und die Download-Server von GitHub) | Die neue `Noforgetti.exe` und ihre Signatur |
| Nur beim Zusammenfassen mit Ollama oder bei Klick auf *Verbindung testen* | Die Ollama-Adresse, standardmäßig `http://localhost:11434` (dieser PC) | Zusammenfassung: die Notiz ohne Frontmatter. Test: fragt die installierten Modelle ab, kein Transkript |
| Nur beim Zusammenfassen mit Claude oder bei Klick auf *Verbindung testen* | Die API von Anthropic (`api.anthropic.com`) | Zusammenfassung: die Notiz ohne Frontmatter, also Titel, Datum, Uhrzeiten und Transkript. Test: prüft Schlüssel und Modellnamen, kein Transkript |
| Nur beim Zusammenfassen mit einem anderen Anbieter per API-Schlüssel, bei Klick auf *Verbindung testen* oder wenn Noforgetti die Modellliste dieses Anbieters lädt (nach dem Speichern eines Schlüssels oder einer Adresse, beim Wechsel zu diesem Anbieter oder wenn sich das Fenster mit ihm öffnet) | Der gewählte Anbieter: `openrouter.ai`, `api.openai.com`, `generativelanguage.googleapis.com` (Google Gemini), `api.mistral.ai`, `api.groq.com`, `api.deepseek.com`, `api.x.ai` oder die Adresse deines eigenen Servers | Zusammenfassung: die Notiz ohne Frontmatter, also Titel, Datum, Uhrzeiten und Transkript. Modellliste und Test: dein Schlüssel, kein Transkript. Anfragen an OpenRouter tragen zusätzlich `HTTP-Referer: https://noforgetti.com/` und `X-OpenRouter-Title: Noforgetti`. Die nennen die App, nicht dich |
| Nur beim An- und Abmelden mit ChatGPT und wenn eine Anfrage an ChatGPT ein frisches Token braucht | `auth.openai.com` und die Anmeldeseiten von OpenAI in deinem Browser | Anmeldung (OAuth mit PKCE, der Browser kehrt zu `127.0.0.1` auf diesem PC zurück), Erneuern der Tokens und Widerruf beim Abmelden. Sendet die zufällige Kennung dieses PCs, kein Transkript |
| Nur beim Zusammenfassen mit ChatGPT, bei Klick auf *Verbindung testen* oder wenn die Seite Zusammenfassung die Modelle deines Abos lädt | Die API von OpenAI (`api.openai.com`) | Zusammenfassung: die Notiz ohne Frontmatter, also Titel, Datum, Uhrzeiten und Transkript, an die Responses API mit `store: false`. Modellliste und Test: kein Transkript |
| Nur bei Klick auf *Senden* unter *Feedback senden* oder auf *Bericht senden* in einer Fehlerkarte | Sentry (`ingest.de.sentry.io`, EU) | Deine Nachricht und die Angaben, die vor dem Senden angezeigt werden, oder der bereinigte Fehlerbericht; siehe [Feedback](#feedback-1) unten |
| Nur bei Klick auf *Projektseite*, *Website*, *Unterstützen*, *Nutzung verwalten* oder *Schlüssel holen* | `github.com`, `noforgetti.com`, `chatgpt.com` oder die Schlüsselseite des Anbieters, in deinem Browser | Öffnet die Projektseite, die Website des Herausgebers, die Nutzungsseite deines ChatGPT-Kontos oder die Seite, auf der du einen API-Schlüssel erstellst |

Das sind gewöhnliche HTTPS-Anfragen. Ausnahmen sind die Verbindungen zu Ollama und zu deinem eigenen Server, die über die eingestellte Adresse laufen (bei Ollama standardmäßig unverschlüsseltes HTTP auf diesem PC). Während einer Anmeldung mit ChatGPT wartet Noforgetti außerdem bis zu 5 Minuten auf `127.0.0.1` (Port 1455, wenn er frei ist) auf die Weiterleitung des Browsers. Von außerhalb des PCs ist dieser Port nicht erreichbar. Die Update-Prüfung sendet den User-Agent `Noforgetti/<Version>` und sonst nichts über dich. Wie bei jedem Seitenaufruf sehen GitHub, Hugging Face und der Anbieter, den du für Zusammenfassungen nutzt, deine IP-Adresse, dafür gelten deren Datenschutzbestimmungen. Es gibt keine Analyse und keine Absturzberichte. Die einzige Kennung ist die zufällige Kennung dieses PCs in `chatgpt.json`. Sie entsteht, wenn du eine Anmeldung mit ChatGPT startest, und geht nur an OpenAI. Nutzt du ChatGPT nie, gibt es sie gar nicht.

### Zusammenfassungen

Zusammenfassungen gibt es erst, wenn du *Jedes Meeting automatisch zusammenfassen* einschaltest oder im Verlauf auf *Zusammenfassen* klickst.

- **Ollama** (Standard): Noforgetti schickt die Notiz an den Ollama-Server unter `Summary.OllamaEndpoint`. Mit der Voreinstellung `http://localhost:11434` läuft dieser Server auf deinem PC, und nichts verlässt ihn. Trägst du die Adresse eines anderen Rechners ein, geht das Transkript an diesen Rechner.
- **ChatGPT**: Für jedes Meeting, das du zusammenfassen lässt, geht die Notiz ohne Frontmatter (Titel, Datum, Uhrzeiten und Transkript) an die Responses API von OpenAI, abgerechnet über dein ChatGPT-Abo und mit `store: false`. Dafür gelten die Bedingungen und Datenschutzbestimmungen von OpenAI. Automatische Zusammenfassungen mit ChatGPT laufen erst, nachdem du einmal auf **Erlauben** geklickt hast (`Summary.ChatGptBackgroundConsent`), weil OpenAI für die Nutzung im Hintergrund eine ausdrückliche Einwilligung verlangt. Ohne sie werden sie übersprungen. Wähle ChatGPT nur, wenn alle im Meeting einverstanden sind und deine Organisation es erlaubt.
- **ChatGPT-Anmeldung**: Du meldest dich auf den Seiten von OpenAI in deinem Browser an, Noforgetti sieht dein Passwort also nie. Die Tokens und die E-Mail-Adresse des Kontos legt Noforgetti in `chatgpt.json` ab, verschlüsselt mit Windows DPAPI für den angemeldeten Windows-Benutzer. Die Tokens erneuert es bei Bedarf und schreibt sie nie ins Protokoll. **Abmelden** auf der Seite Zusammenfassung widerruft den Zugriff bei OpenAI und löscht Tokens, E-Mail-Adresse und Client-ID auf diesem PC. Ist OpenAI nicht erreichbar, wird die Anmeldung nur hier gelöscht, und Noforgetti bittet dich, die Verbindung in deinen ChatGPT-Einstellungen zu trennen.
- **Mit API-Schlüssel** (Claude, OpenRouter, OpenAI, Google Gemini, Mistral, Groq, DeepSeek, xAI): Für jedes Meeting, das du zusammenfassen lässt, automatisch oder von Hand, geht die Notiz ohne Frontmatter (Titel, Datum, Uhrzeiten und Transkript) an den gewählten Anbieter und nur an diesen. Dafür gelten seine Bedingungen und Datenschutzbestimmungen. Wähle einen Anbieter in der Cloud nur, wenn alle im Meeting einverstanden sind und deine Organisation es erlaubt. OpenRouter reicht die Anfrage an das Unternehmen weiter, das das Modell betreibt.
- **Eigener Server** (OpenAI-kompatibel, etwa LM Studio): Die Notiz geht an die Adresse aus `Summary.CustomEndpoint`. Liegt sie auf diesem PC, etwa `http://localhost:1234/v1`, verlässt nichts den Rechner. Trägst du die Adresse eines anderen Rechners ein, geht das Transkript an diesen Rechner.
- **API-Schlüssel**: Du trägst sie auf der Seite Zusammenfassung ein. Sie landen in der `config.json`, der Claude-Schlüssel als `Summary.ClaudeApiKeyProtected`, die übrigen je Anbieter in `Summary.ApiKeysProtected`, jeweils verschlüsselt mit Windows DPAPI für den angemeldeten Windows-Benutzer. Nur dieser Benutzer kann sie entschlüsseln, eine kopierte `config.json` oder ein Backup verrät sie also nicht. Ein Schlüssel geht nur an seinen eigenen Anbieter, wird im Fenster nie wieder angezeigt und taucht nie im Protokoll auf. Ist kein Claude-Schlüssel gespeichert, nutzt Noforgetti `ANTHROPIC_API_KEY` oder eine Anmeldung per `ant auth login`.
- **Verbindung testen** sendet kein Transkript.
- Die Zusammenfassung steht in der Notiz selbst. Eine weitere Kopie legt Noforgetti nicht an.

### Feedback

Nur wenn du es selbst abschickst, über **Feedback senden** im Fenster oder im Tray-Menü:

- **Ein Problem oder Lob** geht über [Sentry](https://sentry.io) (in der EU gehostet) an uns. Es enthält deine Nachricht, die E-Mail-Adresse, falls du eine eingetragen hast, und die Angaben, die das Fenster vor dem Senden zeigt: Noforgetti-Version, Windows-Version und Build, Architektur, Sprachmodell und App-Sprache, dazu Betriebssystem und .NET-Version. Kein Name, kein Rechnername, keine Installations-ID, keine IP-Adresse (Sentry ist so eingestellt, dass es sie nicht speichert), keine Aufnahmen, keine Transkripte. Die letzten 300 Zeilen des Protokolls gehen nur mit, wenn du das einschaltest; sie können Meeting-Titel enthalten.
- **Eine Idee** öffnet GitHub Discussions im Browser; was du dort schreibst, ist öffentlich und unterliegt GitHubs Datenschutzerklärung.
- **Unterstützen** (Seite *Info*) öffnet die Projektwebsite im Browser. Bezahlst du dort, geschieht das auf der Seite von Stripe und unterliegt Stripes Datenschutzerklärung; Noforgetti selbst sendet nichts.

- **Ein Fehlerbericht**: Stürzt Noforgetti ab oder scheitert eine Aufnahme oder Transkription, fragt eine kleine Karte **Fehlerbericht senden?** Nur wenn du auf **Bericht senden** klickst, geht er auf demselben Weg an uns, mit Fehlerart, technischem Stacktrace und den letzten Protokollzeilen. Vorher entfernt Noforgetti deinen Benutzerordner, Benutzer- und Rechnernamen, E-Mail-Adressen, alles in Anführungszeichen (so nennt das Protokoll Meetings) und die Dateinamen in Pfaden. Ohne Klick geht nichts raus, und für denselben Fehler kommt die Frage nicht wieder.

Noforgetti baut die Feedback-Verbindung erst auf, wenn du auf **Senden** klickst, und schließt sie danach wieder. Es gibt keine automatischen Absturzberichte und keine Nutzungsstatistik.

### Wer verantwortlich ist

Für Feedback und Fehlerberichte sowie für die Projektwebsite ist der im [Impressum](https://noforgetti.com/de/#imprint) genannte Entwickler verantwortlich (Verantwortlicher im Sinne der DSGVO). Fragen zu deinen Daten: über eine [vertrauliche Meldung](https://github.com/noforgetti/noforgetti/security/advisories/new) oder den Kontakt im Impressum.

### Befehl nach der Notiz

`Notes.AfterNoteCommand` ist standardmäßig leer. Trägst du dort etwas ein, führt Noforgetti diesen Befehl nach jeder Notiz aus und übergibt ihm Pfad, Titel und Datum der Notiz. Was der Befehl mit der Notiz macht, etwa sie zur Zusammenfassung an ein LLM in der Cloud schicken oder nach SharePoint kopieren, liegt bei dir und ist nicht Teil dessen, was diese Seite beschreibt. Von den beiden [Beispielskripten für Zusammenfassungen](../examples/README.md#deutsch) bleibt `summarize-with-ollama.ps1` auf dem PC, `summarize-with-claude.ps1` schickt das ganze Transkript an Anthropic. Prüfe vorher, ob deine Wahl zu euren Datenschutzregeln passt.

Ganz ohne Internet: Schalte die automatische Update-Prüfung ab, kopiere die Modelldateien selbst nach `%APPDATA%\Noforgetti\models\` (siehe [Probleme und häufige Fragen](ANLEITUNG.md#probleme-und-häufige-fragen)) und lass Zusammenfassungen aus oder nutze Ollama auf diesem PC.

### Wie lange Daten bleiben

| Daten | Aufbewahrung |
|---|---|
| WAV-Aufnahmen | Gelöscht, sobald die Notiz geschrieben ist, oder sofort, wenn du auf der Karte oder der Pille *Nicht aufnehmen* wählst. Stürzt das Programm vorher ab, werden sie beim nächsten Start transkribiert und dann gelöscht. |
| Behaltenes Audio | Gelöscht nach `Recording.DeleteAudioAfterDays` Tagen (Standard 30, `0` = nie). Geprüft bei jedem Start und nach jeder Notiz. |
| Aufnahmen kürzer als `Recording.MinimumMeetingSeconds` (Standard 30 s) | Sofort gelöscht, keine Notiz |
| Notizen | Noforgetti löscht sie nie. Sie gehören dir. |
| Protokolle | 14 Tage |
| Temporäres Audio | Nach der Transkription gelöscht |
| Modelle, Einstellungen | Bis zur Deinstallation, wenn du dabei das Löschen von Einstellungen, Protokollen und Modellen wählst. Nicht mehr genutzte Modelle entfernst du vorher mit *Ungenutzte löschen* auf der Seite *Spracherkennung* |
| Gemerkte Termine (Titel) | Bis du auf der Seite *Aufnahme* bei *Gemerkte Termine* auf *Zurücksetzen* klickst |
| Arbeitsdaten des Fensters | Bis du `%LOCALAPPDATA%\Noforgetti\WebView2` von Hand löschst |
| ChatGPT-Anmeldung | Bis du auf *Abmelden* klickst (die zufällige Kennung dieses PCs bleibt) oder bei der Deinstallation das Löschen von Einstellungen, Protokollen und Sprachmodellen wählst. Dann meldet die Deinstallation dich vorher ab. Behält die Deinstallation die Daten, bleibt auch die Anmeldung für eine spätere Neuinstallation erhalten |

### Einwilligung und Recht

- **Deutschland:** Wer das nichtöffentlich gesprochene Wort eines anderen ohne dessen Einwilligung aufnimmt, macht sich nach [§ 201 StGB](https://www.gesetze-im-internet.de/stgb/__201.html) strafbar (Verletzung der Vertraulichkeit des Wortes). Hol vor der Aufnahme die Einwilligung aller ein.
- **EU, DSGVO:** Aufnahmen und Transkripte erkennbarer Personen sind personenbezogene Daten. Du brauchst eine Rechtsgrundlage ([Art. 6](https://eur-lex.europa.eu/eli/reg/2016/679/oj)), musst die Betroffenen informieren (Art. 13), darfst die Daten nicht länger als nötig speichern (Art. 5 Abs. 1 lit. e) und musst sie auf Verlangen löschen (Art. 17). Bei systematischen Aufnahmen im Beruf kann eine Datenschutz-Folgenabschätzung nötig sein (Art. 35).
- **Betriebsrat:** Die Einführung eines Werkzeugs, das Verhalten oder Leistung von Beschäftigten überwachen kann, ist in Deutschland in der Regel mitbestimmungspflichtig ([§ 87 Abs. 1 Nr. 6 BetrVG](https://www.gesetze-im-internet.de/betrvg/__87.html)).
- **Andere Länder:** Die Regeln unterscheiden sich. Manche Länder erlauben die Aufnahme mit Einwilligung einer Seite, andere verlangen die aller Beteiligten. Prüfe das, bevor du Menschen in anderen Ländern aufnimmst.

Noforgetti hilft beim Fragen: Die Karte, die beim Call-Beginn erscheint, hat einen Link, der einen fertigen Satz für den Meeting-Chat kopiert. **Hinweis für Teilnehmer kopieren** im Menü tut dasselbe. Ohne Karte erinnert dich beim Aufnahmestart eine kurze Meldung. Den Wortlaut passt du auf der Seite *Datenschutz* an. Widerspricht jemand, löscht **Nicht aufnehmen** auf der Karte oder Verwerfen auf der Pille die Aufnahme sofort, auch spät im Call.

### Empfehlungen für den Einsatz im Unternehmen

- Halte schriftlich fest, wann Noforgetti benutzt werden darf, und bezieh vor der Einführung den Datenschutzbeauftragten und in Deutschland den Betriebsrat ein.
- Informiere die Teilnehmer in jedem Meeting, am besten schriftlich im Meeting-Chat, und beende die Aufnahme, wenn jemand widerspricht.
- Lass *Audio behalten* aus oder halte die Aufbewahrung kurz. Meist reicht das Transkript.
- Leg fest, ob Zusammenfassungen mit ChatGPT oder einem Anbieter per API-Schlüssel erlaubt sind und mit welchen. Dürfen Transkripte das Unternehmen nicht verlassen, bitte die Benutzer, bei Ollama oder einem OpenAI-kompatiblen Server des Unternehmens zu bleiben. Eine Einstellung, die den Anbieter sperrt, hat Noforgetti nicht.
- Sollen Aufnahmen die Ausnahme sein, kommt *Nur von Hand* als Startmodus infrage (`Recording.StartMode` in einer vorbereiteten `config.json`).
- Leg den Transkript-Ordner auf ein verschlüsseltes Laufwerk (BitLocker), auf das nur der Benutzer Zugriff hat. Überleg dir gut, ob er in einem synchronisierten oder freigegebenen Ordner liegen soll, denn dann hat auch der Sync-Dienst Kopien.
- Prüfe Kundenverträge und Geheimhaltungsvereinbarungen. Manche verbieten Aufnahmen.
- Verteilst du Versionen zentral, setz `Updates.CheckAutomatically` auf `false` und rolle neue Versionen mit `--install --silent` aus (siehe [Verteilung im Unternehmen](ANLEITUNG.md#verteilung-im-unternehmen)).
- Protokolle enthalten Meeting-Titel. Entferne sie, bevor du Protokolle in Fehlerberichten teilst.

### Daten löschen

- Notizen und Audio im Transkript-Ordner löschst du wie andere Dateien auch. *Löschen* im Verlauf verschiebt eine Notiz samt Audiodateien in den Papierkorb. Endgültig weg sind sie erst, wenn du den Papierkorb leerst.
- Die ChatGPT-Anmeldung beendest du ohne Deinstallation mit *Abmelden* auf der Seite Zusammenfassung. Das widerruft den Zugriff bei OpenAI, das Löschen von `chatgpt.json` von Hand dagegen nicht.
- Bei der Deinstallation *Auch Einstellungen, Protokolle und Sprachmodelle löschen* einschalten. Dann wird `%APPDATA%\Noforgetti` vollständig entfernt, einschließlich des Standardordners für Aufnahmen, der verschlüsselten API-Schlüssel, der gemerkten Termine und der ChatGPT-Anmeldung. Bist du mit ChatGPT angemeldet, meldet dich die Deinstallation vorher ab und widerruft so den Zugriff bei OpenAI. Sie wartet darauf bis zu 20 Sekunden. Ist OpenAI nicht erreichbar, wird die Anmeldung trotzdem gelöscht. Trenne Noforgetti dann zur Sicherheit in deinen ChatGPT-Einstellungen. Die Arbeitsdaten des Fensters in `%LOCALAPPDATA%\Noforgetti\WebView2` bleiben liegen, diesen Ordner löschst du von Hand.
- Ohne Installation: Noforgetti beenden, dann `%APPDATA%\Noforgetti`, `%LOCALAPPDATA%\Noforgetti` und die EXE löschen.
- API-Schlüssel, die nicht mehr gespeichert sein sollen, widerrufst du beim Anbieter. Damit ist auch die Kopie in der `config.json` wertlos.
