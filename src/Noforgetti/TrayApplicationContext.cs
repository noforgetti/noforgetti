using System.Diagnostics;
using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Detection;
using Noforgetti.Infrastructure;
using Noforgetti.Pipeline;
using Noforgetti.UI;

namespace Noforgetti;

/// <summary>The whole UI: a tray icon, its menu, and the wiring between monitor and pipeline.</summary>
[SupportedOSPlatform("windows")]
internal sealed class TrayApplicationContext : ApplicationContext
{
    private readonly NotifyIcon _notifyIcon;
    private readonly ToolStripMenuItem _statusItem;
    private readonly ToolStripMenuItem _toggleRecordingItem;
    private readonly ToolStripMenuItem _pauseItem;
    private readonly EventWaitHandle _exitSignal;
    private readonly ToolStripMenuItem _updateItem;
    private readonly UpdateService _updates = new();
    private NoticeCard? _notice;
    private bool _installUpdateWhenIdle;
    private bool _exitWhenIdle;
    private bool _restartWhenIdle;

    // A recording started by hand (tray, --start-recording) is for calls the detector cannot
    // see, so only the user or the safety cut-off ends it, not the detector.
    private bool _manualRecording;
    private CallCard? _card;
    private readonly IDisposable _remoteControl;

    private AppConfig _config;
    private CallMonitor _monitor = null!;
    private MeetingPipeline _pipeline = null!;
    private AppConfig? _pendingConfig;
    private MainWindow? _window;

    private AppState _state = AppState.Idle;
    private string? _lastNotePath;

    public TrayApplicationContext()
    {
        Paths.EnsureCreated();
        Log.PurgeOldLogs();
        Log.Info($"Noforgetti {Installer.CurrentVersion} starting.");

        // Before the first-run check, so people coming from MeetingWave or MeetingScribe keep their settings.
        LegacyMigration.Run();
        var firstRun = !ConfigStore.Exists;
        _config = ConfigStore.Load();

        _statusItem = new ToolStripMenuItem(L.T("Starting…", "Startet…")) { Enabled = false };
        _toggleRecordingItem = new ToolStripMenuItem(L.T("Start recording now", "Aufnahme jetzt starten"), null, (_, _) => ToggleRecording());
        _pauseItem = new ToolStripMenuItem(L.T("Pause automatic recording", "Automatik pausieren"), null, (_, _) => TogglePause()) { CheckOnClick = true };
        _updateItem = new ToolStripMenuItem("", null, (_, _) => InstallUpdate()) { Visible = false, Font = new Font(SystemFonts.MenuFont!, FontStyle.Bold) };

        _notifyIcon = new NotifyIcon
        {
            Icon = TrayIcons.For(AppState.Idle),
            Visible = true,
            Text = "Noforgetti",
            ContextMenuStrip = BuildMenu(),
        };
        // Like other tray apps: a left click opens the window, the right click the menu.
        _notifyIcon.MouseClick += (_, e) => { if (e.Button == MouseButtons.Left) ShowWindow(MainPage.History); };

        // The web window shows its own onboarding while the model downloads; the classic window
        // (no WebView2) still asks first, before anything starts.
        var webWindow = AppWindow.Available();
        if (firstRun && !webWindow)
        {
            using var setup = new MainWindow(_config, firstRun: true, _updates);
            setup.ShowDialog();
        }

        StartServices();
        if (firstRun && webWindow) ShowWindow(MainPage.General, firstRun: true);

        _remoteControl = RemoteControl.Listen(OnRemoteCommand);
        UpdateService.CleanUpOldDownloads();
        Installer.CleanUpStagedUpdate();
        _updates.UpdateAvailable += OnUpdateAvailable;
        _updates.SetAutomatic(_config.Updates.CheckAutomatically);

        // An update or uninstall asks this instance to save its work and quit.
        _exitSignal = new EventWaitHandle(false, EventResetMode.AutoReset, Installer.ExitEventName);
        var ui = SynchronizationContext.Current!;
        ThreadPool.RegisterWaitForSingleObject(
            _exitSignal, (_, _) => ui.Post(_ => ExitGracefully(), null), null, Timeout.Infinite, executeOnlyOnce: true);

        // Windows switched light/dark (or the taskbar did): follow it where the setting says System.
        _themeChanged = (_, e) =>
        {
            if (e.Category is Microsoft.Win32.UserPreferenceCategory.General or Microsoft.Win32.UserPreferenceCategory.VisualStyle)
                ui.Post(_ => ApplyTheme(), null);
        };
        Microsoft.Win32.SystemEvents.UserPreferenceChanged += _themeChanged;
        // Another display scale or monitor: the tray icon is drawn for the new pixel size.
        _displayChanged = (_, _) => ui.Post(_ => ApplyTheme(), null);
        Microsoft.Win32.SystemEvents.DisplaySettingsChanged += _displayChanged;

        // Errors: offered as they happen; one left from a crash is offered a few seconds after the start.
        Feedback.ErrorReports.Offered += report => ui.Post(_ => OfferErrorReport(report, atStart: false), null);
        if (Feedback.ErrorReports.Pending is { } pending)
        {
            var later = new System.Windows.Forms.Timer { Interval = 6000 };
            later.Tick += (_, _) => { later.Dispose(); OfferErrorReport(pending, atStart: true); };
            later.Start();
        }

        if (firstRun) ShowBalloon("Noforgetti", L.T(
            "Ready. Take a call in Teams, Zoom, 3CX, WhatsApp or one of many other apps, and recording starts by itself.",
            "Bereit. Sobald du in Teams, Zoom, 3CX, WhatsApp oder einer anderen App telefonierst, startet die Aufnahme von selbst."), ToolTipIcon.Info);
    }

