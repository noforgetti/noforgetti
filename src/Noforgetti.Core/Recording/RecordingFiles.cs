namespace Noforgetti.Recording;

/// <summary>
/// How recordings are named on disk, on every platform: "&lt;yyyy-MM-dd_HHmmss&gt;_&lt;title&gt;_system.wav"
/// and "…_mic.wav". Startup recovery finds unprocessed recordings by these suffixes.
/// </summary>
internal static class RecordingFiles
{
    public const string SystemSuffix = "_system.wav";
    public const string MicrophoneSuffix = "_mic.wav";
}
