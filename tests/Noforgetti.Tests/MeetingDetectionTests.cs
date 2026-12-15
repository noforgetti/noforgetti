using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.Detection;
using Noforgetti.Infrastructure;

namespace Noforgetti.Tests;

public class MeetingDetectionTests
{
    private static readonly Regex Ignored = MeetingTitleResolver.BuildIgnoredPattern(null);

    [Theory]
    [InlineData("ms-teams", true)]
    [InlineData("Teams", true)]
    [InlineData("Zoom", true)]
    [InlineData("CiscoCollabHost", true)]
    [InlineData("atmgr", true)]
    [InlineData("3CXSoftphone", true)]
    [InlineData("WhatsApp.Root", true)]
    [InlineData("PhoneExperienceHost", true)]
    [InlineData("ZoomIt", false)]
    [InlineData("msedge", false)]
    public void Desktop_meeting_apps_are_recognised_by_exact_process_name(string process, bool expected)
    {
        Assert.Equal(expected, Regex.IsMatch(process, new DetectionConfig().ProcessNamePattern, RegexOptions.IgnoreCase));
    }

    [Theory]
    [InlineData("Weekly sync | Microsoft Teams - Google Chrome", true)]
    [InlineData("Meet - abc-defg-hij - Google Chrome", true)]
    [InlineData("Meet – Weekly sync und 2 weitere Seiten - Persönlich - Microsoft​ Edge", true)]
    [InlineData("Zoom - Mozilla Firefox", true)]
    [InlineData("Webex - Google Chrome", true)]
    [InlineData("Gmail - Inbox - Google Chrome", false)]
    [InlineData("Meeting notes for Monday - Google Docs - Google Chrome", false)]
    public void Browser_windows_count_as_a_meeting_only_with_a_meeting_title(string title, bool expected)
    {
        var meeting = new Regex(new DetectionConfig().BrowserMeetingTitlePattern, RegexOptions.IgnoreCase);
        Assert.Equal(expected, meeting.IsMatch(MeetingTitleResolver.StripBrowserSuffix(title)));
    }

    [Theory]
    [InlineData("Weekly sync | Microsoft Teams - Google Chrome", "Weekly sync")]
    [InlineData("(2) Kundentermin Müller | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft​ Edge", "Kundentermin Müller")]
    [InlineData("Meet - abc-defg-hij - Google Chrome", "abc-defg-hij")]
    [InlineData("Meet – Projekt - Phase 2 - Google Chrome", "Projekt - Phase 2")]
    [InlineData("Zoom - Mozilla Firefox", null)]
    public void Browser_titles_are_cleaned_to_the_meeting_name(string title, string? expected)
    {
        Assert.Equal(expected, MeetingTitleResolver.CleanBrowserTitle(title, Ignored));
    }

    [Theory]
    [InlineData("Besprechung beitreten | Weekly Vertrieb | Microsoft Teams", "Weekly Vertrieb")]
    [InlineData("Meeting join | Weekly sync | Microsoft Teams", "Weekly sync")]
    [InlineData("Besprechung beitreten | Microsoft Teams", null)]
    [InlineData("Kalender | Microsoft Teams", null)]
    public void German_and_English_Teams_screens_are_not_taken_for_the_meeting_title(string caption, string? expected)
    {
        Assert.Equal(expected, MeetingTitleResolver.Clean(caption, Ignored));
    }

    [Theory]
    [InlineData("Zoom", "Zoom-Meeting", "Zoom-Meeting")]
    [InlineData("CiscoCollabHost", "Webex-Meeting", "Webex-Meeting")]
    [InlineData("ms-teams", "Teams Meeting", "Teams Meeting")]
    [InlineData("3CXSoftphone", "3CX call", "3CX-Anruf")]
    [InlineData("PhoneExperienceHost", "Phone Link call", "Phone Link-Anruf")]
    [InlineData(null, "Call", "Anruf")]
    public void Each_app_has_a_readable_fallback_title(string? process, string english, string german)
    {
        // The app speaks the language of Windows unless set otherwise, so either is right here.
        Assert.Equal(L.T(english, german), MeetingTitleResolver.FallbackFor(process));
    }
}
