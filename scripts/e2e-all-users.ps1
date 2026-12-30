<#
.SYNOPSIS
    End-to-end test of the installation for everyone on a computer (`--install --all-users`), as deployment tools do it.

.DESCRIPTION
    Without -Real everything goes to a temp folder and a private registry branch (see install.rs), and no admin rights
    are needed. Steps: a user has their own copy running, the IT installs the app for everyone, the user's copy hands
    over and goes; a new version is put in place while the app runs; the switch "start when signing in"; with -Models a
    new user transcribes offline with the models of the computer; uninstall while the app runs.

    -Real installs into the real "Program Files" and HKLM, once as this administrator and once as SYSTEM (what Intune
    does), and removes it again. It also sets rules in HKLM and asks the app about them. All of it runs without the C++
    runtime and Media Foundation, which a freshly installed Windows N does not have: their files get another name in
    System32 meanwhile. It is for throwaway machines such as CI and refuses to run where Noforgetti is installed. -WithModels lets SYSTEM load the models too (about
    700 MB), and this user then transcribes offline with them. After that the offline package is made, opened and installed
    with the firewall closed for it.
#>
param(
    [string]$Exe,
    [string]$Out = (Join-Path ([IO.Path]::GetTempPath()) "noforgetti-e2e-all-users"),
    [string]$Models,
    [string]$Wav,
    [switch]$Real,
    [switch]$WithModels
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Exe) {
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
    $Exe = Join-Path $targetDir "debug\noforgetti.exe"
}
if (-not (Test-Path $Exe)) { throw "Build first: cargo build -p noforgetti ($Exe)" }
Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
$dl = Join-Path $Out "downloads"; $data = Join-Path $Out "data"
New-Item -ItemType Directory $dl, $data -Force | Out-Null
$downloaded = Join-Path $dl "Noforgetti.exe"; Copy-Item $Exe $downloaded
$newer = Join-Path $dl "Noforgetti-new.exe"; Copy-Item $Exe $newer
# Trailing bytes after the program change the hash and do not stop it from running.
[IO.File]::AppendAllText($newer, "new-version")

$failed = @()
function Check([string]$what, [bool]$ok) { if ($ok) { "  ok   $what" } else { "  FAIL $what"; $script:failed += $what } }
function Until([int]$seconds, [scriptblock]$true_) {
    $end = (Get-Date).AddSeconds($seconds)
    while (-not (& $true_)) { if ((Get-Date) -gt $end) { return $false }; Start-Sleep -Milliseconds 500 }
    return $true
}
# Output goes through files, not a pipe: a pipe stays open as long as any started process still holds its end.
function Run([string]$file, [string[]]$arguments) {
    $o = Join-Path $Out "run.out"; $e = Join-Path $Out "run.err"
    $p = Start-Process $file -ArgumentList $arguments -PassThru -RedirectStandardOutput $o -RedirectStandardError $e
    $null = $p.Handle; $p.WaitForExit()
    $script:LastExit = $p.ExitCode
    return ("" + (Get-Content $o -Raw -ErrorAction SilentlyContinue) + (Get-Content $e -Raw -ErrorAction SilentlyContinue)).Trim() -replace '\s+', ' '
}
function Hash([string]$file) { (Get-FileHash $file -Algorithm SHA256).Hash }

