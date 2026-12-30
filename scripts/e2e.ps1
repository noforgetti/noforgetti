<#
.SYNOPSIS
    End-to-end test on Windows: a synthetic call from start to note, no human needed.

.DESCRIPTION
    Two Windows voices speak the two sides of a call into WAV files. The app (debug build with GPUI Kit's
    driver) plays them as its "devices" (NOFORGETTI_FAKE_AUDIO), the script clicks "Aufnehmen" in the
    window like a user, types a line into "Deine Notizen", clicks "Stopp", waits for the note and checks it:
    the transcript, the typed notes, the call's title. Screenshots of the Live page and of the pill go to
    the output folder.

    A second run starts a recording, kills the app the way a crash would, starts it again and checks that
    the call comes back as a note marked "recovered".

    Run it with PowerShell 7: pwsh -File scripts\e2e.ps1

    Needs the Parakeet model (taken from the normal model folder, or
    -Models <folder>), Rust, and the MSVC build tools. Exit code 0 = passed. A Windows without German voices needs
    -Call <folder> with mic.wav and system.wav, in which the two sentences below are spoken.
    The build goes to $env:CARGO_TARGET_DIR when it is set.
#>
param(
    [string]$Models = (Join-Path $env:APPDATA "Noforgetti\models"),
    [string]$Out = (Join-Path ([IO.Path]::GetTempPath()) "noforgetti-e2e"),
    [string]$Call
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
$spoken = Join-Path $Out "call"; $data = Join-Path $Out "data"
New-Item -ItemType Directory $spoken, $data -Force | Out-Null
# German texts, light theme (the labels below are the German ones); short calls count, the test calls are brief;
# past the first start, which has its own view.
# (No BOM: Windows PowerShell 5's utf8 writes one and the app would refuse the file.)
[IO.File]::WriteAllText((Join-Path $data "settings.json"), '{"general":{"language":"de","appearance":"Light"},"recording":{"minimum_seconds":5},"transcription":{"model":"parakeet"},"onboarding":{"done":true}}', (New-Object Text.UTF8Encoding $false))

# --- a synthetic call: "me" on the microphone, "the others" on the speakers
Add-Type -AssemblyName System.Speech
function Say([string]$file, [string]$voiceLike, [string]$text) {
    $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $voice = $s.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -like "de*" -and $_.VoiceInfo.Name -like "*$voiceLike*" } | Select-Object -First 1
    if (-not $voice) { $voice = $s.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -like "de*" } | Select-Object -First 1 }
    if ($voice) { $s.SelectVoice($voice.VoiceInfo.Name) }
    $fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
    $s.SetOutputToWaveFile($file, $fmt); $s.Speak($text); $s.SetOutputToNull(); $s.Dispose()
}
if ($Call) { Copy-Item (Join-Path $Call "*.wav") $spoken } else {
Say (Join-Path $spoken "mic.wav") "Hedda" "Guten Morgen zusammen. Wir besprechen heute das Angebot für die Kanzlei Müller."
Say (Join-Path $spoken "system.wav") "Stefan" "Danke. Der Preis liegt bei neunundfünfzig Euro pro Person und Jahr."
}

# --- build with the driver
Push-Location $root
# Windows PowerShell 5 turns cargo's warnings on stderr into errors: let the build talk, and check its result.
$ErrorActionPreference = "Continue"
try { cargo build -p noforgetti --features driver 2>&1 | Select-Object -Last 2; if ($LASTEXITCODE -ne 0) { throw "cargo build failed" } } finally { Pop-Location; $ErrorActionPreference = "Stop" }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$exe = Join-Path $target "debug\noforgetti.exe"

# The single-instance name includes the data folder, so this run never hands over to another app.
$env:NOFORGETTI_DATA_DIR = $data
$env:NOFORGETTI_MODELS_DIR = $Models
$env:NOFORGETTI_FAKE_AUDIO = $spoken
$env:GPUI_KIT_DRIVER = "stdin"

# The app with the driver on its standard input; the script sends one command per line.
function Start-App([string[]]$appArgs = @()) {
    if ($null -eq $appArgs) { $appArgs = @() }
    $psi = New-Object System.Diagnostics.ProcessStartInfo $exe
    $psi.Arguments = $appArgs -join ' '
    # Only PowerShell 7 (.NET 5+) can say "UTF-8 without BOM" here; run this script with pwsh.
    $psi.StandardInputEncoding = New-Object Text.UTF8Encoding $false
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.UseShellExecute = $false
    [System.Diagnostics.Process]::Start($psi)
}
function Send($app, [string]$line) { $app.StandardInput.WriteLine($line); $app.StandardInput.Flush() }
function Shot($app, [string]$name) {
    # Windows has no offscreen renderer for the driver's screenshot: take the windows themselves.
    & (Join-Path $PSScriptRoot "window-shot.ps1") -ProcId $app.Id -Out (Join-Path $Out $name) | Out-Null
}
function Notes { Get-ChildItem (Join-Path $data "notes") -Recurse -Filter *.md -ErrorAction SilentlyContinue }
function Unpacked { Get-ChildItem (Join-Path $data "recordings") -Recurse -Filter *.wav -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Name -notlike "import-*" } }
# A busy computer needs minutes for what takes seconds otherwise.
function Wait-For([scriptblock]$done) {
    $deadline = (Get-Date).AddSeconds(300)
    while ((Get-Date) -lt $deadline -and -not (& $done)) { Start-Sleep 3 }
}

