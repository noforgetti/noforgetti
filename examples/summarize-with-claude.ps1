<#
.SYNOPSIS
    Asks Claude for a meeting summary and appends it to a Noforgetti note.

.DESCRIPTION
    Use it as Noforgetti's after-note command (`general.after_note_command` in settings.json, see examples/README.md):

        pwsh -NoProfile -File "C:\Tools\summarize-with-claude.ps1" -Note {note}

    It reads the transcript, asks Claude for a short summary with decisions, action items and
    open questions, and appends it under "## Summary" / "## Zusammenfassung".

    PRIVACY: this sends the transcript to Anthropic's API. Only use it when the meeting participants and your organisation are fine with that.

    Credentials (one of):
      - ANTHROPIC_API_KEY environment variable (create a key at https://platform.claude.com), or
      - a signed-in Anthropic CLI ("ant auth login"); the script then uses its access token.

    If Claude declines a request, the API automatically retries it on a fallback model
    ("fallbacks": "default"); a summary that is still declined is reported, nothing is written.

.EXAMPLE
    .\summarize-with-claude.ps1 -Note "C:\Users\me\Documents\Noforgetti\Meetings\2026-12\2026-12-14 Weekly.md" -DryRun
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Note,
    [string]$Model = 'claude-opus-5-5',
    [ValidateSet('low', 'medium', 'high')][string]$Effort = 'medium',
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'summary-common.ps1')

$meeting = Read-MeetingNote -Path $Note
if ($DryRun) {
    Write-Host "Would send $($meeting.Transcript.Length) characters ($($meeting.Language)) to $Model."
    Write-Host $meeting.Instructions
    return
}

$headers = @{
    'anthropic-version' = '2026-10-21'
    'anthropic-beta'    = 'server-side-fallback-2026-07-01'
}

if ($env:ANTHROPIC_API_KEY) {
    $headers['x-api-key'] = $env:ANTHROPIC_API_KEY
}
elseif (Get-Command ant -ErrorAction SilentlyContinue) {
    $headers['Authorization'] = 'Bearer ' + (ant auth print-credentials --access-token).Trim()
}
else {
    throw 'No credentials: set ANTHROPIC_API_KEY or sign in with "ant auth login".'
}

$body = @{
    model         = $Model
    max_tokens    = 16000
    output_config = @{ effort = $Effort }
    fallbacks     = 'default'
    system        = $meeting.Instructions
    messages      = @(@{ role = 'user'; content = $meeting.Transcript })
} | ConvertTo-Json -Depth 6

$response = Invoke-RestMethod -Method Post -Uri 'https://api.anthropic.com/v1/messages' `
    -Headers $headers -ContentType 'application/json; charset=utf-8' `
    -Body ([Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 600

if ($response.stop_reason -eq 'refusal') {
    throw "Claude declined to summarise this meeting ($($response.stop_details.category))."
}

# Thinking blocks come first and are empty by default; the answer is in the text blocks.
$summary = ($response.content | Where-Object type -eq 'text' | ForEach-Object text) -join "`n"
if ($response.stop_reason -eq 'max_tokens') { $summary += "`n`n_(…)_" }

Add-MeetingSummary -Path $Note -Meeting $meeting -Summary $summary -Source "Claude ($($response.model))"
Write-Host "Summary appended to $Note"
