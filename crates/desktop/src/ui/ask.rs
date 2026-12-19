//! "Fragen" (App-UX): ask a question about the notes. The answer streams in as a card with its sources; a click on
//! a source opens that note at the time, and "‹ Fragen" brings one back to the same answer. The state lives in
//! the model, so it survives a visit to a note or the settings, and a running question goes on meanwhile.

use super::job::{self, Progress};
use super::widgets::muted;
use crate::app::{self, Model, Route, Section};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::text::TextView;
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
        let q = question.clone();
        let rx = job::spawn(cancel, move |ctl| ask::ask(&config, &q, ctl));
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

    pub fn cancel_ask(&mut self, cx: &mut Context<Self>) {
        if let Phase::Asking { cancel, .. } = &self.ask.phase {
            cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }
}

pub struct AskView {
    input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl AskView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = app::model(cx).read(cx).ask.draft.clone();
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(t("What was agreed about the budget?", "Was wurde zum Budget vereinbart?"));
            s.set_value(draft, window, cx);
            s
        });
        let subs = vec![cx.subscribe(&input, |this, input, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { .. } => this.submit(cx),
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                app::model(cx).update(cx, |m, _| m.ask.draft = text);
            }
            _ => {}
        })];
        Self { input, _subs: subs }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let question = self.input.read(cx).value().to_string();
        app::model(cx).update(cx, |m, cx| m.ask_question(question, cx));
    }

    fn use_example(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        self.input.update(cx, |i, cx| i.set_value(text.clone(), window, cx));
        app::model(cx).update(cx, |m, cx| {
            m.ask.draft = text.clone();
            m.ask_question(text, cx);
        });
    }
}

impl Render for AskView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = app::model(cx);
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
            ask::destination_line(&m.config)
        };
        let not_set = matches!(destination, Destination::NotSet);

        let examples = [
            t("What did Mia want by Friday?", "Was wollte Mia bis Freitag?"),
            t("What did I promise this week?", "Was habe ich diese Woche zugesagt?"),
            t("What was agreed about the budget?", "Was wurde zum Budget vereinbart?"),
        ];
        let result: AnyElement = match &m.ask.phase {
            Phase::Idle if not_set => setup_card(cx).into_any_element(),
            Phase::Idle => div().into_any_element(),
            Phase::Asking { question, status, text, .. } => answer_card(question, text, None, Some(status.clone()), m.ask.serial, cx).into_any_element(),
            Phase::Answer { question, reply } => answer_card(question, &reply.text, Some(reply), None, m.ask.serial, cx).into_any_element(),
            Phase::Failed { question, message, not_set_up } => failure_card(question, message, *not_set_up, cx).into_any_element(),
        };
        let idle = matches!(m.ask.phase, Phase::Idle);
        let announce = m.ask.announce.clone();

        v_flex()
            .size_full()
            .min_h(px(420.))
            .max_w(px(860.))
            .px_8()
            .py_6()
            .gap_5()
            .child(
                v_flex()
                    .gap_1()
                    .child(Label::new(t("Ask", "Fragen")).text_2xl().font_semibold())
                    .child(muted(t("Ask your conversations. Answers come from your notes, with their source.", "Frag deine Gespräche. Geantwortet wird aus deinen Notizen, mit Quelle."), cx)),
            )
            .child(
                h_flex().gap_2().child(div().flex_1().child(Input::new(&self.input).aria_label(t("Your question", "Deine Frage")))).child(if busy {
                    Button::new("ask-cancel").outline().label(t("Cancel", "Abbrechen")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.cancel_ask(cx)))
                } else {
                    Button::new("ask-go").primary().label(t("Ask", "Fragen")).on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                }),
            )
            .when(idle && !not_set, |el| {
                el.child(
                    v_flex().gap_2().items_start().children(examples.into_iter().enumerate().map(|(i, text)| {
                        Button::new(("example", i)).outline().small().label(text).on_click(cx.listener(move |this, _, window, cx| this.use_example(text, window, cx)))
                    })),
                )
            })
            .child(div().flex_1().child(result))
            .child(
                h_flex().gap_2().items_center().child(Icon::new(if matches!(destination, Destination::Computer) { IconName::EyeOff } else { IconName::Info }).small().text_color(cx.theme().muted_foreground)).child(muted(line, cx)),
            )
            .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("ask-live", announce)))
    }
}

