using Noforgetti.Configuration;

namespace Noforgetti.Ui;

/// <summary>Update state as the UI shows it.</summary>
internal sealed record UpdateStatus(string Status, string? Version, string Text);

/// <summary>Model download as the UI shows it (first start, or after picking another model).</summary>
/// <param name="Speed">Current download rate, e.g. "3,9 MB/s"; empty while unknown.</param>
internal sealed record DownloadStatus(bool Active, int Percent, string Text, string Speed = "");

/// <summary>
/// Everything the UI bridge needs from outside the core: the operating system (dialogs, files,
/// devices, autostart, trash, clipboard) and the running app (apply settings, updates, the
/// pipeline). Windows implements it today; macOS and Linux hosts implement the same interface.
/// </summary>
internal interface IHostServices
{
    /// <summary>"windows", "macos" or "linux".</summary>
    string Platform { get; }

    /// <summary>True when the system (not the app's Appearance setting) is in dark mode right now.</summary>
    bool Dark { get; }

    string? PickFolder(string current);

    string? PickAudioFile();

    /// <summary>Opens a file or folder in its default app, or an https/mailto link in the browser.</summary>
    void Open(string pathOrUrl);

    IReadOnlyList<string> PlaybackDevices();

    IReadOnlyList<string> Microphones();

    bool Autostart { get; set; }

    /// <summary>Recycle Bin / Trash, never a permanent delete.</summary>
    void MoveToTrash(string path);

    void SetClipboard(string text, string? html = null);

    void RestartApp();

    /// <summary>A URL the webview can load for an audio file, or null when it is not reachable.</summary>
    string? AudioUrl(string path);

    UpdateStatus Update { get; }

    DownloadStatus Download { get; }

    Task CheckForUpdatesAsync();

    void InstallUpdate();

    /// <summary>Queues an audio file the user picked for transcription.</summary>
    void TranscribeFile(string path);

    /// <summary>The settings were saved; the app applies them (now, or after the current meeting).</summary>
    void SettingsSaved(AppConfig config);
}
