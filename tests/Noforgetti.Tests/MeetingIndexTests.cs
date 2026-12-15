using Noforgetti.History;

namespace Noforgetti.Tests;

public class MeetingIndexTests
{
    // Notes written before the rename say "source: meetingwave" (or "meeting-scribe"); they must
    // stay in the history, while notes from other tools in the same vault stay out.
    [Theory]
    [InlineData("noforgetti", true)]
    [InlineData("meetingwave", true)]
    [InlineData("meeting-scribe", true)]
    [InlineData("some-other-tool", false)]
    public void Keeps_notes_written_under_the_former_names(string source, bool listed)
    {
        var note = $"---\r\ntype: meeting\r\ntitle: \"Weekly\"\r\ndate: 2026-12-14\r\nstart: 10:00\r\nsource: {source}\r\n---\r\n\r\n# Weekly\r\n";

        var entry = MeetingIndex.Parse(@"C:\vault\Meetings\2026-12\2026-12-14 1000 Weekly.md", note, @"C:\recordings");

        Assert.Equal(listed, entry is not null);
    }
}
