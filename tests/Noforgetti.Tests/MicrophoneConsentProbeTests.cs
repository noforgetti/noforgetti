using Noforgetti.Configuration;
using Noforgetti.Detection;

namespace Noforgetti.Tests;

public class MicrophoneConsentProbeTests
{
    // The shipped default: every app in MeetingApps.All.
    private readonly MicrophoneConsentProbe _probe = new(new DetectionConfig().ProcessNamePattern);

    [Theory]
    [InlineData(@"C:#Users#x#AppData#Local#Microsoft#Teams#current#Teams.exe")]
    [InlineData(@"C:#Program Files#WindowsApps#MSTeams_24000.1.1.1_x64__8wekyb3d8bbwe#ms-teams.exe")]
    [InlineData(@"C:#Program Files (x86)#MicroSIP#microsip.exe")]
    [InlineData(@"C:#Users#x#AppData#Local#Programs#signal-desktop#Signal.exe")]
    public void Matches_a_desktop_call_app_exe(string exeKey) =>
        Assert.True(_probe.MatchesDesktopApp(exeKey));

    [Theory]
    // A program that merely lives under a folder named after Teams is not Teams.
    [InlineData(@"C:#Users#x#Downloads#teams-meeting-scribe#bin#Noforgetti.exe")]
    [InlineData(@"C:#Users#x#AppData#Local#Microsoft#Teams#current#Update.exe")]
    [InlineData(@"C:#Tools#Teams#notepad.exe")]
    [InlineData(@"C:#Users#x#AppData#Local#slack#app-4.41.105#Update.exe")]
    public void Matches_desktop_apps_by_exe_name_not_by_path(string exeKey) =>
        Assert.False(_probe.MatchesDesktopApp(exeKey));

    [Theory]
    [InlineData("MSTeams_8wekyb3d8bbwe", true)]
    [InlineData("3CXDMCC.3CX_bhm4yemhnd70e", true)]
    [InlineData("Microsoft.YourPhone_8wekyb3d8bbwe", true)]
    [InlineData("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", true)]
    [InlineData("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", false)]
    [InlineData("Microsoft.WindowsCamera_8wekyb3d8bbwe", false)]
    public void Matches_packaged_apps_by_package_family_name(string packageFamilyName, bool expected) =>
        Assert.Equal(expected, _probe.MatchesPackagedApp(packageFamilyName));
}
