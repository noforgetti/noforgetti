//! Everything the app shows about the licence: the page in the settings, the line in the sidebar when a
//! support package ran out, the one-time support hint, and the daily renewal near the end date. The wording
//! and the rules live in `noforgetti_core::license`; this only draws them. Nothing here ever locks anything.

use super::MainView;
use super::widgets::{muted, page};
use crate::app::{self, Model, Section, Tone};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::t;
use noforgetti_core::license::{self, Action, Card, LicenseState, Status, Tier};
use std::time::Duration;

/// What the licence pages remember: the state, read from the licence files when something changed (never on
/// every frame).
pub struct Ui {
    pub state: LicenseState,
}

impl Default for Ui {
    fn default() -> Self {
        Self { state: LicenseState { status: Status::Free, hint_due: false } }
    }
}

impl Model {
    /// Reads the licence files again. Call after anything that can change them.
    pub fn refresh_license(&mut self) {
        self.lic.state = license::state(&self.config, &self.policy, license::today(), false);
    }

    fn remove_license(&mut self, cx: &mut Context<Self>) {
        match license::remove_user_license() {
            Ok(()) => self.say(Tone::Success, t("Licence file removed.", "Lizenzdatei entfernt.")),
            Err(e) => self.say(Tone::Error, format!("{e:#}")),
        }
        self.refresh_license();
        cx.notify();
    }
}

/// Once at start: notes the first start (for the support hint), reads the licence and renews it near its end
/// date, a few minutes after start and then once a day. A failure just waits for the next day; offline mode asks
/// for nothing (checked inside `renew`).
pub fn init(cx: &mut App) {
    app::model(cx).update(cx, |m, cx| {
        let today = license::today();
        m.set(cx, |c| {
            license::note_first_start(c, today);
        });
        m.refresh_license();
    });
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(180)).await;
        loop {
            let config = cx.update(|cx| app::model(cx).read(cx).config.clone());
            // Also without a newer file: the app runs for weeks, and what the page says about the date moves on.
            let _ = cx
                .background_executor()
                .spawn(async move { license::renew(&config, license::today(), |url| noforgetti_core::http::get(url, &[])?.check()?.bytes()) })
                .await;
            cx.update(|cx| app::model(cx).update(cx, |m, cx| {
                m.refresh_license();
                cx.notify();
            }));
            cx.background_executor().timer(Duration::from_secs(24 * 3600)).await;
        }
    })
    .detach();
}

/// Settings → Licence: one card whose content depends on the state, and the fine print under it.
pub fn render(m: &Model, cx: &App) -> Div {
    let status = &m.lic.state.status;
    let own_file = matches!(status, Status::Licensed(_) | Status::Expired(_) | Status::Supporter(_));
    page(t("Licence", "Lizenz"), None, cx)
        .child(card_view(&status.card(), "licence", cx))
        .children(status.company_card().map(|card| card_view(&card, "company", cx)))
        .when(own_file, |el| {
            el.child(
                h_flex().child(
                    Button::new("remove-licence")
                        .link()
                        .small()
                        .label(t("Remove licence file", "Lizenzdatei entfernen"))
                        .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.remove_license(cx))),
                ),
            )
        })
        .child(muted(license::fine_print(), cx))
        .child(h_flex().child(
            Button::new("licence-terms").link().small().label(t("Read the licence terms", "Lizenzbedingungen lesen")).on_click(|_, _, cx| super::about::open_licence_terms(cx)),
        ))
}

/// A card of the page: small line, title, text, then the buttons in the card's order. The ID keeps two cards apart, or a
/// screen reader would read only the first (texts are named by where they are made).
fn card_view(card: &Card, id: &'static str, cx: &App) -> Stateful<Div> {
    let tone = if card.warn { cx.theme().warning } else { cx.theme().muted_foreground };
    v_flex()
        .id(id)
        .gap_3()
        .p_5()
        .rounded(px(12.))
        .border_1()
        .border_color(if card.warn { cx.theme().warning } else { cx.theme().border })
        .bg(cx.theme().group_box)
        .when(!card.kicker.is_empty(), |el| el.child(Label::new(card.kicker.clone()).text_sm().font_medium().text_color(tone)))
        .child(Label::new(card.title.clone()).text_size(crate::theme::scaled(18.)).line_height(crate::theme::scaled(26.)).font_semibold())
        .child(muted(card.body.clone(), cx).line_height(crate::theme::scaled(22.)))
        .when(!card.actions.is_empty(), |el| el.child(buttons(&card.actions, id, false)))
}

fn buttons(actions: &[Action], id: &'static str, in_dialog: bool) -> Div {
    h_flex().pt_1().gap_2().flex_wrap().items_center().children(actions.iter().enumerate().map(|(i, action)| button(*action, (id, i), in_dialog)))
}

fn button(action: Action, id: impl Into<ElementId>, in_dialog: bool) -> Button {
    let button = Button::new(id).label(action.label());
    let button = match action {
        Action::ChooseSupport | Action::Renew | Action::Support(Tier::Monthly3) => button.primary(),
        Action::OtherAmount => button.link(),
        Action::ForOrganisations if in_dialog => button.link(),
        Action::Later => button.ghost(),
        _ => button.outline(),
    };
    button.on_click(move |_, window, cx| {
        if in_dialog {
            window.close_dialog(cx);
        }
        run(action, window, cx);
    })
}

