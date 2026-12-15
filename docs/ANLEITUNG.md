# Noforgetti-Anleitung

[← Zurück zur README](../README.de.md) · [English](GUIDE.md)

> [!NOTE]
> Noforgetti ist ein Fork von [**teams-meeting-scribe**](https://github.com/edandersen/teams-meeting-scribe) von **Ed Andersen**. Die Anruferkennung, die Aufnahme in zwei Spuren, die Whisper-Anbindung und der Echofilter stammen von ihm. Dieser Fork ergänzt einen Installationsassistenten mit signierten Updates, eine Karte, die vor dem Behalten einer Aufnahme fragt, die Erkennung von 20 weiteren Meeting-, Telefonie- und Chat-Apps und von Calls im Browser, ein Hauptfenster mit Meeting-Verlauf, Notizansicht und optionalen Zusammenfassungen, fünf weitere Sprachmodelle (Parakeet, Cohere Transcribe, Canary, SenseVoice, Omnilingual), eine deutsche Oberfläche und Schutz vor verlorenen Aufnahmen. Mehr unter [Danksagung](#danksagung).

## Warum

Die eingebaute Transkription in Teams hängt von Lizenzen, Richtlinien im Tenant und davon ab, dass der Organisator sie einschaltet. Cloud-Dienste für Meeting-Notizen schicken deine Aufnahmen auf fremde Server. Noforgetti geht einen anderen Weg:

- **Es läuft von selbst.** Du trittst einem Call bei, die Aufnahme beginnt, und eine kleine Karte fragt, ob sie bleiben soll. Du legst auf, kurz danach liegt die Notiz im Ordner. Du musst an nichts denken.
- **Es weiß, wer gesprochen hat.** Dein Mikrofon und die anderen Teilnehmer landen auf getrennten Spuren. Jede Zeile ist deshalb mit *Ich* oder *Teilnehmer* beschriftet, ganz ohne Sprechererkennung per KI.
- **Es bleibt auf deinem PC.** Die Spracherkennung läuft lokal. Nach dem einmaligen Download des Modells funktioniert alles offline.
- **Die Notizen gehören dir.** Schlichtes Markdown mit YAML-Frontmatter, passend für Obsidian, ein Wiki oder jeden Texteditor.

## Funktionen

<table>
<tr>
<td width="33%" valign="top">

**Automatische Aufnahme**<br>
Erkennt Anrufe in den Apps von Teams, Zoom, Webex und GoTo, in Telefonie- und Chat-Apps (3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram, Discord) sowie in Teams, Google Meet, Zoom, Webex, 3CX und WhatsApp in Edge, Chrome oder Firefox. Jede App lässt sich unter Aufnahme abschalten. Startet nach etwa 4 s und stoppt etwa 12 s nach dem Call.

</td>
<td width="33%" valign="top">

**Wer hat was gesagt**<br>
Zwei Spuren, *Ich* und *Teilnehmer*. Was dein Mikrofon von den Lautsprechern mitschneidet, wird durch einen Vergleich beider Transkripte entfernt.

</td>
<td width="33%" valign="top">

**Lokale Spracherkennung**<br>
Sechs Modelle: Parakeet Ultra (Standard, schnell auf jedem Prozessor, 25 europäische Sprachen), Cohere Transcribe und Canary (fest auf die Sprache der Meetings eingestellt), Whisper (Grafikkarte über Vulkan oder Prozessor, 99 Sprachen), SenseVoice für Chinesisch, Kantonesisch, Japanisch und Koreanisch sowie Omnilingual für Sprachen, die die anderen nicht können.

</td>
</tr>
<tr>
<td valign="top">

**Markdown-Notizen**<br>
Eine Notiz pro Call mit Frontmatter, Zeitstempeln und Sprecher, in einem beliebigen Ordner oder Obsidian-Vault. Auch lange Calls bleiben in einer Notiz.

</td>
<td valign="top">

**Aufnahmen gehen kaum verloren**<br>
Absturzsichere WAV-Dateien, Wiederherstellung beim nächsten Start, Weiteraufnahme nach einem Headset-Ausfall, Warnung bei stummem Mikrofon.

</td>
<td valign="top">

**Installiert und aktualisiert sich selbst**<br>
Eine EXE mit Installationsassistent und Deinstallationsdialog, pro Benutzer, ohne Adminrechte. Neue Versionen werden über SHA-256 und eine ECDSA-Signatur geprüft und nach dem Meeting installiert.

</td>
</tr>
<tr>
<td valign="top">

**Du entscheidest bei jedem Call**<br>
Eine kleine Karte fragt, ob die Aufnahme bleiben soll, merkt sich wiederkehrende Termine und wird danach zur Pille mit Zeit, Stopp und Verwerfen. Ein Satz für den Chat ist einen Klick entfernt.

</td>
<td valign="top">

**Meeting-Verlauf und Notizen**<br>
Alle Meetings nach Tagen, Suche in jeder Notiz, Wiedergabe, Kopieren, Zusammenfassen und Löschen. Notizen öffnen sich im Fenster, mit anklickbaren Zeiten und einem Editor. Behaltenes Audio liegt als Mono-AAC vor, etwa 45 MB pro Stunde, und wird nach 30 Tagen gelöscht.

</td>
<td valign="top">

**Deutsch und Englisch, hell und dunkel**<br>
Menüs, Fenster, Notizen und Sprecherbezeichnungen. Folgt der Anzeigesprache und dem App-Design von Windows, oder du stellst die Sprache in der App ein.

</td>
</tr>
<tr>
<td valign="top">

**Fernsteuerung**<br>
`--start-recording`, `--stop-recording` und `--toggle-recording` für Tastenkürzel, Stream Deck oder AutoHotkey.

</td>
<td valign="top">

**Zusammenfassungen auf Wunsch**<br>
Standardmäßig aus. Entscheidungen, Aufgaben und offene Fragen oben in der Notiz, erstellt auf diesem PC mit Ollama, mit deinem ChatGPT-Abo oder mit einem API-Schlüssel für Claude, OpenAI, Gemini, Mistral, OpenRouter und weitere.

</td>
<td valign="top">

**Bereit für die Verteilung**<br>
Stilles `--install` und `--uninstall` für RMM und Intune, vorbereitete Einstellungen, Updates zentral steuerbar.

</td>
</tr>
</table>

## Screenshot

<p align="center">
  <img src="images/app-history-light-de.png" alt="Noforgetti-Fenster, Seite Verlauf: drei Meetings als eigene Karten, nach Tagen gruppiert, jeweils mit Uhrzeit, Dauer und einem Auszug aus dem Transkript; eines mit dem Hinweis Zusammenfassung, einem Audioplayer und, unter der Maus, den Knöpfen Neu zusammenfassen, Kopieren und Löschen" width="760">
  <br>
  <sub>Das Noforgetti-Fenster mit dem Meeting-Verlauf. Ein Linksklick auf das Symbol im Infobereich öffnet es.</sub>
</p>

<details>
<summary><b>Weitere Screenshots</b> (Aufnahme, Spracherkennung, Zusammenfassung, Allgemein, Datenschutz, Info)</summary>
<br>

| Aufnahme | Spracherkennung |
|---|---|
| <img src="images/window-de-recording.png" alt="Aufnahme, Schritt 1: Lautsprecher und Mikrofon, kurze Aufnahmen ignorieren, Audio behalten, Audio automatisch löschen" width="420"> | <img src="images/window-de-speech.png" alt="Spracherkennung, Schritt 2: Sprache der Meetings, darunter eine Karte je Modell (Parakeet, Cohere Transcribe, Canary, Whisper) mit Größe und Balken für Genauigkeit und Tempo; das gewählte Modell ist blau umrandet" width="420"> |
| **Zusammenfassung** | **Allgemein** |
| <img src="images/window-de-summary.png" alt="Zusammenfassung, Schritt 3: Schalter für automatische Zusammenfassungen und zum Öffnen der fertigen Zusammenfassung, Anbieter Ollama, ChatGPT und Claude, ChatGPT ausgewählt und nicht angemeldet, mit Weiter mit ChatGPT und Nutzung verwalten" width="420"> | <img src="images/window-de-general.png" alt="Allgemein: Transkript-Ordner, Sprache der App, Erscheinungsbild (System, Hell, Dunkel), Mit Windows starten, Benachrichtigungen" width="420"> |
| **Datenschutz** | **Info** |
| <img src="images/window-de-privacy.png" alt="Datenschutz: Hinweis zur Einwilligung, Erinnerung beim Aufnahmestart, Hinweistext für den Meeting-Chat" width="420"> | <img src="images/window-de-about.png" alt="Info: Version, Link zur Website, die Einladung zum Unterstützen, Updates, Projektseite, Protokoll, Einstellungsdatei und Dank" width="420"> |

</details>

## Schnellstart

1. **Lade** die Datei für deinen PC aus der [neuesten Version](https://github.com/noforgetti/noforgetti/releases/latest) herunter: `Noforgetti-<Version>-x64.exe` für die meisten PCs (Intel oder AMD), `Noforgetti-<Version>-arm64.exe` für Windows on ARM (etwa Laptops mit Snapdragon). Im Zweifel x64: Das läuft auch auf ARM, emuliert, und wechselt beim nächsten Update selbst auf die schnellere ARM-Version.
2. **Doppelklicke die Datei.** Der Installationsassistent öffnet sich. Leg fest, ob Noforgetti mit Windows starten soll (standardmäßig an) und ob du eine Verknüpfung auf dem Desktop möchtest, und klicke auf **Installieren**. Das Programm kopiert sich nach `%LOCALAPPDATA%\Programs\Noforgetti` und legt einen Eintrag im Startmenü und unter *Installierte Apps* an. Adminrechte brauchst du dafür nicht. Ohne Installation geht es mit **Ohne Installation starten**.
3. **Klicke auf Fertig** und lass dabei *Noforgetti jetzt starten* eingeschaltet. Beim ersten Start fragt das Fenster zwei Dinge: wo deine Notizen liegen sollen und was passieren soll, wenn ein Call beginnt. Danach zeigt es den Download des Sprachmodells und wie das Symbol in der Taskleiste sichtbar bleibt. Klick auf **Los geht's** und tritt einem Call bei.

<p align="center">
  <img src="images/setup-de.png" alt="Noforgetti Setup: Noforgetti installieren, mit Schaltern für Mit Windows starten und eine Verknüpfung auf dem Desktop, dazu die Knöpfe Ohne Installation starten, Abbrechen und Installieren" width="480">
</p>

Schon installiert? Ein Doppelklick auf eine neuere `Noforgetti-<Version>-….exe` bietet im selben Fenster **Noforgetti X auf Y aktualisieren** an. Einstellungen und Transkripte bleiben erhalten. Läuft gerade eine Aufnahme oder Transkription, wartet das Update und installiert sich, sobald das Meeting fertig ist.

> [!IMPORTANT]
> Die EXE hat keine Authenticode-Signatur. Windows SmartScreen meldet deshalb *Der Computer wurde durch Windows geschützt* und einen unbekannten Herausgeber. Klicke auf **Weitere Informationen** und dann auf **Trotzdem ausführen**. Ob du die echte Datei hast, siehst du am SHA-256-Wert in den Release-Notizen oder an der [Signatur](#release-signaturen-prüfen):
>
> ```powershell
> Get-FileHash .\Noforgetti-1.0.0-x64.exe -Algorithm SHA256
> ```

> [!TIP]
> Das Sprachmodell (bei Parakeet etwa 670 MB) wird im Hintergrund geladen, sobald Noforgetti läuft. Den Fortschritt zeigen das Fenster beim ersten Start und die Statuszeile im Menü des Symbols. So wartet dein erstes Meeting nicht auf den Download.

Das Symbol im Infobereich zeigt die vier Balken des Logos in voller Höhe wie die Symbole von Windows: violett auf heller, limettengrün auf dunkler Taskleiste. Jeder Zustand hat eine eigene Form, man erkennt ihn also auch ohne Farbe; beim Darüberfahren steht er im Tooltip.

| Symbol | Zustand |
|---|---|
| Balken | Bereit, wartet auf einen Call |
| Bewegte Balken mit rotem Punkt | Nimmt auf (der Tooltip zeigt die Dauer) |
| Balken mit offenem Ring | Transkribiert oder fasst zusammen |
| Pause-Zeichen | Automatik pausiert |
| Warndreieck | Etwas braucht deine Aufmerksamkeit (Details im Tooltip oder Menü) |

Ein Linksklick öffnet das [Noforgetti-Fenster](#hauptfenster), ein Rechtsklick das Menü:

| Menüpunkt | Funktion |
|---|---|
| **Noforgetti öffnen** | Das Fenster mit deinem Meeting-Verlauf. Ein Klick auf die Meldung *Meeting-Notiz gespeichert* öffnet es ebenfalls |
| *Statuszeile* | Was Noforgetti gerade tut, auch den Fortschritt von Downloads |
| **Update X.Y.Z installieren** | Erscheint nur, wenn eine neuere Version gefunden wurde |
| **Aufnahme jetzt starten / beenden** | Manuell, unabhängig von der Erkennung |
| **Automatik pausieren** | Keine automatische Aufnahme, bis du den Haken wieder entfernst |
| **Hinweis für Teilnehmer kopieren** | Legt einen fertigen Satz in die Zwischenablage |
| **Letzte Notiz öffnen** | Die zuletzt geschriebene Notiz seit dem Start von Noforgetti, im Fenster. Gibt es noch keine, den Transkript-Ordner |
| **Feedback senden …** | Öffnet das Feedback-Fenster: ein Problem melden, Lob loswerden oder eine Idee vorschlagen |
| **Beenden** | Bietet an, eine laufende Aufnahme vorher zu stoppen und zu transkribieren |

Im Menü steht nur, was du während oder direkt nach einem Call brauchst. Die Ordner (Notizen auf der Seite *Verlauf*, Aufnahmen auf der Seite *Aufnahme*), Datei-Import, Einstellungen, Autostart, Updates und Protokoll findest du im Fenster.

## Wenn ein Call beginnt

Was dann passiert, stellst du unter **Aufnahme › Wenn ein Call beginnt** ein:

| Modus | Was passiert |
|---|---|
| **Jedes Mal fragen** (Standard) | Die Aufnahme startet sofort, damit der Anfang nicht fehlt. Unten rechts fragt eine kleine Karte *Aufnehmen* oder *Nicht aufnehmen*. |
| **Immer aufnehmen** | Jeder erkannte Call wird aufgenommen und transkribiert. |
| **Nur von Hand** | Nichts wird automatisch aufgenommen. Du startest die Aufnahme mit **Aufnahme jetzt starten** im Menü oder mit [`--start-recording`](#fernsteuerung). |

<p align="center">
  <img src="images/card-de.png" alt="Karte im Stil von Noforgetti: Call erkannt, Kundentermin – Netzlaufwerke, Dieses Meeting transkribieren? Die Aufnahme läuft schon mit, es geht nichts verloren. Knöpfe Aufnehmen und Nicht aufnehmen, ein Schalter Bei diesem Termin nicht mehr fragen und ein Link Hinweis für den Chat kopieren" width="360">
</p>

- **Nicht aufnehmen** löscht alles, was bisher aufgenommen wurde, transkribiert wird nichts. Antwortest du nicht, läuft die Aufnahme weiter, und nach 20 Sekunden wird die Karte zur Pille mit Zeit, **Stopp** (beenden und transkribieren) und **Verwerfen**. Verwerfen löscht den ganzen Call, auch spät im Gespräch.
- **Bei diesem Termin nicht mehr fragen** merkt sich deine Antwort für Meetings mit demselben Titel. Wiederkehrende Termine werden dann ohne Karte immer oder nie aufgenommen. Unter **Aufnahme › Gemerkte Termine** siehst du, wie viele es sind, und kannst sie zurücksetzen.
- Karte und Pille nehmen der Meeting-App nie den Fokus weg. Sie sehen aus wie Noforgetti und nicht wie eine Windows-Benachrichtigung, deshalb erscheinen sie auch bei „Nicht stören“ und während du präsentierst. Ist die **Aufnahme-Anzeige** aus, erscheint nach *Aufnehmen* und bei *Immer aufnehmen* keine Pille. Die Karte fragt trotzdem.
- Andere Meldungen (*Meeting-Notiz gespeichert*, *Zusammenfassung fertig*, Updates, Probleme) erscheinen als dieselbe kleine Karte über der Pille. Sie schließen sich nach ein paar Sekunden, aber nicht, solange die Maus darauf steht. Unter **Allgemein › Benachrichtigungen** schaltest du sie ab.

## Hauptfenster

Ein Linksklick auf das Symbol im Infobereich öffnet das Noforgetti-Fenster. Es ist eine Webseite, die Microsoft Edge WebView2 anzeigt (unter Windows 11 schon dabei). Sie kommt aus der EXE selbst (`https://app.noforgetti/`), nie aus dem Internet. Das Fenster folgt dem hellen oder dunklen App-Design von Windows und der Sprache der App. Schließen blendet es nur aus, Noforgetti läuft im Infobereich weiter. Fehlt WebView2, öffnet sich stattdessen das klassische Fenster mit denselben Seiten, aber weniger Anbietern für Zusammenfassungen.

Einstellungen werden gespeichert, sobald du sie änderst, einen OK-Knopf gibt es nicht. Läuft gerade eine Aufnahme oder Transkription, gelten die neuen Einstellungen, sobald sie fertig ist.

Nach dem **Verlauf** folgen die Seiten dem Weg eines Meetings, und jede Seite sagt, wo ihr Schritt läuft:

| Schritt | Seite | Wo es läuft |
|---|---|---|
| 1. Den Call in zwei Spuren aufnehmen | **Aufnahme** | Auf diesem PC |
| 2. Aus der Aufnahme Text machen | **Spracherkennung** | Immer auf diesem PC, auch offline. Das Audio verlässt ihn nie |
| 3. Zusammenfassen (optional) | **Zusammenfassung** | Auf diesem PC mit Ollama, mit deinem ChatGPT-Abo (OpenAI) oder mit einem API-Schlüssel bei einem Anbieter deiner Wahl. Bei den letzten beiden geht das Transkript an diesen Anbieter, außer es ist dein eigener Server auf diesem PC |

**Allgemein**, **Datenschutz** und **Info** enthalten den Rest: Transkript-Ordner, Sprache der App, Autostart, Benachrichtigungen, den Hinweis für Teilnehmer, Updates, Protokoll und Einstellungsdatei.

**Verlauf** zeigt jedes Meeting, zu dem Noforgetti eine Notiz geschrieben hat, das neueste zuerst und nach Tagen gruppiert: Titel, Beginn, Dauer, die Zahl der Aufnahmen, falls ein Call geteilt wurde, und die ersten Zeilen des Transkripts. Meetings mit Zusammenfassung tragen den Hinweis *Zusammenfassung*. Die Liste wird aus den Notizen in deinem Transkript-Ordner gelesen. Es gibt also keine Datenbank, die mit deinen Dateien auseinanderlaufen könnte.

| Element | Funktion |
|---|---|
| Suchfeld (oben in der Seitenleiste, `Strg+F`) | Durchsucht die Titel und den ganzen Text jeder Notiz und hebt die Treffer hervor |
| **Datei transkribieren…** | Macht aus einer vorhandenen WAV-, MP3-, M4A-, AIFF- oder WMA-Datei eine Notiz |
| **Ordner öffnen** | Öffnet den Ordner mit den Notizen |
| Wiedergabeknopf und Zeitleiste | Spielt das Meeting ab, beide Spuren gleichzeitig. Ein Klick in die Leiste oder Ziehen springt an eine andere Stelle. Nur sichtbar, wenn das Audio behalten wurde |
| **Zusammenfassen** | Schreibt eine [Zusammenfassung](#zusammenfassungen) in die Notiz, *Neu zusammenfassen* ersetzt sie |
| Transkript kopieren | Legt den gesprochenen Text in die Zwischenablage, eine Zeile pro Wortbeitrag |
| Löschen | Verschiebt nach einer Rückfrage die Notiz und ihre Audiodateien in den Papierkorb |

Ein Klick auf den Titel eines Meetings öffnet seine Notiz im Fenster. Die Leseansicht zeigt oben die Zusammenfassung und darunter das Gespräch mit Sprechern und Uhrzeiten. Wurde das Audio behalten, spielt ein Klick auf eine Uhrzeit das Meeting ab dieser Stelle ab. **Zusammenfassung kopieren** behält die Formatierung für Outlook oder Teams. **Bearbeiten** wechselt in einen Texteditor, der beim Tippen speichert und alles, was du nicht anfasst, so lässt, wie es war, auch Frontmatter und Obsidian-Callouts. **Als Datei öffnen** öffnet die Markdown-Datei in deinem Standardprogramm.

Unter **Allgemein › Sprache der App** wählst du zwischen *Automatisch (Windows)*, *Deutsch* und *English*. Mehr dazu in der FAQ unter [Wie stelle ich die Sprache um?](#probleme-und-häufige-fragen)

## So funktioniert es

```mermaid
flowchart LR
    A["Call erkannt"] --> B["Zwei WAV-Spuren aufnehmen<br/>Systemton + Mikrofon"]
    B --> C["Jede Spur in<br/>16 kHz mono umwandeln"]
    C --> D{"Modell"}
    D -->|"Parakeet, Cohere, Canary"| E["Silero VAD + sherpa-onnx<br/>Prozessor"]
    D -->|"Whisper"| F["whisper.cpp<br/>Grafikkarte oder Prozessor"]
    E --> G["Echofilter<br/>entfernt Doppelungen im Mikrofon"]
    F --> G
    G --> H["Markdown-Notiz<br/>in deinem Ordner"]
    G -.->|"Audio behalten"| I["AAC .m4a<br/>neben den Notizen"]
    H -.->|"optional"| S["Zusammenfassung in der Notiz<br/>Ollama, ChatGPT oder API-Schlüssel"]
    H -.->|"optional"| J["Dein Befehl nach der Notiz"]
```

**Erkennung.** Alle 2 Sekunden stellt Noforgetti Windows zwei Fragen. Hält eine der Apps aus der Liste (Teams, Zoom, 3CX, WhatsApp und die anderen) eine aktive Aufnahmesitzung auf einem Mikrofon? Meldet die Mikrofon-Anzeige im Datenschutz von Windows, dass eine davon das Mikrofon gerade benutzt? Eine der beiden Antworten genügt. Store-Apps wie das neue Teams, 3CX oder WhatsApp werden am Paketnamen erkannt, das laufende Programm verrät dann, welche App es ist; Desktop-Programme werden am Namen der EXE erkannt, und der Eintrag aus dem Datenschutz zählt nur, solange die App wirklich läuft. Bei den Apps schaut keine der beiden Prüfungen auf ein Fenster, ein Update der App kann die Erkennung also nicht kaputt machen.

Browser nutzen das Mikrofon auch fürs Diktieren oder für Sprachnachrichten. Ein Browser (Edge, Chrome, Firefox, Brave, Opera, Vivaldi oder Arc) startet deshalb nur dann eine Aufnahme, wenn eines seiner Fenster nach einem Call in Teams, Google Meet, Zoom, Webex, 3CX oder WhatsApp aussieht. Läuft der Call, hält ihn das Mikrofon allein am Laufen, auch wenn der Meeting-Tab nicht mehr im Vordergrund ist.

```mermaid
stateDiagram-v2
    direction LR
    [*] --> Wartet
    Wartet --> Aufnahme : eine Meeting-App nutzt das Mikrofon bei 2 Prüfungen in Folge
    Aufnahme --> Wartet : Mikrofon 6 Prüfungen in Folge frei
    Aufnahme --> Aufnahme : Headset weg, Teil gesichert, weiter auf neuem Gerät
    Wartet --> Pausiert : Automatik pausieren
    Pausiert --> Wartet : fortsetzen
```

Ist der Call vorbei, kommt die Aufnahme in eine Warteschlange und wird im Hintergrund transkribiert, während Noforgetti schon auf den nächsten Call wartet. Mehrere Meetings direkt hintereinander werden nacheinander abgearbeitet.

**Zwei Spuren.** Die Mikrofonspur bist du, der Systemton (Loopback) sind alle anderen. Hörst du über Lautsprecher, nimmt dein Mikrofon die anderen mit auf und derselbe Satz landet auf beiden Spuren. Noforgetti vergleicht beide Transkripte und wirft die Kopie aus dem Mikrofon weg.

**Titel des Meetings.** Er stammt aus der Titelleiste der App, die das Mikrofon nutzt. Ein Teams-Fenster im Hintergrund kann also keinem Zoom-Call seinen Namen geben. Teile wie *Besprechung beitreten* oder *Microsoft Teams* werden übersprungen, bei Browsern fallen Browsername und Profil weg. Findet sich nichts Brauchbares, heißt die Notiz *Teams Meeting*, *Zoom-Meeting*, *Webex-Meeting* oder im Browser *Online-Meeting*. Telefonie- und Chat-Apps zeigen im Fenster nur ihren eigenen Namen, ihre Anrufe heißen deshalb immer nach der App: *3CX-Anruf*, *WhatsApp-Anruf* und so weiter.

### Eine fertige Notiz

Notizen landen als `Meetings\<yyyy-MM>\<yyyy-MM-dd HHmm> <Titel>.md` in deinem Transkript-Ordner, eine Notiz pro Call, benannt nach der Uhrzeit, zu der er begann. Wird ein Call in mehrere Aufnahmen geteilt (ein Headset fällt aus, oder der Call ist sehr lang), hängt Noforgetti die weiteren als neue Abschnitte an dieselbe Notiz.

```markdown
---
type: meeting
title: "Kickoff Website-Relaunch"
date: 2026-12-10
start: 14:00
end: 14:31
duration: 31m
source: noforgetti
tags:
  - meeting
  - teams
  - auto-transcribed
---

# Kickoff Website-Relaunch

> [!info] Aufgenommen 2026-12-10 14:00–14:31 (31m) · lokal transkribiert mit `Parakeet TDT 0.6B Ultra`

## Transkript

**[00:00:04] Teilnehmer:** Hallo zusammen, danke fürs Kommen. Heute wollen wir festlegen, was in die erste Version gehört.

**[00:00:16] Ich:** Passt. Ich habe einen Entwurf der Sitemap dabei und teile kurz meinen Bildschirm.

**[00:00:31] Teilnehmer:** Gut. Fangen wir mit der Navigation an, die Blog-Migration nehmen wir uns nächste Woche vor.
```

Die Info-Zeile nennt das Modell, das transkribiert hat, zum Beispiel `Parakeet TDT 0.6B Ultra`, `Cohere Transcribe`, `Canary 1B v2` oder `Whisper LargeV3Turbo`. Ist **Audio behalten** eingeschaltet, bekommt das Frontmatter zusätzlich eine Liste `audio:` mit den `.m4a`-Dateien.

## Welches Modell?

Die Seite **Spracherkennung** bietet sechs Modelle an. Jede Karte bewertet Genauigkeit und Tempo von 1 bis 5, dargestellt als Balken mit einem Wort dazu. Ein Modell wird einmalig im Hintergrund geladen, sobald du es auswählst. Fortschritt und Tempo zeigt die Seitenleiste.

| | **Parakeet** (Standard) | **Cohere Transcribe** | **Canary** | **Whisper** |
|---|---|---|---|---|
| Hinweis in der App | Empfohlen | Am genauesten | Sprache fest | Grafikkarte |
| Modell | Parakeet TDT 0.6B Ultra, int8 | Cohere Transcribe, int8 | Canary 1B v2, int8 | OpenAI Whisper Large V3 Turbo oder Small |
| Läuft auf | Prozessor, über [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Prozessor, über sherpa-onnx | Prozessor, über sherpa-onnx | Grafikkarte über Vulkan, sonst Prozessor, über [Whisper.net](https://github.com/sandrohanea/whisper.net) / whisper.cpp |
| Download | etwa 670 MB | etwa 2,9 GB | etwa 1,4 GB | 1,5 GB (Turbo) oder 466 MB (Small) |
| Sprachen | 25 europäische Sprachen, je Abschnitt selbst erkannt; lässt sich nicht festlegen | 14: de, en, fr, es, it, nl, pl, pt, el, zh, ja, ko, vi, ar; fest auf die Sprache der Meetings eingestellt | de, en, es, fr; fest auf die Sprache der Meetings eingestellt | 99; fest einstellen oder mit `auto` erkennen lassen |
| Genauigkeit / Tempo | 4 / 5 | 5 / 2 | 4 / 2 | 3 / 3 |
| Gut zu wissen | Erfindet keinen Text. Bei schlechter Leitung kommt mal ein Satz auf Englisch. | Wechselt nie die Sprache. Braucht 16 GB Arbeitsspeicher und ist auf dem Prozessor etwa 4-mal langsamer als Parakeet. | Wechselt nie die Sprache. Glättet undeutliche Stellen eher, statt Lücken zu lassen. | Gut bei sauberem Ton. Bei schlechter Verbindung kann es die Sprache wechseln oder Text erfinden, auch wenn die Sprache fest eingestellt ist. |

**Für Sprachen, die diese vier nicht abdecken,** gibt es zwei weitere Modelle:

| | **SenseVoice Small** | **Omnilingual ASR 1B** |
|---|---|---|
| Hinweis in der App | Asiatische Sprachen | 1.600 Sprachen |
| Von | Alibabas Tongyi Lab ([SenseVoice](https://github.com/FunAudioLLM/SenseVoice)) | Meta ([Omnilingual ASR](https://github.com/facebookresearch/omnilingual-asr)) |
| Download | etwa 240 MB | etwa 790 MB (ein Archiv, das Noforgetti entpackt; entpackt etwa 1 GB) |
| Sprachen | Chinesisch, Kantonesisch, Japanisch, Koreanisch, Englisch; erkennt sie selbst, lässt sich auf eine festlegen | über 1.600, z. B. Arabisch, Hindi, Türkisch, Persisch, Thai, Vietnamesisch; erkennt sie selbst |
| Genauigkeit / Tempo | 4 / 5 | 3 / 3 |
| Gut zu wissen | Sehr schnell (Echtzeitfaktor etwa 0,04), etwa 0,4 GB Arbeitsspeicher, mit Satzzeichen und Ziffern. Macht aus europäischen Sprachen Unsinn. | Erfindet keinen Text, schreibt aber klein, ohne Satzzeichen und Zahlen ausgeschrieben. Etwa 2 GB Arbeitsspeicher, Echtzeitfaktor etwa 0,27. Die Dateien aus dem Archiv werden gegen feste SHA-256-Werte geprüft. |

**Sprache der Meetings.** Die Einstellung oben auf der Seite (`Transcription.Language`) wirkt je nach Modell anders. Parakeet ignoriert sie. Cohere und Canary halten sich fest daran. Steht sie auf *Automatisch erkennen* oder auf einer Sprache, die sie nicht kennen, nehmen sie die Sprache der App (Deutsch oder Englisch). Whisper schreibt in dieser Sprache oder erkennt sie bei *Automatisch erkennen* selbst. SenseVoice hält sich daran, wenn es eine seiner Sprachen ist, und erkennt sonst selbst unter ihnen; Omnilingual ignoriert sie. Die Liste in der App bietet Deutsch, Englisch, Französisch, Spanisch, Italienisch, Niederländisch, Polnisch, Portugiesisch, Russisch, Ukrainisch, Türkisch, Arabisch, Hindi, Chinesisch, Japanisch und Koreanisch an. Andere Sprachcodes lassen sich in der `config.json` eintragen.

**Zwei Anpassungen für Cohere.** sherpa-onnx erlaubt Cohere höchstens 6 Tokens pro Sekunde Audio. Schnelle Sprache wurde dadurch mitten im Wort abgeschnitten, deshalb hängt Noforgetti an jeden Sprachabschnitt 0,2 s Stille davor und 2 s danach. Außerdem erfindet Cohere bei kurzen Geräuschen gern Floskeln, darum fallen Abschnitte unter 0,8 s weg. Ein einzelnes kurzes „ja“ kann dabei verloren gehen.

**Heruntergeladene Modelle.** Die Karte *Heruntergeladene Modelle* zeigt, wie viel Platz ungenutzte Modelle belegen. **Ungenutzte löschen** entfernt alle Modelldateien, die das gewählte Modell nicht braucht. Die kleine Datei `silero_vad.onnx`, die Parakeet, Cohere und Canary gemeinsam nutzen, bleibt. Ein gelöschtes Modell wird neu geladen, wenn du es wieder auswählst.

**Umstieg von Parakeet v3.** Installationen, die auf Parakeet stehen, wechseln automatisch zu Parakeet TDT 0.6B Ultra und laden dafür einmalig etwa 670 MB. Der alte Ordner `sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8` bleibt liegen, bis du auf **Ungenutzte löschen** klickst.

**Zwei echte Anrufe.** Alle vier Modelle liefen auf zwei echten Teams-Anrufen, einem sauberen auf Deutsch und einem 85 Sekunden langen mit stockender Verbindung, auf einem Laptop (Intel Core Ultra 7 258V, 4 Threads). Der Echtzeitfaktor ist die Rechenzeit geteilt durch die Länge der Aufnahme: Kleiner ist schneller, und 0,05 heißt, dass eine Stunde Audio etwa 3 Minuten braucht.

| Modell | Echtzeitfaktor | Was auffiel |
|---|---|---|
| Parakeet TDT 0.6B Ultra | 0,05–0,07 | Die wenigsten Zeilen in falscher Sprache unter den Parakeet-Versionen (2, 1 und 5 auf drei Spuren, gegenüber 6, 1 und 11 bei v3). Hat nie Text erfunden. |
| Cohere Transcribe | 0,15–0,23 | Kein Sprachwechsel. Die genaueste Wortwahl bei deutlicher Sprache. |
| Canary 1B v2 | 0,15–0,22 | Kein Sprachwechsel, hat beim stockenden Anruf aber flüssiges Deutsch erfunden. |
| Whisper Large V3 Turbo, auf der Intel-Arc-Grafik | 0,13–0,31 | Am besten beim sauberen Anruf. Beim stockenden Anruf wechselte es in 15 von 22 Abschnitten ins Isländische, obwohl Deutsch fest eingestellt war. |

> [!NOTE]
> Zwei Anrufe auf einem Rechner sind kein Benchmark im eigentlichen Sinn. Ebenfalls getestet und nicht aufgenommen: Qwen3-ASR 0.6B und 1.7B (ohne feste Sprache kamen Chinesisch, Tschechisch, Arabisch und anderes heraus, dazu der schwächste Wortschatz) und Canary 180M Flash (schwacher Wortschatz, Schleifen).

**Welches nehmen?** Für die meisten Meetings passt Parakeet: schnell auf jedem PC, und es erfindet keinen Text. Cohere liefert die genaueste Wortwahl, wenn du warten kannst und 16 GB Arbeitsspeicher hast. Canary hält Deutsch, Englisch, Spanisch oder Französisch fest und ist halb so groß wie Cohere. Für Chinesisch, Kantonesisch, Japanisch oder Koreanisch nimm SenseVoice, für Sprachen, die keines davon kann, Omnilingual oder Whisper mit Grafikkarte. Du kannst jederzeit wechseln.

**Eigene Whisper-Modelle.** Die App bietet Large V3 Turbo und Small an. `Transcription.Model` nimmt auch die übrigen ggml-Namen (`Tiny`, `Base`, `Medium`, `LargeV3`, …) oder den vollständigen Pfad zu einer ggml-Datei (`.bin`), zum Beispiel ein auf Deutsch nachtrainiertes Whisper-Modell, das nach ggml umgewandelt wurde.

## Zusammenfassungen

Noforgetti kann eine kurze Zusammenfassung in die Notiz schreiben: zwei bis vier Sätze, Entscheidungen, Aufgaben als Checkliste und offene Fragen. Das ist optional und standardmäßig aus. Eingerichtet wird es auf der Seite **Zusammenfassung** im Fenster. Dort wählst du auch, wo zusammengefasst wird:

| Auswahl | So läuft es | Verlässt das Transkript deinen PC? |
|---|---|---|
| **Lokal mit Ollama** (Standard) | Ein lokales Modell über [Ollama](https://ollama.com). Voreingestellt sind die Adresse `http://localhost:11434` und das Modell `qwen2.5:7b`. Installiere Ollama und führe einmalig `ollama pull <Modell>` aus. Lange Meetings werden in Teilen zusammengefasst und dann zusammengeführt. | Nein |
| **ChatGPT** (dein Abo) | Dein ChatGPT-Abo (Go, Plus, Pro oder Business; bei Business muss dein Admin zustimmen), über OpenAIs *Sign in with ChatGPT* für Open-Source-Apps, die lokal laufen. Ohne API-Schlüssel und ohne Zusatzkosten. Mehr dazu [weiter unten](#zusammenfassungen-mit-deinem-chatgpt-abo). | **Ja, es geht an OpenAI** |
| **Mit API-Schlüssel** | Ein Anbieter deiner Wahl, bezahlt wird dort nach Nutzung. Mehr dazu [weiter unten](#zusammenfassungen-mit-api-schlüssel). | **Ja, es geht an diesen Anbieter**, außer es ist dein eigener Server auf diesem PC |

- **Verbindung testen** prüft, ob der Anbieter antwortet und das Modell verfügbar ist. Dabei wird kein Transkript gesendet.
- Ist **Jedes Meeting automatisch zusammenfassen** eingeschaltet, entsteht die Zusammenfassung direkt nach jeder Notiz. Sonst klickst du im [Verlauf](#hauptfenster) bei einem Meeting auf **Zusammenfassen**.
- **Fertige Zusammenfassung automatisch öffnen** öffnet die Notiz in deinem Standardprogramm für `.md`-Dateien (im Editor von Windows, wenn keins eingerichtet ist), sobald die Zusammenfassung geschrieben ist. Das gilt für automatische Zusammenfassungen und für **Zusammenfassen** im Verlauf. Ist die Option aus, meldet sich eine automatische Zusammenfassung mit *Zusammenfassung fertig*. Ein Klick auf die Meldung öffnet die Notiz.
- Die Zusammenfassung landet als Abschnitt `## Zusammenfassung` (in englischen Notizen `## Summary`) direkt vor dem Transkript, in der Sprache der Notiz. Die letzte Zeile nennt das Modell und bittet darum, den Text zu prüfen. Ein erneuter Lauf ersetzt diesen Abschnitt, der Rest der Notiz bleibt, wie er war. Einen Abschnitt, den du selbst geschrieben hast, rührt Noforgetti nicht an.

> [!CAUTION]
> Mit ChatGPT oder einem Anbieter per API-Schlüssel geht das ganze Transkript an OpenAI bzw. an den gewählten Anbieter. Nutze das nur, wenn alle im Meeting und deine Organisation einverstanden sind. Für vertrauliche Meetings nimm Ollama oder deinen eigenen Server. Automatische Zusammenfassungen können genauso danebenliegen wie Transkripte, lies sie also, bevor du sie weitergibst.

### Zusammenfassungen mit API-Schlüssel

Wähle den Anbieter, füge seinen Schlüssel ein (**Schlüssel holen** öffnet die passende Seite des Anbieters) und wähle ein Modell:

| Anbieter | Voreingestelltes Modell | Gut zu wissen |
|---|---|---|
| **Claude** (Anthropic) | `claude-opus-5-5` | Über das offizielle SDK von Anthropic. Dafür brauchst du einen API-Schlüssel aus der Claude Console. Ein Claude-Pro- oder -Max-Abo lässt sich nicht nutzen, weil Anthropic das in anderen Apps nicht erlaubt. Bleibt das Feld leer, nutzt Noforgetti `ANTHROPIC_API_KEY` oder eine Anmeldung per `ant auth login`. |
| **OpenRouter** | `openrouter/auto` (wählt je Meeting ein passendes Modell) | Ein Schlüssel für viele Modelle. Die Anfragen nennen Noforgetti als App (`HTTP-Referer: https://noforgetti.com/`, `X-OpenRouter-Title: Noforgetti`), nicht dich. |
| **OpenAI**, **Google Gemini**, **Groq**, **xAI (Grok)** | keins, du wählst eins | |
| **Mistral** | `mistral-large-latest` | |
| **DeepSeek** | `deepseek-chat` | |
| **Eigener Server (OpenAI-kompatibel)** | keins, du wählst eins | LM Studio, vLLM oder ein anderer Server mit OpenAI-Schnittstelle, etwa LM Studio unter `http://localhost:1234/v1`. Ein Schlüssel nur, wenn dein Server einen verlangt. Läuft er auf diesem PC, verlässt nichts den Rechner. |

- Jeder Anbieter behält seinen eigenen Schlüssel und sein Modell, du kannst also hin und her wechseln. Die Schlüssel liegen in der `config.json`, verschlüsselt mit Windows DPAPI für deinen Windows-Benutzer. Ein gespeicherter Schlüssel wird nie wieder angezeigt und nie ins Protokoll geschrieben.
- Sobald ein Schlüssel gespeichert ist (beim eigenen Server: seine Adresse), holt Noforgetti die Liste der Modelle beim Anbieter. Bei Claude tippst du den Modellnamen ein.
- **Verbindung testen** prüft Schlüssel und Modell, ohne ein Transkript zu senden oder Tokens zu verbrauchen.
- Das klassische Fenster (ohne WebView2) bietet nur Ollama, ChatGPT und Claude an.

### Zusammenfassungen mit deinem ChatGPT-Abo

- **Anmelden.** Klick auf der Seite Zusammenfassung auf **Weiter mit ChatGPT**. Dein Browser öffnet die Anmeldeseite von OpenAI. Dort meldest du dich an und erlaubst Noforgetti den Zugriff. Der Browser gibt den Zugang dann über eine Weiterleitung an `127.0.0.1` auf deinem PC an Noforgetti (OAuth mit PKCE). Dein Passwort bekommt Noforgetti also nie zu sehen. Nach der ersten Anmeldung erklärt ein kurzer Hinweis, dass Zusammenfassungen jetzt über dein Abo laufen.
- **Nutzung.** Zusammenfassungen zählen zu den Nutzungslimits deines Abos. Ist das Limit erreicht, bricht die Zusammenfassung mit einer Meldung ab, automatisch berechnet wird nichts. **Nutzung verwalten** öffnet [chatgpt.com/settings/usage](https://chatgpt.com/settings/usage).
- **Modell.** Die Liste zeigt die Modelle, die dein Abo anbietet. *Automatisch* nimmt das erste.
- **Automatische Zusammenfassungen brauchen deine Zustimmung.** OpenAI verlangt eine ausdrückliche Einwilligung, bevor eine App dein Abo im Hintergrund nutzt. Schaltest du mit ChatGPT **Jedes Meeting automatisch zusammenfassen** ein, fragt Noforgetti einmal nach. **Erlauben** speichert die Zustimmung, mit Abbrechen wird die Option wieder ausgeschaltet. Ohne Zustimmung werden automatische Zusammenfassungen übersprungen. **Zusammenfassen** im Verlauf funktioniert in beiden Fällen.
- **Abmelden** widerruft den Zugriff von Noforgetti bei OpenAI und löscht die Anmeldung auf diesem PC. Ist OpenAI nicht erreichbar, meldet Noforgetti dich nur lokal ab und weist darauf hin, die Verbindung in deinen ChatGPT-Einstellungen zu trennen.
- **Wo die Anmeldung liegt.** In `%APPDATA%\Noforgetti\chatgpt.json`, getrennt von der `config.json`. Die Datei entsteht erst, wenn du eine Anmeldung mit ChatGPT startest. Tokens und die E-Mail-Adresse deines Kontos sind mit Windows DPAPI für deinen Windows-Benutzer verschlüsselt, die Tokens werden automatisch erneuert. Außerdem steht dort eine zufällige Kennung für diesen PC, die OpenAI verlangt. Über dich sagt sie nichts aus. Nutzt du ChatGPT nie, gibt es weder die Datei noch eine Kennung, die irgendwohin geht.

Die Transkription selbst kann nicht über das ChatGPT-Abo laufen: Die Abo-Nutzung von OpenAI umfasst kein Audio. Die Spracherkennung bleibt deshalb immer auf deinem PC.

### Eigene Skripte für Zusammenfassungen

Für einen eigenen Prompt oder weitere Automatisierung lässt du über den [Befehl nach der Notiz](#befehl-nach-der-notiz) ein Skript auf jede neue Notiz los. Zwei Beispielskripte in [`examples/`](../examples/README.md#deutsch) erledigen dasselbe wie die eingebauten Zusammenfassungen und taugen als Vorlage: `summarize-with-ollama.ps1` (lokal) und `summarize-with-claude.ps1` (schickt das Transkript an Anthropic). Beide brauchen PowerShell 7 (`pwsh`).

1. Kopiere den Ordner `examples` an einen festen Ort, zum Beispiel `C:\Tools`.
2. Für Ollama: installieren und `ollama pull qwen2.5:7b` ausführen. Für Claude: `ANTHROPIC_API_KEY` setzen oder `ant auth login` ausführen. Mit `-DryRun` siehst du, was gesendet würde, ohne dass etwas gesendet wird.
3. Trag den Befehl in der `config.json` ein und starte Noforgetti neu. Setz keine Anführungszeichen um `{note}`, das übernimmt Noforgetti:

   ```json
   "Notes": {
     "AfterNoteCommand": "pwsh -NoProfile -File \"C:\\Tools\\summarize-with-ollama.ps1\" -Note {note}"
   }
   ```

Fasst ein Skript zusammen, lass **Jedes Meeting automatisch zusammenfassen** ausgeschaltet. Sonst bekommt die Notiz zwei Zusammenfassungen.

## Datenschutz und Einwilligung

- **Es wird nichts hochgeladen.** Aufnahme, Transkription und Notiz entstehen auf deinem PC. Netzwerkverkehr gibt es nur für den einmaligen Download des Modells (`huggingface.co`, `github.com`) und für die tägliche Update-Prüfung, die eine kleine `latest.json` aus den Releases dieses Repositorys auf `github.com` liest. Die Update-Prüfung sendet keine persönlichen Daten und lässt sich abschalten.
- **Zusammenfassungen sind freiwillig.** Mit Ollama oder einem eigenen Server auf diesem PC bleibt das Transkript lokal. Nur wenn du ChatGPT oder einen anderen Anbieter per API-Schlüssel wählst, geht das Transkript jedes zusammengefassten Meetings an OpenAI bzw. an diesen Anbieter. API-Schlüssel und die ChatGPT-Anmeldung werden verschlüsselt für deinen Windows-Benutzer gespeichert und nie ins Protokoll geschrieben.
- **Auch das Fenster ist lokal.** Es kommt aus der EXE selbst und lädt nichts aus dem Internet.
- **Du bestimmst, wo die Notizen liegen.** Wird dieser Ordner synchronisiert (OneDrive, Dropbox, Obsidian Sync), lädt das Sync-Programm die Notizen hoch, nicht Noforgetti. Dasselbe gilt für alles, was dein [Befehl nach der Notiz](#befehl-nach-der-notiz) tut.
- **Audio ist standardmäßig nur vorübergehend da.** Die WAV-Dateien werden gelöscht, sobald die Notiz geschrieben ist, bei *Nicht aufnehmen* sofort. Behaltenes Audio wird nach 30 Tagen gelöscht, sofern du nichts anderes einstellst.
- **Erinnerung an die Einwilligung.** Die Karte beim Call-Beginn hat einen Link, der einen fertigen Satz für den Meeting-Chat kopiert. **Hinweis für Teilnehmer kopieren** im Menü tut dasselbe. Ohne Karte erinnert dich eine kurze Meldung daran, die anderen zu informieren. Den Satz kannst du auf der Seite *Datenschutz* anpassen.

> [!CAUTION]
> Wer ein Gespräch ohne Einwilligung aller Beteiligten aufnimmt, macht sich in Deutschland strafbar (§ 201 StGB). Auch in vielen anderen Ländern ist das eingeschränkt. Transkripte von Kunden- oder Kollegengesprächen sind personenbezogene Daten im Sinne der DSGVO. Sag den anderen, dass du aufnimmst, und halte dich an die Regeln deines Arbeitgebers. Das ist keine Rechtsberatung.

Was wo gespeichert wird, wie lange, und Empfehlungen für den Einsatz im Unternehmen: [docs/PRIVACY.md](PRIVACY.md#deutsch).

## Release-Signaturen prüfen

Zu jeder Version gehören eine EXE je Architektur (`Noforgetti-<Version>-x64.exe`, `Noforgetti-<Version>-arm64.exe`), zu jeder eine `.sig`-Datei (eine ECDSA-P-256-Signatur über die EXE), `SHA256SUMS.txt` und `latest.json`, aus der installierte Kopien die passende Version für ihren PC nehmen. Das eingebaute Update installiert eine neue Version nur, wenn SHA-256 und Signatur zum öffentlichen Schlüssel passen, der im Programm steckt. Dieselbe Prüfung kannst du selbst machen, mit dem öffentlichen Schlüssel aus [`docs/signing/noforgetti-update.pub.pem`](signing/noforgetti-update.pub.pem).

In **PowerShell 7** (`ImportFromPem` gibt es in Windows PowerShell 5.1 nicht), mit den drei Dateien im aktuellen Ordner:

```powershell
$pub = [Security.Cryptography.ECDsa]::Create(); $pub.ImportFromPem((Get-Content .\noforgetti-update.pub.pem -Raw))
$exe = ".\Noforgetti-1.0.0-x64.exe"   # die heruntergeladene Datei
$sig = [Convert]::FromBase64String((Get-Content "$exe.sig" -Raw).Trim())
$pub.VerifyData([IO.File]::ReadAllBytes((Resolve-Path $exe)), $sig, [Security.Cryptography.HashAlgorithmName]::SHA256)   # True = echt
```

`True` heißt: Die EXE wurde mit dem privaten Schlüssel des Projekts signiert und seitdem nicht verändert.

## Sicherheit der Aufnahmen

| Was schiefgeht | Was Noforgetti tut |
|---|---|
| Absturz, Stromausfall oder das Programm wird beendet | Die WAV-Header werden alle 5 s neu geschrieben, verloren gehen höchstens etwa 5 s. Nicht verarbeitete Aufnahmen werden beim nächsten Start transkribiert. |
| Der Akku des Headsets ist leer oder der Dongle wird abgezogen | Der bisherige Teil wird gesichert und die Aufnahme läuft auf dem neuen Standardgerät weiter. Die Notiz bekommt einen zweiten Abschnitt. |
| Dein Headset ist per Schalter stummgeschaltet | Nach 60 s reiner Stille auf der Mikrofonspur kommt eine Warnung. |
| Audiodateien füllen die Platte | Während der Aufnahme landet jede Spur als 16-Bit-Mono-WAV auf der Platte (bei 48 kHz etwa 350 MB pro Stunde). Behaltenes Audio wird zu Mono-AAC komprimiert (etwa 45 MB pro Stunde und Spur). Die WAV-Datei wird erst gelöscht, wenn die Länge der `.m4a` geprüft ist. Scheitert die Komprimierung, bleibt die WAV als `*.kept.wav` erhalten. |
| Ein sehr langer Call | Bevor eine WAV-Datei an die Grenze von 4 GB stößt, geht die Aufnahme in einer neuen Datei derselben Notiz weiter. |
| Die Erkennung hängt | 6 Stunden nach Beginn des Calls endet die Aufnahme (`Recording.MaxMeetingHours`). |
| Ein Update kommt während eines Meetings | Updates aus dem Programm warten, bis Aufnahme und Transkription fertig sind. Auch ein von Hand gestarteter oder verteilter Installer unterbricht kein Meeting: Eine untätige Instanz wird sofort ersetzt. Ist sie beschäftigt, legt er das Update daneben, und die Instanz installiert es selbst, sobald das Meeting aufgenommen und transkribiert ist. |

## Alle Einstellungen

Das meiste stellst du im [Noforgetti-Fenster](#hauptfenster) ein (Linksklick auf das Symbol oder Menü, **Noforgetti öffnen**). Änderungen gelten ohne Neustart, nur die Sprache der App nicht. Läuft gerade eine Aufnahme oder Transkription, greifen sie, sobald diese fertig ist. Alles Weitere steht in `%APPDATA%\Noforgetti\config.json` (Seite *Info*, **Einstellungsdatei** › **Öffnen**). Nach Änderungen von Hand bitte Noforgetti neu starten. Fehlende Schlüssel werden mit ihrem Standardwert ergänzt.

<details>
<summary><b>Alle Schlüssel mit Standardwerten</b></summary>

Werte mit † hängen davon ab, in welcher Sprache die App beim Anlegen der Datei lief (Deutsch oder Englisch).

**Allgemein**

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `UiLanguage` | `auto` | Sprache von Menüs, Fenstern und neuen Notizen: `auto` (Anzeigesprache von Windows), `de` oder `en`. Gilt nach einem Neustart |
| `ShowNotifications` | `true` | Kurze Meldungen bei fertiger Notiz, fertiger Zusammenfassung, neuem Update und bei Fehlern |
| `Updates.CheckAutomatically` | `true` | 30 s nach dem Start und dann alle 24 Stunden nach einer neuen Version suchen |

**`Vault`** (wohin die Notizen kommen)

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Vault.Root` | erster Obsidian-Vault im Benutzerprofil oder in OneDrive, sonst `Dokumente\Noforgetti` | Transkript-Ordner |
| `Vault.NotePathTemplate` | `Meetings\{date:yyyy-MM}\{date:yyyy-MM-dd HHmm} {title}.md` | Pfad der Notiz relativ zum Ordner. Platzhalter: `{date:FORMAT}`, `{time:FORMAT}` (beide der Beginn des Calls), `{title}` |
| `Vault.AppendToExistingNote` | `true` | An eine vorhandene Notiz anhängen (weitere Aufnahmen desselben Calls) statt `Notiz (2).md` anzulegen |

**`Detection`**

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Detection.ProcessNamePattern` | `^(ms-teams\|Teams\|Teams1\|Zoom\|CiscoCollabHost\|webexmta\|atmgr\|GoTo\|3CXSoftphone\|3CXDMCC\.3CX\|PhoneExperienceHost\|Microsoft\.YourPhone\|WhatsApp\.Root\|WhatsApp\|slack\|RingCentral\|Dialpad\|AircallWorkspace\|SwyxIt!\|Cloudya\|CiscoJabber\|Zoiper5\|Zoiper\|MicroSIP\|Linphone\|Signal\|Telegram\|Discord)$` | Regulärer Ausdruck für Prozessnamen der Anruf-Apps (Teams, Zoom, Webex, GoTo und die Telefonie- und Chat-Apps), deren Mikrofonnutzung als Call zählt |
| `Detection.DetectBrowserMeetings` | `true` | Auch Teams, Google Meet, Zoom, Webex, 3CX und WhatsApp im Browser erkennen |
| `Detection.DisabledApps` | `[]` | Unter **Aufnahme** abgeschaltete Apps, als ID (`Teams`, `GoogleMeet`, `Zoom`, `Webex`, `GoTo`, `3CX`, `PhoneLink`, `WhatsApp`, `Slack`, …) |
| `Detection.BrowserProcessPattern` | `^(msedge\|chrome\|firefox\|brave\|opera\|vivaldi\|arc)$` | Browser, deren Mikrofonnutzung mit den Fenstertiteln unten abgeglichen wird |
| `Detection.BrowserMeetingTitlePattern` | `Microsoft Teams\|^Meet\s*[-–—]\|Google Meet\|\bZoom\b\|\bWebex\b\|\b3CX\b\|\bWhatsApp\b` | Ein Browser gilt als im Meeting, wenn eines seiner Fenster so einen Titel hat. Geprüft nur, um eine Aufnahme zu starten |
| `Detection.PollSeconds` | `2` | Sekunden zwischen zwei Prüfungen (1–60) |
| `Detection.StartAfterConsecutiveHits` | `2` | Treffer in Folge, bevor die Aufnahme startet |
| `Detection.StopAfterConsecutiveMisses` | `6` | Fehlanzeigen in Folge, bevor die Aufnahme endet |
| `Detection.UseAudioSessions` | `true` | Erkennung über WASAPI-Aufnahmesitzungen |
| `Detection.UseMicrophoneConsentRegistry` | `true` | Erkennung über die Mikrofon-Einträge im Datenschutz von Windows |
| `Detection.IgnoredWindowTitlePattern` | `""` | Regulärer Ausdruck für Teile des Fenstertitels der Meeting-App, die nicht der Meeting-Titel sind. Leer = eingebaute Liste |

**`Recording`**

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Recording.OutputDirectory` | `""` | Ablage der WAV-Dateien. Leer = `%APPDATA%\Noforgetti\recordings`. Schaltest du *Audio behalten* im Noforgetti-Fenster ein, wird `<Transkript-Ordner>\Audio` eingetragen |
| `Recording.RecordSystemAudio` | `true` | Die anderen Teilnehmer aufnehmen (Loopback der Wiedergabe) |
| `Recording.RecordMicrophone` | `true` | Dein Mikrofon aufnehmen |
| `Recording.KeepAudioFiles` | `false` | Audio nach der Notiz behalten, als `.m4a` komprimiert |
| `Recording.DeleteAudioAfterDays` | `30` | Behaltenes Audio nach so vielen Tagen löschen. `0` = nie |
| `Recording.MinimumMeetingSeconds` | `30` | Kürzere Aufnahmen werden verworfen |
| `Recording.StartMode` | `Ask` | Was beim Call-Beginn passiert: `Ask` (aufnehmen und auf einer Karte fragen), `Always` oder `Manual`. Siehe [Wenn ein Call beginnt](#wenn-ein-call-beginnt) |
| `Recording.AlwaysRecordTitles` | `[]` | Meeting-Titel, die ohne Rückfrage aufgenommen werden (*nicht mehr fragen* mit *Aufnehmen* beantwortet) |
| `Recording.NeverRecordTitles` | `[]` | Meeting-Titel, die nie aufgenommen werden (*nicht mehr fragen* mit *Nicht aufnehmen* beantwortet) |
| `Recording.ShowRecordingIndicator` | `true` | Die Pille mit Zeit, Stopp und Verwerfen während der Aufnahme |
| `Recording.MaxMeetingHours` | `6` | Sicherheitsgrenze, gezählt ab Beginn des Calls |
| `Recording.SystemAudioDeviceName` | `""` | Teil des Namens des Wiedergabegeräts. Leer = Windows-Standard |
| `Recording.MicrophoneDeviceName` | `""` | Teil des Mikrofonnamens. Leer = Standardgerät für Kommunikation |

**`Transcription`**

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Transcription.Enabled` | `true` | `false` nimmt nur auf, die Notiz enthält dann kein Transkript |
| `Transcription.Engine` | `Parakeet` | `Parakeet` (Parakeet TDT 0.6B Ultra), `Cohere` (Cohere Transcribe), `Canary` (Canary 1B v2), `SenseVoice` (SenseVoice Small), `Omnilingual` (Omnilingual ASR 1B) oder `Whisper`. Siehe [Welches Modell?](#welches-modell) |
| `Transcription.Model` | `LargeV3Turbo` | Nur Whisper. Die App bietet `LargeV3Turbo` und `Small` an, die Datei nimmt auch `Tiny`, `TinyEn`, `Base`, `BaseEn`, `SmallEn`, `Medium`, `MediumEn`, `LargeV3` oder den vollständigen Pfad zu einer ggml-Datei (`.bin`) |
| `Transcription.Language` | `de` oder `en` † | Sprachcode der Meetings. Parakeet ignoriert ihn. Cohere und Canary halten sich fest daran und nehmen bei `auto` oder einer unbekannten Sprache die Sprache der App. Whisper nutzt ihn oder erkennt die Sprache bei `auto` selbst |
| `Transcription.Threads` | `0` | Prozessor-Threads. `0` = die Hälfte der logischen Prozessoren |
| `Transcription.SelfSpeakerLabel` | `Ich` / `Me` † | Bezeichnung deiner Mikrofonspur |
| `Transcription.OthersSpeakerLabel` | `Teilnehmer` / `Participants` † | Bezeichnung der Systemspur |
| `Transcription.MergeGapSeconds` | `4` | Fasst Zeilen eines Sprechers zusammen, die näher beieinander liegen |
| `Transcription.SilenceRmsThreshold` | `0.004` | Verwirft Abschnitte, deren lauteste 100 ms leiser sind |
| `Transcription.MinimumProbability` | `0.25` | Nur Whisper: verwirft unsichere Abschnitte |
| `Transcription.SuppressMicrophoneEcho` | `true` | Entfernt Mikrofonzeilen, die nur die Teilnehmerspur wiederholen |
| `Transcription.EchoToleranceSeconds` | `2.5` | Wie weit die Abschnitte beider Spuren auseinander liegen dürfen, um verglichen zu werden |
| `Transcription.EchoSimilarityThreshold` | `0.6` | Anteil gleicher Wörter, ab dem eine Zeile als Echo gilt |

**`Notes`**

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Notes.IncludeFrontmatter` | `true` | YAML-Frontmatter am Anfang neuer Notizen |
| `Notes.IncludeTimestamps` | `true` | `[hh:mm:ss]` vor jeder Zeile |
| `Notes.Tags` | `["meeting", "teams", "auto-transcribed"]` | Tags im Frontmatter |
| `Notes.HeaderSnippet` | `""` | Zusätzlicher Text unter der Überschrift, etwa eine Dataview-Abfrage oder ein Callout |
| `Notes.AfterNoteCommand` | `""` | Programm mit Argumenten, das nach jeder Notiz läuft. Platzhalter `{note}`, `{title}`, `{date}`. Siehe [Befehl nach der Notiz](#befehl-nach-der-notiz) |

**`Privacy`**

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Privacy.ShowConsentReminder` | `true` | Beim Aufnahmestart daran erinnern, die Teilnehmer zu informieren |
| `Privacy.ConsentNotice` | deutscher oder englischer Satz † | Text für **Hinweis für Teilnehmer kopieren**. Auch in den Einstellungen änderbar |

**`Summary`** (siehe [Zusammenfassungen](#zusammenfassungen))

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `Summary.AutoSummarize` | `false` | Jedes Meeting direkt nach dem Schreiben der Notiz zusammenfassen |
| `Summary.OpenWhenDone` | `false` | Die Notiz im Standardprogramm für `.md`-Dateien öffnen (sonst im Windows-Editor), sobald die Zusammenfassung geschrieben ist |
| `Summary.Provider` | `Ollama` | `Ollama` (lokales Modell), `ChatGPT` (dein ChatGPT-Abo, schickt das Transkript an OpenAI) oder ein Anbieter mit API-Schlüssel, der das Transkript bekommt: `Claude`, `OpenRouter`, `OpenAI`, `Gemini`, `Mistral`, `Groq`, `DeepSeek`, `xAI` oder `Custom` (dein eigener Server) |
| `Summary.ChatGptModel` | `""` | Kennung des ChatGPT-Modells. Leer = *Automatisch*, also das erste Modell, das OpenAI für dein Abo anbietet |
| `Summary.ChatGptBackgroundConsent` | `false` | Wird gesetzt, wenn du automatischen Zusammenfassungen mit ChatGPT per **Erlauben** zustimmst. Ohne diese Zustimmung werden sie übersprungen. Nur in der App setzen, nicht von Hand |
| `Summary.OllamaEndpoint` | `http://localhost:11434` | Adresse des Ollama-Servers |
| `Summary.OllamaModel` | `qwen2.5:7b` | Name des Ollama-Modells, wie ihn `ollama list` anzeigt |
| `Summary.OllamaContextTokens` | `32768` | Kontextfenster, das bei Ollama angefordert wird (`num_ctx`). Längere Transkripte werden in Teilen zusammengefasst |
| `Summary.ClaudeModel` | `claude-opus-5-5` | Modell-ID von Claude |
| `Summary.ClaudeApiKeyProtected` | `""` | API-Schlüssel von Anthropic, per DPAPI für den angemeldeten Windows-Benutzer verschlüsselt. Nur auf der Seite Zusammenfassung eintragen, nie von Hand. Leer = `ANTHROPIC_API_KEY` oder Anmeldung per `ant auth login` |
| `Summary.ApiModels` | `{}` | Modell je Anbieter mit API-Schlüssel, etwa `{ "OpenRouter": "openrouter/auto" }`. Fehlt der Eintrag, gilt das voreingestellte Modell des Anbieters |
| `Summary.ApiKeysProtected` | `{}` | API-Schlüssel je Anbieter, verschlüsselt wie der Claude-Schlüssel. Nur auf der Seite Zusammenfassung eintragen, nie von Hand |
| `Summary.CustomEndpoint` | `""` | Adresse deines eigenen OpenAI-kompatiblen Servers, etwa `http://localhost:1234/v1` für LM Studio |

</details>

## Kommandozeile und Automatisierung

<details>
<summary><b>Alle Schalter</b></summary>

| Befehl | Funktion |
|---|---|
| `Noforgetti.exe` | Startet im Infobereich. Außerhalb des Installationsordners gestartet, öffnet es zuerst den Installationsassistenten für Installation oder Update. |
| `--start-recording` | Lässt die laufende Instanz sofort aufnehmen. |
| `--stop-recording` | Lässt die laufende Instanz die Aufnahme beenden und transkribieren. |
| `--toggle-recording` | Startet oder beendet, je nachdem, was gerade passt. |
| `--install [--silent]` | Installiert oder aktualisiert für den angemeldeten Benutzer (Start mit Windows an, keine Desktop-Verknüpfung) und startet die installierte Kopie. Exitcode `0` bei Erfolg, `1` bei Fehler. |
| `--uninstall [--silent]` | Entfernt das Programm. Transkripte bleiben. Ohne `--silent` öffnet sich der Deinstallationsdialog, in dem du auch Einstellungen, Protokolle und Modelle löschen kannst. Im stillen Modus bleiben sie erhalten. |
| `--version` | Gibt Version, .NET-Laufzeit und Architektur aus. Ohne Nebenwirkungen. |
| `--help` | Kurze Hilfe. |
| `--selftest [Sekunden]` | Listet die Audiogeräte, prüft beide Erkennungswege, nimmt kurz zwei Spuren auf (Standard 6 s) und prüft Absturzsicherheit, Mikrofonsignal, Umwandlung und Komprimierung. |
| `--transcribe <Datei> [Modell]` | Schickt eine Audiodatei durch das eingestellte Modell oder das genannte (`Parakeet`, `Cohere`, `Canary`, `SenseVoice`, `Omnilingual` oder `Whisper`) und zeigt die Abschnitte, die benötigte Zeit und eine Vorschau der Notiz (abgelegt in einem Testordner unter `%TEMP%`). Ein fehlendes Modell wird vorher geladen. So probierst du ein Modell an einer eigenen Aufnahme aus, bevor du wechselst. |
| `--summarize <Notiz> [Anbieter]` | Schreibt eine Zusammenfassung in eine Notiz, wie **Zusammenfassen** im Verlauf, mit dem eingestellten Anbieter oder dem genannten (`Ollama`, `ChatGPT`, `Claude` oder ein Anbieter mit API-Schlüssel wie `OpenRouter`). |
| `--open-window [Seite] [png]` | Öffnet das Hauptfenster für sich allein auf einer Seite (`history`, `recording`, `speech`, `summary`, `general`, `privacy`, `about` oder `onboarding`). Mit einem PNG-Pfad speichert es ein Bild der Seite und schließt sich. |
| `--open-note <Notiz> [png]` | Öffnet eine Notiz für sich allein in der Notizansicht oder speichert ein Bild davon. |
| `--screenshot <Ordner> <Sprache>` | Speichert jede Seite des klassischen Fensters, den Installationsassistenten und den Deinstallationsdialog als PNG, Sprache `en` oder `de`, mit erfundenen Beispiel-Meetings. |

`--selftest` und `--transcribe` schreiben ihren Bericht zusätzlich nach `%TEMP%\noforgetti-selftest.txt`.

</details>

### Fernsteuerung

Für Meetings, die nicht automatisch erkannt werden (andere Meeting-Programme, Calls ohne Audio), für den Modus *Nur von Hand* oder für ein eigenes Tastenkürzel steuerst du die laufende Instanz über die Kommandozeile:

```powershell
$ms = "$env:LOCALAPPDATA\Programs\Noforgetti\Noforgetti.exe"
& $ms --start-recording
& $ms --stop-recording
& $ms --toggle-recording
```

Läuft Noforgetti nicht, geben die Befehle einen Fehler aus und enden mit Exitcode `1`. Eine Stream-Deck-Taste „Anwendung öffnen" oder eine Zeile AutoHotkey v2 funktioniert genauso:

```autohotkey
^!r::Run '"' EnvGet("LOCALAPPDATA") '\Programs\Noforgetti\Noforgetti.exe" --toggle-recording'
```

### Befehl nach der Notiz

Trägst du in `Notes.AfterNoteCommand` eine Befehlszeile ein, führt Noforgetti sie nach jeder geschriebenen Notiz aus: unsichtbar, im Ordner der Notiz und ohne darauf zu warten. Ausgabe und Exitcode landen im Protokoll. Platzhalter:

| Platzhalter | Wird ersetzt durch | Auch verfügbar als |
|---|---|---|
| `{note}` | Vollständiger Pfad der Notiz | `%NOFORGETTI_NOTE%` |
| `{title}` | Titel des Meetings | `%NOFORGETTI_TITLE%` |
| `{date}` | Datum des Meetings, `yyyy-MM-dd` | `%NOFORGETTI_DATE%` |

Typische Anwendungen: ein PowerShell-Skript, das die Notiz von einem LLM zusammenfassen lässt, sie nach SharePoint oder OneDrive kopiert oder in einem Ticketsystem ablegt. In der `config.json` (Backslashes für JSON verdoppelt):

```json
"Notes": {
  "AfterNoteCommand": "powershell -NoProfile -File C:\\Scripts\\summarize.ps1 -Note {note}"
}
```

Das erste Wort ist das Programm. Es wird direkt gestartet, nicht über `cmd.exe`. Jeder Platzhalter wird zu genau einem Argument, das Noforgetti selbst in Anführungszeichen setzt. **Setz deshalb keine Anführungszeichen um Platzhalter.** Meeting-Titel stammen von dem, der zum Anruf eingeladen hat, deshalb landen sie nie ungeschützt in einer Shell-Befehlszeile. Für Pipes oder andere Shell-Funktionen schreib ein Skript.

> [!WARNING]
> Der Befehl läuft mit deinen Benutzerrechten und bekommt den Pfad zum Transkript. Was er mit der Notiz macht, etwa sie an ein LLM in der Cloud schicken, liegt außerhalb dessen, was Noforgetti beim Datenschutz zusagt.

### Verteilung im Unternehmen

Für die Verteilung über ein RMM-Werkzeug oder Intune führst du die heruntergeladene EXE im Kontext des angemeldeten Benutzers aus:

```powershell
# Installieren oder aktualisieren (läuft gerade ein Meeting, wird das Update direkt danach eingespielt)
.\Noforgetti-1.0.0-x64.exe --install --silent

# Deinstallieren, Einstellungen, Protokolle und Modelle bleiben erhalten
& "$env:LOCALAPPDATA\Programs\Noforgetti\Noforgetti.exe" --uninstall --silent
```

> [!WARNING]
> Alles wird pro Benutzer installiert (`%LOCALAPPDATA%`, `HKCU`). Führe die Befehle **als angemeldeter Benutzer aus, nicht als SYSTEM**. Sonst landet Noforgetti im SYSTEM-Profil, wo es niemand zu sehen bekommt.

- Die stille Installation schaltet *Mit Windows starten* ein, legt keine Desktop-Verknüpfung an und startet die installierte Kopie. Auf einem frischen PC zeigt diese dem Benutzer die Einrichtung beim ersten Start.
- Um die Einrichtung zu überspringen, legst du vor dem ersten Start eine vorbereitete `config.json` nach `%APPDATA%\Noforgetti\`. Fehlende Schlüssel bekommen ihren Standardwert. Verteilst du neue Versionen selbst, setz dort `"Updates": { "CheckAutomatically": false }`.
- Für die Erkennungsregel deines Werkzeugs: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti`, Wert `DisplayVersion`.

## Bekannte Einschränkungen

- **Calls ohne Audio** und **Apps, die nicht in der Liste unter Aufnahme stehen,** werden nicht automatisch erkannt. Nutze **Aufnahme jetzt starten** im Menü oder [`--start-recording`](#fernsteuerung).
- **Das Hauptfenster braucht WebView2.** Fehlt es, öffnet sich das klassische Fenster. Es bietet für Zusammenfassungen Ollama, ChatGPT und Claude an, aber nicht die übrigen Anbieter mit API-Schlüssel, und Notizen öffnen sich in deinem Standardprogramm.
- **Bluetooth-Headsets** schalten auf das Freisprechprofil mit schlechter Tonqualität um, solange das Mikrofon offen ist. Das betrifft alles, was du im Anruf hörst, und verschlechtert das Transkript. Ein USB- oder Kabel-Headset liefert bessere Ergebnisse.
- **Sprecher werden nur in „ich" und „alle anderen" getrennt.** Mehrere Gesprächspartner erscheinen gemeinsam als *Teilnehmer*.
- **Die EXE hat keine Authenticode-Signatur**, SmartScreen warnt deshalb beim ersten Start. Die Releases sind mit dem eigenen Schlüssel des Projekts signiert, siehe [Release-Signaturen prüfen](#release-signaturen-prüfen).
- **Vorerst nur Windows** (10 und 11, x64 und ARM64). macOS und Linux stehen auf der [Roadmap](../ROADMAP.md).

## Probleme und häufige Fragen

<details>
<summary><b>Die Aufnahme startet nie</b></summary>

Sieh unter **Aufnahme › Wenn ein Call beginnt** nach, welcher Modus eingestellt ist (bei *Nur von Hand* nimmt Noforgetti nichts von selbst auf), ob der Termin unter *Gemerkte Termine* auf „nie“ steht (**Zurücksetzen**) und ob die Automatik im Menü pausiert ist. Starte dann `Noforgetti.exe --selftest`, während du in einem Call bist, und schau dir unter *Call detection* die Zeilen der Erkennung an. Steht dort `False`, läuft die App vielleicht unter einem anderen Prozessnamen. Sieh im Task-Manager nach und pass `Detection.ProcessNamePattern` an. Prüfe außerdem, ob die App das Mikrofon tatsächlich benutzt (Calls ohne Audio lassen sich nicht erkennen). **Aufnahme jetzt starten** und `--start-recording` funktionieren immer.
</details>

<details>
<summary><b>Nur meine Seite wird transkribiert, die Teilnehmerspur ist stumm</b></summary>

Die Meeting-App gibt den Ton vermutlich auf einem anderen Gerät aus als dem Windows-Standard. Wähle auf der Seite *Aufnahme* das Gerät, das die App nutzt, oder trag einen Teil seines Namens in `Recording.SystemAudioDeviceName` ein. `--selftest` listet alle Geräte auf.
</details>

<details>
<summary><b>„Deine Mikrofonspur ist komplett stumm"</b></summary>

Dein Mikrofon hat eine Minute lang nur digitale Stille geliefert. Meist ist das Headset per Schalter stummgeschaltet oder das falsche Mikrofon gewählt. Schalte es ein oder wähle in den Einstellungen das richtige. Die anderen Teilnehmer werden weiter aufgenommen.
</details>

<details>
<summary><b>Jeder Satz steht doppelt da, einmal als Ich und einmal als Teilnehmer</b></summary>

Du hörst über Lautsprecher und dein Mikrofon nimmt das Meeting ein zweites Mal auf. Der Echofilter entfernt den Großteil davon. Rutscht doch etwas durch, senk `Transcription.EchoSimilarityThreshold` (etwa auf `0.45`) oder erhöhe `Transcription.EchoToleranceSeconds`. Verschwinden dagegen Sätze, die du wirklich gesagt hast, erhöhe den Schwellwert. Mit Headset tritt das Problem gar nicht erst auf.
</details>

<details>
<summary><b>Whisper schreibt „Vielen Dank.", wiederholt Zeilen oder wechselt die Sprache</b></summary>

Whisper erfindet bei Stille oder schlechtem Ton gern Text. Wechsle zu Parakeet, das keinen Text erfindet, oder zu Cohere oder Canary, die bei der Sprache der Meetings bleiben. Brauchst du Whisper, erhöhe `Transcription.SilenceRmsThreshold` (etwa auf `0.01`) und stell die Sprache der Meetings fest ein statt auf *Automatisch erkennen*. Bei schlechter Leitung kann Whisper trotzdem die Sprache wechseln.
</details>

<details>
<summary><b>Die Transkription dauert lange</b></summary>

Auf dem Prozessor ist Parakeet mit Abstand am schnellsten, Cohere und Canary brauchen etwa drei- bis viermal so lange. Bei Whisper hilft Small statt Large V3 Turbo, und deutlich schneller wird Whisper, wenn Vulkan deine Grafikkarte nutzen kann. Standardmäßig nutzen alle Modelle die Hälfte der logischen Prozessoren, auf Prozessoren mit Performance- und Effizienzkernen sind das die Performance-Kerne. Bei Parakeet, Cohere und Canary waren mehr Threads (`Transcription.Threads`) in Tests langsamer, nicht schneller.
</details>

<details>
<summary><b>Modelle von Hand installieren (Proxy, gesperrtes Netz)</b></summary>

Noforgetti versucht einen gescheiterten Download vor der nächsten Transkription erneut und nutzt dabei die Proxy-Einstellungen von Windows. Sind `huggingface.co` oder `github.com` gesperrt, lade die Dateien auf einem anderen Rechner herunter und kopiere sie an diese Stellen:

| Modell | Dateien | Quelle |
|---|---|---|
| Parakeet | `%APPDATA%\Noforgetti\models\sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8\` mit `encoder.int8.onnx`, `decoder.int8.onnx`, `joiner.int8.onnx`, `tokens.txt` | [csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8/tree/402e1190ce85b9793118ee223db21fb0d12f52db) |
| Cohere | `%APPDATA%\Noforgetti\models\sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01\` mit `encoder.int8.onnx`, `encoder.int8.onnx.data`, `decoder.int8.onnx`, `tokens.txt`. Die `.data`-Datei enthält die Gewichte des Encoders und muss neben `encoder.int8.onnx` liegen | [csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01](https://huggingface.co/csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01/tree/156a470cf08eefe706a0004f3c52d9ee567ca7a0) |
| Canary | `%APPDATA%\Noforgetti\models\canary-1b-v2-sherpa-onnx-int8\` mit `encoder.int8.onnx`, `decoder.int8.onnx`, `tokens.txt` | [fussraider/canary-1b-v2-sherpa-onnx-int8](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8/tree/4651944c4e30d708a566cd561867925ea0dccfa9) |
| SenseVoice | `%APPDATA%\Noforgetti\models\sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17\` mit `model.int8.onnx`, `tokens.txt` | [csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17/tree/2365baeacb507f821a0c8120fcee3d484dba7a07) |
| Omnilingual | `%APPDATA%\Noforgetti\models\sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05\` mit `model.int8.onnx`, `tokens.txt`, aus dem Archiv entpackt | [sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2) |
| Alle außer Whisper | `%APPDATA%\Noforgetti\models\silero_vad.onnx` (direkt in `models`, gemeinsam für alle) | [silero_vad.onnx](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx) |
| Whisper | `%APPDATA%\Noforgetti\models\ggml-<Model>.bin`, zum Beispiel `ggml-LargeV3Turbo.bin` oder `ggml-Small.bin` | [huggingface.co/ggerganov/whisper.cpp](https://huggingface.co/ggerganov/whisper.cpp/tree/main) (umbenennen in den Modellnamen aus den Einstellungen) |

Die Links zu Hugging Face zeigen auf genau den Commit, von dem Noforgetti lädt. Nimm die Dateien von dort und nicht aus einem neueren Upload.
</details>

<details>
<summary><b>Wie funktionieren Updates, und kann ich sie abschalten?</b></summary>

Etwa 30 Sekunden nach dem Start und danach einmal am Tag lädt Noforgetti eine kleine `latest.json` aus der neuesten Version dieses Repositorys auf GitHub. Die Anfrage enthält keine persönlichen Daten. Steht dort eine neuere Version, bieten eine Meldung und der Menüpunkt **Update X.Y.Z installieren** ganz oben im Menü sie an. Das Noforgetti-Fenster zeigt den Stand unten in der Navigation und auf der Seite *Info*.

Beim Installieren wird die neue `Noforgetti.exe` geladen, ihre SHA-256-Summe und ihre ECDSA-Signatur werden gegen den im Programm eingebauten öffentlichen Schlüssel geprüft, dann startet sie mit `--install --silent`. Schlägt eine der Prüfungen fehl, wird der Download verworfen. Noforgetti startet danach in der neuen Version. Läuft gerade eine Aufnahme oder Transkription, wartet das Update, bis sie fertig ist. Einstellungen und Transkripte bleiben erhalten.

Abschalten kannst du die automatische Prüfung auf der Seite *Info* (**Automatisch nach Updates suchen**) oder mit `Updates.CheckAutomatically` auf `false`, etwa wenn du Versionen zentral verteilst. **Jetzt prüfen** auf der Seite *Info* funktioniert weiterhin von Hand.
</details>

<details>
<summary><b>Meine Firma blockiert die EXE</b></summary>

Die Datei hat keine Authenticode-Signatur. Anwendungssteuerung wie AppLocker, WDAC oder Smart App Control kann sie unabhängig von SmartScreen blockieren. Bitte deine IT, sie über den Datei-Hash freizugeben, oder baue sie selbst aus dem Quellcode.
</details>

<details>
<summary><b>Welche Meeting-Programme werden erkannt? Und Slack?</b></summary>

Automatisch erkannt werden Teams, Zoom, Webex und GoTo, die Telefonie- und Chat-Apps 3CX, Phone Link, WhatsApp, Slack, RingCentral, Dialpad, Aircall, SwyxIt!, NFON Cloudya, Cisco Jabber, Zoiper, MicroSIP, Linphone, Signal, Telegram, Discord sowie Teams, Google Meet, Zoom, Webex, 3CX und WhatsApp in Edge, Chrome, Firefox, Brave, Opera, Vivaldi oder Arc. Jede App lässt sich unter **Aufnahme** abschalten. In Chat-Apps nimmt das Mikrofon auch Sprachnachrichten auf: Aufnahmen unter 30 Sekunden werden verworfen, und mit *Jedes Mal fragen* wirfst du jeden anderen Fehlstart mit **Nicht aufnehmen** auf der Karte weg. Für alles andere gibt es **Aufnahme jetzt starten** und [`--start-recording`](#fernsteuerung). `Detection.ProcessNamePattern` ist ein regulärer Ausdruck über Prozessnamen, du kannst also eine weitere Desktop-App ergänzen; dann zählt jede Mikrofonnutzung dieser App als Call.
</details>

<details>
<summary><b>Kann ich eine vorhandene Aufnahme transkribieren?</b></summary>

Ja, über **Datei transkribieren…** auf der Seite *Verlauf* (WAV, MP3, M4A, AIFF, WMA). Die Datei wird weder verschoben noch gelöscht.
</details>

<details>
<summary><b>Wo liegen meine Dateien?</b></summary>

| Was | Wo |
|---|---|
| Notizen | Dein Transkript-Ordner, `Meetings\<yyyy-MM>\` |
| Behaltenes Audio | `<Transkript-Ordner>\Audio`, wenn in den Einstellungen eingeschaltet |
| Laufende Aufnahmen | Wie behaltenes Audio, sonst `%APPDATA%\Noforgetti\recordings` |
| Einstellungen | `%APPDATA%\Noforgetti\config.json` |
| ChatGPT-Anmeldung | `%APPDATA%\Noforgetti\chatgpt.json`, erst nach einer Anmeldung mit ChatGPT (Tokens und E-Mail verschlüsselt) |
| Protokolle (14 Tage) | `%APPDATA%\Noforgetti\logs` |
| Sprachmodelle | `%APPDATA%\Noforgetti\models` |
| Programm | `%LOCALAPPDATA%\Programs\Noforgetti` |
| Arbeitsdaten des Fensters (WebView2) | `%LOCALAPPDATA%\Noforgetti\WebView2` |
</details>

<details>
<summary><b>Wie stelle ich die Sprache um?</b></summary>

Öffne das Noforgetti-Fenster und geh auf **Allgemein › Sprache der App**. *Automatisch (Windows)* folgt der Anzeigesprache von Windows (Deutsch oder Englisch), mit *Deutsch* oder *English* legst du die Sprache unabhängig von Windows fest. Die Wahl gilt für Menüs, Fenster und neue Notizen und greift nach einem Neustart: Klick auf derselben Seite auf **Jetzt neu starten**. Läuft gerade eine Aufnahme oder Transkription, wartet Noforgetti, bis das Meeting gespeichert ist, und startet dann neu. In der `config.json` heißt der Schlüssel `UiLanguage` (`auto`, `de` oder `en`).

Sprecherbezeichnungen, die Sprache der Meetings und der Satz für den Chat werden beim ersten Anlegen in `config.json` gespeichert. Wechselst du später die Sprache, änderst du sie dort oder im Fenster: die Sprache der Meetings auf der Seite *Spracherkennung*, den Satz für den Chat auf der Seite *Datenschutz*.
</details>

## Deinstallieren

**Windows-Einstellungen › Apps › Installierte Apps › Noforgetti › Deinstallieren** öffnet den Deinstallationsdialog. Derselbe Dialog erscheint bei `"%LOCALAPPDATA%\Programs\Noforgetti\Noforgetti.exe" --uninstall`.

<p align="center">
  <img src="images/uninstall-de.png" alt="Noforgetti deinstallieren: Noforgetti entfernen?, der Hinweis, dass die Transkripte erhalten bleiben, und ein Schalter, um auch Einstellungen, Protokolle und Sprachmodelle zu löschen" width="480">
</p>

**Entfernen** löscht den Programmordner, die Verknüpfungen im Startmenü und auf dem Desktop, den Autostart und den Eintrag unter *Installierte Apps*. Schaltest du **Auch Einstellungen, Protokolle und Sprachmodelle löschen** ein, verschwindet zusätzlich `%APPDATA%\Noforgetti` samt Standardordner für Aufnahmen. Wie viel Platz das frei macht, steht im Dialog. Bist du mit ChatGPT angemeldet, meldet dich die Deinstallation vorher ab und widerruft damit den Zugriff von Noforgetti bei OpenAI (sie wartet darauf bis zu 20 s). Ist OpenAI nicht erreichbar, wird die Anmeldung trotzdem gelöscht. Trenne Noforgetti dann zur Sicherheit in deinen ChatGPT-Einstellungen. Ohne diesen Schalter bleibt die ChatGPT-Anmeldung mit den übrigen Einstellungen für eine spätere Neuinstallation erhalten. Läuft gerade eine Aufnahme oder Transkription, wartet die Deinstallation bis zu 3 Minuten darauf. Ist das Meeting dann noch nicht fertig, bittet sie dich, es später erneut zu versuchen.

Für Skripte und RMM-Werkzeuge entfernt `--uninstall --silent` das Programm ohne Dialog. Einstellungen, Protokolle und Modelle bleiben dabei erhalten.

> [!NOTE]
> Deine Transkripte und behaltenes Audio in `<Transkript-Ordner>\Audio` löscht die Deinstallation nie. Auch die Arbeitsdaten des Fensters in `%LOCALAPPDATA%\Noforgetti\WebView2` bleiben liegen. Den Ordner kannst du von Hand löschen.

Ohne Installation benutzt? Schalte auf der Seite *Allgemein* **Mit Windows starten** aus (in der Einrichtung ist es standardmäßig an), beende Noforgetti und lösch dann die EXE und `%APPDATA%\Noforgetti`.

## Selbst bauen

Voraussetzungen: Windows 10/11 x64 und das [.NET 10 SDK](https://dotnet.microsoft.com/download).

```powershell
git clone https://github.com/noforgetti/noforgetti.git
cd Noforgetti
dotnet build                                 # schnell kompilieren
dotnet run --project src\Noforgetti       # aus dem Quellcode starten (Debug-Builds bieten keine Installation an)
dotnet test                                  # Unit-Tests
.\build.ps1                                  # eigenständige Einzeldatei: publish\Noforgetti-<Version>-x64.exe
.\build.ps1 -Runtime all                     # x64 und arm64, wie ein Release sie ausliefert
```

`build.ps1` erzeugt eine einzige, eigenständige EXE (die .NET-Laufzeit und alle nativen Bibliotheken stecken darin) und startet sie zur Probe mit `--version` aus einem temporären Ordner. Nützliche Schalter: `-OutputPath D:\tools`, `-Configuration Debug`, `-Version 1.2.3`, `-SkipTest`.

Die Weboberfläche des Hauptfensters liegt fertig gebaut im Repository (`src/Noforgetti/App`), für die Schritte oben brauchst du also kein Node.js. Willst du sie ändern, bearbeite `web/app/src` und baue sie mit Node.js neu: `npm install`, dann `npm run build` in `web/app` (`npm run dev` zeigt sie mit einem simulierten Host im Browser).

Noforgetti veröffentlicht sich selbst. Erreicht ein Commit `main`, der die Version in `src/Noforgetti/Noforgetti.csproj` erhöht (vorbereitet mit `.\release.ps1 X.Y.Z -FromUnreleased`), führt GitHub Actions die Tests aus, baut je eine exe für x64 und ARM64, signiert sie und veröffentlicht sie als neueste Version. Die Release-Notizen stammen aus `CHANGELOG.md`. Installierte Kopien finden die neue Version innerhalb eines Tages und bieten sie an. Installiert wird sie erst, wenn SHA-256 und ECDSA-Signatur geprüft sind, und nie während eines Meetings. Testbuilds sind Pre-Release-Entwürfe, die installierte Kopien nie zu sehen bekommen. Einzelheiten in [CONTRIBUTING.md](../CONTRIBUTING.md#releasing).

Hinweise zur Architektur für Mitwirkende: [docs/ARCHITECTURE.md](ARCHITECTURE.md).

## Mitmachen

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies vorher [CONTRIBUTING.md](../CONTRIBUTING.md), dort stehen Einrichtung, Konventionen und wie du Oberflächentexte in beiden Sprachen ergänzt. Für das Miteinander gilt der [Contributor Covenant](../CODE_OF_CONDUCT.md). Sicherheitslücken meldest du bitte vertraulich, wie in [SECURITY.md](../SECURITY.md) beschrieben.

## Danksagung

- **[Ed Andersen](https://github.com/edandersen)** hat das ursprüngliche [teams-meeting-scribe](https://github.com/edandersen/teams-meeting-scribe) (MIT) geschrieben, auf dem dieses Projekt aufbaut: Anruferkennung, Aufnahme in zwei Spuren, Whisper-Anbindung, Echofilter und die Markdown-Notizen.
- **[Parakeet Ultra](https://huggingface.co/moondream/parakeet-ultra)** von Moondream, das Standardmodell, ein nachtrainiertes **[NVIDIA Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3)**. Lizenz: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Noforgetti nutzt den [Export für sherpa-onnx](https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-ultra-int8) von csukuangfj, nach ONNX umgewandelt und auf int8 quantisiert.
- **[Cohere Transcribe](https://huggingface.co/CohereLabs/cohere-transcribe-03-2026)** von Cohere und Cohere Labs, Lizenz [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0), in der [int8-Fassung für sherpa-onnx](https://huggingface.co/csukuangfj2/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01) von csukuangfj2.
- **[NVIDIA Canary 1B v2](https://huggingface.co/nvidia/canary-1b-v2)**, Lizenz [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), in einer [Umwandlung aus der Community](https://huggingface.co/fussraider/canary-1b-v2-sherpa-onnx-int8) von fussraider: ins Format von sherpa-onnx exportiert und auf int8 quantisiert, unter derselben Lizenz.
- **[SenseVoice Small](https://github.com/FunAudioLLM/SenseVoice)** von Tongyi Lab, Alibaba Group, Lizenz [FunASR Model License](https://github.com/modelscope/FunASR/blob/main/MODEL_LICENSE), in der [Umwandlung für sherpa-onnx](https://huggingface.co/csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17).
- **[Omnilingual ASR](https://github.com/facebookresearch/omnilingual-asr)** (CTC 1B v2) von Meta, Lizenz [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0), in der Umwandlung für sherpa-onnx.
- **[k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)** (Apache 2.0) führt Parakeet, Cohere Transcribe, Canary, SenseVoice, Omnilingual und die Sprachabschnitts-Erkennung (VAD) auf ONNX Runtime aus.
- **[Silero VAD](https://github.com/snakers4/silero-vad)** findet die Sprachabschnitte für diese drei Modelle.
- **[Whisper.net](https://github.com/sandrohanea/whisper.net)** und **[whisper.cpp](https://github.com/ggml-org/whisper.cpp)** lassen Whisper lokal auf Prozessor und Grafikkarte laufen.
- **[OpenAI Whisper](https://github.com/openai/whisper)** (MIT), die Whisper-Modelle.
- **[NAudio](https://github.com/naudio/NAudio)** übernimmt WASAPI-Aufnahme, Umwandlung und AAC-Kodierung.
- **[Preact](https://preactjs.com)**, **[CodeMirror](https://codemirror.net)** und **[markdown-it](https://github.com/markdown-it/markdown-it)** (MIT) stecken im Hauptfenster und in der Notizansicht. Die vollständige Liste steht in [`web/app/THIRD-PARTY-NOTICES.md`](../web/app/THIRD-PARTY-NOTICES.md).
- **[Handy](https://github.com/cjpais/handy)** von CJ Pais war das Vorbild für das signierte Selbst-Update, die Fernsteuerung per Kommandozeile und Teile des Fensters, etwa die Modellliste.

Die Sprachmodelle werden zur Laufzeit aus den oben verlinkten Repositorys geladen und stehen unter ihren eigenen Lizenzen. Ihre Urheber stehen nicht hinter Noforgetti.

Sign in with ChatGPT ist nach der öffentlichen Dokumentation von OpenAI umgesetzt ([developers.openai.com/siwc](https://developers.openai.com/siwc)), Code aus OpenAIs Devkit steckt nicht darin. ChatGPT und OpenAI sind Marken von OpenAI.

## Lizenz

[MIT](../LICENSE). Copyright (c) 2026 Ed Andersen. Copyright (c) 2026 Noforgetti contributors.

## Mitwirkende

Danke an alle, die Noforgetti mit Code, Übersetzungen, Fehlerberichten und Ideen besser machen. Besonderer Dank geht an Ed Andersen, aus dessen teams-meeting-scribe Noforgetti entstanden ist, und an das Projekt Handy für viele Ideen (siehe [Danksagung](#danksagung)). Du willst mitmachen? Fang mit [CONTRIBUTING.md](../CONTRIBUTING.md) an oder such dir ein Issue mit dem Label [`good first issue`](https://github.com/noforgetti/noforgetti/labels/good%20first%20issue).

<a href="https://github.com/noforgetti/noforgetti/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=noforgetti/noforgetti" alt="Profilbilder aller, die zu Noforgetti beigetragen haben" />
</a>

Das Bild aktualisiert sich nach gemergten Pull Requests von selbst.
