<#
.SYNOPSIS
    Checks on the real screen that the window follows the clicks.

.DESCRIPTION
    A window can work and still show an old picture: the click arrives, the page changes, nothing is drawn. The
    pictures of window-shot.ps1 never show that, because taking them makes the window draw. This script reads the
    pixels of the screen instead. It opens the app in three ways (straight, from the tray, minimised and brought
    back while something changed), clicks through the sidebar by window message (the mouse stays where it is) and
    waits for the picture to change.

    The app runs with its own empty data folder and never touches an installed one. The window stays in front for a
    few seconds per run; it must not be covered, and the screen must not be locked.

        pwsh -File scripts\redraw.ps1 [-Exe <noforgetti.exe>] [-Runs 2]

    Exit code 0 = passed.
#>
param(
    [string]$Exe = (Join-Path $(if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path (Split-Path $PSScriptRoot -Parent) "target" }) "debug\noforgetti.exe"),
    [int]$Runs = 2,
    [string]$Out = (Join-Path ([IO.Path]::GetTempPath()) "noforgetti-redraw")
)
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path
Remove-Item $Out -Recurse -Force -ErrorAction SilentlyContinue
$data = Join-Path $Out "data"
New-Item -ItemType Directory $data, (Join-Path $Out "models") -Force | Out-Null

$env:NOFORGETTI_DATA_DIR = $data
$env:NOFORGETTI_MODELS_DIR = Join-Path $Out "models"
# The program under test counts as the installed one, or a release build would ask whether to install itself.
$env:NOFORGETTI_INSTALL_DIR = Split-Path $Exe
$env:NOFORGETTI_TEST_COMPUTER = Join-Path $Out "computer"
$env:NOFORGETTI_START_MENU_DIR = Join-Path $Out "start-menu"
$env:NOFORGETTI_TEST_REGISTRY = "redraw-test"

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Redraw {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  public struct RECT { public int L, T, R, B; }
  public struct POINT { public int X, Y; }
  // The main window: the only visible one that is wider than a card or a menu. A development build has a console, too,
  // and Windows says that it belongs to the app.
  static bool IsConsole(IntPtr h) { var s = new System.Text.StringBuilder(64); GetClassName(h, s, 64); return s.ToString().Contains("Console"); }
  public static IntPtr Main(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; RECT r; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h) && GetClientRect(h, out r) && r.R > 500 && !IsConsole(h)) { found = h; return false; } return true; }, IntPtr.Zero);
    return found;
  }
}
"@

function Picture($h) {
    $o = New-Object Redraw+POINT; [Redraw]::ClientToScreen($h, [ref]$o) | Out-Null
    $r = New-Object Redraw+RECT; [Redraw]::GetClientRect($h, [ref]$r) | Out-Null
    $bmp = New-Object System.Drawing.Bitmap $r.R, $r.B
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($o.X, $o.Y, 0, 0, $bmp.Size); $g.Dispose()
    $bmp
}
function Fingerprint($h) {
    $bmp = Picture $h; $s = New-Object IO.MemoryStream
    $bmp.Save($s, [System.Drawing.Imaging.ImageFormat]::Bmp); $bmp.Dispose()
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($s.ToArray()))
}
function Click($h, [int]$x, [int]$y) {
    $scale = [Redraw]::GetDpiForWindow($h) / 96
    $at = [IntPtr](([int]($y * $scale) -shl 16) -bor [int]($x * $scale))
    [Redraw]::PostMessage($h, 0x200, [IntPtr]0, $at) | Out-Null # move, press, release
    [Redraw]::PostMessage($h, 0x201, [IntPtr]1, $at) | Out-Null
    [Redraw]::PostMessage($h, 0x202, [IntPtr]0, $at) | Out-Null
}

$failed = 0
foreach ($way in "straight", "tray", "minimised") {
    foreach ($run in 1..$Runs) {
        [Redraw]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
        [IO.File]::WriteAllText((Join-Path $data "settings.json"), '{"general":{"language":"en","appearance":"Light"},"onboarding":{"done":true}}')
        if ($way -eq "tray") {
            $app = Start-Process $Exe -ArgumentList "--tray" -PassThru
            Start-Sleep -Milliseconds 1500
            Start-Process $Exe # a second start asks the running app for its window
        }
        else { $app = Start-Process $Exe -PassThru }
        try {
            $h = [IntPtr]::Zero
            foreach ($i in 1..200) { $h = [Redraw]::Main($app.Id); if ($h -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 100 }
            if ($h -eq [IntPtr]::Zero) { throw "no window appeared ($way)" }
            Start-Sleep -Milliseconds 1200
            if ($way -eq "minimised") {
                [Redraw]::ShowWindow($h, 7) | Out-Null; Start-Sleep -Milliseconds 400
                Click $h 78 120; Start-Sleep -Milliseconds 400
                [Redraw]::ShowWindow($h, 4) | Out-Null; Start-Sleep -Milliseconds 700
            }
            [Redraw]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x13) | Out-Null # in front, without taking the focus
            Start-Sleep -Milliseconds 400
            # Another window on top (a lock screen, a first-start screen of Windows) would look like a picture that stands still.
            $scale = [Redraw]::GetDpiForWindow($h) / 96; $spot = New-Object Redraw+POINT; $spot.X = 78 * $scale; $spot.Y = 152 * $scale
            [Redraw]::ClientToScreen($h, [ref]$spot) | Out-Null
            if ([Redraw]::WindowFromPoint($spot) -ne $h) { throw "another window covers the app, so its picture cannot be read" }
            $times = foreach ($y in 152, 186, 118) { # Ask, Automation, Calls
                $before = Fingerprint $h
                $clock = [Diagnostics.Stopwatch]::StartNew(); Click $h 78 $y
                $took = -1
                while ($clock.ElapsedMilliseconds -lt 3000) { if ((Fingerprint $h) -ne $before) { $took = $clock.ElapsedMilliseconds; break } }
                Start-Sleep -Milliseconds 400
                $took
            }
            $bmp = Picture $h; $bmp.Save((Join-Path $Out "$way-$run.png")); $bmp.Dispose()
            $ok = $times -notcontains -1
            if (-not $ok) { $failed++ }
            "{0,-9} {1}: {2} ms {3}" -f $way, $run, ($times -join " / "), $(if ($ok) { "ok" } else { "THE PICTURE STANDS STILL" })
        }
        finally { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; $app.WaitForExit(5000) | Out-Null }
    }
}
if ($failed) { Write-Host "FAIL: the window did not follow the clicks in $failed run(s). Pictures in $Out" -ForegroundColor Red; exit 1 }
Write-Host "PASS: the window follows the clicks. Pictures in $Out" -ForegroundColor Green
