<#
.SYNOPSIS
    Builds the release exe, signs it for the in-app updater and writes the update manifest.

.DESCRIPTION
    Output (default .\publish):
      Noforgetti-<version>-<arch>.exe       the program
      Noforgetti-<version>-<arch>.exe.sig   its ECDSA P-256 signature (base64, IEEE P1363) over the
                                            file followed by its version
      latest.json                           the manifest installed copies fetch (latest-beta.json for a
                                            pre-release such as 1.3.0-beta.1)
      SHA256SUMS.txt                        for `sha256sum -c`

    The version is the one in Cargo.toml: it is compiled into the program, so the release is that version.
    The signing key is never an argument and never printed: -KeyEnv names an environment variable that holds
    the PATH of the private key file (default NOFORGETTI_UPDATE_KEY_FILE). Before anything is written, the
    signature is checked against the public key (docs/signing/noforgetti-update.pub.pem), so a wrong key
    stops the release instead of shipping an update nobody can install.

    A second run for another architecture adds its entry to the manifest of the same version. -Arch mac takes the zip
    that scripts/mac-package.sh made on a Mac as -Exe and gives it the same signature and its own entry.

.EXAMPLE
    $env:NOFORGETTI_UPDATE_KEY_FILE = 'D:\keys\update-signing-key.pem'; .\scripts\build-release.ps1

.EXAMPLE
    # Try it without the real key: a throwaway pair, an exe that is already built, a local server.
    .\scripts\build-release.ps1 -SkipBuild -Exe .\target\debug\noforgetti.exe -PublicKeyFile $pub -BaseUrl http://127.0.0.1:8000 -OutDir $out
