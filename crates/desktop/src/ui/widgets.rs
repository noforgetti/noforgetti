//! The few building blocks every page uses: a page (one centred column, a large title with a lead sentence), groups
//! (a small heading over a rounded card of rows), rows (title and description left, control right, at least 64 px
//! high). Descriptions are always visible under the title, never only in a tooltip.

use crate::theme::{Brand, scaled};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Copy, Cut, Input, Paste, SelectAll, Textarea};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::native_menu::NativeMenu;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// A page: one calm column in the middle of the window, a large title with a lead sentence, then the groups.
pub fn page(title: impl Into<SharedString>, lead: Option<&str>, cx: &App) -> Div {
    v_flex()
        .w_full()
        .max_w(px(PAGE_WIDTH))
        .mx_auto()
        .gap(px(32.))
        .px(px(32.))
        .pt(px(24.))
        .pb(px(48.))
        .child(
            v_flex()
                .gap(px(6.))
                .child(Label::new(title).text_size(scaled(24.)).line_height(scaled(32.)).font_semibold())
                .when_some(lead, |el, lead| el.child(Label::new(lead.to_string()).text_sm().line_height(scaled(22.)).text_color(cx.theme().muted_foreground))),
        )
}

/// A checkbox with its words. The kit gives them a line so low that the tails of "g" and "p" are cut off.
pub fn check(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Checkbox {
    let text = text.into();
    Checkbox::new(id).accessibility_label(text.clone()).child(Label::new(text).line_height(relative(1.45)).mt(px(-1.5)))
}

/// What every text field has here: an edge that stands out from the page more than a button's does, and the right-click
/// menu in the language of the app (the kit has no German one).
pub trait Field {
    fn field(self, cx: &App) -> Self;
}

fn edit_menu(menu: NativeMenu, _: &mut Window, _: &mut App) -> NativeMenu {
    menu.menu("Ausschneiden", Box::new(Cut)).menu("Kopieren", Box::new(Copy)).menu("Einfügen", Box::new(Paste)).separator().menu("Alles auswählen", Box::new(SelectAll))
}

macro_rules! fields {
    ($($field:ty),*) => {
        $(impl Field for $field {
            fn field(self, cx: &App) -> Self {
                let field = self.border_color(Brand::field_edge(cx));
                if noforgetti_core::i18n::german() { field.context_menu(edit_menu) } else { field }
            }
        })*
    };
}
fields!(Input, Textarea);

/// The column of the settings and the other pages; the history and "Fragen" are a little wider.
pub const PAGE_WIDTH: f32 = 704.;

/// A group: optional heading, then a rounded card with rows separated by lines. `locked` shows the organisation badge.
///
/// Its head and each row have ids of their own (the call site and the title), so equal words in two groups stay two
/// elements for a screen reader.
#[track_caller]
pub fn group(title: Option<&str>, locked: bool, rows: Vec<AnyElement>, cx: &App) -> Div {
    let name = format!("{}:{}", std::panic::Location::caller(), title.unwrap_or_default());
    let border = cx.theme().border;
    let separator = if cx.theme().mode.is_dark() { rgb(0x4D4D4B) } else { rgb(0xDCDCD4) };
    let count = rows.len();
    // The settings search can jump to a group (the choices inside have no row of their own).
    let jump = title.is_some_and(|t| crate::shell::is_jump_target(t, cx));
    let header = (title.is_some() || locked).then(|| {
        let line = h_flex()
            .gap_2()
            .items_center()
            .when_some(title, |el, t| el.child(Label::new(t.to_string()).text_size(scaled(13.)).line_height(scaled(18.)).font_medium().text_color(cx.theme().muted_foreground)))
            .when(locked, |el| el.child(locked_badge(cx)));
        if jump {
            line.id("jump-target").anchor_scroll(Some(crate::shell::anchor_for(cx))).rounded(px(6.)).bg(Brand::accent_soft(cx)).into_any_element()
        } else {
            line.id(SharedString::from(format!("head:{name}"))).into_any_element()
        }
    });
    v_flex()
        .gap(px(10.))
        .children(header)
        .child(
            v_flex()
                .id(SharedString::from(format!("group:{name}")))
                .rounded(px(12.))
                .border_1()
                .border_color(border)
                .bg(cx.theme().group_box)
                .overflow_hidden()
                // Between rows a fine dashed line that stops short of the card's edges.
                .children(rows.into_iter().enumerate().map(move |(i, row)| {
                    v_flex().id(i).child(row).when(i + 1 < count, |el| el.child(dashes(separator)))
                })),
        )
}

/// A fine dashed line between two rows, inset from the card's edges. Drawn as short pieces: the renderer has no dashed
/// borders on every system.
fn dashes(color: Rgba) -> impl IntoElement {
    h_flex().mx(px(16.)).h_px().gap(px(3.)).overflow_hidden().children((0..160).map(move |_| div().w(px(4.)).h_px().flex_none().bg(color)))
}

/// Something is being done: a small ring that turns, unless the system asks for less motion.
pub fn busy(cx: &App) -> impl IntoElement {
    Spinner::new().icon(IconName::LoaderCircle).with_size(scaled(14.).to_pixels(cx.theme().font_size)).color(cx.theme().muted_foreground).ease(|t| t)
}

/// A one-time note at the top of a page ("Automatik ist pausiert"): a softly tinted card with a button.
#[track_caller]
pub fn notice_card(text: impl Into<SharedString>, action: impl IntoElement, cx: &App) -> Div {
    let dark = cx.theme().mode.is_dark();
    h_flex()
        .w_full()
        .gap_4()
        .px(px(18.))
        .py(px(14.))
        .items_center()
        .rounded(px(12.))
        .border_1()
        .border_color(if dark { rgb(0x3F3149) } else { rgb(0xE4DCE9) })
        .bg(if dark { rgb(0x2B2233) } else { rgb(0xF6F2F8) })
        .child(Label::new(text).text_sm().line_height(scaled(20.)).flex_1().min_w_0())
        .child(div().flex_none().child(action))
}

#[track_caller]
pub fn locked_badge(cx: &App) -> impl IntoElement {
    h_flex()
        .gap_1()
        .items_center()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(IconName::Info).xsmall())
        .child(Label::new(noforgetti_core::i18n::t("Set by your organisation", "Von deiner Organisation festgelegt")).text_xs())
}

