<#
.SYNOPSIS
    End-to-end test of install, signed update and uninstall on Windows, in a temp folder.

.DESCRIPTION
    Uses a debug (or release) build of the app and a THROWAWAY signing key; the real key is never read.
    Everything goes to a temp folder and to a private registry branch (HKCU\Software\NoforgettiTest\<id>) via
    the NOFORGETTI_* environment variables, so the real installation and its registry keys stay untouched.
    Steps: install, start the installed copy, serve a manifest and a "new" exe over local HTTP, update it
    (--update: check, download, verify, replace, restart), try a forged update (must fail, nothing replaced),
    uninstall. Exit code 0 = passed.

    The debug build only honours the test overrides (NOFORGETTI_UPDATE_BASE, ..._PUBKEY_FILE); a release
    build ignores them on purpose, so run this against `cargo build -p noforgetti`.
#>
param(
    [string]$Exe,
    [string]$Out = (Join-Path ([IO.Path]::GetTempPath()) "noforgetti-e2e-update")
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Exe) {
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
    $Exe = Join-Path $targetDir "debug\noforgetti.exe"
}
if (-not (Test-Path $Exe)) { throw "Build first: cargo build -p noforgetti ($Exe)" }
Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
$dl = Join-Path $Out "downloads"; $install = Join-Path $Out "install"; $start = Join-Path $Out "startmenu"
$data = Join-Path $Out "data"; $served = Join-Path $Out "served"
New-Item -ItemType Directory $dl, $start, $data, $served -Force | Out-Null
$id = "e2e" + [guid]::NewGuid().ToString("N").Substring(0, 8)
$regRoot = "HKCU:\Software\NoforgettiTest\$id"
$port = 18000 + (Get-Random -Maximum 1000)

$failed = @()
function Check([string]$what, [bool]$ok) { if ($ok) { "  ok   $what" } else { "  FAIL $what"; $script:failed += $what } }
# Processes of THIS test only: started from the test install folder. Others (the installed app!) are never touched.
function TestProcs { Get-Process -Name noforgetti -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($install, [StringComparison]::OrdinalIgnoreCase) } }

# Runs the exe and returns its output and exit code. Output goes through files, not a pipe: the installer
# leaves the restarted app running, and a pipe stays open as long as any process still holds its end.
function Run([string]$file, [string[]]$arguments) {
    $o = Join-Path $Out "run.out"; $e = Join-Path $Out "run.err"
    $p = Start-Process $file -ArgumentList $arguments -PassThru -RedirectStandardOutput $o -RedirectStandardError $e
    $null = $p.Handle; $p.WaitForExit()
    $script:LastExit = $p.ExitCode
    return ((Get-Content $o -Raw -ErrorAction SilentlyContinue) + (Get-Content $e -Raw -ErrorAction SilentlyContinue))
}
# --- the test environment
$env:NOFORGETTI_INSTALL_DIR = $install
$env:NOFORGETTI_START_MENU_DIR = $start
$env:NOFORGETTI_TEST_REGISTRY = $id
$env:NOFORGETTI_DATA_DIR = $data
$env:NOFORGETTI_UPDATE_BASE = "http://127.0.0.1:$port"
$env:NOFORGETTI_MODELS_DIR = Join-Path $data "models"

# --- a throwaway key pair (and a second one, for the forgery)
function NewKey([string]$name) {
    $k = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256'))
    $priv = Join-Path $Out "$name.key.pem"; $pub = Join-Path $Out "$name.pub.pem"
    [IO.File]::WriteAllText($priv, $k.ExportPkcs8PrivateKeyPem()); [IO.File]::WriteAllText($pub, $k.ExportSubjectPublicKeyInfoPem())
    $k.Dispose(); return @{ Priv = $priv; Pub = $pub }
}
$good = NewKey "good"; $evil = NewKey "evil"
$env:NOFORGETTI_UPDATE_PUBKEY_FILE = $good.Pub

$downloaded = Join-Path $dl "Noforgetti.exe"
Copy-Item $Exe $downloaded
$newExe = Join-Path $Out "new\noforgetti.exe"
New-Item -ItemType Directory (Split-Path $newExe) -Force | Out-Null
Copy-Item $Exe $newExe
# Trailing bytes after the program change the hash and do not stop it from running.
[IO.File]::AppendAllText($newExe, "update-test")
$newHash = (Get-FileHash $newExe -Algorithm SHA256).Hash