#>
[CmdletBinding()]
param(
    [string]$OutDir,
    # Where the files will be downloaded from; the default is the GitHub release of this version.
    [string]$BaseUrl,
    [string]$KeyEnv = 'NOFORGETTI_UPDATE_KEY_FILE',
    [string]$PublicKeyFile,
    [string]$NotesFile,
    # Use an exe that is already built instead of building one.
    [switch]$SkipBuild,
    [string]$Exe,
    # Only for trying the script: names another version in the manifest than Cargo.toml has.
    [string]$Version,
    # Build and hash only; no signature, no manifest (a test build).
    [switch]$Unsigned,
    # Name of the build in the file names and the manifest; the default is this computer's architecture.
    # The release workflow signs the ARM64 exe on an x64 runner and so has to say it.
    [ValidateSet('x64', 'arm64', 'mac')]
    [string]$Arch
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path $PSScriptRoot -Parent
if (-not $OutDir) { $OutDir = Join-Path $root 'publish' }
if (-not $PublicKeyFile) { $PublicKeyFile = Join-Path $root 'docs\signing\noforgetti-update.pub.pem' }

$cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw
$version = if ($Version) { $Version } else { [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value }
if ($version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') { throw "Cargo.toml has no usable version ('$version')." }
$beta = $version.Contains('-')
$arch = if ($Arch) { $Arch } elseif ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$name = if ($arch -eq 'mac') { "Noforgetti-$version-mac.zip" } else { "Noforgetti-$version-$arch.exe" }
if (-not $BaseUrl) { $BaseUrl = "https://github.com/noforgetti/noforgetti/releases/download/v$version" }
Write-Host "Noforgetti $version ($arch)$(if ($beta) { ', beta channel' })"

if (-not $Exe) {
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
    $Exe = Join-Path $targetDir 'release\noforgetti.exe'
}
if (-not $SkipBuild) {
    . (Join-Path $PSScriptRoot 'rust-env.ps1')
    Push-Location $root
    try {
        cargo build --release -p noforgetti --locked
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
    } finally { Pop-Location }
}
if (-not (Test-Path $Exe)) { throw "No exe at $Exe" }

New-Item -ItemType Directory $OutDir -Force | Out-Null
$target = Join-Path $OutDir $name
Copy-Item $Exe $target -Force
$sha = (Get-FileHash $target -Algorithm SHA256).Hash.ToLowerInvariant()
$sizeMb = [math]::Round((Get-Item $target).Length / 1MB, 1)
Write-Host "$name  SHA-256 $sha  $sizeMb MB"

# SHA256SUMS.txt covers every exe and .sig of this version in the folder, so the run for the second
# architecture extends it. Exactly sha256sum's format (LF, no BOM), so `sha256sum -c` works.
function Write-Sums {
    $lines = Get-ChildItem $OutDir -File | Where-Object { $_.Name -like "Noforgetti-$version-*" } | Sort-Object Name |
        ForEach-Object { "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)`n" }
    [IO.File]::WriteAllText((Join-Path $OutDir 'SHA256SUMS.txt'), (-join $lines))
}

if ($Unsigned) {
    Write-Sums
    Write-Warning 'Unsigned: no signature, no manifest. Installed copies cannot update to this build.'
    return
}

$keyFile = [Environment]::GetEnvironmentVariable($KeyEnv)
if (-not $keyFile -or -not (Test-Path $keyFile)) {
    throw "Set the environment variable $KeyEnv to the path of the update signing key (a PEM file). Use -Unsigned for a test build."
}
# The version is signed along with the file, so nobody can offer an older, genuine exe as a new version.
$bytes = [IO.File]::ReadAllBytes($target)
$versionBytes = [Text.Encoding]::UTF8.GetBytes($version)
$length = $bytes.Length
[Array]::Resize([ref]$bytes, $length + $versionBytes.Length)
$versionBytes.CopyTo($bytes, $length)
$hash = [Security.Cryptography.HashAlgorithmName]::SHA256
$key = [Security.Cryptography.ECDsa]::Create()
$key.ImportFromPem((Get-Content $keyFile -Raw))
# IEEE P1363 (r||s, 64 bytes) is the default format of SignData, and what the app verifies.
$signature = [Convert]::ToBase64String($key.SignData($bytes, $hash))
$key.Dispose()

# Proves the key is the private half of the public key compiled into the app before anything ships.
$public = [Security.Cryptography.ECDsa]::Create()
$public.ImportFromPem((Get-Content $PublicKeyFile -Raw))
if (-not $public.VerifyData($bytes, [Convert]::FromBase64String($signature), $hash)) {
    throw "The signature does not verify against $PublicKeyFile. $KeyEnv is not the matching private key."
}
$public.Dispose()
[IO.File]::WriteAllText("$target.sig", $signature)

# The manifest of this version; another architecture's earlier entry stays.
$manifestFile = Join-Path $OutDir $(if ($beta) { 'latest-beta.json' } else { 'latest.json' })
$platforms = [ordered]@{}
if (Test-Path $manifestFile) {
    $old = Get-Content $manifestFile -Raw | ConvertFrom-Json
    if ($old.version -eq $version -and $old.platforms) {
        foreach ($p in $old.platforms.PSObject.Properties) { $platforms[$p.Name] = $p.Value }
    }
}
$platforms[$(if ($arch -eq 'mac') { 'mac-arm64' } else { "win-$arch" })] = [ordered]@{ url = "$($BaseUrl.TrimEnd('/'))/$name"; sha256 = $sha; signature = $signature }

if ($NotesFile) {
    $notes = (Get-Content $NotesFile -Raw).Trim()
} else {
    # The "## [version]" section of CHANGELOG.md, if there is one.
    $changelog = Join-Path $root 'CHANGELOG.md'
    $m = if (Test-Path $changelog) { [regex]::Match((Get-Content $changelog -Raw), "(?ms)^## \[$([regex]::Escape($version))\][^\n]*\n(.*?)(?=^## \[|\z)") } else { $null }
    # Without the link definitions of the compare links at the end of the file, as in the release text.
    $notes = if ($m -and $m.Success) { ($m.Groups[1].Value -replace '(?m)^\[[^\]]+\]:\s*\S+\s*$', '').Trim() } else { '' }
}
$manifest = [ordered]@{
    version   = $version
    notes     = $notes
    pub_date  = [DateTime]::UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", [Globalization.CultureInfo]::InvariantCulture)
    platforms = $platforms
}
[IO.File]::WriteAllText($manifestFile, ($manifest | ConvertTo-Json -Depth 5))
Write-Sums
Write-Host "Signed and wrote $(Split-Path $manifestFile -Leaf). Upload the .exe, the .sig, the manifest and SHA256SUMS.txt to the release."
