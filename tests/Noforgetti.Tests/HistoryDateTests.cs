using Noforgetti.UI;

namespace Noforgetti.Tests;

public class HistoryDateTests
{
    private static readonly DateTime Now = new(2026, 12, 14, 15, 0, 0);

    [Fact]
    public void Dates_are_short_and_relative()
    {
        Assert.Matches("^(Today|Heute), ", MeetingCard.When(new DateTime(2026, 12, 14, 9, 0, 0), Now));
        Assert.Matches("^(Yesterday|Gestern), ", MeetingCard.When(new DateTime(2026, 12, 13, 16, 0, 0), Now));

        // Earlier this year: weekday and day, no year. Older: with the year.
        Assert.DoesNotContain("2026", MeetingCard.When(new DateTime(2026, 3, 4, 10, 0, 0), Now));
        Assert.Contains("2025", MeetingCard.When(new DateTime(2025, 11, 4, 10, 0, 0), Now));
    }
}
