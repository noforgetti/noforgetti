# Dot-sourced by build-release.ps1 and release.ps1: makes cargo work in a plain PowerShell on a developer PC.
# rustc does not find the Visual Studio build tools by itself there, and Git Bash's link.exe shadows MSVC's.
# On the GitHub runners everything is already set up, so nothing is changed there.
if (-not $env:VSCMD_VER -and -not $env:GITHUB_ACTIONS) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = if (Test-Path $vswhere) { & $vswhere -latest -products * -property installationPath } else { $null }
    if ($vs) {
        cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul 2>nul && set" | ForEach-Object {
            if ($_ -match '^([^=]+)=(.*)$') { Set-Item "env:$($matches[1])" $matches[2] }
        }
    }
}
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
if (-not $env:GPUI_FXC_PATH) {
    $fxc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
    if ($fxc) { $env:GPUI_FXC_PATH = $fxc.FullName }
}
