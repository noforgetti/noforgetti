using Noforgetti.Infrastructure;

namespace Noforgetti.Tests;

public class FileNamesTests
{
    [Theory]
    [InlineData("Weekly sync", "Weekly sync")]
    [InlineData("Q3/Q4 review", "Q3 Q4 review")]
    [InlineData(@"a\b<c>d|e", "a b c d e")]
    [InlineData("x:*?\"y", "x y")] // a run of invalid characters collapses to one space
    [InlineData("tab\there", "tab here")] // control characters count as invalid
    [InlineData("  padded  ", "padded")]
    public void Replaces_invalid_characters_with_a_single_space(string input, string expected) =>
        Assert.Equal(expected, FileNames.Sanitize(input));

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("   ")]
    [InlineData("???")]
    [InlineData("...")]
    [InlineData(".. .")]
    [InlineData(". . .")]
    public void Falls_back_to_Untitled_when_nothing_usable_is_left(string? input) =>
        Assert.Equal("Untitled", FileNames.Sanitize(input!));

    [Theory]
    [InlineData("Notes.", "Notes")]
    [InlineData("Notes...", "Notes")]
    [InlineData("Plan .. .", "Plan")]
    [InlineData("v1.2 plan", "v1.2 plan")]
    public void Strips_trailing_dots_which_Windows_silently_drops(string input, string expected) =>
        Assert.Equal(expected, FileNames.Sanitize(input));

    [Fact]
    public void Caps_the_length_at_80_by_default()
    {
        var result = FileNames.Sanitize(new string('a', 200));

        Assert.Equal(new string('a', 80), result);
    }

    [Fact]
    public void Honours_a_custom_length_and_trims_a_space_left_at_the_cut()
    {
        // The 10-character cut lands just after the space.
        Assert.Equal("abcdefghi", FileNames.Sanitize("abcdefghi jklmnop", maxLength: 10));
    }
}
