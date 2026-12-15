using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;
using Noforgetti.Platform;
using Noforgetti.Ui;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace Noforgetti.UI;

/// <summary>
/// The main window on Windows: a WebView2 showing the web UI in App/ (served from the exe, never
/// from the internet) and piping its messages to the core's <see cref="UiBridge"/>. macOS and
/// Linux get their own thin host around the same UI and bridge.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class AppWindow : Form
{
    private const string AppOrigin = "https://app.noforgetti/";

    private readonly WebView2 _web = new() { Dock = DockStyle.Fill, DefaultBackgroundColor = Theme.Window };
    private readonly Dictionary<string, string> _audioHosts = new(StringComparer.OrdinalIgnoreCase);
    private readonly Queue<string> _pending = new();
    private CoreWebView2Environment? _environment;
    private bool _pageReady;

    // The browser process of a closed window shuts down for a few seconds. A new window (or a
    // restarted app) that starts on the same data folder meanwhile can stay blank, so it waits.
    private static int s_closingBrowser;
    private int _browserPid; // read at start: by Dispose the control has already let go of its CoreWebView2

    /// <summary>Waits until the browser process of the last closed window has exited.</summary>
    public static void WaitForBrowserExit(int milliseconds)
    {
        var pid = Interlocked.Exchange(ref s_closingBrowser, 0);
        if (pid == 0) return;

        try
        {
            using var browser = System.Diagnostics.Process.GetProcessById(pid);
            browser.WaitForExit(milliseconds);
        }
        catch (ArgumentException)
        {
            // already gone
        }
    }

    public AppWindow(AppConfig config, bool firstRun, WindowsHost host)
    {
        host.Window = this;
        Bridge = new UiBridge(config, host, Post, firstRun);

        Text = "Noforgetti";
        Icon = TrayIcons.App;
        BackColor = Theme.Window;
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        ClientSize = new Size(1040, 740);
        MinimumSize = new Size(760, 560);
        StartPosition = FormStartPosition.CenterScreen;
        Controls.Add(_web);
        Load += async (_, _) => await StartAsync();
    }

    public UiBridge Bridge { get; }

    /// <summary>
    /// The tray app hides the window instead of closing it: it reopens at once and up to date,
    /// and no second browser has to start on the same data folder while the first shuts down.
    /// </summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool HideOnClose { get; init; }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (HideOnClose && e.CloseReason == CloseReason.UserClosing)
        {
            e.Cancel = true;
            Hide();
            return;
        }

        base.OnFormClosing(e);
    }

    // Diagnostics and documentation: show a page, save a picture of it, close.
    private string? _capturePath;
    private string _capturePage = "history";
    private readonly System.Collections.Concurrent.ConcurrentQueue<string> _steps = new();

    private void Step(string step)
    {
        if (_capturePath is not null) _steps.Enqueue($"{DateTime.Now:HH:mm:ss.fff} {step}");
    }

    internal static void RunStandalone(AppConfig config, WindowsHost host, string page, string? capturePath)
    {
        var window = new AppWindow(config, firstRun: page == "onboarding", host) { _capturePath = capturePath, _capturePage = page };
        // A picture run must end: if the page never comes up, record how far the start got.
        using var watchdog = capturePath is null ? null : new System.Threading.Timer(_ =>
        {
            File.WriteAllLines(capturePath + ".hang.txt", window._steps);
            Environment.Exit(3);
        }, null, 25000, Timeout.Infinite);
        Application.Run(window);
        WaitForBrowserExit(5000);
    }

    private async Task CaptureAndCloseAsync()
    {
        if (_capturePage != "onboarding") ShowPage(Enum.TryParse<MainPage>(_capturePage, true, out var page) ? page : MainPage.History);
        Step("capture in 4 s");
        await Task.Delay(4000); // let the page render, load the history and settle its transitions
        await using (var file = File.Create(_capturePath!))
        {
            await _web.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png, file);
            Step("captured");
        }

        Close();
    }

    /// <summary>True when WebView2 is installed and the UI is built into this exe; otherwise the classic window is used.</summary>
    public static bool Available()
    {
        if (typeof(AppWindow).Assembly.GetManifestResourceInfo("App/index.html") is null) return false;

        try
        {
            return CoreWebView2Environment.GetAvailableBrowserVersionString() is { Length: > 0 };
        }
        catch (WebView2RuntimeNotFoundException)
        {
            return false;
        }
    }

    public void ShowPage(MainPage page, string? noteId = null) => Bridge.Navigate(page.ToString().ToLowerInvariant(), noteId);

    public void ShowFeedback() => Bridge.OpenFeedback();

    /// <summary>After a switch between light and dark: title bar and background now, the page via a new state.</summary>
    public void ApplyTheme()
    {
        BackColor = Theme.Window;
        _web.DefaultBackgroundColor = Theme.Window;
        if (IsHandleCreated) Theme.StyleWindow(this);
        Bridge.SendState();
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.StyleWindow(this);
    }

    private async Task StartAsync()
    {
        try
        {
            Step("start");
            await Task.Run(() => WaitForBrowserExit(5000));
            var data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Noforgetti", "WebView2");
            _environment = await CoreWebView2Environment.CreateAsync(null, data);
            Step("environment " + _environment.BrowserVersionString);
            await _web.EnsureCoreWebView2Async(_environment);
            _browserPid = (int)_web.CoreWebView2.BrowserProcessId;
            Step("controller, browser " + _browserPid);
        }
        catch (Exception ex)
        {
            Log.Error("Could not start the main window", ex);
            MessageBox.Show(this, L.T($"The window could not start: {ex.Message}", $"Das Fenster ließ sich nicht starten: {ex.Message}"), "Noforgetti");
            Close();
            return;
        }

        var core = _web.CoreWebView2;
#if !DEBUG
        core.Settings.AreDevToolsEnabled = false;
#endif
        core.Settings.AreDefaultScriptDialogsEnabled = false;
        core.Settings.IsStatusBarEnabled = false;
        // Ctrl+F, Ctrl+P, F5 and friends belong to the page, not to a browser nobody sees.
        core.Settings.AreBrowserAcceleratorKeysEnabled = false;
        core.Settings.IsGeneralAutofillEnabled = false;
        core.Settings.IsPasswordAutosaveEnabled = false;

        core.AddWebResourceRequestedFilter(AppOrigin + "*", CoreWebView2WebResourceContext.All);
        core.WebResourceRequested += ServeBundledFile;
        core.NavigationStarting += (_, e) =>
        {
            if (e.Uri.StartsWith(AppOrigin, StringComparison.OrdinalIgnoreCase)) return;
            e.Cancel = true; // links open in the default browser via the bridge
        };
        core.NewWindowRequested += (_, e) => e.Handled = true;
        core.WebMessageReceived += (_, e) =>
        {
            Step("message");
            if (!_pageReady && _capturePath is not null) _ = CaptureAndCloseAsync();
            _pageReady = true;
            Bridge.Receive(e.WebMessageAsJson);
            while (_pending.Count > 0) core.PostWebMessageAsJson(_pending.Dequeue());
        };
        core.NavigationCompleted += (_, e) => Step($"navigation done: {e.IsSuccess} {e.WebErrorStatus} {e.HttpStatusCode}");
        core.ProcessFailed += (_, e) => Step($"process failed: {e.ProcessFailedKind} {e.Reason}");
        core.Navigate(AppOrigin + "index.html");
        Step("navigate");
    }

    /// <summary>Bridge → page. Messages sent before the page said "ready" wait.</summary>
    private void Post(string json)
    {
        if (InvokeRequired)
        {
            BeginInvoke(() => Post(json));
            return;
        }

        if (_web.CoreWebView2 is null || !_pageReady)
        {
            _pending.Enqueue(json);
            return;
        }

        _web.CoreWebView2.PostWebMessageAsJson(json);
    }

    private void ServeBundledFile(object? sender, CoreWebView2WebResourceRequestedEventArgs e)
    {
        Step("serve " + e.Request.Uri);
        var path = new Uri(e.Request.Uri).AbsolutePath.TrimStart('/');
        if (path.Length == 0) path = "index.html";
        var type = Path.GetExtension(path).ToLowerInvariant() switch
        {
            ".html" => "text/html; charset=utf-8",
            ".js" => "text/javascript; charset=utf-8",
            ".css" => "text/css; charset=utf-8",
            ".svg" => "image/svg+xml",
            ".woff2" => "font/woff2",
            ".png" => "image/png",
            _ => "application/octet-stream",
        };

        var stream = typeof(AppWindow).Assembly.GetManifestResourceStream("App/" + path);
        e.Response = stream is null
            ? _environment!.CreateWebResourceResponse(null, 404, "Not Found", "")
            : _environment!.CreateWebResourceResponse(stream, 200, "OK", $"Content-Type: {type}");
    }

    /// <summary>
    /// Makes an audio file playable by the page. Each folder that holds meeting audio becomes its
    /// own host name; WebView2 then streams with range requests, so seeking works.
    /// </summary>
    public string? AudioUrl(string path)
    {
        if (_web.CoreWebView2 is null || !File.Exists(path)) return null;

        var folder = Path.GetDirectoryName(Path.GetFullPath(path))!;
        if (!_audioHosts.TryGetValue(folder, out var host))
        {
            host = $"audio-{_audioHosts.Count}.noforgetti";
            _web.CoreWebView2.SetVirtualHostNameToFolderMapping(host, folder, CoreWebView2HostResourceAccessKind.Allow);
            _audioHosts[folder] = host;
        }

        return $"https://{host}/{Uri.EscapeDataString(Path.GetFileName(path))}";
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (_browserPid != 0) s_closingBrowser = _browserPid;
            _web.Dispose();
        }
        base.Dispose(disposing);
    }
}
