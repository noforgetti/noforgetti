//! The menu at the icon on Windows: a small window of the app's own. Windows' classic menu knows neither icons nor dark
//! mode, and looks thirty years old beside the rest. The entries and what they do are `tray::lines` and `tray::act`.

use crate::theme::{Brand, scaled};
use crate::tray::{self, Line};
use crate::ui::widgets::{Tail, entry, entry_danger, entry_with};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::t;
use std::time::Duration;

const WIDTH: f32 = 288.;
/// More than the longest menu needs. The window is see-through, so what is left over does not show; a click there closes
/// the menu like any click beside it.
const HEIGHT: f32 = 560.;
/// Around the menu, for its shadow.
const ROOM: f32 = 16.;
const GAP: f32 = 8.;

#[derive(Default)]
struct Shown(Option<AnyWindowHandle>);
impl Global for Shown {}

/// Where the menu goes: the window, and whether the menu is over the icon (the taskbar is at the bottom) or under it.
#[derive(Debug, PartialEq)]
struct Place {
    window: Bounds<Pixels>,
    above: bool,
}

/// Centred on the icon and just off it, but never over the edge of the screen (`area`, without the taskbar).
fn place(icon: Bounds<Pixels>, area: Bounds<Pixels>, scale: f32) -> Place {
    let (width, height) = (px(WIDTH * scale), px(HEIGHT * scale).min(area.size.height));
    let above = icon.center().y > area.center().y;
    let x = (icon.center().x - width / 2.).min(area.right() - px(12.) - width).max(area.left() + px(12.)) - px(ROOM);
    let y = if above { icon.top().min(area.bottom()) - px(GAP - ROOM) - height } else { icon.bottom().max(area.top()) + px(GAP - ROOM) };
    Place { window: Bounds::new(point(x, y), size(width + px(ROOM * 2.), height)), above }
}

/// Opens the menu at the icon, whose place on the screen is `icon`.
pub fn open(icon: Bounds<Pixels>, cx: &mut App) {
    if let Some(old) = cx.default_global::<Shown>().0.take() {
        let _ = old.update(cx, |_, window, _| window.remove_window());
    }
    let Some(area) = cx.primary_display().map(|d| d.visible_bounds()) else { return };
    // Windows may have switched between light and dark while only the icon was there.
    let appearance = crate::app::model(cx).read(cx).config.general.appearance.clone();
    crate::theme::apply(&appearance, None, cx);
    let place = place(icon, area, f32::from(cx.theme().font_size) / 16.);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(place.window)),
        titlebar: None,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title(t("Noforgetti menu", "Noforgetti-Menü"));
        crate::overlay::see_through(window, cx);
        #[cfg(all(windows, feature = "driver"))]
        crate::as_at_another_scale(window, cx);
        cx.new(|cx| TrayMenu::new(place.above, window, cx))
    });
    cx.spawn(async move |cx| {
        match task.await {
            Ok((window, _)) => cx.update(|cx| cx.default_global::<Shown>().0 = Some(window)),
            Err(e) => log::warn!("the menu at the icon did not open: {e:#}"),
        }
    })
    .detach();
}

#[derive(Clone)]
enum Page {
    Main,
    /// The entries behind one that leads to more, under its name.
    More(String, Vec<(&'static str, String)>),
}

struct TrayMenu {
    menu: Entity<PopupMenu>,
    /// The page an entry leads to: shown when the menu closes over that click, instead of closing the window.
    next: Option<Page>,
    above: bool,
    /// Windows gave the menu the focus; from then on, losing it closes the menu.
    had_focus: bool,
    _closed: Subscription,
    _active: Subscription,
    _tick: Task<()>,
}

impl TrayMenu {
    fn new(above: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (menu, _closed) = Self::page(Page::Main, window, cx);
        window.activate_window();
        let _active = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.had_focus = true;
            } else if this.had_focus {
                close(window, cx);
            }
        });
        // The time of a recording runs on while the menu is open.
        let _tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                if this.update(cx, |this, cx| this.menu.update(cx, |_, cx| cx.notify())).is_err() {
                    break;
                }
            }
        });
        Self { menu, next: None, above, had_focus: false, _closed, _active, _tick }
    }

    fn page(page: Page, window: &mut Window, cx: &mut Context<Self>) -> (Entity<PopupMenu>, Subscription) {
        let view = cx.weak_entity();
        let menu = PopupMenu::build(window, cx, |menu, _, cx| build(page, view, menu, cx));
        window.focus(&menu.focus_handle(cx), cx);
        let closed = cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| match this.next.take() {
            Some(page) => {
                (this.menu, this._closed) = Self::page(page, window, cx);
                cx.notify();
            }
            None => close(window, cx),
        });
        (menu, closed)
    }
}

