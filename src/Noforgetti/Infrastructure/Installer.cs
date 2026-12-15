using System.Diagnostics;
using System.Runtime.Versioning;
using Microsoft.Win32;

namespace Noforgetti.Infrastructure;

internal sealed record InstallOptions(bool StartWithWindows = true, bool DesktopShortcut = false, bool LaunchAfterwards = true);

internal enum InstallOutcome { Installed, Staged, Failed }

/// <summary>
/// The exe installs, updates and uninstalls itself, per user and without admin rights, so a
/// user downloads one file and double-clicks it. No installer toolchain is needed.
/// </summary>
[SupportedOSPlatform("windows")]
internal static class Installer
{
    public const string SingleInstanceName = @"Local\Noforgetti.SingleInstance";
    public const string ExitEventName = @"Local\Noforgetti.Exit";
    public const string ProjectUrl = Project.Repository;
    // Shown as the publisher in Apps & features: the project, not a company.
    public const string Publisher = "Noforgetti";

    private const string UninstallKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Noforgetti";

    public static string InstallDir { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Noforgetti");

    public static string InstalledExe => Path.Combine(InstallDir, "Noforgetti.exe");

    /// <summary>An update waiting for the running copy to finish its meeting.</summary>
    public static string StagedUpdateExe => Path.Combine(InstallDir, "Noforgetti.update.exe");

    private static string ShortcutPath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Noforgetti.lnk");

    private static string DesktopShortcutPath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Noforgetti.lnk");

    public static bool HasDesktopShortcut => File.Exists(DesktopShortcutPath);

    private static string CurrentExe => Environment.ProcessPath ?? throw new InvalidOperationException("Unknown executable path.");

    public static string CurrentVersion => typeof(Installer).Assembly.GetName().Version?.ToString(3) ?? "0.0.0";

    public static bool IsInstalledCopy => PathsEqual(CurrentExe, InstalledExe);

    public static string? InstalledVersion =>
        File.Exists(InstalledExe) ? FileVersionInfo.GetVersionInfo(InstalledExe).ProductVersion?.Split('+')[0] : null;

    /// <summary>Silent install for scripts, RMM and the in-app updater.</summary>
    public static bool Install(bool silent)
    {
        var (outcome, message) = Install(new InstallOptions(), progress: null);
        Report(silent, message, error: outcome == InstallOutcome.Failed);
        return outcome != InstallOutcome.Failed;
    }

    /// <summary>Copies this exe into place, registers it with Windows and optionally starts it.</summary>
    public static (InstallOutcome Outcome, string Message) Install(InstallOptions options, IProgress<string>? progress)
    {
        try
        {
            Directory.CreateDirectory(InstallDir);
            progress?.Report(L.T("Closing Noforgetti…", "Noforgetti wird beendet…"));
            LegacyMigration.StopLegacyInstance();

            if (!StopRunningInstance(TimeSpan.FromSeconds(60)))
            {
                // A meeting is being recorded or transcribed. Interrupting it would split the
                // recording, so leave the update next to it; the running copy installs it when done.
                if (!PathsEqual(CurrentExe, StagedUpdateExe)) File.Copy(CurrentExe, StagedUpdateExe, overwrite: true);
                Log.Info($"Noforgetti is busy; staged {CurrentVersion} as {StagedUpdateExe}.");
                return (InstallOutcome.Staged, L.T(
                    "Noforgetti is busy with a meeting. The update installs itself as soon as the meeting is done.",
                    "Noforgetti ist gerade mit einem Meeting beschäftigt. Das Update installiert sich, sobald das Meeting fertig ist."));
            }

            progress?.Report(L.T("Copying files…", "Dateien werden kopiert…"));
            WaitForInstalledCopyToExit();
            CopyWithRetry(CurrentExe, InstalledExe);

            progress?.Report(L.T("Setting up…", "Wird eingerichtet…"));
            CreateShortcut(ShortcutPath);
            if (options.DesktopShortcut) CreateShortcut(DesktopShortcutPath);
            else TryDelete(DesktopShortcutPath);
            RegisterUninstaller();
            StartupRegistration.Set(options.StartWithWindows, InstalledExe);
            LegacyMigration.Run();
            Log.Info($"Installed Noforgetti {CurrentVersion} to {InstallDir}");

            if (options.LaunchAfterwards) Launch();
            return (InstallOutcome.Installed, L.T($"Noforgetti {CurrentVersion} is installed.", $"Noforgetti {CurrentVersion} ist installiert."));
        }
        catch (Exception ex)
        {
            Log.Error("Installation failed", ex);
            return (InstallOutcome.Failed, L.T($"Installation failed: {ex.Message}", $"Installation fehlgeschlagen: {ex.Message}"));
        }
    }

    public static void Launch() =>
        Process.Start(new ProcessStartInfo(InstalledExe) { UseShellExecute = true, WorkingDirectory = InstallDir });

    /// <summary>Size of settings, logs and downloaded models, for the uninstall dialog.</summary>
    public static long AppDataSize()
    {
        try
        {
            return Directory.Exists(Paths.AppDataDir)
                ? Directory.EnumerateFiles(Paths.AppDataDir, "*", SearchOption.AllDirectories).Sum(f => new FileInfo(f).Length)
                : 0;
        }
        catch
        {
            return 0;
        }
    }

    /// <summary>Silent uninstall for scripts and RMM: keeps settings and models.</summary>
    public static void Uninstall(bool silent)
    {
        if (!silent)
        {
            using var window = new UI.UninstallWindow();
            window.ShowDialog();
            return;
        }

        var (_, message) = Uninstall(removeData: false, progress: null);
        Report(silent: true, message, error: false);
    }

    /// <summary>Removes everything the installer created. Transcripts are never touched.</summary>
    public static (bool Removed, string Message) Uninstall(bool removeData, IProgress<string>? progress)
    {
        progress?.Report(L.T("Closing Noforgetti…", "Noforgetti wird beendet…"));
        if (!StopRunningInstance(TimeSpan.FromMinutes(3)))
        {
            return (false, L.T(
                "Noforgetti is still busy with a meeting. Try again when it is done.",
                "Noforgetti ist noch mit einem Meeting beschäftigt. Versuche es erneut, wenn es fertig ist."));
        }

        progress?.Report(L.T("Removing…", "Wird entfernt…"));
        StartupRegistration.Set(false);
        TryDelete(ShortcutPath);
        TryDelete(DesktopShortcutPath);
        TryDelete(StagedUpdateExe);
        Registry.CurrentUser.DeleteSubKeyTree(UninstallKey, throwOnMissingSubKey: false);

        var revoked = true;
        if (removeData)
        {
            // Deleting the sign-in file would orphan the grant at OpenAI, so revoke it first.
            // Kept data keeps the sign-in too, for a later reinstall.
            if (Summaries.ChatGptAccount.SignedInAs is not null)
            {
                progress?.Report(L.T("Signing out of ChatGPT…", "Abmelden bei ChatGPT…"));
                try
                {
                    using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(20));
                    revoked = Summaries.ChatGptAccount.SignOutAsync(timeout.Token).GetAwaiter().GetResult();
                }
                catch (Exception ex)
                {
                    revoked = false;
                    Log.Warn($"ChatGPT sign-out during uninstall failed: {ex.Message}");
                }
            }

            try
            {
                Directory.Delete(Paths.AppDataDir, recursive: true);
            }
            catch (Exception ex)
            {
                Log.Warn($"Could not delete {Paths.AppDataDir}: {ex.Message}");
            }
        }

        // A running exe cannot delete itself, so cmd removes the folder once this process is gone.
        Process.Start(new ProcessStartInfo("cmd.exe", $"/c ping 127.0.0.1 -n 3 >nul & rmdir /s /q \"{InstallDir}\"")
        {
            CreateNoWindow = true,
            UseShellExecute = false,
        });

        Log.Info("Noforgetti uninstalled.");
        var message = L.T("Noforgetti has been removed. Your transcripts are still where they were.",
            "Noforgetti wurde entfernt. Deine Transkripte sind weiterhin da, wo sie waren.");
        if (!revoked)
        {
            message += " " + L.T("OpenAI could not confirm the ChatGPT sign-out; to be sure, disconnect Noforgetti in your ChatGPT settings.",
                "OpenAI hat die Abmeldung von ChatGPT nicht bestätigt; trenne Noforgetti zur Sicherheit in deinen ChatGPT-Einstellungen.");
        }

        return (true, message);
    }

