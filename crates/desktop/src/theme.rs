//! Noforgetti's colours on top of the kit's default themes: calm warm greys, lime as the one accent colour. In light
//! mode lime is only a fill (as text it would be unreadable); text accents there are ink or the logo's aubergine.

use gpui_kit::component::{Theme, ThemeColor, ThemeMode};
use gpui_kit::*;

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

/// A size that grows with the text: `n` pixels at the usual text size.
pub fn scaled(n: f32) -> Rems {
    rems(n / 16.)
}

/// How much larger the user wants text: Windows Settings → Accessibility → Text size, which only tells apps and scales
/// nothing by itself. It goes up to 2.25; past 1.5 the rows would no longer fit the window.
pub fn text_scale() -> f32 {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let percent = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Accessibility").and_then(|k| k.get_value::<u32, _>("TextScaleFactor"));
        percent.map_or(1., |p| (p as f32 / 100.).clamp(1., 1.5))
    }
    #[cfg(not(windows))]
    1.
}

/// The colours of a contrast theme (Windows Settings → Accessibility → Contrast themes): background, text and links.
/// None while there is none.
fn contrast() -> Option<(Hsla, Hsla, Hsla)> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::{COLOR_HOTLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor};
        use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};
        let mut found = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..std::mem::zeroed() };
        if SystemParametersInfoW(SPI_GETHIGHCONTRAST, found.cbSize, std::ptr::from_mut(&mut found).cast(), 0) == 0 || found.dwFlags & HCF_HIGHCONTRASTON == 0 {
            return None;
        }
        // Windows counts blue, green, red.
        let color = |which| hex(GetSysColor(which).swap_bytes() >> 8);
        Some((color(COLOR_WINDOW), color(COLOR_WINDOWTEXT), color(COLOR_HOTLIGHT)))
    }
    #[cfg(not(windows))]
    None
}

/// "System" follows Windows/macOS, also when it switches (the window calls this again on appearance changes).
pub fn apply(appearance: &str, window: Option<&mut Window>, cx: &mut App) {
    let dark = match appearance {
        // A contrast theme brings its own background, whatever is chosen here.
        _ if let Some((background, ..)) = contrast() => background.l < 0.5,
        "Light" => false,
        "Dark" => true,
        _ => window.as_ref().map_or_else(|| cx.window_appearance(), |w| w.appearance()).is_dark(),
    };
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    brand(dark, cx);
}

trait IsDark {
    fn is_dark(&self) -> bool;
}

impl IsDark for WindowAppearance {
    fn is_dark(&self) -> bool {
        matches!(self, WindowAppearance::Dark | WindowAppearance::VibrantDark)
    }
}

fn brand(dark: bool, cx: &mut App) {
    // Through `Theme::update`, so the kit re-derives its tokens (sidebar, inputs, …) from these colours.
    Theme::update(cx, |t| brand_colors(dark, t));
    cx.refresh_windows();
}

