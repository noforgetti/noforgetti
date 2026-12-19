<#
.SYNOPSIS
    Takes the raw screenshots of the app for the website, the help pages and the README (Windows).

.DESCRIPTION
    Builds fictional demo data (scripts\demo-data.ps1, German and English), starts a debug build of the app
    with the GPUI Kit driver on it, opens each page and saves every window of the app as a PNG with
    scripts\window-shot.ps1. Calls are played from synthetic speech (NOFORGETTI_FAKE_AUDIO), so the Live page,
    the card and the pill show a real, if invented, call.

    The raw files are whole windows including Windows' own title bar and invisible borders; cropping, framing
    and the webp/PNG output are a second step (see the commit that added the pictures).

    Usage: pwsh -File scripts\screenshots.ps1 -Exe <noforgetti.exe built with --features driver> -Out <folder>
           [-Only history,note,...] [-Lang de,en]
    The test apps get their own NOFORGETTI_DATA_DIR and are stopped by process id: the installed Noforgetti has
    the same process name and must keep running.
#>
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Out,
    [string]$Models = (Join-Path $env:APPDATA "Noforgetti\models"),
    [string[]]$Only = @(),
    [string[]]$Lang = @("de", "en")
)
$ErrorActionPreference = "Stop"
# pwsh -File passes "a,b" as one string.
$Only = @($Only | ForEach-Object { $_ -split "," } | Where-Object { $_ }); $Lang = @($Lang | ForEach-Object { $_ -split "," })
$here = $PSScriptRoot
$utf8 = New-Object Text.UTF8Encoding $false
New-Item -ItemType Directory $Out -Force | Out-Null
$work = Join-Path ([IO.Path]::GetTempPath()) "nf-screens"
$env:NOFORGETTI_MODELS_DIR = $Models
Add-Type -AssemblyName System.Speech

function Want([string]$name) { $Only.Count -eq 0 -or $Only -contains $name }

# ---- synthetic calls ---------------------------------------------------------------------------------------
# One side per file, on a common timeline: what I say goes to mic.wav, what the others say to system.wav.
function Speak([string]$voiceLike, [string]$culture, [string]$text) {
    $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $v = $s.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -like "$culture*" -and $_.VoiceInfo.Name -like "*$voiceLike*" } | Select-Object -First 1
    if (-not $v) { $v = $s.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -like "$culture*" } | Select-Object -First 1 }
    $s.SelectVoice($v.VoiceInfo.Name)
    $ms = New-Object IO.MemoryStream
    $s.SetOutputToAudioStream($ms, (New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)))
    $s.Speak($text); $s.Dispose()
    , $ms.ToArray()   # raw 16 kHz mono PCM
}
function Write-Wav([string]$path, [byte[]]$pcm) {
    $fs = [IO.File]::Create($path); $w = New-Object IO.BinaryWriter $fs
    $w.Write([Text.Encoding]::ASCII.GetBytes("RIFF")); $w.Write([int](36 + $pcm.Length)); $w.Write([Text.Encoding]::ASCII.GetBytes("WAVEfmt "))
    $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]16000); $w.Write([int]32000); $w.Write([int16]2); $w.Write([int16]16)
    $w.Write([Text.Encoding]::ASCII.GetBytes("data")); $w.Write([int]$pcm.Length); $w.Write($pcm); $w.Flush(); $fs.Dispose()
}
# $turns: @(@("me"|"others", seconds-before, text), ...); the track the turn is not on gets silence for its length.
function New-Call([string]$dir, [string]$lang, $turns, [bool]$micMuted, [int]$minSeconds) {
    New-Item -ItemType Directory $dir -Force | Out-Null
    $culture = if ($lang -eq "de") { "de" } else { "en" }
    $mic = New-Object IO.MemoryStream; $sys = New-Object IO.MemoryStream
    foreach ($t in $turns) {
        $gap = New-Object byte[] ([int]($t[1] * 32000))
        $mic.Write($gap, 0, $gap.Length); $sys.Write($gap, 0, $gap.Length)
        $voice = if ($t[0] -eq "me") { if ($lang -eq "de") { "Stefan" } else { "Zira" } } else { if ($lang -eq "de") { "Katja" } else { "Zira" } }
        $pcm = Speak $voice $culture $t[2]
        $quiet = New-Object byte[] $pcm.Length
        if ($t[0] -eq "me" -and -not $micMuted) { $mic.Write($pcm, 0, $pcm.Length) } else { $mic.Write($quiet, 0, $quiet.Length) }
        if ($t[0] -eq "others") { $sys.Write($pcm, 0, $pcm.Length) } else { $sys.Write($quiet, 0, $quiet.Length) }
    }
    # Pad both to the same length, at least $minSeconds (the muted warning needs a minute of silence).
    $len = [Math]::Max([Math]::Max($mic.Length, $sys.Length), $minSeconds * 32000)
    foreach ($s in $mic, $sys) { $pad = New-Object byte[] ($len - $s.Length); $s.Write($pad, 0, $pad.Length) }
    Write-Wav (Join-Path $dir "mic.wav") $mic.ToArray(); Write-Wav (Join-Path $dir "system.wav") $sys.ToArray()
}
$dialog = @{
    de = @(@("others", 1, "Guten Morgen, hier ist Frau Lindner. Ich wollte kurz über das Angebot für unsere Praxis sprechen."),
           @("me", 1, "Guten Morgen, Frau Lindner. Das Angebot schicke ich Ihnen bis Mittwoch."),
           @("others", 1, "Sehr gut. Wir brauchen sechs Arbeitsplätze, zwei am Empfang und vier in den Behandlungsräumen."),
           @("me", 1, "Verstanden. Ich rechne mit einem Festpreis und der Umstellung an einem Samstag."),
           @("others", 1, "Das ist ideal. Ich entscheide am Donnerstag."))
    en = @(@("others", 1, "Good morning, this is Ms Lindner. I wanted to talk briefly about the quote for our practice."),
           @("me", 1, "Good morning, Ms Lindner. I will send you the quote by Wednesday."),
           @("others", 1, "Great. We need six workstations, two at reception and four in the treatment rooms."),
           @("me", 1, "Understood. I will calculate a fixed price and the switch on a Saturday."),
           @("others", 1, "That is ideal. I will decide on Thursday."))
}
$callTitle = @{ de = "Angebot Praxis Lindner"; en = "Quote Lindner Physio" }

