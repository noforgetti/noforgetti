<#
.SYNOPSIS
    Appends a meeting summary to a Noforgetti note, written by a local model via Ollama.

.DESCRIPTION
    Nothing leaves your PC. Install Ollama (https://ollama.com), pull a model once, e.g.

        ollama pull qwen2.5:7b

    and set it as Noforgetti's after-note command (`general.after_note_command` in settings.json, see examples/README.md):

        pwsh -NoProfile -File "C:\Tools\summarize-with-ollama.ps1" -Note {note}

    Long meetings are summarised in parts first and then combined, so they fit the model's
    context window. Quality depends on the model: 7-8B models give usable summaries, larger
    ones (e.g. qwen2.5:14b, gemma3:12b) noticeably better ones if your PC can run them.

.EXAMPLE
    .\summarize-with-ollama.ps1 -Note "C:\Users\me\Documents\Noforgetti\Meetings\2026-12\2026-12-14 Weekly.md" -Model gemma3:12b
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Note,
    [string]$Model = 'qwen2.5:7b',
    [string]$Endpoint = 'http://localhost:11434',
    [int]$ContextTokens = 32768,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'summary-common.ps1')

function Invoke-Ollama([string]$System, [string]$User) {
    $body = @{
        model    = $Model
        stream   = $false
        options  = @{ num_ctx = $ContextTokens; temperature = 0.2 }
        messages = @(@{ role = 'system'; content = $System }, @{ role = 'user'; content = $User })
    } | ConvertTo-Json -Depth 6

    $response = Invoke-RestMethod -Method Post -Uri "$Endpoint/api/chat" -ContentType 'application/json; charset=utf-8' `
        -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 1800
    return $response.message.content.Trim()
}

$meeting = Read-MeetingNote -Path $Note

# Roughly 3 characters per token for German, with room left for the instructions and the answer.
$chunkSize = [int]($ContextTokens * 3 * 0.6)
$chunks = Split-Transcript -Transcript $meeting.Transcript -MaxLength $chunkSize

if ($DryRun) {
    Write-Host "Would send $($meeting.Transcript.Length) characters ($($meeting.Language)) in $($chunks.Count) part(s) to $Model at $Endpoint."
    Write-Host $meeting.Instructions
    return
}

if ($chunks.Count -eq 1) {
    $summary = Invoke-Ollama $meeting.Instructions $meeting.Transcript
}
else {
    $partial = for ($i = 0; $i -lt $chunks.Count; $i++) {
        Write-Host "Summarising part $($i + 1) of $($chunks.Count)…"
        "Part $($i + 1):`n" + (Invoke-Ollama $meeting.PartInstructions $chunks[$i])
    }
    $summary = Invoke-Ollama $meeting.Instructions ($partial -join "`n`n")
}

Add-MeetingSummary -Path $Note -Meeting $meeting -Summary $summary -Source "Ollama ($Model)"
Write-Host "Summary appended to $Note"
