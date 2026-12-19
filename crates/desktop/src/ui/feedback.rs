//! "Feedback senden" (App-UX: from Einstellungen → Info and the menu at the tray icon): something is stuck,
//! an idea, praise. Problems and praise go straight to the project (core `feedback`), ideas open GitHub
//! Discussions, where people vote. What goes along is listed under the field before sending.

use crate::app;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::feedback::{self, Kind};
use noforgetti_core::i18n::t;

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Problem,
    Idea,
    Praise,
}

pub struct FeedbackForm {
    choice: Choice,
    text: Entity<TextareaState>,
    with_log: bool,
    sending: bool,
    error: Option<SharedString>,
}

/// Opens the main window if needed and shows the form in it.
pub fn open(cx: &mut App) {
    crate::open_main(cx);
    cx.spawn(async move |cx| {
        // The window may still be opening (a cold start takes a few seconds); wait for it.
        for _ in 0..300 {
            let handle = cx.update(|cx| crate::main_window(cx));
            if let Some(h) = handle {
                let shown = cx.update(|cx| h.update(cx, |_, window, cx| show(window, cx)));
                log::info!("feedback form: {}", if shown.is_ok() { "shown" } else { "window gone" });
                return;
            }
            cx.background_executor().timer(std::time::Duration::from_millis(50)).await;
        }
        log::warn!("feedback form: the main window did not open");
    })
    .detach();
}

pub fn show(window: &mut Window, cx: &mut App) {
    let text = cx.new(|cx| TextareaState::new(window, cx).placeholder(placeholder(Choice::Problem)));
    let form = cx.new(|cx| {
        // "Senden" turns on as soon as there is text.
        cx.observe(&text, |_, _, cx| cx.notify()).detach();
        FeedbackForm { choice: Choice::Problem, text, with_log: false, sending: false, error: None }
    });
    window.open_dialog(cx, move |dialog, _, _| dialog.title(t("Send feedback", "Feedback senden")).width(px(520.)).child(form.clone()));
}

fn placeholder(choice: Choice) -> &'static str {
    match choice {
        Choice::Problem => t("What did you do, what did you expect, and what happened instead?", "Was hast du gemacht, was hast du erwartet, und was ist stattdessen passiert?"),
        Choice::Idea => t("What should Noforgetti do?", "Was soll Noforgetti können?"),
        Choice::Praise => t("What do you like?", "Was gefällt dir?"),
    }
}

impl FeedbackForm {
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let message = self.text.read(cx).value().trim().to_string();
        if message.is_empty() || self.sending {
            return;
        }
        if self.choice == Choice::Idea {
            cx.open_url(&feedback::idea_url(&message));
            window.close_dialog(cx);
            return;
        }
        let kind = if self.choice == Choice::Problem { Kind::Problem } else { Kind::Praise };
        let with_log = self.with_log && kind == Kind::Problem;
        let facts = feedback::facts(&app::model(cx).read(cx).config);
        self.sending = true;
        self.error = None;
        cx.notify();
        let task = cx.background_executor().spawn(async move { feedback::send_feedback(kind, &message, &facts, with_log) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.sending = false;
                match result {
                    Ok(()) => {
                        window.close_dialog(cx);
                        window.push_notification(t("Thanks! Your feedback has arrived.", "Danke! Dein Feedback ist angekommen."), cx);
                    }
                    Err(e) => this.error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for FeedbackForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let offline = app::model(cx).read(cx).config.privacy.offline;
        let choices = [
            (Choice::Problem, t("Something is stuck", "Etwas klemmt")),
            (Choice::Idea, t("An idea", "Eine Idee")),
            (Choice::Praise, t("Praise", "Lob")),
        ];
        let tabs = h_flex().gap_1().children(choices.into_iter().enumerate().map(|(i, (choice, label))| {
            let chosen = self.choice == choice;
            Button::new(("feedback-kind", i))
                .small()
                .label(label)
                .toggled(chosen)
                .when(chosen, |b| b.primary())
                .when(!chosen, |b| b.ghost())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choice = choice;
                    this.text.update(cx, |s, cx| s.set_placeholder(placeholder(choice), window, cx));
                    cx.notify();
                }))
        }));
        let fine_print = if self.choice == Choice::Idea {
            t("Opens GitHub Discussions in the browser, where others can vote for it.", "Öffnet GitHub Discussions im Browser, dort können andere dafür stimmen.")
        } else {
            t("Version and system are included. No recordings, no transcripts.", "Version und System gehen mit. Keine Aufnahmen, keine Transkripte.")
        };
        let facts = feedback::facts(&app::model(cx).read(cx).config)
            .into_iter()
            .map(|f| format!("{}: {}", f.label, f.value))
            .collect::<Vec<_>>()
            .join(" · ");
        let empty = self.text.read(cx).value().trim().is_empty();
        let _ = window;
        v_flex()
            .gap_3()
            .child(tabs)
            .child(Label::new(if self.choice == Choice::Problem { t("What happened?", "Was ist passiert?") } else { "" }).font_medium())
            .child(Textarea::new(&self.text).h(px(140.)))
            .when(self.choice == Choice::Problem, |el| {
                el.child(
                    Checkbox::new("feedback-log")
                        .label(t("Attach the last 300 lines of the log. May contain meeting titles.", "Die letzten 300 Zeilen des Protokolls anhängen. Kann Titel von Gesprächen enthalten."))
                        .checked(self.with_log)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.with_log = *checked;
                            cx.notify();
                        })),
                )
            })
            .child(Label::new(fine_print).text_sm().text_color(cx.theme().muted_foreground))
            .when(self.choice != Choice::Idea, |el| el.child(Label::new(facts).text_xs().text_color(cx.theme().muted_foreground)))
            .when(offline && self.choice != Choice::Idea, |el| {
                el.child(Label::new(t("Offline mode is on: nothing is sent.", "Offline-Modus ist an: Es wird nichts gesendet.")).text_sm().text_color(cx.theme().danger))
            })
            .when_some(self.error.clone(), |el, e| el.child(Label::new(e).text_sm().text_color(cx.theme().danger)))
            .child(
                h_flex().justify_end().child(
                    Button::new("feedback-send")
                        .primary()
                        .label(if self.choice == Choice::Idea { t("Open GitHub", "GitHub öffnen") } else { t("Send", "Senden") })
                        .loading(self.sending)
                        .disabled(empty || (offline && self.choice != Choice::Idea))
                        .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                ),
            )
    }
}
