using System.Runtime.Versioning;

namespace Noforgetti.UI;

/// <summary>
/// Base for Noforgetti's own small windows in the corner of the screen (the call card and the
/// notices). Unlike Windows notifications they also appear in Do Not Disturb and while
/// presenting, look like the app, and never take focus away from whatever the user is doing.
/// </summary>
[SupportedOSPlatform("windows")]
internal abstract class CornerPopup : Form
{
    protected CornerPopup()
    {
        AutoScaleDimensions = new SizeF(96f, 96f);
        AutoScaleMode = AutoScaleMode.Dpi;
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        BackColor = Theme.Card;
        Font = Theme.Body;
        Text = "Noforgetti";
    }

    /// <summary>Extra distance from the bottom edge, so a notice can sit above the recording pill.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public int BottomOffset { get; set; }

    protected override bool ShowWithoutActivation => true;

    protected override CreateParams CreateParams
    {
        get
        {
            const int WsExNoActivate = 0x08000000, WsExToolWindow = 0x00000080, WsExTopmost = 0x00000008, CsDropShadow = 0x00020000;
            var parameters = base.CreateParams;
            parameters.ExStyle |= WsExNoActivate | WsExToolWindow | WsExTopmost;
            parameters.ClassStyle |= CsDropShadow;
            return parameters;
        }
    }

    protected override void WndProc(ref Message m)
    {
        const int WmMouseActivate = 0x0021, MaNoActivate = 3;
        if (m.Msg == WmMouseActivate)
        {
            m.Result = MaNoActivate;
            return;
        }

        base.WndProc(ref m);
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        Theme.StylePopup(this);
    }

    protected void PlaceInCorner()
    {
        var area = Screen.PrimaryScreen?.WorkingArea ?? Screen.GetWorkingArea(this);
        var margin = LogicalToDeviceUnits(16);
        Location = new Point(area.Right - Width - margin, area.Bottom - Height - margin - BottomOffset);
    }

    // ---- Small layout helpers ----------------------------------------------------------------

    protected static Label MakeLabel(string text, Font font, Color color, int maxWidth = 0) => new()
    {
        Text = text,
        Font = font,
        ForeColor = color,
        BackColor = Theme.Card,
        AutoSize = true,
        MaximumSize = maxWidth > 0 ? new Size(maxWidth, 0) : Size.Empty,
        UseMnemonic = false,
        Margin = Padding.Empty,
    };

    /// <summary>One line, cut with "…"; long titles must not grow the window.</summary>
    protected static Label OneLine(string text, Font font, Color color, int width) => new()
    {
        Text = text,
        Font = font,
        ForeColor = color,
        BackColor = Theme.Card,
        AutoSize = false,
        AutoEllipsis = true,
        Size = new Size(width, font.Height + 4),
        UseMnemonic = false,
        Margin = Padding.Empty,
    };

    protected static LinkLabel Link(string text) => new()
    {
        Text = text,
        Font = Theme.Small,
        AutoSize = true,
        BackColor = Theme.Card,
        LinkColor = Theme.AccentForeground,
        ActiveLinkColor = Theme.Accent,
        VisitedLinkColor = Theme.AccentForeground,
        LinkBehavior = LinkBehavior.HoverUnderline,
    };

    protected static FlowLayoutPanel Row(params Control[] controls) => MakePanel(FlowDirection.LeftToRight, controls);

    protected static FlowLayoutPanel Stack(params Control[] controls) => MakePanel(FlowDirection.TopDown, controls);

    private static FlowLayoutPanel MakePanel(FlowDirection direction, Control[] controls)
    {
        var panel = new FlowLayoutPanel
        {
            FlowDirection = direction,
            WrapContents = false,
            AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink,
            BackColor = Theme.Card,
            Margin = Padding.Empty,
            Padding = Padding.Empty,
        };
        panel.Controls.AddRange(controls);
        return panel;
    }
}
