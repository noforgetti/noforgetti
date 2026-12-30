---
id: gdpr-transcription
slug: meeting-transkription-dsgvo
title: KI-Meetingprotokoll und DSGVO: was lokal bleibt
description: Was bei lokaler Transkription auf dem Rechner bleibt, was ihn verlassen kann und was Einwilligung, Art. 13 DSGVO und Betriebsrat bedeuten.
kind: solution
updated: 2026-12-30
---

Noforgetti nimmt Gespräche auf dem eigenen Rechner ({{os}}) auf und transkribiert sie dort. Audio verlässt den Rechner von sich aus nie. Es gibt keinen Noforgetti-Server für Gespräche und kein Konto, der Herausgeber bekommt also weder Aufnahmen noch Transkripte zu sehen. Von sich aus geht Noforgetti nur für drei Dinge ins Internet: für den einmaligen Download der Modelle, für die tägliche Frage nach einer neuen Version und, mit einer Lizenz mit Enddatum, für die Verlängerung kurz vor Ablauf, bei der nur die Lizenz-ID übertragen wird. Dazu kommt der Kalender, wenn jemand seinen per Link verbindet. Wer gar keine Verbindung will, schaltet den Offline-Modus ein. Ein Transkript verlässt den Rechner nur in einem Fall: wenn jemand für Zusammenfassungen ChatGPT oder einen anderen Cloud-Anbieter wählt. Was das für den Datenschutz nach DSGVO heißt, steht auf dieser Seite. Sie ist eine Information und keine Rechtsberatung.

## Was auf dem Rechner bleibt

| Daten | Wo | Verlässt den Rechner? |
|---|---|---|
| Audio einer Aufnahme | Zwei Tonspuren in `%APPDATA%\Noforgetti\recordings`. Nach dem Schreiben der Notiz standardmäßig 30 Tage aufbewahrt, einstellbar auf nie, 7, 30, 90 Tage oder immer. Bei *Nie* gelöscht, sobald die Notiz geschrieben ist | Nein, von sich aus nie |
| Transkripte und Notizen | Notizen-Ordner nach Wahl, standardmäßig `Dokumente\Noforgetti` | Nur wenn der Ordner synchronisiert wird (auch ein synchronisiertes Dokumente-Verzeichnis zählt) oder ein Cloud-Anbieter für Zusammenfassungen gewählt ist |
| Einstellungen | `%APPDATA%\Noforgetti\settings.json` | Nein. Nur Name, Wortliste und eigene Vorlage gehen mit einer Zusammenfassung an den Cloud-Anbieter, wenn einer gewählt ist |
| API-Schlüssel, Anmeldung bei ChatGPT und Links verbundener Kalender | Im Datenordner `%APPDATA%\Noforgetti`, verschlüsselt für den angemeldeten Benutzer | Ein Schlüssel oder Link geht nur an seinen eigenen Anbieter |
| Wer im Fenster von Teams, Zoom und Google Meet zu sehen war, wer sprach und ob der Benutzer stumm war (abschaltbar) | `window.jsonl` neben der Aufnahme, so lange wie das Audio | Nie |
| Gespeicherte Stimmen (standardmäßig aus) | `%APPDATA%\Noforgetti\voices.json` | Nie |
| Protokoll | `%APPDATA%\Noforgetti\logs`. Enthält keinen Transkripttext, kann aber Titel von Gesprächen enthalten. Wird bei 5 MB abgelöst, eine ältere Datei bleibt | Nur bereinigt und nur, wenn der Benutzer es an Feedback anhängt oder Absturzberichte erlaubt hat (ab Werk aus) |

Das Fenster von Noforgetti ist Teil des Programms und keine Webseite. Es lädt nichts aus dem Internet. Noforgetti liest den Titel des Besprechungsfensters, um die Notiz zu benennen. Bei Teams, Zoom und Google Meet sieht es im Fenster auch, wer gerade spricht und ob du stumm bist; das lässt sich abschalten. Den Kalender liest es nur, wenn du ihn verbindest. Chats liest es nicht.

## Was den Rechner verlassen kann, und wann