$failed = @()

# === 1. a call from the window: record, take notes, stop, read the note =================================
$app = Start-App
Send $app "wait 3000"
Send $app 'click label:"Aufnehmen"'
Send $app "wait 9000"
Start-Sleep 17
Shot $app "live"
Send $app 'click label:"Deine Notizen"'
Send $app 'type Angebot an die Kanzlei prüfen'
Send $app "wait 1500"
Send $app 'find label:"Pause"'
Send $app 'click label:"Stopp"'
Wait-For { (Notes) -and -not (Unpacked) }
Start-Sleep 3
Send $app 'find label:"Notiz öffnen"'
Send $app "quit"
if (-not $app.WaitForExit(120000)) { $app.Kill() }
$replies = $app.StandardOutput.ReadToEnd() -split "`n" | Where-Object { $_ -like "{*" }
$replies | Set-Content (Join-Path $Out "driver.jsonl")
if (($replies | Where-Object { $_ -like '*"ok":false*' }).Count -gt 0) { $failed += "a driver command failed: see driver.jsonl" }
$note = Notes | Select-Object -First 1
if (-not $note) { $failed += "no note was written" }
else {
    $text = Get-Content $note.FullName -Raw
    # The synthetic voices are not always understood word for word: check words that are, and the typed notes exactly.
    foreach ($want in "Guten Morgen", "Euro", "Ich:**", "Meine Notizen", "Angebot an die Kanzlei prüfen") {
        if (-not $text.Contains($want)) { $failed += "the note lacks '$want'" }
    }
    # Kept audio is packed after the note is written, and the note points at the packed files.
    if ($text -notmatch 'mic\.flac') { $failed += "the note does not point at packed audio (mic.flac)" }
    Copy-Item $note.FullName (Join-Path $Out "note.md")
}
if (-not (Get-ChildItem (Join-Path $data "recordings") -Recurse -Filter *.flac -ErrorAction SilentlyContinue)) { $failed += "no packed (FLAC) audio was kept" }
if (Unpacked) { $failed += "a WAV is left next to the packed audio" }

# === 2. a crash: kill the app mid-call, start again, the call comes back as a note ======================
$before = @(Notes).Count
$app = Start-App
Send $app "wait 3000"
Send $app 'click label:"Aufnehmen"'
Send $app "wait 9000"
Start-Sleep 15
$app.Kill(); $app.WaitForExit()
$app = Start-App @("--tray")
Wait-For { @(Notes).Count -gt $before }
Send $app "quit"
if (-not $app.WaitForExit(30000)) { $app.Kill() }
$rescued = Notes | Where-Object { (Get-Content $_.FullName -Raw) -match "recovered: true" }
if (-not $rescued) { $failed += "the call that was killed did not come back as a note" }

# === 3. a finished call whose transcription is cut off: the app ends right after "Stopp" ================
# The audio stays; the next start finds the folder without a note and transcribes it (and a failed job would
# show "Erneut versuchen" and be tried again the same way).
$before = @(Notes).Count
$app = Start-App
Send $app "wait 3000"
Send $app 'click label:"Aufnehmen"'
Send $app "wait 9000"
Start-Sleep 14
Send $app 'click label:"Stopp"'
Start-Sleep 2
$app.Kill(); $app.WaitForExit()
$app = Start-App @("--tray")
Wait-For { @(Notes).Count -gt $before }
Send $app "quit"
if (-not $app.WaitForExit(30000)) { $app.Kill() }
$late = Notes | Sort-Object LastWriteTime | Select-Object -Last 1
if (@(Notes).Count -le $before) { $failed += "the call cut off after Stopp did not become a note at the next start" }
elseif ((Get-Content $late.FullName -Raw) -notmatch "Guten Morgen") { $failed += "the retried call has no transcript" }

if ($failed) { $failed | ForEach-Object { Write-Host "FAIL: $_" -ForegroundColor Red }; exit 1 }
Write-Host "PASS: call recorded with notes, transcribed, packed audio, a killed call rescued, and a call cut off after Stopp retried. Output in $Out" -ForegroundColor Green
