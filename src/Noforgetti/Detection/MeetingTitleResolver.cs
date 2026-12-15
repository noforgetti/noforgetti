using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using Noforgetti.Infrastructure;

namespace Noforgetti.Detection;

/// <summary>Best-effort meeting title, read from the visible window captions of the meeting app or browser.</summary>
internal static partial class MeetingTitleResolver
{
    /// <summary>The title for a detected call, from the app that actually uses the microphone.</summary>
    public static string Resolve(CallSource source, Configuration.DetectionConfig config)
    {
        if (source.IsBrowser)
        {
            return BrowserMeetingTitles(config).Select(title => CleanBrowserTitle(title, BuildIgnoredPattern(config.IgnoredWindowTitlePattern))).FirstOrDefault(t => t is not null)
                ?? L.T("Online meeting", "Online-Meeting");
        }

        // A phone or chat app's window shows the app, not a meeting name: "3CX call" says more.
        if (Configuration.MeetingApps.ForProcess(source.ProcessName) is { Phone: true }) return FallbackFor(source.ProcessName);

        // Only the app holding the microphone: Teams open in the background must not name a Zoom call.
        var pattern = source.ProcessName is { } name ? $"^{Regex.Escape(name)}$" : config.ActiveProcessPattern();
        return Resolve(pattern, config.IgnoredWindowTitlePattern, FallbackFor(source.ProcessName));
    }

    /// <summary>"Teams call detected", "3CX call detected", or "Online meeting detected" for a browser.</summary>
    public static string DetectedCaption(CallSource source)
    {
        if (source.IsBrowser) return L.T("Online meeting detected", "Online-Meeting erkannt");
        return Configuration.MeetingApps.ForProcess(source.ProcessName) is { } app
            ? L.T($"{app.ShortName} call detected", $"{app.ShortName}-Call erkannt")
            : L.T("Call detected", "Call erkannt");
    }

    /// <summary>The title when no window names the call: "Teams Meeting", "Zoom-Meeting", "3CX call".</summary>
    internal static string FallbackFor(string? processName) => Configuration.MeetingApps.ForProcess(processName) switch
    {
        { Id: "Teams" } => "Teams Meeting",
        { Phone: true } app => L.T($"{app.ShortName} call", $"{app.ShortName}-Anruf"),
        { } app => $"{app.ShortName}-Meeting",
        null => L.T("Call", "Anruf"),
    };

    /// <summary>True when a browser window looks like a meeting (Teams, Meet, Zoom or Webex on the web).</summary>
    public static bool BrowserShowsMeeting(Configuration.DetectionConfig config)
    {
        try
        {
            return BrowserMeetingTitles(config).Any();
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not read browser windows: {ex.Message}");
            return false;
        }
    }

    private static IEnumerable<string> BrowserMeetingTitles(Configuration.DetectionConfig config)
    {
        var meeting = new Regex(config.ActiveBrowserTitlePattern(), RegexOptions.IgnoreCase);
        var pids = CollectProcessIds(new Regex(config.BrowserProcessPattern, RegexOptions.IgnoreCase));
        return pids.Count == 0 ? [] : EnumerateWindowTitles(pids).Where(title => meeting.IsMatch(StripBrowserSuffix(title)));
    }

    /// <summary>"Weekly sync | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft Edge" becomes "Weekly sync".</summary>
    internal static string? CleanBrowserTitle(string title, Regex ignored)
    {
        var page = StripBrowserSuffix(title);
        page = MeetPrefix().Replace(page, "").Trim();   // "Meet - abc-defg-hij" or "Meet – Weekly sync"
        return Clean(page, ignored);
    }

    internal static string StripBrowserSuffix(string title)
    {
        var page = BrowserSuffix().Replace(title, "");
        return MorePages().Replace(page, "").Trim();
    }

    // Edge adds the profile name ("- Persönlich - Microsoft Edge"); other browsers only their own name.
    [GeneratedRegex(@"(\s+[-–—]\s+[^-–—]+)?\s+[-–—]\s+Microsoft\W*Edge\s*$|\s+[-–—]\s+(Google Chrome|Mozilla Firefox|Firefox|Brave|Opera|Vivaldi|Arc)\s*$", RegexOptions.IgnoreCase)]
    private static partial Regex BrowserSuffix();

    [GeneratedRegex(@"\s+(and|und)\s+\d+\s+(more|weitere)\s+(pages?|Seiten?|tabs?|Tabs?)\s*$", RegexOptions.IgnoreCase)]
    private static partial Regex MorePages();

