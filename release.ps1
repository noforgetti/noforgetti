<#
.SYNOPSIS
    Cuts a Noforgetti release: version bump, changelog, tests and the release commit.

.DESCRIPTION
    <Version> in the app's csproj is the single source of truth. When a commit that raises it
    reaches main, the Release workflow tests, builds, signs and publishes that version and tags
    the commit it built as vX.Y.Z. This script prepares that commit:

      1. refuses to run with uncommitted changes, with a version that is not higher than the
         current one, or if the tag vX.Y.Z already exists locally or on origin,
      2. requires a "## [X.Y.Z]" section in CHANGELOG.md (its text becomes the release notes).
         -FromUnreleased creates it: the [Unreleased] entries become "## [X.Y.Z] - <today>",
         an empty [Unreleased] heading stays on top and the compare links are updated,
      3. writes X.Y.Z into <Version> in the app's csproj,
      4. runs the tests (and reverts everything if they fail),
      5. commits "Release X.Y.Z".

    Nothing is pushed and no tag is created. Pushing the commit to main publishes the release.

.PARAMETER FromUnreleased
    Turn the [Unreleased] section of CHANGELOG.md into the section for this version.

.PARAMETER SkipTests
    Skip dotnet test. The Release workflow runs the tests again before it builds.

.EXAMPLE
    .\release.ps1 1.2.0 -FromUnreleased
    git push origin main
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,
    [switch]$FromUnreleased,
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location $PSScriptRoot

$tag = "v$Version"
$project = 'src\Noforgetti\Noforgetti.csproj'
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

$xml = [IO.File]::ReadAllText((Resolve-Path $project))
if ($xml -notmatch '<Version>\s*([^<\s]+)\s*</Version>') {
    throw "No <Version> element found in $project."
}
$current = $Matches[1]
if ([version]$Version -le [version]$current) {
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

$updated = [regex]::Replace($xml, '<Version>\s*[^<\s]+\s*</Version>', "<Version>$Version</Version>")
[IO.File]::WriteAllText((Resolve-Path $project), $updated, [Text.UTF8Encoding]::new($true))
Write-Host "Version set to $Version in $project (was $current)" -ForegroundColor Cyan

if (-not $SkipTests) {
    dotnet test --configuration Release --nologo
    if ($LASTEXITCODE -ne 0) {
        git checkout -- $project CHANGELOG.md
        throw 'Tests failed; the version and changelog changes were reverted.'
    }
}

git add -- $project CHANGELOG.md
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
Write-Host "Once the commit is on main, the Release workflow runs the tests, builds and signs the exes,"
Write-Host "tags the commit as $tag and publishes the GitHub release. Installed copies offer the update within a day."
