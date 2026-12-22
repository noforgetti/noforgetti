//! The first start: a window without sidebar that shows one step at a time. The speech
//! model starts downloading at the first picture, so it is usually there when the last step ends. What the
//! user did is saved after every step (`onboarding.step` = the last step finished), so a restart continues
//! at the same step. Rules from the organisation skip the steps they already answer.

use super::widgets::{group, muted, row, wide_row};
use crate::app::{self, Model, Route, Tone};
use crate::theme::Brand;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress as Bar;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::download::{self, Progress};
use noforgetti_core::i18n::t;
use noforgetti_core::models;
use noforgetti_core::recorder::{self, Recording};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const WELCOME: u8 = 1;
/// No longer shown. The number stays so a first start saved half-way still continues at the right step.
const USAGE: u8 = 2;
const ACCESS: u8 = 3;
const START_MODE: u8 = 4;
const DONE: u8 = 5;

/// The speech model's download as the first start shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Download {
    #[default]
    Idle,
    Running { percent: u8, text: String },
    Ready,
    Failed(String),
    Offline,
}

/// What the first start remembers while it runs (the answers themselves live in the settings).
#[derive(Default)]
pub struct Start {
    pub download: Download,
    pub(crate) cancel: Arc<AtomicBool>,
    /// Windows keeps the microphone from apps. Read when a step ends, not on every frame.
    mic_blocked: bool,
    /// "Check sound" is listening; the two bars follow `levels` (microphone, others).
    checking: bool,
    levels: (f32, f32),
}

/// Called once at start: continues the model download of an unfinished first start. Nothing is downloaded before
/// the first "Los geht's", which is also the agreement to the licence terms.
pub fn init(cx: &mut App) {
    super::license::init(cx);
    app::model(cx).update(cx, |m, cx| {
        if !m.config.onboarding.done {
            m.start.mic_blocked = cfg!(windows) && noforgetti_core::detect::microphone_blocked();
            if m.config.onboarding.step > 0 {
                m.start_download(cx);
            }
        }
    });
}

enum Msg {
    Progress(Progress),
    Done,
    Failed(String),
}

impl Model {
    /// The steps that apply to this computer, in order.
    fn onboarding_steps(&self) -> Vec<u8> {
        (WELCOME..=DONE)
            .filter(|id| match *id {
                USAGE => false,
                ACCESS => self.start.mic_blocked,
                START_MODE => !self.policy.locked("recording.start_mode"),
                _ => true,
            })
            .collect()
    }

    fn onboarding_step(&self) -> u8 {
        let saved = self.config.onboarding.step;
        self.onboarding_steps().into_iter().find(|s| *s > saved).unwrap_or(DONE)
    }

    pub fn onboarding_next(&mut self, cx: &mut Context<Self>) {
        let current = self.onboarding_step();
        self.stop_check();
        self.start.mic_blocked = cfg!(windows) && noforgetti_core::detect::microphone_blocked();
        self.set(cx, |c| {
            c.onboarding.step = current;
            c.onboarding.done = current == DONE;
        });
        if current == DONE {
            self.route = Route::History;
            // The taskbar animation is decoded frame by frame (tens of MB); it is not shown again, so it leaves memory.
            for clip in [crate::TRAY_PIN_DARK, crate::TRAY_PIN_LIGHT] {
                ImageSource::from(clip).remove_asset(cx);
            }
        }
        // The first click ("Los geht's") starts the speech model download; later steps keep it going.
        if !matches!(self.start.download, Download::Ready) {
            self.start_download(cx);
        }
        cx.notify();
    }

    pub fn onboarding_back(&mut self, cx: &mut Context<Self>) {
        let current = self.onboarding_step();
        self.stop_check();
        // "Back" goes to the step before, which is then the first one not finished.
        if let Some(previous) = self.onboarding_steps().into_iter().rev().find(|s| *s < current) {
            self.set(cx, |c| c.onboarding.step = previous - 1);
        }
    }