    /// <summary>Deletes a staged update once the new version is running.</summary>
    public static void CleanUpStagedUpdate()
    {
        try
        {
            if (File.Exists(StagedUpdateExe) && !PathsEqual(CurrentExe, StagedUpdateExe)) File.Delete(StagedUpdateExe);
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not remove {StagedUpdateExe}: {ex.Message}");
        }
    }

    /// <summary>
    /// The single-instance mutex is released a moment before the old process is gone and
    /// Windows unlocks its exe, so wait for the process itself.
    /// </summary>
    private static void WaitForInstalledCopyToExit()
    {
        foreach (var process in Process.GetProcessesByName("Noforgetti"))
        {
            using (process)
            {
                try
                {
                    if (process.Id == Environment.ProcessId) continue;
                    if (!PathsEqual(process.MainModule?.FileName ?? "", InstalledExe)) continue;
                    process.WaitForExit(TimeSpan.FromSeconds(30));
                }
                catch
                {
                    // Exited meanwhile, or not ours to inspect.
                }
            }
        }
    }

    /// <summary>Virus scanners and the shell briefly lock a freshly released exe; retry for a few seconds.</summary>
    private static void CopyWithRetry(string source, string target)
    {
        for (var attempt = 1; ; attempt++)
        {
            try
            {
                File.Copy(source, target, overwrite: true);
                return;
            }
            catch (IOException) when (attempt < 20)
            {
                Thread.Sleep(500);
            }
        }
    }

