using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;
using System.Runtime.Versioning;
using Noforgetti.Pipeline;
using Microsoft.Win32;

namespace Noforgetti.Infrastructure;

/// <summary>
/// Draws the brand mark and the tray icon at runtime, pixel-snapped for every size.
/// The app icon is the aubergine tile with four lime bars. In the tray only the bars are drawn, at
/// full height like the system's own glyphs, in the brand colour that stands out on the taskbar
/// (violet on light, lime on dark or coloured taskbars, system colours in a contrast theme). Each
/// state also has its own shape, so it is clear without seeing colour: a red dot while recording
/// (the bars move), a ring while transcribing, a pause sign when automatic recording is paused and
/// a warning triangle for a problem.
/// </summary>
[SupportedOSPlatform("windows")]
internal static partial class TrayIcons
{
    public static readonly Color Tile = UI.Theme.BrandAubergine;
    public static readonly Color Bars = UI.Theme.BrandLime;

    private static readonly Color Violet = UI.Theme.BrandViolet;
    private static readonly Color InkDark = Color.FromArgb(0x2E, 0x1F, 0x38);
    private static readonly Color InkLight = Color.FromArgb(0xFA, 0xF4, 0xFC);
    private static readonly Color RecordingOnLight = Color.FromArgb(0xCE, 0x09, 0x27);
    private static readonly Color RecordingOnDark = Color.FromArgb(0xFF, 0x61, 0x5A);
    private static readonly Color WarningOnLight = Color.FromArgb(0xA8, 0x65, 0x00);
    private static readonly Color WarningOnDark = Color.FromArgb(0xFF, 0xC9, 0x4D);

    /// <summary>The logo's bar heights, as a share of the tallest.</summary>
    private static readonly float[] LogoHeights = [0.45f, 0.78f, 1f, 0.45f];

    private static readonly Dictionary<AppState, Icon> Cache = [];
    private static List<Icon>? _recordingFrames;
    private static Palette? _palette;
    private static Icon? _appIcon;

    private sealed record Palette(Color Brand, Color Ink, Color Dot, Color Warning);

    public static Icon For(AppState state)
    {
        if (Cache.TryGetValue(state, out var cached)) return cached;

        using var bitmap = Draw(state, SystemInformation.SmallIconSize.Width, Colors);
        var icon = ToIcon(bitmap);
        Cache[state] = icon;
        return icon;
    }

    /// <summary>
    /// The recording icon as a short loop: neutral bars rising and falling a little out of step
    /// with each other, with the red dot fixed. Drawn once; the tray only swaps the frames.
    /// </summary>
    public static IReadOnlyList<Icon> RecordingFrames
    {
        get
        {
            if (_recordingFrames is not null) return _recordingFrames;

            const int count = 16;
            var size = SystemInformation.SmallIconSize.Width;
            var p = Colors;
            _recordingFrames = [];
            for (var frame = 0; frame < count; frame++)
            {
                var t = frame * 2 * Math.PI / count;
                float[] heights = [.. Enumerable.Range(0, 4).Select(bar => (float)(0.62 + 0.38 * Math.Sin(t - bar * 1.1)))];
                using var bitmap = DrawRecording(size, heights, p);
                _recordingFrames.Add(ToIcon(bitmap));
            }

            return _recordingFrames;
        }
    }

    /// <summary>Call when the Windows theme, the taskbar colour or the display scale changes.</summary>
    public static void TaskbarChanged()
    {
        _palette = null;
        foreach (var icon in Cache.Values) icon.Dispose();
        Cache.Clear();
        foreach (var icon in _recordingFrames ?? []) icon.Dispose();
        _recordingFrames = null;
    }

    /// <summary>The multi-size application icon embedded in the exe, for window title bars.</summary>
    public static Icon App
    {
        get
        {
            if (_appIcon is not null) return _appIcon;

            using var stream = typeof(TrayIcons).Assembly.GetManifestResourceStream("Noforgetti.ico");
            _appIcon = stream is null ? For(AppState.Idle) : new Icon(stream);
            return _appIcon;
        }
    }

    /// <summary>One state at one size on a given taskbar colour (for the screenshot sheet).</summary>
    internal static Bitmap Draw(AppState state, int size, Color taskbar) => Draw(state, size, PaletteFor(taskbar));

