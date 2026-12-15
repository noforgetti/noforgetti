using Noforgetti.Pipeline;

namespace Noforgetti.Tests;

public class MeetingPipelineTests
{
    [Fact]
    public void Parses_the_start_time_and_title_from_a_recording_stem()
    {
        Assert.True(MeetingPipeline.TryParseRecordingStem("2026-03-04_093015_Weekly sync", out var started, out var title));

        Assert.Equal(new DateTime(2026, 3, 4, 9, 30, 15), started);
        Assert.Equal(DateTimeKind.Local, started.Kind);
        Assert.Equal("Weekly sync", title);
    }

    [Fact]
    public void Keeps_underscores_and_spaces_inside_the_title()
    {
        Assert.True(MeetingPipeline.TryParseRecordingStem("2026-12-31_235959_Q3_budget review_final", out var started, out var title));

        Assert.Equal(new DateTime(2026, 12, 31, 23, 59, 59), started);
        Assert.Equal("Q3_budget review_final", title);
    }

    [Theory]
    [InlineData("Weekly sync")]
    [InlineData("2026-03-04_093015")]       // no title
    [InlineData("2026-03-04_093015_")]      // empty title
    [InlineData("2026-13-04_093015_Sync")]  // month 13
    [InlineData("2026-03-04-093015_Sync")]  // wrong separator
    [InlineData("04.03.2026_093015_Sync")]  // local date format
    public void Rejects_a_malformed_stem_and_uses_it_as_the_title(string stem)
    {
        Assert.False(MeetingPipeline.TryParseRecordingStem(stem, out _, out var title));
        Assert.Equal(stem, title);
    }
}