fn brand_colors(dark: bool, t: &mut Theme) {
    // Calm warm greys with lime as the one accent; aubergine only as the text on lime and in the logo.
    t.radius = px(8.);
    t.radius_lg = px(12.);
    t.font_size = px(16. * text_scale());
    // The same on Windows and on the Mac. Letters it lacks (Cyrillic, Greek, Chinese …) come from the system.
    t.font_family = noforgetti_core::export::TYPEFACE.into();
    let c = &mut t.colors;
    if dark {
        c.background = hex(0x292929);
        c.foreground = hex(0xF6F6F2);
        c.group_box = hex(0x363635);
        c.group_box_foreground = hex(0xF6F6F2);
        c.secondary = hex(0x363635);
        c.secondary_hover = hex(0x3E3E3D);
        c.secondary_active = hex(0x444443);
        c.secondary_foreground = hex(0xF6F6F2);
        c.list = hex(0x292929);
        // Hover has to read at a glance: a step above the surface it sits on (page, menu, sidebar).
        c.list_hover = hex(0x363635);
        c.list_even = hex(0x292929);
        c.list_head = hex(0x292929);
        c.popover = hex(0x363635);
        c.popover_foreground = hex(0xF6F6F2);
        c.muted = hex(0x3E3E3D);
        c.muted_foreground = hex(0xB4B4AE);
        c.border = hex(0x424242);
        c.input = hex(0x565654); // the edge of a button and, half as strong, its hover
        // Buttons are light pills on the dark surface; lime is kept for accents (switches, marks, highlights).
        c.primary = hex(0xEAEBE5);
        c.primary_hover = hex(0xF6F6F2);
        c.primary_active = hex(0xDADBD4);
        c.primary_foreground = hex(0x1F1F1C);
        c.accent = hex(0x4A4A47);
        c.accent_foreground = hex(0xF6F6F2);
        c.ring = hex(0xD7F477);
        c.link = hex(0xDEF889);
        c.blue = hex(0xDEF889); // words found by a search
        c.link_hover = hex(0xE8FBA8);
        c.selection = hex(0x4B5A25);
        c.danger = hex(0xFF8A84);
        c.success = hex(0x7EDB94);
        c.warning = hex(0xFFC94D);
        c.info = hex(0x8DB4E8);
        c.sidebar = hex(0x212121);
        c.sidebar_foreground = hex(0xD2D2CC);
        c.sidebar_accent = hex(0x343433);
        c.sidebar_accent_foreground = hex(0xF6F6F2);
        c.sidebar_border = hex(0x383838);
        c.sidebar_primary = hex(0xD7F477);
        c.sidebar_primary_foreground = hex(0x30213C);
        c.title_bar = hex(0x292929);
        c.title_bar_border = hex(0x292929);
        c.list_active = hex(0x3C3C3B);
        c.list_active_border = hex(0xD7F477);
        c.switch = hex(0x858580);
        c.switch_thumb = hex(0xF6F6F2);
        c.progress_bar = hex(0xD7F477);
        c.slider_bar = hex(0xD7F477);
        c.slider_thumb = hex(0xF6F6F2);
        c.scrollbar_thumb = hex(0x4A4A48);
        c.scrollbar_thumb_hover = hex(0x5A5A57);
        c.button_primary = hex(0xEAEBE5);
        c.button_primary_hover = hex(0xF6F6F2);
        c.button_primary_active = hex(0xDADBD4);
        c.button_primary_foreground = hex(0x1F1F1C);
    } else {
        c.background = hex(0xFCFCF8);
        c.foreground = hex(0x1F1F1C);
        c.group_box = hex(0xFFFFFF);
        c.group_box_foreground = hex(0x1F1F1C);
        c.secondary = hex(0xF1F1EC);
        c.secondary_hover = hex(0xE9E9E3);
        c.secondary_active = hex(0xE2E2DB);
        c.secondary_foreground = hex(0x1F1F1C);
        c.list = hex(0xFCFCF8);
        c.list_hover = hex(0xEDEDE7);
        c.list_even = hex(0xFCFCF8);
        c.list_head = hex(0xFCFCF8);
        c.popover = hex(0xFFFFFF);
        c.popover_foreground = hex(0x1F1F1C);
        c.muted = hex(0xEFEFE9);
        c.muted_foreground = hex(0x63635E);
        c.border = hex(0xE3E3DB);
        c.input = hex(0xD5D5CC); // the edge of a button and, half as strong, its hover
        // Buttons are dark pills on the light surface; lime is kept for accents.
        c.primary = hex(0x292929);
        c.primary_hover = hex(0x3A3A39);
        c.primary_active = hex(0x1F1F1C);
        c.primary_foreground = hex(0xFCFCF8);
        c.accent = hex(0xE6E6DF);
        c.accent_foreground = hex(0x1F1F1C);
        c.ring = hex(0x55554F);
        c.link = hex(0x1F1F1C);
        c.blue = hex(0x6A428D); // words found by a search
        c.link_hover = hex(0x362344);
        c.selection = hex(0xE3F2A3);
        c.danger = hex(0xCE0927);
        c.success = hex(0x1E7A3A);
        c.warning = hex(0x8F5600);
        c.info = hex(0x2F64A8);
        c.sidebar = hex(0xF4F4EF);
        c.sidebar_foreground = hex(0x34342F);
        c.sidebar_accent = hex(0xE3E3DB);
        c.sidebar_accent_foreground = hex(0x1F1F1C);
        c.sidebar_border = hex(0xE6E6DF);
        c.sidebar_primary = hex(0xD7F477);
        c.sidebar_primary_foreground = hex(0x30213C);
        c.title_bar = hex(0xFCFCF8);
        c.title_bar_border = hex(0xFCFCF8);
        c.list_active = hex(0xEAEAE3);
        c.list_active_border = hex(0x362344);
        c.switch = hex(0x8C8C84);
        c.switch_thumb = hex(0xFFFFFF);
        // Aubergine: a lime bar on white is all but invisible.
        c.progress_bar = hex(0x362344);
        c.slider_bar = hex(0x362344);
        c.slider_thumb = hex(0xFFFFFF);
        c.scrollbar_thumb = hex(0xD3D3CB);
        c.scrollbar_thumb_hover = hex(0xBDBDB5);
        c.button_primary = hex(0x292929);
        c.button_primary_hover = hex(0x3A3A39);
        c.button_primary_active = hex(0x1F1F1C);
        c.button_primary_foreground = hex(0xFCFCF8);
    }
    if let Some((background, text, link)) = contrast() {
        contrast_colors(background, text, link, c);
    }
    // "Delete": the kit's own red is too pale to read on its tint.
    c.button_danger_foreground = c.danger;
    c.button_danger = c.danger.opacity(0.1);
    c.button_danger_hover = c.danger.opacity(0.18);
    c.button_danger_active = c.danger.opacity(0.26);
}