    private void StartServices()
    {
        _pipeline = new MeetingPipeline(_config, Platform.WindowsAudioPlatform.Instance);
        _monitor = new CallMonitor(_config.Detection);

        _pipeline.StateChanged += OnStateChanged;
        _pipeline.NoteWritten += OnNoteWritten;
        _pipeline.Failed += OnFailed;
        _pipeline.Warning += message => ShowBalloon("Noforgetti", message, ToolTipIcon.Warning);
        _pipeline.AutoStopped += () => { _manualRecording = false; _monitor.OverrideState(false); CloseCard(); };
        _pipeline.RecoverUnprocessedRecordings();
        _pipeline.PurgeExpiredAudio();

        _monitor.CallStarted += OnCallStarted;
        _monitor.CallEnded += () =>
        {
            if (_manualRecording) return;
            _pipeline.StopRecording();
            CloseCard();
        };
        _monitor.IsPaused = _pauseItem.Checked;
        _monitor.Start();

        SetState(AppState.Idle, ValidateConfiguration() ?? L.T("Watching for calls", "Wartet auf Calls"));
    }

    private void StopServices()
    {
        _monitor.Dispose();
        _pipeline.Dispose();
    }

    private ContextMenuStrip BuildMenu()
    {
        var menu = new ContextMenuStrip();
        MenuRenderer.Apply(menu);
        menu.Items.AddRange(
        [
            new ToolStripMenuItem(L.T("Open Noforgetti", "Noforgetti öffnen"), null, (_, _) => ShowWindow(MainPage.History)) { Font = new Font(SystemFonts.MenuFont!, FontStyle.Bold) },
            _statusItem,
            _updateItem,
            new ToolStripSeparator(),
            _toggleRecordingItem,
            _pauseItem,
            new ToolStripMenuItem(L.T("Copy consent notice for the chat", "Hinweis für Teilnehmer kopieren"), null, (_, _) => CopyConsentNotice()),
            new ToolStripMenuItem(L.T("Open last note", "Letzte Notiz öffnen"), null, (_, _) => OpenLastNote()),
            // Folders, settings, autostart, log and updates live in the main window; the menu is for quick actions.
            new ToolStripSeparator(),
            new ToolStripMenuItem(L.T("Send feedback…", "Feedback senden …"), null, (_, _) => SendFeedback()),
            new ToolStripMenuItem(L.T("Exit", "Beenden"), null, (_, _) => ExitApplication()),
        ]);

        return menu;
    }

    private string? ValidateConfiguration()
    {
        try
        {
            if (!string.IsNullOrWhiteSpace(_config.Vault.Root)) Directory.CreateDirectory(_config.Vault.Root);
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not create transcript folder '{_config.Vault.Root}': {ex.Message}");
        }

        if (string.IsNullOrWhiteSpace(_config.Vault.Root) || !Directory.Exists(_config.Vault.Root))
        {
            var message = L.T("Choose a transcript folder in the settings", "Wähle in den Einstellungen einen Transkript-Ordner");
            Log.Warn($"Vault root is not configured or does not exist: '{_config.Vault.Root}'");
            ShowBalloon(L.T("Noforgetti needs setup", "Noforgetti muss eingerichtet werden"), message, ToolTipIcon.Warning);
            return message;
        }

        return null;
    }

