//! Everything the app shows about the licence (App-UX "Lizenz"): the page in the settings, the line in the
//! sidebar, the weekly reminder after the trial, and the daily renewal near the end date. The wording and the
//! rules (which state shows which card and buttons) live in `noforgetti_core::license`; this only draws them.
//! Nothing here ever locks anything.

use super::MainView;
use super::widgets::{muted, page};
use crate::app::{self, Model, Section};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::label::Label;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::t;
use noforgetti_core::license::{self, Action, Card, LicenseState, Status};
use std::time::Duration;

/// What the licence pages remember: the state, read from the licence files when something changed (never on
/// every frame).
pub struct Ui {
    pub state: LicenseState,
}

impl Default for Ui {
    fn default() -> Self {
        Self { state: LicenseState { status: Status::Private, reminder_due: false } }
    }
}

impl Model {
    /// Reads the licence files again. Call after anything that can change them.
    pub fn refresh_license(&mut self) {
        self.lic.state = license::state(&self.config, &self.policy, license::today(), false);
    }

    fn remove_license(&mut self, cx: &mut Context<Self>) {
        self.toast = Some(match license::remove_user_license() {
            Ok(()) => t("Licence file removed.", "Lizenzdatei entfernt.").into(),
            Err(e) => format!("{e:#}").into(),
        });
        self.refresh_license();
        cx.notify();
    }
}

/// Once at start: reads the licence and renews it near its end date, a few minutes after start and then once
/// a day. A failure just waits for the next day; offline mode asks for nothing (checked inside `renew`).
pub fn init(cx: &mut App) {
    app::model(cx).update(cx, |m, _| m.refresh_license());
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(180)).await;
        loop {
            let config = cx.update(|cx| app::model(cx).read(cx).config.clone());
            let renewed = cx
                .background_executor()
                .spawn(async move { license::renew(&config, license::today(), |url| noforgetti_core::http::get(url, &[])?.check()?.bytes()) })
                .await;
            if renewed.is_some() {
                cx.update(|cx| app::model(cx).update(cx, |m, cx| {
                    m.refresh_license();
                    cx.notify();
                }));
            }
            cx.background_executor().timer(Duration::from_secs(24 * 3600)).await;
        }
    })
    .detach();
}

