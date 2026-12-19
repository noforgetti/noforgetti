---
id: help-licence
slug: hilfe/lizenz-und-kauf
title: Lizenz und Kauf
description: Privat oder Business, der Test über 30 Tage und was danach kommt, Kauf für 39 € pro Person und Jahr, die Lizenzdatei, Verlängerung, Lizenz von der IT.
kind: help
order: 5
updated: 2026-12-18
---

Noforgetti ist für dich kostenlos, privat und im Job in Organisationen mit weniger als 250 Personen. Organisationen ab 250 Personen, Organisationen, die es an ihre Leute verteilen, und Selbstständige brauchen Business. Die App ist für alle dieselbe, gesperrt wird nie etwas.

## Privat oder Business

„Privat“ ist kostenlos. Es gilt für dich selbst und im Job in Organisationen mit weniger als 250 Personen.

„Business“ gilt für Organisationen ab 250 Personen (egal, wer Noforgetti installiert hat), für Organisationen, die es an ihre Leute verteilen, und für Selbstständige. Es kostet 39 € pro Person und Jahr, zuzüglich Umsatzsteuer, wo sie anfällt. Wer zahlt und wer nicht, zeigt die Seite [Noforgetti für Firmen](/de/firmen/).

Beim ersten Start stimmst du den [Lizenzbedingungen](https://github.com/noforgetti/noforgetti/blob/main/LICENSE) zu und antwortest, ob du privat oder geschäftlich nutzt. Die Antwort kannst du jederzeit unter Einstellungen → Lizenz ändern. Noforgetti prüft die Antwort nicht und zählt keine Personen.

![Die Seite Lizenz in den Einstellungen](/images/app/settings-licence.png)

*Die Seite „Lizenz“ während des Tests, mit den Knöpfen „Lizenz kaufen“ und „Lizenzdatei laden…“.*

## Der Test über 30 Tage und was danach kommt

Mit der Wahl von „Business“ beginnt ein Test über 30 Tage. Alles funktioniert wie immer. In der Seitenleiste steht „Business-Test · noch 23 Tage“. Der Test beginnt nur einmal. Wechselst du zwischen Privat und Business hin und her, fängt er nicht von vorn an.

Nach dem Test steht in der Seitenleiste „Business ohne Lizenz“. Beim Öffnen des Fensters erscheint der Dialog „Dein Business-Test ist vorbei“, höchstens einmal pro Woche und nie während einer Aufnahme. Er nennt, wie viele Gespräche und Stunden Noforgetti seit deiner Wahl von Business aufgenommen hat, gezählt nur auf deinem Rechner. Du siehst „Lizenz kaufen“, „Lizenzdatei laden…“, „Später“ und den Link „Ich nutze Noforgetti doch nur privat“. Es gibt keine Systemmeldung, in deinen Notizen steht nichts davon, und gesperrt wird nichts.

## Kaufen

„Lizenz kaufen“ öffnet `license.noforgetti.com/buy` im Browser. Dort bestätigst du, dass du als Unternehmen oder selbstständig kaufst, gibst die Zahl der Personen, den Namen für die Lizenz, die Rechnungsadresse und, falls du eine hast, die USt-IdNr. an und bezahlst. Jede Person ist ein Platz. Link ist die Kasse von Stripe: Link nimmt die Zahlung an, berechnet die Umsatzsteuer und stellt die Rechnung aus, deshalb steht auf Belegen „Link“. Die Lizenz erteilen wir.

## Die Lizenzdatei

Nach dem Kauf bekommst du eine Lizenzdatei mit der Endung `.nflicense`. Ein Doppelklick öffnet Noforgetti auf der Seite „Lizenz“ und meldet, dass die Lizenz geladen ist. Klappt das nicht, lade sie unter Einstellungen → Lizenz → „Lizenzdatei laden…“. Eine Datei gilt für dein ganzes Team, jede Person lädt sie.

Noforgetti prüft die Signatur auf deinem Rechner. Eine veränderte Datei oder eine, die nicht von Noforgetti stammt, lehnt es mit einer Meldung ab. Die Karte zeigt danach den Namen auf der Lizenz, die Plätze und das Ablaufdatum.

## Verlängerung und Kundenportal

Verlängerungen kommen von selbst an. Von 45 Tagen vor dem Ablaufdatum bis 60 Tage danach fragt Noforgetti einige Minuten nach dem Start und dann täglich den Lizenzserver nach der neuesten Datei zu deiner Lizenznummer. Es sendet nur diese Nummer. Bei eingeschaltetem Offline-Modus fragt es gar nicht.

„Verwalten“ öffnet das Kundenportal unter `license.noforgetti.com/portal`. Du meldest dich mit der E-Mail-Adresse vom Kauf an. Ist eine Lizenz abgelaufen, sagt die Karte das, alles funktioniert weiter, und „Verlängern“ öffnet das Portal.

## Zurück zu Privat

Klick auf „Ich nutze Noforgetti doch nur privat“. Ein Dialog verlangt ein Häkchen bei „Ich bin nicht selbstständig tätig, meine Organisation hat weniger als 250 Personen und verteilt Noforgetti nicht an mich.“ Erst dann geht „Zu Privat wechseln“. Mit einer gültigen Lizenz gibt es diesen Wechsel nicht.

## Eine Lizenz von der IT

Die IT kann eine Lizenzdatei für alle Benutzer eines Rechners ablegen, unter `C:\ProgramData\Noforgetti\license.json`. Die Karte sagt dann „Von deiner IT bereitgestellt“ und hat keine Kaufknöpfe. Ist sie abgelaufen, legt „Hinweis für die IT kopieren“ eine Nachricht in die Zwischenablage. Hat die IT Noforgetti ohne Lizenz eingerichtet, steht dort „Verwaltet von deiner Organisation · Lizenz fehlt“, und derselbe Knopf hilft. Die Schritte für die IT stehen unter [Noforgetti im Unternehmen verteilen](/de/verteilen/).