    private static Bitmap Draw(AppState state, int size, Palette p) => state switch
    {
        AppState.Recording => DrawRecording(size, LogoHeights, p),
        AppState.Transcribing => DrawProcessing(size, p),
        AppState.Paused => DrawPause(size, p.Brand),
        AppState.Error => DrawWarning(size, p),
        _ => DrawBars(size, p.Brand, LogoHeights),
    };

    // ---- Colours ------------------------------------------------------------------------------

    private static Palette Colors => _palette ??= PaletteFor(TaskbarColor());

    private static Palette PaletteFor(Color taskbar)
    {
        if (SystemInformation.HighContrast)
        {
            // Contrast themes: the system's own text colour on the taskbar, nothing branded.
            var text = SystemColors.WindowText;
            return new Palette(text, text, SystemColors.Highlight, text);
        }

        // Whichever brand colour and ink stand out more on this taskbar: on the default ones violet
        // on light and lime on dark, on a coloured taskbar the better of the two.
        var brand = Contrast(Bars, taskbar) >= Contrast(Violet, taskbar) ? Bars : Violet;
        var lightBar = Luminance(taskbar) > 0.4;
        var ink = Contrast(InkDark, taskbar) >= Contrast(InkLight, taskbar) ? InkDark : InkLight;
        return new Palette(brand, ink, lightBar ? RecordingOnLight : RecordingOnDark, lightBar ? WarningOnLight : WarningOnDark);
    }