| Wann | Wohin | Was übertragen wird |
|---|---|---|
| Beim ersten Start, bei einem anderen Modell oder wenn der Benutzer das eingebaute Zusammenfassungs-Modell lädt | `huggingface.co`, `github.com` | Nichts über den Benutzer, die Modelldateien werden heruntergeladen |
| Einmal täglich, abschaltbar | `github.com` | Nichts über den Benutzer, gelesen wird eine kleine Versionsangabe |
| Kurz bevor eine Lizenz mit Enddatum abläuft | `license.noforgetti.com` | Die Lizenz-ID |
| Nur mit einem per Link verbundenen Kalender: beim Start, alle 15 Minuten und bei Aufnahmebeginn | Der Server im Kalender-Link | Der Abruf des Links, sonst nichts |
| Nur bei einer Zusammenfassung mit ChatGPT oder einem Anbieter per API-Schlüssel | OpenAI oder der gewählte Anbieter | Titel, Uhrzeiten, eigene Notizen, Transkript, Wortliste, der eigene Name und die Namen der Eingeladenen aus dem Kalender |
| Nur wenn der Benutzer im Feedback-Fenster auf **Senden** klickt | Sentry, gehostet in der EU | Die Nachricht und die Angaben, die vor dem Senden angezeigt werden |
| Nur wenn der Benutzer *Absturzberichte senden* eingeschaltet hat (standardmäßig aus) | Sentry, gehostet in der EU | Ein Absturzbericht ohne Namen, Aufnahmen und Transkripte |

Wie bei jeder Anfrage im Netz sehen diese Server die IP-Adresse des Rechners. Analyse-Werkzeuge und Nutzungsstatistiken gibt es nicht. Übersetzen, Fragen und die vorgeschlagenen Titel und Namen nutzen denselben Anbieter wie die Zusammenfassungen. Mit einem lokalen Anbieter bleiben also auch sie auf dem Rechner. Bei einer Frage an die Notizen gehen Titel, Datum, Beteiligte, Zusammenfassung und Auszüge der passenden Notizen an einen Online-Anbieter, bei einer Frage zu einem einzelnen Gespräch dessen ganzer Text.

Unter *Einstellungen → Datenschutz → Was ins Internet geht* steht die Liste dieser Verbindungen mit ihrem Zustand. Der **Offline-Modus** dort schaltet alle ab: keine Update-Prüfung, keine Modell-Downloads, keine Lizenzverlängerung, kein Feedback und keine Online-Zusammenfassung. Anfragen an den eigenen Rechner, etwa an Ollama, bleiben erlaubt.

Zusammenfassungen sind freiwillig: Beim ersten Start entscheidet jeder selbst, auf starken Rechnern ist der Schalter dort schon an. Die IT kann ihn per Regel festlegen. Das eingebaute Modell und Ollama schreiben sie auf dem Rechner, mit einem OpenAI-kompatiblen Server des Unternehmens bleiben sie im Haus. Zusammenfassungen sind in der Notiz als KI-erstellt gekennzeichnet.

## Warum lokale Verarbeitung für die DSGVO zählt

Aufnahmen und Transkripte erkennbarer Personen sind personenbezogene Daten, egal wo sie verarbeitet werden. Die lokale Verarbeitung ändert, wer sonst noch damit zu tun hat. Solange Zusammenfassungen lokal bleiben, bekommt bei Noforgetti kein Dienst das Gespräch. Es gibt keine Kopie in einer Cloud und keine Übermittlung in ein anderes Land.

Die oder der Datenschutzbeauftragte wird trotzdem ein paar Fragen stellen. Die Fakten für die Antworten sind schnell aufgezählt:

- Der Herausgeber hat keinen Zugriff auf Aufnahmen, Transkripte oder den Rechner. Es gibt keinen Server, über den Gesprächsdaten laufen, und keine Fernwartung. Telemetrie sendet die App nicht. Das ist die Grundlage für die Frage, ob ein Vertrag zur Auftragsverarbeitung (AVV) nötig ist.
- Updates werden vor der Installation gegen einen SHA-256-Hash und eine Signatur geprüft.
- API-Schlüssel und die ChatGPT-Anmeldung liegen verschlüsselt für den angemeldeten Benutzer.
- Sind Zusammenfassungen mit einem Cloud-Anbieter erlaubt, bekommt dieser Anbieter das Transkript nach seinen eigenen Bedingungen. Die IT kann den Anbieter per Regel festlegen oder den Offline-Modus erzwingen. Ohne eine Regel der IT gehört die Vorgabe in eine schriftliche Anweisung.

Für das Verarbeitungsverzeichnis heißt das: Über Noforgetti gibt es keine Empfänger der Gesprächsinhalte, außer gegebenenfalls dem gewählten Anbieter für Zusammenfassungen.

## Einwilligung und Information

Nach der DSGVO brauchst du für Aufnahme und Transkription eine Rechtsgrundlage (Art. 6), musst die Betroffenen informieren (Art. 13), darfst die Daten nicht länger als nötig speichern (Art. 5 Abs. 1 lit. e) und musst sie auf Verlangen löschen (Art. 17). Rechtsgrundlage für die Verarbeitung von Beschäftigtendaten ist Art. 6 DSGVO; ob § 26 Abs. 1 Satz 1 BDSG daneben angewendet werden kann, ist nach dem EuGH-Urteil C-34/21 umstritten und für die Praxis unsicher. In Deutschland ist das Aufnehmen des nichtöffentlich gesprochenen Worts ohne Einwilligung außerdem strafbar (§ 201 StGB), mehr dazu unter [Gespräche aufnehmen: Was ist erlaubt?](/de/gespraeche-aufnehmen-erlaubt/)