$http = $null
try {
    "1. install from a downloaded exe"
    $text = Run $downloaded @("--install","--silent","--no-launch")
    Check "install exits 0 ($($text.Trim()))" ($script:LastExit -eq 0)
    Check "exe copied" (Test-Path (Join-Path $install "Noforgetti.exe"))
    Check "Start menu shortcut" (Test-Path (Join-Path $start "Noforgetti.lnk"))
    $u = Get-ItemProperty "$regRoot\Uninstall\Noforgetti" -ErrorAction SilentlyContinue
    Check "uninstall entry" ($u -and $u.DisplayName -eq "Noforgetti" -and $u.UninstallString -like "*--uninstall")
    Check ".nflicense association" ((Get-ItemProperty "$regRoot\Classes\.nflicense" -ErrorAction SilentlyContinue).'(default)' -eq "Noforgetti.License")
    $cmd = (Get-ItemProperty "$regRoot\Classes\Noforgetti.License\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
    Check "open command passes the file" ($cmd -like '*Noforgetti.exe" "%1"')
    Check "autostart entry" ((Get-ItemProperty "$regRoot\Run" -ErrorAction SilentlyContinue).Noforgetti -like "*Noforgetti.exe*--tray")
    Check "real Run key untouched" (-not ((Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).Noforgetti -like "*$Out*"))

    "2. start the installed copy"
    $installed = Join-Path $install "Noforgetti.exe"
    $app = Start-Process $installed -ArgumentList "--tray" -PassThru
    Start-Sleep 6
    Check "installed copy runs" (-not $app.HasExited)
    $oldPid = $app.Id

    "3. publish a new version with the throwaway key and serve it"
    $env:NOFORGETTI_UPDATE_KEY_FILE = $good.Priv
    & (Join-Path $PSScriptRoot "build-release.ps1") -SkipBuild -Exe $newExe -Version 99.0.0 -PublicKeyFile $good.Pub -BaseUrl "http://127.0.0.1:$port" -OutDir $served | Out-Null
    Check "manifest written" (Test-Path (Join-Path $served "latest.json"))
    $http = Start-Process python -ArgumentList "-m", "http.server", $port, "--bind", "127.0.0.1", "--directory", $served -PassThru -WindowStyle Hidden
    Start-Sleep 2

    "4. update: check, download, verify, replace, restart (over the running copy)"
    $text = Run $installed @("--update","--silent")
    Check "update exits 0 ($($text.Trim() -replace '\s+', ' '))" ($script:LastExit -eq 0)
    $deadline = (Get-Date).AddSeconds(60)
    while ((Get-FileHash $installed -Algorithm SHA256).Hash -ne $newHash -and (Get-Date) -lt $deadline) { Start-Sleep 1 }
    Check "installed exe is the new one" ((Get-FileHash $installed -Algorithm SHA256).Hash -eq $newHash)
    # The installer starts the new copy after it has copied; a debug build takes a while to come up.
    $deadline = (Get-Date).AddSeconds(40)
    while (-not @(TestProcs).Count -and (Get-Date) -lt $deadline) { Start-Sleep 1 }
    $now = @(TestProcs)
    Check "old process ended" (-not (Get-Process -Id $oldPid -ErrorAction SilentlyContinue))
    Check "new copy was started" ($now.Count -ge 1)

    "5. a forged update must be refused"
    $forgedDir = Join-Path $Out "forged"; New-Item -ItemType Directory $forgedDir | Out-Null
    $env:NOFORGETTI_UPDATE_KEY_FILE = $evil.Priv
    & (Join-Path $PSScriptRoot "build-release.ps1") -SkipBuild -Exe $newExe -Version 100.0.0 -PublicKeyFile $evil.Pub -BaseUrl "http://127.0.0.1:$port" -OutDir $forgedDir | Out-Null
    Copy-Item (Join-Path $forgedDir "*") $served -Force
    $before = (Get-FileHash $installed -Algorithm SHA256).Hash
    $text = Run $installed @("--update","--silent")
    Check "forged update fails ($($text.Trim() -replace '\s+', ' '))" ($script:LastExit -ne 0)
    Check "installed exe unchanged" ((Get-FileHash $installed -Algorithm SHA256).Hash -eq $before)
    Check "forged file was deleted" (-not (Get-ChildItem (Join-Path $data "updates") -ErrorAction SilentlyContinue | Where-Object Name -like "*100.0.0*"))

    "6. uninstall"
    $text = Run $installed @("--uninstall","--silent")
    Check "uninstall exits 0 ($($text.Trim()))" ($script:LastExit -eq 0)
    Start-Sleep 6
    Check "app ended" (@(TestProcs).Count -eq 0)
    Check "uninstall entry removed" (-not (Test-Path "$regRoot\Uninstall\Noforgetti"))
    Check "association removed" (-not (Test-Path "$regRoot\Classes\.nflicense"))
    Check "autostart removed" (-not (Get-ItemProperty "$regRoot\Run" -ErrorAction SilentlyContinue).Noforgetti)
    Check "shortcut removed" (-not (Test-Path (Join-Path $start "Noforgetti.lnk")))
    # cmd removes the folder a few seconds after the app has ended; a virus scan of the fresh exe can hold it longer.
    $until = (Get-Date).AddSeconds(20); while ((Test-Path $install) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 500 }
    Check "install folder removed" (-not (Test-Path $install))
    Check "settings kept" (Test-Path $data)
} finally {
    TestProcs | Stop-Process -Force -ErrorAction SilentlyContinue
    if ($http) { Stop-Process -Id $http.Id -Force -ErrorAction SilentlyContinue }
    Remove-Item "HKCU:\Software\NoforgettiTest\$id" -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed.Count) { "FAILED: " + ($failed -join "; "); exit 1 }
"passed"

