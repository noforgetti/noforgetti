using System.Diagnostics;
using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Recording;
using Noforgetti.Ui;
using NAudio.CoreAudioApi;

namespace Noforgetti.Platform;

/// <summary>The Windows side of the UI bridge: dialogs, files, devices, autostart and the running app.</summary>
[SupportedOSPlatform("windows")]
internal sealed class WindowsHost(
    UpdateService updates,
    Action<AppConfig> settingsSaved,
    Action restart,
    Action installUpdate,
    Action<string> transcribe,
    Func<DownloadStatus> download) : IHostServices
{
    private bool _checking;

    /// <summary>Owner for dialogs, and the place audio folders are mapped into the webview.</summary>
    public UI.AppWindow? Window { get; set; }

    public string Platform => "windows";

    public bool Dark => UI.Theme.SystemDark;

    public string? PickFolder(string current)
    {
        using var dialog = new FolderBrowserDialog
        {
            Description = L.T("Where should Noforgetti save the transcripts?", "Wo soll Noforgetti die Transkripte speichern?"),
            UseDescriptionForTitle = true,
            SelectedPath = Directory.Exists(current) ? current : Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments),
            ShowNewFolderButton = true,
        };
        return dialog.ShowDialog(Window) == DialogResult.OK ? dialog.SelectedPath : null;
    }

    public string? PickAudioFile()
    {
        using var dialog = new OpenFileDialog
        {
            Title = L.T("Transcribe an audio file", "Audiodatei transkribieren"),
            Filter = L.T("Audio files", "Audiodateien") + "|*.wav;*.mp3;*.m4a;*.aiff;*.wma;*.aac;*.mp4|" + L.T("All files", "Alle Dateien") + "|*.*",
        };
        return dialog.ShowDialog(Window) == DialogResult.OK ? dialog.FileName : null;
    }

    public void Open(string pathOrUrl)
    {
        try
        {
            Process.Start(new ProcessStartInfo(pathOrUrl) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not open '{pathOrUrl}': {ex.Message}");
        }
    }

    public IReadOnlyList<string> PlaybackDevices()
    {
        RefreshDevices();
        return _playback;
    }

    public IReadOnlyList<string> Microphones()
    {
        RefreshDevices();
        return _microphones;
    }

    // Listing playback devices can take seconds (slow Bluetooth or virtual drivers), which would
    // leave the window blank while it opens. So the page gets the last known lists at once and a
    // fresh state when a background listing finds something new (a headset just plugged in).
    private IReadOnlyList<string> _playback = [];
    private IReadOnlyList<string> _microphones = [];
    private Task _deviceListing = Task.CompletedTask;
    private DateTime _devicesListed = DateTime.MinValue;

    private void RefreshDevices()
    {
        // The page gets a new state several times a second during a download; the devices rarely change.
        if (!_deviceListing.IsCompleted || DateTime.UtcNow - _devicesListed < TimeSpan.FromSeconds(30)) return;
        _devicesListed = DateTime.UtcNow;

        _deviceListing = Task.Run(() =>
        {
            try
            {
                List<string> playback = [.. DeviceLocator.ListDevices(DataFlow.Render)];
                List<string> microphones = [.. DeviceLocator.ListDevices(DataFlow.Capture)];
                if (playback.SequenceEqual(_playback) && microphones.SequenceEqual(_microphones)) return;

                (_playback, _microphones) = (playback, microphones);
                if (Window is { IsHandleCreated: true, IsDisposed: false } window) window.BeginInvoke(window.Bridge.SendState);
            }
            catch (Exception ex) when (ex is System.Runtime.InteropServices.COMException or InvalidOperationException)
            {
                Log.Warn($"Could not list the audio devices: {ex.Message}");
            }
        });
    }

    public bool Autostart
    {
        get => StartupRegistration.IsEnabled;
        set => StartupRegistration.Set(value);
    }

    public void MoveToTrash(string path) =>
        Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(path,
            Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);

    public void SetClipboard(string text, string? html = null) => UI.ClipboardHtml.Set(text, html);

    public void RestartApp() => restart();

    public string? AudioUrl(string path) => Window?.AudioUrl(path);

    public UpdateStatus Update => updates.Available is { } available
        ? new UpdateStatus("available", available.Version.ToString(3), L.T($"Version {available.Version.ToString(3)} is available.", $"Version {available.Version.ToString(3)} ist verfügbar."))
        : _checking
            ? new UpdateStatus("checking", null, L.T("Checking…", "Wird geprüft …"))
            : new UpdateStatus("upToDate", null, updates.LastChecked is { } checkedAt
                ? L.T($"Up to date (checked {checkedAt:g}).", $"Aktuell (geprüft {checkedAt:g}).")
                : L.T("Up to date.", "Aktuell."));

    public DownloadStatus Download => download();

    public async Task CheckForUpdatesAsync()
    {
        _checking = true;
        try
        {
            await updates.CheckNowAsync(CancellationToken.None);
        }
        catch (Exception ex)
        {
            Log.Warn($"Update check failed: {ex.Message}");
            throw new InvalidOperationException(L.T($"Could not check for updates: {ex.Message}", $"Suche nach Updates fehlgeschlagen: {ex.Message}"));
        }
        finally
        {
            _checking = false;
        }
    }

    public void InstallUpdate() => installUpdate();

    public void TranscribeFile(string path) => transcribe(path);

    public void SettingsSaved(AppConfig config) => settingsSaved(config);
}
