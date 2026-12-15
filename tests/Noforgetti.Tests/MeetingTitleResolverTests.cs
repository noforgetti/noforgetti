using Noforgetti.Detection;

namespace Noforgetti.Tests;

public class MeetingTitleResolverTests
{
    private static string? Clean(string caption, string? ignoredPattern = null) =>
        MeetingTitleResolver.Clean(caption, MeetingTitleResolver.BuildIgnoredPattern(ignoredPattern));

    [Theory]
    [InlineData("Weekly sync | Microsoft Teams", "Weekly sync")]
    [InlineData("Meeting join | Weekly sync | Microsoft Teams", "Weekly sync")]
    [InlineData("(3) Weekly sync | Microsoft Teams", "Weekly sync")]
    [InlineData("(3) Chat | Budget review | Microsoft Teams", "Budget review")]
    [InlineData("  Weekly sync  |Microsoft Teams", "Weekly sync")]
    public void Picks_the_first_segment_that_is_not_Teams_boilerplate(string caption, string expected) =>
        Assert.Equal(expected, Clean(caption));

    [Theory]
    [InlineData("(3) Chat | Microsoft Teams")]
    [InlineData("Calendar | Microsoft Teams")]
    [InlineData("Microsoft Teams")]
    [InlineData(" | ")]
    [InlineData("")]
    public void Returns_null_when_the_caption_has_no_meeting_title(string caption) =>
        Assert.Null(Clean(caption));

    [Fact]
    public void A_custom_ignore_pattern_replaces_the_built_in_list()
    {
        Assert.Equal("Standup", Clean("Daily | Standup | Microsoft Teams", "^(Daily|Microsoft Teams)$"));

        // The built-in list no longer applies, so "Chat" now counts as a title.
        Assert.Equal("Chat", Clean("Chat | Standup", "^Daily$"));
    }

    [Fact]
    public void An_invalid_custom_pattern_falls_back_to_the_built_in_list()
    {
        Assert.Equal("Weekly sync", Clean("Meeting join | Weekly sync | Microsoft Teams", "(unclosed"));
    }
}
