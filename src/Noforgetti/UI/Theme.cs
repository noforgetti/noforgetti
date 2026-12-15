using System.Drawing.Drawing2D;
using System.Drawing.Text;
using Microsoft.Win32;

namespace Noforgetti.UI;

/// <summary>
/// Colours and fonts of the Windows parts (tray menu, call card, pill, notices, setup, classic
/// window), the same "Aubergine & Lime" tokens as the web window (web/app/src/app.css).
/// Light or dark comes from the Appearance setting (System follows the
/// Windows app theme, also when it changes); NOFORGETTI_THEME=light|dark overrides the system for
/// documentation screenshots. The colours are read on every paint, so a switch shows at once.
/// </summary>
internal static class Theme
{
    /// <summary>Light or dark right now; see <see cref="Use"/>.</summary>
    public static bool Dark { get; private set; } = SystemDark;

    /// <summary>Applies the Appearance setting: "Light", "Dark" or "System".</summary>
    public static void Use(string appearance) => Dark = appearance switch { "Dark" => true, "Light" => false, _ => SystemDark };

    // Brand: the app icon is aubergine with lime bars in both modes.
    public static readonly Color BrandAubergine = Rgb(0x36, 0x23, 0x44);
    public static readonly Color BrandLime = Rgb(0xD7, 0xF4, 0x77);
    public static readonly Color BrandViolet = Rgb(0x6A, 0x42, 0x8D);

    // Accent: functional violet in light mode, lime in dark mode.
    public static Color Accent => Dark ? BrandLime : BrandViolet;
    public static Color AccentHover => Dark ? Rgb(0xE2, 0xF8, 0x90) : Rgb(0x5A, 0x37, 0x78);
    public static Color AccentText => Dark ? Rgb(0x30, 0x21, 0x3C) : Color.White;           // OnAccent
    public static Color AccentForeground => Dark ? Rgb(0xDE, 0xF8, 0x89) : Rgb(0x52, 0x31, 0x69); // AccentText
    public static Color AccentSoft => Dark ? Rgb(0x43, 0x46, 0x34) : Rgb(0xEF, 0xF9, 0xCE);  // AccentSubtle
    public static Color AccentSoftBorder => Dark ? Rgb(0x5C, 0x60, 0x40) : Rgb(0xDB, 0xEC, 0xA4);
    public static Color Primary => Dark ? BrandLime : BrandAubergine;                          // PrimaryButton
    public static Color PrimaryHover => Dark ? Rgb(0xE2, 0xF8, 0x90) : Rgb(0x43, 0x2C, 0x55);
    public static Color PrimaryText => Dark ? Rgb(0x30, 0x21, 0x3C) : Color.White;

    // Surfaces and text.
    public static Color Window => Dark ? Rgb(0x21, 0x16, 0x2B) : Rgb(0xF6, 0xF3, 0xF8);
    public static Color Card => Dark ? Rgb(0x30, 0x21, 0x3C) : Rgb(0xFF, 0xFE, 0xFF);
    public static Color CardBorder => Dark ? Rgb(0x49, 0x34, 0x56) : Rgb(0xE8, 0xDF, 0xED);
    public static Color ControlBorder => Dark ? Rgb(0x5A, 0x43, 0x6B) : Rgb(0xCB, 0xBB, 0xD3);
    public static Color ButtonHover => Dark ? Rgb(0x3A, 0x2A, 0x47) : Rgb(0xF8, 0xF4, 0xFA);
    public static Color NavHover => Dark ? Rgb(0x3A, 0x2A, 0x47) : Rgb(0xEF, 0xE8, 0xF4);
    public static Color NavSelected => Dark ? Rgb(0x42, 0x2F, 0x50) : Rgb(0xE9, 0xE0, 0xF0);   // SelectionBackground
    public static Color Text => Dark ? Rgb(0xFA, 0xF4, 0xFC) : Rgb(0x2E, 0x1F, 0x38);
    public static Color TextSecondary => Dark ? Rgb(0xE2, 0xD6, 0xE8) : Rgb(0x49, 0x39, 0x51);
    public static Color Subtle => Dark ? Rgb(0xC2, 0xAE, 0xCF) : Rgb(0x6A, 0x5B, 0x71);       // TextMuted
    public static Color Disabled => Dark ? Rgb(0x7E, 0x6A, 0x8B) : Rgb(0xA8, 0x9A, 0xB0);
    public static Color ToggleOff => Dark ? Rgb(0x59, 0x45, 0x6B) : Rgb(0xE4, 0xD8, 0xEC);
    public static Color ToggleThumbOn => Dark ? Rgb(0x30, 0x21, 0x3C) : Color.White;
    public static Color Track => Dark ? Rgb(0x59, 0x45, 0x6B) : Rgb(0xE4, 0xD8, 0xEC);        // ProgressTrack

