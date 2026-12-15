using System.Drawing.Drawing2D;
using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.Infrastructure;

namespace Noforgetti.UI;

/// <summary>What the setup window ended with.</summary>
internal enum SetupResult { Cancelled, Installed, RunPortable, Failed }

/// <summary>Shared frame for setup and uninstall: logo header, a content area, buttons at the bottom.</summary>
[SupportedOSPlatform("windows")]
internal abstract class WizardForm : Form
{
    protected readonly Label Heading = new() { Font = Theme.PageTitle, ForeColor = Theme.Text, AutoSize = true, Location = new Point(40, 112), BackColor = Theme.Card };
    protected readonly FlowLayoutPanel Body = new()
    {
        FlowDirection = FlowDirection.TopDown,
        WrapContents = false,
        Location = new Point(40, 160),
        Size = new Size(560, 240),
        BackColor = Theme.Card,
    };
    protected readonly FlowLayoutPanel Footer = new()
    {
        FlowDirection = FlowDirection.RightToLeft,
        Dock = DockStyle.Bottom,
        Height = 68,
        Padding = new Padding(0, 16, 32, 0),
        BackColor = Theme.Window,
    };

    protected WizardForm(string title)
    {
        Text = title;
        Font = Theme.Body;
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        ClientSize = new Size(640, 480);
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        MinimizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Theme.Card;
        Icon = TrayIcons.App;

        var logo = new PictureBox
        {
            Image = TrayIcons.DrawMark(LogicalToDeviceUnits(56)),
            SizeMode = PictureBoxSizeMode.Zoom,
            Bounds = new Rectangle(40, 32, 56, 56),
        };
        var name = new Label { Text = "Noforgetti", Font = new Font("Segoe UI Semibold", 15f), ForeColor = Theme.Text, AutoSize = true, Location = new Point(108, 36) };
        var version = WebsiteLink.Create($"Version {Installer.CurrentVersion} · ");
        version.Font = Theme.Body;
        version.BackColor = Theme.Card;
        version.Location = new Point(110, 66);

        Footer.Paint += (_, e) =>
        {
            using var pen = new Pen(Theme.CardBorder);
            e.Graphics.DrawLine(pen, 0, 0, Footer.Width, 0);
        };

        Controls.AddRange([logo, name, version, Heading, Body, Footer]);
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.StyleWindow(this);
    }

    protected void SetButtons(params Button[] buttons)
    {
        Footer.Controls.Clear();
        foreach (var button in buttons)
        {
            button.Margin = new Padding(8, 0, 0, 0);
            Footer.Controls.Add(button);
        }
    }

    protected void SetBody(params Control[] controls)
    {
        Body.Controls.Clear();
        foreach (var control in controls) Body.Controls.Add(control);
    }

    protected static Label Paragraph(string text, Color? color = null) => new()
    {
        Text = text,
        AutoSize = true,
        MaximumSize = new Size(560, 0),
        ForeColor = color ?? Theme.Text,
        BackColor = Theme.Card,
        Margin = new Padding(0, 0, 0, 10),
    };

    protected static Control Option(ToggleSwitch toggle, string text)
    {
        toggle.BackColor = Theme.Card;
        var row = new FlowLayoutPanel { AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, WrapContents = false, BackColor = Theme.Card, Margin = new Padding(0, 4, 0, 4) };
        var label = new Label { Text = text, AutoSize = true, Margin = new Padding(10, 2, 0, 0), BackColor = Theme.Card, Cursor = Cursors.Hand };
        label.Click += (_, _) => toggle.Checked = !toggle.Checked;
        row.Controls.AddRange([toggle, label]);
        return row;
    }

    protected static Control Busy(Label status)
    {
        var panel = new FlowLayoutPanel { FlowDirection = FlowDirection.TopDown, AutoSize = true, WrapContents = false, BackColor = Theme.Card };
        status.AutoSize = true;
        status.ForeColor = Theme.Subtle;
        status.BackColor = Theme.Card;
        panel.Controls.Add(status);
        panel.Controls.Add(new IndeterminateBar { Size = new Size(560, 6), Margin = new Padding(0, 12, 0, 0) });
        return panel;
    }
}

/// <summary>The installer users see when they double-click the downloaded Noforgetti.exe.</summary>
[SupportedOSPlatform("windows")]
internal sealed class SetupWindow : WizardForm
{
    private readonly ToggleSwitch _autostart = new() { Checked = true };
    private readonly ToggleSwitch _desktop = new();
    private readonly ToggleSwitch _launch = new() { Checked = true };
    private readonly string? _installed;