/// The support dialogs ("Support Noforgetti…" and the one-time hint): the text, the monthly amounts side by side
/// at equal width, then "Once, or another amount…" and, in the hint, the packages for companies and "No thanks".
fn open_card_dialog(card: Card, id: &'static str, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, cx| {
        let (monthly, rest): (Vec<Action>, Vec<Action>) = card.actions.iter().partition(|a| matches!(a, Action::Support(_)));
        dialog
            .title(card.title.clone())
            .width(px(540.))
            .child(muted(card.body.clone(), cx).line_height(crate::theme::scaled(22.)))
            .child(
                v_flex()
                    .pt_3()
                    .gap_3()
                    .child(h_flex().gap_2().children(monthly.iter().enumerate().map(|(i, a)| button(*a, (id, i), true).flex_1())))
                    .child(h_flex().gap_4().items_center().children(rest.iter().enumerate().map(|(i, a)| button(*a, (id, 10 + i), true)))),
            )
    });
}

/// What a button of the card or the dialog does.
fn run(action: Action, window: &mut Window, cx: &mut App) {
    match action {
        Action::ChooseSupport => open_card_dialog(license::support_dialog(), "support", window, cx),
        Action::Support(_) | Action::OtherAmount | Action::ForOrganisations | Action::Manage | Action::Renew => {
            if let Some(url) = action.url() {
                cx.open_url(url);
            }
        }
        Action::LoadFile | Action::LoadOtherFile => pick_file(cx),
        Action::CopyItNote => app::model(cx).update(cx, |m, cx| {
            if let Some(note) = m.lic.state.status.it_note() {
                cx.write_to_clipboard(ClipboardItem::new_string(note));
                m.say(Tone::Success, t("Copied", "Kopiert"));
                cx.notify();
            }
        }),
        Action::Later => {}
    }
}

/// "Load licence file…": the user picks the file, `import_license` checks it and the page shows the result.
fn pick_file(cx: &mut App) {
    let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t("Choose file", "Datei wählen").into()) });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = rx.await {
            if let Some(file) = paths.into_iter().next() {
                cx.update(|cx| super::load_license(&file, cx));
            }
        }
    })
    .detach();
}

/// The pill at the foot of the sidebar, only when a support package ran out: the line and "Verlängern" when
/// there is something to press (IT's case has none). A click on the text opens Settings → Licence. Never a lock,
/// never a window that opens by itself.
pub fn pill(m: &Model, cx: &App) -> Option<AnyElement> {
    let status = &m.lic.state.status;
    let text = status.sidebar()?;
    let (title, sub) = match text.split_once(" · ") {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (text.clone(), None),
    };
    let action = status.card().actions.into_iter().next().filter(|a| matches!(a, Action::Renew));
    let dark = cx.theme().mode.is_dark();
    Some(
        h_flex()
            .id("licence-pill")
            .w_full()
            .min_h(crate::theme::scaled(48.))
            .py(px(6.))
            .pl(px(16.))
            .pr(px(7.))
            .gap_2()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(cx.theme().warning.opacity(0.5))
            .bg(if dark { rgb(0x262626) } else { rgb(0xFFFFFF) })
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(|s| s.border_color(cx.theme().ring))
            .role(Role::Button)
            .aria_label(text.clone())
            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::License, cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(Label::new(title).text_xs().line_height(crate::theme::scaled(16.)).font_semibold().text_color(cx.theme().warning))
                    .children(sub.map(|s| Label::new(s).text_xs().line_height(crate::theme::scaled(16.)).text_color(cx.theme().muted_foreground))),
            )
            .children(action.map(|action| {
                Button::new("licence-pill-action")
                    .primary()
                    .small()
                    .rounded_full()
                    .px(px(12.))
                    .flex_none()
                    .label(t("Renew", "Verlängern"))
                    .accessibility_label(action.label())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        run(action, window, cx);
                    })
            }))
            .into_any_element(),
    )
}

/// When the main window opens: 30 days after the first start, once ever and never during a recording, the hint
/// "Enjoying Noforgetti?". It closes with Esc, a click outside or "No thanks" and blocks nothing else.
pub fn on_open(window: &mut Window, cx: &mut Context<MainView>) {
    app::model(cx).update(cx, |m, _| m.refresh_license());
    cx.spawn_in(window, async move |_, cx| {
        // The window is not complete while it is built; dialogs need it complete.
        cx.background_executor().timer(Duration::from_millis(600)).await;
        let _ = cx.update(|window, cx| remind(window, cx));
    })
    .detach();
}

fn remind(window: &mut Window, cx: &mut App) {
    let recording = crate::recording::state(cx).read(cx).active.is_some();
    if recording || window.has_active_dialog(cx) {
        return;
    }
    let card = app::model(cx).update(cx, |m, cx| {
        let today = license::today();
        if !m.config.onboarding.done || crate::install::for_everyone() || !license::state(&m.config, &m.policy, today, recording).hint_due {
            return None;
        }
        let since = m.config.license.first_seen.unwrap_or(today);
        let (calls, seconds) = m.entries.iter().filter(|e| e.start.date() >= since).fold((0u64, 0.0), |(n, s), e| (n + 1, s + e.duration.as_seconds_f64()));
        m.set(cx, |c| license::hint_shown(c, today));
        Some(license::hint_dialog(calls, seconds))
    });
    let Some(card) = card else { return };
    open_card_dialog(card, "reminder", window, cx);
}
