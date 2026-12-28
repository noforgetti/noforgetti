//! "Fragen": ask a question about the notes. The answer streams in as a card with its sources; a click on
//! a source opens that note at the time, and "‹ Fragen" brings one back to the same answer. The state lives in
//! the model, so it survives a visit to a note or the settings, and a running question goes on meanwhile.

use super::widgets::Field as _;
use super::job::{self, Progress};
use super::widgets::muted;
use crate::app::{self, Model, Route, Section, Tone};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::i18n::t;
use noforgetti_core::summary::ask::{self, Reply};
use noforgetti_core::summary::{self, Destination};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub enum Phase {
    #[default]
    Idle,
    /// Searching, then the answer as it streams in.
    Asking { question: String, status: String, text: String, cancel: Arc<AtomicBool> },
    Answer { question: String, reply: Reply },
    Failed { question: String, message: String, not_set_up: bool },
}

#[derive(Default)]
pub struct AskState {
    pub phase: Phase,
    /// What the box holds, so it is still there after a visit to a note.
    pub draft: String,
    /// The one conversation the questions are about, with its title; all of them without.
    pub about: Option<(std::path::PathBuf, String)>,
    /// Counts questions: the id of the answer's text, so a new answer is laid out fresh.
    pub serial: u64,
    /// Text for the live region ("Antwort fertig").
    pub announce: String,
}

impl Model {
    /// Asks the notes. A question that is still running is stopped first.
    pub fn ask_question(&mut self, question: String, cx: &mut Context<Self>) {
        let question = question.trim().to_string();
        if question.is_empty() {
            return;
        }
        self.cancel_ask(cx);
        self.ask.serial += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.ask.phase = Phase::Asking {
            question: question.clone(),
            status: t("Searching your conversations …", "Durchsuche deine Gespräche …").into(),
            text: String::new(),
            cancel: cancel.clone(),
        };
        let config = self.config.clone();
        let (q, about) = (question.clone(), self.ask.about.clone());
        let rx = job::spawn(cancel, move |ctl| match &about {
            Some((note, _)) => ask::ask_about(&config, note, &q, ctl),
            None => ask::ask(&config, &q, ctl),
        });
        let serial = self.ask.serial;
        job::pump(rx, cx, move |this: &mut Model, p, cx| {
            // A newer question replaced this one: its late reports are ignored.
            if this.ask.serial != serial {
                return;
            }
            match p {
                Progress::Status(s) => {
                    if let Phase::Asking { status, .. } = &mut this.ask.phase {
                        *status = s;
                    }
                }
                Progress::Text(piece) => {
                    if let Phase::Asking { text, .. } = &mut this.ask.phase {
                        text.push_str(&piece);
                    }
                }
                Progress::Done(Ok(reply)) => {
                    this.ask.announce = t("Answer ready", "Antwort fertig").into();
                    this.ask.phase = Phase::Answer { question: question.clone(), reply };
                }
                Progress::Done(Err(e)) => {
                    this.ask.phase = match job::failure(&e) {
                        Some(message) => {
                            this.ask.announce = t("No answer", "Keine Antwort").into();
                            Phase::Failed { question: question.clone(), message, not_set_up: matches!(summary::destination(&this.config), Destination::NotSet) }
                        }
                        None => Phase::Idle,
                    };
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    /// The answer stops, and at once: what the model still says is not listened to any more.
    pub fn cancel_ask(&mut self, cx: &mut Context<Self>) {
        if let Phase::Asking { cancel, .. } = &self.ask.phase {
            cancel.store(true, Ordering::Relaxed);
            self.ask.serial += 1;
            self.ask.phase = Phase::Idle;
        }
        cx.notify();
    }

    /// "Dieses Gespräch fragen": the page for questions, about this one only.
    pub fn ask_about(&mut self, note: std::path::PathBuf, title: String, cx: &mut Context<Self>) {
        self.set_ask_about(Some((note, title)), cx);
        self.go(Route::Ask, cx);
    }

    /// An answer about something else does not stay under the new choice.
    fn set_ask_about(&mut self, about: Option<(std::path::PathBuf, String)>, cx: &mut Context<Self>) {
        if self.ask.about != about {
            self.cancel_ask(cx);
            (self.ask.about, self.ask.phase) = (about, Phase::Idle);
        }
        cx.notify();
    }
}

pub struct AskView {
    input: Entity<InputState>,
    was_open: bool,
    hint: &'static str,
    _subs: Vec<Subscription>,
}

impl AskView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = app::model(cx).read(cx).ask.draft.clone();
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx);
            s.set_value(draft, window, cx);
            s
        });
        let subs = vec![cx.subscribe_in(&input, window, |this, input, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.submit(window, cx),
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                app::model(cx).update(cx, |m, _| m.ask.draft = text);
            }
            _ => {}
        })];
        Self { input, _subs: subs, was_open: false, hint: "" }
    }

    /// Who opens the page wants to type. Called while it is drawn.
    fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.was_open, true) {
            let input = self.input.clone();
            window.defer(cx, move |window, cx| input.update(cx, |input, cx| input.focus(window, cx)));
        }
    }

    /// Another page is shown.
    pub fn left(&mut self) {
        self.was_open = false;
    }

    /// The question moves from the field to the head of the answer, so the field is free for the next one.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let question = self.input.read(cx).value().to_string();
        let ready = !matches!(summary::destination(&app::model(cx).read(cx).config), Destination::NotSet);
        app::model(cx).update(cx, |m, cx| m.ask_question(question, cx));
        if ready {
            self.write(String::new(), window, cx);
        }
    }

    /// Stops the answer and gives the question back, to change it.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = match &app::model(cx).read(cx).ask.phase {
            Phase::Asking { question, .. } => question.clone(),
            _ => return,
        };
        app::model(cx).update(cx, |m, cx| m.cancel_ask(cx));
        if self.input.read(cx).value().is_empty() {
            self.write(asked, window, cx);
        }
    }

    fn write(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        app::model(cx).update(cx, |m, _| m.ask.draft = text.clone());
        self.input.update(cx, |i, cx| i.set_value(text, window, cx));
    }
}