    private AppWindow? _appWindow;
    private Platform.WindowsHost? _host;
    private string _status = "";

    /// <summary>Opens (or brings forward) the main window on the given page, or on a note.</summary>
    private void ShowWindow(MainPage page, string? noteId = null, bool firstRun = false)
    {
        if (AppWindow.Available())
        {
            ShowAppWindow(page, noteId, firstRun);
            return;
        }

        if (_window is null || _window.IsDisposed)
        {
            // The window edits its own copy; the services get a fresh one when it saves.
            _window = new MainWindow(ConfigStore.Load(), firstRun: false, _updates);
            _window.ConfigSaved += OnWindowSaved;
            _window.InstallUpdateRequested += InstallUpdate;
        _window.RestartRequested += Restart;
            _window.History.TranscribeFileRequested += ImportAudioFile;
            _window.FormClosed += (_, _) => _window = null;
        }

        _window.ShowPage(page);
        if (page == MainPage.History) _window.History.Reload();
        if (!_window.Visible) _window.Show();
        if (_window.WindowState == FormWindowState.Minimized) _window.WindowState = FormWindowState.Normal;
        _window.Activate();
    }

    /// <summary>
    /// "Send an error report?" Nothing leaves the PC without the click. The kept file is dropped once
    /// asked, so an unanswered question does not come back at every start.
    /// </summary>
    private void OfferErrorReport(Feedback.ErrorReport report, bool atStart)
    {
        Feedback.ErrorReports.Discard();
        var what = report.Fatal ? L.T("Noforgetti closed unexpectedly last time.", "Noforgetti wurde beim letzten Mal unerwartet beendet.")
            : atStart ? L.T("Noforgetti ran into a problem last time.", "Noforgetti hatte beim letzten Mal ein Problem.")
            : L.T("Noforgetti ran into a problem.", "Noforgetti hatte gerade ein Problem.");
        ShowBalloon(L.T("Send an error report?", "Fehlerbericht senden?"),
            what + " " + L.T("A report with the technical details helps us fix it. Names, meeting titles and paths are removed first.",
                "Ein Bericht mit den technischen Details hilft, es zu beheben. Namen, Meeting-Titel und Pfade werden vorher entfernt."),
            ToolTipIcon.Warning, () => _ = SendErrorReportAsync(report), L.T("Send report", "Bericht senden"));
    }

    private async Task SendErrorReportAsync(Feedback.ErrorReport report)
    {
        if (Feedback.FeedbackService.Dsn is null)
        {
            Process.Start(new ProcessStartInfo(Feedback.ErrorReports.BugFormUrl(report, _config)) { UseShellExecute = true });
            return;
        }

        var error = await Feedback.ErrorReports.SendAsync(report, _config);
        ShowBalloon(error is null ? L.T("Thank you", "Danke") : L.T("Report not sent", "Bericht nicht gesendet"),
            error ?? L.T("The error report has arrived and helps make Noforgetti better.", "Der Fehlerbericht ist angekommen und hilft, Noforgetti besser zu machen."),
            error is null ? ToolTipIcon.Info : ToolTipIcon.Warning);
    }

    /// <summary>The feedback sheet in the window; without WebView2, the GitHub bug form in the browser.</summary>
    private void SendFeedback()
    {
        ShowWindow(MainPage.History);
        if (_appWindow is not null) _appWindow.ShowFeedback();
        else Process.Start(new ProcessStartInfo(Feedback.FeedbackService.BugFormUrl("", Feedback.FeedbackService.Facts(_config, Application.ProductVersion))) { UseShellExecute = true });
    }

    /// <summary>The web-based window (WebView2). Its bridge applies settings through <see cref="OnWindowSaved"/>.</summary>
    private void ShowAppWindow(MainPage page, string? noteId, bool firstRun)
    {
        _host ??= new Platform.WindowsHost(
            _updates,
            _ => OnWindowSaved(),
            Restart,
            InstallUpdate,
            path => _pipeline.EnqueueExisting(path),
            () => DownloadFromStatus(_status));

        if (_appWindow is null || _appWindow.IsDisposed)
        {
            _appWindow = new AppWindow(ConfigStore.Load(), firstRun, _host) { HideOnClose = true };
            _appWindow.FormClosed += (_, _) => _appWindow = null;
        }

        _appWindow.ShowPage(page, noteId);
        if (!_appWindow.Visible) _appWindow.Show();
        if (_appWindow.WindowState == FormWindowState.Minimized) _appWindow.WindowState = FormWindowState.Normal;
        _appWindow.Activate();
    }

