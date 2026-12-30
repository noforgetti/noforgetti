<#
.SYNOPSIS
    Lets several speech models write down the same recording on this computer, and says how long each takes.

.DESCRIPTION
    Each model runs twice: the first time it is downloaded and unpacked, the second time counts. Who speaks is left out, since
    that takes the same time with every model. Settings and models go to a temp folder, nothing of an installed Noforgetti
    is touched. Ends with an error if a model fails or hears nothing. The texts and times.csv end up in -Out.
#>
param(
    [Parameter(Mandatory)][string]$Wav,
    [string]$Exe,
    [string[]]$Model = @("parakeet", "cohere-nano", "cohere"),
    # So much of the recording, a WAV file of 16 kHz, 16 bit and one channel.
    [int]$Seconds = 240,
    [string]$Out = (Join-Path ([IO.Path]::GetTempPath()) "noforgetti-models")
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Exe) { $Exe = Join-Path $root "target\debug\noforgetti.exe" }
New-Item -ItemType Directory $Out -Force | Out-Null
$sound = [IO.File]::ReadAllBytes((Resolve-Path $Wav).Path)
$bytes = [Math]::Min($Seconds * 32000, $sound.Length - 44)
$part = Join-Path $Out "part.wav"
$short = [byte[]]::new(44 + $bytes)
[Array]::Copy($sound, $short, $short.Length)
[BitConverter]::GetBytes([int](36 + $bytes)).CopyTo($short, 4)
[BitConverter]::GetBytes([int]$bytes).CopyTo($short, 40)
[IO.File]::WriteAllBytes($part, $short)

$before = $env:NOFORGETTI_DATA_DIR, $env:NOFORGETTI_MODELS_DIR
$failed = @(); $times = @()
try {
    $env:NOFORGETTI_DATA_DIR = Join-Path $Out "data"; $env:NOFORGETTI_MODELS_DIR = Join-Path $Out "models"
    New-Item -ItemType Directory $env:NOFORGETTI_DATA_DIR -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $env:NOFORGETTI_DATA_DIR "settings.json"), '{"general":{"language":"en"},"transcription":{"separate_speakers":false},"onboarding":{"done":true}}')
    $cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()
    $gpu = ((Get-CimInstance Win32_VideoController).Name | Sort-Object -Unique) -join ", "
    "$cpu, $([Environment]::ProcessorCount) threads, $([Math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)) GB, graphics: $gpu"
    foreach ($name in $Model) {
        foreach ($again in $false, $true) {
            $folder = Join-Path $Out $name
            Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
            $said = Join-Path $Out "$name.log"
            $run = Start-Process $Exe -ArgumentList "--transcribe", "`"$part`"", $name, "--out", "`"$folder`"", "--format", "txt" -PassThru -RedirectStandardOutput $said -RedirectStandardError "$said.err"
            $null = $run.Handle; $run.WaitForExit()
            $text = "" + (Get-ChildItem $folder -Filter *.txt -ErrorAction SilentlyContinue | Get-Content -Raw)
            $words = ($text -split '\s+' | Where-Object { $_ }).Count
            if ($run.ExitCode -ne 0 -or $words -lt 5) {
                "  FAIL $name ($($run.ExitCode), $words words)"; Get-Content $said, "$said.err" -ErrorAction SilentlyContinue | Select-Object -Last 15
                $failed += $name; break
            }
            if ($again) {
                # "Parakeet · 4 min · 1 line · 31.4 s"
                $took = [double]([regex]::Match((Get-Content $said -Raw), '· ([\d.]+) s').Groups[1].Value)
                "  ok   {0,-12} {1,6:n1} s for {2:n0} s of sound ({3:n1} times as fast), {4} words" -f $name, $took, ($bytes / 32000), ($bytes / 32000 / $took), $words
                $times += [pscustomobject]@{ model = $name; seconds = $took; sound = $bytes / 32000; words = $words; cpu = $cpu; threads = [Environment]::ProcessorCount; graphics = $gpu }
            }
        }
    }
    $times | Export-Csv (Join-Path $Out "times.csv") -NoTypeInformation
    # What ran the model: the processor or a graphics chip.
    Get-ChildItem (Join-Path $env:NOFORGETTI_DATA_DIR "logs") -Filter *.log | Get-Content | Select-String "loaded in", "failed on the graphics", "stopped while loading" | ForEach-Object { "  $_" }
}
finally {
    $env:NOFORGETTI_DATA_DIR, $env:NOFORGETTI_MODELS_DIR = $before
}
if ($failed) { "FAILED: $($failed -join ', ')"; exit 1 }
