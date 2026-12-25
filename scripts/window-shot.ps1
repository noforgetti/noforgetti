# Saves a PNG of every visible window of a process (minimised ones are restored first) and prints its memory.
# Windows only: GPUI Kit's driver can take screenshots on macOS and Linux, not on Windows. Usage: window-shot.ps1 <pid> <outprefix>
param([int]$ProcId, [string]$Out)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Text;
public class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public struct RECT { public int L, T, R, B; }
  public static List<IntPtr> Of(uint pid) {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) list.Add(h); return true; }, IntPtr.Zero);
    return list;
  }
  public static string Title(IntPtr h) { var s = new StringBuilder(256); GetWindowText(h, s, 256); return s.ToString(); }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$p = Get-Process -Id $ProcId
"{0}: WorkingSet {1:N1} MB, Private {2:N1} MB" -f $p.ProcessName, ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB)
$i = 0
foreach ($h in [W]::Of([uint32]$ProcId)) {
  if ([W]::IsIconic($h)) { [W]::ShowWindow($h, 9) | Out-Null; Start-Sleep -Milliseconds 800 }
  $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
  $w = $r.R - $r.L; $hgt = $r.B - $r.T
  if ($w -lt 20 -or $hgt -lt 20) { continue }
  $bmp = New-Object System.Drawing.Bitmap $w, $hgt
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  # Twice: a covered window, or any window while the screen is locked, is only drawn anew because of the first picture.
  foreach ($pause in 250, 0) { $hdc = $g.GetHdc(); [W]::PrintWindow($h, $hdc, 2) | Out-Null; $g.ReleaseHdc($hdc); Start-Sleep -Milliseconds $pause }
  $file = "$Out-$i.png"; $bmp.Save($file); "$file ${w}x$hgt at $($r.L),$($r.T) title='$([W]::Title($h))'"; $i++
}