if ($Real) {
    $dir = Join-Path $env:ProgramFiles "Noforgetti"; $app = Join-Path $dir "Noforgetti.exe"
    $link = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\Noforgetti.lnk"
    $uninstall = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti"
    $run = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Run"
    if ((Test-Path $dir) -or (Test-Path $uninstall)) { throw "Noforgetti is installed here already" }
    # SYSTEM has no console to answer in; the exit code comes back through the task.
    function RunAsSystem([string]$file, [string]$arguments) {
        $action = New-ScheduledTaskAction -Execute $file -Argument $arguments
        Register-ScheduledTask -TaskName "noforgetti-e2e" -Action $action -User "SYSTEM" -RunLevel Highest -Force | Out-Null
        Start-ScheduledTask -TaskName "noforgetti-e2e"
        $done = Until 900 { (Get-ScheduledTask -TaskName "noforgetti-e2e").State -ne "Running" -and (Get-ScheduledTaskInfo -TaskName "noforgetti-e2e").LastTaskResult -ne 267011 }
        $code = (Get-ScheduledTaskInfo -TaskName "noforgetti-e2e").LastTaskResult
        Unregister-ScheduledTask -TaskName "noforgetti-e2e" -Confirm:$false
        if ($done) { $code } else { -1 }
    }
    if ($WithModels) {
        Add-Type -AssemblyName System.Speech
        $voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
        $spoken = Join-Path $Out "voice.wav"
        $voice.SetOutputToWaveFile($spoken); $voice.Speak("Good morning. We talk about the budget for next year and about the new office."); $voice.Dispose()
    }
    $away = "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "mfplat.dll", "mfreadwrite.dll" | ForEach-Object { Join-Path ([Environment]::SystemDirectory) $_ } | Where-Object { Test-Path $_ }
    foreach ($file in $away) {
        takeown /a /f $file | Out-Null
        icacls $file /grant "*S-1-5-32-544:F" | Out-Null
        Rename-Item $file "$file.away"
    }
    Check "Windows without $(($away | Split-Path -Leaf) -join ', ')" ($away.Count -gt 0 -and -not ($away | Where-Object { Test-Path $_ }))
    foreach ($who in "administrator", "SYSTEM") {
        "install, replace and remove as $who"
        # SYSTEM gets the bare command: it has to find out by itself that nobody could answer a question.
        $loads = $WithModels -and $who -eq "SYSTEM"
        $bare = if ($loads) { "--install --with-models" } else { "--install" }
        $code = if ($who -eq "SYSTEM") { RunAsSystem $downloaded $bare } else { $null = Run $downloaded @("--install", "--all-users", "--silent"); $LastExit }
        Check "install exits 0 ($code)" ($code -eq 0)
        Check "program in Program Files" ((Test-Path $app) -and (Hash $app) -eq (Hash $downloaded))
        Check "Start menu of everyone" (Test-Path $link)
        Check "installed apps" ((Get-ItemProperty $uninstall -ErrorAction SilentlyContinue).QuietUninstallString -like "*Program Files*--uninstall --silent")
        Check "starts for everyone who signs in" ((Get-ItemProperty $run -ErrorAction SilentlyContinue).Noforgetti -like "*Program Files*--tray")
        Check "version for detection rules" ((Get-Item $app -ErrorAction SilentlyContinue).VersionInfo.ProductVersion -match '^\d+\.\d+\.\d+')

        $rules = "HKLM:\SOFTWARE\Policies\Noforgetti"
        New-Item $rules -Force | Out-Null
        New-ItemProperty $rules "recording.start_mode" -Value "manual" -PropertyType String | Out-Null
        New-ItemProperty $rules "recording.disabled_apps" -Value @("Zoom", "WhatsApp") -PropertyType MultiString | Out-Null
        New-ItemProperty $rules "privacy.offline" -Value 1 -PropertyType DWord | Out-Null
        $text = Run $app @("--policy")
        Check "the rules count ($text)" ($LastExit -eq 0 -and ([regex]::Matches($text, "\((HKLM)\)")).Count -eq 3)
        New-ItemProperty $rules "recording.max_hours" -Value "many" -PropertyType String | Out-Null
        $text = Run $app @("--policy")
        Check "a wrong one is named ($text)" ($LastExit -eq 1 -and $text -match "(IGNORED|IGNORIERT)\s+recording\.max_hours = many")
        if ($loads) {
            $env:NOFORGETTI_DATA_DIR = $data
            $text = Run $app @("--transcribe", $spoken, "--out", (Join-Path $Out "texts"), "--format", "txt")
            $heard = Get-ChildItem (Join-Path $Out "texts") -Filter *.txt -ErrorAction SilentlyContinue | Get-Content -Raw
            Check "a user transcribes offline with the models of the computer ($heard)" ($LastExit -eq 0 -and $heard -match "budget")
            $env:NOFORGETTI_DATA_DIR = ""
        }
        if ($who -eq "administrator") {
            # Virtual desktops have no graphics chip either. Needs a build with --features driver.
            $env:NOFORGETTI_DATA_DIR = $data; $env:GPUI_KIT_DRIVER = "stdin"
            [IO.File]::WriteAllText((Join-Path $data "settings.json"), '{"general":{"language":"en"},"onboarding":{"done":true}}')
            $start = New-Object System.Diagnostics.ProcessStartInfo $app
            $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true; $start.UseShellExecute = $false
            $window = [System.Diagnostics.Process]::Start($start)
            Start-Sleep 15
            & (Join-Path $PSScriptRoot "window-shot.ps1") -ProcId $window.Id -Out (Join-Path $Out "window")
            foreach ($line in 'find label:"Record"', "quit") { $window.StandardInput.WriteLine($line) }
            $window.StandardInput.Flush()
            if (-not $window.WaitForExit(60000)) { $window.Kill() }
            $said = $window.StandardOutput.ReadToEnd().Trim()
            Check "the window opens ($said)" ($window.ExitCode -eq 0 -and $said -like '*"ok":true*' -and $said -notlike '*"ok":false*')
            $env:NOFORGETTI_DATA_DIR = ""; $env:GPUI_KIT_DRIVER = ""
        }
        Remove-Item $rules -Recurse
        # Offline mode fixed for everyone, beside a rule that is there already.
        $file = Join-Path $env:ProgramData "Noforgetti\policy.json"
        New-Item -ItemType Directory (Split-Path $file) -Force | Out-Null
        if ($who -eq "administrator") { Set-Content $file '{ "updates.auto": false }' }
        $code = if ($who -eq "SYSTEM") { RunAsSystem $downloaded "--install --offline" } else { $null = Run $downloaded @("--install", "--all-users", "--offline", "--silent"); $LastExit }
        $text = Run $app @("--policy")
        Check "--offline fixes offline mode for everyone ($code, $text)" ($code -eq 0 -and $LastExit -eq 0 -and $text -match "privacy\.offline = true\s+\(policy\.json\)" -and ($who -eq "SYSTEM" -or $text -match "updates\.auto = false"))
        Remove-Item $file
        $code = if ($who -eq "SYSTEM") { RunAsSystem $newer "--install --silent" } else { $null = Run $newer @("--install", "--all-users", "--silent"); $LastExit }
        Check "new version in place" ($code -eq 0 -and (Hash $app) -eq (Hash $newer))
        $code = if ($who -eq "SYSTEM") { RunAsSystem $app "--uninstall --silent" } else { $null = Run $app @("--uninstall", "--silent"); $LastExit }
        Check "uninstall exits 0 ($code)" ($code -eq 0)
        Check "folder gone" (Until 30 { -not (Test-Path $dir) })
        Check "nothing left in the registry and the Start menu" (-not (Test-Path $uninstall) -and -not (Test-Path $link) -and -not (Get-ItemProperty $run -ErrorAction SilentlyContinue).Noforgetti)
    }
    if ($WithModels) {
        "a computer that never goes online: the offline package, with the firewall closed for it"
        $shared = Join-Path $env:ProgramData "Noforgetti\models"
        if (Test-Path $shared) { $env:NOFORGETTI_MODELS_DIR = Join-Path $Out "models-to-pack"; Copy-Item $shared $env:NOFORGETTI_MODELS_DIR -Recurse; Remove-Item $shared -Recurse -Force }
        $zip = Join-Path $Out "offline.zip"
        & (Join-Path $PSScriptRoot "offline-package.ps1") -Exe $downloaded -Out $zip
        $env:NOFORGETTI_MODELS_DIR = ""
        Expand-Archive $zip (Join-Path $Out "stick")
        $stick = Join-Path $Out "stick\Noforgetti offline"
        $packed = (Get-ChildItem $stick -Filter "Noforgetti-*.exe").FullName
        Check "app, models and guide are in it" ($packed -and (Test-Path (Join-Path $stick "Read me.txt")) -and (Get-ChildItem (Join-Path $stick "models") -Recurse -File).Count -gt 4)
        foreach ($program in $packed, $app) { New-NetFirewallRule -DisplayName "noforgetti-e2e" -Direction Outbound -Program $program -Action Block | Out-Null }

        # Opened from the stick, with nothing set up yet.
        $fresh = Join-Path $Out "fresh"; $freshModels = Join-Path $Out "fresh-models"
        $env:NOFORGETTI_DATA_DIR = $fresh; $env:NOFORGETTI_MODELS_DIR = $freshModels; $env:GPUI_KIT_DRIVER = "stdin"
        $start = New-Object System.Diagnostics.ProcessStartInfo $packed
        $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true; $start.UseShellExecute = $false
        $window = [System.Diagnostics.Process]::Start($start)
        Start-Sleep 10
        & (Join-Path $PSScriptRoot "window-shot.ps1") -ProcId $window.Id -Out (Join-Path $Out "window-offline")
        foreach ($line in 'find role:switch label:"Completely offline"', 'click label:"Let''s go"') { $window.StandardInput.WriteLine($line) }
        $window.StandardInput.Flush()
        $taken = Until 120 { (Get-ChildItem $freshModels -Recurse -File -ErrorAction SilentlyContinue | Where-Object Name -like "encoder*.onnx") -and -not (Get-ChildItem $freshModels -Recurse -File -Filter *.copy) }
        Start-Sleep 5
        $window.StandardInput.WriteLine("quit"); $window.StandardInput.Flush()
        if (-not $window.WaitForExit(60000)) { $window.Kill() }
        $said = $window.StandardOutput.ReadToEnd().Trim()
        Check "the first page offers it, and the models are taken from the stick ($said)" ($taken -and $said -like '*"ok":true*' -and $said -notlike '*"ok":false*')
        $settings = Get-Content (Join-Path $fresh "settings.json") -Raw | ConvertFrom-Json
        Check "offline mode is on from the first second" ($settings.privacy.offline -eq $true)
        $env:NOFORGETTI_DATA_DIR = ""; $env:NOFORGETTI_MODELS_DIR = ""; $env:GPUI_KIT_DRIVER = ""

        # Installed for everyone from the same folder.
        $text = Run $packed @("--install", "--all-users", "--offline", "--silent")
        Check "installed for everyone from the stick ($text)" ($LastExit -eq 0 -and (Test-Path $app))
        Check "the models of the computer came from it" ((Get-ChildItem $shared -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum -gt 700MB)
        $env:NOFORGETTI_DATA_DIR = Join-Path $Out "user"
        $text = Run $app @("--policy")
        Check "nobody can switch offline mode off ($text)" ($text -match "privacy\.offline = true\s+\(policy\.json\)")
        $text = Run $app @("--transcribe", $spoken, "--out", (Join-Path $Out "texts-offline"), "--format", "txt")
        $heard = Get-ChildItem (Join-Path $Out "texts-offline") -Filter *.txt -ErrorAction SilentlyContinue | Get-Content -Raw
        Check "a user transcribes ($heard)" ($LastExit -eq 0 -and $heard -match "budget")
        Check "nobody tried to go online" (-not (Get-ChildItem $fresh, (Join-Path $Out "user") -Recurse -Filter connections.log -ErrorAction SilentlyContinue))
        $env:NOFORGETTI_DATA_DIR = ""
        $null = Run $app @("--uninstall", "--silent")
        Remove-NetFirewallRule -DisplayName "noforgetti-e2e"
        # The rule that --offline laid down stays when the app goes, and would hold for whatever is tested next.
        Remove-Item (Join-Path $env:ProgramData "Noforgetti") -Recurse -Force
    }
    foreach ($file in $away) { Rename-Item "$file.away" $file }
    if ($failed.Count) { "FAILED: " + ($failed -join "; "); exit 1 }
    "passed"; exit 0
}

$own = Join-Path $Out "own"; $computer = Join-Path $Out "computer"; $machine = Join-Path $Out "machine"
New-Item -ItemType Directory $machine -Force | Out-Null
$id = "e2e" + [guid]::NewGuid().ToString("N").Substring(0, 8)
$reg = "HKCU:\Software\NoforgettiTest\$id"
$env:NOFORGETTI_INSTALL_DIR = $own
$env:NOFORGETTI_START_MENU_DIR = Join-Path $Out "startmenu"
$env:NOFORGETTI_TEST_COMPUTER = $computer
$env:NOFORGETTI_TEST_REGISTRY = $id
$env:NOFORGETTI_DATA_DIR = $data
$env:NOFORGETTI_MACHINE_DIR = $machine
$env:NOFORGETTI_MODELS_DIR = ""
$app = Join-Path $computer "Noforgetti\Noforgetti.exe"; $ownApp = Join-Path $own "Noforgetti.exe"
# Processes of THIS test only. Others (the installed app!) are never touched.
function Procs([string]$below = $Out) { @(Get-Process -Name noforgetti* -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($below, [StringComparison]::OrdinalIgnoreCase) }) }
try {
    "1. a user has their own copy, the IT installs for everyone"
    $text = Run $downloaded @("--install", "--silent", "--no-launch")
    Check "own copy installed ($text)" ($LastExit -eq 0 -and (Test-Path $ownApp))
    $first = Start-Process $ownApp -ArgumentList "--tray" -PassThru
    Start-Sleep 5
    $text = Run $downloaded @("--install", "--all-users", "--silent")
    Check "install exits 0 ($text)" ($LastExit -eq 0)
    Check "program there" (Test-Path $app)
    Check "Start menu of everyone" (Test-Path (Join-Path $computer "Start Menu\Noforgetti.lnk"))
    Check "uninstall entry" ((Get-ItemProperty "$reg\Everyone\Uninstall\Noforgetti" -ErrorAction SilentlyContinue).QuietUninstallString -like "*computer*--uninstall --silent")
    Check "starts for everyone who signs in" ((Get-ItemProperty "$reg\Everyone\Run" -ErrorAction SilentlyContinue).Noforgetti -like "*computer*--tray")
    Check "not started by the installer, the user's copy runs on" ((Procs $computer).Count -eq 0 -and -not $first.HasExited)
    $text = Run $newer @("--install", "--silent")
    Check "a second one for one user is refused ($text)" ($LastExit -eq 1)

    "2. the user's copy hands over and goes"
    Check "the one for everyone runs" (Until 90 { (Procs $computer).Count -eq 1 -and (Procs $own).Count -eq 0 })
    Check "the user's copy is gone" (Until 30 { -not (Test-Path $own) })
    Check "its entries too" (-not (Test-Path "$reg\Uninstall\Noforgetti") -and -not (Get-ItemProperty "$reg\Run" -ErrorAction SilentlyContinue).Noforgetti)
    $running = (Procs $computer)[0].Id
    $null = Run $app @("--tray")
    Check "a second start at sign-in ends by itself" ((Procs $computer).Count -eq 1 -and (Procs $computer)[0].Id -eq $running)

    "3. a new version while the app runs"
    $text = Run $newer @("--install", "--all-users", "--silent")
    Check "install exits 0 ($text)" ($LastExit -eq 0 -and (Hash $app) -eq (Hash $newer))
    Check "the running app goes on" ([bool](Get-Process -Id $running -ErrorAction SilentlyContinue))
    Check "and changes to the new version when idle" (Until 90 { $p = Procs $computer; $p.Count -eq 1 -and $p[0].Id -ne $running })

    if ($Models) {
        "4. a new user, offline, with the models of the computer"
        foreach ($f in Get-ChildItem $Models -Recurse -File) {
            $to = Join-Path "$machine\models" $f.FullName.Substring((Resolve-Path $Models).Path.TrimEnd('\').Length + 1)
            New-Item -ItemType Directory (Split-Path $to) -Force | Out-Null
            Copy-Item $f.FullName $to
        }
        Set-Content (Join-Path $machine "policy.json") '{ "privacy.offline": true }'
        $text = Run $app @("--install", "--all-users", "--with-models", "--silent")
        Check "--with-models finds them ($text)" ($LastExit -eq 0 -and $text -notmatch "könn|could|ließen")
        $text = Run $app @("--policy")
        Check "--policy names the rule and the model ($text)" ($LastExit -eq 0 -and $text -match "privacy\.offline = true\s+\(policy\.json\)" -and $text -match "Parakeet")
        $env:NOFORGETTI_DATA_DIR = Join-Path $Out "data-new-user"
        $text = Run $app @("--transcribe", $Wav, "--out", (Join-Path $Out "texts"), "--format", "txt")
        Check "transcribed" ($LastExit -eq 0 -and (Get-ChildItem (Join-Path $Out "texts") -Filter *.txt | Get-Content -Raw).Length -gt 20)
        $size = (Get-ChildItem (Join-Path $env:NOFORGETTI_DATA_DIR "models") -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
        Check "no models of their own ($([int]($size / 1MB)) MB)" ($size -lt 10MB)
        $env:NOFORGETTI_DATA_DIR = $data
        Remove-Item (Join-Path $machine "policy.json")
    }

    "5. uninstall while the app runs"
    $text = Run $app @("--uninstall", "--silent")
    Check "uninstall exits 0 ($text)" ($LastExit -eq 0)
    Check "entries gone" (-not (Test-Path "$reg\Everyone\Uninstall\Noforgetti") -and -not (Get-ItemProperty "$reg\Everyone\Run" -ErrorAction SilentlyContinue).Noforgetti -and -not (Test-Path (Join-Path $computer "Start Menu\Noforgetti.lnk")))
    Check "models gone" (-not (Test-Path "$machine\models"))
    Check "the running app ends when idle" (Until 60 { (Procs).Count -eq 0 })
    Check "settings kept" (Test-Path (Join-Path $data "logs"))

    "6. start at sign-in switched off"
    $null = Run $downloaded @("--install", "--all-users", "--silent")
    Set-Content (Join-Path $machine "policy.json") '{ "general.autostart": false }'
    $p = Start-Process $app -ArgumentList "--tray" -PassThru
    Check "the start for everyone ends at once" ($p.WaitForExit(15000))
    $null = Run $app @("--uninstall", "--silent")
    Check "folder gone" (Until 30 { -not (Test-Path (Split-Path $app)) })
} finally {
    Procs | Stop-Process -Force -ErrorAction SilentlyContinue
    Remove-Item "HKCU:\Software\NoforgettiTest\$id" -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed.Count) { "FAILED: " + ($failed -join "; "); exit 1 }
"passed"
