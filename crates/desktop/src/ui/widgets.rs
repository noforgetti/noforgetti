//! The few building blocks every page uses, so pages read like the spec in `reports/App-UX.md`: a page
//! title with a lead sentence, groups (a box of rows under a heading), rows (title and description left,
//! control right). Descriptions are always visible under the title, never only in a tooltip.

use crate::theme::Brand;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn page(title: impl Into<SharedString>, lead: Option<&str>, cx: &App) -> Div {
    v_flex()
        .w_full()
        .max_w(px(760.))
        .gap_5()
        .px_8()
        .py_6()
        .child(
            v_flex()
                .gap_1()
                .child(Label::new(title).text_2xl().font_semibold())
                .when_some(lead, |el, lead| el.child(Label::new(lead.to_string()).text_color(cx.theme().muted_foreground))),
        )
}

/// A group: optional heading, then a box with rows separated by lines. `locked` shows the organisation badge.
pub fn group(title: Option<&str>, locked: bool, rows: Vec<AnyElement>, cx: &App) -> Div {
    let border = cx.theme().border;
    let count = rows.len();
    // The settings search can jump to a group (the choices inside have no row of their own).
    let jump = title.is_some_and(|t| crate::shell::is_jump_target(t, cx));
    let header = (title.is_some() || locked).then(|| {
        let line = h_flex()
            .gap_2()
            .items_center()
            .when_some(title, |el, t| el.child(Label::new(t.to_string()).text_sm().font_semibold()))
            .when(locked, |el| el.child(locked_badge(cx)));
        if jump {
            line.id("jump-target").anchor_scroll(Some(crate::shell::anchor_for(cx))).px_2().rounded_md().bg(Brand::accent_soft(cx)).into_any_element()
        } else {
            line.into_any_element()
        }
    });
    v_flex()
        .gap_2()
        .children(header)
        .child(
            v_flex()
                .rounded_lg()
                .border_1()
                .border_color(border)
                .bg(cx.theme().group_box)
                .children(rows.into_iter().enumerate().map(move |(i, row)| {
                    div().when(i + 1 < count, |el| el.border_b_1().border_color(border)).child(row)
                })),
        )
}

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
    let title: SharedString = title.into();
    // The row the settings search jumped to: scrolled into view and coloured for a moment.
    let found = crate::shell::is_jump_target(&title, cx);
    let line = h_flex()
        .w_full()
        .gap_4()
        .px_4()
        .py_3()
        .items_center()
        .justify_between()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(Label::new(title))
                .when_some(description, |el, d| el.child(Label::new(d).text_sm().text_color(cx.theme().muted_foreground))),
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
    div().w_full().px_4().py_3().child(content).into_any_element()
}

pub fn muted(text: impl Into<SharedString>, cx: &App) -> Label {
    Label::new(text).text_sm().text_color(cx.theme().muted_foreground)
}
