<#
.SYNOPSIS
    Writes a believable, entirely fictional data folder for screenshots: ten calls over the last two weeks as
    notes (German or English), one with audio so the player shows, and settings that make every page look used.

.DESCRIPTION
    Everything here is invented: names, companies and amounts belong to nobody. The notes are written in the
    exact layout of the app (frontmatter, info line, summary with its AI label, own notes, transcript), so the
    history, the note view and "Ask" read them like real ones.

    Usage: pwsh -File scripts\demo-data.ps1 -Out <folder> [-Lang de|en] [-Theme Light|Dark] [-Width 1280] [-Height 800] [-NotesFolder <folder>]
    Then start the app with NOFORGETTI_DATA_DIR=<folder>. The dates count back from the latest working day, so the
    list always shows the last two weeks. The audio is silence (a real recording of a stranger's call is not
    something to publish); the player only needs a file of the right length.
#>
param(
    [Parameter(Mandatory)][string]$Out,
    [ValidateSet("de", "en")][string]$Lang = "de",
    [ValidateSet("Light", "Dark")][string]$Theme = "Light",
    [int]$Width = 1280,
    [int]$Height = 800,
    # Where the notes go (the General page shows this path, so a screenshot run picks a neutral one).
    [string]$NotesFolder = ""
)
$ErrorActionPreference = "Stop"
$utf8 = New-Object Text.UTF8Encoding $false   # no BOM: the app refuses a settings file with one
$de = $Lang -eq "de"

Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $Out -Force | Out-Null
$Out = (Resolve-Path $Out).Path
if (-not $NotesFolder) { $NotesFolder = Join-Path $Out "notes" }

