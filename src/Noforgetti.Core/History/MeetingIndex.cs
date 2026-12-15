using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.History;

/// <summary>One recording inside a meeting note (a note gains a section per recording of the same call).</summary>
internal sealed record MeetingSegment(DateTime Start, TimeSpan Duration, IReadOnlyList<string> AudioFiles);

/// <summary>A meeting note as the history list shows it.</summary>
internal sealed record MeetingEntry(
    string NotePath,
    string Title,
    DateTime Start,
    TimeSpan Duration,
    IReadOnlyList<MeetingSegment> Segments,
    string Excerpt,
    string Model,
    bool HasSummary)
{
    public bool HasAudio => Segments.Any(s => s.AudioFiles.Count > 0);
}

/// <summary>
/// Builds the history from the notes Noforgetti wrote. The notes are the single source of truth:
/// there is no database to drift out of sync when people move, edit or delete files.
/// </summary>
internal static partial class MeetingIndex
{
    private const int ReadLimit = 256 * 1024;

    public static List<MeetingEntry> Load(AppConfig config)
    {
        var entries = new List<MeetingEntry>();
        var root = NotesRoot(config);
        if (root is null || !Directory.Exists(root)) return entries;

        var recordings = string.IsNullOrWhiteSpace(config.Recording.OutputDirectory)
            ? Paths.DefaultRecordingsDir
            : config.Recording.OutputDirectory;

        foreach (var path in Directory.EnumerateFiles(root, "*.md", SearchOption.AllDirectories))
        {
            try
            {
                var entry = Parse(path, ReadHead(path), recordings);
                if (entry is not null) entries.Add(entry);
            }
            catch (Exception ex)
            {
                Log.Warn($"History: could not read '{path}': {ex.Message}");
            }
        }

        return [.. entries.OrderByDescending(e => e.Start)];
    }

    /// <summary>The folder notes go to: the fixed part of the note path template, so a large vault is not scanned whole.</summary>
    internal static string? NotesRoot(AppConfig config)
    {
        if (string.IsNullOrWhiteSpace(config.Vault.Root)) return null;

        var fixedSegments = config.Vault.NotePathTemplate
            .Split(['\\', '/'], StringSplitOptions.RemoveEmptyEntries)
            .TakeWhile(segment => !segment.Contains('{') && !segment.EndsWith(".md", StringComparison.OrdinalIgnoreCase));
        return Path.Combine([config.Vault.Root, .. fixedSegments]);
    }