    private static bool PathsEqual(string a, string b) =>
        string.Equals(Path.GetFullPath(a), Path.GetFullPath(b), StringComparison.OrdinalIgnoreCase);

    /// <summary>
    /// Asks a running instance to quit and waits for it. An idle instance quits at once; one in
    /// a meeting finishes first, so this returns false when it does not go within the timeout.
    /// </summary>
    private static bool StopRunningInstance(TimeSpan timeout)
    {
        if (!Mutex.TryOpenExisting(SingleInstanceName, out var mutex)) return true;

        using (mutex)
        {
            if (EventWaitHandle.TryOpenExisting(ExitEventName, out var exit))
            {
                using (exit) exit.Set();
            }

            try
            {
                if (!mutex.WaitOne(timeout)) return false;
                mutex.ReleaseMutex();
            }
            catch (AbandonedMutexException)
            {
                // The other process exited without releasing it: exactly what we wanted.
            }

            return true;
        }
    }

    private static void CreateShortcut(string path)
    {
        var shellType = Type.GetTypeFromProgID("WScript.Shell") ?? throw new InvalidOperationException("WScript.Shell is unavailable.");
        dynamic shell = Activator.CreateInstance(shellType)!;
        try
        {
            dynamic link = shell.CreateShortcut(path);
            link.TargetPath = InstalledExe;
            link.WorkingDirectory = InstallDir;
            link.Description = L.T("Records and transcribes Teams meetings locally", "Nimmt Teams-Meetings auf und transkribiert sie lokal");
            link.Save();
        }
        finally
        {
            System.Runtime.InteropServices.Marshal.FinalReleaseComObject(shell);
        }
    }

    private static void RegisterUninstaller()
    {
        using var key = Registry.CurrentUser.CreateSubKey(UninstallKey, writable: true);
        key.SetValue("DisplayName", "Noforgetti");
        key.SetValue("DisplayVersion", CurrentVersion);
        key.SetValue("Publisher", Publisher);
        key.SetValue("DisplayIcon", InstalledExe);
        key.SetValue("InstallLocation", InstallDir);
        key.SetValue("URLInfoAbout", Project.Website);
        key.SetValue("HelpLink", ProjectUrl);
        key.SetValue("UninstallString", $"\"{InstalledExe}\" --uninstall");
        key.SetValue("QuietUninstallString", $"\"{InstalledExe}\" --uninstall --silent");
        key.SetValue("NoModify", 1, RegistryValueKind.DWord);
        key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        key.SetValue("EstimatedSize", (int)(new FileInfo(InstalledExe).Length / 1024), RegistryValueKind.DWord);
    }

    private static void Report(bool silent, string message, bool error)
    {
        if (error) Log.Warn(message);
        if (silent)
        {
            Console.WriteLine(message);
            return;
        }

        MessageBox.Show(message, "Noforgetti", MessageBoxButtons.OK, error ? MessageBoxIcon.Warning : MessageBoxIcon.Information);
    }

    private static void TryDelete(string path)
    {
        try
        {
            if (File.Exists(path)) File.Delete(path);
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not delete '{path}': {ex.Message}");
        }
    }
}
