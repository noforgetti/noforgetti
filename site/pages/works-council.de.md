---
id: works-council
slug: betriebsrat-ki-protokoll
title: "Betriebsrat und KI-Protokolle: was vorher zu klären ist"
description: Mitbestimmung, Tabu-Zonen, Löschfristen: eine Checkliste für IT, Datenschutz und Betriebsrat, wenn Gespräche lokal transkribiert werden sollen.
kind: solution
updated: 2026-12-31
---

Ein Werkzeug, das Gespräche aufnimmt und die Stimmen trennt, führt man in einem Betrieb mit Betriebsrat nicht einfach ein. Diese Seite ist für IT, Datenschutz, Personalabteilung und Betriebsrat. Sie sagt, wo der Betriebsrat mitbestimmt, was Noforgetti speichert und wer es sehen kann, und was in eine Betriebsvereinbarung gehört. Sie ersetzt keine Rechtsberatung.

## Hat der Betriebsrat mitzubestimmen?

In der Regel ja. Nach § 87 Abs. 1 Nr. 6 BetrVG bestimmt der Betriebsrat mit, wenn technische Einrichtungen eingeführt und angewendet werden, die dazu bestimmt sind, Verhalten oder Leistung der Beschäftigten zu überwachen [1]. Nach der Rechtsprechung des Bundesarbeitsgerichts genügt es, dass eine Einrichtung dazu objektiv geeignet ist; ob der Arbeitgeber das will, spielt keine Rolle [4]. Ein Programm, das Gespräche mit Sprecherangaben aufschreibt, kann diese Eignung haben, auch wenn es lokal läuft. Über den Einsatz von KI am Arbeitsplatz muss der Arbeitgeber den Betriebsrat außerdem rechtzeitig unterrichten (§ 90 BetrVG) [2].

Unsere Empfehlung ist deshalb schlicht: Bezieht den Betriebsrat von Anfang an ein. Dass bei Noforgetti nichts den Rechner verlässt, macht die Vereinbarung einfacher, ersetzt sie aber nicht.

## Was Noforgetti speichert und wer es sehen kann

| Frage | Antwort |
|---|---|
| Wo liegen Aufnahmen und Notizen? | Auf dem Rechner der Person, die aufnimmt: der Ton im Datenordner, die Notizen als Textdateien in ihrem Notizen-Ordner. |
| Bekommt der Hersteller etwas? | Nein. Wir erhalten keine Aufnahmen, Transkripte oder Notizen. Was die App mit dem Internet austauscht, steht unter [Was ins Internet geht](@help-connections). |
| Gibt es eine zentrale Auswertung? | Nein. Es gibt keinen Server, kein Konto, keine Statistik über mehrere Gespräche und keine Bewertung von Personen. Eine einzelne Notiz zeigt, wie viel jede Stimme gesprochen hat. |
| Kann die Führungskraft mitlesen? | Nur, wenn die Person ihre Notiz weitergibt oder ihr Ordner für andere freigegeben ist. Das regelt ihr wie bei jeder anderen Datei. |
| Was die App nicht hat | Eine zentrale Verwaltungskonsole und eine zentrale Erfassung, wer wann aufgenommen hat. Einstellungen legt die IT per Regel fest, siehe unten. |
| Was im Protokoll auf dem Rechner steht | Fehlermeldungen und technische Angaben, dazu wann in welcher App ein Gespräch bemerkt wurde und wie lange eine Aufnahme lief. Kein Gesprächsinhalt. Wer Zugriff auf den Rechner hat, kann es lesen; schließt eine Auswertung deshalb in der Vereinbarung aus. |

## Checkliste für die Betriebsvereinbarung

Die Gesellschaft für Datenschutz und Datensicherheit (GDD) hat ein Gesamtkonzept mit einer Muster-Betriebsvereinbarung für KI-gestützte Protokolle veröffentlicht [3]. Die folgenden Punkte orientieren sich daran. Rechts steht, wie ihr sie in Noforgetti umsetzt.