    internal static MeetingEntry? Parse(string path, string text, string recordingsDirectory)
    {
        var front = FrontMatter().Match(text);
        if (!front.Success) return null;

        var yaml = front.Groups["body"].Value;
        var source = Value(yaml, "source");
        // Notes written under the app's former names (MeetingWave, MeetingScribe) stay in the history.
        if (source is not ("noforgetti" or "meetingwave" or "meeting-scribe")) return null;

        var title = Value(yaml, "title") ?? Path.GetFileNameWithoutExtension(path);
        var frontAudio = AudioList(yaml);

        var segments = new List<MeetingSegment>();
        var model = "";
        foreach (Match info in InfoLine().Matches(text))
        {
            if (!DateTime.TryParseExact(info.Groups["start"].Value, "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.None, out var start)) continue;

            var end = TimeSpan.TryParse(info.Groups["end"].Value, CultureInfo.InvariantCulture, out var e) ? e : start.TimeOfDay;
            var duration = end >= start.TimeOfDay ? end - start.TimeOfDay : end + TimeSpan.FromDays(1) - start.TimeOfDay;
            if (info.Groups["model"].Success && model.Length == 0) model = info.Groups["model"].Value;

            var audio = FindAudio(recordingsDirectory, start, title);
            if (audio.Count == 0 && segments.Count == 0) audio = [.. frontAudio.Where(File.Exists)];
            segments.Add(new MeetingSegment(start, duration, audio));
        }

        if (segments.Count == 0)
        {
            // Not a Noforgetti layout we understand; still list it from the frontmatter.
            if (!DateTime.TryParseExact($"{Value(yaml, "date")} {Value(yaml, "start")}", "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.None, out var start)) return null;
            segments.Add(new MeetingSegment(start, TimeSpan.Zero, [.. frontAudio.Where(File.Exists)]));
        }

        return new MeetingEntry(
            path,
            title,
            segments[0].Start,
            TimeSpan.FromTicks(segments.Sum(s => s.Duration.Ticks)),
            segments,
            Excerpt(text),
            model,
            SummaryHeading().IsMatch(text));
    }

    /// <summary>The whole spoken text of a note, speaker by speaker, for copying.</summary>
    public static string TranscriptText(string notePath)
    {
        var builder = new StringBuilder();
        foreach (Match line in SpeakerLine().Matches(File.ReadAllText(notePath)))
        {
            builder.Append(line.Groups["speaker"].Value).Append(": ").AppendLine(line.Groups["text"].Value.Trim());
        }

        return builder.ToString();
    }

    private static string Excerpt(string text)
    {
        var builder = new StringBuilder();
        foreach (Match line in SpeakerLine().Matches(text))
        {
            if (builder.Length > 0) builder.Append("  ");
            builder.Append(line.Groups["speaker"].Value).Append(": ").Append(line.Groups["text"].Value.Trim());
            if (builder.Length > 260) break;
        }

        var excerpt = builder.ToString();
        return excerpt.Length > 260 ? excerpt[..257].TrimEnd() + "…" : excerpt;
    }

    /// <summary>Audio files named like MeetingRecorder writes them: yyyy-MM-dd_HHmmss_&lt;title&gt;_(system|mic).*</summary>
    private static List<string> FindAudio(string directory, DateTime start, string title)
    {
        if (!Directory.Exists(directory)) return [];

        var prefix = $"{start:yyyy-MM-dd}_{start:HHmm}";
        var suffix = "_" + FileNames.Sanitize(title) + "_";
        return [.. Directory.EnumerateFiles(directory, prefix + "*")
            .Where(file => Path.GetFileName(file).Contains(suffix, StringComparison.OrdinalIgnoreCase))
            .Where(file => file.EndsWith(".m4a", StringComparison.OrdinalIgnoreCase) || file.EndsWith(".wav", StringComparison.OrdinalIgnoreCase))
            .OrderBy(file => file, StringComparer.OrdinalIgnoreCase)];
    }

    private static string ReadHead(string path)
    {
        using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        using var reader = new StreamReader(stream, Encoding.UTF8);
        var buffer = new char[ReadLimit];
        var read = reader.ReadBlock(buffer, 0, buffer.Length);
        return new string(buffer, 0, read);
    }

    private static string? Value(string yaml, string key)
    {
        var match = Regex.Match(yaml, $@"(?m)^{Regex.Escape(key)}:[ \t]*(?<v>.*?)\s*$");
        return match.Success ? Unquote(match.Groups["v"].Value) : null;
    }

    private static List<string> AudioList(string yaml)
    {
        var block = Regex.Match(yaml, @"(?ms)^audio:\s*\r?\n(?<items>(?:[ \t]+-[^\r\n]*\r?\n?)+)");
        if (!block.Success) return [];

        return [.. block.Groups["items"].Value
            .Split('\n', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Select(item => Unquote(item.TrimStart('-').Trim()))];
    }

    private static string Unquote(string value) =>
        value.Length >= 2 && value[0] == '"' && value[^1] == '"'
            ? value[1..^1].Replace("\\\"", "\"").Replace("\\\\", "\\")
            : value;

    [GeneratedRegex(@"\A---\r?\n(?<body>.*?)\r?\n---\r?\n", RegexOptions.Singleline)]
    private static partial Regex FrontMatter();

    [GeneratedRegex(@"(?m)^> \[!info\] (?:Recorded|Aufgenommen) (?<start>\d{4}-\d{2}-\d{2} \d{2}:\d{2})[–-](?<end>\d{2}:\d{2})(?:[^`\r\n]*`(?<model>[^`]+)`)?")]
    private static partial Regex InfoLine();

    [GeneratedRegex(@"(?m)^\*\*(?:\[[^\]]*\] )?(?<speaker>[^:*]+):\*\*\s*(?<text>.+)$")]
    private static partial Regex SpeakerLine();

    [GeneratedRegex(@"(?m)^## (?:Zusammenfassung|Summary)\s*$")]
    private static partial Regex SummaryHeading();
}