impl Render for AskView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.take_keyboard(window, cx);
        let model = app::model(cx);
        let about = model.read(cx).ask.about.clone();
        let hint = if about.is_some() { t("Ask something about this conversation", "Frag etwas zu diesem Gespräch") } else { t("Ask something about your conversations", "Frag etwas zu deinen Gesprächen") };
        if std::mem::replace(&mut self.hint, hint) != hint {
            self.input.update(cx, |input, cx| input.set_placeholder(hint, window, cx));
        }
        let m = model.read(cx);
        let destination = summary::destination(&m.config);
        let busy = matches!(m.ask.phase, Phase::Asking { .. });
        let offline_blocks = m.config.privacy.offline && matches!(destination, Destination::Online(_));
        let line = if offline_blocks {
            t(
                "Offline mode is on, so online services are off. Choose a model on this computer under Settings → Summary.",
                "Der Offline-Modus ist an, Online-Dienste sind damit aus. Wähle unter Einstellungen → Zusammenfassung ein Modell auf diesem Rechner.",
            )
            .to_string()
        } else {
            ask::destination_line(&m.config, about.is_some())
        };
        let not_set = matches!(destination, Destination::NotSet);

        let examples = if about.is_some() {
            [
                t("What was decided?", "Was wurde entschieden?"),
                t("What do I have to do?", "Was muss ich tun?"),
                t("Which questions stayed open?", "Welche Fragen blieben offen?"),
            ]
        } else {
            [
                t("What did I promise this week?", "Was habe ich diese Woche zugesagt?"),
                t("What was agreed yesterday?", "Was wurde gestern vereinbart?"),
                t("Which questions are still open?", "Welche Fragen sind noch offen?"),
            ]
        };
        let result: AnyElement = match &m.ask.phase {
            // Nothing to ask yet: say so first; setting up a model can wait until there are calls.
            Phase::Idle if m.entries.is_empty() && m.history_read => card(cx)
                .child(Label::new(t("No conversations yet", "Noch keine Gespräche")).font_semibold())
                .child(muted(t("As soon as you have some, you can ask them here.", "Sobald du welche hast, kannst du sie hier fragen."), cx))
                .into_any_element(),
            Phase::Idle if not_set => setup_card(cx).into_any_element(),
            Phase::Idle => div().into_any_element(),
            Phase::Asking { question, status, text, .. } => answer_card(question, text, None, Some(status.clone()), m.ask.serial, cx).into_any_element(),
            Phase::Answer { question, reply } => answer_card(question, &reply.text, Some(reply), None, m.ask.serial, cx).into_any_element(),
            Phase::Failed { question, message, not_set_up } => failure_card(question, message, *not_set_up, cx).into_any_element(),
        };
        let idle = matches!(m.ask.phase, Phase::Idle);
        let announce = m.ask.announce.clone();

        let dark = cx.theme().mode.is_dark();
        // Like the conversations: a head in the middle, one large field with the send button in it, the examples
        // as small chips in a row, the answer under it.
        let field = h_flex()
            .w_full()
            .h(crate::theme::scaled(56.))
            .pl(px(20.))
            .pr(px(8.))
            .gap_2()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(cx.theme().border)
            .bg(if dark { rgb(0x2F2F2F) } else { rgb(0xFFFFFF) })
            .child(div().flex_1().min_w_0().child(Input::new(&self.input).field(cx).appearance(false).aria_label(t("Your question", "Deine Frage"))))
            .child(if busy {
                Button::new("ask-cancel").ghost().rounded_full().h(crate::theme::scaled(36.)).px(px(14.)).label(t("Cancel", "Abbrechen")).on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx)))
            } else {
                Button::new("ask-go")
                    .primary()
                    .rounded_full()
                    .size(px(40.))
                    .icon(Icon::new(IconName::ArrowUp).text_color(cx.theme().primary_foreground))
                    .accessibility_label(t("Ask", "Fragen"))
                    .tooltip(t("Ask", "Fragen"))
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
            });
        v_flex()
            .w_full()
            .max_w(px(784.))
            .mx_auto()
            .px(px(32.))
            .pt(px(28.))
            .pb(px(40.))
            .gap(px(20.))
            .child(
                v_flex()
                    .w_full()
                    .items_center()
                    .gap(px(4.))
                    .pb(px(8.))
                    .child(
                        div()
                            .size(px(40.))
                            .rounded(px(12.))
                            .bg(cx.theme().muted)
                            .flex()
                            .items_center()
                            .justify_center()
                            .mb(px(8.))
                            .child(Icon::new(gpui_kit::assets::IconName::MessageCircleQuestionMark).text_color(cx.theme().muted_foreground)),
                    )
                    .child(Label::new(t("Ask", "Fragen")).text_size(crate::theme::scaled(28.)).line_height(crate::theme::scaled(36.)).font_semibold())
                    .child(muted(t("Answers come from your notes, with their source.", "Die Antworten kommen aus deinen Notizen, mit Quelle."), cx).text_size(crate::theme::scaled(13.))),
            )
            .when_some(about, |el, (_, title)| {
                // Which conversation it is about, and the way back to all of them.
                el.child(
                    h_flex().w_full().justify_center().child(
                        Button::new("ask-all")
                            .outline()
                            .small()
                            .rounded_full()
                            .max_w_full()
                            .tooltip(t("Ask all conversations again", "Wieder alle Gespräche fragen"))
                            .accessibility_label(t("Only “{}”. Ask all conversations again", "Nur „{}“. Wieder alle Gespräche fragen").replace("{}", &title))
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .items_center()
                                    .child(Icon::new(IconName::FileText).xsmall())
                                    .child(Label::new(title).text_sm().truncate().min_w_0())
                                    .child(Icon::new(IconName::Close).xsmall()),
                            )
                            .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.set_ask_about(None, cx))),
                    ),
                )
            })
            .child(field)
            .when(idle && !not_set, |el| {
                el.child(
                    h_flex().w_full().gap_2().flex_wrap().justify_center().children(examples.into_iter().enumerate().map(|(i, text)| {
                        Button::new(("example", i))
                            .ghost()
                            .small()
                            .rounded_full()
                            .h(crate::theme::scaled(30.))
                            .px(px(12.))
                            .border_1()
                            .border_color(cx.theme().border)
                            .label(text)
                            .on_click(move |_, _, cx| app::model(cx).update(cx, |m, cx| m.ask_question(text.into(), cx)))
                    })),
                )
            })
            // Where the answer comes from; without a model the card below says it, so the line is not said twice.
            .when(!not_set, |el| el.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .gap_2()
                    .items_center()
                    .child(Icon::new(if matches!(destination, Destination::Computer) { Icon::new(gpui_kit::assets::IconName::Lock) } else { Icon::new(IconName::Info) }).xsmall().text_color(cx.theme().muted_foreground))
                    .child(muted(line, cx).text_xs()),
            ))
            .child(div().w_full().pt(px(8.)).child(result))
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("ask-live", announce)))
    }
}

