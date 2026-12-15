using System.Text.RegularExpressions;
using Noforgetti.Configuration;

namespace Noforgetti.Tests;

public sealed class MeetingAppsTests
{
    [Fact]
    public void With_every_app_on_the_patterns_are_the_defaults()
    {
        var config = new DetectionConfig();
        Assert.Equal(DetectionConfig.DefaultProcessNamePattern, config.ActiveProcessPattern());
        Assert.Equal(DetectionConfig.DefaultBrowserMeetingTitlePattern, config.ActiveBrowserTitlePattern());
    }

    [Fact]
    public void A_switched_off_app_is_neither_watched_as_app_nor_in_the_browser()
    {
        var config = new DetectionConfig { DisabledApps = ["Zoom"] };

        Assert.DoesNotMatch(new Regex(config.ActiveProcessPattern()), "Zoom");
        Assert.Matches(new Regex(config.ActiveProcessPattern()), "ms-teams");
        Assert.DoesNotMatch(new Regex(config.ActiveBrowserTitlePattern(), RegexOptions.IgnoreCase), "Zoom Meeting - Google Chrome");
        Assert.Matches(new Regex(config.ActiveBrowserTitlePattern(), RegexOptions.IgnoreCase), "Meet – Weekly - Google Chrome");
    }

    [Fact]
    public void With_every_app_off_nothing_matches_and_hand_made_patterns_stay()
    {
        var off = new DetectionConfig { DisabledApps = [.. MeetingApps.All.Select(a => a.Id)] };
        Assert.Equal(MeetingApps.Nothing, off.ActiveProcessPattern());
        Assert.Equal(MeetingApps.Nothing, off.ActiveBrowserTitlePattern());

        var custom = new DetectionConfig { ProcessNamePattern = "^(Slack)$", DisabledApps = ["Teams"] };
        Assert.Equal("^(Slack)$", custom.ActiveProcessPattern());
    }

    [Theory]
    [InlineData("ms-teams", "Teams")]
    [InlineData("Zoom", "Zoom")]
    [InlineData("CiscoCollabHost", "Webex")]
    [InlineData("3CXSoftphone", "3CX")]
    [InlineData("PhoneExperienceHost", "PhoneLink")]
    [InlineData("WhatsApp.Root", "WhatsApp")]
    [InlineData("slack", "Slack")]
    [InlineData("SwyxIt!", "Swyx")]
    [InlineData("ZoomIt", null)]
    [InlineData("msedge", null)]
    public void A_process_is_traced_to_its_app(string process, string? expected) =>
        Assert.Equal(expected, MeetingApps.ForProcess(process)?.Id);

    [Theory]
    // Store apps, as Windows keys their microphone markers (names read from real installs).
    [InlineData("MSTeams_8wekyb3d8bbwe", "Teams")]
    [InlineData("3CXDMCC.3CX_bhm4yemhnd70e", "3CX")]
    [InlineData("Microsoft.YourPhone_8wekyb3d8bbwe", "PhoneLink")]
    [InlineData("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", "WhatsApp")]
    [InlineData("91750D7E.Slack_8she8kybcnzg4", "Slack")]
    [InlineData("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", null)]
    [InlineData("Microsoft.WindowsCamera_8wekyb3d8bbwe", null)]
    public void A_store_package_is_traced_to_its_app(string packageFamilyName, string? expected) =>
        Assert.Equal(expected, MeetingApps.ForPackage(packageFamilyName)?.Id);

    [Fact]
    public void Every_app_has_its_own_id_and_a_way_to_be_found()
    {
        Assert.Equal(MeetingApps.All.Count, MeetingApps.All.Select(a => a.Id).Distinct(StringComparer.OrdinalIgnoreCase).Count());
        Assert.All(MeetingApps.All, app => Assert.True(app.Processes is not null || app.BrowserTitle is not null, app.Id));
    }

    [Theory]
    [InlineData(DetectionConfig.LegacyProcessNamePattern)]
    [InlineData(DetectionConfig.PreviousProcessNamePattern)]
    public void An_untouched_install_moves_to_the_new_apps(string saved)
    {
        var detection = new DetectionConfig { ProcessNamePattern = saved, BrowserMeetingTitlePattern = DetectionConfig.PreviousBrowserMeetingTitlePattern };
        ConfigStore.UpdateDetectionDefaults(detection);

        Assert.Equal(DetectionConfig.DefaultProcessNamePattern, detection.ProcessNamePattern);
        Assert.Equal(DetectionConfig.DefaultBrowserMeetingTitlePattern, detection.BrowserMeetingTitlePattern);
        Assert.Matches(new Regex(detection.ActiveProcessPattern(), RegexOptions.IgnoreCase), "3CXSoftphone");
    }

    [Fact]
    public void A_hand_made_pattern_is_kept()
    {
        var detection = new DetectionConfig { ProcessNamePattern = "^(Slack)$", BrowserMeetingTitlePattern = "Jitsi" };
        ConfigStore.UpdateDetectionDefaults(detection);

        Assert.Equal("^(Slack)$", detection.ProcessNamePattern);
        Assert.Equal("Jitsi", detection.BrowserMeetingTitlePattern);
    }
}
