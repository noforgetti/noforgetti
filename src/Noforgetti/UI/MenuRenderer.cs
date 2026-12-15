using System.Drawing.Drawing2D;

namespace Noforgetti.UI;

/// <summary>
/// Draws the tray menu like a current Windows 11 menu in the app's theme (light or dark): rounded
/// window, roomy rows, a soft rounded highlight instead of the classic blue bar, no grey margin.
/// </summary>
internal sealed class MenuRenderer() : ToolStripProfessionalRenderer(new Colors())
{
    /// <summary>Applies renderer, font, spacing and the rounded window to a menu.</summary>
    public static void Apply(ContextMenuStrip menu)
    {
        menu.Renderer = new MenuRenderer();
        menu.Font = Theme.Body;
        menu.ShowImageMargin = false;
        menu.ShowCheckMargin = true;
        menu.Padding = new Padding(4, 6, 4, 6);
        menu.BackColor = Theme.Card;
        foreach (ToolStripItem item in menu.Items) Style(item);
        menu.ItemAdded += (_, e) => Style(e.Item!);
        menu.Opening += (_, _) => Theme.StylePopup(menu.Handle);
    }

    private static void Style(ToolStripItem item)
    {
        if (item is ToolStripSeparator) return;
        item.Padding = new Padding(6, 6, 18, 6);
        item.ForeColor = Theme.Text;
    }

    protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e) => e.Graphics.Clear(Theme.Card);

    // DWM draws the rounded outline (see Theme.StylePopup); a square GDI border would clash with it.
    protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e) { }

    protected override void OnRenderImageMargin(ToolStripRenderEventArgs e) { }

    protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
    {
        if (!e.Item.Selected || !e.Item.Enabled) return;

        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        // Same inset above and below, so the highlight and the text share one centre line.
        using var path = Theme.Rounded(new RectangleF(2, 1, e.Item.Width - 4, e.Item.Height - 2), 4);
        using var brush = new SolidBrush(Theme.NavSelected);
        e.Graphics.FillPath(brush, path);
    }

    protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
    {
        // Centred on the whole row like the highlight, by the letters themselves: GDI centres the
        // font's line box, which leaves Segoe UI's capitals 1-2 px low depending on the scale.
        var row = new Rectangle(e.TextRectangle.X, -Lift(e.TextFont ?? e.Item.Font, e.Item.Height, e.Graphics.DpiY), e.Item.Width - e.TextRectangle.X, e.Item.Height);
        TextRenderer.DrawText(e.Graphics, e.Text, e.TextFont ?? e.Item.Font, row, e.Item.Enabled ? Theme.Text : Theme.Subtle, TextFlags | TextFormatFlags.EndEllipsis);
    }

    private const TextFormatFlags TextFlags = TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.HidePrefix;
    private static readonly Dictionary<(float, int, float), int> Lifts = [];

    /// <summary>How many pixels below the middle GDI puts a capital, measured once per font, row and DPI.</summary>
    private static int Lift(Font font, int height, float dpi)
    {
        var key = (font.SizeInPoints, height, dpi);
        if (Lifts.TryGetValue(key, out var lift)) return lift;

        using var bitmap = new Bitmap(48, height);
        bitmap.SetResolution(dpi, dpi);
        using (var g = Graphics.FromImage(bitmap))
        {
            g.Clear(Color.White);
            TextRenderer.DrawText(g, "H", font, new Rectangle(0, 0, 48, height), Color.Black, TextFlags);
        }

        int top = -1, bottom = -1;
        for (var y = 0; y < height; y++)
        {
            for (var x = 0; x < 48; x++)
            {
                if (bitmap.GetPixel(x, y).R >= 128) continue;
                if (top < 0) top = y;
                bottom = y;
                break;
            }
        }

        lift = top < 0 ? 0 : (int)Math.Round((top + bottom + 1) / 2f - height / 2f);
        Lifts[key] = lift;
        return lift;
    }

    protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e)
    {
        using var pen = new Pen(Theme.CardBorder);
        var y = e.Item.Height / 2;
        e.Graphics.DrawLine(pen, 8, y, e.Item.Width - 8, y);
    }

    private static readonly Font CheckFont = new(Theme.Icon.FontFamily, 9f);

    protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
    {
        TextRenderer.DrawText(e.Graphics, Theme.Glyph.Check, CheckFont, e.ImageRectangle, Theme.Accent,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
    }

    protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e)
    {
        e.ArrowColor = Theme.Subtle;
        base.OnRenderArrow(e);
    }

    private sealed class Colors : ProfessionalColorTable
    {
        public override Color ToolStripDropDownBackground => Theme.Card;
        public override Color MenuBorder => Theme.CardBorder;
        public override Color MenuItemBorder => Color.Transparent;
        public override Color MenuItemSelected => Theme.NavSelected;
        public override Color SeparatorDark => Theme.CardBorder;
        public override Color SeparatorLight => Theme.CardBorder;
        public override Color ImageMarginGradientBegin => Theme.Card;
        public override Color ImageMarginGradientMiddle => Theme.Card;
        public override Color ImageMarginGradientEnd => Theme.Card;
    }
}
