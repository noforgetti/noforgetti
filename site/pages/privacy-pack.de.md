---
id: privacy-pack
slug: datenschutz-unterlagen
title: Für Datenschutzbeauftragte und Betriebsräte
description: Systembeschreibung, TOM, Muster fürs Verarbeitungsverzeichnis, DSFA-Vorprüfung, Hinweistexte und Anlage zur Betriebsvereinbarung für Noforgetti.
kind: privacy
updated: 2026-12-31
---

Noforgetti läuft unter {{os}}. Es nimmt Gespräche auf dem Rechner des Benutzers auf, wandelt sie dort in Text um und schreibt daraus Notizen als Textdateien. Hier steht, was Datenschutzbeauftragte und Betriebsräte vor der Einführung brauchen, Abschnitt für Abschnitt zum Übernehmen in eure eigenen Unterlagen. Die Angaben gelten für Noforgetti 0.9 (Stand Dezember 2026) und stammen aus dem Quellcode, der öffentlich ist und sich prüfen lässt. Noch mehr Einzelheiten stehen in der [Datenschutzerklärung der App](https://github.com/noforgetti/noforgetti/blob/main/docs/PRIVACY.md#deutsch).

## Systembeschreibung

### Was Noforgetti tut

Noforgetti läuft unter Windows im Infobereich der Taskleiste, auf dem Mac in der Menüleiste, und merkt, wenn eine App für Gespräche das Mikrofon benutzt. Unter Windows kennt es 24 Apps: Teams, Zoom, Google Meet, Webex, GoTo, Skype for Business, Jitsi und Whereby, Telefonsysteme und Chat-Apps wie 3CX, Phone Link, WhatsApp oder Slack, außerdem Teams, Google Meet, Zoom, Webex, 3CX und WhatsApp im Browser. Auf dem Mac sind es die Apps, die es dort gibt, dazu FaceTime und jedes Gespräch in einem Browser, weil Noforgetti dort nicht sieht, welche Seite offen ist. Jede App lässt sich einzeln abschalten. Für den Namen der Notiz liest Noforgetti den Fenstertitel der App oder des Browser-Tabs. Aus dem Teams-Fenster liest es während einer Aufnahme außerdem, wer dabei ist, wer spricht und ob der Benutzer stumm ist; das lässt sich abschalten. Einen Kalender liest es nur, wenn der Benutzer dessen privaten Link einträgt. Chats und andere Inhalte liest es nicht.

Aufgenommen werden zwei getrennte Spuren: das eigene Mikrofon („Ich“) und der Ton, den der Rechner abspielt („Teilnehmer“). Nach dem Gespräch wandelt ein Sprachmodell auf dem Rechner beide Spuren in Text um und trennt auf der Teilnehmerspur die Stimmen (Teilnehmer 1, Teilnehmer 2 und so weiter). Das Ergebnis ist eine Textdatei in einem Notizen-Ordner, den der Benutzer festlegt. Auf Wunsch kommt eine Zusammenfassung dazu. Sie entsteht auf dem Rechner oder bei einem Anbieter, den der Benutzer selbst wählt und mit eigenem Konto nutzt.

Es gibt keinen Server des Herstellers, der Gesprächsdaten annimmt, kein Benutzerkonto und keine Telemetrie. Ein Offline-Modus schaltet jede Verbindung nach außen ab.

### Datenfluss

1. Eine App nutzt das Mikrofon, und Noforgetti erkennt das Gespräch. Was dann passiert, hängt vom Startmodus ab. Bei *Erst fragen* (Standard) beginnt die Aufnahme sofort, und eine Karte mit rotem Punkt und laufender Zeit fragt *Behalten* oder *Verwerfen*. Kommt 20 Sekunden lang keine Antwort, schrumpft die Karte zu einer kleinen Anzeige, die weiter fragt, und die Aufnahme läuft weiter; endet das Gespräch ohne Antwort, wird die Notiz geschrieben. Bei *Immer aufnehmen* nimmt Noforgetti ohne Frage auf, bei *Nur von Hand* erst nach einem Klick.
2. Während des Gesprächs schreibt Noforgetti zwei WAV-Dateien auf den Rechner.
3. Nach dem Gespräch entsteht auf dem Rechner das Transkript. Noforgetti schreibt die Notiz in den Notizen-Ordner. Die WAV-Dateien bleiben so lange, wie *Audio aufbewahren* sagt: standardmäßig 30 Tage, bei *Nie* werden sie gelöscht, sobald die Notiz geschrieben ist.
4. Ist eine Zusammenfassung eingestellt, geht die Notiz an das gewählte Modell: auf dem Rechner (eingebautes Modell, Ollama) oder an den gewählten Anbieter.
5. Die Notiz bleibt im Notizen-Ordner. Liegt der Ordner in OneDrive, SharePoint oder einem anderen synchronisierten Ordner, lädt der Sync-Dienst sie hoch.

### Was wo gespeichert wird

Der Datenordner ist unter Windows `%APPDATA%\Noforgetti`. Der Notizen-Ordner ist standardmäßig `Dokumente\Noforgetti`, darin liegen die Notizen unter `Meetings\<Jahr-Monat>`.

| Daten | Ort | Aufbewahrung |
|---|---|---|
| Laufende Aufnahme und behaltenes Audio: zwei Tondateien pro Gespräch (`mic.wav`, `system.wav`; nach der Notiz verlustfrei gepackt als FLAC). Daneben Titel und Eingeladene (`session.json`), eigene Notizen während des Gesprächs (`notes.txt`) und die Wörter des Transkripts mit ihren Zeiten (`words.json`) | Datenordner, `recordings\<Nummer>\` | Nach dem Schreiben der Notiz so viele Tage, wie unter *Audio aufbewahren* steht (Standard 30; *Nie*, 7, 30, 90 Tage, *Immer*). *Verwerfen* löscht sofort, ebenso werden erkannte Gespräche unter 20 Sekunden gelöscht. Eine Aufnahme ohne Notiz, etwa nach einem Fehler, bleibt, bis sie eine bekommt oder der Benutzer sie verwirft; dann liegt sie im Papierkorb |
| Die Wörter mit ihren Zeiten aus einer transkribierten Datei | `words\` im Datenordner | Bis ihre Notiz gelöscht wird |
| Text, der schon während des Gesprächs entsteht (nur auf starken Rechnern am Netzteil) | `ahead.jsonl` neben der Aufnahme | Gelöscht, sobald die Notiz geschrieben ist |
| Umgewandelte Kopie, während eine Datei transkribiert wird | Datenordner, `recordings\import-<Nummer>\audio.wav` | Gelöscht nach der Transkription. Die Originaldatei bleibt, wo sie ist |
| Wortlisten-Zeichen beim Transkribieren, nur mit Wortliste | `%TEMP%\noforgetti-hotwords-*.txt` | Gelöscht gleich nach der Nutzung |
| Notizen mit Titel, Datum, Uhrzeiten, Transkript mit Sprechern und Zeitstempeln, gegebenenfalls Zusammenfassung, eigenen Notizen und den laut Kalender Eingeladenen | Notizen-Ordner | Noforgetti löscht Notizen nie von selbst. Mit *Transkripte aufbewahren* entfernt es nach einer Frist den Wortlaut und behält die Zusammenfassung (ab Werk aus). Löscht ein Benutzer eine Notiz, kommt sie samt dem von Noforgetti aufgenommenen Audio in den Papierkorb. Die Frist legt ihr fest |
| Einstellungen, darin die Titel gemerkter Gespräche („immer“ und „nie aufnehmen“), die Wortliste und der Pfad des Notizen-Ordners | `settings.json` im Datenordner | Bis der Datenordner gelöscht wird |
| Wie lange die Sprachmodelle auf diesem Rechner brauchen: nur Zahlen, nichts über die Gespräche | `pace.json` im Datenordner | Bis der Datenordner gelöscht wird |
| API-Schlüssel und die privaten Links verbundener Kalender, verschlüsselt für den Benutzer: unter Windows mit DPAPI, auf dem Mac mit einem Schlüssel im Anmelde-Schlüsselbund | `secrets.json` im Datenordner | Bis der Benutzer den Schlüssel entfernt oder den Kalender trennt |
| Aus dem Fenster von Teams, Zoom und Google Meet, nur mit *Namen aus dem Gespräch übernehmen* (standardmäßig an): Namen der gezeigten Personen, wer gerade spricht, ob der Benutzer stumm ist | `window.jsonl` neben der Aufnahme | So lange wie das Audio |
| ChatGPT-Anmeldung, nur wenn jemand sie nutzt: Tokens und Konto-E-Mail, ebenso verschlüsselt | `chatgpt.json` im Datenordner | Bis *Abmelden* |
| Stimmabdrücke, nur mit *Stimmen wiedererkennen* (standardmäßig aus): von benannten Personen und von Sprechern neuer Notizen, die noch keinen Namen haben | `voices.json` im Datenordner | Bis *Vergessen*. Abdrücke aus neuen Notizen höchstens 90 Tage |
| Eigene Vorlagen für Zusammenfassungen | `templates.json` im Datenordner | Bis der Benutzer sie löscht |
| Lizenzdatei (Support-Paket oder Unterstützer): Lizenz-ID, Name oder Firma, Zahl der Personen, Enddatum | `license.json` im Datenordner oder `C:\ProgramData\Noforgetti\license.json` | Bis zum Entfernen |
| Regeln der Organisation | Registry `SOFTWARE\Policies\Noforgetti` oder `C:\ProgramData\Noforgetti\policy.json` | Von der IT festgelegt |
| Protokoll: App-, Geräte- und Fehlermeldungen, dazu wann in welcher App ein Gespräch bemerkt wurde und wie lange eine Aufnahme lief. Kein Transkripttext, keine Schlüssel oder Tokens. Der Titel eines Gesprächs kann in Dateinamen innerhalb von Fehlermeldungen vorkommen | `logs\noforgetti.log` | Ab 5 MB wird die Datei zu `noforgetti.old.log`, eine ältere Datei bleibt erhalten |
| Verbindungsprotokoll: jede Verbindung zu einem anderen Rechner mit Zeit, Server, Pfad und Ergebnis | `logs\connections.log` | Wechselt bei 0,5 MB, eine alte Datei bleibt |
| Ordner, aus dem Modelle kommen, etwa ein USB-Stick | `models-from.txt` im Datenordner | Bis die Modelle übernommen sind |
| Absturznotiz nach einem Absturz, bereinigt | `error-report.json` im Datenordner | Beim nächsten Start entfernt, nachdem sie gesendet wurde (nur wenn der Benutzer Absturzberichte erlaubt hat) oder verworfen |
| Notizen, die auf ihre Zusammenfassung warten (Pfad und Titel); erledigte Dateien eines beobachteten Ordners (Namen); getippter Text, der sich nicht speichern ließ | `summaries-waiting.json`, `watched.json`, `unsaved\` im Datenordner | Bis die Zusammenfassung geschrieben ist; bis der Datenordner gelöscht wird; bis der Benutzer ihn löscht |
| Der Ton von *Ton prüfen* und eine umgewandelte Kopie, während jemand ein Gespräch anhört | `sound-check\` und `playing\` im Datenordner | Gleich nach der Nutzung gelöscht, nach einem Absturz beim nächsten Start |
| Sprachmodelle und das eingebaute KI-Modell, keine personenbezogenen Daten | `models\` im Datenordner | Bis der Datenordner gelöscht wird |

Ist der Ordner *Dokumente* per OneDrive umgeleitet, liegt auch der Standard-Notizen-Ordner in OneDrive. Auf einem Mac nutzt Noforgetti `~/Library/Application Support/Noforgetti` als Datenordner und `~/Documents/Noforgetti` als Notizen-Ordner.

### Was den Rechner verlässt

| Wann | Wohin | Was |
|---|---|---|
| Wenn ein Sprachmodell zum ersten Mal gebraucht wird, und nach dem Wechsel des Sprachmodells | `huggingface.co`, `github.com` und deren Download-Server | Abruf der Modelldateien, der Spracherkennung und, bei eingeschaltetem *Sprecher unterscheiden* (Standard), von zwei Sprechermodellen (etwa 94 MB) |
| Wenn der Benutzer Zusammenfassungen auf dem Rechner einschaltet oder beim eingebauten KI-Modell auf **Herunterladen** klickt | `github.com`, `huggingface.co` | Abruf von Laufzeit und Modell |
| Einmal am Tag, solange die Update-Prüfung an ist | `github.com`, mit Beta-Versionen auch `api.github.com` | Prüfung auf eine neue Version, mit dem User-Agent `Noforgetti/<Version>` und ohne persönliche Daten |
| Bei der Installation eines Updates | `github.com` | Abruf der neuen Version |
| Nur mit einer Lizenz mit Enddatum: einige Minuten nach dem Start und dann täglich, von 45 Tagen vor bis 60 Tage nach dem Enddatum | `license.noforgetti.com` | Die Lizenz-ID |
| Nur nach Klick auf **Senden** im Feedback | Sentry, `ingest.de.sentry.io` (EU) | Die Nachricht, die Version der App, Windows-Version und Build, die Architektur, das Sprachmodell und die App-Sprache. Bei einem Problem die letzten 300 Protokollzeilen nur, wenn der Benutzer das Häkchen setzt; sie werden vorher bereinigt |
| Nur wenn der Benutzer *Absturzberichte senden* eingeschaltet hat (standardmäßig aus): beim nächsten Start nach einem Absturz | Sentry, `ingest.de.sentry.io` (EU) | Der bereinigte Fehler mit seiner Stelle im Programm, dieselben Angaben wie oben und die bereinigten letzten 300 Protokollzeilen |
| Nur wenn der Benutzer für Zusammenfassungen ChatGPT oder einen Anbieter per API-Schlüssel wählt | Dieser Anbieter, etwa OpenAI, Google, Mistral oder OpenRouter | Für jede zusammengefasste Notiz der Text der Notiz (Titel, Datum, Uhrzeiten, eigene Notizen des Benutzers und Transkript), dazu die Wortliste, der Name des Benutzers, die Namen der Eingeladenen aus dem Kalender und die eigene Vorlage, falls eine benutzt wird. *Fragen* sendet Titel, Datum, Beteiligte (wie im Kalender, auch als E-Mail-Adresse), Zusammenfassung und Auszüge der passenden Notizen, bei einer Frage zu einem einzelnen Gespräch dessen ganzen Text. *Übersetzen* sendet den zu übersetzenden Text. Beide nutzen denselben Anbieter |
| Nur mit einem per Link verbundenen Kalender: beim Start, alle 15 Minuten und wenn eine Aufnahme beginnt | Der Server in dem Link, den der Benutzer eingetragen hat, etwa `calendar.google.com` | Der Abruf des Links, sonst nichts. Die Termine bleiben im Arbeitsspeicher |

Wie jeder Webserver sehen GitHub, Hugging Face, der Lizenz-Server und ein Cloud-Anbieter bei diesen Abrufen die IP-Adresse. Im Offline-Modus (**Einstellungen → Datenschutz**) findet keine dieser Anfragen statt. Ollama und ein eigener Server werden unter der eingestellten Adresse erreicht, Ollama standardmäßig auf diesem Rechner. Ein Ollama oder eigener Server auf einem anderen Rechner gilt als Empfänger wie ein Cloud-Anbieter, und die App sagt das auch. Eine Liste aller Adressen für Proxy und Firewall steht unter [Noforgetti im Unternehmen verteilen](/de/verteilen/).

### Was den Rechner nie verlässt

Audio verlässt den Rechner nie, auch nicht bei Zusammenfassungen in der Cloud, denn dorthin geht nur Text. Stimmabdrücke schickt Noforgetti nirgendwohin. Protokollzeilen gehen nur raus, wenn ein Benutzer sie einem Feedback beifügt oder Absturzberichte erlaubt hat, und vorher werden sie bereinigt. Aus den Einstellungen gehen nur Name, Wortliste und eigene Vorlage mit, wenn jemand einen Cloud-Anbieter für Zusammenfassungen nutzt. Transkripte bleiben auf dem Rechner, solange niemand einen Cloud-Anbieter für Zusammenfassungen wählt.

Außerhalb von Noforgetti liegen diese Wege, die deshalb in eure Regeln gehören:

- ein synchronisierter oder freigegebener Notizen-Ordner, dessen Dienst die Notizen kopiert
- Datensicherungen des Notizen-Ordners und des Datenordners mit dem behaltenen Audio
- ein KI-Assistent, der über den eingebauten MCP-Server Notizen liest und an seinen Anbieter weitergibt; der Server läuft nur, wenn ein Benutzer ihn einrichtet, spricht mit dem Assistenten auf demselben Rechner und liest nur

## Technische und organisatorische Maßnahmen

### Im Produkt

- Aufnahme, Transkription und Sprechertrennung laufen auf dem Rechner. Mit dem eingebauten KI-Modell, mit Ollama auf demselben Rechner oder einem eigenen Server darauf gilt das auch für Zusammenfassungen.
- Wir als Hersteller haben keinen Zugriff auf eure Rechner und Daten. Noforgetti hat keinen Fernwartungszugang und nimmt keine Verbindungen von außen an. Es lauscht nur auf `127.0.0.1`: während einer ChatGPT-Anmeldung bis zu fünf Minuten auf die Rückkehr des Browsers, und für das eingebaute KI-Modell und das Sprachmodell Cohere Transcribe 2, die nur mit einem bei jedem Start neu erzeugten Schlüssel antworten. Ein zweiter Start erreicht die laufende Kopie über einen lokalen Kanal, nicht über einen Netzwerkport.
- Der Offline-Modus (unter *Datenschutz*, auch per Regel) sorgt dafür, dass Noforgetti keine einzige Verbindung öffnet, außer zum Rechner selbst: keine Update-Prüfung, kein Modell-Download, keine Lizenzverlängerung, kein Feedback, keine Online-Zusammenfassung. Nur wenn ein Benutzer selbst auf ein fehlendes Modell klickt, fragt die App, ob sie dafür einmal ins Internet darf. Mit der Regel `privacy.offline` entfällt auch das.
- Mit dem [Offline-Paket](@help-offline) geht ein Rechner auch bei der Einrichtung nicht online: App und Modelle kommen in einem Ordner, jede Modelldatei wird anhand ihrer SHA-256-Prüfsumme geprüft.
- Updates installiert Noforgetti nur, wenn ihre Signatur zum öffentlichen Schlüssel passt, der in der App steckt. Sonst verwirft es den Download. Ein Update wartet, bis eine Aufnahme fertig ist. Die automatische Update-Prüfung lässt sich abschalten.
- Die Lizenzdatei ist ebenfalls mit ECDSA (P-256) signiert und wird auf dem Rechner geprüft. Ohne Lizenz wird keine Funktion gesperrt.
- Feedback geht nur auf Klick raus. Absturzberichte gehen nur raus, wenn der Benutzer sie eingeschaltet hat; standardmäßig sind sie aus. Vor dem Senden entfernt Noforgetti Benutzerordner, Benutzer- und Rechnernamen, E-Mail-Adressen, alles in Anführungszeichen und die Dateinamen in Pfaden. Ein Bericht trägt eine feste lokale Adresse statt der des Absenders, und das Sentry-Projekt ist so eingestellt, dass es keine IP-Adressen speichert. Eine Nutzungsstatistik gibt es nicht.
- Noforgetti verschlüsselt API-Schlüssel und die Tokens der ChatGPT-Anmeldung für den angemeldeten Benutzer, unter Windows mit DPAPI, auf dem Mac mit einem Schlüssel im Anmelde-Schlüsselbund. Ein kopierter Datenordner oder ein Backup verrät sie nicht, und ins Protokoll kommen sie nie.
- Audio bleibt nur begrenzt und wird dann gelöscht: standardmäßig 30 Tage nach dem Schreiben der Notiz. Bei *Nie* wird es gelöscht, sobald die Notiz geschrieben ist. Die Zahl der Tage lässt sich per Regel festlegen. Erkannte Gespräche unter 20 Sekunden werden ohne Notiz gelöscht (auch das ist eine Einstellung), und eine Aufnahme endet nach sechs Stunden von selbst.
- Im Standardmodus fragt beim Beginn eines Gesprächs eine Karte mit *Behalten* und *Verwerfen*. Während der Aufnahme zeigt eine kleine Anzeige die laufende Zeit, mit *Pause* und *Stopp*. *Verwerfen* löscht das ganze Gespräch, auch spät im Gespräch, im Menü am Symbol, in der Live-Ansicht und mit dem Kürzel Strg+Alt+F10, jeweils nach einer Rückfrage. Im Menü am Symbol gibt es *Automatik pausieren*. Wiederkehrende Termine lassen sich auf „nie aufnehmen“ setzen und einzelne Apps ganz abschalten.
- Der Hinweistext für den Chat ist einen Klick entfernt, auf der Karte und im Menü am Symbol unter *Hinweis für den Chat kopieren*. Auf Wunsch zeigt die Karte beim Aufnahmestart außerdem „Wissen alle Bescheid?“ (ab Werk aus, per Richtlinie `privacy.consent_reminder` = `1` für alle einschaltbar). Den Text passt ihr unter *Datenschutz* an.
- *Stimmen wiedererkennen* ist standardmäßig aus. Gespeicherte Stimmen lassen sich einzeln mit *Vergessen* löschen, die von Sprechern ohne Namen alle auf einmal.
- Protokolle enthalten keinen Transkripttext, keine Schlüssel und keine Tokens. Titel von Gesprächen werden mit Absicht nicht protokolliert; einer kann trotzdem in einem Dateinamen innerhalb einer Fehlermeldung stehen.
- Jede Modelldatei ist festgelegt: Dateien von Hugging Face auf einen festen Commit, alle Dateien auf einen festen SHA-256-Wert und eine feste Größe. Ein veränderter Upload wird abgelehnt.
- Jede Einstellung lässt sich per Regel festlegen, aus der Registry oder aus `policy.json`. Eine festgelegte Einstellung zeigt in der App ein Schloss, und Benutzer können sie nicht ändern (siehe [Noforgetti im Unternehmen verteilen](/de/verteilen/)).
- Der Quellcode ist öffentlich. Jede Angabe auf dieser Seite lässt sich dort nachprüfen.

### Was Noforgetti eurer Organisation überlässt

Regeln legen Einstellungen fest, nicht, was mit den Dateien geschieht. Notizen und behaltenes Audio sind gewöhnliche Dateien, die Noforgetti nicht selbst verschlüsselt. Wer das Profil des Benutzers, ein Backup oder einen synchronisierten Ordner lesen kann, kann sie lesen. Regeln liest Noforgetti beim Start und danach alle fünf Minuten. All das gehört in eure organisatorischen Regeln.

### Empfehlungen für euren Betrieb

- Verschlüsselt die Laufwerke mit BitLocker.
- Lasst den Notizen-Ordner im Benutzerprofil, mit Zugriff nur für den Benutzer. Bei einem synchronisierten oder freigegebenen Ordner haben auch der Sync-Dienst oder andere Personen Kopien.
- Legt *Audio aufbewahren* auf *Nie* fest (`recording.keep_audio_days` auf `0`), wenn ihr das Audio nicht braucht. Meist reicht das Transkript.
- Legt den Startmodus auf *Nur von Hand* fest (`recording.start_mode` auf `Manual`), wenn erst nach der Einwilligung aufgenommen werden soll. Im Standardmodus *Erst fragen* läuft die Aufnahme schon, während die Karte fragt, damit der Anfang nicht fehlt.
- Lasst Zusammenfassungen auf dem Rechner entstehen, mit dem eingebauten Modell oder mit Ollama darauf (`summary.provider` auf `local`). Sollen Cloud-Anbieter erlaubt sein, dann nur mit einem betrieblichen Konto, für das ein Auftragsverarbeitungsvertrag besteht und das Eingaben nicht zum Training nutzt. Die Datenschutzkonferenz rät in ihrer [Orientierungshilfe zu KI](https://www.datenschutz-bayern.de/dsbk-ent/DSK_OH_KI_und_Datenschutz.pdf) zu betrieblichen statt privaten Konten. Mit festgelegtem `summary.provider` können Benutzer keinen anderen wählen; sperrt unerwünschte Anbieter zusätzlich am Proxy.
- Lasst *Stimmen wiedererkennen* aus, oder legt es auf aus fest (`transcription.remember_voices` auf `0`).
- Legt eine Löschfrist für Notizen fest. Den Wortlaut löscht Noforgetti selbst, wenn ihr `recording.keep_transcript_days` festlegt, etwa auf `90`: Danach gehen Transkript und Audio, die Zusammenfassung bleibt. Gespräche ohne Zusammenfassung und ganze Notizen löscht es nicht.
- Haltet fest, wann aufgenommen werden darf und wann nie, etwa bei Betriebsratssitzungen oder Personalgesprächen.

## Muster für das Verzeichnis von Verarbeitungstätigkeiten

Ein Vorschlag für den Eintrag nach Art. 30 DSGVO. Was in eckigen Klammern steht, füllt ihr selbst aus. Die Rechtsgrundlage stimmt ihr mit eurem Datenschutzbeauftragten ab.

| Feld | Eintrag |
|---|---|
| Bezeichnung | Gesprächsnotizen mit Noforgetti |
| Verantwortlicher | [Unternehmen, Anschrift, Kontakt des Datenschutzbeauftragten] |
| Zweck | Aufnahme und Transkription von Telefonaten und Videokonferenzen auf dem Rechner der nutzenden Person, die selbst am Gespräch teilnimmt, um Inhalte, Vereinbarungen und Aufgaben festzuhalten. Keine Bewertung von Leistung oder Verhalten |
| Rechtsgrundlage | Für die Aufnahme die Einwilligung der Gesprächspartner (Art. 6 Abs. 1 lit. a DSGVO), die zugleich die Voraussetzung nach § 201 StGB erfüllt. Für die weitere Verarbeitung der Notizen [Art. 6 Abs. 1 lit. b oder f DSGVO, bei Beschäftigten gegebenenfalls mit einer Betriebsvereinbarung nach Art. 88 DSGVO]. Ob § 26 Abs. 1 Satz 1 BDSG nach dem Urteil des EuGH (C-34/21) noch angewendet werden kann, ist umstritten |
| Betroffene | Beschäftigte, die Noforgetti nutzen; Beschäftigte und externe Gesprächspartner in aufgenommenen Gesprächen, etwa Kunden, Lieferanten und Partner |
| Datenkategorien | Tonaufnahme (vorübergehend); Transkript mit Sprecherbezeichnungen und Zeitstempeln; Titel, Datum, Uhrzeit und Dauer des Gesprächs; Namen, die Benutzer Sprechern geben oder die das Fenster des Gesprächs zeigt; Eingeladene laut verbundenem Kalender; Zusammenfassung und eigene Notizen; Protokolle, in denen der Titel eines Gesprächs in Dateinamen vorkommen kann. Gesprächsinhalte können zufällig besondere Kategorien nach Art. 9 DSGVO enthalten. Nur mit *Stimmen wiedererkennen*: Stimmabdrücke, also biometrische Daten nach Art. 9 DSGVO |
| Empfänger | Intern die nutzende Person und alle, an die sie Notizen weitergibt. Der Hersteller von Noforgetti erhält keine Gesprächsdaten. Nur wenn freigegeben: der gewählte Anbieter für Zusammenfassungen als Auftragsverarbeiter [Name] |
| Übermittlung in Drittländer | Durch Noforgetti keine. Bei einem Cloud-Anbieter für Zusammenfassungen [je nach Anbieter prüfen] |
| Löschfristen | Audio [x Tage nach dem Schreiben der Notiz, Standard 30; 0 heißt gelöscht, sobald die Notiz geschrieben ist]. Transkripte [x Tage, Standard: unbegrenzt], wo es eine Zusammenfassung gibt. Notizen nach [Frist], gelöscht von der nutzenden Person. Protokolle: ab 5 MB rotiert. Stimmabdrücke mit *Vergessen* auf Verlangen, unbenannte nach 90 Tagen |
| Technische und organisatorische Maßnahmen | Siehe den Abschnitt „Technische und organisatorische Maßnahmen“ auf dieser Seite, dazu [eigene Maßnahmen wie BitLocker, Berechtigungen, Nutzungsrichtlinie] |

## Kein Auftragsverarbeitungsvertrag nötig

Einen Auftragsverarbeitungsvertrag (AVV) nach Art. 28 DSGVO braucht ihr, wenn ein Dienstleister personenbezogene Daten in eurem Auftrag verarbeitet. Die Datenschutzkonferenz stellt in ihrem [Kurzpapier Nr. 13](https://www.datenschutzkonferenz-online.de/media/kp/dsk_kpnr_13.pdf) darauf ab, ob der Dienstleister Zugriff auf personenbezogene Daten braucht oder ein solcher Zugriff nicht ausgeschlossen werden kann, etwa bei Support oder Fernwartung.

Wir erhalten keine Gesprächsdaten. Aufnahmen, Transkripte und Notizen entstehen auf euren Rechnern und bleiben dort. Noforgetti hat keinen Server, der sie annimmt, und keinen Fernzugang. Kauf, Lizenz-Server, Downloads, Updates und Feedback dienen unseren eigenen Zwecken und berühren keine Gesprächsinhalte. Zwischen euch und uns ist deshalb kein AVV nötig.

### Unsere Dienstleister

| Dienst | Wofür | Welche Daten |
|---|---|---|
| Link, die Kasse von Stripe (Link, LLC und Stripe Payments Europe, Ltd.) | Zahlung für die Unterstützer-Lizenz, Umsatzsteuer, Rechnung und Erstattung, nach der eigenen [Datenschutzerklärung von Link](https://link.com/privacy) | Kaufdaten |
| Stripe Payments Europe, Ltd. | Verschickt die Rechnung für ein Support-Paket und nimmt die Zahlung an | Firma, Anschrift, E-Mail-Adresse, USt-IdNr., Betrag, Zahlungsdaten |
| Google (Google Workspace) | Unser Postfach hello@noforgetti.com | Was ihr uns schreibt |
| Cloudflare, Inc. | Betreibt für uns den Lizenz-Server `license.noforgetti.com` mit dem Bestellformular und verschickt dessen E-Mails | Was ihr ins Bestellformular eintragt, für zwei Tage; Name oder Firma auf der Lizenz, E-Mail-Adresse, Zahl der Personen, Laufzeit; bei der Verlängerung die Lizenz-ID |
| GitHub, Inc. | Downloads, Update-Prüfung und die Website (GitHub Pages) | IP-Adresse beim Abruf, die App-Version im User-Agent |
| Hugging Face | Download der Sprachmodelle aus öffentlichen Repositorys | IP-Adresse beim Abruf |
| Sentry (EU) | Feedback und Absturzberichte, nur auf Klick oder wenn erlaubt | Wie oben unter „Was den Rechner verlässt“ beschrieben, ohne gespeicherte IP-Adresse |

Keiner dieser Dienste bekommt Gesprächsdaten. Nicht in der Liste steht der Anbieter, den ein Benutzer für Zusammenfassungen wählt. Den beauftragt ihr selbst, und mit ihm braucht ihr einen AVV, wenn ihr ihn für dienstliche Gespräche zulasst.

### Wann sich das ändert

Schickt ihr uns im Support Aufnahmen, Transkripte oder Protokolle, verarbeiten wir Daten aus euren Gesprächen. Auch Protokolle können Titel von Gesprächen enthalten. Schickt uns deshalb nur Beschreibungen und die bereinigten Berichte, die die App selbst erstellt. Geht es nicht ohne Gesprächsinhalte, sprecht uns vorher an.

## Vorprüfung zur Datenschutz-Folgenabschätzung

Eine Datenschutz-Folgenabschätzung (DSFA) ist nach Art. 35 DSGVO nötig, wenn eine Verarbeitung voraussichtlich ein hohes Risiko für die Betroffenen hat. Die Liste der Aufsichtsbehörden für Verarbeitungen, die immer eine DSFA brauchen (hier die [Fassung der Berliner Beauftragten](https://www.datenschutz-berlin.de/fileadmin/user_upload/pdf/dokumente/2018-BlnBDI_DSFA-nicht-oeffentlich.pdf)), nennt unter anderem die Verarbeitung von Verhaltensdaten Beschäftigter zu ihrer Bewertung, KI zur Bewertung persönlicher Aspekte und die automatisierte Auswertung von Audioaufnahmen zur Bewertung der Persönlichkeit. Transkription für eigene Notizen steht nicht darauf.

Ob ihr trotzdem eine DSFA braucht, zeigt die Schwellwertprüfung nach den Kriterien der Leitlinien der Artikel-29-Datenschutzgruppe zur DSFA (WP 248 Rev. 01), die der Europäische Datenschutzausschuss übernommen hat. Treffen zwei oder mehr Kriterien zu, ist in der Regel eine DSFA durchzuführen.

### Schwellwertprüfung

| Kriterium | Trifft zu? | Bei Noforgetti typischerweise |
|---|---|---|
| 1. Bewerten oder Einstufen von Personen, auch Profiling | Ja / Nein | Nein, solange Notizen nicht zur Bewertung von Personen dienen |
| 2. Automatisierte Entscheidung mit rechtlicher oder ähnlich erheblicher Wirkung | Ja / Nein | Nein. Noforgetti trifft keine Entscheidungen |
| 3. Systematische Überwachung | Ja / Nein | Nein bei freiwilliger Nutzung für eigene Notizen. Kann zutreffen, wenn die Aufnahme aller Gespräche angeordnet wird |
| 4. Vertrauliche oder höchstpersönliche Daten | Ja / Nein | Oft ja: Gesprächsinhalte, zufällig Daten nach Art. 9 DSGVO. Mit *Stimmen wiedererkennen* biometrische Daten |
| 5. Verarbeitung in großem Umfang | Ja / Nein | Hängt von der Zahl der Benutzer und Gespräche ab |
| 6. Abgleichen oder Zusammenführen von Datensätzen | Ja / Nein | Nein. *Fragen* durchsucht nur die eigenen Notizen des Benutzers |
| 7. Daten schutzbedürftiger Betroffener, dazu zählen Beschäftigte | Ja / Nein | Ja, sobald Beschäftigte an den Gesprächen teilnehmen |
| 8. Innovative Nutzung oder Anwendung neuer technischer Lösungen | Ja / Nein | Oft ja: KI-Spracherkennung, gegebenenfalls KI-Zusammenfassungen |
| 9. Betroffene werden an der Ausübung eines Rechts oder der Nutzung eines Dienstes gehindert | Ja / Nein | Nein |

Ergebnis: [Zahl der zutreffenden Kriterien]. DSFA [nötig / nicht nötig], weil [Begründung]. Geprüft von [Name] am [Datum].

In vielen Betrieben treffen die Kriterien 4, 7 und 8 zu. Plant dann eine DSFA ein oder haltet schriftlich fest, warum ihr sie für entbehrlich haltet.

### Typische Risiken und Maßnahmen

| Risiko | Maßnahmen |
|---|---|
| Aufnahme ohne Einwilligung | Hinweistexte (unten), Startmodus *Nur von Hand*, *Verwerfen*, Schulung der Benutzer |
| Unbefugter Zugriff auf Notizen, etwa bei Verlust eines Laptops | BitLocker, Notizen-Ordner im Benutzerprofil, keine Freigaben |
| Transkripte gehen an einen Cloud-Anbieter | Zusammenfassungen auf dem Rechner (`summary.provider` festgelegt), sonst ein betriebliches Konto mit AVV; unerwünschte Anbieter am Proxy sperren |
| Nutzung zur Leistungs- oder Verhaltenskontrolle | Betriebsvereinbarung, keine zentrale Ablage der Notizen |
| Biometrische Daten | *Stimmen wiedererkennen* aus lassen |
| Fehler in Transkript oder Zusammenfassung | Notizen vor dem Weitergeben prüfen. Jede Zusammenfassung endet mit einem Prüfhinweis |
| Zu lange Aufbewahrung | *Audio aufbewahren* auf *Nie* festlegen, *Transkripte aufbewahren* begrenzen, Löschfrist für Notizen festlegen |

## Hinweistexte für Gesprächspartner

### Was rechtlich gilt

Wer das nichtöffentlich gesprochene Wort eines anderen unbefugt aufnimmt, macht sich nach [§ 201 StGB](https://www.gesetze-im-internet.de/stgb/__201.html) strafbar. Nach dem [GDD-Kurzpapier Nr. 4](https://www.gdd.de/wp-content/uploads/2026/01/GDD-Kurzpapier-4-Gespraechstranskription.pdf) gilt schon eine Zwischenspeicherung als Aufnahme. Strafrechtlich kann nach einem klaren Hinweis eine stillschweigende Zustimmung reichen, datenschutzrechtlich ist eine ausdrückliche Einwilligung der sichere Weg. Holt die Zustimmung aller deshalb vor der Aufnahme ein und nehmt nicht auf, wenn jemand widerspricht.

Im Standardmodus *Erst fragen* beginnt Noforgetti sofort mit der Aufnahme und fragt dann. Sagt jemand Nein, löscht *Verwerfen* auf der Karte alles bisher Aufgenommene, ebenso *Aufnahme verwerfen* im Menü am Symbol oder in der Live-Ansicht. Wer erst nach dem Ja aufnehmen will, stellt *Nur von Hand* ein und startet die Aufnahme über das Menü am Symbol.

Die Texte siezen. Wo ihr euch duzt, passt ihr sie an. Was in eckigen Klammern steht, ergänzt ihr.

### Für die Einladung

> Hinweis zur Aufnahme: Mit Ihrem Einverständnis nehme ich dieses Gespräch auf und lasse es ausschließlich auf meinem Rechner in Text umwandeln, um Notizen zu erstellen. Die Tonaufnahme lösche ich, sobald der Text fertig ist, den Text nach [Frist]. [Nur falls zutreffend: Für eine Zusammenfassung geht der Text an [Anbieter].] Wenn Sie nicht einverstanden sind, sagen Sie es mir bitte vor oder zu Beginn des Gesprächs, dann nehme ich nicht auf. Informationen zum Datenschutz: [Link]

### Für den Chat

Diesen Satz bringt Noforgetti mit. Er lässt sich über die Karte beim Beginn eines Gesprächs oder über *Hinweis für den Chat kopieren* im Menü am Symbol kopieren:

> Kurzer Hinweis: Ich nehme dieses Gespräch auf und lasse es nur für meine Notizen auf meinem Rechner transkribieren. Ist das für alle in Ordnung?

Eine förmlichere Fassung, die ihr unter *Datenschutz* eintragen könnt:

> Kurzer Hinweis: Ich würde dieses Gespräch gern aufnehmen und nur für meine Notizen auf meinem Rechner in Text umwandeln lassen. Die Tonaufnahme lösche ich danach. Ist das für alle in Ordnung? Wenn nicht, schreiben Sie es bitte kurz hier in den Chat, dann nehme ich nicht auf.

### Zu Beginn des Gesprächs

> Bevor wir anfangen: Ist es für alle in Ordnung, wenn ich das Gespräch für meine Notizen aufnehme? Es wird nur auf meinem Rechner in Text umgewandelt, und die Tonaufnahme lösche ich danach.

Nehmt erst auf, wenn alle ausdrücklich zugestimmt haben.

### Am Telefon

Am Telefon gibt es keinen Chat, und wer anruft, hat keine Einladung gelesen. Fragt deshalb gleich am Anfang:

> Darf ich unser Gespräch für meine Notizen aufnehmen? Es bleibt auf meinem Rechner und wird dort in Text umgewandelt, die Tonaufnahme lösche ich danach. Wenn Sie das nicht möchten, ist das völlig in Ordnung.

Bei einem Nein klickt ihr *Verwerfen* auf der Karte.

## Anlage zur Betriebsvereinbarung

Nach [§ 87 Abs. 1 Nr. 6 BetrVG](https://www.gesetze-im-internet.de/betrvg/__87.html) bestimmt der Betriebsrat mit, wenn technische Einrichtungen eingeführt werden, die dazu geeignet sind, Verhalten oder Leistung der Beschäftigten zu überwachen. Nach der Rechtsprechung des Bundesarbeitsgerichts (1 ABR 7/15) reicht dafür die objektive Eignung, auf eine Absicht kommt es nicht an. Betriebe mit Betriebsrat werden für Noforgetti deshalb fast immer eine Betriebsvereinbarung schließen.

Als Grundlage empfehlen wir das [Gesamtkonzept „KI-Protokoll“ der GDD](https://www.gdd.de/wp-content/uploads/2026/06/KI-Protokoll_Version_1_2_2026-06-09.pdf) (Version 1.2 vom 9. Juni 2026). Es enthält eine Muster-Betriebsvereinbarung, eine Richtlinie für Betriebe ohne Betriebsrat und einen Verhaltenskodex. Wir übernehmen es hier nicht, die GDD pflegt es selbst. Die folgende Anlage beschreibt Noforgetti so, dass ihr sie an eine solche Vereinbarung hängen könnt.

### Systembeschreibung

| Punkt | Beschreibung |
|---|---|
| System | Noforgetti [Version], Programm für {{os}}, läuft pro Benutzer |
| Hersteller | Siehe [Impressum](https://noforgetti.com/de/#imprint) |
| Zweck | Notizen zu Gesprächen, an denen die nutzende Person selbst teilnimmt |
| Funktionen | Erkennen von Gesprächen, Aufnahme in zwei Spuren, Spracherkennung und Sprechertrennung auf dem Rechner, Notiz als Textdatei, auf Wunsch eine Zusammenfassung |
| Ort der Verarbeitung | Der Rechner der nutzenden Person. Außerhalb nur Zusammenfassungen, wenn ein Cloud-Anbieter freigegeben ist |
| Speicherort | Notizen-Ordner der nutzenden Person. Audio nur befristet |
| Zugriff | Die nutzende Person. Der Hersteller hat keinen Zugriff. Noforgetti selbst gibt dem Arbeitgeber keinen Zugriff; wie bei allen Dateien auf dem Rechner können Administratorrechte, Datensicherungen oder Synchronisierung ihn ermöglichen, deshalb regelt die Vereinbarung das |
| Schnittstellen | Ab Werk keine zu anderen Systemen des Betriebs. Einrichten lassen sich ein beobachteter Ordner und ein Programm, das nach jeder Notiz läuft (`general.watch_folder`, `general.after_note_command`, beide als leer festlegbar). Auf Wunsch ein MCP-Server für KI-Assistenten auf demselben Rechner |

### Funktionen, die sich zur Kontrolle eignen könnten

| Funktion | Was sie speichert oder zeigt | Abschalten oder begrenzen |
|---|---|---|
| Notizen | Wer wann was gesagt hat, mit Zeitstempeln | Kernfunktion. Ablage nur im Notizen-Ordner der nutzenden Person |
| Verlauf | Liste der aufgenommenen Gespräche mit Datum, Uhrzeit und Dauer | Liest nur die Notizen im eigenen Ordner und verschwindet mit ihnen |
| Redeanteile | Anteil der gesprochenen Wörter je Stimme, über der Zusammenfassung einer Notiz | Wird beim Öffnen einer Notiz aus deren Text berechnet, nirgends gespeichert und nicht über mehrere Notizen zusammengezählt. Nicht abschaltbar, deshalb in der Vereinbarung von der Auswertung ausnehmen |
| Sprecher unterscheiden | Trennt die Stimmen auf der Teilnehmerspur anhand von Stimmmerkmalen, nur für dieses Gespräch | Schalter *Sprecher unterscheiden* (`transcription.separate_speakers`). Aus: Es gibt nur „Ich“ und „Teilnehmer“ |
| Stimmen wiedererkennen | Stimmabdruck benannter Personen, deren Name in späteren Gesprächen erscheint, und 90 Tage lang der Sprecher ohne Namen | Standardmäßig aus (`transcription.remember_voices`) |
| Zusammenfassungen und Vorlagen | Kurzfassung, Entscheidungen, Aufgaben, offene Fragen und das Besprochene nach Themen. Eingebaut sind auch die Vorlagen *Bewerbungsgespräch* und *Einzelgespräch*, die bei Titeln wie „Vorstellungsgespräch“ oder „Mitarbeitergespräch“ greifen. Die Vorlage für Bewerbungsgespräche gibt nur wieder, was gesagt wurde, und ist angewiesen, die Person nicht zu bewerten | Beim ersten Start wählbar, auf starken Rechnern vorausgewählt; per Regel festlegbar (`summary.auto`). Die Vereinbarung legt fest, für welche Gespräche sie erlaubt sind. Automatische Zusammenfassungen bei einem Online-Anbieter brauchen vorher die Zustimmung des Benutzers in einem Dialog |
| Fragen | Antworten aus allen eigenen Notizen | Nutzt nur die Notizen der nutzenden Person und denselben Anbieter wie Zusammenfassungen |
| Übersetzen | Übersetzt die Zusammenfassung oder den ganzen Text einer Notiz in eine andere Sprache | Nutzt denselben Anbieter wie Zusammenfassungen; das Ergebnis wird angezeigt, nicht in die Notiz geschrieben |
| MCP-Server | Ein KI-Assistent liest Notizen | Läuft nur, wenn die nutzende Person einen Assistenten dafür einrichtet. Liest nur |
| Startmodus *Immer aufnehmen* | Jedes erkannte Gespräch wird aufgenommen | Standard ist *Erst fragen*. *Nur von Hand* nimmt nur auf Klick auf (`recording.start_mode`) |
| Protokolle | App-, Geräte- und Fehlermeldungen, dazu Uhrzeit und App jedes bemerkten Gesprächs und die Länge der Aufnahme; kein Transkripttext | Nur auf dem Rechner, ab 5 MB rotiert |
| Live-Ansicht | Vorschau auf den Text des laufenden Gesprächs | Nur solange eine Aufnahme läuft |

Die IT kann diese Einstellungen per Regel festlegen, außer dem MCP-Server, der keine Einstellung der App ist (siehe [Noforgetti im Unternehmen verteilen](/de/verteilen/)). Eine festgelegte Einstellung zeigt in der App ein Schloss, und Benutzer können sie nicht ändern. Was für die Einstellungen gilt, die ihr offen lasst, gehört in die Vereinbarung.

### Noforgetti und das GDD-Konzept

Das GDD-Konzept sieht unter anderem eine Zustimmung externer Teilnehmer vor, einen „Not-Aus“, Tabuzonen wie Betriebsratssitzungen, Personal- und BEM-Gespräche, eine Sprechertrennung nur über Kanal oder Metadaten ohne Stimmprofile und eine Aufbewahrung von Audio von höchstens 72 Stunden. So passt Noforgetti dazu:

- Die getrennten Spuren für das eigene Mikrofon und die Gegenseite sind eine Trennung über den Kanal. *Sprecher unterscheiden* trennt die Gegenseite zusätzlich nach Stimmmerkmalen. Wer dem Konzept genau folgen will, schaltet es aus. In Teams, Zoom und Google Meet stehen dann trotzdem Namen an vielen Zeilen, denn *Namen aus dem Gespräch übernehmen* liest aus dem Fenster, wer gerade spricht.
- *Stimmen wiedererkennen* ist standardmäßig aus. Stimmprofile entstehen nur, wenn jemand es einschaltet.
- Der Standard behält Audio 30 Tage. Wer dem Konzept folgen will, setzt `recording.keep_audio_days` auf `0`: Dann wird Audio gelöscht, sobald die Notiz geschrieben ist. Mit `3` bleiben die 72 Stunden, um das Transkript am Ton zu prüfen.
- *Verwerfen*, das Kürzel Strg+Alt+F10 und *Automatik pausieren* sind der Not-Aus.
- Für Tabuzonen eignen sich der Startmodus *Nur von Hand* oder bei wiederkehrenden Terminen das Häkchen „Bei diesem Titel nicht mehr fragen“ auf der Karte zusammen mit *Verwerfen*.
- Die Hinweistexte oben holen die Zustimmung externer Teilnehmer ein.

### Was zwei Aufsichtsbehörden dazu sagen

Das Bayerische Landesamt für Datenschutzaufsicht, zuständig für Unternehmen in Bayern, behandelt in seinem [Tätigkeitsbericht 2025](https://www.lda.bayern.de/media/baylda_report_15.pdf) (Abschnitt 13.1) die Transkription von Videokonferenzen:

- Stimmen für ein Transkript zu trennen ist im Regelfall keine Verarbeitung besonderer Daten nach Art. 9 DSGVO, auch wenn das Programm dafür Stimmmerkmale vergleicht. Es soll niemanden identifizieren.
- Neben der Einwilligung kann ein berechtigtes Interesse die Rechtsgrundlage sein, wenn ihr die Abwägung nachvollziehbar macht. Die Zustimmung nach § 201 StGB braucht ihr trotzdem.
- Transkription pauschal oder dauerhaft einzuschalten ist regelmäßig nicht geboten. Legt den Startmodus deshalb auf *Nur von Hand* oder *Erst fragen* fest (`recording.start_mode`), nicht auf *Immer aufnehmen*.
- Ein Widerspruch muss schon während des Gesprächs wirken. *Pause* hält die Aufnahme an, *Verwerfen* löscht sie. Einzelne Beiträge entfernt ihr danach in der Notiz.

Der Landesbeauftragte für den Datenschutz Baden-Württemberg hat im Juni 2026 einen [Leitfaden zur KI-Transkription von Gemeinderatssitzungen](https://www.baden-wuerttemberg.datenschutz.de/wp-content/uploads/2026/06/Leitfaden-Ki-Transkription-Gemeinderat-260611.pdf) veröffentlicht. Er richtet sich an Gemeinden. Zwei seiner Maßstäbe helfen auch Unternehmen bei der Einordnung:

- Bei der Technik bevorzugt er Systeme im eigenen Haus oder eine abgeschottete Instanz. Noforgetti läuft auf dem Rechner der nutzenden Person.
- Sprecher zu unterscheiden wertet er nicht als Verarbeitung biometrischer Daten, wenn es nur vorübergehend und innerhalb der Sitzung geschieht, keine Profile entstehen und niemand an der Stimme erkannt wird. So arbeitet Noforgetti ab Werk: Es vergibt Nummern für ein einzelnes Gespräch und speichert keine Stimmabdrücke. Namen kommen aus dem Fenster des Gesprächs, dem Kalender oder von der nutzenden Person. Mit *Stimmen wiedererkennen* gilt das nicht mehr, dann braucht ihr in der Regel eine ausdrückliche Einwilligung.

## KI-Verordnung

Noforgetti ist ein KI-System im Sinne der KI-Verordnung (EU) 2024/1689: Es wandelt Sprache mit KI-Modellen in Text um, trennt Stimmen und schreibt auf Wunsch Zusammenfassungen.

- Zweckbestimmung: Notizen zu Gesprächen, an denen die nutzende Person selbst teilnimmt.
- Nicht bestimmt ist Noforgetti für die Bewertung von Leistung oder Verhalten von Beschäftigten, für Entscheidungen über Einstellung, Beförderung, Kündigung oder Aufgabenverteilung und für die Auswahl von Bewerberinnen und Bewerbern (Anhang III Nr. 4). Wer es dafür einsetzt, ändert die Zweckbestimmung und kann damit nach Art. 25 selbst als Anbieter eines Hochrisiko-KI-Systems gelten.
- Noforgetti erkennt keine Emotionen. Emotionserkennung am Arbeitsplatz ist nach Art. 5 Abs. 1 lit. f verboten. Die Redeanteile zählen nur Wörter je Stimme.
- Transkripte geben wieder, was gesagt wurde, ohne die Eingabe oder ihre Bedeutung wesentlich zu verändern. Nach unserer Einschätzung fallen sie damit unter die Ausnahme in Art. 50 Abs. 2.
- Zusammenfassungen sind gekennzeichnet, für Menschen und für Maschinen. Sie stehen in einem eigenen Abschnitt „Zusammenfassung“, dessen letzte Zeile lautet: „KI-Zusammenfassung von [Modell] am [Datum und Uhrzeit]. Bitte vor dem Weitergeben prüfen.“ Ist die Vorlage nicht die Standardvorlage, folgt ihr Name auf die Uhrzeit. Im Kopf der Notiz (Frontmatter) stehen dazu `ai-generated: summary` und `ai-model`. Auch Antworten auf *Fragen* und Übersetzungen tragen im Fenster eine KI-Kennzeichnung. Namen aus dem Teams-Fenster trägt Noforgetti selbst ein (abschaltbar), andere Namen für nummerierte Sprecher schlägt es nur vor und setzt sie auf Klick.

## Fragen und Kontakt

Fragen zu diesen Unterlagen beantworten wir unter [hello@noforgetti.com](mailto:hello@noforgetti.com). Sicherheitslücken meldet ihr vertraulich über [GitHub](https://github.com/noforgetti/noforgetti/security/advisories/new). Wer hinter Noforgetti steht, steht im [Impressum](https://noforgetti.com/de/#imprint).

Das ist eine Information, keine Rechtsberatung. Ob und wie ihr Noforgetti einsetzen dürft, hängt von euren Gesprächen, Verträgen und Regeln ab. Prüft das mit eurem Datenschutzbeauftragten und, wo nötig, mit einer Anwältin oder einem Anwalt.
