using System.Text.RegularExpressions;

namespace Noforgetti.Configuration;

/// <summary>An app whose calls Noforgetti recognises.</summary>
/// <param name="Processes">
/// Its desktop process names as regex alternatives; null when it only runs in a browser. For a Store
/// (packaged) app add the start of its package family name too: Windows keys the microphone markers by
/// that name, and the process alternatives tell which program is running.
/// </param>
/// <param name="BrowserTitle">A window title that shows one of its calls in a browser (regex); null without a web version.</param>
/// <param name="Short">The short name in "… call detected"; null = <paramref name="Name"/>.</param>
/// <param name="Phone">A phone or chat app: its calls are named "3CX call", not after the window, whose caption is just the app.</param>
public sealed record MeetingApp(string Id, string Name, string? Processes, string? BrowserTitle, string? Short = null, bool Phone = false)
{
    public string ShortName => Short ?? Name;
}

/// <summary>The apps that can be switched on and off under Recording.</summary>
public static class MeetingApps
{
    // Joined in this order they give exactly DetectionConfig's default patterns, so an install
    // that never edited those follows the switches and nothing changes while all are on.
    public static readonly IReadOnlyList<MeetingApp> All =
    [
        new("Teams", "Microsoft Teams", "ms-teams|Teams|Teams1", "Microsoft Teams", Short: "Teams"),
        new("GoogleMeet", "Google Meet", null, @"^Meet\s*[-–—]|Google Meet"),
        new("Zoom", "Zoom", "Zoom", @"\bZoom\b"),
        new("Webex", "Webex", "CiscoCollabHost|webexmta|atmgr", @"\bWebex\b"),
        new("GoTo", "GoTo", "GoTo", null),

        // Phone and chat apps: business phone systems first, then messengers.
        new("3CX", "3CX", @"3CXSoftphone|3CXDMCC\.3CX", @"\b3CX\b", Phone: true),
        new("PhoneLink", "Phone Link", @"PhoneExperienceHost|Microsoft\.YourPhone", null, Phone: true),
        new("WhatsApp", "WhatsApp", @"WhatsApp\.Root|WhatsApp", @"\bWhatsApp\b", Phone: true),
        new("Slack", "Slack", "slack", null, Phone: true),
        new("RingCentral", "RingCentral", "RingCentral", null, Phone: true),
        new("Dialpad", "Dialpad", "Dialpad", null, Phone: true),
        new("Aircall", "Aircall", "AircallWorkspace", null, Phone: true),
        new("Swyx", "SwyxIt!", "SwyxIt!", null, Phone: true),
        new("Cloudya", "NFON Cloudya", "Cloudya", null, Short: "Cloudya", Phone: true),
        new("Jabber", "Cisco Jabber", "CiscoJabber", null, Short: "Jabber", Phone: true),
        new("Zoiper", "Zoiper", "Zoiper5|Zoiper", null, Phone: true),
        new("MicroSIP", "MicroSIP", "MicroSIP", null, Phone: true),
        new("Linphone", "Linphone", "Linphone", null, Phone: true),
        new("Signal", "Signal", "Signal", null, Phone: true),
        new("Telegram", "Telegram", "Telegram", null, Phone: true),
        new("Discord", "Discord", "Discord", null, Phone: true),
    ];

    /// <summary>A pattern that matches nothing, for when every app of a kind is switched off.</summary>
    public const string Nothing = "(?!)";

    /// <summary>The app a running process belongs to ("Zoom", "3CXSoftphone"); null when it is none of them.</summary>
    public static MeetingApp? ForProcess(string? processName) => processName is null ? null
        : All.FirstOrDefault(app => app.Processes is not null && Regex.IsMatch(processName, $"^({app.Processes})$", RegexOptions.IgnoreCase));

    /// <summary>The app a package family name belongs to ("MSTeams_8wekyb3d8bbwe", "3CXDMCC.3CX_bhm4yemhnd70e").</summary>
    public static MeetingApp? ForPackage(string packageFamilyName) =>
        All.FirstOrDefault(app => app.Processes is not null && Regex.IsMatch(packageFamilyName, app.Processes, RegexOptions.IgnoreCase));
}
