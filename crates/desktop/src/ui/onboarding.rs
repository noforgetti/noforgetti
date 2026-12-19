//! The first start (App-UX "Erster Start"): a window without sidebar that shows one step at a time. The speech
//! model starts downloading at the first picture, so it is usually there when the last step ends. What the
//! user did is saved after every step (`onboarding.step` = the last step finished), so a restart continues
//! at the same step. Rules from the organisation skip the steps they already answer.

use super::widgets::{group, muted, row, wide_row};
use crate::app::{self, Model, Route};
use crate::theme::Brand;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::progress::Progress as Bar;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::download::{self, Progress};
use noforgetti_core::i18n::t;
use noforgetti_core::license;
use noforgetti_core::models;
use noforgetti_core::recorder::{self, Recording};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const WELCOME: u8 = 1;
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
    /// "Private or Business?" before "Next" saves it; `None` = not chosen yet.
    pick: Option<bool>,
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
                USAGE => !self.policy.managed() && !self.policy.locked("license.usage"),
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
        if current == USAGE {
            if let Some(business) = self.start.pick {
                let today = license::today();
                self.set(cx, |c| license::set_business(c, business, today));
                self.refresh_license();
            }
        }
        self.stop_check();
        self.start.mic_blocked = cfg!(windows) && noforgetti_core::detect::microphone_blocked();
        self.set(cx, |c| {
            c.onboarding.step = current;
            c.onboarding.done = current == DONE;
        });
        if current == DONE {
            self.route = Route::History;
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
                self.toast = Some(format!("{e:#}").into());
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
        WELCOME => welcome(m, cx),
        USAGE => usage(m, cx),
        ACCESS => access(cx),
        START_MODE => start_mode(m, cx),
        _ => done(m, cx),
    };
    // "Next" waits for the answer to "Private or Business?".
    let ready = step != USAGE || picked(m).is_some();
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
                .disabled(!ready)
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
                .child(div().flex_1().min_h(px(16.))),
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

fn welcome(m: &Model, cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .gap(px(20.))
        .items_center()
        .text_center()
        .child(super::logo(64.))
        .child(
            v_flex()
                .items_center()
                .child(Label::new(t("You talk.", "Du redest.")).text_size(px(34.)).line_height(px(42.)).font_semibold())
                .child(Label::new(t("Noforgetti takes notes.", "Noforgetti schreibt mit.")).text_size(px(34.)).line_height(px(42.)).font_semibold().text_color(Brand::accent(cx))),
        )
        .child(Label::new(t("Your calls become notes. Everything stays on this computer.", "Aus deinen Gesprächen werden Notizen. Alles bleibt auf diesem Rechner.")).text_size(px(15.)).text_color(cx.theme().muted_foreground))
        .child(agreement(m, cx))
        .into_any_element()
}

/// What makes the licence part of the agreement (the terms are shown before the first click, § 305 (2) BGB) and
/// what the app does on its own, with the switch right there (reading and sending the version is § 25 TDDDG).
fn agreement(m: &Model, cx: &App) -> AnyElement {
    let updates = if m.updates_managed() || m.config.privacy.offline {
        None
    } else {
        Some(group(None, false, vec![row(
            t("Look for updates once a day", "Einmal am Tag nach Updates suchen"),
            Some(t(
                "Noforgetti asks GitHub whether there is a new version and sends only its own version number. Switch it off here or later under Settings.",
                "Noforgetti fragt bei GitHub, ob es eine neue Version gibt, und sendet nur die eigene Versionsnummer. Hier oder später unter Einstellungen ausschalten.",
            ).into()),
            super::settings::switch(m, "updates.auto", m.config.updates.auto, |c, v| c.updates.auto = v),
            cx,
        )], cx))
    };
    v_flex()
        .w_full()
        .max_w(px(520.))
        .gap(px(20.))
        .items_center()
        .pt(px(8.))
        .text_left()
        .child(
            h_flex()
                .flex_wrap()
                .justify_center()
                .items_center()
                .gap_1()
                .child(muted(t("By clicking “Let’s go” you accept the", "Mit „Los geht’s“ stimmst du den"), cx))
                .child(Button::new("licence-terms").link().small().label(t("licence terms", "Lizenzbedingungen")).on_click(|_, _, cx| super::about::open_licence_terms(cx)))
                .when(noforgetti_core::i18n::german(), |el| el.child(muted("zu.".to_string(), cx))),
        )
        .children(updates.map(|g| div().w_full().child(g)))
        .into_any_element()
}

fn picked(m: &Model) -> Option<bool> {
    m.start.pick.or(match m.config.license.usage.as_str() {
        "business" => Some(true),
        "private" => Some(false),
        _ => None,
    })
}

