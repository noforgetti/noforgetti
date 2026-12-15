using System.ComponentModel;
using System.Diagnostics;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using Noforgetti.Infrastructure;

namespace Noforgetti.UI;

/// <summary>"Website", linking to the project's website, after an optional prefix.</summary>
internal static class WebsiteLink
{
    public static LinkLabel Create(string prefix = "")
    {
        var lead = prefix;
        var label = L.T("Website", "Website");
        var link = new LinkLabel
        {
            Text = lead + label,
            Font = Theme.Small,
            ForeColor = Theme.Subtle,
            AutoSize = true,
            UseMnemonic = false,
            LinkArea = new LinkArea(lead.Length, label.Length),
            LinkColor = Theme.AccentForeground,
            VisitedLinkColor = Theme.AccentForeground,
            ActiveLinkColor = Theme.Accent,
            LinkBehavior = LinkBehavior.HoverUnderline,
        };
        link.LinkClicked += (_, _) => Process.Start(new ProcessStartInfo(Project.Website) { UseShellExecute = true });
        return link;
    }
}

/// <summary>A white rounded card on the grey window background.</summary>
internal class Card : Panel
{
    private Color _fill = Theme.Card;
    private Color _border = Theme.CardBorder;

    public Card()
    {
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
        BackColor = Theme.Window;
        Margin = new Padding(0, 0, 0, 4);
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public Color Fill
    {
        get => _fill;
        set
        {
            _fill = value;
            foreach (Control child in Controls)
            {
                if (child is Label or ToggleSwitch) child.BackColor = value;
            }

            Invalidate();
        }
    }

    protected override void OnControlAdded(ControlEventArgs e)
    {
        base.OnControlAdded(e);
        if (e.Control is Label or ToggleSwitch or FlowLayoutPanel) e.Control.BackColor = _fill;
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public Color Border
    {
        get => _border;
        set { _border = value; Invalidate(); }
    }

    protected int S(int value) => LogicalToDeviceUnits(value);

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(Parent?.BackColor ?? Theme.Window);

        using var path = Theme.Rounded(new RectangleF(0.5f, 0.5f, Width - 1.5f, Height - 1.5f), S(7));
        using var fill = new SolidBrush(_fill);
        using var pen = new Pen(_border);
        g.FillPath(fill, path);
        g.DrawPath(pen, path);
    }

    protected static Label TextLabel(string text, Font font, Color color) => new()
    {
        Text = text,
        Font = font,
        ForeColor = color,
        BackColor = Theme.Card,
        AutoSize = true,
        UseMnemonic = false,
    };
}

/// <summary>One setting: icon, title, explanation, and a control on the right.</summary>
internal sealed class SettingCard : Card
{
    private readonly string? _glyph;
    private readonly Label _title;
    private readonly Label? _description;
    private readonly Control? _accessory;
    private readonly bool _accessoryBelow;

