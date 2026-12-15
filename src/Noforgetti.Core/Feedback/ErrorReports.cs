using System.Text.Json;
using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Sentry;

namespace Noforgetti.Feedback;

/// <summary>A program error, already cleaned of names, titles and personal paths.</summary>
internal sealed record ErrorReport(string Where, string Type, string Message, string Stack, string Version, DateTime Time, bool Fatal);

/// <summary>
/// Error reports the user decides to send, so a bug can be found and fixed from its stack trace and
/// the log. Nothing is sent without a click: an error is cleaned and kept in one file, the app asks
/// ("Send an error report?") right away, or at the next start when the app crashed. Sending reuses
/// the feedback channel and its rules (<see cref="FeedbackService.DeliverAsync"/>).
/// </summary>
internal static partial class ErrorReports
{
    private static readonly object Gate = new();
    private static readonly HashSet<string> AskedThisSession = [];

    /// <summary>Raised (on any thread) when a non-fatal error is ready to be offered; at most once per kind of error and session.</summary>
    public static event Action<ErrorReport>? Offered;

    internal static string PendingFile => Path.Combine(Paths.AppDataDir, "error-report.json");

    /// <summary>
    /// Keeps an error to offer. Fatal ones (the app is about to end) are only stored, and the next
    /// start asks; others are offered now. Never throws: this runs inside exception handlers.
    /// </summary>
    public static void Record(Exception? exception, string where, bool fatal = false)
    {
        if (exception is null) return;
        try
        {
            var root = exception is AggregateException { InnerExceptions.Count: 1 } aggregate ? aggregate.InnerExceptions[0] : exception;
            var version = typeof(ErrorReports).Assembly.GetName().Version is { } v ? $"{v.Major}.{v.Minor}.{v.Build}" : "";
            var report = new ErrorReport(where, root.GetType().FullName ?? root.GetType().Name, Scrub(root.Message), ScrubStack(root.ToString()), version, DateTime.Now, fatal);

            bool offer;
            lock (Gate)
            {
                Directory.CreateDirectory(Paths.AppDataDir);
                File.WriteAllText(PendingFile, JsonSerializer.Serialize(report));
                offer = !fatal && AskedThisSession.Add($"{where}|{report.Type}");
            }

            if (offer) Offered?.Invoke(report);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            // An error report is a nice-to-have; failing to keep one must never add a second error.
        }
    }

    /// <summary>The kept report (from a crash, or one not answered yet), if any.</summary>
    public static ErrorReport? Pending
    {
        get
        {
            try
            {
                lock (Gate) return File.Exists(PendingFile) ? JsonSerializer.Deserialize<ErrorReport>(File.ReadAllText(PendingFile)) : null;
            }
            catch (Exception ex) when (ex is IOException or JsonException or UnauthorizedAccessException)
            {
                return null;
            }
        }
    }

    public static void Discard()
    {
        lock (Gate)
        {
            try { File.Delete(PendingFile); } catch (IOException) { } catch (UnauthorizedAccessException) { }
        }
    }

    /// <summary>Sends the report with the cleaned log tail. Returns null on success, otherwise a message for the user.</summary>
    public static async Task<string?> SendAsync(ErrorReport report, AppConfig config)
    {
        var facts = FeedbackService.Facts(config, report.Version.Length > 0 ? report.Version : "unknown");
        var attachment = Path.Combine(Path.GetTempPath(), "noforgetti-error-report.txt");
        try
        {
            var log = FeedbackService.LogExcerpt() is { } excerpt ? File.ReadAllText(excerpt) : "";
            await File.WriteAllTextAsync(attachment, $"{report.Type}: {report.Message}\n\n{report.Stack}\n\n--- Log (cleaned) ---\n{Scrub(log)}");

            var error = await FeedbackService.DeliverAsync(facts, "error", attachment, () =>
            {
                var sentryEvent = new SentryEvent
                {
                    Message = new SentryMessage { Formatted = $"{report.Type}: {report.Message}" },
                    Level = report.Fatal ? SentryLevel.Fatal : SentryLevel.Error,
                };
                sentryEvent.SetTag("where", report.Where);
                sentryEvent.Contexts["error"] = new { report.Where, report.Type, report.Message, report.Stack, report.Fatal, time = report.Time.ToString("O") };
                SentrySdk.CaptureEvent(sentryEvent);
            });

            if (error is null)
            {
                Log.Info($"Error report sent ({report.Where}, {report.Type}).");
                Discard();
            }

            return error;
        }
        finally
        {
            try { File.Delete(attachment); } catch (IOException) { } catch (UnauthorizedAccessException) { }
        }
    }

