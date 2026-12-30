<#
.SYNOPSIS
    Packs Noforgetti for Windows computers without internet: the programs and, beside them, the models, in one zip.

.DESCRIPTION
    The program packs itself (`--offline-package`). -Also names the program for the other processor: the speech models are the
    same for both, so one folder serves every Windows computer. The models come from $env:NOFORGETTI_MODELS_DIR or are
    downloaded (about 1.3 GB).
#>
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$Also,
    [Parameter(Mandatory)][string]$Out,
    # Parakeet knows the most languages, the small Cohere makes fewer mistakes: the other computer takes what suits it.
    [string[]]$Model = @("parakeet", "cohere-nano")
)
$ErrorActionPreference = "Stop"
$work = Join-Path ([IO.Path]::GetTempPath()) "noforgetti-offline-$PID"
New-Item -ItemType Directory $work -Force | Out-Null
$before = $env:NOFORGETTI_DATA_DIR, $env:NOFORGETTI_MODELS_DIR
try {
    $env:NOFORGETTI_DATA_DIR = Join-Path $work "data"
    if (-not $env:NOFORGETTI_MODELS_DIR) { $env:NOFORGETTI_MODELS_DIR = Join-Path $work "models" }
    # A window program does not hold up the script: waited for through the process.
    $said = Join-Path $work "said.txt"; $complaints = Join-Path $work "complaints.txt"
    $run = Start-Process (Resolve-Path $Exe).Path -ArgumentList (@("--offline-package", "`"$(Join-Path $work 'stick')`"") + @($Model | ForEach-Object { "--model", $_ })) -PassThru -RedirectStandardOutput $said -RedirectStandardError $complaints
    $null = $run.Handle; $run.WaitForExit()
    Get-Content $said, $complaints -ErrorAction SilentlyContinue | Write-Host
    if ($run.ExitCode -ne 0) { throw "Packing failed with exit code $($run.ExitCode)." }
    $folder = Join-Path (Join-Path $work "stick") "Noforgetti offline"
    if ($Also) {
        Copy-Item $Also $folder
        # Which of the two to open.
        $first = (Get-ChildItem $folder -Filter "Noforgetti-*" -File | Where-Object Name -ne (Split-Path $Also -Leaf)).Name
        $second = Split-Path $Also -Leaf
        foreach ($guide in @{ File = "Anleitung.txt"; Line = "Zwei Programme liegen hier: $first für die meisten PCs (Intel und AMD), $second für Windows auf ARM." },
                           @{ File = "Read me.txt"; Line = "There are two programs here: $first for most PCs (Intel and AMD), $second for Windows on ARM." }) {
            [IO.File]::AppendAllText((Join-Path $folder $guide.File), "`r`n$($guide.Line)`r`n")
        }
    }
    foreach ($needed in "models", "Anleitung.txt", "Read me.txt") { if (-not (Test-Path (Join-Path $folder $needed))) { throw "$needed is missing in the package." } }
    $zip = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    # The models hardly get smaller, so this only costs time. With the folder itself inside, unpacking makes one folder.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($folder, $zip, [IO.Compression.CompressionLevel]::Fastest, $true)
    Get-Item $zip | Select-Object Name, Length | Format-Table | Out-String | Write-Host
}
finally {
    $env:NOFORGETTI_DATA_DIR, $env:NOFORGETTI_MODELS_DIR = $before
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