    [GeneratedRegex(@"^Meet\s*[-–—]\s*", RegexOptions.IgnoreCase)]
    private static partial Regex MeetPrefix();

    public static string Resolve(
        string processNamePattern,
        string? ignoredTitlePattern = null,
        string fallback = "Teams Meeting")
    {
        try
        {
            var pattern = new Regex(processNamePattern, RegexOptions.IgnoreCase);
            var ignored = BuildIgnoredPattern(ignoredTitlePattern);
            var pids = CollectProcessIds(pattern);

            if (pids.Count == 0) return fallback;

            var candidates = EnumerateWindowTitles(pids);
            foreach (var title in candidates)
            {
                var cleaned = Clean(title, ignored);
                if (cleaned is not null) return cleaned;
            }
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not resolve meeting title: {ex.Message}");
        }

        return fallback;
    }

    private static HashSet<int> CollectProcessIds(Regex pattern)
    {
        var pids = new HashSet<int>();

        foreach (var process in Process.GetProcesses())
        {
            using (process)
            {
                try
                {
                    if (pattern.IsMatch(process.ProcessName)) pids.Add(process.Id);
                }
                catch
                {
                    // The process exited while we were enumerating.
                }
            }
        }

        return pids;
    }

    internal static Regex BuildIgnoredPattern(string? pattern)
    {
        if (string.IsNullOrWhiteSpace(pattern)) return DefaultIgnoredSegment();

        try
        {
            return new Regex(pattern, RegexOptions.IgnoreCase);
        }
        catch (ArgumentException ex)
        {
            Log.Warn($"Invalid Detection.IgnoredWindowTitlePattern ('{pattern}'): {ex.Message}");
            return DefaultIgnoredSegment();
        }
    }

    /// <summary>
    /// Teams captions are pipe-delimited and most-specific first: "Weekly sync | Microsoft Teams".
    /// While a call is being joined the caption gains a stage prefix — "Meeting join | Weekly sync |
    /// Microsoft Teams" — so the real title is whichever segment is not boilerplate, not segment zero.
    /// </summary>
    internal static string? Clean(string title, Regex ignored)
    {
        if (string.IsNullOrWhiteSpace(title)) return null;

        foreach (var part in title.Split('|'))
        {
            // Strip Teams' unread-count and notification prefixes, e.g. "(3) Weekly sync".
            var name = UnreadPrefix().Replace(part.Trim(), "").Trim();

            if (name.Length == 0) continue;
            if (ignored.IsMatch(name)) continue;

            return name;
        }

        return null;
    }

    [GeneratedRegex(
        @"^(?:Meeting join|Meeting|Meeting now|Join meeting|Pre-join|Calling|Microsoft Teams|Teams|Teams classic|Chat|Calendar|Activity|Calls|Files|Apps|Home|Communities|Notifications|Search|More|Zoom|Zoom Meeting|Zoom Workplace|Webex|Webex Meetings|Google Meet|Meet|Besprechung beitreten|Besprechung|Jetzt besprechen|An Besprechung teilnehmen|Anruf|Anrufe|Kalender|Aktivität|Dateien|Start|Benachrichtigungen|Suchen|Mehr|Teams \(klassisch\))$",
        RegexOptions.IgnoreCase)]
    private static partial Regex DefaultIgnoredSegment();

    private static List<string> EnumerateWindowTitles(HashSet<int> processIds)
    {
        var titles = new List<string>();

        EnumWindows((hWnd, _unused) =>
        {
            if (!IsWindowVisible(hWnd)) return true;

            GetWindowThreadProcessId(hWnd, out var pid);
            if (!processIds.Contains((int)pid)) return true;

            var length = GetWindowTextLength(hWnd);
            if (length == 0) return true;

            var buffer = new StringBuilder(length + 1);
            GetWindowText(hWnd, buffer, buffer.Capacity);
            titles.Add(buffer.ToString());
            return true;
        }, IntPtr.Zero);

        return titles;
    }

    [GeneratedRegex(@"^\(\d+\)\s*")]
    private static partial Regex UnreadPrefix();

    private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool IsWindowVisible(IntPtr hWnd);

    [LibraryImport("user32.dll")]
    private static partial uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    [LibraryImport("user32.dll", EntryPoint = "GetWindowTextLengthW")]
    private static partial int GetWindowTextLength(IntPtr hWnd);

    [DllImport("user32.dll", EntryPoint = "GetWindowTextW", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
}