    /// <summary>"Lade Sprachmodell… 45 %" in the status line becomes the download shown on the model page.</summary>
    private static Ui.DownloadStatus DownloadFromStatus(string status)
    {
        var downloading = status.StartsWith("Lade Sprachmodell", StringComparison.Ordinal)
                          || status.StartsWith("Downloading", StringComparison.Ordinal)
                          || status.StartsWith("Lade Whisper", StringComparison.Ordinal);
        var match = System.Text.RegularExpressions.Regex.Match(status, @"(\d{1,3})\s*%");
        var speed = System.Text.RegularExpressions.Regex.Match(status, @"[\d.,]+ [KM]B/s");
        return new Ui.DownloadStatus(downloading, match.Success ? int.Parse(match.Groups[1].Value) : 0, downloading ? status : "", speed.Success ? speed.Value : "");
    }

    private readonly Microsoft.Win32.UserPreferenceChangedEventHandler _themeChanged;
    private readonly EventHandler _displayChanged;

    /// <summary>Applies the Appearance setting and the current taskbar theme to tray icon, window and cards.</summary>
    private void ApplyTheme()
    {
        UI.Theme.Use(ConfigStore.Load().Appearance);
        TrayIcons.TaskbarChanged();
        if (_state != AppState.Recording) _notifyIcon.Icon = TrayIcons.For(_state);
        _appWindow?.ApplyTheme();
    }

    private void OnWindowSaved()
    {
        var fresh = ConfigStore.Load();
        if (fresh.Appearance != _config.Appearance) ApplyTheme();

        if (_pipeline.IsRecording || _state == AppState.Transcribing)
        {
            if (_pendingConfig is null)
            {
                ShowBalloon("Noforgetti", L.T(
                    "Settings saved. They take effect when the current meeting is done.",
                    "Einstellungen gespeichert. Sie gelten, sobald das aktuelle Meeting fertig ist."), ToolTipIcon.Info);
            }

            _pendingConfig = fresh;
            return;
        }

        ApplyConfig(fresh);
    }

    private void ApplyConfig(AppConfig config)
    {
        _pendingConfig = null;
        StopServices();
        _config = config;
        StartServices();
        _updates.SetAutomatic(_config.Updates.CheckAutomatically);
        Log.Info("Settings applied.");
    }

    private void OnUpdateAvailable(UpdateInfo update)
    {
        _updateItem.Text = L.T($"Install update {update.Version}", $"Update {update.Version} installieren");
        _updateItem.Visible = true;
        ShowBalloon(
            L.T($"Noforgetti {update.Version} is available", $"Noforgetti {update.Version} ist verfügbar"),
            L.T("Click here to install it. Your settings and transcripts stay as they are.",
                "Hier klicken zum Installieren. Einstellungen und Transkripte bleiben erhalten."),
            ToolTipIcon.Info,
            InstallUpdate,
            L.T("Install", "Installieren"));
    }

    /// <summary>Downloads and verifies the update, hands over to it and quits. Never during a meeting.</summary>
    private async void InstallUpdate()
    {
        var update = _updates.Available;
        if (update is null || !_updateItem.Enabled) return;

        if (_pipeline.IsRecording || _state == AppState.Transcribing)
        {
            _installUpdateWhenIdle = true;
            ShowBalloon("Noforgetti", L.T(
                "The update will be installed as soon as the current meeting is done.",
                "Das Update wird installiert, sobald das aktuelle Meeting fertig ist."), ToolTipIcon.Info);
            return;
        }

        _updateItem.Enabled = false;
        try
        {
            var progress = new Progress<int>(percent =>
                SetState(_state, L.T($"Downloading update… {percent} %", $"Lade Update… {percent} %")));
            var installer = await _updates.DownloadAsync(update, progress, CancellationToken.None);

            Log.Info($"Handing over to the {update.Version} installer.");
            Process.Start(new ProcessStartInfo(installer, "--install --silent") { UseShellExecute = false, CreateNoWindow = true });
            ExitThread();
        }
        catch (Exception ex)
        {
            Log.Error("Update failed", ex);
            _updateItem.Enabled = true;
            OnFailed(L.T($"Update failed: {ex.Message}", $"Update fehlgeschlagen: {ex.Message}"));
        }
    }