fn close(window: &mut Window, cx: &mut App) {
    cx.default_global::<Shown>().0 = None;
    window.remove_window();
    crate::rest_in(Duration::from_secs(10), cx);
}

impl Render for TrayMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (above, still) = (self.above, cx.reduce_motion());
        let (contrast, edge, radius) = (Brand::contrast(cx), cx.theme().border, cx.theme().radius);
        h_flex()
            .size_full()
            .p(px(ROOM))
            .map(|el| if above { el.items_end() } else { el.items_start() })
            .child(div().child(self.menu.clone()).when(contrast, |el| el.border_1().border_color(edge).rounded(radius)).with_animation("in", Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()), move |el, t| {
                // From the icon: a few pixels, and only where the system allows movement.
                let way = px(if still { 0. } else { 8. * (1. - t) });
                el.opacity(t).map(|el| if above { el.mb(-way) } else { el.mt(-way) })
            }))
    }
}

fn build(page: Page, view: WeakEntity<TrayMenu>, menu: PopupMenu, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let width = px(WIDTH * f32::from(cx.theme().font_size) / 16.);
    let menu = menu.accessibility_label(t("Noforgetti menu", "Noforgetti-Menü")).min_w(width).max_w(width);
    let go = move |page: Page| {
        let view = view.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, _| this.next = Some(page.clone()));
        }
    };
    let lines = match page {
        Page::Main => tray::lines(cx),
        Page::More(title, entries) => {
            let menu = menu.item(entry(IconName::ChevronLeft, title).on_click(go(Page::Main))).item(PopupMenuItem::separator());
            return entries.into_iter().fold(menu, |menu, (id, text)| menu.item(entry(Icon::empty(), text).on_click(move |_, _, cx| tray::act(id, cx))));
        }
    };
    let menu = menu.item(PopupMenuItem::element(|_, cx| head(cx)).accessibility_label(format!("Noforgetti, {}", tray::status(cx))).on_click(|_, _, cx| tray::act("open", cx)));
    lines.into_iter().fold(menu, |menu, line| match line {
        Line::Separator => menu.item(PopupMenuItem::separator()),
        Line::Entry { id, text, icon, keys, danger } => {
            let item = if danger {
                entry_danger(icon, text)
            } else if keys.is_empty() {
                entry(icon, text)
            } else {
                entry_with(icon, text.into(), Tail::Keys(keys.into()), false)
            };
            menu.item(item.on_click(move |_, _, cx| tray::act(id, cx)))
        }
        Line::More { text, icon, entries } => menu.item(entry_with(icon, text.clone().into(), Tail::More, false).on_click(go(Page::More(text, entries)))),
    })
}

/// The logo and what the app is doing now; a click opens the window.
fn head(cx: &App) -> impl IntoElement + use<> {
    let muted = cx.theme().muted_foreground;
    let recording = tray::recording(cx);
    // Named one by one: made in one place, they would be one and the same to a screen reader.
    let small = |id: &'static str, text: String| Label::new(text).id(id).text_xs().line_height(scaled(16.)).text_color(muted).truncate();
    h_flex()
        .w_full()
        .gap(px(12.))
        .py(px(8.))
        .items_center()
        .child(crate::ui::logo(32.))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    h_flex()
                        .justify_between()
                        .child(Label::new("Noforgetti").text_sm().line_height(scaled(20.)).font_semibold())
                        .child(small("version", env!("CARGO_PKG_VERSION").to_string())),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .when(recording, |el| el.child(div().size(px(6.)).flex_none().rounded_full().bg(Brand::recording(cx))))
                        .child(small("status", tray::status(cx))),
                )
                .children(tray::next(cx).map(|next| small("next", next))),
        )
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that brings in GPUI Kit's own `test` attribute in place of the standard one.
    use super::{ROOM, place};
    use gpui_kit::{Bounds, Pixels, point, px, size};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn the_menu_stays_on_the_screen_and_beside_the_icon() {
        let area = rect(0., 0., 1920., 1032.);
        // Taskbar at the bottom, icon near the right edge: over the icon, ending at the right margin.
        let p = place(rect(1880., 1040., 24., 24.), area, 1.);
        assert!(p.above);
        assert_eq!(p.window.right() - px(ROOM), px(1908.));
        assert_eq!(p.window.bottom() - px(ROOM), px(1024.));
        // Taskbar at the top, icon at the left: under it.
        let p = place(rect(20., 4., 24., 24.), rect(0., 48., 1920., 1032.), 1.);
        assert!(!p.above);
        assert_eq!((p.window.left() + px(ROOM), p.window.top() + px(ROOM)), (px(12.), px(56.)));
        // A low screen with large text: never taller than what is there.
        assert_eq!(place(rect(1200., 700., 24., 24.), rect(0., 0., 1280., 680.), 1.5).window.size.height, px(680.));
    }
}
