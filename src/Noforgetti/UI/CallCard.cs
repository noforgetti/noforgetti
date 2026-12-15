using System.Drawing.Drawing2D;
using System.Runtime.Versioning;
using Noforgetti.Infrastructure;

namespace Noforgetti.UI;

/// <summary>
/// The small card in the corner of the screen when a call starts, in Noforgetti's own look
/// instead of a Windows notification (those are hidden in Do Not Disturb and while presenting).
/// It asks whether to keep the recording that is already running, then shrinks to a pill with
/// a timer, stop and discard. It never takes focus away from the meeting app.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class CallCard : CornerPopup
{
    private const int CardWidth = 360;
    private const int PillWidth = 300;

    private readonly string _title;
    private readonly string _caption;
    private readonly DateTime _startedAt = DateTime.Now;
    private readonly bool _offerConsentNotice;
    private readonly System.Windows.Forms.Timer _clock = new() { Interval = 1000 };
    private readonly System.Windows.Forms.Timer _collapse = new() { Interval = 20_000 };
    private readonly ToggleSwitch _remember = new();
    private Label? _elapsed;

    /// <param name="caption">What was detected, e.g. "Teams call detected"; null for a manual recording.</param>
    public CallCard(string title, bool ask, bool offerConsentNotice, string? caption = null)
    {
        _title = title;
        _caption = caption ?? L.T("Call detected", "Call erkannt");
        _offerConsentNotice = offerConsentNotice;


        _clock.Tick += (_, _) => UpdateElapsed();
        _collapse.Tick += (_, _) => ShowPill();

        if (ask)
        {
            ShowQuestion();
        }
        else
        {
            ShowPill();
        }
    }

    /// <summary>Keep the recording. True: never ask again for this title.</summary>
    public event Action<bool>? KeepRequested;

    /// <summary>Delete what was recorded. True: never record this title.</summary>
    public event Action<bool>? DiscardRequested;

    public event Action? StopRequested;

    public event Action? CopyConsentRequested;

    // ---- The question ------------------------------------------------------------------------

    private void ShowQuestion()
    {
        SuspendLayout();
        Controls.Clear();
        var inner = LogicalToDeviceUnits(CardWidth - 2 * 16);

        var logo = new PictureBox
        {
            Image = TrayIcons.DrawMark(LogicalToDeviceUnits(28)),
            SizeMode = PictureBoxSizeMode.Zoom,
            Size = new Size(LogicalToDeviceUnits(28), LogicalToDeviceUnits(28)),
            Margin = new Padding(0, 2, 12, 0),
        };
        var caption = MakeLabel(_caption, Theme.Small, Theme.Subtle);
        var title = OneLine(_title, Theme.Heading, Theme.Text, inner - logo.Width - LogicalToDeviceUnits(12));
        var heading = Stack(caption, title);
        var header = Row(logo, heading);

        var question = MakeLabel(L.T("Transcribe this meeting? Recording has already started, so nothing is lost.",
                                "Dieses Meeting transkribieren? Die Aufnahme läuft schon mit, es geht nichts verloren."),
                            Theme.Small, Theme.Subtle, inner);
        question.Margin = new Padding(0, 10, 0, 12);

        var keep = Buttons.Primary(L.T("Record", "Aufnehmen"));
        keep.TabStop = false; // The card never takes focus, so no focus frame either.
        keep.Click += (_, _) =>
        {
            KeepRequested?.Invoke(_remember.Checked);
            ShowPill();
        };
        var discard = Buttons.Secondary(L.T("Don't record", "Nicht aufnehmen"));
        discard.TabStop = false;
        discard.Margin = new Padding(8, 0, 0, 0);
        discard.Click += (_, _) => DiscardRequested?.Invoke(_remember.Checked);
        var buttons = Row(keep, discard);

        _remember.BackColor = Theme.Card;
        _remember.Margin = new Padding(0, 2, 8, 0);
        var rememberLabel = MakeLabel(L.T("Don't ask again for this meeting", "Bei diesem Termin nicht mehr fragen"), Theme.Small, Theme.Subtle);
        rememberLabel.Cursor = Cursors.Hand;
        rememberLabel.Margin = new Padding(0, 4, 0, 0);
        rememberLabel.Click += (_, _) => _remember.Checked = !_remember.Checked;
        var remember = Row(_remember, rememberLabel);
        remember.Margin = new Padding(0, 12, 0, 0);

        var stack = Stack(header, question, buttons, remember);
        if (_offerConsentNotice)
        {
            var consent = Link(L.T("Copy a consent notice for the chat", "Hinweis für den Chat kopieren"));
            consent.Margin = new Padding(0, 10, 0, 0);
            consent.LinkClicked += (_, _) =>
            {
                CopyConsentRequested?.Invoke();
                consent.Text = L.T("Copied", "Kopiert");
            };
            stack.Controls.Add(consent);
        }

        stack.Location = new Point(LogicalToDeviceUnits(16), LogicalToDeviceUnits(14));
        Controls.Add(stack);
        ClientSize = new Size(LogicalToDeviceUnits(CardWidth), stack.PreferredSize.Height + LogicalToDeviceUnits(30));
        ResumeLayout(true);
        PlaceInCorner();
        _collapse.Start();
    }

    // ---- The pill ----------------------------------------------------------------------------

    /// <summary>Recording indicator: red dot, timer, title, stop and discard.</summary>
    public void ShowPill()
    {
        _collapse.Stop();
        SuspendLayout();
        Controls.Clear();

        var dot = new RecordingDot { Size = new Size(LogicalToDeviceUnits(10), LogicalToDeviceUnits(10)), Margin = new Padding(0, LogicalToDeviceUnits(9), 10, 0) };
        _elapsed = MakeLabel("0:00", Theme.Heading, Theme.Text);
        _elapsed.Margin = new Padding(0, 2, 8, 0);
        var title = OneLine(_title, Theme.Small, Theme.Subtle, LogicalToDeviceUnits(140));
        title.Margin = new Padding(0, 6, 4, 0);

        var tips = new ToolTip();
        var stop = new StopButton { Size = new Size(LogicalToDeviceUnits(30), LogicalToDeviceUnits(30)), Margin = Padding.Empty };
        stop.Click += (_, _) => StopRequested?.Invoke();
        tips.SetToolTip(stop, L.T("Stop and transcribe", "Beenden und transkribieren"));
        var discard = new IconButton(Theme.Glyph.Delete) { Size = new Size(LogicalToDeviceUnits(30), LogicalToDeviceUnits(30)), BackColor = Theme.Card, Margin = Padding.Empty };
        discard.Click += (_, _) => DiscardRequested?.Invoke(false);
        tips.SetToolTip(discard, L.T("Don't record this meeting (deletes what was recorded)", "Nicht aufnehmen (löscht das bisher Aufgenommene)"));

        var row = Row(dot, _elapsed, title, stop, discard);
        row.Location = new Point(LogicalToDeviceUnits(14), LogicalToDeviceUnits(7));
        Controls.Add(row);
        ClientSize = new Size(Math.Max(LogicalToDeviceUnits(PillWidth), row.PreferredSize.Width + LogicalToDeviceUnits(24)), LogicalToDeviceUnits(44));
        ResumeLayout(true);
        UpdateElapsed();
        _clock.Start();
        PlaceInCorner();
    }

    private void UpdateElapsed()
    {
        if (_elapsed is null) return;
        var elapsed = DateTime.Now - _startedAt;
        _elapsed.Text = elapsed.TotalHours >= 1 ? elapsed.ToString(@"h\:mm\:ss") : elapsed.ToString(@"m\:ss");
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _clock.Dispose();
            _collapse.Dispose();
        }

        base.Dispose(disposing);
    }

    /// <summary>A filled square, like the stop button of a voice recorder; an outlined one reads as a checkbox.</summary>
    private sealed class StopButton : Control
    {
        private bool _hover;

        public StopButton()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
            BackColor = Theme.Card;
            Cursor = Cursors.Hand;
            AccessibleRole = AccessibleRole.PushButton;
            AccessibleName = L.T("Stop", "Beenden");
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }

        protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }

        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(BackColor);
            if (_hover)
            {
                using var hover = new SolidBrush(Theme.ButtonHover);
                g.FillEllipse(hover, 1, 1, Width - 3, Height - 3);
            }

            var size = Width * 0.34f;
            using var square = Theme.Rounded(new RectangleF((Width - size) / 2, (Height - size) / 2, size, size), size * 0.2f);
            using var brush = new SolidBrush(Theme.Text);
            g.FillPath(brush, square);
        }
    }

    private sealed class RecordingDot : Control
    {
        public RecordingDot()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
            BackColor = Theme.Card;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            e.Graphics.Clear(BackColor);
            using var brush = new SolidBrush(Theme.Recording);
            e.Graphics.FillEllipse(brush, 0, 0, Width - 1, Height - 1);
        }
    }
}