    private void CopyConsentNotice()
    {
        try
        {
            Clipboard.SetText(_config.Privacy.ConsentNotice);
            ShowBalloon("Noforgetti", L.T(
                "Consent notice copied. Paste it into the meeting chat.",
                "Hinweis kopiert. Füge ihn in den Meeting-Chat ein."), ToolTipIcon.Info);
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not copy the consent notice: {ex.Message}");
        }
    }

    /// <summary>--start-recording / --stop-recording / --toggle-recording from another Noforgetti.exe.</summary>
    private void OnRemoteCommand(string command)
    {
        Log.Info($"Remote command: {command}");
        var recording = _pipeline.IsRecording;
        if (command == RemoteControl.Toggle
            || (command == RemoteControl.Start && !recording)
            || (command == RemoteControl.Stop && recording))
        {
            ToggleRecording();
        }
    }

    private void ToggleRecording()
    {
        if (_pipeline.IsRecording)
        {
            _manualRecording = false;
            _monitor.OverrideState(false);
            _pipeline.StopRecording();
            CloseCard();
        }
        else
        {
            _manualRecording = true;
            _monitor.OverrideState(true);
            _pipeline.StartRecording();
            if (_pipeline.IsRecording) ShowCard(_pipeline.CurrentTitle, ask: false);
        }
    }

    /// <summary>
    /// A call was detected. Titles on the never list are left alone, "Manual" waits for the user,
    /// everything else starts recording right away so the beginning is never lost; "Ask" then
    /// lets the user keep or discard it on the card.
    /// </summary>
    private void OnCallStarted()
    {
        var title = MeetingTitleResolver.Resolve(_monitor.Source, _config.Detection);
        var settings = _config.Recording;

        if (Listed(settings.NeverRecordTitles, title))
        {
            Log.Info("Call detected; not recorded because the meeting is on the never-record list.");
            return;
        }

        var always = Listed(settings.AlwaysRecordTitles, title);
        if (!always && settings.StartMode.Equals("Manual", StringComparison.OrdinalIgnoreCase))
        {
            Log.Info("Call detected; recording starts only by hand.");
            return;
        }

        _pipeline.StartRecording(title);
        if (!_pipeline.IsRecording) return;

        var ask = !always && !settings.StartMode.Equals("Always", StringComparison.OrdinalIgnoreCase);
        ShowCard(title, ask, MeetingTitleResolver.DetectedCaption(_monitor.Source));
    }

    private static bool Listed(List<string> titles, string title) =>
        titles.Any(entry => entry.Equals(title, StringComparison.OrdinalIgnoreCase));

    private void ShowCard(string title, bool ask, string? caption = null)
    {
        CloseCard();
        if (!ask && !_config.Recording.ShowRecordingIndicator) return;

        var card = new CallCard(title, ask, _config.Privacy.ShowConsentReminder, caption);
        card.KeepRequested += remember =>
        {
            if (remember) Remember(title, always: true);
            if (!_config.Recording.ShowRecordingIndicator) CloseCard();
        };
        card.DiscardRequested += remember =>
        {
            if (remember) Remember(title, always: false);
            if (_manualRecording)
            {
                _manualRecording = false;
                _monitor.OverrideState(false);
            }

            _pipeline.DiscardRecording();
            CloseCard();
        };
        card.StopRequested += () =>
        {
            if (_manualRecording)
            {
                _manualRecording = false;
                _monitor.OverrideState(false);
            }

            _pipeline.StopRecording();
            CloseCard();
        };
        card.CopyConsentRequested += CopyConsentNotice;
        _card = card;
        card.Show();
    }

    private void CloseCard()
    {
        var card = _card;
        _card = null;
        if (card is null || card.IsDisposed) return;

        // Often called from one of the card's own buttons: hide now, dispose once the click is done.
        card.Hide();
        card.BeginInvoke(card.Dispose);
    }