    public SetupWindow() : this(Installer.InstalledVersion)
    {
    }

    /// <param name="installedVersion">Injected for screenshots; normally read from the installed exe.</param>
    internal SetupWindow(string? installedVersion) : base(L.T("Noforgetti Setup", "Noforgetti Setup"))
    {
        _installed = installedVersion;
        if (_installed is not null)
        {
            _autostart.Checked = StartupRegistration.IsEnabled;
            _desktop.Checked = Installer.HasDesktopShortcut;
        }

        ShowWelcome();
    }

    public SetupResult Result { get; private set; } = SetupResult.Cancelled;

    private void ShowWelcome()
    {
        Heading.Text = _installed is null
            ? L.T("Install Noforgetti", "Noforgetti installieren")
            : L.T($"Update Noforgetti {_installed} to {Installer.CurrentVersion}", $"Noforgetti {_installed} auf {Installer.CurrentVersion} aktualisieren");

        SetBody(
            Paragraph("✓  " + L.T("Notices calls in Teams, Zoom, Meet, 3CX, WhatsApp and more", "Erkennt Anrufe in Teams, Zoom, Meet, 3CX, WhatsApp und mehr")),
            Paragraph("✓  " + L.T("Transcribes on this PC – nothing is uploaded", "Transkribiert auf diesem PC, nichts wird hochgeladen")),
            Paragraph("✓  " + L.T("History with playback, summaries if you want them", "Verlauf mit Wiedergabe, auf Wunsch mit Zusammenfassung")),
            new Panel { Height = 8, Width = 10, BackColor = Theme.Card },
            Option(_autostart, L.T("Start with Windows", "Mit Windows starten")),
            Option(_desktop, L.T("Shortcut on the desktop", "Verknüpfung auf dem Desktop")),
            Paragraph(L.T(@"Installed for you only, no administrator rights needed: %LOCALAPPDATA%\Programs\Noforgetti",
                          @"Nur für dich installiert, ohne Administratorrechte: %LOCALAPPDATA%\Programs\Noforgetti"), Theme.Subtle));

        var install = Buttons.Primary(_installed is null ? L.T("Install", "Installieren") : L.T("Update", "Aktualisieren"));
        install.Click += async (_, _) => await InstallAsync();
        var cancel = Buttons.Secondary(L.T("Cancel", "Abbrechen"));
        cancel.Click += (_, _) => Close();
        var portable = Buttons.Secondary(L.T("Run without installing", "Ohne Installation starten"));
        portable.Click += (_, _) => { Result = SetupResult.RunPortable; Close(); };

        SetButtons(install, cancel, portable);
        AcceptButton = install;
        CancelButton = cancel;
        Shown += (_, _) => install.Focus();
    }

    private async Task InstallAsync()
    {
        Heading.Text = _installed is null ? L.T("Installing…", "Wird installiert…") : L.T("Updating…", "Wird aktualisiert…");
        var status = new Label { Text = L.T("Preparing…", "Wird vorbereitet…") };
        SetBody(Busy(status));
        SetButtons();
        ControlBox = false;

        var options = new InstallOptions(_autostart.Checked, _desktop.Checked, LaunchAfterwards: false);
        var progress = new Progress<string>(text => status.Text = text);
        var (outcome, message) = await Task.Run(() => Installer.Install(options, progress));

        ControlBox = true;
        Result = outcome == InstallOutcome.Failed ? SetupResult.Failed : SetupResult.Installed;
        ShowDone(outcome, message);
    }

    private void ShowDone(InstallOutcome outcome, string message)
    {
        Heading.Text = outcome switch
        {
            InstallOutcome.Installed => L.T("All set", "Fertig"),
            InstallOutcome.Staged => L.T("Update scheduled", "Update vorgemerkt"),
            _ => L.T("Installation failed", "Installation fehlgeschlagen"),
        };

        var controls = new List<Control> { Paragraph(message) };
        if (outcome == InstallOutcome.Installed)
        {
            controls.Add(Paragraph(L.T(
                "Noforgetti now waits in the system tray. Take a call in Teams, Zoom, 3CX, WhatsApp or one of many other apps, and recording starts on its own. Uninstall any time under Settings > Apps.",
                "Noforgetti wartet jetzt im Infobereich der Taskleiste. Sobald du in Teams, Zoom, 3CX, WhatsApp oder einer anderen App telefonierst, startet die Aufnahme von selbst. Deinstallieren kannst du jederzeit unter Einstellungen > Apps."), Theme.Subtle));
            controls.Add(Option(_launch, L.T("Start Noforgetti now", "Noforgetti jetzt starten")));
        }

        SetBody([.. controls]);

        var done = Buttons.Primary(L.T("Finish", "Fertig"));
        done.Click += (_, _) =>
        {
            if (outcome == InstallOutcome.Installed && _launch.Checked) Installer.Launch();
            Close();
        };
        SetButtons(done);
        AcceptButton = done;
        done.Focus();
    }
}