# ---- running the app ---------------------------------------------------------------------------------------
function Set-Settings([string]$data, [scriptblock]$change) {
    $file = Join-Path $data "settings.json"
    $j = Get-Content $file -Raw -Encoding utf8 | ConvertFrom-Json
    & $change $j
    [IO.File]::WriteAllText($file, ($j | ConvertTo-Json -Depth 8), $utf8)
}
function Start-App([string]$data, [string[]]$appArgs, [hashtable]$env = @{}, [bool]$driver = $false) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo $Exe
    $psi.Arguments = ($appArgs | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join ' '
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables["NOFORGETTI_DATA_DIR"] = $data
    $psi.EnvironmentVariables["NOFORGETTI_MODELS_DIR"] = $Models
    foreach ($k in $env.Keys) { $psi.EnvironmentVariables[$k] = $env[$k] }
    if ($driver) {
        $psi.EnvironmentVariables["GPUI_KIT_DRIVER"] = "stdin"
        $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true
        $psi.StandardInputEncoding = New-Object Text.UTF8Encoding $false
    }
    [System.Diagnostics.Process]::Start($psi)
}
function Send($app, [string]$line) { $app.StandardInput.WriteLine($line); $app.StandardInput.Flush(); Start-Sleep -Milliseconds 500 }
function Shot($app, [string]$name) {
    & (Join-Path $here "window-shot.ps1") -ProcId $app.Id -Out (Join-Path $Out $name) | Out-Null
}
# Stops the test app, by id only.
function Stop-App($app) { if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }; $app.WaitForExit(5000) | Out-Null }

# Starts the app on $route, waits, saves the windows as "<lang>-<name>-<n>.png", stops it.
function Page([string]$lang, [string]$name, [string]$route, [string]$data, [int]$wait = 8, [string[]]$more = @(), [hashtable]$env = @{}, [scriptblock]$steps = $null, [int]$height = 800, [int]$width = 1280) {
    if (-not (Want $name)) { return }
    # rule = the app's current first-start rule, or the app drops the saved size once (main.rs, WindowPlace::RULE).
    Set-Settings $data { param($j) $j.general.window.height = $height; $j.general.window.width = $width; $j.general.window | Add-Member rule 2 -Force }
    "  $lang $name"
    $app = Start-App $data (@("--route", $route) + $more) $env ($null -ne $steps)
    try {
        Start-Sleep $wait
        if ($steps) { & $steps $app }
        [TrayWin]::SetCursorPos(0, 0) | Out-Null   # no tooltip from wherever the mouse happens to rest
        Start-Sleep -Milliseconds 600
        Shot $app "$lang-$name"
    } finally { Stop-App $app }
}

# The menu at the icon is a native popup. The icon's hidden window gets the message Windows sends for a right
# click (tray-icon's WM_USER_TRAYICON, then WM_RBUTTONUP), the menu opens at the cursor, and its window is
# one of the process's windows like any other.
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public class TrayWin {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  public static bool RightClick(uint pid) { IntPtr r = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var s = new StringBuilder(256); GetClassName(h, s, 256); if (p == pid && s.ToString() == "tray_icon_app") r = h; return true; }, IntPtr.Zero);
    return r != IntPtr.Zero && PostMessage(r, 6002, IntPtr.Zero, (IntPtr)0x205); }
}
"@
function Tray-Menu([string]$lang, [string]$data) {
    if (-not (Want "tray-menu")) { return }
    "  $lang tray-menu"
    $app = Start-App $data @("--tray") @{ NOFORGETTI_UPDATE_FAKE = "uptodate" }
    try {
        Start-Sleep 8
        [TrayWin]::SetCursorPos(2300, 1100) | Out-Null   # the menu opens where the cursor is, away from everything else
        [TrayWin]::RightClick([uint32]$app.Id) | Out-Null
        Start-Sleep 2
        Shot $app "$lang-tray-menu"
    } finally { Stop-App $app }
}

