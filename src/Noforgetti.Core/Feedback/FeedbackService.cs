using System.Runtime.InteropServices;
using System.Text;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Sentry;

namespace Noforgetti.Feedback;

/// <summary>One line of what goes along with a report; the feedback window shows them all before sending.</summary>
internal sealed record FeedbackFact(string Key, string Label, string Value);

/// <summary>
/// Feedback from the window to the project: problems and praise go straight to the project's Sentry
/// project, without an account or a browser; ideas go to GitHub Discussions, where people vote.
/// The Sentry SDK starts only for the moment of sending and is shut down right after: nothing is
/// collected in the background, there are no crash reports and no sessions, and with
/// SendDefaultPii off it sends neither the user's nor the computer's name.
/// </summary>
internal static class FeedbackService
{
    // A DSN is made to ship inside apps: it can only submit to the project, never read from it.
    // Sentry in the EU (Frankfurt); the project stores no IP addresses and has a rate limit. A build
    // with an empty DSN (a fork, say) opens the GitHub bug form instead, filled in with the same facts.
    private const string ProjectDsn = "https://3e48cabccf844d0768cd05387337885b@o4512560368779264.ingest.de.sentry.io/4512606191747152";

    public const string Repository = Project.Repository;
    public const string IdeasBoard = Repository + "/discussions/categories/ideas";

    /// <summary>The DSN to send to, or null when direct sending is not set up (NOFORGETTI_FEEDBACK_DSN overrides, for tests).</summary>
    public static string? Dsn =>
        Environment.GetEnvironmentVariable("NOFORGETTI_FEEDBACK_DSN") is { Length: > 0 } dsn ? dsn
        : ProjectDsn.Length > 0 ? ProjectDsn : null;

    /// <summary>What goes along with every report: facts about this installation, nothing personal.</summary>
    public static IReadOnlyList<FeedbackFact> Facts(AppConfig config, string version) =>
    [
        new("version", L.T("Noforgetti", "Noforgetti"), version),
        new("os", L.T("System", "System"), SystemName()),
        new("arch", L.T("Architecture", "Architektur"), Architecture()),
        new("engine", L.T("Speech model", "Sprachmodell"), config.Transcription.Engine == "Whisper" ? $"Whisper {config.Transcription.Model}" : config.Transcription.Engine),
        new("language", L.T("App language", "App-Sprache"), L.German ? "Deutsch" : "English"),
    ];

    /// <summary>"Windows 11 (build 26100)"; elsewhere what the runtime reports.</summary>
    internal static string SystemName()
    {
        if (!OperatingSystem.IsWindows()) return RuntimeInformation.OSDescription;
        var build = Environment.OSVersion.Version.Build;
        return $"Windows {(build >= 22000 ? 11 : 10)} (build {build})";
    }

    /// <summary>"ARM64", or "ARM64 (running the x64 build)" when the x64 exe runs emulated.</summary>
    internal static string Architecture()
    {
        static string Name(System.Runtime.InteropServices.Architecture a) => a switch
        {
            System.Runtime.InteropServices.Architecture.X64 => "x64",
            System.Runtime.InteropServices.Architecture.Arm64 => "ARM64",
            System.Runtime.InteropServices.Architecture.X86 => "x86",
            _ => a.ToString(),
        };
        var os = RuntimeInformation.OSArchitecture;
        var process = RuntimeInformation.ProcessArchitecture;
        return os == process ? Name(os) : L.T($"{Name(os)} (running the {Name(process)} build)", $"{Name(os)} (läuft als {Name(process)}-Version)");
    }

    /// <summary>
    /// Sends a problem report or praise. Returns null on success, otherwise a message for the user.
    /// </summary>
    public static async Task<string?> SendAsync(string kind, string message, string? email, IReadOnlyList<FeedbackFact> facts, bool includeLog)
    {
        var excerpt = includeLog ? LogExcerpt() : null;
        try
        {
            var error = await DeliverAsync(facts, kind, excerpt, () =>
                SentrySdk.CaptureFeedback(message.Trim(), contactEmail: string.IsNullOrWhiteSpace(email) ? null : email.Trim()));
            if (error is null) Log.Info($"Feedback sent ({kind}{(excerpt is null ? "" : ", with log excerpt")}).");
            return error;
        }
        finally
        {
            if (excerpt is not null) TryDelete(excerpt);
        }
    }

