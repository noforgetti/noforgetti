using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Notes;
using Noforgetti.Recording;
using Noforgetti.Transcription;

namespace Noforgetti.Tests;

public sealed class NoteWriterTests : IDisposable
{
    private static readonly DateTimeOffset Start = new(2026, 3, 4, 14, 30, 0, TimeSpan.FromHours(1));
    private static readonly string NL = Environment.NewLine;

    private readonly string _vault = Directory.CreateTempSubdirectory("noforgetti-vault-").FullName;
    private readonly AppConfig _config = new();

    public NoteWriterTests() => _config.Vault.Root = _vault;

    public void Dispose() => Directory.Delete(_vault, recursive: true);

    private string Me => _config.Transcription.SelfSpeakerLabel;
    private string Them => _config.Transcription.OthersSpeakerLabel;

    private static RecordingResult Meeting(string title = "Weekly sync") =>
        new(title, Start, Start.AddMinutes(45), "2026-03-04_143000_Weekly sync_system.m4a", "2026-03-04_143000_Weekly sync_mic.m4a");

    private static TranscriptSegment Line(string speaker, double start, double end, string text) =>
        new(speaker, TimeSpan.FromSeconds(start), TimeSpan.FromSeconds(end), text);

    [Fact]
    public void Segments_of_one_call_share_a_note_and_separate_calls_do_not()
    {
        var writer = new NoteWriter(_config);
        var first = writer.Write(Meeting(), [Line(Them, 0, 3, "Part one.")]);

        // Same call continued after a headset change: same meeting start, later segment start.
        var continued = new RecordingResult("Weekly sync", Start.AddMinutes(46), Start.AddMinutes(60), null, null) { MeetingStartedAt = Start };
        Assert.Equal(first, writer.Write(continued, [Line(Them, 0, 3, "Part two.")]));

        // A new call with the same title later that day gets its own note.
        var later = new RecordingResult("Weekly sync", Start.AddHours(3), Start.AddHours(4), null, null);
        Assert.NotEqual(first, writer.Write(later, [Line(Them, 0, 3, "Another call.")]));
    }
    [Fact]
    public void Writes_a_new_note_with_frontmatter_at_the_templated_path()
    {
        var path = new NoteWriter(_config).Write(Meeting(), [Line(Them, 0, 3, "Hello everyone.")]);

        Assert.Equal(Path.Combine(_vault, "Meetings", "2026-03", "2026-03-04 1430 Weekly sync.md"), path);

        var text = File.ReadAllText(path);
        Assert.StartsWith($"---{NL}type: meeting{NL}title: \"Weekly sync\"{NL}date: 2026-03-04{NL}start: 14:30{NL}end: 15:15{NL}", text);
        Assert.Contains($"duration: 45m{NL}", text);
        Assert.DoesNotContain("audio:", text); // KeepAudioFiles is off by default
        Assert.Contains($"{NL}# Weekly sync{NL}", text);
        Assert.Contains(L.T("## Transcript", "## Transkript"), text);
        Assert.Contains($"**[00:00:00] {Them}:** Hello everyone.", text);
    }

    [Fact]
    public void Lists_the_audio_files_in_the_frontmatter_when_audio_is_kept()
    {
        _config.Recording.KeepAudioFiles = true;

        var text = File.ReadAllText(new NoteWriter(_config).Write(Meeting(), []));

        Assert.Contains(
            $"audio:{NL}  - \"2026-03-04_143000_Weekly sync_system.m4a\"{NL}  - \"2026-03-04_143000_Weekly sync_mic.m4a\"{NL}",
            text);
    }

    [Fact]
    public void Appends_a_section_for_the_next_segment_of_the_same_call()
    {
        var writer = new NoteWriter(_config);
        var first = writer.Write(Meeting(), [Line(Them, 0, 3, "First call.")]);
        var original = File.ReadAllText(first);

        var later = Meeting() with { StartedAt = Start.AddHours(2), EndedAt = Start.AddHours(2).AddMinutes(10), MeetingStartedAt = Start };
        var second = writer.Write(later, [Line(Them, 0, 3, "Second call.")]);

        Assert.Equal(first, second);
        var text = File.ReadAllText(second);
        Assert.StartsWith(original, text);

        var appended = text[original.Length..];
        Assert.Contains("## 16:30 — Weekly sync", appended);
        Assert.Contains("Second call.", appended);
        Assert.DoesNotContain("type: meeting", appended);
    }

    [Fact]
    public void Writes_a_numbered_note_instead_of_appending_when_appending_is_off()
    {
        _config.Vault.AppendToExistingNote = false;
        var writer = new NoteWriter(_config);

        var first = writer.Write(Meeting(), []);
        var second = writer.Write(Meeting(), []);

        Assert.Equal(Path.Combine(Path.GetDirectoryName(first)!, "2026-03-04 1430 Weekly sync (2).md"), second);
        Assert.True(File.Exists(first));
    }

    [Theory]
    [InlineData(@"..\..\escape.md")]
    [InlineData(@"Meetings\..\..\..\escape.md")]
    [InlineData(@"C:\Windows\escape.md")]
    [InlineData(@"\\server\share\escape.md")]
    [InlineData("/etc/escape.md")]
    public void Confines_traversal_and_absolute_templates_to_the_vault(string template)
    {
        _config.Vault.NotePathTemplate = template;

        var path = new NoteWriter(_config).Write(Meeting(), []);

        Assert.StartsWith(_vault + Path.DirectorySeparatorChar, path, StringComparison.OrdinalIgnoreCase);
        Assert.True(File.Exists(path));
    }

    [Fact]
    public void Merges_consecutive_lines_from_one_speaker_within_the_merge_gap()
    {
        _config.Transcription.MergeGapSeconds = 4;

        // Tracks arrive one after the other; the note interleaves them by time.
        var segments = new[]
        {
            Line(Me, 40, 42, "Yes, sorry."),
            Line(Them, 0, 2, "Hello."),
            Line(Them, 3, 5, "How are you?"),    // 1 s after the previous line: same paragraph
            Line(Them, 30, 32, "Anyone there?"), // 25 s later: new paragraph
        };

        var text = File.ReadAllText(new NoteWriter(_config).Write(Meeting(), segments));

        var paragraphs = text.Split(NL).Where(line => line.StartsWith("**[")).ToArray();
        Assert.Equal(
            [
                $"**[00:00:00] {Them}:** Hello. How are you?",
                $"**[00:00:30] {Them}:** Anyone there?",
                $"**[00:00:40] {Me}:** Yes, sorry.",
            ],
            paragraphs);
    }
}