/// Only the colours of the contrast theme: one background, one text colour, and lines around everything.
fn contrast_colors(background: Hsla, text: Hsla, link: Hsla, c: &mut ThemeColor) {
    let marked = background.blend(text.opacity(0.25));
    for surface in [
        &mut c.background, &mut c.group_box, &mut c.secondary, &mut c.list, &mut c.list_even, &mut c.list_head, &mut c.muted,
        &mut c.sidebar, &mut c.title_bar, &mut c.title_bar_border, &mut c.primary_foreground, &mut c.button_primary_foreground, &mut c.switch_thumb,
    ] {
        *surface = background;
    }
    // The kit draws only a hairline around its menus.
    c.popover = background.blend(text.opacity(0.12));
    for ink in [
        &mut c.foreground, &mut c.group_box_foreground, &mut c.secondary_foreground, &mut c.popover_foreground, &mut c.muted_foreground,
        &mut c.accent_foreground, &mut c.sidebar_foreground, &mut c.sidebar_accent_foreground, &mut c.border, &mut c.input, &mut c.ring,
        &mut c.sidebar_border, &mut c.list_active_border, &mut c.switch, &mut c.progress_bar, &mut c.slider_bar, &mut c.slider_thumb,
        &mut c.scrollbar_thumb, &mut c.scrollbar_thumb_hover, &mut c.primary, &mut c.primary_hover, &mut c.primary_active, &mut c.button_primary,
        &mut c.button_primary_hover, &mut c.button_primary_active,
    ] {
        *ink = text;
    }
    for hover in [
        &mut c.secondary_hover, &mut c.secondary_active, &mut c.list_hover, &mut c.list_active, &mut c.accent, &mut c.sidebar_accent, &mut c.selection,
    ] {
        *hover = marked;
    }
    for words in [&mut c.link, &mut c.link_hover, &mut c.blue] {
        *words = link;
    }
}

/// Colours the kit has no token for.
pub struct Brand;

impl Brand {
    /// A contrast theme is on: every edge has the colour of the text.
    pub fn contrast(cx: &App) -> bool {
        cx.theme().border == cx.theme().foreground
    }
    pub fn recording(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0xFF615A) } else { hex(0xCE0927) }
    }
    pub fn accent(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0xD7F477) } else { hex(0x362344) }
    }
    /// The colour of one voice in the bar that shows who spoke how much: brand colours first, then greys.
    pub fn voice(i: usize, cx: &App) -> Hsla {
        let voices = if cx.theme().mode.is_dark() { [0xD7F477, 0xA98CC4, 0xD2D2CC, 0x8E8E88, 0x5E5E5B] } else { [0x362344, 0xB4DA34, 0xA98CC4, 0x8C8C84, 0xC9C9BF] };
        hex(voices[i.min(voices.len() - 1)])
    }
    /// Lime highlights: badges ("Kurzfassung"), the passage being played, search hits.
    pub fn accent_soft(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0x393D25) } else { hex(0xEFF9CE) }
    }
    /// A switch that is on: the brand's lime; on white a deeper lime, so it does not fade into the page.
    pub fn switch_on(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0xD7F477) } else { hex(0xB4DA34) }
    }
    /// The edge of a text field: as easy to see as a switch that is off.
    pub fn field_edge(cx: &App) -> Hsla {
        cx.theme().switch
    }
    pub fn aubergine() -> Hsla {
        hex(0x362344)
    }
    pub fn lime() -> Hsla {
        hex(0xD7F477)
    }
}

use gpui_kit::component::ActiveTheme as _;