# The General page shows the notes folder: a drive made with subst gives it a path that is nobody's.
$drive = "N:"
if (Test-Path "$drive\") { throw "$drive is in use; free it or change `$drive" }

foreach ($l in $Lang) {
    "== $l"
    $root = Join-Path $work $l
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory $root | Out-Null
    subst $drive $root
    $light = "$drive\Light"; $dark = "$drive\Dark"
    foreach ($set in @(@($light, "Light"), @($dark, "Dark"))) {
        & (Join-Path $here "demo-data.ps1") -Out $set[0] -Lang $l -Theme $set[1] -NotesFolder "$drive\Noforgetti" | Out-Null
    }
    $hero = (Get-ChildItem "$drive\Noforgetti\Meetings\2026-12" -Filter "*1400*" | Select-Object -Last 1).FullName
    $darkHero = $hero
    $fake = @{ NOFORGETTI_UPDATE_FAKE = "uptodate" }

    Page $l "history" "history" $light 8 @() $fake
    Page $l "history-dark" "history" $dark 8 @() $fake
    # The note is taller: the summary, the own notes and the start of the transcript in one picture.
    Page $l "note" "note:$hero" $light 8 @() $fake $null 1200
    Page $l "note-dark" "note:$darkHero" $dark 8 @() $fake $null 1200
    # The README's pictures: the window at its usual 1280 x 800, framed afterwards on a lime or aubergine backdrop.
    Page $l "readme-history" "history" $light 8 @() $fake $null 800 1280
    Page $l "readme-history-dark" "history" $dark 8 @() $fake $null 800 1280
    Page $l "readme-note" "note:$hero" $light 8 @() $fake $null 800 1280
    Page $l "readme-note-dark" "note:$darkHero" $dark 8 @() $fake $null 800 1280
    foreach ($s in "recording", "transcription", "summary", "general", "privacy", "license", "about") { Page $l "settings-$s" "settings:$s" $light 8 @() $fake }

    # Ask: a real answer from the built-in model on this computer, with its sources.
    $q = if ($l -eq "de") { @("Deine Frage", "Bis wann muss das Angebot für die Praxis Lindner raus?") } else { @("Your question", "When does the quote for Lindner Physio have to go out?") }
    Page $l "ask" "ask" $light 8 @() $fake { param($app)
        Send $app "click label:`"$($q[0])`""; Send $app "type $($q[1])"; Send $app "key enter"
        Start-Sleep 170   # the model loads, searches the notes and writes
    }

    # First start: the welcome step and the "Private or Business?" step, on a fresh data folder.
    foreach ($step in @(@("welcome", 0), @("first-start", 1))) {
        $fresh = "$drive\First"
        & (Join-Path $here "demo-data.ps1") -Out $fresh -Lang $l -NotesFolder (Join-Path $fresh "Documents\Noforgetti") | Out-Null
        Remove-Item (Join-Path $fresh "Documents") -Recurse -Force
        Set-Settings $fresh { param($j) $j.onboarding.done = $false; $j.onboarding.step = $step[1]; $j.license.usage = ""; $j.license.PSObject.Properties.Remove("business_since") }
        Page $l $step[0] "history" $fresh 8 @() $fake
    }

    # Before the calls: a recording that is killed is found again at the next start and becomes a note ("latest note").
    Tray-Menu $l $light

    # Calls from synthetic speech: the card (Ask mode), the Live page, the pill, and the muted microphone.
    $callDir = "$drive\call"; $mutedDir = "$drive\muted"
    if ((Want "live") -or (Want "card") -or (Want "pill")) { # Three or four turns: all of them fit on the Live page without scrolling (the muted call shows the whole dialog).
        New-Call $callDir $l ($dialog[$l][0..$(if ($l -eq "de") { 3 } else { 2 })]) $false 0 }
    if (Want "live-mic-muted") { New-Call $mutedDir $l $dialog[$l] $true 75 }
    $title = $callTitle[$l]
    $callArgs = @("--fake-call", "Teams:${title}:600")
    Set-Settings $light { param($j) $j.recording | Add-Member start_mode "Always" -Force }
    Page $l "live" "live" $light 29 $callArgs @{ NOFORGETTI_FAKE_AUDIO = $callDir; NOFORGETTI_UPDATE_FAKE = "uptodate" }
    Page $l "live-mic-muted" "live" $light 80 $callArgs @{ NOFORGETTI_FAKE_AUDIO = $mutedDir; NOFORGETTI_UPDATE_FAKE = "uptodate" }
    Set-Settings $light { param($j) $j.recording | Add-Member start_mode "Ask" -Force }
    Page $l "card" "history" $light 9 $callArgs @{ NOFORGETTI_FAKE_AUDIO = $callDir; NOFORGETTI_UPDATE_FAKE = "uptodate" }
    subst $drive /d
}
"Raw screenshots in $Out"
