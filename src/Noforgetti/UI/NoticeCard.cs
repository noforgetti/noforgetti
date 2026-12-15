using System.Drawing.Drawing2D;
using System.Runtime.Versioning;
using Noforgetti.Infrastructure;

namespace Noforgetti.UI;

internal enum NoticeKind { Info, Warning, Error }

/// <summary>
/// A short notice in Noforgetti's own look ("Note saved", "Update available", a problem) instead
/// of a Windows notification: one line of title, at most three lines of text, at most one action.
/// It closes itself after a few seconds, but not while the mouse is on it.
/// </summary>
[SupportedOSPlatform("windows")]
internal sealed class NoticeCard : CornerPopup
{
    private const int CardWidth = 340;

    private readonly System.Windows.Forms.Timer _close = new();

    public NoticeCard(string title, string message, NoticeKind kind, string? actionText, Action? action)
    {
        _close.Interval = kind == NoticeKind.Info ? 7_000 : 15_000;
        _close.Tick += (_, _) => Close();

        var inner = LogicalToDeviceUnits(CardWidth - 16 - 16 - 22 - 26);
        var marker = new Marker(kind) { Size = new Size(LogicalToDeviceUnits(10), LogicalToDeviceUnits(10)), Margin = new Padding(0, LogicalToDeviceUnits(6), 12, 0) };
        var heading = OneLine(title, Theme.Heading, Theme.Text, inner);

        var text = MakeLabel(Shorten(message), Theme.Small, Theme.Subtle, inner);
        text.Margin = new Padding(0, 2, 0, 0);
        var content = Stack(heading, text);

        if (actionText is not null && action is not null)
        {
            var link = Link(actionText);
            link.Margin = new Padding(0, 8, 0, 0);
            link.LinkClicked += (_, _) =>
            {
                action();
                Close();
            };
            content.Controls.Add(link);
        }

        var close = new IconButton(Theme.Glyph.Cancel)
        {
            Size = new Size(LogicalToDeviceUnits(26), LogicalToDeviceUnits(26)),
            BackColor = Theme.Card,
            Margin = new Padding(4, 0, 0, 0),
        };
        close.Click += (_, _) => Close();

        var row = Row(marker, content, close);
        row.Location = new Point(LogicalToDeviceUnits(16), LogicalToDeviceUnits(12));
        Controls.Add(row);
        ClientSize = new Size(LogicalToDeviceUnits(CardWidth), row.PreferredSize.Height + LogicalToDeviceUnits(24));

        // Keep it while the user is reading it.
        foreach (var control in AllControls(this))
        {
            control.MouseEnter += (_, _) => _close.Stop();
            control.MouseLeave += (_, _) => _close.Start();
        }
    }

    public void ShowNotice()
    {
        PlaceInCorner();
        Show();
        _close.Start();
    }

    /// <summary>Three lines at most: a notice is a pointer, the details belong in the window or the log.</summary>
    internal static string Shorten(string message)
    {
        const int Max = 120;
        var single = message.ReplaceLineEndings(" ").Trim();
        return single.Length <= Max ? single : single[..(Max - 1)].TrimEnd() + "…";
    }

    private static IEnumerable<Control> AllControls(Control parent)
    {
        yield return parent;
        foreach (Control child in parent.Controls)
        {
            foreach (var nested in AllControls(child)) yield return nested;
        }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing) _close.Dispose();
        base.Dispose(disposing);
    }

    private sealed class Marker(NoticeKind kind) : Control
    {
        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            e.Graphics.Clear(Theme.Card);
            var color = kind switch
            {
                NoticeKind.Error => Theme.Recording,
                NoticeKind.Warning => Theme.Warning,
                _ => Theme.Accent,
            };
            using var brush = new SolidBrush(color);
            e.Graphics.FillEllipse(brush, 0, 0, Width - 1, Height - 1);
        }
    }
}
