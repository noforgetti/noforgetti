<#
.SYNOPSIS
    Cuts a Noforgetti release: version bump, changelog, tests and the release commit.

.DESCRIPTION
    `version` under [workspace.package] in Cargo.toml is the single source of truth (the program has it
    compiled in). When a commit that raises it
    reaches main, the Release workflow tests, builds, signs and publishes that version and tags
    the commit it built as vX.Y.Z. This script prepares that commit:

      1. refuses to run with uncommitted changes, with a version that is not higher than the
         current one, or if the tag vX.Y.Z already exists locally or on origin,
      2. requires a "## [X.Y.Z]" section in CHANGELOG.md (its text becomes the release notes).
         -FromUnreleased creates it: the [Unreleased] entries become "## [X.Y.Z] - <today>",
         an empty [Unreleased] heading stays on top and the compare links are updated,
      3. writes X.Y.Z into Cargo.toml and refreshes the workspace entries in Cargo.lock,
      4. runs `cargo test -p noforgetti-core` (and reverts everything if it fails),
      5. commits "Release X.Y.Z".

    Nothing is pushed and no tag is created. Pushing the commit to main publishes the release.

.PARAMETER FromUnreleased
    Turn the [Unreleased] section of CHANGELOG.md into the section for this version.

.PARAMETER SkipTests
    Skip the tests. The Release workflow runs them again before it builds.

.EXAMPLE
    .\release.ps1 1.2.0 -FromUnreleased
    git push origin main
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    # A pre-release such as 1.1.0-beta.1 goes to the beta channel (latest-beta.json).
    [ValidatePattern('^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$')]
    [string]$Version,
    [switch]$FromUnreleased,
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location $PSScriptRoot

$tag = "v$Version"
$project = 'Cargo.toml'
$changelogPath = Join-Path $PSScriptRoot 'CHANGELOG.md'

# Same rule as the Release workflow: the body below "## [<heading>]" up to the next "## ["
# heading, without link definitions. $null when the heading is missing.
function Get-ChangelogSection([string]$Text, [string]$Heading) {
    $match = [regex]::Match($Text, "(?ms)^## \[$([regex]::Escape($Heading))\][^\r\n]*\r?\n(.*?)(?=^## \[|\z)")
    if (-not $match.Success) { return $null }
    ($match.Groups[1].Value -replace '(?m)^\[[^\]]+\]:\s*\S+\s*$', '').Trim()
}

if (git status --porcelain) {
    throw 'The working tree has uncommitted changes. Commit or stash them first.'
}

# The first `version = "..."` line is the one under [workspace.package]; the crates inherit it.
$versionLine = [regex]'(?m)^version\s*=\s*"([^"]+)"'
$cargo = [IO.File]::ReadAllText((Resolve-Path $project))
$found = $versionLine.Match($cargo)
if (-not $found.Success) { throw "No version found in $project." }
$current = $found.Groups[1].Value

# Semver order: the numbers first, then a version without a suffix beats one with it (1.0.0 > 1.0.0-beta.1).
# A development version (2.0.0-dev) is only a placeholder, so any release may replace it; two suffixes
# are compared as plain text (so beta.10 counts as lower than beta.9: use beta.09 or release by hand).
function Test-Higher([string]$New, [string]$Old) {
    $n, $nSuffix = $New -split '-', 2
    $o, $oSuffix = $Old -split '-', 2
    if ([version]$n -ne [version]$o) { return [version]$n -gt [version]$o }
    if (-not $oSuffix) { return $false }
    if (-not $nSuffix) { return $true }
    return [string]::CompareOrdinal($nSuffix, $oSuffix) -gt 0
}
if (-not $current.EndsWith('-dev') -and -not (Test-Higher $Version $current)) {
    throw "Version $Version is not higher than the current version $current."
}

# The Release workflow creates the tags on GitHub, so the local tag list can be out of date.
if (git tag --list $tag) {
    throw "Tag $tag already exists."
}
git ls-remote --exit-code --tags origin "refs/tags/$tag" | Out-Null
switch ($LASTEXITCODE) {
    0 { throw "Tag $tag already exists on origin." }
    2 { }
    default { Write-Warning "Could not ask origin whether $tag exists; only local tags were checked." }
}

