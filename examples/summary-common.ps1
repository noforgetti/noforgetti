# Shared by the summarize-with-*.ps1 examples: reading a Noforgetti note, the instructions
# for the model, and appending the result. Dot-source it; it does nothing on its own.

function Read-MeetingNote([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { throw "Note not found: $Path" }

    $text = [IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8)

    # Drop the YAML frontmatter; the model only needs the transcript.
    $body = $text -replace '(?s)\A---\r?\n.*?\r?\n---\r?\n', ''
    if ($body.Trim().Length -eq 0) { throw "The note contains no transcript: $Path" }

    # Noforgetti writes its notes in the Windows display language; older notes only show it
    # in the speaker labels.
    $german = $text -match '(?m)^## Transkript' -or $text -match '\*\*(\[[^\]]*\] )?(Ich|Teilnehmer):\*\*'

    $instructions = if ($german) {
        @'
Du bekommst das Transkript eines Gesprächs. "Ich" ist die Person, die das Gespräch aufgenommen hat, "Teilnehmer" sind alle anderen.
Das Transkript stammt aus einer automatischen Spracherkennung: Einzelne Wörter, Namen und Fachbegriffe können falsch erkannt sein, manche Passagen fehlen. Erschließe die Bedeutung aus dem Zusammenhang, erfinde aber nichts, was nicht gesagt wurde. Wenn etwas unklar bleibt, schreib das.
Antworte auf Deutsch in Markdown mit genau diesen Abschnitten und lass einen Abschnitt weg, wenn es dazu nichts gibt:
### Kurzfassung
2 bis 4 Sätze.
### Entscheidungen
### Aufgaben
Als Checkliste "- [ ] Wer: Was (bis wann, falls genannt)".
### Offene Fragen
Keine Einleitung und kein Schlusssatz.
'@
    }
    else {
        @'
You receive the transcript of a call. "Me" is the person who recorded it, "Participants" are everyone else.
The transcript comes from automatic speech recognition: single words, names and terms may be misheard and some passages may be missing. Infer the meaning from context, but do not invent anything that was not said. If something stays unclear, say so.
Answer in English, in Markdown, with exactly these sections, leaving out a section when there is nothing for it:
### Short summary
2 to 4 sentences.
### Decisions
### Action items
As a checklist "- [ ] Who: What (by when, if mentioned)".
### Open questions
No introduction and no closing sentence.
'@
    }

    $partInstructions = if ($german) {
        'Fasse diesen Teil eines Gesprächs-Transkripts in Stichpunkten zusammen: Themen, Entscheidungen, Aufgaben mit Verantwortlichen, offene Fragen. Erfinde nichts. Antworte auf Deutsch.'
    }
    else {
        'Summarise this part of a meeting transcript as bullet points: topics, decisions, action items with owners, open questions. Do not invent anything. Answer in English.'
    }

    [pscustomobject]@{
        Transcript       = $body.Trim()
        Language         = if ($german) { 'de' } else { 'en' }
        Instructions     = $instructions.Trim()
        PartInstructions = $partInstructions
    }
}

function Split-Transcript([string]$Transcript, [int]$MaxLength) {
    if ($Transcript.Length -le $MaxLength) { return , $Transcript }

    # Cut at line breaks so no utterance is split in half.
    $chunks = [Collections.Generic.List[string]]::new()
    $current = [Text.StringBuilder]::new()
    foreach ($line in $Transcript -split "`r?`n") {
        if ($current.Length + $line.Length + 1 -gt $MaxLength -and $current.Length -gt 0) {
            $chunks.Add($current.ToString())
            [void]$current.Clear()
        }
        [void]$current.AppendLine($line)
    }
    if ($current.Length -gt 0) { $chunks.Add($current.ToString()) }
    return , $chunks.ToArray()
}

function Add-MeetingSummary([string]$Path, $Meeting, [string]$Summary, [string]$Source) {
    if ([string]::IsNullOrWhiteSpace($Summary)) { throw 'The model returned an empty summary.' }

    $heading = if ($Meeting.Language -eq 'de') { '## Zusammenfassung' } else { '## Summary' }
    $footer = if ($Meeting.Language -eq 'de') {
        "_KI-Zusammenfassung von $Source am $(Get-Date -Format 'yyyy-MM-dd HH:mm'). Bitte vor dem Weitergeben prüfen._"
    }
    else {
        "_AI summary by $Source on $(Get-Date -Format 'yyyy-MM-dd HH:mm'). Please review before sharing._"
    }

    $block = "`n`n$heading`n`n$($Summary.Trim())`n`n$footer`n"
    [IO.File]::AppendAllText($Path, $block, [Text.UTF8Encoding]::new($false))
}