/// Settings → Licence: one card whose content depends on the state, and the fine print under it.
pub fn render(m: &Model, cx: &App) -> Div {
    let status = &m.lic.state.status;
    let own_file = matches!(status, Status::Licensed(_) | Status::Expired(_));
    page(t("Licence", "Lizenz"), None, cx)
        .child(card_view(&status.card(), "licence", cx))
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

/// A card as the page and the dialog draw it: small line, title, text, then the buttons in the card's order.
fn card_view(card: &Card, id: &'static str, cx: &App) -> Div {
    let tone = if card.warn { cx.theme().warning } else { cx.theme().muted_foreground };
    v_flex()
        .gap_3()
        .p_5()
        .rounded_lg()
        .border_1()
        .border_color(if card.warn { cx.theme().warning } else { cx.theme().border })
        .bg(cx.theme().group_box)
        .when(!card.kicker.is_empty(), |el| el.child(Label::new(card.kicker.clone()).text_sm().font_medium().text_color(tone)))
        .child(Label::new(card.title.clone()).text_xl().font_semibold())
        .child(Label::new(card.body.clone()).text_color(cx.theme().muted_foreground))
        .when(!card.actions.is_empty(), |el| el.child(buttons(&card.actions, id, false)))
}

fn buttons(actions: &[Action], id: &'static str, in_dialog: bool) -> Div {
    h_flex().gap_2().flex_wrap().items_center().children(actions.iter().enumerate().map(|(i, action)| {
        let action = *action;
        let button = Button::new((id, i)).label(action.label());
        let button = match action {
            Action::Buy | Action::SwitchToBusiness | Action::Renew => button.primary(),
            Action::BuyForTeam | Action::PrivateAfterAll => button.link(),
            Action::Later => button.ghost(),
            _ => button.outline(),
        };
        button.on_click(move |_, window, cx| {
            if in_dialog {
                window.close_dialog(cx);
            }
            run(action, window, cx);
        })
    }))
}

/// What a button of the card or the dialog does.
fn run(action: Action, window: &mut Window, cx: &mut App) {
    match action {
        Action::SwitchToBusiness => app::model(cx).update(cx, |m, cx| {
            let today = license::today();
            m.set(cx, |c| license::set_business(c, true, today));
            m.refresh_license();
        }),
        Action::BuyForTeam | Action::Buy | Action::Manage | Action::Renew => {
            if let Some(url) = action.url() {
                cx.open_url(url);
            }
        }
        Action::LoadFile | Action::LoadOtherFile => pick_file(cx),
        Action::PrivateAfterAll => confirm_private(window, cx),
        Action::CopyItNote => app::model(cx).update(cx, |m, cx| {
            if let Some(note) = m.lic.state.status.it_note() {
                cx.write_to_clipboard(ClipboardItem::new_string(note));
                m.toast = Some(t("Copied", "Kopiert").into());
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

/// "Switch to Private?": only with the tick box, which says who may use Noforgetti for free.
struct PrivateConfirm {
    ticked: bool,
}

impl Render for PrivateConfirm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(muted(t("Private is free and meant for yourself.", "Privat ist kostenlos und für dich selbst gedacht."), cx))
            .child(
                Checkbox::new("private-tick")
                    .checked(self.ticked)
                    .label(t(
                        "I am not self-employed, my organisation has fewer than 250 people, and it does not hand Noforgetti out to me.",
                        "Ich bin nicht selbstständig tätig, meine Organisation hat weniger als 250 Personen und verteilt Noforgetti nicht an mich.",
                    ))
                    .on_click(cx.listener(|this, ticked: &bool, _, cx| {
                        this.ticked = *ticked;
                        cx.notify();
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(Button::new("private-cancel").ghost().label(t("Cancel", "Abbrechen")).on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(
                        Button::new("private-switch")
                            .primary()
                            .label(t("Switch to Private", "Zu Privat wechseln"))
                            .disabled(!self.ticked)
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                                app::model(cx).update(cx, |m, cx| {
                                    let today = license::today();
                                    m.set(cx, |c| license::set_business(c, false, today));
                                    m.refresh_license();
                                });
                            }),
                    ),
            )
    }
}

fn confirm_private(window: &mut Window, cx: &mut App) {
    let view = cx.new(|_| PrivateConfirm { ticked: false });
    window.open_dialog(cx, move |dialog, _, _| dialog.title(t("Switch to Private?", "Zu Privat wechseln?")).child(view.clone()));
}

/// The pill at the foot of the sidebar, only when the licence has something to say: "Business-Test" over "noch 21
/// Tage" and a button ("Kaufen", "Verlängern") when there is one to press; the IT's cases have none. A click on the
/// text opens Settings → Licence. Never a lock, never a window that opens by itself.
pub fn pill(m: &Model, cx: &App) -> Option<AnyElement> {
    let status = &m.lic.state.status;
    let text = status.sidebar()?;
    let warn = !matches!(status, Status::Trial { .. });
    let (title, sub) = match text.split_once(" · ") {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (text.clone(), None),
    };
    let action = status.card().actions.into_iter().next().filter(|a| matches!(a, Action::Buy | Action::Renew));
    let dark = cx.theme().mode.is_dark();
    Some(
        h_flex()
            .id("licence-pill")
            .w_full()
            .min_h(px(48.))
            .py(px(6.))
            .pl(px(16.))
            .pr(px(7.))
            .gap_2()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(if warn { cx.theme().warning.opacity(0.5) } else { cx.theme().border })
            .bg(if dark { rgb(0x262626) } else { rgb(0xFFFFFF) })
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(text.clone())
            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::License, cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(Label::new(title).text_xs().line_height(px(16.)).font_semibold().when(warn, |l| l.text_color(cx.theme().warning)))
                    .children(sub.map(|s| Label::new(s).text_xs().line_height(px(16.)).text_color(cx.theme().muted_foreground))),
            )
            .children(action.map(|action| {
                Button::new("licence-pill-action")
                    .primary()
                    .small()
                    .rounded_full()
                    .px(px(12.))
                    .flex_none()
                    .label(if matches!(action, Action::Renew) { t("Renew", "Verlängern") } else { t("Buy", "Kaufen") })
                    .accessibility_label(action.label())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        run(action, window, cx);
                    })
            }))
            .into_any_element(),
    )
}

/// When the main window opens: after the trial, at most once a week and never during a recording, the dialog
/// "Your Business trial is over". It closes with Esc, a click outside or "Later" and blocks nothing else.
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
        if !m.config.onboarding.done || !license::state(&m.config, &m.policy, today, recording).reminder_due {
            return None;
        }
        let since = m.config.license.business_since.unwrap_or(today);
        let (calls, seconds) = m.entries.iter().filter(|e| e.start.date() >= since).fold((0u64, 0.0), |(n, s), e| (n + 1, s + e.duration.as_seconds_f64()));
        m.set(cx, |c| license::reminder_shown(c, today));
        Some(license::reminder_dialog(calls, seconds))
    });
    let Some(card) = card else { return };
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .title(card.title.clone())
            .child(Label::new(card.body.clone()).text_color(cx.theme().muted_foreground))
            .child(div().pt_3().child(buttons(&card.actions, "reminder", true)))
    });
}