/// A choice as a card: the radio carries the text, the frame and a lime tint show the choice.
fn card(id: &'static str, chosen: bool, kicker: &str, title: &str, body: &str, pick: impl Fn(&mut Model) + 'static, cx: &App) -> AnyElement {
    let pick = std::rc::Rc::new(pick);
    div()
        .flex_1()
        .min_w(px(260.))
        .min_h(px(188.))
        .p(px(24.))
        .rounded(px(14.))
        .border_1()
        .border_color(if chosen { cx.theme().ring } else { cx.theme().border })
        .bg(if chosen { Brand::accent_soft(cx) } else { cx.theme().group_box })
        .child(
            Radio::new(id).w_full().checked(chosen).on_click(move |_, _, cx| {
                let pick = pick.clone();
                app::model(cx).update(cx, |m, cx| {
                    pick(m);
                    cx.notify();
                });
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(Label::new(kicker.to_string()).text_xs().font_medium().text_color(cx.theme().muted_foreground))
                    .child(Label::new(title.to_string()).text_size(px(18.)).line_height(px(26.)).font_semibold())
                    .child(div().pt(px(6.)).child(Label::new(body.to_string()).text_sm().line_height(px(22.)).text_color(cx.theme().muted_foreground))),
            ),
        )
        .into_any_element()
}

fn usage(m: &Model, cx: &App) -> AnyElement {
    let chosen = picked(m);
    v_flex()
        .w_full()
        .gap(px(28.))
        .items_center()
        .child(head(t("Private or business?", "Privat oder Business?"), t("The app is the same for everyone. Your answer only decides whether you need a licence.", "Die App ist für alle dieselbe. Deine Antwort entscheidet nur, ob du eine Lizenz brauchst."), cx))
        .child(
            h_flex()
                .w_full()
                .gap(px(20.))
                .items_stretch()
                .flex_wrap()
                .child(card(
                    "usage-private",
                    chosen == Some(false),
                    t("Private", "Privat"),
                    t("Free", "Kostenlos"),
                    license::private_blurb(),
                    |m| m.start.pick = Some(false),
                    cx,
                ))
                .child(card(
                    "usage-business",
                    chosen == Some(true),
                    "Business",
                    t("€39 per person per year", "39 € pro Person und Jahr"),
                    license::business_blurb(),
                    |m| m.start.pick = Some(true),
                    cx,
                )),
        )
        .child(
            v_flex()
                .max_w(px(560.))
                .items_center()
                .text_center()
                .gap(px(6.))
                .child(muted(license::who_applies(), cx).line_height(px(20.)))
                .child(muted(t("You can change this any time under Settings → Licence.", "Ändern kannst du das jederzeit unter Einstellungen → Lizenz."), cx)),
        )
        .into_any_element()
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
        .child(head(t("What should happen when a call starts?", "Was soll passieren, wenn ein Gespräch beginnt?"), t("Only record when everyone agrees. In Germany, recording without consent is a criminal offence (§ 201 StGB).", "Nimm nur auf, wenn alle einverstanden sind. In Deutschland ist Aufnehmen ohne Einwilligung strafbar (§ 201 StGB)."), cx))
        .child(
            v_flex()
                .gap(px(12.))
                .child(mode(
                    "mode-ask",
                    t("Ask", "Fragen"),
                    t("Recording starts as soon as a call is detected, before anyone has answered. A card asks whether to keep it; if the answer is no, everything is deleted. The part until the yes was still recorded without consent.", "Die Aufnahme beginnt, sobald ein Gespräch erkannt ist, noch bevor jemand geantwortet hat. Eine Karte fragt, ob du sie behalten willst; bei Nein wird alles gelöscht. Der Teil bis zum Ja war trotzdem ohne Einwilligung aufgenommen."),
                    None,
                    "Ask",
                ))
                .child(mode("mode-always", t("Always record", "Immer aufnehmen"), t("Every detected call is recorded at once. Tell everyone at the start and wait for a yes.", "Jedes erkannte Gespräch wird sofort aufgenommen. Sag es allen zu Beginn und warte auf ein Ja."), None, "Always"))
                .child(mode("mode-manual", t("Only by hand", "Nur von Hand"), t("Nothing starts by itself. Start it after everyone has said yes.", "Nichts startet von selbst. Starte erst, wenn alle Ja gesagt haben."), None, "Manual")),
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
                if mac { t("Noforgetti sits in the menu bar at the top", "Noforgetti sitzt oben in der Menüleiste") } else { t("Bring the icon into the taskbar", "Hol das Symbol in die Taskleiste") },
                Some(if mac {
                    t("A click on the icon opens the menu.", "Ein Klick auf das Symbol öffnet das Menü.")
                } else {
                    t("Click the ^ arrow next to the clock and drag the icon down. Then you always see whether a recording is running.", "Klick auf den Pfeil ^ neben der Uhr und zieh das Symbol nach unten. Dann siehst du immer, ob aufgenommen wird.")
                }.into()),
                Icon::new(IconName::Mic),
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
                    .child(h_flex().gap_3().items_center().child(div().w_24().child(muted(t("You", "Du"), cx))).child(level(mic, cx)))
                    .child(h_flex().gap_3().items_center().child(div().w_24().child(muted(t("The others", "Die anderen"), cx))).child(level(others, cx))),
            ),
        ], cx))
        .child(div().w_full().text_center().child(muted(t("Tip: you can simply drag audio files and voice messages into the window.", "Tipp: Audiodateien und Sprachnachrichten kannst du einfach ins Fenster ziehen."), cx)))
        .into_any_element()
}
