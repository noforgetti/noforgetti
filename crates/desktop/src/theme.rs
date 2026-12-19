//! Aubergine & Limette (`.intern/docs/docs_design_farbsystem.md`) on top of the kit's default themes: the kit
//! draws the components, these colours make them Noforgetti. Light uses functional violet for active controls,
//! dark uses lime.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

/// "System" follows Windows/macOS, also when it switches (the window calls this again on appearance changes).
pub fn apply(appearance: &str, window: Option<&mut Window>, cx: &mut App) {
    let dark = match appearance {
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
    let c = &mut t.colors;
    if dark {
        c.background = hex(0x21162B);
        c.foreground = hex(0xFAF4FC);
        c.group_box = hex(0x30213C);
        c.group_box_foreground = hex(0xFAF4FC);
        c.secondary = hex(0x30213C);
        c.secondary_hover = hex(0x3A2948);
        c.secondary_foreground = hex(0xFAF4FC);
        c.list_hover = hex(0x2C1E37);
        c.popover = hex(0x30213C);
        c.popover_foreground = hex(0xFAF4FC);
        c.muted = hex(0x422F50);
        c.muted_foreground = hex(0xC2AECF);
        c.border = hex(0x493456);
        c.input = hex(0x9C86AA);
        c.primary = hex(0xD7F477);
        c.primary_hover = hex(0xE2F890);
        c.primary_active = hex(0xC6E35F);
        c.primary_foreground = hex(0x30213C);
        c.accent = hex(0x422F50);
        c.accent_foreground = hex(0xFAF4FC);
        c.ring = hex(0xD7F477);
        c.link = hex(0xDEF889);
        c.selection = hex(0x422F50);
        c.danger = hex(0xFF615A);
        c.success = hex(0x7EDB94);
        c.warning = hex(0xFFC94D);
        c.sidebar = hex(0x21162B);
        c.sidebar_foreground = hex(0xFAF4FC);
        c.sidebar_accent = hex(0x422F50);
        c.sidebar_accent_foreground = hex(0xFAF4FC);
        c.sidebar_border = hex(0x493456);
        c.sidebar_primary = hex(0xD7F477);
        c.sidebar_primary_foreground = hex(0x30213C);
        c.title_bar = hex(0x21162B);
        c.title_bar_border = hex(0x21162B);
        c.list_active = hex(0x422F50);
        c.list_active_border = hex(0xD7F477);
        c.switch = hex(0x5A436B);
        c.switch_thumb = hex(0xFAF4FC);
        c.progress_bar = hex(0xD7F477);
        c.button_primary = hex(0xD7F477);
        c.button_primary_hover = hex(0xE2F890);
        c.button_primary_active = hex(0xC6E35F);
        c.button_primary_foreground = hex(0x30213C);
    } else {
        c.background = hex(0xF6F3F8);
        c.foreground = hex(0x2E1F38);
        c.group_box = hex(0xFFFEFF);
        c.group_box_foreground = hex(0x2E1F38);
        c.secondary = hex(0xFFFEFF);
        c.secondary_hover = hex(0xF1EBF5);
        c.secondary_foreground = hex(0x2E1F38);
        c.list_hover = hex(0xEFE8F3);
        c.popover = hex(0xFFFEFF);
        c.popover_foreground = hex(0x2E1F38);
        c.muted = hex(0xE9E0F0);
        c.muted_foreground = hex(0x6A5B71);
        c.border = hex(0xE8DFED);
        c.input = hex(0x8C7B95);
        c.primary = hex(0x362344);
        c.primary_hover = hex(0x432C55);
        c.primary_active = hex(0x2A1B35);
        c.primary_foreground = hex(0xFFFFFF);
        c.accent = hex(0xE9E0F0);
        c.accent_foreground = hex(0x2E1F38);
        c.ring = hex(0x6A428D);
        c.link = hex(0x523169);
        c.selection = hex(0xE9E0F0);
        c.danger = hex(0xCE0927);
        c.success = hex(0x1E7A3A);
        c.warning = hex(0xA86500);
        c.sidebar = hex(0xF6F3F8);
        c.sidebar_foreground = hex(0x2E1F38);
        c.sidebar_accent = hex(0xE9E0F0);
        c.sidebar_accent_foreground = hex(0x2E1F38);
        c.sidebar_border = hex(0xE8DFED);
        c.sidebar_primary = hex(0x6A428D);
        c.sidebar_primary_foreground = hex(0xFFFFFF);
        c.title_bar = hex(0xF6F3F8);
        c.title_bar_border = hex(0xF6F3F8);
        c.list_active = hex(0xE9E0F0);
        c.list_active_border = hex(0x6A428D);
        c.switch = hex(0xCBBBD3);
        c.switch_thumb = hex(0xFFFFFF);
        c.progress_bar = hex(0x6A428D);
        c.button_primary = hex(0x362344);
        c.button_primary_hover = hex(0x432C55);
        c.button_primary_active = hex(0x2A1B35);
        c.button_primary_foreground = hex(0xFFFFFF);
    }
}

/// Colours the kit has no token for.
pub struct Brand;

impl Brand {
    pub fn recording(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0xFF615A) } else { hex(0xCE0927) }
    }
    pub fn accent(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0xD7F477) } else { hex(0x6A428D) }
    }
    /// Lime highlights: badges ("Kurzfassung"), the passage being played, search hits.
    pub fn accent_soft(cx: &App) -> Hsla {
        if cx.theme().mode.is_dark() { hex(0x434634) } else { hex(0xEFF9CE) }
    }
    pub fn aubergine() -> Hsla {
        hex(0x362344)
    }
    pub fn lime() -> Hsla {
        hex(0xD7F477)
    }
}

use gpui_kit::component::ActiveTheme as _;
