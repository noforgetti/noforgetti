using System.Diagnostics;
using System.Runtime.Versioning;
using System.Text.RegularExpressions;
using Noforgetti.Infrastructure;
using Microsoft.Win32;

namespace Noforgetti.Detection;

/// <summary>
/// Detects an active call using the Windows privacy "microphone in use" markers.
/// Windows writes LastUsedTimeStart/LastUsedTimeStop per app; a Stop value of 0 means
/// the microphone is in use right now. This works for both packaged (new Teams) and
/// classic desktop apps, and needs no elevation.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class MicrophoneConsentProbe
{
    private const string ConsentStorePath =
        @"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

    private readonly Regex _processPattern;
    private readonly Regex _packagePattern;

    public MicrophoneConsentProbe(string processNamePattern)
    {
        _processPattern = new Regex(processNamePattern, RegexOptions.IgnoreCase | RegexOptions.Compiled);

        // Packaged apps are keyed by package family name (e.g. "MSTeams_8wekyb3d8bbwe"), so the
        // anchors have to go. Desktop apps are keyed by full exe path and are matched on the exe
        // name instead: matching the path would also hit any program under a folder named "teams".
        var loose = processNamePattern.Replace("^", "").Replace("$", "");
        _packagePattern = new Regex(loose, RegexOptions.IgnoreCase | RegexOptions.Compiled);
    }

    /// <summary>Process name of the app that matched last ("Zoom", "ms-teams", "3CXSoftphone").</summary>
    public string? LastMatch { get; private set; }

    public bool IsCallActive()
    {
        try
        {
            using var root = Registry.CurrentUser.OpenSubKey(ConsentStorePath);
            if (root is null) return false;

            foreach (var subKeyName in root.GetSubKeyNames())
            {
                using var subKey = root.OpenSubKey(subKeyName);
                if (subKey is null) continue;

                if (subKeyName.Equals("NonPackaged", StringComparison.OrdinalIgnoreCase))
                {
                    foreach (var exeKeyName in subKey.GetSubKeyNames())
                    {
                        if (!MatchesDesktopApp(exeKeyName)) continue;

                        using var exeKey = subKey.OpenSubKey(exeKeyName);
                        if (exeKey is not null && IsInUse(exeKey) && RunningProcess(_processPattern) is not null)
                        {
                            LastMatch = Path.GetFileNameWithoutExtension(exeKeyName.Replace('#', '\\'));
                            return true;
                        }
                    }
                }
                else if (MatchesPackagedApp(subKeyName) && IsInUse(subKey) && RunningProcess(PatternFor(subKeyName)) is { } process)
                {
                    // The package name does not say which program it is; the running process does,
                    // and naming the call and finding its title depend on it.
                    LastMatch = process;
                    return true;
                }
            }
        }
        catch (Exception ex)
        {
            Log.Warn($"Microphone consent probe failed: {ex.Message}");
        }

        return false;
    }

    /// <summary>NonPackaged keys encode the full exe path with '#' instead of '\'; only the exe name is matched.</summary>
    internal bool MatchesDesktopApp(string exeKeyName) =>
        _processPattern.IsMatch(Path.GetFileNameWithoutExtension(exeKeyName.Replace('#', '\\')));

    /// <summary>Packaged apps are keyed by package family name, e.g. "MSTeams_8wekyb3d8bbwe".</summary>
    internal bool MatchesPackagedApp(string packageFamilyName) => _packagePattern.IsMatch(packageFamilyName);

    private static bool IsInUse(RegistryKey key)
    {
        // A zero stop time means "still in use"; a missing value means it was never used.
        if (key.GetValue("LastUsedTimeStop") is not long stop) return false;
        if (stop != 0) return false;

        return key.GetValue("LastUsedTimeStart") is long start && start > 0;
    }

    /// <summary>The processes of the app a package belongs to; all watched processes for a hand-made pattern.</summary>
    private Regex PatternFor(string packageFamilyName) =>
        Configuration.MeetingApps.ForPackage(packageFamilyName) is { Processes: { } processes }
            ? new Regex($"^({processes})$", RegexOptions.IgnoreCase)
            : _processPattern;

    /// <summary>
    /// The name of a running process that matches. An app that crashes with the mic open leaves "in
    /// use" behind, so a marker is only trusted while its app runs.
    /// </summary>
    private static string? RunningProcess(Regex pattern)
    {
        string? found = null;
        foreach (var process in Process.GetProcesses())
        {
            using (process)
            {
                if (found is null && pattern.IsMatch(process.ProcessName)) found = process.ProcessName;
            }
        }

        return found;
    }
}
