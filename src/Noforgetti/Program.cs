using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using Noforgetti.Diagnostics;
using Noforgetti.Infrastructure;

namespace Noforgetti;

[SupportedOSPlatform("windows")]
internal static partial class Program
{
    private const int AttachParentProcess = -1;

    [STAThread]
    private static int Main(string[] args)
    {
        // Screenshots end up in the public docs: render them from an empty data folder, so no real
        // sign-in, key or setting can appear. Must run before anything reads Paths.AppDataDir.
        if (args.Length > 0 && args[0].Equals("--screenshot", StringComparison.OrdinalIgnoreCase))
            Environment.SetEnvironmentVariable("NOFORGETTI_DATA_DIR", Directory.CreateTempSubdirectory("noforgetti-screenshot-").FullName);

        HookGlobalExceptionHandlers();
        ApplicationConfiguration.Initialize();
        L.UseLanguage(L.ConfiguredLanguage());
        SecretStore.Protector = new Platform.WindowsSecretProtector();
        // Only read here: creating the default settings this early would hide the first run from
        // TrayApplicationContext and stop a former name's settings from moving over.
        UI.Theme.Use(Configuration.ConfigStore.Exists ? Configuration.ConfigStore.Load().Appearance : new Configuration.AppConfig().Appearance);
#pragma warning disable WFO5001 // WinForms still marks its dark mode as experimental.
        Application.SetColorMode(UI.Theme.Dark ? SystemColorMode.Dark : SystemColorMode.Classic);
#pragma warning restore WFO5001

        // Set by "Restart now" after a language change: the old instance may still be exiting.
        var restarted = args.Contains("--restarted", StringComparer.OrdinalIgnoreCase);
        args = [.. args.Where(arg => !arg.Equals("--restarted", StringComparison.OrdinalIgnoreCase))];

        var silent = args.Contains("--silent", StringComparer.OrdinalIgnoreCase);
        if (args.Contains("--install", StringComparer.OrdinalIgnoreCase))
        {
            if (silent) AttachConsole(AttachParentProcess);
            return Installer.Install(silent) ? 0 : 1;
        }

        if (args.Contains("--uninstall", StringComparer.OrdinalIgnoreCase))
        {
            if (silent) AttachConsole(AttachParentProcess);
            Installer.Uninstall(silent);
            return 0;
        }

        if (args.Length > 0 && RemoteControl.Commands.Contains(args[0].TrimStart('-'), StringComparer.OrdinalIgnoreCase))
        {
            AttachConsole(AttachParentProcess);
            if (RemoteControl.Send(args[0].TrimStart('-').ToLowerInvariant())) return 0;

            Console.Error.WriteLine(L.T("Noforgetti is not running.", "Noforgetti läuft nicht."));
            return 1;
        }

        if (args.Length > 0 && args[0].StartsWith("--", StringComparison.Ordinal))
        {
            AttachConsole(AttachParentProcess);
            return SelfTest.RunAsync(args).GetAwaiter().GetResult();
        }

        // Double-clicked straight from Downloads: offer to install (or update) instead of
        // running from a folder the user will clean out one day.
#if !DEBUG
        if (!Installer.IsInstalledCopy && OfferInstall() is { } installed) return installed ? 0 : 1;
#endif

        using var singleInstance = new Mutex(initiallyOwned: true, Installer.SingleInstanceName, out var isFirstInstance);

        if (!isFirstInstance && restarted)
        {
            try
            {
                isFirstInstance = singleInstance.WaitOne(TimeSpan.FromSeconds(30));
            }
            catch (AbandonedMutexException)
            {
                isFirstInstance = true;
            }
        }

        if (!isFirstInstance)
        {
            MessageBox.Show(
                L.T("Noforgetti is already running. Look for its icon in the system tray.",
                    "Noforgetti läuft bereits. Du findest es über das Symbol im Infobereich der Taskleiste."),
                "Noforgetti",
                MessageBoxButtons.OK,
                MessageBoxIcon.Information);
            return 0;
        }

        Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
        Application.ThreadException += (_, e) =>
        {
            Log.Error("Unhandled UI exception", e.Exception);
            Feedback.ErrorReports.Record(e.Exception, "ui");
        };

        Application.Run(new TrayApplicationContext());
        UI.AppWindow.WaitForBrowserExit(5000); // so a restarted instance finds the window's data folder free
        return 0;
    }

    /// <summary>Returns the install result, or null when the user wants to run this copy as is.</summary>
    private static bool? OfferInstall()
    {
        using var setup = new UI.SetupWindow();
        setup.ShowDialog();

        return setup.Result switch
        {
            UI.SetupResult.RunPortable => null,
            UI.SetupResult.Failed => false,
            _ => true,
        };
    }

    private static void HookGlobalExceptionHandlers()
    {
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
        {
            Log.Error("Unhandled exception", e.ExceptionObject as Exception);
            // The process is about to end: keep the report, the next start asks whether to send it.
            Feedback.ErrorReports.Record(e.ExceptionObject as Exception, "crash", fatal: e.IsTerminating);
        };

        TaskScheduler.UnobservedTaskException += (_, e) =>
        {
            Log.Error("Unobserved task exception", e.Exception);
            e.SetObserved();
        };
    }

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool AttachConsole(int processId);
}