    /// <summary>The GitHub bug form with the cleaned error, for builds without the feedback service.</summary>
    public static string BugFormUrl(ErrorReport report, AppConfig config)
    {
        var firstFrames = string.Join('\n', report.Stack.Split('\n').Take(12));
        return FeedbackService.BugFormUrl($"Error report ({report.Where}):\n{report.Type}: {report.Message}\n\n{firstFrames}", FeedbackService.Facts(config, report.Version));
    }

    // ---- Cleaning ------------------------------------------------------------------------------

    /// <summary>
    /// Removes what could identify a person from a message or log: the user profile folder, user and
    /// computer name, email addresses, anything in single quotes (Noforgetti logs meeting titles that
    /// way) and the file names in paths.
    /// </summary>
    internal static string Scrub(string text)
    {
        if (string.IsNullOrEmpty(text)) return text;
        text = Quoted().Replace(Profile(text), "'…'");
        text = Paths_().Replace(text, m => ShortPath(m.Value));
        return Names(text);
    }

    /// <summary>Stack traces keep their method names and source files (needed to fix the bug); only personal parts go.</summary>
    internal static string ScrubStack(string text)
    {
        if (string.IsNullOrEmpty(text)) return text;
        return Names(Paths_().Replace(Profile(text), m => ShortPath(m.Value)));
    }

    private static string Profile(string text)
    {
        var profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        return profile.Length > 3 ? text.Replace(profile, "%USERPROFILE%", StringComparison.OrdinalIgnoreCase) : text;
    }

    /// <summary>After the paths, so the placeholders do not cut a path in two.</summary>
    private static string Names(string text)
    {
        if (Environment.UserName.Length > 2) text = Regex.Replace(text, Regex.Escape(Environment.UserName), "<user>", RegexOptions.IgnoreCase);
        if (Environment.MachineName.Length > 2) text = Regex.Replace(text, Regex.Escape(Environment.MachineName), "<pc>", RegexOptions.IgnoreCase);
        return Email().Replace(text, "<email>");
    }

    /// <summary>Keeps the root and a source file's name; any other file name becomes "…" plus its extension.</summary>
    private static string ShortPath(string path)
    {
        var slash = path.LastIndexOf('\\');
        var root = path.StartsWith("%USERPROFILE%", StringComparison.Ordinal) ? "%USERPROFILE%" : path[..Math.Min(2, path.Length)];
        var name = slash >= 0 ? path[(slash + 1)..] : path;
        if (name.EndsWith(".cs", StringComparison.OrdinalIgnoreCase)) return $"{root}\\…\\{name}";
        var dot = name.LastIndexOf('.');
        return dot > 0 && name.Length - dot <= 6 ? $"{root}\\…\\…{name[dot..]}" : $"{root}\\…";
    }

    [GeneratedRegex(@"'[^'\r\n]{1,300}'")]
    private static partial Regex Quoted();

    // A Windows path: a file up to its extension (spaces allowed, as in meeting file names), or else
    // a folder up to the next space. One pass, so a shortened path is not shortened again.
    [GeneratedRegex(@"(%USERPROFILE%|[A-Za-z]:)\\(?:[^\r\n'""<>|]*?\.[A-Za-z0-9]{1,6}(?=$|[\s,;:)'""\]])|[^\s'""<>|]*)")]
    private static partial Regex Paths_();

    [GeneratedRegex(@"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")]
    private static partial Regex Email();
}
