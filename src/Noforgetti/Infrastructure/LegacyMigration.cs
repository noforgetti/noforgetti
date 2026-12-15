using System.Diagnostics;
using System.Runtime.Versioning;
using Microsoft.Win32;

namespace Noforgetti.Infrastructure;

/// <summary>
/// Takes over an installation under one of this app's former names: MeetingWave, and MeetingScribe
/// (also the name of the upstream project it was forked from). Settings, the ChatGPT sign-in,
/// downloaded models, logs and unprocessed recordings move to Noforgetti, and the old autostart
/// entry, shortcuts, Apps &amp; features entry, program folder and WebView2 cache are removed.
/// Transcripts are never touched: their folder is a setting and stays where it is.
/// </summary>
[SupportedOSPlatform("windows")]
internal static class LegacyMigration
{
    // Newest first: if both exist, MeetingWave's settings win over the older MeetingScribe ones.
    private static readonly string[] LegacyNames = ["MeetingWave", "MeetingScribe"];

    private static bool IsRunning(string name) =>
        Mutex.TryOpenExisting($@"Local\{name}.SingleInstance", out var mutex) && Dispose(mutex);

    public static bool IsLegacyRunning => LegacyNames.Any(IsRunning);

    /// <summary>Asks running copies under a former name to quit (they save their meeting first) and waits briefly.</summary>
    public static bool StopLegacyInstance()
    {
        foreach (var name in LegacyNames.Where(IsRunning))
        {
            if (EventWaitHandle.TryOpenExisting($@"Local\{name}.Exit", out var exit))
            {
                using (exit) exit.Set();
            }

            for (var i = 0; i < 120 && IsRunning(name); i++) Thread.Sleep(500);

            foreach (var process in Process.GetProcessesByName(name))
            {
                using (process)
                {
                    try
                    {
                        process.WaitForExit(TimeSpan.FromSeconds(30));
                    }
                    catch
                    {
                        // Already gone.
                    }
                }
            }
        }

        return !IsLegacyRunning;
    }

    /// <summary>Moves data and removes the old registrations. Skips a former name whose copy still runs.</summary>
    public static void Run()
    {
        foreach (var name in LegacyNames)
        {
            if (!IsRunning(name)) Run(name);
        }
    }

    private static void Run(string name)
    {
        try
        {
            var appData = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), name);
            if (Directory.Exists(appData))
            {
                var moved = MoveInto(appData, Paths.AppDataDir);
                if (moved > 0) Log.Info($"Moved {moved} item(s) (settings, models, logs) from {appData}.");
            }

            using (var run = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", writable: true))
            {
                run?.DeleteValue(name, throwOnMissingValue: false);
            }

            Registry.CurrentUser.DeleteSubKeyTree($@"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}", throwOnMissingSubKey: false);

            foreach (var folder in new[] { Environment.SpecialFolder.Programs, Environment.SpecialFolder.DesktopDirectory })
            {
                var shortcut = Path.Combine(Environment.GetFolderPath(folder), $"{name}.lnk");
                if (File.Exists(shortcut)) File.Delete(shortcut);
            }

            var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            var installDir = Path.Combine(local, "Programs", name);
            if (Directory.Exists(installDir))
            {
                Directory.Delete(installDir, recursive: true);
                Log.Info($"Removed the old program folder {installDir}.");
            }

            // Only the window's browser cache lives here; it is rebuilt under the new name.
            var cache = Path.Combine(local, name);
            if (Directory.Exists(cache)) Directory.Delete(cache, recursive: true);
        }
        catch (Exception ex)
        {
            // Half a migration is harmless: everything left behind is retried on the next start.
            Log.Warn($"Taking over the {name} installation was incomplete: {ex.Message}");
        }
    }

    /// <summary>
    /// Moves everything the target does not have yet (existing Noforgetti files win) and removes
    /// source folders that end up empty. Returns the number of files and folders moved.
    /// </summary>
    internal static int MoveInto(string source, string target)
    {
        Directory.CreateDirectory(target);
        var moved = 0;

        foreach (var file in Directory.EnumerateFiles(source))
        {
            var destination = Path.Combine(target, Path.GetFileName(file));
            if (File.Exists(destination)) continue;
            File.Move(file, destination);
            moved++;
        }

        foreach (var directory in Directory.EnumerateDirectories(source))
        {
            var destination = Path.Combine(target, Path.GetFileName(directory));
            if (Directory.Exists(destination))
            {
                moved += MoveInto(directory, destination);
            }
            else
            {
                Directory.Move(directory, destination);
                moved++;
            }
        }

        TryDeleteEmpty(source);
        return moved;
    }

    private static void TryDeleteEmpty(string directory)
    {
        try
        {
            Directory.Delete(directory, recursive: false);
        }
        catch
        {
            // Something stayed behind (a file Noforgetti already had); leave it alone.
        }
    }

    private static bool Dispose(Mutex mutex)
    {
        mutex.Dispose();
        return true;
    }
}