    /// <summary>"Don't ask again for this meeting": the answer goes on the matching list and off the other.</summary>
    private void Remember(string title, bool always)
    {
        var settings = _config.Recording;
        var (add, remove) = always ? (settings.AlwaysRecordTitles, settings.NeverRecordTitles) : (settings.NeverRecordTitles, settings.AlwaysRecordTitles);
        remove.RemoveAll(entry => entry.Equals(title, StringComparison.OrdinalIgnoreCase));
        if (!Listed(add, title)) add.Add(title);
        ConfigStore.Save(_config);
        _appWindow?.Bridge.Reload(ConfigStore.Load());
        Log.Info(always ? "Meeting added to the always-record list." : "Meeting added to the never-record list.");
    }

    private void TogglePause()
    {
        _monitor.IsPaused = _pauseItem.Checked;

        if (_monitor.IsPaused)
        {
            SetState(AppState.Paused, L.T("Monitoring paused", "Überwachung pausiert"));
        }
        else
        {
            _monitor.OverrideState(_pipeline.IsRecording);
            SetState(_pipeline.IsRecording ? AppState.Recording : AppState.Idle, L.T("Watching for calls", "Wartet auf Calls"));
        }
    }

    private void ImportAudioFile()
    {
        using var dialog = new OpenFileDialog
        {
            Title = L.T("Choose a recording to transcribe", "Aufnahme zum Transkribieren auswählen"),
            Filter = L.T("Audio files", "Audiodateien") + "|*.wav;*.mp3;*.m4a;*.aiff;*.wma|" + L.T("All files", "Alle Dateien") + "|*.*",
            InitialDirectory = Directory.Exists(_pipeline.RecordingsDirectory)
                ? _pipeline.RecordingsDirectory
                : Environment.GetFolderPath(Environment.SpecialFolder.MyMusic),
        };

        if (dialog.ShowDialog() == DialogResult.OK) _pipeline.EnqueueExisting(dialog.FileName);
    }

    private void OnStateChanged(AppState state, string status)
    {
        // The deferred actions below check _state, so it must already say "idle" here.
        if (state == AppState.Idle) _state = state;

        if (state == AppState.Idle && _exitWhenIdle && !_pipeline.IsRecording)
        {
            ExitGracefully();
            return;
        }
        if (state == AppState.Idle && _pendingConfig is not null && !_pipeline.IsRecording)
        {
            ApplyConfig(_pendingConfig);
            return;
        }

        if (state == AppState.Idle && _installUpdateWhenIdle && !_pipeline.IsRecording)
        {
            _installUpdateWhenIdle = false;
            InstallUpdate();
            return;
        }

        // Pause is a UI-level state and must not be overwritten by pipeline idle reports.
        if (_monitor.IsPaused && state == AppState.Idle) return;

        SetState(state, status);

        if (state is AppState.Idle or AppState.Error && !_pipeline.IsRecording) CloseCard();
        if (state != AppState.Recording) return;

        // The card already shows the recording and offers the consent notice. Without a card (the
        // indicator is switched off) a short reminder is the only sign that a recording started.
        if (_card is null && _config.Privacy.ShowConsentReminder)
        {
            ShowBalloon(L.T("Recording – please tell the participants", "Aufnahme läuft – bitte Teilnehmer informieren"), status, ToolTipIcon.None);
        }
    }

    private void OnNoteWritten(string path)
    {
        _lastNotePath = path;
        if (_window is { IsDisposed: false }) _window.History.Reload();
        _appWindow?.Bridge.NotifyHistoryChanged();
        ShowBalloon(L.T("Meeting note saved", "Meeting-Notiz gespeichert"), NoteTitle(path), ToolTipIcon.Info, () => ShowWindow(MainPage.History));

        // OpenAI requires express consent before the ChatGPT plan is used in the background.
        var allowed = !_config.Summary.Provider.Equals("ChatGPT", StringComparison.OrdinalIgnoreCase) || _config.Summary.ChatGptBackgroundConsent;
        if (_config.Summary.AutoSummarize && allowed) _ = SummarizeAfterMeetingAsync(path);
    }

    /// <summary>Optional automatic summary; failures are reported but never touch the transcript.</summary>
    private async Task SummarizeAfterMeetingAsync(string notePath)
    {
        try
        {
            var service = new Summaries.SummaryService(_config.Summary);
            await Task.Run(() => service.SummarizeAsync(notePath, progress: null, CancellationToken.None));
            if (_window is { IsDisposed: false }) _window.History.Reload();
            _appWindow?.Bridge.NotifyHistoryChanged();
            if (_config.Summary.OpenWhenDone) Editor.Open(notePath);
            else ShowBalloon(L.T("Summary ready", "Zusammenfassung fertig"), NoteTitle(notePath), ToolTipIcon.Info, () => Editor.Open(notePath));
        }
        catch (Exception ex)
        {
            Log.Warn($"Automatic summary failed: {ex.Message}");
            ShowBalloon(L.T("Summary failed", "Zusammenfassung fehlgeschlagen"), ex.Message, ToolTipIcon.Warning, () => ShowWindow(MainPage.Summary), L.T("Settings", "Einstellungen"));
        }
    }

