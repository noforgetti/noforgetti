using System.ComponentModel;
using System.Diagnostics;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.Runtime.Versioning;
using Noforgetti.Configuration;
using Noforgetti.History;
using Noforgetti.Infrastructure;

namespace Noforgetti.UI;

/// <summary>
/// The meeting history: every note Noforgetti wrote, newest first, with playback of the
/// recording and the actions people need afterwards (open, copy, summarise, delete).
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class HistoryPage : Panel
{
    private const int PageSize = 30;

    private readonly Func<AppConfig> _config;
    private readonly AudioPlayer _player = new();
    private readonly System.Windows.Forms.Timer _ticker = new() { Interval = 250 };
    private readonly TextBox _search = new() { Width = 260, Font = Theme.Body, PlaceholderText = L.T("Search meetings", "Meetings durchsuchen") };
    private readonly FlowLayoutPanel _list = new()
    {
        FlowDirection = FlowDirection.TopDown,
        WrapContents = false,
        AutoSize = true,
        AutoSizeMode = AutoSizeMode.GrowAndShrink,
        BackColor = Theme.Window,
        Margin = Padding.Empty,
    };
    private readonly Label _count = new() { AutoSize = true, ForeColor = Theme.Subtle, Margin = new Padding(0, 0, 0, 14) };
    private readonly ToolTip _tips = new();

    private List<MeetingEntry> _entries = [];
    private int _shown = PageSize;
    private MeetingCard? _playing;
    private int _cardWidth = 620;

    public HistoryPage(Func<AppConfig> config)
    {
        _config = config;
        Dock = DockStyle.Fill;
        AutoScroll = true;
        BackColor = Theme.Window;

        var transcribe = Buttons.Secondary(L.T("Transcribe a file…", "Datei transkribieren…"));
        transcribe.Click += (_, _) => TranscribeFileRequested?.Invoke();
        var folder = Buttons.Secondary(L.T("Open folder", "Ordner öffnen"));
        folder.Click += (_, _) => Open(MeetingIndex.NotesRoot(_config()) ?? _config().Vault.Root);

        var toolbar = new FlowLayoutPanel { AutoSize = true, WrapContents = false, BackColor = Theme.Window, Margin = new Padding(0, 0, 0, 12) };
        _search.Margin = new Padding(0, 6, 12, 0);
        toolbar.Controls.AddRange([_search, transcribe, folder]);
        _search.TextChanged += (_, _) => { _shown = PageSize; Render(); };

        var column = new FlowLayoutPanel
        {
            FlowDirection = FlowDirection.TopDown,
            WrapContents = false,
            AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink,
            BackColor = Theme.Window,
            Location = new Point(28, 20),
            Padding = new Padding(0, 0, 0, 24),
        };
        column.Controls.Add(new Label { Text = L.T("History", "Verlauf"), Font = Theme.PageTitle, ForeColor = Theme.Text, AutoSize = true, Margin = new Padding(0, 0, 0, 6) });
        column.Controls.Add(_count);
        column.Controls.Add(toolbar);
        column.Controls.Add(_list);
        Controls.Add(column);

        _ticker.Tick += (_, _) => _playing?.UpdateProgress(_player.Position, _player.Duration, _player.IsPlaying);
        _player.Finished += () =>
        {
            _ticker.Stop();
            _playing?.UpdateProgress(TimeSpan.Zero, TimeSpan.Zero, playing: false);
            _playing = null;
        };
    }

    /// <summary>Set by the host; when null the summarise action is hidden.</summary>
    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public Func<MeetingEntry, IProgress<string>, Task>? Summarize { get; set; }

    public event Action? TranscribeFileRequested;

    public void SetCardWidth(int width)
    {
        _cardWidth = width;
        foreach (Control control in _list.Controls) control.Width = width;
        _search.Width = Math.Max(200, width - 330);
    }

    /// <summary>Shows the given entries instead of reading the notes (screenshots for the docs).</summary>
    internal void ShowDemo(IEnumerable<MeetingEntry> entries)
    {
        _entries = [.. entries];
        Render();
    }

    public void Reload()
    {
        try
        {
            _entries = MeetingIndex.Load(_config());
        }
        catch (Exception ex)
        {
            Log.Warn($"History could not be loaded: {ex.Message}");
            _entries = [];
        }

        Render();
    }

    private void Render()
    {
        var query = _search.Text.Trim();
        var matches = _entries.Where(e => query.Length == 0
            || e.Title.Contains(query, StringComparison.CurrentCultureIgnoreCase)
            || e.Excerpt.Contains(query, StringComparison.CurrentCultureIgnoreCase)).ToList();

        _count.Text = _entries.Count == 0
            ? L.T("Meetings appear here as soon as the first one has been transcribed.", "Hier erscheinen deine Meetings, sobald das erste transkribiert ist.")
            : L.T($"{_entries.Count} meetings", $"{_entries.Count} Meetings");

        var playingKey = _player.CurrentKey;
        _list.SuspendLayout();
        foreach (var control in _list.Controls.Cast<Control>().ToArray()) control.Dispose();
        _playing = null;

        foreach (var entry in matches.Take(_shown))
        {
            var card = new MeetingCard(entry, _tips, Summarize is not null) { Width = _cardWidth };
            card.PlayClicked += () => TogglePlay(card);
            card.Seeked += fraction => Seek(card, fraction);
            card.OpenClicked += () => NoteWindow.Open(entry, _config(), Reload);
            card.CopyClicked += () => Copy(card);
            card.SummarizeClicked += () => _ = SummarizeAsync(card);
            card.DeleteClicked += () => Delete(entry);
            _list.Controls.Add(card);
            if (entry.NotePath == playingKey) _playing = card;
        }

        if (matches.Count > _shown)
        {
            var more = Buttons.Secondary(L.T("Show more", "Mehr anzeigen"));
            more.Margin = new Padding(0, 8, 0, 0);
            more.Click += (_, _) => { _shown += PageSize; Render(); };
            _list.Controls.Add(more);
        }

        _list.ResumeLayout();
    }

    private void TogglePlay(MeetingCard card)
    {
        try
        {
            if (_player.CurrentKey == card.Entry.NotePath && _player.IsPlaying)
            {
                _player.Pause();
                card.UpdateProgress(_player.Position, _player.Duration, playing: false);
                return;
            }

            if (_playing is not null && _playing != card) _playing.UpdateProgress(TimeSpan.Zero, TimeSpan.Zero, playing: false);
            _player.Play(card.Entry.NotePath, card.Entry.Segments);
            _playing = card;
            _ticker.Start();
            card.UpdateProgress(_player.Position, _player.Duration, playing: true);
        }
        catch (Exception ex)
        {
            Log.Warn($"Playback failed: {ex.Message}");
            MessageBox.Show(this, L.T($"The audio could not be played: {ex.Message}", $"Das Audio konnte nicht abgespielt werden: {ex.Message}"),
                "Noforgetti", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    private void Seek(MeetingCard card, double fraction)
    {
        if (_player.CurrentKey != card.Entry.NotePath) TogglePlay(card);
        _player.Seek(TimeSpan.FromTicks((long)(_player.Duration.Ticks * fraction)));
        card.UpdateProgress(_player.Position, _player.Duration, _player.IsPlaying);
    }

    private static void Copy(MeetingCard card)
    {
        try
        {
            Clipboard.SetText(MeetingIndex.TranscriptText(card.Entry.NotePath));
            card.FlashCopied();
        }
        catch (Exception ex)
        {
            Log.Warn($"Copy failed: {ex.Message}");
        }
    }

    private async Task SummarizeAsync(MeetingCard card)
    {
        if (Summarize is null) return;

        card.SetBusy(L.T("Summarising…", "Fasse zusammen…"));
        try
        {
            await Summarize(card.Entry, new Progress<string>(card.SetBusy));
            Reload();
        }
        catch (Exception ex)
        {
            card.SetBusy(null);
            MessageBox.Show(this, ex.Message, L.T("Summary failed", "Zusammenfassung fehlgeschlagen"), MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    private void Delete(MeetingEntry entry)
    {
        var audio = entry.Segments.SelectMany(s => s.AudioFiles).Where(File.Exists).ToList();
        var question = audio.Count > 0
            ? L.T($"Move the note \"{entry.Title}\" and its {audio.Count} audio file(s) to the Recycle Bin?",
                  $"Notiz „{entry.Title}“ und die {audio.Count} Audiodatei(en) in den Papierkorb verschieben?")
            : L.T($"Move the note \"{entry.Title}\" to the Recycle Bin?", $"Notiz „{entry.Title}“ in den Papierkorb verschieben?");

        if (MessageBox.Show(this, question, "Noforgetti", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;

        if (_player.CurrentKey == entry.NotePath)
        {
            _player.Stop();
            _ticker.Stop();
        }

        foreach (var file in audio.Prepend(entry.NotePath))
        {
            try
            {
                Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(file,
                    Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);
            }
            catch (Exception ex)
            {
                Log.Warn($"Could not delete '{file}': {ex.Message}");
            }
        }

        Log.Info($"Deleted meeting '{entry.Title}' from the history.");
        Reload();
    }

    private static void Open(string path)
    {
        try
        {
            if (File.Exists(path) || Directory.Exists(path)) Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Log.Warn($"Could not open '{path}': {ex.Message}");
        }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _ticker.Dispose();
            _player.Dispose();
            _tips.Dispose();
        }

        base.Dispose(disposing);
    }
}

/// <summary>One meeting in the history list.</summary>
[SupportedOSPlatform("windows")]
internal sealed class MeetingCard : Card
{
    private readonly Label _title;
    private readonly Label _meta;
    private readonly Label _excerpt;
    private readonly FlowLayoutPanel _actions;
    private readonly IconButton? _play;
    private readonly SeekBar? _seek;
    private readonly Label? _time;
    private readonly IconButton _copy;
    private readonly Button? _summarize;
    private readonly Label? _badge;

    public MeetingCard(MeetingEntry entry, ToolTip tips, bool canSummarize)
    {
        Entry = entry;
        SuspendLayout();   // OnLayout needs every child; adding them would trigger it early

        _title = TextLabel(entry.Title, Theme.Heading, Theme.Text);
        _meta = TextLabel(Describe(entry), Theme.Small, Theme.Subtle);
        _excerpt = TextLabel(entry.Excerpt.Length > 0 ? entry.Excerpt : L.T("No speech was detected.", "Keine Sprache erkannt."), Theme.Body, Theme.Text);
        _excerpt.AutoEllipsis = true;
        // The whole text area opens the note, like a list in a phone app.
        foreach (var label in new[] { _title, _excerpt })
        {
            label.Cursor = Cursors.Hand;
            label.Click += (_, _) => OpenClicked?.Invoke();
        }
        // One line each, cut with "…"; the full title shows on hover. Long titles never push the layout around.
        _title.AutoSize = false;
        _title.AutoEllipsis = true;
        _meta.AutoSize = false;
        _meta.AutoEllipsis = true;
        tips.SetToolTip(_title, entry.Title);
        Controls.AddRange([_title, _meta, _excerpt]);

        if (entry.HasSummary)
        {
            _badge = TextLabel(" " + L.T("Summary", "Zusammenfassung") + " ", Theme.Badge, Theme.AccentForeground);
            Controls.Add(_badge);
            _badge.BackColor = Theme.AccentSoft;   // after Add: the card paints its labels white
        }

        // GrowAndShrink: with the default GrowOnly the panel keeps WinForms' 200×100 and covers the text.
        _actions = new FlowLayoutPanel { AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, WrapContents = false, BackColor = Theme.Card, Margin = Padding.Empty };
        if (canSummarize)
        {
            // A labelled button: as a bare icon nobody found it.
            _summarize = Buttons.Secondary(entry.HasSummary ? L.T("Summarise again", "Neu zusammenfassen") : L.T("Summarise", "Zusammenfassen"));
            _summarize.Margin = new Padding(0, 0, 6, 0);
            _summarize.Click += (_, _) => SummarizeClicked?.Invoke();
            _actions.Controls.Add(_summarize);
        }

        _copy = AddAction(Theme.Glyph.Copy, L.T("Copy transcript", "Transkript kopieren"), tips, () => CopyClicked?.Invoke());

        AddAction(Theme.Glyph.OpenFile, L.T("Open note", "Notiz öffnen"), tips, () => OpenClicked?.Invoke());
        AddAction(Theme.Glyph.Delete, L.T("Delete", "Löschen"), tips, () => DeleteClicked?.Invoke());
        Controls.Add(_actions);

        if (entry.HasAudio)
        {
            _play = new IconButton(Theme.Glyph.Play) { Size = new Size(36, 36) };
            _play.Click += (_, _) => PlayClicked?.Invoke();
            tips.SetToolTip(_play, L.T("Play", "Abspielen"));
            _seek = new SeekBar { Height = 20 };
            _seek.Seeked += fraction => Seeked?.Invoke(fraction);
            _time = TextLabel($"0:00 / {Clock(entry.Duration)}", Theme.Small, Theme.Subtle);
            Controls.AddRange([_play, _seek, _time]);
        }

        Cursor = Cursors.Default;
        _ready = true;
        ResumeLayout(performLayout: true);
    }

    private readonly bool _ready;

    public MeetingEntry Entry { get; }

    public event Action? PlayClicked;
    public event Action<double>? Seeked;
    public event Action? OpenClicked;
    public event Action? CopyClicked;
    public event Action? SummarizeClicked;
    public event Action? DeleteClicked;

    public void UpdateProgress(TimeSpan position, TimeSpan duration, bool playing)
    {
        if (_play is null || _seek is null || _time is null) return;

        _play.Glyph = playing ? Theme.Glyph.Pause : Theme.Glyph.Play;
        _seek.Value = duration > TimeSpan.Zero ? position / duration : 0;
        _time.Text = $"{Clock(position)} / {Clock(duration > TimeSpan.Zero ? duration : Entry.Duration)}";
    }

    public void FlashCopied()
    {
        _copy.Glyph = Theme.Glyph.Check;
        var timer = new System.Windows.Forms.Timer { Interval = 1500 };
        timer.Tick += (_, _) => { _copy.Glyph = Theme.Glyph.Copy; timer.Dispose(); };
        timer.Start();
    }

    public void SetBusy(string? status)
    {
        if (_summarize is not null) _summarize.Enabled = status is null;
        _meta.Text = status is null ? Describe(Entry) : $"{Describe(Entry)} · {status}";
    }

    protected override void OnLayout(LayoutEventArgs e)
    {
        base.OnLayout(e);
        if (!_ready) return;

        var pad = S(16);
        _actions.Location = new Point(Width - pad - _actions.Width, S(10));
        var textWidth = Math.Max(S(120), _actions.Left - pad - S(8));

        // The badge sits after the title; the title gives way when space is short.
        var badgeWidth = _badge is null ? 0 : _badge.Width + S(8);
        var titleWidth = Math.Min(TextRenderer.MeasureText(_title.Text, _title.Font).Width + S(4), textWidth - badgeWidth);
        _title.SetBounds(pad, S(14), Math.Max(S(60), titleWidth), _title.Font.Height + S(2));
        if (_badge is not null) _badge.Location = new Point(_title.Right + S(8), _title.Top + S(2));
        _meta.SetBounds(pad, _title.Bottom + S(2), textWidth, _meta.Font.Height + S(2));

        _excerpt.AutoSize = false;
        _excerpt.SetBounds(pad, _meta.Bottom + S(8), Width - 2 * pad, S(42));
        var bottom = _excerpt.Bottom;

        if (_play is not null && _seek is not null && _time is not null)
        {
            var row = bottom + S(8);
            _play.Location = new Point(pad - S(6), row);
            _time.Location = new Point(Width - pad - _time.Width, row + (_play.Height - _time.Height) / 2);
            _seek.SetBounds(_play.Right + S(6), row + (_play.Height - _seek.Height) / 2, _time.Left - _play.Right - S(18), _seek.Height);
            bottom = _play.Bottom;
        }

        var height = bottom + S(14);
        if (Height != height) Height = height;
    }

    private IconButton AddAction(string glyph, string tip, ToolTip tips, Action onClick)
    {
        var button = new IconButton(glyph) { Size = new Size(34, 34), Margin = new Padding(2, 0, 0, 0) };
        button.Click += (_, _) => onClick();
        tips.SetToolTip(button, tip);
        _actions.Controls.Add(button);
        return button;
    }

    /// <summary>Short and relative, like a phone: "Today, 09:00", "Mon, 8 Dec, 16:00", "14 Nov 2025, 10:00".</summary>
    internal static string When(DateTime start, DateTime now)
    {
        var culture = CultureInfo.CurrentCulture;
        var time = start.ToString(L.German ? "HH:mm" : "h:mm tt", culture);
        if (start.Date == now.Date) return L.T($"Today, {time}", $"Heute, {time}");
        if (start.Date == now.Date.AddDays(-1)) return L.T($"Yesterday, {time}", $"Gestern, {time}");
        if (start.Year == now.Year) return $"{start.ToString(L.German ? "ddd, d. MMM" : "ddd, MMM d", culture)}, {time}";
        return $"{start.ToString(L.German ? "d. MMM yyyy" : "MMM d, yyyy", culture)}, {time}";
    }
    private static string Describe(MeetingEntry entry)
    {
        var when = When(entry.Start, DateTime.Now);
        var parts = new List<string> { when, Minutes(entry.Duration) };
        if (entry.Segments.Count > 1) parts.Add(L.T($"{entry.Segments.Count} recordings", $"{entry.Segments.Count} Aufnahmen"));
        return string.Join(" · ", parts);
    }

    private static string Minutes(TimeSpan duration) =>
        duration.TotalHours >= 1 ? $"{(int)duration.TotalHours} h {duration.Minutes} min" : $"{Math.Max(1, (int)Math.Round(duration.TotalMinutes))} min";

    private static string Clock(TimeSpan time) =>
        time.TotalHours >= 1 ? time.ToString(@"h\:mm\:ss") : time.ToString(@"m\:ss");
}

/// <summary>A round, flat button showing one Fluent icon.</summary>
[SupportedOSPlatform("windows")]
internal sealed class IconButton : Control
{
    private string _glyph;
    private bool _hover;

    public IconButton(string glyph)
    {
        _glyph = glyph;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        Cursor = Cursors.Hand;
        TabStop = true;
        BackColor = Theme.Card;
        AccessibleRole = AccessibleRole.PushButton;
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public string Glyph
    {
        get => _glyph;
        set { _glyph = value; Invalidate(); }
    }

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }

    protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }

    protected override void OnEnabledChanged(EventArgs e) { base.OnEnabledChanged(e); Invalidate(); }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode is Keys.Enter or Keys.Space) OnClick(EventArgs.Empty);
        base.OnKeyDown(e);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(BackColor);

        if (_hover && Enabled)
        {
            using var hover = new SolidBrush(Theme.NavHover);
            g.FillEllipse(hover, 1, 1, Width - 3, Height - 3);
        }

        TextRenderer.DrawText(g, _glyph, Theme.Icon, ClientRectangle, Enabled ? Theme.Text : Theme.Disabled,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);

        if (Focused && ShowFocusCues) ControlPaint.DrawFocusRectangle(g, ClientRectangle);
    }
}

/// <summary>A thin playback progress bar the user can click or drag to jump.</summary>
[SupportedOSPlatform("windows")]
internal sealed class SeekBar : Control
{
    private double _value;
    private bool _dragging;

    public SeekBar()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        Cursor = Cursors.Hand;
        BackColor = Theme.Card;
    }

    /// <summary>Raised with a position between 0 and 1 when the user clicks or drags.</summary>
    public event Action<double>? Seeked;

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public double Value
    {
        get => _value;
        set
        {
            if (_dragging) return;
            _value = Math.Clamp(value, 0, 1);
            Invalidate();
        }
    }

    protected override void OnMouseDown(MouseEventArgs e) { _dragging = true; MoveTo(e.X); base.OnMouseDown(e); }

    protected override void OnMouseMove(MouseEventArgs e) { if (_dragging) MoveTo(e.X); base.OnMouseMove(e); }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (_dragging)
        {
            _dragging = false;
            Seeked?.Invoke(_value);
        }

        base.OnMouseUp(e);
    }

    private void MoveTo(int x)
    {
        _value = Math.Clamp((double)x / Math.Max(1, Width), 0, 1);
        Invalidate();
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(BackColor);

        var thickness = LogicalToDeviceUnits(4);
        var y = (Height - thickness) / 2f;
        using (var track = Theme.Rounded(new RectangleF(0, y, Width - 1, thickness), thickness / 2f))
        using (var trackBrush = new SolidBrush(Theme.CardBorder))
        {
            g.FillPath(trackBrush, track);
        }

        var filled = (float)(_value * (Width - 1));
        if (filled > 1)
        {
            using var done = Theme.Rounded(new RectangleF(0, y, filled, thickness), thickness / 2f);
            using var accent = new SolidBrush(Theme.Accent);
            g.FillPath(accent, done);
        }

        var knob = LogicalToDeviceUnits(12);
        using var knobBrush = new SolidBrush(Theme.Accent);
        g.FillEllipse(knobBrush, Math.Clamp(filled - knob / 2f, 0, Width - knob), (Height - knob) / 2f, knob, knob);
    }
}