pub fn row(title: impl Into<SharedString>, description: Option<SharedString>, control: impl IntoElement, cx: &App) -> AnyElement {
    row_with(None, title.into(), description, control.into_any_element(), cx)
}

/// A row with a small icon tile on the left, as most settings rows have.
pub fn row_i(icon: impl Into<Icon>, title: impl Into<SharedString>, description: Option<SharedString>, control: impl IntoElement, cx: &App) -> AnyElement {
    row_with(Some(icon.into()), title.into(), description, control.into_any_element(), cx)
}

fn row_with(icon: Option<Icon>, title: SharedString, description: Option<SharedString>, control: AnyElement, cx: &App) -> AnyElement {
    // The row the settings search jumped to: scrolled into view and coloured for a moment.
    let found = crate::shell::is_jump_target(&title, cx);
    // Its own id, so the same icon or words in two rows of one card stay two elements for screen readers.
    let line = h_flex()
        .id(SharedString::from(format!("row:{title}")))
        .w_full()
        .flex_wrap()
        .min_h(scaled(64.))
        .gap(px(14.))
        .px(px(16.))
        .py(px(12.))
        .items_center()
        .justify_between()
        .when_some(icon, |el, icon| {
            el.child(
                div()
                    .size(px(32.))
                    .flex_none()
                    .rounded(px(8.))
                    .bg(cx.theme().muted)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon.small().text_color(cx.theme().muted_foreground)),
            )
        })
        .child(
            // With large text in a narrow window the control goes under the words instead of squeezing them.
            v_flex()
                .flex_1()
                .min_w(px(180.))
                .gap(px(2.))
                .child(Label::new(title).text_sm().line_height(scaled(20.)).font_medium())
                .when_some(description, |el, d| el.child(hint(d, cx))),
        )
        .child(div().flex_none().child(control));
    if found {
        div().id("jump-target").anchor_scroll(Some(crate::shell::anchor_for(cx))).bg(Brand::accent_soft(cx)).child(line).into_any_element()
    } else {
        line.into_any_element()
    }
}

/// A row whose content spans the whole width (radio lists, text fields).
pub fn wide_row(content: impl IntoElement) -> AnyElement {
    div().w_full().px(px(16.)).py(px(14.)).child(content).into_any_element()
}

/// What stands at the right end of a menu entry. Only the menu at the icon on Windows has more than nothing there.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Tail {
    None,
    /// The keys that do the same.
    Keys(SharedString),
    /// It leads to more entries.
    More,
}

/// An entry of a menu of things to do: a 16 px icon with room beside it, in a row high enough to hit.
pub fn entry(icon: impl Into<Icon>, text: impl Into<SharedString>) -> PopupMenuItem {
    entry_with(icon.into(), text.into(), Tail::None, false)
}

/// An entry that deletes something: in red, and the last of its menu.
pub fn entry_danger(icon: impl Into<Icon>, text: impl Into<SharedString>) -> PopupMenuItem {
    entry_with(icon.into(), text.into(), Tail::None, true)
}

pub fn entry_with(icon: Icon, text: SharedString, tail: Tail, danger: bool) -> PopupMenuItem {
    let name = match &tail {
        Tail::Keys(keys) => format!("{text}, {keys}").into(),
        _ => text.clone(),
    };
    PopupMenuItem::element(move |_, cx| {
        let quiet = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .h(scaled(32.))
            .gap(px(10.))
            .items_center()
            .when(danger, |el| el.text_color(cx.theme().danger))
            .child(icon.clone().size(px(16.)).flex_none())
            .child(div().flex_1().whitespace_nowrap().child(text.clone()))
            .map(|el| match &tail {
                Tail::None => el,
                Tail::Keys(keys) => el.child(div().pl_4().text_xs().text_color(quiet).child(keys.clone())),
                Tail::More => el.child(Icon::new(IconName::ChevronRight).size(px(14.)).text_color(quiet)),
            })
    })
    .accessibility_label(name)
}

/// The words under a title, in rows and choices alike.
#[track_caller]
pub fn hint(text: impl Into<SharedString>, cx: &App) -> Label {
    muted(text, cx).text_size(scaled(13.)).line_height(scaled(18.))
}

/// A quiet line. Named by where it is called (`track_caller`): with one name for all of them a screen reader would read
/// only the first on a page.
#[track_caller]
pub fn muted(text: impl Into<SharedString>, cx: &App) -> Label {
    Label::new(text).text_sm().text_color(cx.theme().muted_foreground)
}