    // Status.
    public static Color WarningSoft => Dark ? Rgb(0x3D, 0x30, 0x18) : Rgb(0xFF, 0xF3, 0xD1);
    public static Color WarningBorder => Dark ? Rgb(0x6B, 0x57, 0x26) : Rgb(0xEB, 0xCB, 0x7A);
    public static Color Warning => Dark ? Rgb(0xFF, 0xC9, 0x4D) : Rgb(0xA8, 0x65, 0x00);
    public static Color Success => Dark ? Rgb(0x7E, 0xDB, 0x94) : Rgb(0x1E, 0x7A, 0x3A);
    public static Color Recording => Dark ? Rgb(0xFF, 0x61, 0x5A) : Rgb(0xCE, 0x09, 0x27);    // RecordingIndicator
    public static readonly Font Body = new("Segoe UI", 9.75f);
    public static readonly Font Small = new("Segoe UI", 8.75f);
    public static readonly Font Heading = new("Segoe UI Semibold", 10.5f);
    public static readonly Font PageTitle = new("Segoe UI Semibold", 20f);
    public static readonly Font AppTitle = new("Segoe UI Semibold", 12f);
    public static readonly Font Badge = new("Segoe UI Semibold", 8f);
    // Windows 11 ships the crisper Fluent icon font; Windows 10 has MDL2 with the same code points.
    private static readonly string IconFamily = HasFont("Segoe Fluent Icons") ? "Segoe Fluent Icons" : "Segoe MDL2 Assets";

    public static readonly Font Icon = new(IconFamily, 13f);

    private static Color Rgb(int r, int g, int b) => Color.FromArgb(r, g, b);

    /// <summary>The Windows app theme, read fresh each time.</summary>
    public static bool SystemDark
    {
        get
        {
            var forced = Environment.GetEnvironmentVariable("NOFORGETTI_THEME");
            if (string.Equals(forced, "dark", StringComparison.OrdinalIgnoreCase)) return true;
            if (string.Equals(forced, "light", StringComparison.OrdinalIgnoreCase)) return false;

            try
            {
                using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
                return key?.GetValue("AppsUseLightTheme") is int light && light == 0;
            }
            catch
            {
                return false;
            }
        }
    }

    private static bool HasFont(string name)
    {
        using var fonts = new InstalledFontCollection();
        return fonts.Families.Any(family => family.Name.Equals(name, StringComparison.OrdinalIgnoreCase));
    }

    public static GraphicsPath Rounded(RectangleF bounds, float radius)
    {
        var d = radius * 2;
        var path = new GraphicsPath();
        path.AddArc(bounds.Left, bounds.Top, d, d, 180, 90);
        path.AddArc(bounds.Right - d, bounds.Top, d, d, 270, 90);
        path.AddArc(bounds.Right - d, bounds.Bottom - d, d, d, 0, 90);
        path.AddArc(bounds.Left, bounds.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    /// <summary>Dark title bar and Windows 11 rounded corners for a form, matching the theme.</summary>
    public static void StyleWindow(Form form) => StyleWindow(form.Handle);

    private static void StyleWindow(IntPtr handle)
    {
        if (!OperatingSystem.IsWindowsVersionAtLeast(10, 0, 17763)) return;
        var dark = Dark ? 1 : 0;
        _ = DwmSetWindowAttribute(handle, 20, ref dark, sizeof(int)); // DWMWA_USE_IMMERSIVE_DARK_MODE
    }

    /// <summary>Rounded corners and a hairline border for a borderless popup (Windows 11; ignored elsewhere).</summary>
    public static void StylePopup(Form form) => StylePopup(form.Handle);

    public static void StylePopup(IntPtr handle)
    {
        StyleWindow(handle);
        var round = 2; // DWMWCP_ROUND
        _ = DwmSetWindowAttribute(handle, 33, ref round, sizeof(int)); // DWMWA_WINDOW_CORNER_PREFERENCE
        var border = ColorTranslator.ToWin32(CardBorder);
        _ = DwmSetWindowAttribute(handle, 34, ref border, sizeof(int)); // DWMWA_BORDER_COLOR
    }

    [System.Runtime.InteropServices.DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);

    /// <summary>Icon glyphs: code points shared by Segoe Fluent Icons (Windows 11) and Segoe MDL2 Assets (Windows 10).</summary>
    public static class Glyph
    {
        public static readonly string Settings = G(0xE713);
        public static readonly string Folder = G(0xED25);
        public static readonly string Speech = G(0xE8BD);
        public static readonly string Microphone = G(0xE720);
        public static readonly string Speaker = G(0xE767);
        public static readonly string Shield = G(0xE72E);
        public static readonly string Info = G(0xE946);
        public static readonly string Power = G(0xE7E8);
        public static readonly string Bell = G(0xEA8F);
        public static readonly string Clock = G(0xE916);
        public static readonly string Audio = G(0xE8D6);
        public static readonly string Delete = G(0xE74D);
        public static readonly string Language = G(0xE775);
        public static readonly string Model = G(0xE950);
        public static readonly string Globe = G(0xE774);
        public static readonly string Document = G(0xE9F9);
        public static readonly string Warning = G(0xE7BA);
        public static readonly string Chat = G(0xE8F2);
        public static readonly string Lock = G(0xE72E);
        public static readonly string Update = G(0xE895);
        public static readonly string History = G(0xE81C);
        public static readonly string Copy = G(0xE8C8);
        public static readonly string Sparkle = G(0xE8FD);
        public static readonly string OpenFile = G(0xE8A7);
        public static readonly string Play = G(0xE768);
        public static readonly string Pause = G(0xE769);
        public static readonly string Check = G(0xE73E);
        public static readonly string Download = G(0xE896);
        public static readonly string Models = G(0xE950);
        public static readonly string Stop = G(0xE71A);
        public static readonly string Cancel = G(0xE711);

        private static string G(int codePoint) => ((char)codePoint).ToString();
    }
}