    private void OnFailed(string message)
    {
        SetState(AppState.Error, message);
        ShowBalloon(L.T("Noforgetti problem", "Noforgetti-Problem"), message, ToolTipIcon.Error);
    }

    private void SetState(AppState state, string status)
    {
        _state = state;
        _status = status;
        _statusItem.Text = status;
        _toggleRecordingItem.Text = _pipeline.IsRecording
            ? L.T("Stop recording now", "Aufnahme jetzt beenden")
            : L.T("Start recording now", "Aufnahme jetzt starten");
        _notifyIcon.Icon = TrayIcons.For(state);
        _recordingSince = state == AppState.Recording ? _recordingSince ?? DateTime.Now : null;
        AnimateRecording(state == AppState.Recording);
        RefreshWindowSoon();
        UpdateTooltip();
    }

    private DateTime? _recordingSince;

    /// <summary>"Noforgetti – Ready", "– Recording (12:34)", "– Automatic recording paused", else the status.</summary>
    private void UpdateTooltip()
    {
        var text = _state switch
        {
            AppState.Recording => L.T("Recording", "Aufnahme läuft") + (_recordingSince is { } since ? $" ({Clock(DateTime.Now - since)})" : ""),
            AppState.Paused => L.T("Automatic recording paused", "Automatik pausiert"),
            AppState.Idle when _status == L.T("Watching for calls", "Wartet auf Calls") => L.T("Ready", "Bereit"),
            _ => _status,
        };
        var tooltip = $"Noforgetti – {text}";
        // The shell truncates NotifyIcon tooltips beyond 63 characters.
        _notifyIcon.Text = tooltip.Length > 63 ? tooltip[..62] + "…" : tooltip;
    }

    private static string Clock(TimeSpan t) => t.TotalHours >= 1 ? $"{(int)t.TotalHours}:{t.Minutes:00}:{t.Seconds:00}" : $"{t.Minutes}:{t.Seconds:00}";

    // The window shows the status too (download progress, transcribing): a fresh state for it,
    // at most about three times a second however often the status changes.
    private System.Windows.Forms.Timer? _windowRefresh;

    private void RefreshWindowSoon()
    {
        if (_appWindow is null || _appWindow.IsDisposed) return;
        if (_windowRefresh is null)
        {
            _windowRefresh = new System.Windows.Forms.Timer { Interval = 300 };
            _windowRefresh.Tick += (_, _) =>
            {
                _windowRefresh.Stop();
                if (_appWindow is { IsDisposed: false }) _appWindow.Bridge.SendState();
            };
        }

        if (!_windowRefresh.Enabled) _windowRefresh.Start();
    }

    // While recording, the bars in the tray icon move (about 9 frames a second; the shell only
    // swaps the icon, nothing is redrawn).
    private System.Windows.Forms.Timer? _animation;
    private int _frame;

    private void AnimateRecording(bool on)
    {
        if (!on)
        {
            _animation?.Stop();
            return;
        }

        if (_animation is null)
        {
            _animation = new System.Windows.Forms.Timer { Interval = 110 };
            _animation.Tick += (_, _) =>
            {
                var frames = TrayIcons.RecordingFrames;
                _notifyIcon.Icon = frames[_frame++ % frames.Count];
                if (_frame % 9 == 0) UpdateTooltip(); // about once a second, for the running time
            };
        }

        _animation.Start();
    }

    /// <summary>"2026-12-14 1151 Weekly sync.md" becomes "Weekly sync" for notices.</summary>
    private static string NoteTitle(string path) =>
        System.Text.RegularExpressions.Regex.Replace(Path.GetFileNameWithoutExtension(path), @"^\d{4}-\d{2}-\d{2}( \d{4})? ", "");