# ---- the calls ---------------------------------------------------------------------------------------------
# W = working days back from the latest one, At = start, Min = length, App = as the note names it (none: a file),
# Text = "speaker|mm:ss|what was said", Summary / Notes optional, Audio = keep a recording for the player.
if ($de) {
    $summarySource = "Qwen 3.5 9B auf diesem Rechner"
    $calls = @(
        @{ W = 0; At = "14:00"; Min = 24; App = "Teams"; Title = "Wochenplanung mit Mia"; Audio = $true
           Notes = @'
Angebot Lindner: sechs Plätze statt vier
Kickoff Webshop Dienstag 10 Uhr
'@
           Summary = @'
### Kurzfassung
Mia und ich haben die kommende Woche durchgesprochen. Das Angebot für die Praxis Lindner muss bis Mittwoch raus, der Kickoff für den Webshop der Tischlerei Behrend liegt am Dienstag, und Jonas richtet am Donnerstag die neuen Laptops ein.
### Entscheidungen
- Das Angebot für die Praxis Lindner wird mit sechs statt vier Arbeitsplätzen gerechnet (etwa 4.800 Euro Hardware, zwei Tage Einrichtung).
- Der Kickoff für den Webshop findet am Dienstag um 10 Uhr statt.
### Aufgaben
- [ ] Ich: Angebot Praxis Lindner fertigstellen (bis Mittwoch)
- [ ] Mia: Einladung zum Kickoff verschicken (Montag)
- [ ] Jonas: Zugänge für die neuen Laptops einrichten (Donnerstag)
### Offene Fragen
- Wer übernimmt das Gespräch mit dem Lieferanten, wenn Mia im Urlaub ist?
'@
           Text = @'
Mia|00:03|Hallo! Hörst du mich? Bei mir hakt die Verbindung ein bisschen.
Ich|00:07|Ja, laut und deutlich. Dann lass uns direkt mit der Woche anfangen.
Mia|00:14|Gern. Das Wichtigste zuerst: Das Angebot für die Praxis Lindner muss bis Mittwoch raus. Frau Lindner möchte am Donnerstag entscheiden.
Ich|00:26|Okay, die Zahlen habe ich fast zusammen. Es fehlt nur noch der Preis für die Einrichtung der neuen Arbeitsplätze.
Mia|00:38|Rechne bitte mit sechs Plätzen, nicht mit vier. Sie hat gestern noch zwei zusätzliche Räume erwähnt.
Ich|00:49|Gut, dann sind wir bei etwa 4.800 Euro für die Hardware und zwei Tagen Einrichtung.
Mia|01:02|Das passt. Zweiter Punkt: der Kickoff für den Webshop der Tischlerei Behrend. Ich würde ihn auf Dienstag um zehn legen.
Ich|01:15|Dienstag um zehn geht bei mir. Kannst du die Einladung verschicken?
Mia|01:21|Mache ich gleich am Montag, dann haben alle noch Zeit zuzusagen.
Ich|03:33|Und Jonas? Er fängt ja nächste Woche mit den neuen Laptops an.
Mia|03:40|Genau, er richtet am Donnerstag die Zugänge ein. Eine Sache ist noch offen: Wer übernimmt das Gespräch mit dem Lieferanten, wenn ich im Urlaub bin?
Ich|03:55|Das klären wir am Montag. Ich frage Jonas, ob er das machen möchte.
Mia|04:04|Okay. Dann wünsche ich dir ein schönes Wochenende.
Ich|04:08|Dir auch, bis Montag!
'@ },
        @{ W = 0; At = "10:30"; Min = 18; App = "Zoom"; Title = "Kundengespräch Praxis Lindner"
           Summary = @'
### Kurzfassung
Frau Lindner möchte ihre Praxis auf sechs Arbeitsplätze umstellen und fragt nach einem Angebot. Wichtig sind ihr feste Preise und dass die Umstellung außerhalb der Sprechzeiten passiert.
### Entscheidungen
- Die Umstellung findet an einem Samstag statt, damit die Praxis nicht still steht.
- Frau Lindner entscheidet am Donnerstag nach Erhalt des Angebots.
### Aufgaben
- [ ] Ich: Angebot mit Festpreis für sechs Arbeitsplätze schicken (Mittwoch)
- [ ] Frau Lindner: Grundriss der beiden neuen Räume schicken
### Offene Fragen
- Reicht das vorhandene WLAN für die beiden neuen Räume?
'@
           Text = @'
Ich|00:04|Guten Morgen, Frau Lindner. Schön, dass es heute klappt.
Frau Lindner|00:09|Guten Morgen! Ja, bei uns ist vormittags am meisten Ruhe. Wir haben ja jetzt zwei Räume dazubekommen.
Ich|00:20|Genau, davon habe ich schon gehört. Wie viele Arbeitsplätze brauchen Sie am Ende?
Frau Lindner|00:28|Sechs. Zwei am Empfang, vier in den Behandlungsräumen.
Ich|00:41|Und die Umstellung darf den Betrieb nicht stören, richtig?
Frau Lindner|00:47|Auf keinen Fall. Samstag wäre ideal, da ist niemand da.
Ich|01:02|Gut. Ich schicke Ihnen bis Mittwoch ein Angebot mit Festpreis. Schicken Sie mir bitte noch den Grundriss der neuen Räume.
Frau Lindner|01:15|Mache ich heute Nachmittag. Ich entscheide dann am Donnerstag.
'@ },
        @{ W = 1; At = "15:00"; Min = 25; App = "Teams"; Title = "1:1 mit Jonas"
           Summary = @'
### Kurzfassung
Jonas ist gut in den ersten Wochen angekommen und möchte mehr Verantwortung bei der Einrichtung von Arbeitsplätzen übernehmen. Wir haben seine Aufgaben für Januar abgesprochen.
### Entscheidungen
- Jonas betreut ab Januar die Laptop-Einrichtung bei Neukunden eigenständig.
- Das nächste 1:1 findet in zwei Wochen statt.
### Aufgaben
- [ ] Jonas: Checkliste für die Einrichtung neuer Arbeitsplätze schreiben
- [ ] Ich: Jonas zu zwei Kundenterminen im Januar einladen
'@
           Text = @'
Ich|00:05|Hi Jonas, wie läuft es bei dir? Du bist jetzt gut drei Wochen dabei.
Jonas|00:11|Gut, danke! Am Anfang war es viel, aber jetzt finde ich mich besser zurecht.
Ich|00:22|Das freut mich. Gibt es etwas, womit du noch nicht klarkommst?
Jonas|00:30|Eigentlich nur die Abläufe bei der Einrichtung. Jeder macht es ein bisschen anders.
Ich|00:42|Dann schreib doch eine Checkliste, die wir alle nutzen. Das würde auch dir helfen.
Jonas|00:51|Gern. Ich würde ab Januar die Laptops bei Neukunden gern allein einrichten.
Ich|01:03|Einverstanden. Ich nehme dich zu zwei Terminen mit, danach machst du es allein.
'@ },
        @{ W = 1; At = "09:00"; Min = 7; App = "Phone Link"; Title = "Rückruf Frau Brandt"
           Text = @'
Ich|00:03|Guten Morgen, hier ist Jan. Sie hatten wegen des Druckers angerufen?
Frau Brandt|00:09|Ja, danke für den Rückruf. Er zeigt seit gestern nur noch Papierstau an, obwohl nichts drinsteckt.
Ich|00:20|Das kenne ich. Schalten Sie ihn bitte aus und öffnen Sie die hintere Klappe. Dort sitzt oft ein Sensor.
Frau Brandt|00:33|Moment ... Ja, da war ein kleiner Papierfetzen. Jetzt druckt er wieder.
Ich|00:45|Schön. Melden Sie sich einfach, wenn es noch einmal passiert.
'@ },
        @{ W = 2; At = "11:00"; Min = 45; App = "Zoom"; Title = "Projektstart Webshop Tischlerei Behrend"
           Summary = @'
### Kurzfassung
Erstes Treffen mit der Tischlerei Behrend zum neuen Webshop. Der Shop soll zunächst 40 Produkte enthalten, Zahlung per Rechnung und PayPal. Der Start ist für Ende Februar geplant.
### Entscheidungen
- Der Shop startet mit 40 Produkten, weitere folgen später.
- Bezahlt wird per Rechnung und PayPal, Kreditkarte erst in einer zweiten Phase.
### Aufgaben
- [ ] Teilnehmer 1: Produktfotos und Beschreibungen bis Mitte Januar liefern
- [ ] Mia: Projektplan mit Meilensteinen schicken
- [ ] Ich: Kickoff-Termin am Dienstag bestätigen
### Offene Fragen
- Wer pflegt die Produkte nach dem Start, die Tischlerei oder wir?
'@
           Text = @'
Teilnehmer 1|00:06|Wir haben bisher alles per Telefon und E-Mail verkauft. Das wird mit den Anfragen einfach zu viel.
Mia|00:15|Dafür ist der Shop da. Wie viele Produkte wollen Sie am Anfang anbieten?
Teilnehmer 1|00:24|Vierzig vielleicht. Tische, Regale, ein paar Kleinmöbel.
Teilnehmer 2|00:35|Wichtig wäre uns, dass die Kunden auf Rechnung zahlen können. Viele sind Firmen.
Ich|00:47|Rechnung und PayPal bekommen wir zum Start hin. Kreditkarte würde ich in eine zweite Phase legen.
Teilnehmer 1|01:00|Das reicht uns. Bis wann könnte der Shop online gehen?
Mia|01:08|Wenn Sie uns die Fotos bis Mitte Januar schicken, schaffen wir Ende Februar.
'@ },
        @{ W = 3; At = "16:00"; Min = 2; App = $null; Title = "Sprachnachricht Herr Aydin"
           Text = @'
Teilnehmer|00:02|Hallo Jan, hier ist Herr Aydin. Wir haben den neuen Switch gestern bekommen. Kannst du bitte am Donnerstag vorbeikommen und ihn einbauen? Vormittags wäre mir am liebsten. Danke dir, tschüss.
'@ },
        @{ W = 4; At = "13:30"; Min = 52; App = "Teams"; Title = "Teamrunde Dezember"
           Summary = @'
### Kurzfassung
Monatsrunde des Teams: Rückblick auf den Dezember, Urlaubsplanung über die Feiertage und die offenen Kundenprojekte.
### Entscheidungen
- Zwischen Weihnachten und Neujahr gibt es eine Rufbereitschaft, abwechselnd von Mia und Jonas.
- Das Büro bleibt vom 28. bis 30. Dezember geschlossen.
### Aufgaben
- [ ] Mia: Rufbereitschaftsplan verschicken
- [ ] Ich: Kunden über die Schließzeit informieren
'@
           Text = @'
Mia|00:08|Willkommen zur Dezemberrunde. Zuerst ein kurzer Rückblick: Wir haben elf Projekte abgeschlossen, zwei laufen noch.
Ich|00:22|Das ist ein guter Stand. Was ist mit den Feiertagen? Wer ist wann erreichbar?
Jonas|00:31|Ich wäre zwischen den Jahren da, wenn jemand anderes die Woche davor übernimmt.
Mia|00:40|Dann teilen wir uns die Rufbereitschaft: eine Woche ich, eine Woche du.
Ich|00:52|Und das Büro schließen wir vom 28. bis zum 30. Dezember. Ich informiere die Kunden.
'@ },
        @{ W = 5; At = "10:00"; Min = 21; App = "Zoom"; Title = "Angebot Netzwerkumstellung besprechen"
           Summary = @'
### Kurzfassung
Wir haben das Angebot für die Netzwerkumstellung im Büro von Herrn Aydin durchgesprochen. Der Preis ist in Ordnung, offen sind der Zeitpunkt und die Frage nach einer Ersatzleitung.
### Entscheidungen
- Die Umstellung findet in der ersten Januarwoche statt.
### Aufgaben
- [ ] Ich: Angebot mit dem neuen Termin und einer Ersatzleitung als Option erneut schicken
'@
           Text = @'
Herr Aydin|00:05|Ich habe mir das Angebot angesehen. Der Preis ist in Ordnung, aber ich möchte die Umstellung nicht vor Weihnachten.
Ich|00:16|Das verstehe ich. Wie wäre die erste Januarwoche?
Herr Aydin|00:24|Das passt. Und was ist, wenn die Leitung ausfällt, während Sie umstellen?
Ich|00:33|Dafür können wir eine Ersatzleitung als Option anbieten. Ich schicke Ihnen das Angebot noch einmal mit beiden Varianten.
'@ },
        @{ W = 6; At = "14:30"; Min = 12; App = "Phone Link"; Title = "Terminabsprache Frau Lindner"
           Text = @'
Frau Lindner|00:03|Guten Tag, ich wollte nur kurz einen Termin für ein Gespräch zur Erweiterung vereinbaren.
Ich|00:12|Sehr gern. Passt Ihnen Freitagvormittag?
Frau Lindner|00:19|Freitag um halb elf ist gut. Dann können wir alles in Ruhe durchgehen.
Ich|00:28|Perfekt, ich schicke Ihnen die Einladung per E-Mail.
'@ },
        @{ W = 8; At = "09:30"; Min = 38; App = "Teams"; Title = "Jahresplanung 2027 mit Mia und Jonas"
           Summary = @'
### Kurzfassung
Wir haben die Ziele für 2027 gesammelt: zwei neue Dauerkunden, ein besseres Angebotsvorlagen-System und mehr Schulungen für Jonas.
### Entscheidungen
- Das Team will 2027 zwei zusätzliche Kunden mit laufender Betreuung gewinnen.
- Die Angebotsvorlagen werden im ersten Quartal überarbeitet.
### Aufgaben
- [ ] Mia: Entwurf für die neuen Angebotsvorlagen bis Ende Januar
- [ ] Jonas: Zwei Schulungen heraussuchen
### Offene Fragen
- Soll ein zweiter Rechner für Tests angeschafft werden?
'@
           Text = @'
Mia|00:05|Ich hätte gern drei Themen für nächstes Jahr: neue Dauerkunden, bessere Angebotsvorlagen und Schulungen.
Ich|00:18|Bei den Dauerkunden würde ich mit zwei starten. Mehr schaffen wir nicht, ohne dass die Qualität leidet.
Jonas|00:29|Bei den Schulungen wäre ich für zwei im Jahr, am liebsten zu Netzwerken und Backup.
Mia|00:41|Und die Angebotsvorlagen mache ich im ersten Quartal neu. Die sind sonst bei jedem Kunden anders.
'@ }
    )
} else {
    $summarySource = "Qwen 3.5 9B on this computer"
    $calls = @(
        @{ W = 0; At = "14:00"; Min = 24; App = "Teams"; Title = "Weekly planning with Mia"; Audio = $true
           Notes = @'
Lindner quote: six seats instead of four
Webshop kickoff Tuesday 10 am
'@
           Summary = @'
### Short summary
Mia and I went through next week. The quote for Lindner Physio has to go out by Wednesday, the kickoff for the Behrend Joinery webshop is on Tuesday, and Jonas sets up the new laptops on Thursday.
### Decisions
- The quote for Lindner Physio is calculated with six seats instead of four (about 4,800 euros of hardware, two days of setup).
- The webshop kickoff takes place on Tuesday at 10 am.
### Action items
- [ ] Me: Finish the Lindner Physio quote (by Wednesday)
- [ ] Mia: Send the kickoff invitation (Monday)
- [ ] Jonas: Set up access for the new laptops (Thursday)
### Open questions
- Who takes the call with the supplier while Mia is on holiday?
'@
           Text = @'
Mia|00:03|Hi! Can you hear me? My connection is a bit shaky.
Me|00:07|Loud and clear. Let's start with the week right away.
Mia|00:14|Sure. Most important first: the quote for Lindner Physio has to go out by Wednesday. Ms Lindner wants to decide on Thursday.
Me|00:26|Okay, I have almost all the numbers. Only the price for setting up the new workstations is missing.
Mia|00:38|Please calculate with six seats, not four. She mentioned two more rooms yesterday.
Me|00:49|Fine, then we are at about 4,800 euros for the hardware and two days of setup.
Mia|01:02|That works. Second point: the kickoff for the webshop of Behrend Joinery. I would put it on Tuesday at ten.
Me|01:15|Tuesday at ten works for me. Can you send the invitation?
Mia|01:21|I'll do it first thing on Monday, so everyone has time to accept.
Me|03:33|And Jonas? He starts with the new laptops next week.
Mia|03:40|Right, he sets up the access on Thursday. One thing is still open: who takes the call with the supplier while I'm on holiday?
Me|03:55|We'll sort that out on Monday. I'll ask Jonas whether he wants to do it.
Mia|04:04|Okay. Have a nice weekend then.
Me|04:08|You too, see you Monday!
'@ },
        @{ W = 0; At = "10:30"; Min = 18; App = "Zoom"; Title = "Customer call Lindner Physio"
           Summary = @'
### Short summary
Ms Lindner wants to move her practice to six workstations and asks for a quote. Fixed prices matter to her, and the switch has to happen outside opening hours.
### Decisions
- The switch takes place on a Saturday so the practice does not stand still.
- Ms Lindner decides on Thursday after she receives the quote.
### Action items
- [ ] Me: Send a fixed-price quote for six workstations (Wednesday)
- [ ] Ms Lindner: Send the floor plan of the two new rooms
### Open questions
- Is the existing Wi-Fi enough for the two new rooms?
'@
           Text = @'
Me|00:04|Good morning, Ms Lindner. Nice that it works today.
Ms Lindner|00:09|Good morning! Yes, mornings are the quietest time for us. We just got two more rooms.
Me|00:20|Right, I heard. How many workstations do you need in the end?
Ms Lindner|00:28|Six. Two at reception, four in the treatment rooms.
Me|00:41|And the switch must not disturb operations, correct?
Ms Lindner|00:47|Absolutely not. Saturday would be ideal, nobody is here.
Me|01:02|Good. I'll send you a fixed-price quote by Wednesday. Please send me the floor plan of the new rooms as well.
Ms Lindner|01:15|I'll do that this afternoon. I'll decide on Thursday.
'@ },
        @{ W = 1; At = "15:00"; Min = 25; App = "Teams"; Title = "1:1 with Jonas"
           Summary = @'
### Short summary
Jonas has settled in well and wants to take more responsibility for setting up workstations. We agreed his tasks for January.
### Decisions
- From January Jonas sets up laptops at new customers on his own.
- The next 1:1 is in two weeks.
### Action items
- [ ] Jonas: Write a checklist for setting up new workstations
- [ ] Me: Invite Jonas to two customer appointments in January
'@
           Text = @'
Me|00:05|Hi Jonas, how is it going? You have been here for three weeks now.
Jonas|00:11|Good, thanks! It was a lot at first, but I find my way around much better now.
Me|00:22|Glad to hear it. Is there anything you still struggle with?
Jonas|00:30|Only the setup routine, really. Everybody does it a bit differently.
Me|00:42|Then write a checklist we all use. That would help you as well.
Jonas|00:51|Gladly. From January I would like to set up laptops at new customers on my own.
Me|01:03|Agreed. I'll take you to two appointments, then you do it alone.
'@ },
        @{ W = 1; At = "09:00"; Min = 7; App = "Phone Link"; Title = "Callback Ms Brandt"
           Text = @'
Me|00:03|Good morning, this is Jan. You called about the printer?
Ms Brandt|00:09|Yes, thanks for calling back. Since yesterday it only shows a paper jam, although nothing is stuck.
Me|00:20|I know that one. Please switch it off and open the rear flap. There is often a sensor there.
Ms Brandt|00:33|One moment ... Yes, there was a tiny scrap of paper. It prints again now.
Me|00:45|Great. Just get in touch if it happens again.
'@ },
        @{ W = 2; At = "11:00"; Min = 45; App = "Zoom"; Title = "Webshop kickoff Behrend Joinery"
           Summary = @'
### Short summary
First meeting with Behrend Joinery about the new webshop. The shop starts with 40 products, payment by invoice and PayPal. Launch is planned for the end of February.
### Decisions
- The shop starts with 40 products, more will follow later.
- Payment by invoice and PayPal, credit cards only in a second phase.
### Action items
- [ ] Participant 1: Deliver product photos and descriptions by mid January
- [ ] Mia: Send the project plan with milestones
- [ ] Me: Confirm the kickoff appointment on Tuesday
### Open questions
- Who maintains the products after the launch, the joinery or us?
'@
           Text = @'
Participant 1|00:06|So far we have sold everything by phone and email. With the requests we get that is simply too much.
Mia|00:15|That is what the shop is for. How many products do you want to offer at the start?
Participant 1|00:24|Forty maybe. Tables, shelves, a few small pieces.
Participant 2|00:35|It would be important for us that customers can pay by invoice. Many are companies.
Me|00:47|Invoice and PayPal we can have for the start. I would put credit cards into a second phase.
Participant 1|01:00|That is enough for us. When could the shop go live?
Mia|01:08|If you send us the photos by mid January, we can make the end of February.
'@ },
        @{ W = 3; At = "16:00"; Min = 2; App = $null; Title = "Voice message Mr Aydin"
           Text = @'
Participants|00:02|Hi Jan, this is Mr Aydin. We got the new switch yesterday. Could you come by on Thursday and install it? Mornings would suit me best. Thank you, bye.
'@ },
        @{ W = 4; At = "13:30"; Min = 52; App = "Teams"; Title = "Team sync December"
           Summary = @'
### Short summary
Monthly team meeting: a look back at December, holiday planning and the open customer projects.
### Decisions
- Between Christmas and New Year there is an on-call rota, Mia and Jonas taking turns.
- The office stays closed from 28 to 30 December.
### Action items
- [ ] Mia: Send the on-call plan
- [ ] Me: Tell customers about the closing days
'@
           Text = @'
Mia|00:08|Welcome to the December sync. First a short look back: we closed eleven projects, two are still running.
Me|00:22|That is a good state. What about the holidays? Who is reachable when?
Jonas|00:31|I could be there between the years if someone else takes the week before.
Mia|00:40|Then we share the on-call duty: one week me, one week you.
Me|00:52|And we close the office from 28 to 30 December. I'll inform the customers.
'@ },
        @{ W = 5; At = "10:00"; Min = 21; App = "Zoom"; Title = "Network migration quote"
           Summary = @'
### Short summary
We went through the quote for the network migration at Mr Aydin's office. The price is fine; the date and the question of a backup line are open.
### Decisions
- The migration takes place in the first week of January.
### Action items
- [ ] Me: Send the quote again with the new date and a backup line as an option
'@
           Text = @'
Mr Aydin|00:05|I looked at the quote. The price is fine, but I do not want the migration before Christmas.
Me|00:16|I understand. How about the first week of January?
Mr Aydin|00:24|That works. And what if the line fails while you are switching?
Me|00:33|We can offer a backup line as an option. I'll send you the quote again with both variants.
'@ },
        @{ W = 6; At = "14:30"; Min = 12; App = "Phone Link"; Title = "Appointment Ms Lindner"
           Text = @'
Ms Lindner|00:03|Hello, I just wanted to arrange a time to talk about the extension.
Me|00:12|Gladly. Would Friday morning suit you?
Ms Lindner|00:19|Friday at half past ten is good. Then we can go through everything calmly.
Me|00:28|Perfect, I'll send you the invitation by email.
'@ },
        @{ W = 8; At = "09:30"; Min = 38; App = "Teams"; Title = "Planning 2027 with Mia and Jonas"
           Summary = @'
### Short summary
We collected the goals for 2027: two new long-term customers, a better system of quote templates and more training for Jonas.
### Decisions
- In 2027 the team wants to win two additional customers with ongoing support.
- The quote templates are revised in the first quarter.
### Action items
- [ ] Mia: Draft of the new quote templates by the end of January
- [ ] Jonas: Look up two training courses
### Open questions
- Should a second machine for tests be bought?
'@
           Text = @'
Mia|00:05|I would like three topics for next year: new long-term customers, better quote templates and training.
Me|00:18|For the customers I would start with two. We cannot manage more without quality suffering.
Jonas|00:29|For training I would go for two a year, preferably on networking and backup.
Mia|00:41|And I'll redo the quote templates in the first quarter. They are different for every customer now.
'@ }
    )
}

# ---- helpers -----------------------------------------------------------------------------------------------
# The latest working day (today, unless it is a weekend) and N working days before it.
function Workday([int]$back) {
    $d = (Get-Date).Date
    while ($d.DayOfWeek -in 'Saturday', 'Sunday') { $d = $d.AddDays(-1) }
    for ($i = 0; $i -lt $back; $i++) {
        $d = $d.AddDays(-1)
        while ($d.DayOfWeek -in 'Saturday', 'Sunday') { $d = $d.AddDays(-1) }
    }
    $d
}
function Yaml([string]$s) { '"' + $s.Replace('\', '\\').Replace('"', '\"') + '"' }
function FileName([string]$s) { ($s -replace '[\\/:*?"<>|]', ' ' -replace ' +', ' ').Trim() }

# A silent WAV in the recorder's form (16 kHz, mono, 16 bit, 44-byte header): the player needs a file of the right length.
function Write-SilentWav([string]$path, [int]$seconds) {
    $bytes = 16000 * 2 * $seconds
    $fs = [IO.File]::Create($path)
    try {
        $w = New-Object IO.BinaryWriter $fs
        $w.Write([Text.Encoding]::ASCII.GetBytes("RIFF")); $w.Write([int](36 + $bytes)); $w.Write([Text.Encoding]::ASCII.GetBytes("WAVEfmt "))
        $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]16000); $w.Write([int]32000); $w.Write([int16]2); $w.Write([int16]16)
        $w.Write([Text.Encoding]::ASCII.GetBytes("data")); $w.Write([int]$bytes)
        $zeros = New-Object byte[] 1048576
        for ($left = $bytes; $left -gt 0; $left -= $zeros.Length) { $w.Write($zeros, 0, [Math]::Min($zeros.Length, $left)) }
        $w.Flush()
    } finally { $fs.Dispose() }
}

$notes = Join-Path $NotesFolder "Meetings"
$recordings = Join-Path $Out "recordings"
New-Item -ItemType Directory $notes, $recordings -Force | Out-Null

foreach ($c in $calls) {
    $day = (Workday $c.W)
    $h, $m = $c.At -split ':'
    $start = $day.AddHours([int]$h).AddMinutes([int]$m)
    $end = $start.AddMinutes($c.Min)
    $date = $start.ToString("yyyy-MM-dd")
    $stamp = "{0:HH:mm}" -f $start
    $dur = if ($c.Min -ge 60) { "{0}h {1}m" -f [Math]::Floor($c.Min / 60), ($c.Min % 60) } else { "$($c.Min)m" }
    $title = $c.Title
    $base = "$date $($start.ToString('HHmm')) $(FileName $title)"

    $audioFile = $null
    if ($c.Audio) {
        $audioFile = Join-Path $recordings "$date`_$($start.ToString('HHmm'))00_$(FileName $title)_mic.wav"
        Write-SilentWav $audioFile ($c.Min * 60)
    }

    $sb = New-Object Text.StringBuilder
    [void]$sb.AppendLine("---")
    [void]$sb.AppendLine("type: meeting")
    [void]$sb.AppendLine("title: $(Yaml $title)")
    [void]$sb.AppendLine("date: $date")
    [void]$sb.AppendLine("start: $stamp")
    [void]$sb.AppendLine("end: $('{0:HH:mm}' -f $end)")
    [void]$sb.AppendLine("duration: $dur")
    [void]$sb.AppendLine("source: noforgetti")
    if ($c.App) { [void]$sb.AppendLine("app: $(Yaml $c.App)") }
    if ($audioFile) { [void]$sb.AppendLine("audio:"); [void]$sb.AppendLine("  - $(Yaml $audioFile)") }
    if ($c.Summary) { [void]$sb.AppendLine("ai-generated: summary"); [void]$sb.AppendLine("ai-model: $(Yaml $summarySource)") }
    [void]$sb.AppendLine("tags:"); [void]$sb.AppendLine("  - meeting")
    if ($c.App) { [void]$sb.AppendLine("  - $(($c.App -replace '[^\p{L}\p{N}]', '').ToLower())") }
    [void]$sb.AppendLine("  - auto-transcribed")
    [void]$sb.AppendLine("---"); [void]$sb.AppendLine()
    [void]$sb.AppendLine("# $title"); [void]$sb.AppendLine()
    $rec = if ($de) { "Aufgenommen" } else { "Recorded" }
    $with = if ($de) { "lokal transkribiert mit" } else { "transcribed locally with" }
    [void]$sb.AppendLine("> [!info] $rec $date $stamp$([char]0x2013)$('{0:HH:mm}' -f $end) ($dur) $([char]0xB7) $with ``Parakeet``"); [void]$sb.AppendLine()
    if ($c.Summary) {
        $stampNow = $end.AddMinutes(3).ToString("yyyy-MM-dd HH:mm")
        if ($de) {
            [void]$sb.AppendLine("## Zusammenfassung"); [void]$sb.AppendLine(); [void]$sb.AppendLine($c.Summary.Trim()); [void]$sb.AppendLine()
            [void]$sb.AppendLine("_KI-Zusammenfassung von $summarySource am $stampNow. Bitte vor dem Weitergeben prüfen._")
        } else {
            [void]$sb.AppendLine("## Summary"); [void]$sb.AppendLine(); [void]$sb.AppendLine($c.Summary.Trim()); [void]$sb.AppendLine()
            [void]$sb.AppendLine("_AI summary by $summarySource on $stampNow. Please review before sharing._")
        }
        [void]$sb.AppendLine()
    }
    if ($c.Notes) {
        [void]$sb.AppendLine($(if ($de) { "## Meine Notizen" } else { "## My notes" })); [void]$sb.AppendLine()
        foreach ($line in ($c.Notes.Trim() -split "`r?`n")) { [void]$sb.AppendLine("- $line") }
        [void]$sb.AppendLine()
    }
    [void]$sb.AppendLine($(if ($de) { "## Transkript" } else { "## Transcript" })); [void]$sb.AppendLine()
    foreach ($line in ($c.Text.Trim() -split "`r?`n")) {
        $who, $at, $said = $line -split '\|', 3
        $mm, $ss = $at -split ':'
        [void]$sb.AppendLine(("**[{0:00}:{1:00}:{2:00}] {3}:** {4}" -f [int][Math]::Floor([int]$mm / 60), ([int]$mm % 60), [int]$ss, $who, $said))
        [void]$sb.AppendLine()
    }
    $dir = Join-Path $notes $start.ToString("yyyy-MM")
    New-Item -ItemType Directory $dir -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $dir "$base.md"), $sb.ToString(), $utf8)
}

# ---- settings ----------------------------------------------------------------------------------------------
# A Business trial that began nine days ago (21 days left), the built-in model for summaries and questions, the
# first start done. No automatic update check: a screenshot must not depend on what the network says today.
$settings = [ordered]@{
    general       = [ordered]@{ language = $Lang; notes_folder = $NotesFolder; appearance = $Theme; autostart = $false; told_about_tray = $true
                                window = [ordered]@{ x = 60; y = 40; width = $Width; height = $Height; maximized = $false; rule = 2 } }
    license       = [ordered]@{ usage = "business"; business_since = (Get-Date).AddDays(-9).ToString("yyyy-MM-dd") }
    recording     = [ordered]@{ minimum_seconds = 5 }
    transcription = [ordered]@{ model = "parakeet"; language = "auto"; separate_speakers = $true }
    summary       = [ordered]@{ auto = $true; provider = "local"; local_model = "qwen3.5-9b" }
    updates       = [ordered]@{ auto = $false }
    onboarding    = [ordered]@{ step = 7; done = $true; summary_hint_shown = $true }
}
[IO.File]::WriteAllText((Join-Path $Out "settings.json"), ($settings | ConvertTo-Json -Depth 6), $utf8)
"Demo data ($Lang, $Theme): $((Get-ChildItem $notes -Recurse -Filter *.md).Count) notes in $Out"