fn card(cx: &App) -> Div {
    v_flex().gap_3().p_4().rounded_lg().border_1().border_color(cx.theme().border).bg(cx.theme().group_box)
}

fn setup_card(cx: &App) -> Div {
    let text = ask::needs_model();
    // "Fragen braucht ein KI-Modell. Lade …": the first sentence is the heading, the rest the explanation.
    let (head, rest) = text.split_once(". ").map_or((text.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
    card(cx)
        .child(Label::new(head).font_semibold())
        .when(!rest.is_empty(), |el| el.child(muted(rest, cx)))
        .child(h_flex().child(Button::new("ask-setup").primary().label(t("Set up", "Einrichten")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Summary, cx)))))
}

fn failure_card(question: &str, message: &str, not_set_up: bool, cx: &App) -> Div {
    let question = question.to_string();
    card(cx)
        .border_color(cx.theme().danger)
        .child(Label::new(question.clone()).text_lg().font_semibold())
        .child(h_flex().gap_2().items_center().child(Icon::new(IconName::TriangleAlert).small().text_color(cx.theme().danger)).child(Label::new(t("No answer", "Keine Antwort")).font_semibold()))
        .child(muted(message.to_string(), cx))
        .child(h_flex().child(if not_set_up {
            Button::new("ask-setup").primary().label(t("Set up", "Einrichten")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.open_settings(Section::Summary, cx)))
        } else {
            Button::new("ask-again").primary().label(t("Ask again", "Erneut fragen")).on_click(move |_, _, cx| {
                let q = question.clone();
                app::model(cx).update(cx, |m, cx| m.ask_question(q, cx))
            })
        }))
}

/// The question as heading, the answer under it (while it streams: with the status line), then the sources.
fn answer_card(question: &str, text: &str, reply: Option<&Reply>, status: Option<String>, serial: u64, cx: &App) -> Div {
    let streaming = status.is_some();
    let mut card = card(cx).child(Label::new(question.to_string()).text_lg().font_semibold());
    if let Some(status) = status {
        card = card.child(muted(status, cx));
    }
    if text.is_empty() && streaming {
        card = card.child(v_flex().gap_2().children([0.95, 0.85, 0.6].map(|w| div().h(px(10.)).w(relative(w)).rounded_full().bg(cx.theme().muted))));
    } else if !text.is_empty() {
        card = card.child(TextView::markdown(SharedString::from(format!("ask-answer-{serial}")), SharedString::from(text.to_string())).selectable(true));
    }
    if let Some(reply) = reply {
        if !reply.sources.is_empty() {
            card = card.child(
                v_flex()
                    .gap_1()
                    .child(Label::new(t("Sources", "Quellen")).text_sm().font_semibold())
                    .children(reply.sources.iter().enumerate().map(|(i, s)| source_row(i, s, cx))),
            );
        }
        let copy = reply.text.clone();
        card = card.child(
            h_flex()
                .gap_3()
                .items_center()
                .justify_between()
                .child(muted(t("AI answer. Please check it against the notes.", "KI-Antwort. Bitte an den Notizen prüfen."), cx))
                .child(Button::new("ask-copy").small().outline().icon(IconName::Copy).label(t("Copy", "Kopieren")).on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                    super::note::toast(cx, t("Copied", "Kopiert").to_string());
                })),
        );
    }
    card
}

fn source_row(i: usize, s: &ask::Source, cx: &App) -> impl IntoElement {
    let (path, at) = (s.path.clone(), s.at.as_deref().and_then(super::note_doc::parse_clock));
    let when = s.start.split(' ').next().unwrap_or_default().to_string();
    let label = [Some(format!("[{}] {}", i + 1, s.title)), (!when.is_empty()).then_some(when), s.at.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    Button::new(("source", i))
        .ghost()
        .small()
        .w_full()
        .accessibility_label(label.clone())
        .child(h_flex().w_full().gap_2().items_center().child(Icon::new(IconName::FileText).small()).child(Label::new(label).truncate()))
        .on_click(move |_, _, cx| {
            let path = path.clone();
            app::model(cx).update(cx, |m, cx| m.open_note_at(path, Route::Ask, at, cx))
        })
}