    /// <summary>
    /// Sends one Sentry item with the facts as tags and an optional attachment. The SDK starts for this
    /// call only, with everything automatic switched off. Sentry offers no delivery receipt, so the
    /// connection is checked first: offline, the report would otherwise vanish while the app says
    /// thank you. Returns null on success, otherwise a message for the user.
    /// </summary>
    internal static async Task<string?> DeliverAsync(IReadOnlyList<FeedbackFact> facts, string kind, string? attachment, Action capture)
    {
        if (Dsn is not { } dsn) return L.T("Direct feedback is not set up in this build.", "Direktes Feedback ist in dieser Version nicht eingerichtet.");
        if (!await ReachableAsync(dsn)) return L.T("No connection to the feedback service. Check the internet connection and try again.", "Keine Verbindung zum Feedback-Dienst. Prüfe die Internetverbindung und versuche es noch einmal.");

        try
        {
            using (SentrySdk.Init(options =>
            {
                options.Dsn = dsn;
                options.Release = $"noforgetti@{facts.FirstOrDefault(f => f.Key == "version")?.Value}";
                options.Environment = "production";
                options.SendDefaultPii = false;      // no user name, no machine name
                options.AutoSessionTracking = false; // no usage sessions
                options.IsGlobalModeEnabled = true;
                options.AttachStacktrace = false;
                options.SendClientReports = false;
                options.DisableAppDomainUnhandledExceptionCapture();
                options.DisableUnobservedTaskExceptionCapture();
                options.ReportAssembliesMode = ReportAssembliesMode.None; // no list of loaded libraries
                options.SetBeforeSendFeedback((sentryEvent, _) => Trim(sentryEvent));
                options.SetBeforeSend((sentryEvent, _) => Trim(sentryEvent));
            }))
            {
                SentrySdk.ConfigureScope(scope =>
                {
                    scope.SetTag("kind", kind);
                    foreach (var fact in facts) scope.SetTag(fact.Key, fact.Value);
                    if (attachment is not null) scope.AddAttachment(attachment);
                });
                capture();
                await SentrySdk.FlushAsync(TimeSpan.FromSeconds(15));
            }

            return null;
        }
        catch (Exception ex)
        {
            Log.Warn($"Report could not be sent: {ex.Message}");
            return L.T("The report could not be sent. Please try again later.", "Der Bericht konnte nicht gesendet werden. Versuch es später noch einmal.");
        }
    }

    /// <summary>
    /// Leaves only what the app promised: the feedback or error, the operating system and the runtime.
    /// The SDK would otherwise add an installation ID (which links every report from this PC), the
    /// time zone, boot time, memory and thread statistics.
    /// </summary>
    internal static SentryEvent Trim(SentryEvent sentryEvent)
    {
        // A fixed local address: without one, Sentry takes the sender's IP from the connection and stores
        // the town it belongs to. The project also discards IP addresses.
        sentryEvent.User = new SentryUser { Id = "anonymous", IpAddress = "127.0.0.1" };
        sentryEvent.ServerName = null;
        foreach (var key in sentryEvent.Contexts.Keys.ToList())
        {
            if (key is not ("feedback" or "error" or "os" or "runtime")) sentryEvent.Contexts.Remove(key);
        }

        return sentryEvent;
    }
    /// <summary>The GitHub bug form, filled in with the message and the facts; used while direct sending is not set up.</summary>
    public static string BugFormUrl(string message, IReadOnlyList<FeedbackFact> facts)
    {
        string Fact(string key) => facts.FirstOrDefault(f => f.Key == key)?.Value ?? "";
        var details = new StringBuilder(message.Trim()).Append("\n\n");
        foreach (var fact in facts) details.Append("- ").Append(fact.Label).Append(": ").Append(fact.Value).Append('\n');
        return Repository + "/issues/new?template=bug_report.yml"
            + "&version=" + Uri.EscapeDataString(Fact("version"))
            + "&what-happened=" + Uri.EscapeDataString(Truncate(details.ToString(), 3000));
    }

    /// <summary>A new idea in GitHub Discussions (category "Ideas"), with the title already filled in.</summary>
    public static string NewIdeaUrl(string title) =>
        Repository + "/discussions/new?category=ideas" + (string.IsNullOrWhiteSpace(title) ? "" : "&title=" + Uri.EscapeDataString(Truncate(title.Trim(), 200)));

    /// <summary>The last lines of today's log, in a temporary file, or null when there is none.</summary>
    internal static string? LogExcerpt(int lines = 300)
    {
        try
        {
            if (!File.Exists(Log.CurrentLogFile)) return null;
            using var stream = new FileStream(Log.CurrentLogFile, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var reader = new StreamReader(stream);
            var all = reader.ReadToEnd().Split('\n');
            var path = Path.Combine(Path.GetTempPath(), "noforgetti-log-excerpt.txt");
            File.WriteAllText(path, string.Join('\n', all.TakeLast(lines)));
            return path;
        }
        catch (IOException)
        {
            return null;
        }
    }

    private static async Task<bool> ReachableAsync(string dsn)
    {
        try
        {
            using var http = new HttpClient { Timeout = TimeSpan.FromSeconds(6) };
            var uri = new Uri(dsn);
            using var response = await http.SendAsync(new HttpRequestMessage(HttpMethod.Head, $"{uri.Scheme}://{uri.Authority}/"));
            return true; // any answer means the service is reachable
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException or UriFormatException)
        {
            return false;
        }
    }

    private static string Truncate(string text, int max) => text.Length <= max ? text : text[..max];

    private static void TryDelete(string path)
    {
        try { File.Delete(path); } catch (IOException) { } catch (UnauthorizedAccessException) { }
    }
}