| Punkt | Umsetzung in Noforgetti |
|---|---|
| Zweck und erlaubte Besprechungen festlegen | Regel `recording.start_mode` = `Manual`: aufgenommen wird nur, wenn jemand bewusst startet. Mit `recording.disabled_apps` schließt ihr einzelne Apps aus. |
| Tabu-Zonen benennen: Betriebsratssitzungen, Personal- und BEM-Gespräche, Gespräche über Gesundheit | Organisatorisch regeln. Mit `Manual` gibt es keine Aufnahme, die von selbst beginnt. |
| Alle Teilnehmenden vorher informieren, Einwilligung einholen | Das Menü am Symbol hat einen fertigen Satz für den Chat, im Modus *Erst fragen* auch die Karte zu Beginn; der Wortlaut lässt sich zentral vorgeben. **Verwerfen** löscht sofort alles. |
| Keine Leistungs- oder Verhaltenskontrolle | Die App wertet keine Personen aus. In die Vereinbarung gehört trotzdem, dass Notizen nicht dafür genutzt werden. |
| Speicherfristen und Löschung | `recording.keep_audio_days`: `0` löscht den Ton, sobald die Notiz geschrieben ist, sonst nach der Zahl der Tage. `recording.keep_transcript_days` löscht nach einer Frist auch den Wortlaut und behält die Zusammenfassung. Für die Notizen selbst legt ihr eine Frist fest wie für andere Dokumente. |
| Keine Stimmprofile | `transcription.remember_voices` = `0` ist der Standard; per Regel festlegen. |
| Keine Weitergabe an KI-Dienste | `summary.provider` = `local`: Zusammenfassungen schreibt nur das eingebaute Modell auf dem Rechner. Oder `privacy.offline` = `1`: die App öffnet gar keine Verbindung. |
| Schulung und Ansprechpartner | Die Hilfeseiten und die [Datenschutz-Unterlagen](@privacy-pack) mit Systembeschreibung, TOM und Vorlagen. |

Wie ihr die Regeln per Registry oder Datei verteilt, steht unter [Im Unternehmen verteilen](@deploy). Eine festgelegte Einstellung zeigt in der App ein Schloss und lässt sich nicht ändern.

## Häufige Fragen

### Reicht es nicht, dass alles lokal bleibt?

Für den Datenschutz hilft das sehr, weil kein Dritter die Gespräche verarbeitet. Die Mitbestimmung hängt aber an der Eignung zur Überwachung, nicht am Speicherort. Deshalb gehört der Betriebsrat trotzdem an den Tisch.

### Darf der Betriebsrat Noforgetti in seinen eigenen Sitzungen nutzen?

Das Gesamtkonzept der GDD zählt Betriebsratssitzungen zu den Bereichen, in denen KI-Transkription nicht eingesetzt werden soll [3]. Entscheidet ihr anders, gehört das ausdrücklich in eure Vereinbarung.

### Und Mitarbeitergespräche?

Personal- und BEM-Gespräche gehören nach dem GDD-Muster ebenfalls zu den Tabu-Zonen [3]. Wie Führungskräfte trotzdem gute Notizen bekommen, ohne das Gespräch aufzunehmen, steht unter [Mitarbeitergespräch und 1:1](@one-on-one).

### Was kostet das für unser Unternehmen?

Nichts: Noforgetti ist Open Source und kostenlos, auch in großen Unternehmen. Wer Hilfe per E-Mail und eine Rechnung will, nimmt ein [Support-Paket](@business) ab 490 € im Jahr für die ganze Firma, zuzüglich Umsatzsteuer.

## Quellen

Alle Seiten am 2026-12-19 geöffnet und gelesen.

1. Betriebsverfassungsgesetz, § 87 Mitbestimmungsrechte. <https://www.gesetze-im-internet.de/betrvg/__87.html>.
2. Betriebsverfassungsgesetz, § 90 Unterrichtungs- und Beratungsrechte. <https://www.gesetze-im-internet.de/betrvg/__90.html>.
3. GDD, Gesamtkonzept KI-gestützte Transkription von Videokonferenzen, Version 1.2 vom 9. Juni 2026. <https://www.gdd.de/wp-content/uploads/2026/06/KI-Protokoll_Version_1_2_2026-06-09.pdf>.
4. betriebsrat.de, Künstliche Intelligenz für bessere Meetings. <https://www.betriebsrat.de/news/kuenstliche-intelligenz/kuenstliche-intelligenz-fuer-bessere-meetings-die-zukunft-der-zusammenarbeit-3814655>.