    /// <param name="accessoryBelow">Put the control under the text at full width (for text boxes).</param>
    public SettingCard(string? glyph, string title, string? description, Control? accessory, bool accessoryBelow = false)
    {
        _glyph = glyph;
        _accessoryBelow = accessoryBelow;
        _title = TextLabel(title, Theme.Body, Theme.Text);
        Controls.Add(_title);

        if (description is not null)
        {
            _description = TextLabel(description, Theme.Small, Theme.Subtle);
            Controls.Add(_description);
        }

        if (accessory is not null)
        {
            _accessory = accessory;
            Controls.Add(accessory);
        }
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public string Description
    {
        set { if (_description is not null) _description.Text = value; PerformLayout(); }
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public string Title
    {
        set { _title.Text = value; PerformLayout(); }
    }

    protected override void OnEnabledChanged(EventArgs e)
    {
        base.OnEnabledChanged(e);
        _title.ForeColor = Enabled ? Theme.Text : Theme.Disabled;
        if (_description is not null) _description.ForeColor = Enabled ? Theme.Subtle : Theme.Disabled;
        Invalidate();
    }

    protected override void OnLayout(LayoutEventArgs e)
    {
        base.OnLayout(e);

        var pad = S(16);
        var textLeft = _glyph is null ? pad : S(56);
        var accessoryWidth = _accessory is null || _accessoryBelow ? 0 : _accessory.Width + S(20);
        var textWidth = Math.Max(S(80), Width - textLeft - pad - accessoryWidth);

        _title.MaximumSize = new Size(textWidth, 0);
        _title.Location = new Point(textLeft, S(13));
        var textBottom = _title.Bottom;

        if (_description is not null)
        {
            _description.MaximumSize = new Size(textWidth, 0);
            _description.Location = new Point(textLeft, _title.Bottom + S(1));
            textBottom = _description.Bottom;
        }

        if (_accessory is not null && _accessoryBelow)
        {
            _accessory.SetBounds(textLeft, textBottom + S(10), Width - textLeft - pad, _accessory.Height);
            var below = _accessory.Bottom + S(16);
            if (Height != below) Height = below;
            return;
        }

        var height = Math.Max(S(62), Math.Max(textBottom + S(13), (_accessory?.Height ?? 0) + S(26)));
        if (Height != height) Height = height;

        _accessory?.SetBounds(Width - pad - _accessory.Width, (Height - _accessory.Height) / 2, _accessory.Width, _accessory.Height);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        if (_glyph is null) return;

        e.Graphics.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;

        // Next to the text, not centred on a tall card with a text box underneath.
        var textBottom = (_description ?? _title).Bottom;
        var area = _accessoryBelow ? new Rectangle(S(16), _title.Top, S(28), textBottom - _title.Top) : new Rectangle(S(16), 0, S(28), Height);
        TextRenderer.DrawText(e.Graphics, _glyph, Theme.Icon, area,
            Enabled ? Theme.Text : Theme.Disabled, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
    }
}

/// <summary>A card that behaves like a radio button, with a title, an optional badge and a description.</summary>
internal sealed class ChoiceCard : Card
{
    private readonly Label _title;
    private readonly Label _description;
    private readonly string? _badge;
    private bool _selected;

    public ChoiceCard(string title, string? badge, string description)
    {
        _badge = badge;
        _title = TextLabel(title, Theme.Heading, Theme.Text);
        _description = TextLabel(description, Theme.Small, Theme.Subtle);
        Controls.Add(_title);
        Controls.Add(_description);
        Cursor = Cursors.Hand;
        TabStop = true;

        foreach (Control child in Controls)
        {
            child.Cursor = Cursors.Hand;
            child.Click += (_, _) => Select(true);
        }

        Click += (_, _) => Select(true);
    }

    public event EventHandler? SelectedChanged;

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public string Description
    {
        get => _description.Text;
        set
        {
            _description.Text = value;
            PerformLayout();
        }
    }

    private (int Accuracy, int Speed)? _ratings;

    /// <summary>Accuracy and speed from 1 to 5, drawn as two bars with a word, like Handy's model list.</summary>
    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public (int Accuracy, int Speed)? Ratings
    {
        get => _ratings;
        set
        {
            _ratings = value;
            PerformLayout();
            Invalidate();
        }
    }

    private static string AccuracyWord(int value) => value switch
    {
        >= 5 => L.T("very high", "sehr hoch"),
        4 => L.T("high", "hoch"),
        3 => L.T("medium", "mittel"),
        2 => L.T("low", "gering"),
        _ => L.T("very low", "sehr gering"),
    };

    private static string SpeedWord(int value) => value switch
    {
        >= 5 => L.T("very fast", "sehr schnell"),
        4 => L.T("fast", "schnell"),
        3 => L.T("medium", "mittel"),
        2 => L.T("slow", "langsam"),
        _ => L.T("very slow", "sehr langsam"),
    };

    private void DrawRatings(Graphics g, (int Accuracy, int Speed) ratings)
    {
        const TextFormatFlags flags = TextFormatFlags.NoPadding;
        var y = _description.Bottom + S(8);

        void Rating(int x, string label, int value, string word)
        {
            var labelSize = TextRenderer.MeasureText(g, label, Theme.Small, Size.Empty, flags);
            TextRenderer.DrawText(g, label, Theme.Small, new Point(x, y), Theme.Subtle, flags);

            x += Math.Max(labelSize.Width, S(76)) + S(6);
            var bar = new RectangleF(x, y + (labelSize.Height - S(6)) / 2f, S(80), S(6));
            using (var track = Theme.Rounded(bar, S(3)))
            using (var grey = new SolidBrush(Theme.CardBorder))
            {
                g.FillPath(grey, track);
            }

            using (var filled = Theme.Rounded(bar with { Width = bar.Width * Math.Clamp(value, 1, 5) / 5f }, S(3)))
            using (var accent = new SolidBrush(Theme.Accent))
            {
                g.FillPath(accent, filled);
            }

            TextRenderer.DrawText(g, word, Theme.Small, new Point(x + S(88), y), Theme.Text, flags);
        }

        // Labels draw their text a few pixels in; match the description above.
        Rating(_description.Left + S(3), L.T("Accuracy", "Genauigkeit"), ratings.Accuracy, AccuracyWord(ratings.Accuracy));
        Rating(_description.Left + S(263), L.T("Speed", "Tempo"), ratings.Speed, SpeedWord(ratings.Speed));
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public bool Selected
    {
        get => _selected;
        set
        {
            if (_selected == value) return;
            _selected = value;
            Border = value ? Theme.Accent : Theme.CardBorder;
            SelectedChanged?.Invoke(this, EventArgs.Empty);
            Invalidate();
        }
    }

    private void Select(bool value)
    {
        Focus();
        Selected = value;
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode is Keys.Space or Keys.Enter) Selected = true;
        base.OnKeyDown(e);
    }

    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }

    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }

    protected override void OnLayout(LayoutEventArgs e)
    {
        base.OnLayout(e);

        var textLeft = S(50);
        var textWidth = Width - textLeft - S(16);
        _title.Location = new Point(textLeft, S(14));
        _description.MaximumSize = new Size(textWidth, 0);
        _description.Location = new Point(textLeft, _title.Bottom + S(3));

        var height = _description.Bottom + (_ratings is null ? 0 : S(24)) + S(16);
        if (Height != height) Height = height;
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;

        if (_selected)
        {
            // A second ring makes the selected border 2 px without changing the card size.
            using var ring = Theme.Rounded(new RectangleF(1.5f, 1.5f, Width - 3.5f, Height - 3.5f), S(6));
            using var accent = new Pen(Theme.Accent);
            g.DrawPath(accent, ring);
        }

        // Radio circle.
        var size = S(18);
        var circle = new Rectangle(S(18), S(15), size, size);
        using (var pen = new Pen(_selected ? Theme.Accent : Theme.Subtle, S(1)))
        {
            g.DrawEllipse(pen, circle);
        }

        if (_selected)
        {
            using var dot = new SolidBrush(Theme.Accent);
            var inner = Rectangle.Inflate(circle, -S(5), -S(5));
            g.FillEllipse(dot, inner);
        }

        if (_ratings is { } ratings) DrawRatings(g, ratings);

        if (_badge is not null)
        {
            var textSize = TextRenderer.MeasureText(_badge, Theme.Badge);
            var badge = new Rectangle(_title.Right + S(10), _title.Top + (_title.Height - textSize.Height - S(4)) / 2,
                textSize.Width + S(10), textSize.Height + S(4));
            using var path = Theme.Rounded(badge, S(4));
            using var fill = new SolidBrush(Theme.AccentSoft);
            g.FillPath(fill, path);
            TextRenderer.DrawText(g, _badge, Theme.Badge, badge, Theme.AccentForeground,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        }

        if (Focused && ShowFocusCues)
        {
            using var focus = new Pen(Theme.Text) { DashStyle = DashStyle.Dot };
            g.DrawRectangle(focus, S(4), S(4), Width - S(9), Height - S(9));
        }
    }
}

/// <summary>An on/off switch in the Windows 11 style.</summary>
internal sealed class ToggleSwitch : CheckBox
{
    public ToggleSwitch()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        AutoSize = false;
        Size = new Size(44, 22);
        Cursor = Cursors.Hand;
        BackColor = Theme.Card;
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(BackColor);

        var track = new RectangleF(1, 1, Width - 3, Height - 3);
        using var path = Theme.Rounded(track, track.Height / 2);

        var on = Checked;
        var color = !Enabled ? Theme.Disabled : on ? Theme.Accent : Theme.Subtle;

        if (on)
        {
            using var fill = new SolidBrush(color);
            g.FillPath(fill, path);
        }
        else
        {
            using var pen = new Pen(color, LogicalToDeviceUnits(1));
            g.DrawPath(pen, path);
        }

        var knob = track.Height - LogicalToDeviceUnits(9);
        var x = on ? track.Right - knob - LogicalToDeviceUnits(5) : track.Left + LogicalToDeviceUnits(5);
        using var knobBrush = new SolidBrush(on ? Theme.ToggleThumbOn : color);
        g.FillEllipse(knobBrush, x, track.Top + (track.Height - knob) / 2, knob, knob);

        if (Focused && ShowFocusCues)
        {
            using var focus = new Pen(Theme.Text) { DashStyle = DashStyle.Dot };
            g.DrawRectangle(focus, 0, 0, Width - 1, Height - 1);
        }
    }
}

/// <summary>An entry in the left-hand navigation.</summary>
internal sealed class NavItem : Control
{
    private readonly string _glyph;
    private bool _selected;
    private bool _hover;

