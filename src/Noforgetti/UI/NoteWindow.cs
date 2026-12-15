using System.Runtime.Versioning;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Noforgetti.Configuration;
using Noforgetti.History;
using Noforgetti.Infrastructure;
using Noforgetti.Summaries;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace Noforgetti.UI;

/// <summary>
/// A meeting note inside Noforgetti: a reading view (summary first, the conversation with
/// clickable times that play the audio from there) and a plain-text editor. The page is the
/// bundled web app in Editor/, shown by WebView2 (the Edge engine in Windows) and served from
/// the exe itself, so nothing is downloaded. The note stays an ordinary Markdown file.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed partial class NoteWindow : Form
{
    private const string Origin = "https://app.noforgetti/";
    private static readonly Dictionary<string, NoteWindow> OpenWindows = new(StringComparer.OrdinalIgnoreCase);

    private readonly MeetingEntry _entry;
    private readonly AppConfig _config;
    private readonly Action? _changed;
    private readonly WebView2 _web = new() { Dock = DockStyle.Fill, DefaultBackgroundColor = Theme.Window };
    private readonly AudioPlayer _player = new();
    private readonly System.Windows.Forms.Timer _playerClock = new() { Interval = 250 };
    private CoreWebView2Environment? _environment;
    private string _frontmatter = "";
    private bool _bom;
    private bool _crlf;
    private DateTime _loadedWriteTime;
    private TaskCompletionSource? _flushed;
    private string? _capturePath;

    /// <summary>Diagnostics and documentation: opens a note on its own and optionally saves a picture of the page.</summary>
    internal static void RunStandalone(MeetingEntry entry, AppConfig config, string? capturePath)
    {
        var window = new NoteWindow(entry, config, null) { _capturePath = capturePath };
        Application.Run(window);
    }

    private async Task CaptureAndCloseAsync(string path)
    {
        await Task.Delay(1500); // let fonts and layout settle
        await using (var file = File.Create(path))
        {
            await _web.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png, file);
        }

        Close();
    }

    private NoteWindow(MeetingEntry entry, AppConfig config, Action? changed)
    {
        _entry = entry;
        _config = config;
        _changed = changed;

        Text = entry.Title;
        Icon = TrayIcons.App;
        BackColor = Theme.Window;
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        ClientSize = new Size(900, 760);
        MinimumSize = new Size(560, 420);
        StartPosition = FormStartPosition.CenterScreen;
        Controls.Add(_web);

        _playerClock.Tick += (_, _) => SendPlayer();
        _player.Finished += SendPlayer;
        Activated += (_, _) => ReloadIfChangedOutside();
        FormClosing += (_, _) => _player.Stop();
        Load += async (_, _) => await StartAsync();
    }

    /// <summary>Opens the note in Noforgetti, or brings its window to the front. Falls back to the default editor without WebView2.</summary>
    public static void Open(MeetingEntry entry, AppConfig config, Action? changed)
    {
        if (OpenWindows.TryGetValue(entry.NotePath, out var open) && !open.IsDisposed)
        {
            if (open.WindowState == FormWindowState.Minimized) open.WindowState = FormWindowState.Normal;
            open.Activate();
            return;
        }

        if (!WebViewAvailable())
        {
            Editor.Open(entry.NotePath);
            return;
        }

        var window = new NoteWindow(entry, config, changed);
        OpenWindows[entry.NotePath] = window;
        window.FormClosed += (_, _) => OpenWindows.Remove(entry.NotePath);
        window.Show();
    }

    private static bool WebViewAvailable()
    {
        try
        {
            return CoreWebView2Environment.GetAvailableBrowserVersionString() is { Length: > 0 };
        }
        catch (WebView2RuntimeNotFoundException)
        {
            Log.Warn("WebView2 runtime missing; opening notes in the default editor.");
            return false;
        }
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.StyleWindow(this);
    }

    // ---- Setting up the page -----------------------------------------------------------------

    private async Task StartAsync()
    {
        try
        {
            var data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Noforgetti", "WebView2");
            _environment = await CoreWebView2Environment.CreateAsync(null, data);
            await _web.EnsureCoreWebView2Async(_environment);
        }
        catch (Exception ex)
        {
            Log.Error("Could not start the note view", ex);
            Editor.Open(_entry.NotePath);
            Close();
            return;
        }

        var core = _web.CoreWebView2;
        core.Settings.AreDevToolsEnabled = false;
        core.Settings.AreDefaultScriptDialogsEnabled = false;
        core.Settings.IsStatusBarEnabled = false;
        core.Settings.IsGeneralAutofillEnabled = false;
        core.Settings.IsPasswordAutosaveEnabled = false;

        core.AddWebResourceRequestedFilter(Origin + "*", CoreWebView2WebResourceContext.All);
        core.WebResourceRequested += ServeBundledFile;
        core.NavigationStarting += (_, e) =>
        {
            // Only our own page; links go to the default browser.
            if (e.Uri.StartsWith(Origin, StringComparison.OrdinalIgnoreCase)) return;
            e.Cancel = true;
            OpenExternally(e.Uri);
        };
        core.NewWindowRequested += (_, e) =>
        {
            e.Handled = true;
            OpenExternally(e.Uri);
        };
        core.WebMessageReceived += (_, e) => OnMessage(e.WebMessageAsJson);
        core.Navigate(Origin + "index.html");
    }

    private void ServeBundledFile(object? sender, CoreWebView2WebResourceRequestedEventArgs e)
    {
        var path = new Uri(e.Request.Uri).AbsolutePath.TrimStart('/');
        var (resource, type) = path switch
        {
            "index.html" => ("Editor/index.html", "text/html; charset=utf-8"),
            "editor.js" => ("Editor/editor.js", "text/javascript; charset=utf-8"),
            _ => (null, null),
        };

        var stream = resource is null ? null : typeof(NoteWindow).Assembly.GetManifestResourceStream(resource);
        e.Response = stream is null
            ? _environment!.CreateWebResourceResponse(null, 404, "Not Found", "")
            : _environment!.CreateWebResourceResponse(stream, 200, "OK", $"Content-Type: {type}");
    }

    // ---- Messages from the page --------------------------------------------------------------

    private void OnMessage(string json)
    {
        using var document = JsonDocument.Parse(json);
        var message = document.RootElement;
        switch (message.GetProperty("type").GetString())
        {
            case "ready":
                SendNote("read");
                SendPlayer();
                if (_capturePath is not null) _ = CaptureAndCloseAsync(_capturePath);
                break;
            case "changed":
                Save(message.GetProperty("body").GetString() ?? "");
                break;
            case "flushed":
                _flushed?.TrySetResult();
                break;
            case "seek":
                PlayFrom(message.GetProperty("segment").GetInt32(), TimeSpan.FromSeconds(message.GetProperty("seconds").GetDouble()));
                break;
            case "seekFraction":
                if (EnsurePlaying()) _player.Seek(_player.Duration * Math.Clamp(message.GetProperty("fraction").GetDouble(), 0, 1));
                SendPlayer();
                break;
            case "toggle":
                TogglePlayback();
                break;
            case "openFile":
                Editor.Open(_entry.NotePath);
                break;
            case "summarize":
                _ = SummarizeAsync();
                break;
            case "link":
                OpenExternally(message.GetProperty("href").GetString() ?? "");
                break;
            case "copyText":
                CopyFormatted(message.GetProperty("text").GetString() ?? "", message.GetProperty("html").GetString() ?? "");
                break;
        }
    }

    private void Post(object message) =>
        _web.CoreWebView2?.PostWebMessageAsJson(JsonSerializer.Serialize(message));

    // ---- The note file -----------------------------------------------------------------------

    [GeneratedRegex(@"\A---\r?\n.*?\r?\n---\r?\n", RegexOptions.Singleline)]
    private static partial Regex Frontmatter();

    private void SendNote(string? mode)
    {
        string text;
        try
        {
            (text, _bom) = SummaryService.ReadNote(_entry.NotePath);
            _loadedWriteTime = File.GetLastWriteTimeUtc(_entry.NotePath);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or InvalidOperationException)
        {
            text = L.T($"The note could not be read: {ex.Message}", $"Die Notiz ließ sich nicht lesen: {ex.Message}");
        }

        // The metadata block is for Obsidian and scripts, not for reading; it is kept as it is.
        _crlf = text.Contains("\r\n");
        var match = Frontmatter().Match(text);
        _frontmatter = match.Success ? match.Value : "";
        var body = text[_frontmatter.Length..].Replace("\r\n", "\n");

        Post(new
        {
            type = "load",
            body,
            mode,
            dark = Theme.Dark,
            labels = new
            {
                read = L.T("Read", "Lesen"),
                edit = L.T("Edit", "Bearbeiten"),
                copySummary = L.T("Copy summary", "Zusammenfassung kopieren"),
                summarize = L.T("Summarise", "Zusammenfassen"),
                openFile = L.T("Open as file", "Als Datei öffnen"),
                copied = L.T("Copied", "Kopiert"),
                saved = L.T("Saved", "Gespeichert"),
                unsaved = L.T("Editing…", "Wird bearbeitet …"),
                play = L.T("Play", "Abspielen"),
                pause = L.T("Pause", "Pause"),
                playFromHere = L.T("Play from here", "Ab hier abspielen"),
                me = _config.Transcription.SelfSpeakerLabel,
                summaryHeadings = new[] { "Summary", "Zusammenfassung" },
            },
        });
    }

    private void Save(string body)
    {
        try
        {
            var text = _frontmatter + (_crlf ? body.Replace("\n", "\r\n") : body);
            SummaryService.WriteNote(_entry.NotePath, text, _bom);
            _loadedWriteTime = File.GetLastWriteTimeUtc(_entry.NotePath);
            Post(new { type = "saved" });
            _changed?.Invoke();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            Log.Warn($"Could not save note: {ex.Message}");
            Post(new { type = "busy", text = L.T($"Not saved: {ex.Message}", $"Nicht gespeichert: {ex.Message}") });
        }
    }

    /// <summary>A summary written by Noforgetti or an edit in another program shows up here too.</summary>
    private void ReloadIfChangedOutside()
    {
        if (_web.CoreWebView2 is null || !File.Exists(_entry.NotePath)) return;
        if (File.GetLastWriteTimeUtc(_entry.NotePath) != _loadedWriteTime) SendNote(null);
    }

    private async Task SummarizeAsync()
    {
        // Unsaved edits first, so the summary sees them and does not overwrite them.
        _flushed = new TaskCompletionSource();
        Post(new { type = "flush" });
        await Task.WhenAny(_flushed.Task, Task.Delay(2000));

        var progress = new Progress<string>(text => Post(new { type = "busy", text }));
        try
        {
            await new SummaryService(_config.Summary).SummarizeAsync(_entry.NotePath, progress, CancellationToken.None);
            SendNote(null);
            Post(new { type = "busy", text = L.T("Summary added", "Zusammenfassung ergänzt") });
            _changed?.Invoke();
        }
        catch (InvalidOperationException ex)
        {
            Post(new { type = "busy", text = ex.Message });
        }
    }

    // ---- Audio -------------------------------------------------------------------------------

    private bool EnsurePlaying()
    {
        if (!_entry.HasAudio) return false;
        try
        {
            if (_player.CurrentKey != _entry.NotePath) _player.Play(_entry.NotePath, _entry.Segments);
            return true;
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not play audio: {ex.Message}");
            Post(new { type = "busy", text = L.T("The audio could not be played.", "Das Audio ließ sich nicht abspielen.") });
            return false;
        }
    }

    private void PlayFrom(int segment, TimeSpan offset)
    {
        if (!EnsurePlaying()) return;
        _player.Seek(segment, offset);
        if (!_player.IsPlaying) _player.Play(_entry.NotePath, _entry.Segments);
        _playerClock.Start();
        SendPlayer();
    }

    private void TogglePlayback()
    {
        if (_player.IsPlaying)
        {
            _player.Pause();
        }
        else if (EnsurePlaying())
        {
            _player.Play(_entry.NotePath, _entry.Segments);
            _playerClock.Start();
        }

        SendPlayer();
    }

    private void SendPlayer()
    {
        if (!_player.IsPlaying) _playerClock.Stop();
        var duration = _player.CurrentKey is null ? _entry.Duration : _player.Duration;
        Post(new
        {
            type = "player",
            available = _entry.HasAudio,
            playing = _player.IsPlaying,
            position = _player.Position.TotalSeconds,
            duration = duration.TotalSeconds,
        });
    }

    // ---- Helpers -----------------------------------------------------------------------------

    private static void OpenExternally(string uri)
    {
        if (!Uri.TryCreate(uri, UriKind.Absolute, out var parsed) || parsed.Scheme is not ("https" or "http" or "mailto")) return;
        try
        {
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(parsed.AbsoluteUri) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not open link: {ex.Message}");
        }
    }

    /// <summary>Clipboard with HTML (for Outlook and Teams) and plain text, when the page cannot write it itself.</summary>
    private static void CopyFormatted(string text, string html)
    {
        const string Header = "Version:0.9\r\nStartHTML:{0:D10}\r\nEndHTML:{1:D10}\r\nStartFragment:{2:D10}\r\nEndFragment:{3:D10}\r\n";
        var document = $"<html><body><!--StartFragment-->{html}<!--EndFragment--></body></html>";
        var headerLength = string.Format(Header, 0, 0, 0, 0).Length;
        var startFragment = headerLength + Encoding.UTF8.GetByteCount(document[..(document.IndexOf("<!--StartFragment-->", StringComparison.Ordinal) + 20)]);
        var endFragment = headerLength + Encoding.UTF8.GetByteCount(document[..document.IndexOf("<!--EndFragment-->", StringComparison.Ordinal)]);
        var payload = string.Format(Header, headerLength, headerLength + Encoding.UTF8.GetByteCount(document), startFragment, endFragment) + document;

        var data = new DataObject();
        data.SetData(DataFormats.Html, payload);
        data.SetData(DataFormats.UnicodeText, text);
        Clipboard.SetDataObject(data, copy: true);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _playerClock.Dispose();
            _player.Dispose();
            _web.Dispose();
        }

        base.Dispose(disposing);
    }
}