    /// <summary>
    /// A short notice in Noforgetti's own look (see <see cref="NoticeCard"/>), above the recording
    /// pill when that is showing. One at a time: a new notice replaces the old one.
    /// </summary>
    private void ShowBalloon(string title, string message, ToolTipIcon icon, Action? onClick = null, string? action = null)
    {
        if (!_config.ShowNotifications) return;

        if (_notice is { IsDisposed: false }) _notice.Close();
        var kind = icon switch
        {
            ToolTipIcon.Error => NoticeKind.Error,
            ToolTipIcon.Warning => NoticeKind.Warning,
            _ => NoticeKind.Info,
        };
        var notice = new NoticeCard(title, message, kind, onClick is null ? null : action ?? L.T("Open", "Öffnen"), onClick);
        if (_card is { Visible: true }) notice.BottomOffset = _card.Height + 8;
        notice.FormClosed += (_, _) => { if (_notice == notice) _notice = null; };
        _notice = notice;
        notice.ShowNotice();
    }

    private void OpenLastNote()
    {
        if (_lastNotePath is not null && File.Exists(_lastNotePath) && AppWindow.Available())
        {
            ShowWindow(MainPage.History, _lastNotePath);
            return;
        }

        if (_lastNotePath is not null && File.Exists(_lastNotePath)) OpenPath(_lastNotePath);
        else OpenPath(_config.Vault.Root);
    }

    private static void OpenPath(string path)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(path) || (!File.Exists(path) && !Directory.Exists(path)))
            {
                MessageBox.Show($"{L.T("Not found", "Nicht gefunden")}:\n{path}", "Noforgetti", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }

            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Log.Error($"Could not open '{path}'", ex);
        }
    }

    /// <summary>
    /// Quit because an installer asked: at once when idle; during a meeting only after it has
    /// been recorded and transcribed, so an update never splits a recording. A staged update
    /// (left by an installer that found us busy) is started on the way out.
    /// </summary>
    private void ExitGracefully()
    {
        if (_pipeline.IsRecording || _state == AppState.Transcribing)
        {
            Log.Info("Installer asked to quit; finishing the current meeting first.");
            _exitWhenIdle = true;
            return;
        }

        Log.Info(_restartWhenIdle ? "Restarting." : "Exit requested by installer.");
        if (File.Exists(Installer.StagedUpdateExe))
        {
            Log.Info("Starting the staged update.");
            Process.Start(new ProcessStartInfo(Installer.StagedUpdateExe, "--install --silent") { UseShellExecute = false, CreateNoWindow = true });
        }
        else if (_restartWhenIdle)
        {
            Process.Start(new ProcessStartInfo(Environment.ProcessPath!, "--restarted") { UseShellExecute = false });
        }

        ExitThread();
    }

    /// <summary>After a language change. Waits for a running meeting like an update does.</summary>
    private void Restart()
    {
        _restartWhenIdle = true;
        if (_pipeline.IsRecording || _state == AppState.Transcribing)
        {
            ShowBalloon(L.T("Restart after the meeting", "Neustart nach dem Meeting"),
                L.T("Noforgetti restarts in the new language once this meeting is saved.",
                    "Noforgetti startet in der neuen Sprache neu, sobald dieses Meeting gespeichert ist."), ToolTipIcon.Info);
        }

        ExitGracefully();
    }

    private void ExitApplication()
    {
        if (_pipeline.IsRecording)
        {
            var answer = MessageBox.Show(
                L.T("A meeting is being recorded. Stop and transcribe it before exiting?",
                    "Gerade wird ein Meeting aufgenommen. Vor dem Beenden stoppen und transkribieren?"),
                "Noforgetti",
                MessageBoxButtons.YesNoCancel,
                MessageBoxIcon.Question);

            if (answer == DialogResult.Cancel) return;
            if (answer == DialogResult.Yes) _pipeline.StopRecording();
        }

        ExitThread();
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            Log.Info($"Noforgetti shutting down (state: {_state}).");
            _card?.Dispose();
            _notice?.Dispose();
            _notifyIcon.Visible = false;

            Microsoft.Win32.SystemEvents.UserPreferenceChanged -= _themeChanged;
            Microsoft.Win32.SystemEvents.DisplaySettingsChanged -= _displayChanged;
            _animation?.Dispose();
            _windowRefresh?.Dispose();
            StopServices();
            _window?.Dispose();
            _appWindow?.Dispose(); // lets Program wait for its browser, so a restart finds the folder free
            _updates.Dispose();
            _remoteControl.Dispose();
            _exitSignal.Dispose();
            _notifyIcon.Dispose();
            TrayIcons.DisposeAll();
        }

        base.Dispose(disposing);
    }
}
