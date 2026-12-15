<#
.SYNOPSIS
    Builds Noforgetti as single, portable executables named after version and architecture.

.DESCRIPTION
    Publishes one self-contained executable per architecture to .\publish, named like
    Noforgetti-1.0.0-x64.exe and Noforgetti-1.0.0-arm64.exe. Everything the app needs is
    bundled inside: the managed assemblies, the .NET runtime, and the NAudio, Whisper.net and
    sherpa-onnx (with onnxruntime) native DLLs. Copy the exe anywhere on Windows 10 or 11 and
    run it - no .NET install and no supporting files required. The x64 build also runs on
    Windows on ARM (emulated); the arm64 build runs there natively and much faster.

    The result is roughly 98 MB. Most of that is the native speech runtimes
    (Whisper.net CPU and Vulkan, sherpa-onnx and onnxruntime), not the app itself.

    The build is always self-contained. A framework-dependent single file build is
    actually *larger*, because single-file compression is only supported for
    self-contained publishes.

.PARAMETER Configuration
    Build configuration. Defaults to Release.

.PARAMETER OutputPath
    Where to write the exe. Defaults to .\publish.

.PARAMETER Version
    Version to stamp into the assembly, e.g. 1.2.0. Defaults to the value in the csproj.
    CI passes the release tag here so Noforgetti.exe --version matches the release.

.PARAMETER Runtime
    x64, arm64 or all. Defaults to x64, the one this machine can smoke-test; CI builds all.
.PARAMETER SkipTest
    Skip the post-build smoke test that runs the exe from a temporary directory.

.EXAMPLE
    .\build.ps1
    Builds publish\Noforgetti-<version>-x64.exe.
.EXAMPLE
    .\build.ps1 -Runtime all
    Builds the x64 and the arm64 executable.

.EXAMPLE
    .\build.ps1 -OutputPath D:\tools
    Builds straight into another folder.
#>
[CmdletBinding()]
param(
    [ValidateSet('Release', 'Debug')]
    [string]$Configuration = 'Release',
    [string]$OutputPath,
    [ValidatePattern('^\d+\.\d+\.\d+(\.\d+)?$')]
    [string]$Version,
    [ValidateSet('x64', 'arm64', 'all')]
    [string]$Runtime = 'x64',
    [switch]$SkipTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = $PSScriptRoot
$project = Join-Path $root 'src\Noforgetti\Noforgetti.csproj'

if (-not $OutputPath) { $OutputPath = Join-Path $root 'publish' }

if (-not (Get-Command dotnet -ErrorAction SilentlyContinue)) {
    throw 'dotnet SDK not found on PATH. Install the .NET 10 SDK from https://dotnet.microsoft.com/download'
}

Write-Host ''
Write-Host 'Building Noforgetti' -ForegroundColor Cyan
Write-Host "  configuration : $Configuration"
$runtimes = if ($Runtime -eq 'all') { @('x64', 'arm64') } else { @($Runtime) }
# The file name carries the version, so it is known before the build even without -Version.
$label = if ($Version) { $Version } else { [regex]::Match((Get-Content $project -Raw), '<Version>([^<]+)</Version>').Groups[1].Value }
Write-Host "  runtime       : $(($runtimes | ForEach-Object { "win-$_" }) -join ', ') (self-contained, single file)"
if ($Version) { Write-Host "  version       : $Version" }
Write-Host "  output        : $OutputPath"
Write-Host ''

# A stale publish folder makes it impossible to tell whether the build actually
# produced a fresh exe, so start clean.
if (Test-Path $OutputPath) {
    Remove-Item -Recurse -Force $OutputPath
}

# Incremental builds happily reuse an assembly stamped with a previous -Version, which
# would silently ship a mislabelled binary. Dropping the compiled output forces a real
# recompile. obj\project.assets.json is left alone so restore is not repeated.
foreach ($dir in @("bin\$Configuration", "obj\$Configuration")) {
    $stale = Join-Path (Split-Path $project) $dir
    if (Test-Path $stale) { Remove-Item -Recurse -Force $stale }
}

$machine = if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' }
$built = @()

foreach ($rt in $runtimes) {
    # Each architecture publishes into its own folder; only the renamed exe stays.
    $staging = Join-Path $OutputPath "win-$rt"
    $publishArgs = @(
        'publish', $project,
        '-c', $Configuration,
        '-r', "win-$rt",
        '-o', $staging,
        '--nologo',
        '-p:SelfContained=true',
        '-p:PublishSingleFile=true',
        '-p:EnableCompressionInSingleFile=true'
    )
    if ($Version) { $publishArgs += "-p:Version=$Version" }

    & dotnet @publishArgs
    if ($LASTEXITCODE -ne 0) { throw "dotnet publish (win-$rt) failed with exit code $LASTEXITCODE" }

    $produced = Join-Path $staging 'Noforgetti.exe'
    if (-not (Test-Path $produced)) { throw "Build reported success but $produced was not produced." }

    # The whole point of a single-file build is that nothing else is needed at runtime.
    # Anything left next to the exe means a dependency escaped the bundle.
    $strays = @(Get-ChildItem $staging -Recurse -File | Where-Object { $_.FullName -ne $produced })
    if ($strays.Count -gt 0) {
        throw "win-$rt emitted $($strays.Count) extra file(s) next to the exe: $($strays.Name -join ', ')"
    }

    $exe = Join-Path $OutputPath "Noforgetti-$label-$rt.exe"
    Move-Item $produced $exe
    Remove-Item -Recurse -Force $staging
    $built += $exe
}

Write-Host ''
Write-Host 'Build succeeded' -ForegroundColor Green
foreach ($exe in $built) { Write-Host "  $exe  ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)" }

# Only the architecture of this machine can be started here (an x64 machine cannot run arm64).
$testable = $built | Where-Object { $_ -like "*-$machine.exe" }
if (-not $SkipTest -and $testable) {
    Write-Host ''
    Write-Host 'Smoke test: running --version from a different working directory...' -ForegroundColor Cyan

    # Run from a temp dir to prove the exe does not depend on its publish folder.
    $scratch = Join-Path ([System.IO.Path]::GetTempPath()) ("noforgetti-smoke-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $scratch | Out-Null
    try {
        $stdout = Join-Path $scratch 'out.txt'
        $stderr = Join-Path $scratch 'err.txt'
        $proc = Start-Process -FilePath $testable -ArgumentList '--version' -WorkingDirectory $scratch `
            -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru -NoNewWindow
        $proc | Wait-Process -Timeout 60

        $output = (
            (Get-Content $stdout -Raw -ErrorAction SilentlyContinue) +
            (Get-Content $stderr -Raw -ErrorAction SilentlyContinue)
        ).Trim()

        if ($proc.ExitCode -ne 0) {
            Write-Warning "Smoke test exited with code $($proc.ExitCode). Output:`n$output"
        }
        else {
            Write-Host "  OK  $output" -ForegroundColor Green
        }
    }
    finally {
        Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue
    }
}

Write-Host ''
Write-Host 'Copy the exe anywhere and run it. It installs itself and lives in the system tray.' -ForegroundColor Cyan
Write-Host 'Config and logs are written to %APPDATA%\Noforgetti.'
Write-Host ''