Beim praktischen Teil hilft Noforgetti:

- Im Modus **Erst fragen** läuft die Aufnahme sofort mit, noch bevor jemand geantwortet hat, und bei jedem Gespräch fragt eine Karte, ob sie behalten werden soll. **Verwerfen** löscht sie sofort; aufgenommen war der Teil bis dahin trotzdem ohne Einwilligung. Auch spät im Gespräch geht das über *Aufnahme verwerfen…* im Menü am Symbol oder `Strg + Alt + F10`, nach einer Rückfrage. Wähl den Modus **Nur von Hand**, wenn vor dem Ja aller nichts aufgenommen werden soll.
- Die Karte hat einen Link, der einen fertigen Hinweis für den Chat kopiert. Den Wortlaut passt man unter *Einstellungen → Datenschutz* an. Der Schalter *Beim Start einer Aufnahme erinnern* (ab Werk aus) setzt außerdem die Zeile „Wissen alle Bescheid?“ auf die Karte.
- Mit dem Modus **Nur von Hand** wird nichts aufgenommen, was der Benutzer nicht selbst startet. Mit *Automatik pausieren* im Menü am Symbol hält man die Erkennung für eine Stunde, bis morgen oder bis zum Wiedereinschalten an.
- **Stimmen wiedererkennen** speichert einen Stimmabdruck. Das ist ein biometrisches Datum nach Art. 9 DSGVO, für das es in der Regel die ausdrückliche Einwilligung der Person braucht. Die Funktion ist standardmäßig aus. Ist sie an, behält Noforgetti außerdem die Stimmabdrücke der unbenannten Sprecher einer neuen Notiz 90 Tage, damit man sie beim Benennen speichern kann. Sprecher innerhalb eines Gesprächs zu unterscheiden speichert nichts außer der Notiz. Auch das lässt sich abschalten, dann trennt Noforgetti nur über die zwei Spuren *Ich* und *Teilnehmer*.