$changelog = [IO.File]::ReadAllText($changelogPath)
$section = Get-ChangelogSection $changelog $Version

if ($null -ne $section) {
    if ($FromUnreleased) {
        throw "CHANGELOG.md already has a '## [$Version]' section. Run without -FromUnreleased."
    }
    if (-not $section) {
        throw "The '## [$Version]' section in CHANGELOG.md is empty. Its text becomes the release notes."
    }
}
elseif ($FromUnreleased) {
    if (-not (Get-ChangelogSection $changelog 'Unreleased')) {
        throw 'CHANGELOG.md has no entries under ## [Unreleased] to release.'
    }

    $nl = if ($changelog.Contains("`r`n")) { "`r`n" } else { "`n" }
    $date = Get-Date -Format yyyy-MM-dd
    $changelog = ([regex]'(?m)^## \[Unreleased\][^\r\n]*').Replace($changelog, "## [Unreleased]$nl$nl## [$Version] - $date", 1)

    # [Unreleased]: <repo>/compare/vPREV...HEAD  becomes
    # [Unreleased]: <repo>/compare/vX.Y.Z...HEAD  plus  [X.Y.Z]: <repo>/compare/vPREV...vX.Y.Z
    $link = [regex]::Match($changelog, '(?m)^\[Unreleased\]:[ \t]*(\S+)/compare/(\S+)\.\.\.HEAD\b')
    if ($link.Success) {
        $repo = $link.Groups[1].Value
        $previous = $link.Groups[2].Value
        $links = "[Unreleased]: $repo/compare/$tag...HEAD$nl[$Version]: $repo/compare/$previous...$tag"
        $changelog = $changelog.Remove($link.Index, $link.Length).Insert($link.Index, $links)
    }
    else {
        Write-Warning 'No "[Unreleased]: .../compare/...HEAD" link found in CHANGELOG.md; update the links at the bottom by hand.'
    }

    [IO.File]::WriteAllText($changelogPath, $changelog, [Text.UTF8Encoding]::new($false))
    Write-Host "CHANGELOG.md: the [Unreleased] entries are now '## [$Version] - $date'" -ForegroundColor Cyan
}
else {
    throw "CHANGELOG.md has no '## [$Version]' section. Run again with -FromUnreleased to turn the [Unreleased] entries into it, or add it by hand."
}

$updated = $versionLine.Replace($cargo, "version = `"$Version`"", 1)
[IO.File]::WriteAllText((Resolve-Path $project), $updated, [Text.UTF8Encoding]::new($false))
Write-Host "Version set to $Version in $project (was $current)" -ForegroundColor Cyan

. (Join-Path $PSScriptRoot 'scripts\rust-env.ps1')
function Undo([string]$Why) {
    git checkout -- $project Cargo.lock CHANGELOG.md
    throw "$Why The version and changelog changes were reverted."
}
# The lock file names the version of our own crates; without this the Release workflow (--locked) stops.
cargo update --workspace --offline --quiet
if ($LASTEXITCODE -ne 0) { Undo 'cargo update failed.' }

if (-not $SkipTests) {
    cargo test -p noforgetti-core --locked
    if ($LASTEXITCODE -ne 0) { Undo 'Tests failed.' }
}

git add -- $project Cargo.lock CHANGELOG.md
git commit --quiet -m "Release $Version"
if ($LASTEXITCODE -ne 0) {
    throw 'git commit failed; the changes are staged but not committed.'
}

$branch = git rev-parse --abbrev-ref HEAD

Write-Host ''
Write-Host "Release $Version is committed (not pushed, not tagged)." -ForegroundColor Green
if ($branch -eq 'main') {
    Write-Host 'Publish it with:'
    Write-Host '  git push origin main' -ForegroundColor Yellow
}
else {
    Write-Host "You are on '$branch'. Push it and merge it into main, for example through a pull request."
}
Write-Host ''
Write-Host "Once the commit is on main, the Release workflow runs the tests, builds and signs the exes (x64 and arm64),"
Write-Host "tags the commit as $tag and publishes the GitHub release. Installed copies offer the update within a day."