/// <summary>Shown by "Uninstall" in Windows Settings > Apps.</summary>
[SupportedOSPlatform("windows")]
internal sealed class UninstallWindow : WizardForm
{
    private readonly ToggleSwitch _removeData = new();

    public UninstallWindow() : this(ConfigStore.Exists ? ConfigStore.Load().Vault.Root : "", Installer.AppDataSize())
    {
    }

    /// <param name="transcripts">Injected for screenshots; normally the configured transcript folder.</param>
    internal UninstallWindow(string transcripts, long size) : base(L.T("Uninstall Noforgetti", "Noforgetti deinstallieren"))
    {
        Heading.Text = L.T("Remove Noforgetti?", "Noforgetti entfernen?");

        SetBody(
            Paragraph(L.T("Noforgetti is removed from this PC, including its autostart entry and shortcuts.",
                          "Noforgetti wird von diesem PC entfernt, samt Autostart und Verknüpfungen.")),
            Paragraph(transcripts.Length > 0
                ? L.T($"Your transcripts stay where they are: {transcripts}", $"Deine Transkripte bleiben erhalten: {transcripts}")
                : L.T("Your transcripts stay where they are.", "Deine Transkripte bleiben erhalten."), Theme.Subtle),
            new Panel { Height = 8, Width = 10, BackColor = Theme.Card },
            Option(_removeData, L.T($"Also delete settings, logs and speech models ({Megabytes(size)})",
                                    $"Auch Einstellungen, Protokolle und Sprachmodelle löschen ({Megabytes(size)})")));

        var remove = Buttons.Primary(L.T("Uninstall", "Entfernen"));
        remove.Click += async (_, _) => await RemoveAsync();
        var cancel = Buttons.Secondary(L.T("Cancel", "Abbrechen"));
        cancel.Click += (_, _) => Close();
        SetButtons(remove, cancel);
        CancelButton = cancel;
        Shown += (_, _) => cancel.Focus();
    }

    private async Task RemoveAsync()
    {
        Heading.Text = L.T("Removing…", "Wird entfernt…");
        var status = new Label { Text = L.T("Preparing…", "Wird vorbereitet…") };
        SetBody(Busy(status));
        SetButtons();
        ControlBox = false;

        var removeData = _removeData.Checked;
        var progress = new Progress<string>(text => status.Text = text);
        var (removed, message) = await Task.Run(() => Installer.Uninstall(removeData, progress));

        ControlBox = true;
        Heading.Text = removed ? L.T("Noforgetti has been removed", "Noforgetti wurde entfernt") : L.T("Not removed", "Nicht entfernt");
        SetBody(Paragraph(message));
        var close = Buttons.Primary(L.T("Close", "Schließen"));
        close.Click += (_, _) => Close();
        SetButtons(close);
        close.Focus();
    }

    private static string Megabytes(long bytes) =>
        bytes >= 1L << 30 ? $"{bytes / (double)(1L << 30):0.#} GB" : $"{Math.Max(1, bytes >> 20)} MB";
}

/// <summary>A slim progress bar for work of unknown length, in the brand colour.</summary>
[SupportedOSPlatform("windows")]
internal sealed class IndeterminateBar : Control
{
    private readonly System.Windows.Forms.Timer _timer = new() { Interval = 16 };
    private float _position;

    public IndeterminateBar()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        BackColor = Theme.Card;
        _timer.Tick += (_, _) =>
        {
            _position = (_position + 0.012f) % 1.4f;
            Invalidate();
        };
        _timer.Start();
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(BackColor);

        using var track = Theme.Rounded(new RectangleF(0, 0, Width - 1, Height - 1), Height / 2f);
        using var trackBrush = new SolidBrush(Theme.Track);
        g.FillPath(trackBrush, track);

        var length = Width * 0.3f;
        var x = (_position - 0.3f) * Width;
        g.SetClip(track);
        using var bar = Theme.Rounded(new RectangleF(x, 0, length, Height - 1), Height / 2f);
        using var accent = new SolidBrush(Theme.Accent);
        g.FillPath(accent, bar);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing) _timer.Dispose();
        base.Dispose(disposing);
    }
}