fn card(cx: &App) -> Div {
    v_flex().gap_3().p(px(20.)).rounded(px(12.)).border_1().border_color(cx.theme().border).bg(cx.theme().group_box)
}

fn setup_card(cx: &App) -> Div {
    let text = ask::needs_model();
    // "Wähle zuerst eine KI aus. Sie liest …": the first sentence is the heading, the rest the explanation.
    let (head, rest) = text.split_once(". ").map_or((text.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
    card(cx)
        .child(Label::new(head).font_semibold())
        .when(!rest.is_empty(), |el| el.child(muted(rest, cx)))
        .child(h_flex().child(Button::new("ask-setup").primary().label(t("Choose an AI", "KI auswählen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Summary, cx)))))
}

fn failure_card(question: &str, message: &str, not_set_up: bool, cx: &App) -> Div {
    let question = question.to_string();
    card(cx)
        .border_color(cx.theme().danger)
        .child(Label::new(question.clone()).text_lg().font_semibold())
        .child(h_flex().gap_2().items_center().child(Icon::new(IconName::TriangleAlert).small().text_color(cx.theme().danger)).child(Label::new(t("No answer", "Keine Antwort")).font_semibold()))
        .child(muted(message.to_string(), cx))
        .child(h_flex().child(if not_set_up {
            Button::new("ask-setup").primary().label(t("Choose an AI", "KI auswählen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Summary, cx)))
        } else {
            Button::new("ask-again").primary().label(t("Ask again", "Erneut fragen")).on_click(move |_, _, cx| {
                let q = question.clone();
                app::model(cx).update(cx, |m, cx| m.ask_question(q, cx))
            })
        }))
}

/// The sources an answer names: "[2]", "[1, 3]", "[1–3]".
fn cited(text: &str) -> Vec<usize> {
    let number = |n: &str| n.trim().parse::<usize>().ok();
    let brackets = text.split('[').skip(1).filter_map(|part| part.split_once(']'));
    brackets
        .flat_map(|(inside, _)| inside.split([',', ';']))
        .filter_map(|n| number(n).map(|n| n..=n).or_else(|| n.split_once(['-', '–']).and_then(|(a, b)| Some(number(a)?..=number(b)?.min(99)))))
        .flatten()
        .collect()
}

/// The question as heading, the answer under it (while it streams: with the status line), then the sources.
fn answer_card(question: &str, text: &str, reply: Option<&Reply>, status: Option<String>, serial: u64, cx: &App) -> Div {
    let streaming = status.is_some();
    let mut card = card(cx).child(Label::new(question.to_string()).text_lg().font_semibold());
    if let Some(status) = status {
        card = card.child(h_flex().gap_2().items_center().child(super::widgets::busy(cx)).child(muted(status, cx)));
    }
    if text.is_empty() && streaming {
        card = card.child(v_flex().gap_2().children([0.95, 0.85, 0.6].map(|w| div().h(px(10.)).w(relative(w)).rounded_full().bg(cx.theme().muted))));
    } else if !text.is_empty() {
        card = card.child(super::markdown(format!("ask-answer-{serial}"), text.to_string()).selectable(true));
    }
    if let Some(reply) = reply {
        // Only the notes the answer names; an answer that names none shows all it had.
        let cited = cited(&reply.text);
        let any = (1..=reply.sources.len()).any(|n| cited.contains(&n));
        if !reply.sources.is_empty() {
            card = card.child(
                v_flex()
                    .gap_1()
                    .child(Label::new(t("Sources", "Quellen")).text_sm().font_semibold())
                    .children(reply.sources.iter().enumerate().filter(|(i, _)| !any || cited.contains(&(i + 1))).map(|(i, s)| source_row(i, s, cx))),
            );
        }
        let copy = reply.text.clone();
        card = card.child(
            h_flex()
                .gap_3()
                .items_center()
                .justify_between()
                .child(muted(t("AI answer. Please check in the notes that it is right.", "Antwort von der KI. Sieh bitte in den Notizen nach, ob sie stimmt."), cx))
                .child(Button::new("ask-copy").small().outline().icon(IconName::Copy).label(t("Copy", "Kopieren")).on_click(move |_, _, cx| {
                    crate::clipboard::copy_markdown(&copy, cx);
                    super::note::toast(cx, Tone::Success, t("Copied", "Kopiert").to_string());
                })),
        );
    }
    card
}

fn source_row(i: usize, s: &ask::Source, cx: &App) -> impl IntoElement + use<> {
    let (path, at) = (s.path.clone(), s.at.as_deref().and_then(super::note_doc::parse_clock));
    let title = format!("[{}] {}", i + 1, s.title);
    // "2026-12-25 14:00" as "Heute", and where in the conversation: "1:02".
    let day = time::Date::parse(s.start.split(' ').next().unwrap_or_default(), time::macros::format_description!("[year]-[month]-[day]")).ok().map(super::note::day_label);
    let when = [day, at.map(|at| noforgetti_core::i18n::clock(at as u64))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    Button::new(("source", i))
        .ghost()
        .small()
        .w_full()
        .accessibility_label(format!("{title} · {when}"))
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(Icon::new(IconName::FileText).small())
                .child(div().flex_1().min_w_0().child(Label::new(title).truncate()))
                .child(muted(when, cx).flex_shrink_0()),
        )
        .on_click(move |_, _, cx| {
            let path = path.clone();
            app::model(cx).update(cx, |m, cx| m.open_note_at(path, Route::Ask, at, cx))
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_answer_names_its_sources() {
        assert_eq!(super::cited("Am Montag [2], sagt Mia [1, 3] [siehe unten] [5–7][4]."), [2, 1, 3, 5, 6, 7, 4]);
        assert!(super::cited("Dazu steht nichts in den Notizen.").is_empty());
    }
}