    /// <summary>
    /// The taskbar's colour as well as the registry tells it: light or dark, or the accent colour
    /// when "Show accent colour on Start and taskbar" is on. Transparency is ignored; the result is
    /// close enough to pick the colour with the better contrast.
    /// </summary>
    internal static Color TaskbarColor()
    {
        if (SystemInformation.HighContrast) return SystemColors.Control;

        const string personalize = @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        try
        {
            var light = Registry.GetValue(personalize, "SystemUsesLightTheme", 0) is 1;
            if (!light && Registry.GetValue(personalize, "ColorPrevalence", 0) is 1
                && Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\DWM", "AccentColor", null) is int abgr)
            {
                // Stored as 0xAABBGGRR; the taskbar shows a darker shade of it.
                var accent = Color.FromArgb(abgr & 0xFF, (abgr >> 8) & 0xFF, (abgr >> 16) & 0xFF);
                return Color.FromArgb(accent.R * 3 / 5, accent.G * 3 / 5, accent.B * 3 / 5);
            }

            return light ? Color.FromArgb(0xEE, 0xEE, 0xEE) : Color.FromArgb(0x1F, 0x1F, 0x1F);
        }
        catch (Exception ex) when (ex is System.Security.SecurityException or IOException or UnauthorizedAccessException)
        {
            return Color.FromArgb(0x1F, 0x1F, 0x1F); // the Windows 11 default
        }
    }

    private static double Luminance(Color c)
    {
        static double Channel(int v)
        {
            var s = v / 255.0;
            return s <= 0.03928 ? s / 12.92 : Math.Pow((s + 0.055) / 1.055, 2.4);
        }

        return 0.2126 * Channel(c.R) + 0.7152 * Channel(c.G) + 0.0722 * Channel(c.B);
    }

    private static double Contrast(Color a, Color b)
    {
        var (x, y) = (Luminance(a), Luminance(b));
        return (Math.Max(x, y) + 0.05) / (Math.Min(x, y) + 0.05);
    }

    // ---- Drawing --------------------------------------------------------------------------------

    private static Bitmap NewCanvas(int size, out Graphics g)
    {
        var bitmap = new Bitmap(size, size);
        g = Graphics.FromImage(bitmap);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.Clear(Color.Transparent);
        return bitmap;
    }

    /// <summary>
    /// The tray glyph: four bars on a transparent background, the tallest nearly the full height,
    /// in whole pixels so they stay crisp from 16 to 64 px.
    /// </summary>
    private static Bitmap DrawBars(int size, Color color, float[] heights)
    {
        var bitmap = NewCanvas(size, out var g);
        using (g) PaintBars(g, size, color, heights);
        return bitmap;
    }

    private static void PaintBars(Graphics g, int size, Color color, float[] heights)
    {
        var width = Math.Max(2, (int)Math.Round(size * 0.14));
        var gap = Math.Max(1, (int)Math.Round(size * 0.1));
        var x0 = (size - (4 * width + 3 * gap)) / 2;
        var tallest = size - 2 * Math.Max(1, size / 16);
        using var brush = new SolidBrush(color);
        for (var i = 0; i < 4; i++)
        {
            var height = Math.Max(width, (int)Math.Round(tallest * heights[i] / 2) * 2);
            FillBar(g, brush, new Rectangle(x0 + i * (width + gap), (size - height) / 2, width, height));
        }
    }

    private static void FillBar(Graphics g, Brush brush, Rectangle bar)
    {
        if (bar.Width >= 3)
        {
            FillPill(g, brush, bar);
            return;
        }

        g.SmoothingMode = SmoothingMode.None;
        g.FillRectangle(brush, bar);
        g.SmoothingMode = SmoothingMode.AntiAlias;
    }

    /// <summary>A round badge in the bottom right, cut free from the bars by a transparent ring.</summary>
    private static RectangleF BadgeArea(int size, out RectangleF ring)
    {
        var d = Math.Max(6f, (float)Math.Round(size * 0.5));
        var gap = Math.Max(1f, size / 16f);
        var badge = new RectangleF(size - d, size - d, d, d);
        ring = RectangleF.Inflate(badge, gap, gap);
        return badge;
    }

    private static void CutOut(Graphics g, RectangleF area)
    {
        var mode = g.CompositingMode;
        g.CompositingMode = CompositingMode.SourceCopy;
        using var clear = new SolidBrush(Color.Transparent);
        g.FillEllipse(clear, area);
        g.CompositingMode = mode;
    }

    /// <summary>Recording: neutral bars with a red dot.</summary>
    private static Bitmap DrawRecording(int size, float[] heights, Palette p)
    {
        var bitmap = NewCanvas(size, out var g);
        using (g)
        {
            PaintBars(g, size, p.Ink, heights);
            var dot = BadgeArea(size, out var ring);
            CutOut(g, ring);
            using var red = new SolidBrush(p.Dot);
            g.FillEllipse(red, dot);
        }

        return bitmap;
    }

    /// <summary>Transcribing or summarising: neutral bars with a still, open ring in the brand colour.</summary>
    private static Bitmap DrawProcessing(int size, Palette p)
    {
        var bitmap = NewCanvas(size, out var g);
        using (g)
        {
            PaintBars(g, size, p.Ink, LogoHeights);
            var badge = BadgeArea(size, out var ring);
            CutOut(g, ring);
            var stroke = Math.Max(1.5f, size / 10f);
            using var pen = new Pen(p.Brand, stroke);
            g.DrawArc(pen, RectangleF.Inflate(badge, -stroke / 2, -stroke / 2), -90, 270);
        }

        return bitmap;
    }

    /// <summary>Automatic recording paused: the pause sign.</summary>
    private static Bitmap DrawPause(int size, Color color)
    {
        var bitmap = NewCanvas(size, out var g);
        using (g)
        {
            var width = Math.Max(3, (int)Math.Round(size * 0.24));
            var gap = Math.Max(2, (int)Math.Round(size * 0.18));
            var height = size - 2 * Math.Max(1, size / 8);
            var x0 = (size - (2 * width + gap)) / 2;
            using var brush = new SolidBrush(color);
            for (var i = 0; i < 2; i++)
            {
                using var path = Rounded(new RectangleF(x0 + i * (width + gap), (size - height) / 2f, width, height), Math.Max(1, width / 3f));
                g.FillPath(brush, path);
            }
        }

        return bitmap;
    }

    /// <summary>A problem: a warning triangle with an exclamation mark cut out of it.</summary>
    private static Bitmap DrawWarning(int size, Palette p)
    {
        var bitmap = NewCanvas(size, out var g);
        using (g)
        {
            var m = Math.Max(0.5f, size / 32f);
            using var triangle = new GraphicsPath();
            triangle.AddPolygon(new PointF[] { new(size / 2f, m), new(size - m, size - m), new(m, size - m) });
            using var fill = new SolidBrush(p.Warning);
            g.FillPath(fill, triangle);

            g.CompositingMode = CompositingMode.SourceCopy;
            g.SmoothingMode = SmoothingMode.None;
            using var clear = new SolidBrush(Color.Transparent);
            var stem = Math.Max(2, (int)Math.Round(size * 0.13));
            var x = (size - stem) / 2;
            g.FillRectangle(clear, x, (int)Math.Round(size * 0.36), stem, (int)Math.Round(size * 0.3));
            g.FillRectangle(clear, x, (int)Math.Round(size * 0.74), stem, stem);
        }

        return bitmap;
    }

    private static GraphicsPath Rounded(RectangleF r, float radius)
    {
        var path = new GraphicsPath();
        var d = radius * 2;
        path.AddArc(r.X, r.Y, d, d, 180, 90);
        path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    /// <summary>The brand mark at <paramref name="size"/> pixels, for windows and dialogs.</summary>
    public static Bitmap DrawMark(int size) => DrawMark(size, Bars);

    /// <summary>
    /// The app icon: the aubergine squircle with the bars. Below 64 px the bars are whole pixels and
    /// a little bolder, so they stay four clear bars at 16 px.
    /// </summary>
    public static Bitmap DrawMark(int size, Color bars)
    {
        var bitmap = NewCanvas(size, out var g);
        using (g)
        {
            // Squircle from the 512-unit design.
            var s = size / 512f;
            using (var path = new GraphicsPath())
            {
                path.AddBezier(256 * s, 16 * s, 440 * s, 16 * s, 496 * s, 72 * s, 496 * s, 256 * s);
                path.AddBezier(496 * s, 256 * s, 496 * s, 440 * s, 440 * s, 496 * s, 256 * s, 496 * s);
                path.AddBezier(256 * s, 496 * s, 72 * s, 496 * s, 16 * s, 440 * s, 16 * s, 256 * s);
                path.AddBezier(16 * s, 256 * s, 16 * s, 72 * s, 72 * s, 16 * s, 256 * s, 16 * s);
                path.CloseFigure();
                using var fill = new SolidBrush(Tile);
                g.FillPath(fill, path);
            }

            using var barBrush = new SolidBrush(bars);
            if (size < 64)
            {
                var width = Math.Max(2, (int)Math.Round(size * 0.1));
                var gap = Math.Max(1, (int)Math.Round(size * 0.055));
                var x0 = (size - (4 * width + 3 * gap)) / 2;
                float[] heights = [0.3f, 0.5f, 0.62f, 0.3f];

                for (var i = 0; i < 4; i++)
                {
                    var height = Math.Max(2, (int)Math.Round(size * heights[i] / 2) * 2);
                    FillBar(g, barBrush, new Rectangle(x0 + i * (width + gap), (size - height) / 2, width, height));
                }
            }
            else
            {
                const float barWidth = 38;
                (float X, float Half)[] design = [(168, 62), (226, 108), (286, 138), (344, 62)];
                foreach (var (x, half) in design)
                {
                    FillPill(g, barBrush, new RectangleF((x - barWidth / 2) * s, (256 - half) * s, barWidth * s, 2 * half * s));
                }
            }
        }

        return bitmap;
    }

    private static void FillPill(Graphics g, Brush brush, RectangleF bar)
    {
        using var pill = new GraphicsPath();
        pill.AddArc(bar.X, bar.Y, bar.Width, bar.Width, 180, 180);
        pill.AddArc(bar.X, bar.Bottom - bar.Width, bar.Width, bar.Width, 0, 180);
        pill.CloseFigure();
        g.FillPath(brush, pill);
    }

    private static Icon ToIcon(Bitmap bitmap)
    {
        var handle = bitmap.GetHicon();
        try
        {
            using var temp = Icon.FromHandle(handle);
            return (Icon)temp.Clone();
        }
        finally
        {
            DestroyIcon(handle);
        }
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool DestroyIcon(IntPtr handle);

    public static void DisposeAll()
    {
        TaskbarChanged();
        _appIcon?.Dispose();
        _appIcon = null;
    }
}