Die GDD hat im Juni 2026 ein [Gesamtkonzept „KI-Protokoll“](https://www.gdd.de/wp-content/uploads/2026/06/KI-Protokoll_Version_1_2_2026-06-09.pdf) veröffentlicht (Version 1.2), das viele Datenschutzbeauftragte kennen werden. Es empfiehlt unter anderem ein Opt-in für Externe, einen „Not-Aus“, Tabuzonen wie Betriebsratssitzungen, Personal- und BEM-Gespräche, Sprechertrennung nur über Kanal oder Metadaten, keine Stimmprofile und Audio höchstens 72 Stunden. Zu Noforgetti passt das so: Die zwei Spuren sind eine Trennung über den Kanal. Das Audio löscht Noforgetti, sobald die Notiz geschrieben ist, wenn *Audio aufbewahren* auf *Nie* steht. Die Voreinstellung ist 30 Tage. **Verwerfen**, *Aufnahme verwerfen…* und *Automatik pausieren* im Menü am Symbol sind der Not-Aus. Für Tabuzonen eignet sich **Nur von Hand** oder bei Serienterminen **Bei „…“ nicht mehr fragen** mit der Antwort **Verwerfen**.

Der Landesbeauftragte für den Datenschutz Baden-Württemberg bevorzugt in seinem [Leitfaden zur KI-Transkription](https://www.baden-wuerttemberg.datenschutz.de/wp-content/uploads/2026/06/Leitfaden-Ki-Transkription-Gemeinderat-260611.pdf) vom Juni 2026 Systeme im eigenen Haus oder eine abgeschottete Instanz. Er ist für Gemeinderatssitzungen geschrieben. Sprecher zu unterscheiden gilt danach nicht als biometrische Verarbeitung, solange es nur innerhalb der Sitzung geschieht, keine Profile entstehen und niemand an der Stimme erkannt wird. Das ist die Voreinstellung von Noforgetti.

## Datenschutz-Folgenabschätzung

Bei systematischen Aufnahmen im Beruf kann eine DSFA nötig sein (Art. 35 DSGVO). Reine Transkription steht nicht auf der Muss-Liste der Aufsichtsbehörden. Kommen aber mehrere Kriterien zusammen, etwa vertrauliche Inhalte, Beschäftigte als Betroffene und neue Technik, ist eine DSFA oft nötig (siehe die [DSFA-Liste der Berliner Datenschutzbeauftragten](https://www.datenschutz-berlin.de/fileadmin/user_upload/pdf/dokumente/2018-BlnBDI_DSFA-nicht-oeffentlich.pdf)).

## Betriebsrat

Die Einführung eines Werkzeugs, das Verhalten oder Leistung von Beschäftigten überwachen kann, ist in Deutschland in der Regel mitbestimmungspflichtig (§ 87 Abs. 1 Nr. 6 BetrVG). Nach dem Bundesarbeitsgericht (1 ABR 7/15) reicht dafür schon, dass ein Werkzeug zur Überwachung geeignet ist, ob es jemand so nutzt, spielt keine Rolle. Unternehmen mit Betriebsrat werden deshalb in der Regel eine Betriebsvereinbarung wollen, bevor sie Noforgetti einführen. Eine Betriebsvereinbarung darf dabei nicht hinter der DSGVO zurückbleiben (EuGH C-65/23).

Einstellungen, die oft in eine solche Vereinbarung gehören, kann die IT per Regel festlegen, über Gruppenrichtlinie, Intune oder eine `policy.json` im Ordner `C:\ProgramData\Noforgetti`: der Startmodus, wie lange Audio behalten wird, der Offline-Modus und die Update-Prüfung. Die App zeigt festgelegte Einstellungen mit einem Schloss an, und Benutzer können sie nicht ändern. Unterlagen für Datenschutzbeauftragte und Betriebsräte findest du in den [Datenschutz-Unterlagen](/de/datenschutz-unterlagen/).

## Empfehlungen für Unternehmen

- Halte schriftlich fest, wann Noforgetti benutzt werden darf, und bezieh vor der Einführung die Datenschutzbeauftragten und den Betriebsrat ein.
- Informiere die Teilnehmer in jedem Gespräch, am besten schriftlich im Chat, und beende die Aufnahme, wenn jemand widerspricht.
- Stell *Audio aufbewahren* auf *Nie* oder halte die Frist kurz. Meist reicht das Transkript.
- Leg fest, ob Zusammenfassungen mit ChatGPT oder einem Anbieter per API-Schlüssel erlaubt sind und mit welchen.
- Leg den Notizen-Ordner auf ein verschlüsseltes Laufwerk (BitLocker), auf das nur der Benutzer zugreifen kann. Liegt er in einem synchronisierten oder freigegebenen Ordner, hat auch der Sync-Dienst Kopien.
- Prüf Kundenverträge und Geheimhaltungsvereinbarungen. Manche verbieten Aufnahmen.

## Häufige Fragen

### Ist Noforgetti DSGVO-konform?

Ob der Einsatz DSGVO-konform ist, hängt davon ab, wie du es nutzt: mit Rechtsgrundlage, informierten Teilnehmern und rechtzeitiger Löschung. Den technischen Teil hält Noforgetti einfach, weil Aufnahmen und Transkripte auf dem Rechner bleiben, solange niemand einen Cloud-Anbieter für Zusammenfassungen wählt.

### Brauche ich einen AVV mit Noforgetti?

Nach dem [Kurzpapier Nr. 13 der Datenschutzkonferenz](https://www.datenschutzkonferenz-online.de/media/kp/dsk_kpnr_13.pdf) liegt Auftragsverarbeitung nur vor, wenn ein Zugriff auf personenbezogene Daten nötig oder nicht ausgeschlossen ist, etwa bei Support oder Fernwartung. Bei Noforgetti hat der Herausgeber keinen solchen Zugriff, Gesprächsdaten laufen über keinen fremden Server. Anders sieht es aus, wenn du im Support Protokolle, Audio oder Transkripte schickst. Für einen Cloud-Anbieter, den du für Zusammenfassungen zulässt, gelten dessen eigene Bedingungen.

### Sendet Noforgetti Telemetrie?

Nein. Es gibt keine Analyse und keine Nutzungsstatistik. Absturzberichte gehen nur raus, wenn jemand *Absturzberichte senden* eingeschaltet hat (standardmäßig aus), Feedback nur, wenn jemand auf **Senden** klickt.

### Kann ich sicherstellen, dass Transkripte das Unternehmen nie verlassen?

Lass Zusammenfassungen beim eingebauten Modell, bei Ollama oder bei einem OpenAI-kompatiblen Server des Unternehmens. Die IT kann den Anbieter per Regel festlegen und den Offline-Modus erzwingen, dann läuft keine Online-Zusammenfassung. Wird der Notizen-Ordner in eine Cloud synchronisiert, hat dieser Dienst ebenfalls Kopien.

### Wo steht jedes Detail?

In der [Datenschutz-Dokumentation](https://github.com/noforgetti/noforgetti/blob/main/docs/PRIVACY.md#deutsch) auf GitHub. Der Quellcode ist öffentlich, jeder kann also nachprüfen, was das Programm tut.

## Download

{{get}} Für die Einführung im Unternehmen fang mit den [Datenschutz-Unterlagen](/de/datenschutz-unterlagen/) an.