    /// Downloads what transcribing needs (model, speech detector, speaker models) on a thread of its own.
    /// A download that was interrupted earlier continues where it stopped.
    pub fn start_download(&mut self, cx: &mut Context<Self>) {
        if matches!(self.start.download, Download::Running { .. }) {
            return;
        }
        if self.config.privacy.offline {
            self.start.download = Download::Offline;
            return;
        }
        let files = models::missing(models::selected(&self.config.transcription.model), self.config.transcription.separate_speakers);
        if files.is_empty() {
            self.start.download = Download::Ready;
            return;
        }
        self.start.download = Download::Running { percent: 0, text: String::new() };
        self.start.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.start.cancel.clone();
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let total: u64 = files.iter().map(|f| f.size).sum();
            let mut before = 0;
            for file in files {
                let result = download::download(file.url, &file.local(), Some(file.sha256), Some(file.size), |p| {
                    let _ = tx.send_blocking(Msg::Progress(Progress { done: before + p.done.min(file.size), total: Some(total), speed: p.speed }));
                }, &cancel);
                if let Err(e) = result {
                    let _ = tx.send_blocking(if cancel.load(Ordering::Relaxed) { Msg::Done } else { Msg::Failed(format!("{e:#}")) });
                    return;
                }
                before += file.size;
            }
            let _ = tx.send_blocking(Msg::Done);
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let _ = this.update(cx, |m, cx| {
                    m.start.download = match msg {
                        Msg::Progress(p) => Download::Running { percent: p.percent().unwrap_or(0), text: p.text() },
                        Msg::Done if models::missing(models::selected(&m.config.transcription.model), m.config.transcription.separate_speakers).is_empty() => Download::Ready,
                        Msg::Done => Download::Idle,
                        Msg::Failed(e) => Download::Failed(e),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// "Check sound": listens for a few seconds without keeping anything, and shows both levels.
    fn start_check(&mut self, cx: &mut Context<Self>) {
        if self.start.checking {
            return;
        }
        let dir = std::env::temp_dir().join(format!("noforgetti-sound-check-{}", std::process::id()));
        let options = recorder::Options::from_config(&self.config.recording);
        let recording = match Recording::start_with(&dir, options) {
            Ok(r) => r,
            Err(e) => {
                self.say(Tone::Error, format!("{e:#}"));
                cx.notify();
                return;
            }
        };
        self.start.checking = true;
        self.start.levels = (0.0, 0.0);
        cx.spawn(async move |this, cx| {
            for _ in 0..100 {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let mut levels = None;
                while let Ok(event) = recording.events.try_recv() {
                    if let recorder::Event::Levels { mic, system } = event {
                        levels = Some((mic, system));
                    }
                }
                let keep_going = this
                    .update(cx, |m, cx| {
                        if let Some(l) = levels {
                            m.start.levels = l;
                        }
                        cx.notify();
                        m.start.checking
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
            let _ = recording.discard();
            let _ = std::fs::remove_dir_all(&dir);
            let _ = this.update(cx, |m, cx| {
                m.start.checking = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn stop_check(&mut self) {
        self.start.checking = false;
    }
}

pub fn render(m: &Model, cx: &App) -> AnyElement {
    let step = m.onboarding_step();
    let steps = m.onboarding_steps();
    let first = steps.first() == Some(&step);
    let body = match step {
        WELCOME => welcome(cx),
        ACCESS => access(cx),
        START_MODE => start_mode(m, cx),
        _ => done(m, cx),
    };
    let label = match step {
        WELCOME => t("Let's go", "Los geht’s"),
        DONE => t("Done", "Fertig"),
        _ => t("Next", "Weiter"),
    };
    // One calm column in the middle of the window: the step, then its buttons right under it (not at the far edge),
    // and at the very bottom the dots and the model download.
    let buttons = h_flex()
        .w_full()
        .max_w(px(CARDS))
        .gap_3()
        .items_center()
        .justify_center()
        // On the welcome: the daily update check as a pill, then "Let's go" beside it.
        .when(step == WELCOME, |el| el.children(updates_pill(m, cx)))
        .when(!first, |el| {
            el.child(Button::new("onboarding-back").ghost().rounded_full().h(px(40.)).px(px(20.)).label(t("Back", "Zurück")).on_click(|_, _, cx| {
                app::model(cx).update(cx, |m, cx| m.onboarding_back(cx))
            }))
        })
        .child(
            Button::new("onboarding-next")
                .primary()
                .rounded_full()
                .h(px(40.))
                .px(px(28.))
                .child(Label::new(label).text_sm().font_semibold().text_color(cx.theme().primary_foreground))
                .accessibility_label(label)
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.onboarding_next(cx))),
        );
    v_flex()
        .id("onboarding")
        .size_full()
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
        .child(
            v_flex()
                .id("onboarding-body")
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .overflow_y_scroll()
                .child(div().flex_1().min_h(px(16.)))
                .child(v_flex().w_full().max_w(px(CARDS + 64.)).px(px(32.)).gap(px(32.)).items_center().child(body).child(buttons))
                .child(div().flex_1().min_h(px(16.)))
                // The welcome sits a little above the middle.
                .when(step == WELCOME, |el| el.child(div().flex_none().h(px(56.)))),
        )
        .child(footer(m, &steps, step, cx))
        .into_any_element()
}

/// The widest a step's content gets (two cards side by side); text stays narrower, see `head`.
const CARDS: f32 = 720.;

/// A step's head: a large title and a sentence under it, centred.
fn head(title: &str, lead: &str, cx: &App) -> impl IntoElement {
    v_flex()
        .w_full()
        .items_center()
        .text_center()
        .gap(px(10.))
        .child(Label::new(title.to_string()).text_size(px(30.)).line_height(px(38.)).font_semibold())
        .child(div().max_w(px(500.)).child(Label::new(lead.to_string()).text_size(px(15.)).line_height(px(24.)).text_color(cx.theme().muted_foreground)))
}

/// At the bottom: the steps as dots, and the model download under them.
fn footer(m: &Model, steps: &[u8], step: u8, cx: &App) -> impl IntoElement {
    let number = steps.iter().position(|s| *s == step).map_or(1, |i| i + 1);
    let label = t("Step {n} of {total}", "Schritt {n} von {total}").replace("{n}", &number.to_string()).replace("{total}", &steps.len().to_string());
    let dots = h_flex().id("onboarding-steps").gap(px(8.)).items_center().role(Role::Status).aria_label(label).children(steps.iter().map(|s| {
        let here = *s == step;
        div().h(px(6.)).w(px(if here { 18. } else { 6. })).rounded_full().bg(if *s <= step { cx.theme().primary } else { cx.theme().border })
    }));
    v_flex().w_full().items_center().gap(px(8.)).pb(px(20.)).pt(px(8.)).child(dots).child(download_line(m, cx))
}

fn download_line(m: &Model, cx: &App) -> AnyElement {
    let ok = Brand::accent(cx);
    match &m.start.download {
        Download::Idle => div().into_any_element(),
        Download::Running { percent, text } => h_flex()
            .gap_2()
            .items_center()
            .child(muted(format!("{} · {}", t("Downloading the speech model", "Sprachmodell wird geladen"), if text.is_empty() { format!("{percent} %") } else { text.clone() }), cx))
            .child(Bar::new("onboarding-download").value(f32::from(*percent)).w_16().h_1())
            .into_any_element(),
        Download::Ready => h_flex()
            .gap_1()
            .items_center()
            .child(Icon::new(IconName::Check).small().text_color(ok))
            .child(muted(t("The speech model is ready", "Sprachmodell ist bereit"), cx))
            .into_any_element(),
        Download::Failed(_) => h_flex()
            .gap_2()
            .items_center()
            .child(Label::new(t("The speech model could not be downloaded", "Das Sprachmodell ließ sich nicht laden")).text_sm().text_color(cx.theme().danger))
            .child(Button::new("onboarding-retry").ghost().small().label(t("Try again", "Erneut laden")).on_click(|_, _, cx| {
                app::model(cx).update(cx, |m, cx| m.start_download(cx))
            }))
            .into_any_element(),
        Download::Offline => muted(t("Offline mode is on: the speech model is not downloaded.", "Der Offline-Modus ist an: Das Sprachmodell wird nicht geladen."), cx).into_any_element(),
    }
}

fn welcome(cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .gap(px(20.))
        .items_center()
        .text_center()
        // The mark, large, in an app-icon outline; mark and line in one quiet grey that melts into the page.
        .child({
            let grey = cx.theme().muted_foreground.opacity(0.5);
            div()
                .mb(px(20.))
                .size(px(208.))
                .rounded(px(48.))
                .border_2()
                .border_color(grey)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::empty().path(crate::MARK_ICON).size(px(150.)).text_color(grey))
        })
        .child(
            v_flex()
                .items_center()
                .child(Label::new(t("You talk.", "Du redest.")).text_size(px(34.)).line_height(px(42.)).font_bold())
                .child(Label::new(t("Noforgetti takes notes.", "Noforgetti schreibt mit.")).text_size(px(34.)).line_height(px(42.)).font_bold().text_color(Brand::accent(cx))),
        )
        // Two sentences, one line each: what it does, and what stays here.
        .child(
            v_flex()
                .items_center()
                .children(
                    [
                        t("Noforgetti records your calls and writes the notes by itself.", "Noforgetti nimmt deine Gespräche auf und schreibt die Notizen von selbst."),
                        t("Recording and transcription run only on this computer.", "Aufnahme und Transkription laufen nur auf diesem Rechner."),
                    ]
                    .map(|line| Label::new(line).text_size(px(15.)).line_height(px(23.)).text_color(cx.theme().muted_foreground)),
                ),
        )
        .into_any_element()
}

/// The welcome's own step before "Let's go": the one thing the app does online by itself, as a pill of the same height
/// and rounding beside the button, so the two read as the last two steps of the page.
fn updates_pill(m: &Model, cx: &App) -> Option<AnyElement> {
    (!m.updates_managed() && !m.config.privacy.offline).then(|| {
        h_flex()
            .h(px(40.))
            .pl(px(20.))
            .pr(px(12.))
            .gap(px(14.))
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().group_box)
            .child(Label::new(t("Check for updates daily", "Täglich nach Updates suchen")).text_sm().font_medium())
            .child(super::settings::switch(m, "updates.auto", m.config.updates.auto, |c, v| c.updates.auto = v))
            .into_any_element()
    })
}

/// Only shown when Windows blocks the microphone for apps: where to switch it on.
fn access(cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .max_w(px(560.))
        .gap(px(28.))
        .child(head(t("Windows blocks the microphone", "Windows sperrt das Mikrofon"), t(
            "In Windows Settings, microphone access for apps is off. Without it, your voice is missing from the note.",
            "In den Windows-Einstellungen ist der Mikrofonzugriff für Apps aus. Ohne ihn fehlt deine Stimme in der Notiz.",
        ), cx))
        .child(group(None, false, vec![row(
            t("Microphone access", "Mikrofonzugriff"),
            Some(t("Settings → Privacy & security → Microphone", "Einstellungen → Datenschutz und Sicherheit → Mikrofon").into()),
            Button::new("open-mic-settings").outline().label(t("Open settings", "Einstellungen öffnen")).on_click(|_, _, cx| cx.open_url("ms-settings:privacy-microphone")),
            cx,
        )], cx))
        .into_any_element()
}

fn start_mode(m: &Model, cx: &App) -> AnyElement {
    let mode = |id: &'static str, title: &str, body: &str, badge: Option<&str>, value: &'static str| {
        let chosen = m.config.recording.start_mode == value;
        div()
            .w_full()
            .px(px(20.))
            .py(px(16.))
            .rounded(px(14.))
            .border_1()
            .border_color(if chosen { cx.theme().ring } else { cx.theme().border })
            .bg(if chosen { Brand::accent_soft(cx) } else { cx.theme().group_box })
            .child(
                Radio::new(id).w_full().checked(chosen).on_click(move |_, _, cx| {
                    app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.recording.start_mode = value.into()));
                })
                .child(
                    v_flex()
                        .pr(px(24.)) // the radio's dot and gap push its text column 24 px past the right edge
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(h_flex().gap_2().items_center().child(Label::new(title.to_string()).text_size(px(15.)).font_semibold()).when_some(badge, |el, b| el.child(super::badge(b, cx))))
                        .child(Label::new(body.to_string()).text_sm().line_height(px(22.)).text_color(cx.theme().muted_foreground)),
                ),
            )
    };
    v_flex()
        .w_full()
        .max_w(px(600.))
        .gap(px(28.))
        .child(head(t("What should happen when a call starts?", "Was soll passieren, wenn ein Gespräch beginnt?"), t("Just let everyone know you are taking notes.", "Sag allen kurz Bescheid, dass du mitschreiben lässt."), cx))
        .child(
            v_flex()
                .gap(px(12.))
                .child(mode(
                    "mode-ask",
                    t("Ask first", "Erst fragen"),
                    t("Records at once and asks whether you want to keep it. If not, it is gone.", "Nimmt sofort auf und fragt dich, ob du es behalten willst. Bei Nein ist alles weg."),
                    None,
                    "Ask",
                ))
                .child(mode("mode-always", t("Always record", "Immer aufnehmen"), t("Every detected call is recorded.", "Jedes erkannte Gespräch wird aufgenommen."), None, "Always"))
                .child(mode("mode-manual", t("Only by hand", "Nur von Hand"), t("Nothing starts by itself. You press “Record”.", "Nichts startet von selbst. Du drückst auf „Aufnehmen“."), None, "Manual")),
        )
        .child(div().w_full().text_center().child(muted(t("You can change this any time under Auto-record.", "Ändern kannst du das jederzeit unter Automatik."), cx)))
        .into_any_element()
}

fn level(value: f32, cx: &App) -> impl IntoElement {
    // Speech sits around 0.02 to 0.2 (RMS); a bar that only moves above 0.2 would look dead.
    Bar::new("level").value((value * 8.0).min(1.0) * 100.0).w_32().h_1p5().text_color(cx.theme().foreground)
}

fn done(m: &Model, cx: &App) -> AnyElement {
    let mac = cfg!(target_os = "macos");
    let folder = m.config.notes_dir().display().to_string();
    let (mic, others) = m.start.levels;
    let checking = m.start.checking;
    v_flex()
        .w_full()
        .max_w(px(600.))
        .gap(px(28.))
        .child(head(t("All set.", "Alles bereit."), t("Noforgetti now waits in the background and speaks up when a call starts.", "Noforgetti wartet jetzt im Hintergrund und meldet sich, wenn ein Gespräch beginnt."), cx))
        .child(group(None, false, vec![
            row(
                if mac { t("Noforgetti sits in the menu bar at the top", "Noforgetti sitzt oben in der Menüleiste") } else { t("Put the icon at the bottom right", "Symbol unten rechts anheften") },
                Some(if mac {
                    t("A click on the icon opens the menu.", "Ein Klick auf das Symbol öffnet das Menü.")
                } else {
                    t(
                        "Bottom right, next to the clock: click the arrow and drag the icon into the bar.",
                        "Unten rechts neben der Uhr: auf den Pfeil klicken und das Symbol in die Leiste ziehen.",
                    )
                }.into()),
                // How it is done, shown on a taskbar like the user's own (light or dark), at the size Windows draws it.
                // The id keeps the frame count, so the animation plays.
                if mac {
                    div().into_any_element()
                } else {
                    let clip = if crate::tray::taskbar_is_light() { crate::TRAY_PIN_LIGHT } else { crate::TRAY_PIN_DARK };
                    div()
                        .flex_none()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(img(clip).id("tray-pin").w(px(208.)).h(px(116.)))
                        .into_any_element()
                },
                cx,
            ),
            row(
                t("Notes go to", "Notizen landen in"),
                Some(folder.into()),
                Button::new("onboarding-folder").outline().label(t("Change…", "Ändern…")).on_click(|_, window, cx| super::pick_notes_folder(window, cx)),
                cx,
            ),
            row(
                t("Check the sound", "Ton prüfen"),
                Some(t("Say something and play something. Both levels should move.", "Sag etwas und spiel etwas ab. Beide Pegel sollten sich bewegen.").into()),
                Button::new("onboarding-check").outline().loading(checking).label(t("Check", "Prüfen")).on_click(|_, _, cx| {
                    app::model(cx).update(cx, |m, cx| m.start_check(cx))
                }),
                cx,
            ),
            wide_row(
                v_flex()
                    .gap_2()
                    .child(h_flex().gap_3().items_center().child(div().w_24().child(muted(t("Me", "Ich"), cx))).child(level(mic, cx)))
                    .child(h_flex().gap_3().items_center().child(div().w_24().child(muted(t("Participants", "Teilnehmer"), cx))).child(level(others, cx))),
            ),
        ], cx))
        .child(div().w_full().text_center().child(muted(t("Tip: you can simply drag audio files and voice messages into the window.", "Tipp: Audiodateien und Sprachnachrichten kannst du einfach ins Fenster ziehen."), cx)))
        .into_any_element()
}