    public NavItem(string glyph, string text)
    {
        _glyph = glyph;
        Text = text;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        Height = 40;
        Cursor = Cursors.Hand;
        TabStop = true;
        Font = Theme.Body;
        AccessibleRole = AccessibleRole.PageTab;
    }

    [DesignerSerializationVisibility(DesignerSerializationVisibility.Hidden)]
    public bool Selected
    {
        get => _selected;
        set { _selected = value; Invalidate(); }
    }

    protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }

    protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }

    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }

    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode is Keys.Enter or Keys.Space) OnClick(EventArgs.Empty);
        base.OnKeyDown(e);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        int S(int v) => LogicalToDeviceUnits(v);
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.Clear(Parent?.BackColor ?? Theme.Window);

        var bounds = new Rectangle(S(6), S(2), Width - S(12), Height - S(4));
        if (_selected || _hover)
        {
            using var path = Theme.Rounded(bounds, S(5));
            using var fill = new SolidBrush(_selected ? Theme.NavSelected : Theme.NavHover);
            g.FillPath(fill, path);
        }

        if (_selected)
        {
            var bar = new RectangleF(bounds.Left, bounds.Top + bounds.Height / 2f - S(8), S(3), S(16));
            using var path = Theme.Rounded(bar, S(1));
            using var accent = new SolidBrush(Theme.Accent);
            g.FillPath(accent, path);
        }

        TextRenderer.DrawText(g, _glyph, Theme.Icon, new Rectangle(bounds.Left + S(12), bounds.Top, S(24), bounds.Height),
            Theme.Text, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        TextRenderer.DrawText(g, Text, Font, new Rectangle(bounds.Left + S(48), bounds.Top, bounds.Width - S(52), bounds.Height),
            Theme.Text, TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);

        if (Focused && ShowFocusCues) ControlPaint.DrawFocusRectangle(g, bounds);
    }
}

/// <summary>Flat buttons: a filled accent one for the main action, an outlined one otherwise.</summary>
internal static class Buttons
{
    public static Button Primary(string text) => Make(text, Theme.Primary, Theme.PrimaryText, Theme.Primary, Theme.PrimaryHover);

    public static Button Secondary(string text) => Make(text, Theme.Card, Theme.Text, Theme.CardBorder, Theme.ButtonHover);

    private static Button Make(string text, Color back, Color fore, Color border, Color hover)
    {
        var button = new Button
        {
            Text = text,
            FlatStyle = FlatStyle.Flat,
            BackColor = back,
            ForeColor = fore,
            Font = Theme.Body,
            AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink,
            MinimumSize = new Size(110, 34),
            Padding = new Padding(10, 0, 10, 0),
            Cursor = Cursors.Hand,
            UseVisualStyleBackColor = false,
        };
        button.FlatAppearance.BorderColor = border;
        button.FlatAppearance.MouseOverBackColor = hover;
        button.FlatAppearance.MouseDownBackColor = hover;
        return button;
    }
}
