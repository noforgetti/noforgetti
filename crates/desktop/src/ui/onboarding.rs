//! The first start: a window without sidebar that shows one step at a time. The speech
//! model starts downloading at the first picture, so it is usually there when the last step ends. What the
//! user did is saved after every step (`onboarding.step` = the last step finished), so a restart continues
//! at the same step. Rules from the organisation skip the steps they already answer.

use super::widgets::Field as _;
use super::widgets::{group, muted, row, wide_row};
use crate::app::{self, Model, Route, Tone};
use crate::theme::{Brand, scaled};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::progress::Progress as Bar;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::download::{self, Progress};
use noforgetti_core::i18n::{self, t};
use noforgetti_core::{carry, mend, models, paths};
use noforgetti_core::summary::local;
use noforgetti_core::recorder::{self, Recording};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const WELCOME: u8 = 1;
const YOU: u8 = 2;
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
    /// The system keeps sound from the app, or wants to ask about it. Read when a step ends, not on every frame.
    needs_access: bool,
    /// The step about it is looking whether the user has allowed it meanwhile.
    watching: bool,
    /// "Check sound" is listening; the two bars follow `levels` (microphone, others).
    checking: bool,
    levels: (f32, f32),
    /// How much "Let's go" downloads.
    to_load: u64,
    /// "Zusammenfassung zu jedem Gespräch" on the last step: on where the built-in model fits and may simply be fetched.
    summarise: bool,
    /// The folder the models come from instead of the internet: they came along with the program, or the user chose it.
    from: Option<PathBuf>,
    /// The models are being copied from there.
    taking: bool,
    /// Offline mode is on, and the user has agreed to load the models once.
    pub once: bool,
}

/// Called once at start: continues the model downloads a restart cut short. Nothing is downloaded before
/// the first "Los geht's", which is also the agreement to the licence terms.
pub fn init(cx: &mut App) {
    super::license::init(cx);
    app::model(cx).update(cx, |m, cx| {
        if m.config.onboarding.done {
            // Not over a connection that costs money without having asked again. Windows can take its time to say.
            cx.spawn(async move |this, cx| {
                if !cx.background_executor().spawn(async { download::metered() }).await {
                    let _ = this.update(cx, |m, cx| m.fetch_llm_if_wanted(cx));
                }
            })
            .detach();
            if !noforgetti_core::summary::model_missing(&m.config) {
                m.summarise_waiting();
            }
            // A new version from a stick may need other files than the one before. Mostly it does not, and then nothing is said.
            if let Some(folder) = carry::remembered().filter(|_| m.config.privacy.offline) {
                let lacks = !models::missing(models::selected(&m.config.transcription.model), m.config.transcription.separate_speakers).is_empty()
                    || noforgetti_core::summary::model_missing(&m.config);
                if lacks && carry::look(&folder).size(&paths::models_dir()) > 0 { m.bring_models(folder, cx) } else { carry::forget() }
            }
        } else {
            m.start.from = crate::offline::came_along();
            m.start.summarise = m.offers_summary() && !m.config.privacy.offline && local::easy_to_fetch();
            m.start.to_load = m.first_download();
            m.start.needs_access = needs_access();
            m.watch_access(cx);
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
    /// Whether the last step offers summaries written on this computer: the memory is enough and nobody (the
    /// organisation, an earlier setup) has decided otherwise.
    fn offers_summary(&self) -> bool {
        let free = |key| !self.policy.locked(key);
        let reachable = !self.config.privacy.offline || self.start.once || local::MODELS.iter().any(local::is_installed);
        self.config.summary.provider.is_empty() && reachable && free("summary.provider") && free("summary.auto") && local::fits()
    }

    /// The steps that apply to this computer, in order.
    fn onboarding_steps(&self) -> Vec<u8> {
        (WELCOME..=DONE)
            .filter(|id| match *id {
                ACCESS => self.start.needs_access,
                START_MODE => !self.policy.locked("recording.start_mode"),
                _ => true,
            })
            .collect()
    }

    /// The speech model for this user and computer, as long as nobody has chosen one.
    fn speech_to_choose(&self) -> Option<(&'static models::SpeechModel, String)> {
        // Of the models in a folder the recommended one, else whichever is there.
        if let Some(folder) = self.start.from.as_ref().filter(|_| !self.policy.locked("transcription.model")) {
            let (found, here) = (carry::look(folder), noforgetti_core::paths::models_dir());
            let there: Vec<_> = found.speech(&here).map(|m| m.id).collect();
            let machine = noforgetti_core::hardware::machine();
            if let Some(best) = models::recommended_among(&i18n::system_languages(), machine.ram_gb, &|m| there.contains(&m.id)) {
                return Some(best);
            }
        }
        // On Windows whoever has set the app to German speaks a language the default model knows.
        let settled = cfg!(windows) && self.config.general.language == "de";
        (!settled && !self.policy.locked("transcription.model") && self.config.transcription == Default::default()).then(models::recommended_here)
    }

    /// What "Let's go" downloads, in bytes.
    fn first_download(&self) -> u64 {
        let model = self.speech_to_choose().map_or_else(|| models::selected(&self.config.transcription.model), |(model, _)| model);
        if self.start.from.is_some() { 0 } else { models::missing(model, self.config.transcription.separate_speakers).iter().map(|f| f.size).sum() }
    }

    fn onboarding_step(&self) -> u8 {
        let saved = self.config.onboarding.step;
        self.onboarding_steps().into_iter().find(|s| *s > saved).unwrap_or(DONE)
    }

    pub fn onboarding_next(&mut self, cx: &mut Context<Self>) {
        let current = self.onboarding_step();
        // A pasted calendar link counts without a click on "Connect". One that did not work does not hold anybody up.
        if current == YOU && self.untried_calendar_link(cx) {
            return self.connect_calendar(Some(Self::onboarding_next), cx);
        }
        self.stop_check();
        // Whoever goes on without allowing it has decided: the step does not come back.
        self.start.needs_access = current == ACCESS || needs_access();
        // The speech model that knows the user's language and fits this computer, before the first download starts.
        let speech = (current == WELCOME).then(|| self.speech_to_choose()).flatten();
        if current == WELCOME {
            // The page says that this click loads the models once, and nothing after that.
            self.start.once = self.may_load_once();
        }
        let summaries = current == DONE && self.start.summarise && self.offers_summary();
        self.set(cx, |c| {
            c.onboarding.step = current;
            c.onboarding.done = current == DONE;
            if let Some((model, language)) = speech {
                c.transcription.model = model.id.into();
                c.transcription.language = language;
            }
            if summaries {
                c.summary.provider = "local".into();
                c.summary.local_model = local::model("").id.into();
                c.summary.auto = true;
            }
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
            if current == DONE && matches!(self.start.download, Download::Failed(_)) {
                self.say(Tone::Warning, t("The speech model is still missing. You can download it in Settings → Transcription.", "Das Sprachmodell fehlt noch. Laden kannst du es unter Einstellungen → Transkription."));
            }
            self.start_download(cx);
        }
        if matches!(self.start.download, Download::Ready) {
            self.fetch_llm_if_wanted(cx);
        }
        cx.notify();
    }

    /// The window closes. On the last step, "All set", everything has been said and chosen: whoever closes it there instead
    /// of clicking "Done" expects the app to work, and it would let every call pass. Only the large model for summaries is
    /// not fetched without the click.
    pub fn leave_onboarding(&mut self, cx: &mut Context<Self>) {
        if !self.config.onboarding.done && self.onboarding_step() == DONE {
            self.start.summarise = false;
            self.onboarding_next(cx);
        }
    }

    pub fn onboarding_back(&mut self, cx: &mut Context<Self>) {
        let current = self.onboarding_step();
        self.stop_check();
        // "Back" goes to the step before, which is then the first one not finished.
        if let Some(previous) = self.onboarding_steps().into_iter().rev().find(|s| *s < current) {
            self.set(cx, |c| c.onboarding.step = previous - 1);
        }
    }

    /// Whether offline mode is on and the user may open it for the models.
    fn may_load_once(&self) -> bool {
        self.config.privacy.offline && self.start.from.is_none() && !self.policy.locked("privacy.offline")
    }

    /// "Load once" where offline mode has stopped the download, after a restart in the middle of it for example.
    fn load_once(&mut self, cx: &mut Context<Self>) {
        self.start.once = self.may_load_once();
        self.start_download(cx);
        cx.notify();
    }

    /// The models come from `folder`: at once when the first page is behind, else with the click on "Let's go".
    pub fn start_from(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.start.from = Some(folder);
        self.start.to_load = 0;
        if self.config.onboarding.step >= WELCOME {
            if let Some((model, language)) = self.speech_to_choose() {
                self.set(cx, |c| (c.transcription.model, c.transcription.language) = (model.id.into(), language));
            }
            self.start.cancel.store(true, Ordering::Relaxed);
            self.start.download = Download::Idle;
            self.start_download(cx);
        }
        cx.notify();
    }

    /// Fetches what transcribing needs (model, speech detector, speaker models) on a thread of its own: from the folder
    /// that came along or was chosen, else from the internet. A download that was interrupted continues where it stopped.
    pub fn start_download(&mut self, cx: &mut Context<Self>) {
        if matches!(self.start.download, Download::Running { .. }) {
            return;
        }
        let from = self.start.from.clone();
        let (speech, speakers) = (models::selected(&self.config.transcription.model), self.config.transcription.separate_speakers);
        if from.is_none() && models::missing(speech, speakers).is_empty() {
            self.start.download = Download::Ready;
            return;
        }
        let may_download = !self.config.privacy.offline || self.start.once;
        if from.is_none() && !may_download {
            self.start.download = Download::Offline;
            return;
        }
        self.start.taking = from.is_some();
        self.start.download = Download::Running { percent: 0, text: String::new() };
        self.start.cancel = Arc::new(AtomicBool::new(false));
        let (cancel, current) = (self.start.cancel.clone(), self.start.cancel.clone());
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let report = |p: Progress| drop(tx.send_blocking(Msg::Progress(p)));
            let fetch = || -> anyhow::Result<()> {
                if let Some(folder) = &from {
                    carry::look(folder).bring(&noforgetti_core::paths::models_dir(), report, &cancel)?;
                }
                let files = models::missing(speech, speakers);
                anyhow::ensure!(files.is_empty() || may_download, "{}", t("Something is missing in the folder. Take one that Noforgetti has packed, or all files of a model.", "In dem Ordner fehlt etwas. Nimm einen, den Noforgetti gepackt hat, oder alle Dateien eines Modells."));
                let total: u64 = files.iter().map(|f| f.size).sum();
                let mut before = 0;
                for file in files {
                    crate::offline::on_request(|| mend::fetch(file, |p| report(Progress { done: before + p.done.min(file.size), total: Some(total), speed: p.speed }), &cancel))?;
                    before += file.size;
                }
                Ok(())
            };
            let done = match fetch() {
                Err(e) if !cancel.load(Ordering::Relaxed) => Msg::Failed(format!("{e:#}")),
                _ => Msg::Done,
            };
            let _ = tx.send_blocking(done);
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let _ = this.update(cx, |m, cx| {
                    // Another one has taken its place: the user chose a folder meanwhile.
                    if !Arc::ptr_eq(&m.start.cancel, &current) {
                        return;
                    }
                    m.start.download = match msg {
                        Msg::Progress(p) => Download::Running { percent: p.percent().unwrap_or(0), text: p.text() },
                        Msg::Done if models::missing(models::selected(&m.config.transcription.model), m.config.transcription.separate_speakers).is_empty() => Download::Ready,
                        Msg::Done => Download::Idle,
                        Msg::Failed(e) => Download::Failed(e),
                    };
                    if m.start.download == Download::Ready {
                        if m.start.from.take().is_some() {
                            carry::forget();
                            // The model for summaries came along, too.
                            m.start.summarise |= m.offers_summary() && local::MODELS.iter().any(local::is_installed);
                        }
                        m.fetch_llm_if_wanted(cx);
                    }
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
        let dir = crate::recording::sound_check_dir();
        let options = recorder::Options::from_config(&self.config.recording);
        self.start.checking = true;
        self.start.levels = (0.0, 0.0);
        cx.notify();
        // Beside the window: a Bluetooth headset takes seconds to open.
        let opening = cx.background_executor().spawn(async move { Recording::start_with(&dir, options) });
        cx.spawn(async move |this, cx| {
            let recording = match opening.await {
                Ok(recording) => recording,
                Err(e) => {
                    let _ = this.update(cx, |m, cx| {
                        m.start.checking = false;
                        m.say(Tone::Error, format!("{e:#}"));
                        cx.notify();
                    });
                    return;
                }
            };
            let (mut loudest, mut heard_out) = (0f32, true);
            for _ in 0..100 {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let mut levels = None;
                while let Ok(event) = recording.events.try_recv() {
                    if let recorder::Event::Levels { mic, system } = event {
                        loudest = loudest.max(mic);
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
                    heard_out = false;
                    break;
                }
            }
            let _ = cx.background_executor().spawn(async move { recording.discard() }).await;
            let _ = this.update(cx, |m, cx| {
                m.start.checking = false;
                if heard_out && loudest < SILENT {
                    m.say(Tone::Warning, silent_microphone());
                } else if heard_out {
                    m.say(Tone::Success, t("Your microphone works.", "Dein Mikrofon funktioniert."));
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn stop_check(&mut self) {
        self.start.checking = false;
    }
}

/// Below this level (RMS) nothing reaches the microphone: a quiet room is louder.
pub(super) const SILENT: f32 = 0.0005;

/// What a check that heard nothing says: the likely reason, in words one can act on.
pub(super) fn silent_microphone() -> &'static str {
    if cfg!(target_os = "macos") && noforgetti_core::detect::microphone_blocked() {
        t("macOS blocks the microphone. Allow it in System Settings under Privacy & Security → Microphone.", "macOS sperrt das Mikrofon. Erlaube es in den Systemeinstellungen unter Datenschutz & Sicherheit → Mikrofon.")
    } else if noforgetti_core::detect::microphone_blocked() {
        t("Windows blocks the microphone. Switch it on in Windows under Settings → Privacy & security → Microphone.", "Windows sperrt das Mikrofon. Schalte es in Windows unter Einstellungen → Datenschutz und Sicherheit → Mikrofon frei.")
    } else {
        t("Nothing arrives from the microphone. Is it plugged in, switched on and the right one?", "Vom Mikrofon kommt nichts an. Ist es angeschlossen, eingeschaltet und das richtige?")
    }
}

pub fn render(m: &Model, height: Pixels, cx: &App) -> AnyElement {
    let step = m.onboarding_step();
    let steps = m.onboarding_steps();
    let first = steps.first() == Some(&step);
    let still = cx.reduce_motion();
    let body = match step {
        WELCOME => welcome(height, cx),
        YOU => you(m, cx),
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
    // and at the very bottom the dots and the model download. In a low window only the step scrolls: the buttons stay
    // in sight, or a first start on a small laptop looks stuck.
    let buttons = h_flex()
        .w_full()
        .max_w(px(CARDS))
        .gap_3()
        .items_center()
        .justify_center()
        // On the welcome: the daily update check as a pill, then "Let's go" beside it.
        .flex_wrap()
        .when(step == WELCOME, |el| el.children(updates_pill(m, cx)).child(offline_pill(m, cx)))
        .when(!first, |el| {
            el.child(Button::new("onboarding-back").ghost().rounded_full().h(scaled(40.)).px(px(20.)).label(t("Back", "Zurück")).on_click(|_, _, cx| {
                app::model(cx).update(cx, |m, cx| m.onboarding_back(cx))
            }))
        })
        .child(
            Button::new("onboarding-next")
                .primary()
                .rounded_full()
                .h(scaled(40.))
                .px(px(28.))
                .child(Label::new(label).text_sm().font_semibold().text_color(cx.theme().primary_foreground))
                .accessibility_label(label)
                .loading(m.calendar.connecting)
                .on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.onboarding_next(cx))),
        );
    v_flex()
        .id("onboarding")
        .size_full()
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .child(div().flex_1())
                .child(
                    super::follows_focus(
                        &m.shell.scroll,
                        v_flex()
                            .id("onboarding-body")
                            .w_full()
                            .min_h_0()
                            .items_center()
                            .track_scroll(&m.shell.scroll)
                            .overflow_y_scroll()
                            .child(v_flex().flex_none().w_full().max_w(px(CARDS + 64.)).px(px(32.)).items_center().child(body).with_animation(
                                ("step", usize::from(step)),
                                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                                // Each step comes in softly from below, where the button is.
                                move |el, t| el.opacity(t).when(!still, |el| el.mt(px(10. * (1. - t)))),
                            )),
                    ),
                )
                .child(div().flex_none().w_full().flex().justify_center().px(px(32.)).pt(px(if height < px(640.) { 16. } else { 32. })).pb(px(8.)).child(buttons))
                .child(div().flex_1())
                // The welcome sits a little above the middle.
                .when(step == WELCOME && height >= px(720.), |el| el.child(div().flex_none().h(scaled(56.)))),
        )
        // Unpacks the taskbar animation ahead of its page, where it would otherwise pop in after a moment.
        .when(cfg!(windows) && step != DONE, |el| el.child(div().absolute().size_0().overflow_hidden().child(img(tray_clip()))))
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
        .child(Label::new(title.to_string()).text_size(scaled(30.)).line_height(scaled(38.)).font_semibold())
        .child(div().max_w(px(600.)).child(Label::new(lead.to_string()).text_size(scaled(15.)).line_height(scaled(24.)).text_color(cx.theme().muted_foreground)))
}

/// At the bottom: the steps as dots, and the model download under them.
fn footer(m: &Model, steps: &[u8], step: u8, cx: &App) -> impl IntoElement {
    let number = steps.iter().position(|s| *s == step).map_or(1, |i| i + 1);
    let label = t("Step {n} of {total}", "Schritt {n} von {total}").replace("{n}", &number.to_string()).replace("{total}", &steps.len().to_string());
    // Said aloud: the new step, and a download that failed.
    let said = match &m.start.download {
        Download::Failed(why) => format!("{label}. {}. {why}", t("The speech model could not be downloaded", "Das Sprachmodell ließ sich nicht laden")),
        _ => label.clone(),
    };
    let dots = h_flex().id("onboarding-steps").gap(px(8.)).items_center().role(Role::Status).aria_label(label).children(steps.iter().map(|s| {
        let here = *s == step;
        div().h(px(6.)).w(px(if here { 18. } else { 6. })).rounded_full().bg(if *s <= step { cx.theme().primary } else { cx.theme().border })
    }));
    v_flex()
        .w_full()
        .items_center()
        .gap(px(12.))
        .pb(px(20.))
        .pt(px(8.))
        .child(dots)
        .child(div().absolute().size_0().overflow_hidden().child(LiveRegion::new("onboarding-live", said)))
        .child(
            h_flex()
                .gap_x(px(24.))
                .gap_y(px(6.))
                .flex_wrap()
                .items_center()
                .justify_center()
                .child(
                    h_flex()
                        .gap(px(6.))
                        .items_center()
                        .child(Icon::new(Lucide::Lock).size(px(13.)).text_color(cx.theme().muted_foreground))
                        .child(muted(t("Everything stays on your computer.", "Alles bleibt auf deinem Rechner."), cx)),
                )
                .when(step != WELCOME, |el| el.child(download_line(m, cx)))
                // Before the click that starts it: on a slow or a costly connection one wants to know.
                .when(step == WELCOME, |el| el.children(before_the_first_click(m, cx))),
        )
}

/// What the click on "Let's go" loads, and from where: on a slow or a costly connection, and even more on a computer that is
/// to stay offline, one wants to know.
fn before_the_first_click(m: &Model, cx: &App) -> Option<AnyElement> {
    let (offline, size) = (m.config.privacy.offline, m.start.to_load);
    let line = match (&m.start.from, offline) {
        (Some(_), true) => t("The models are here. Nothing goes online.", "Die Modelle liegen bei. Nichts geht ins Internet.").to_string(),
        (Some(_), false) => t("The models come from the folder.", "Die Modelle kommen aus dem Ordner.").to_string(),
        (None, _) if size == 0 => return None,
        (None, true) if m.policy.locked("privacy.offline") => t("The speech model is missing, and offline mode is fixed.", "Das Sprachmodell fehlt, und der Offline-Modus ist festgelegt.").to_string(),
        (None, true) => t("Loads the speech model once, {}, then nothing more.", "Lädt einmal das Sprachmodell, {}, danach nichts mehr.").replace("{}", &i18n::size(size)),
        (None, false) => t("Then downloads the speech model once, {}.", "Lädt danach einmal das Sprachmodell, {}.").replace("{}", &i18n::size(size)),
    };
    Some(h_flex().gap_2().items_center().child(muted(line, cx)).when(offline && m.start.from.is_none(), |el| el.child(from_folder("onboarding-from-first"))).into_any_element())
}

/// Opens the choice of a folder with the models.
fn from_folder(id: &'static str) -> Button {
    Button::new(id).ghost().small().label(t("From a stick or folder…", "Von Stick oder Ordner…")).on_click(|_, _, cx| crate::offline::pick_models(cx))
}

/// On the welcome, in the window's top left corner: the two languages. Windows' own language is a guess that is wrong for
/// everyone with an English Windows and a German day.
pub(super) fn languages(m: &Model) -> Option<impl IntoElement> {
    if m.onboarding_step() != WELCOME {
        return None;
    }
    let choice = |code: &'static str, name: &'static str| {
        let chosen = (code == "de") == noforgetti_core::i18n::german();
        Button::new(code).ghost().xsmall().selected(chosen).label(name).on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.general.language = code.into()))
        })
    };
    Some(h_flex().gap_1().child(choice("de", "Deutsch")).child(choice("en", "English")))
}

fn download_line(m: &Model, cx: &App) -> AnyElement {
    let ok = Brand::accent(cx);
    match &m.start.download {
        Download::Idle => div().into_any_element(),
        Download::Running { percent, text } => h_flex()
            .gap_2()
            .items_center()
            .child(muted(format!("{} · {}", if m.start.taking { t("Copying the models", "Modelle werden übernommen") } else { t("Downloading the speech model", "Sprachmodell wird geladen") }, if text.is_empty() { format!("{percent} %") } else { text.clone() }), cx))
            .child(Bar::new("onboarding-download").value(f32::from(*percent)).w_16().h_1())
            .into_any_element(),
        Download::Ready => h_flex()
            .gap_1()
            .items_center()
            .child(Icon::new(IconName::Check).small().text_color(ok))
            .child(muted(t("The speech model is ready", "Sprachmodell ist bereit"), cx))
            .into_any_element(),
        // With the reason: in a company network it says what to do.
        Download::Failed(why) => v_flex()
            .items_center()
            .child(h_flex()
            .gap_2()
            .items_center()
            .child(Label::new(t("The speech model could not be downloaded", "Das Sprachmodell ließ sich nicht laden")).text_sm().text_color(cx.theme().danger))
            .child(Button::new("onboarding-retry").ghost().small().label(t("Try again", "Erneut versuchen")).on_click(|_, _, cx| {
                app::model(cx).update(cx, |m, cx| m.start_download(cx))
            }))
            .child(from_folder("onboarding-from-failed")))
            .child(div().max_w(px(560.)).text_center().child(muted(why.clone(), cx).text_xs().line_clamp(3)))
            .into_any_element(),
        Download::Offline => h_flex()
            .gap_2()
            .items_center()
            .child(muted(t("The speech model is still missing.", "Das Sprachmodell fehlt noch."), cx))
            .when(m.may_load_once(), |el| el.child(Button::new("onboarding-once").ghost().small().label(t("Load once", "Einmal laden")).on_click(|_, _, cx| app::model(cx).update(cx, |m, cx| m.load_once(cx)))))
            .child(from_folder("onboarding-from-offline"))
            .into_any_element(),
    }
}

fn welcome(height: Pixels, cx: &App) -> AnyElement {
    // Full size in a normal window, smaller in a low one so the buttons fit without scrolling.
    let mark = (f32::from(height) - 500.).clamp(96., 208.);
    v_flex()
        .w_full()
        .gap(px(20.))
        .items_center()
        .text_center()
        // The mark, large, in an app-icon outline; mark and line in one quiet grey that melts into the page.
        .child({
            let grey = cx.theme().muted_foreground.opacity(0.5);
            div()
                .mb(px(mark * 0.1))
                .size(px(mark))
                .rounded(px(mark * 0.23))
                .border_2()
                .border_color(grey)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::empty().path(crate::MARK_ICON).size(px(mark * 0.72)).text_color(grey))
        })
        .child(
            v_flex()
                .items_center()
                .child(Label::new(t("You talk.", "Du redest.")).text_size(scaled(34.)).line_height(scaled(42.)).font_bold())
                .child(Label::new(t("Noforgetti takes notes.", "Noforgetti schreibt mit.")).text_size(scaled(34.)).line_height(scaled(42.)).font_bold().text_color(Brand::accent(cx))),
        )
        // Two sentences, one line each: what it does, and what it does not need.
        .child(
            v_flex()
                .items_center()
                .children(
                    [
                        t("Noforgetti records your calls and writes the notes by itself.", "Noforgetti nimmt deine Gespräche auf und schreibt die Notizen von selbst."),
                        t("No extra guest in the call, no account needed.", "Kein zusätzlicher Teilnehmer im Gespräch, kein Konto nötig."),
                    ]
                    .map(|line| Label::new(line).id(line).text_size(scaled(15.)).line_height(scaled(23.)).text_color(cx.theme().muted_foreground)),
                ),
        )
        .into_any_element()
}

/// The welcome's own step before "Let's go": the one thing the app does online by itself, as a pill of the same height
/// and rounding beside the button, so the two read as the last two steps of the page.
fn updates_pill(m: &Model, cx: &App) -> Option<AnyElement> {
    (!m.updates_managed() && !m.config.privacy.offline)
        .then(|| pill(t("Check for updates daily", "Täglich nach Updates suchen"), super::settings::switch(m, "updates.auto", m.config.updates.auto, |c, v| c.updates.auto = v), cx))
}

/// Beside it: nothing online at all, for whoever talks about what must not leave the house.
fn offline_pill(m: &Model, cx: &App) -> AnyElement {
    pill(t("Completely offline", "Komplett offline"), super::settings::switch(m, "privacy.offline", m.config.privacy.offline, |c, v| c.privacy.offline = v), cx)
}

fn pill(label: &'static str, switch: super::settings::Calm, cx: &App) -> AnyElement {
    h_flex()
        .h(scaled(40.))
        .pl(px(20.))
        .pr(px(12.))
        .gap(px(14.))
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().group_box)
        .child(Label::new(label).text_sm().font_medium())
        .child(switch.label(label))
        .into_any_element()
}

/// What makes the notes personal: the user's name and calendar. Both can stay empty.
fn you(m: &Model, cx: &App) -> AnyElement {
    let mut rows = vec![row(
        t("Your name", "Dein Name"),
        Some(t("Appears in the note instead of “Me”.", "Steht in der Notiz statt „Ich“.").into()),
        div().w(scaled(208.)).child(Input::new(&super::settings_state::ui(cx).name).field(cx).aria_label(t("Your name", "Dein Name"))),
        cx,
    )];
    // A calendar is read online.
    if !m.config.privacy.offline {
        rows.extend(crate::calendar::rows(m, cx));
    }
    v_flex()
        .w_full()
        .max_w(px(600.))
        .gap(px(28.))
        .child(head(t("A little about you", "Kurz zu dir"), t("So your notes are filled in right. Both can wait until later.", "Damit in deinen Notizen alles stimmt. Beides geht auch später noch."), cx))
        .child(group(None, false, rows, cx))
        .into_any_element()
}

/// Windows only when it blocks the microphone for apps, the Mac until it has been asked about both.
fn needs_access() -> bool {
    #[cfg(target_os = "macos")]
    return Access::microphone() != Access::Yes || Access::others() != Access::Yes;
    #[cfg(not(target_os = "macos"))]
    noforgetti_core::detect::microphone_blocked()
}

/// What the Mac's user has answered.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, PartialEq)]
enum Access {
    Yes,
    No,
    Unasked,
}

#[cfg(target_os = "macos")]
impl Access {
    /// For pictures of this step on a computer where everything is allowed: `NOFORGETTI_ACCESS=unasked` or `no`.
    #[cfg(feature = "driver")]
    fn pretended() -> Option<Self> {
        match std::env::var("NOFORGETTI_ACCESS").ok()?.as_str() {
            "no" => Some(Self::No),
            "unasked" => Some(Self::Unasked),
            _ => None,
        }
    }

    #[cfg(not(feature = "driver"))]
    fn pretended() -> Option<Self> {
        None
    }

    fn microphone() -> Self {
        if let Some(access) = Self::pretended() {
            return access;
        }
        use noforgetti_core::detect;
        if detect::microphone_blocked() { Self::No } else if detect::microphone_unasked() { Self::Unasked } else { Self::Yes }
    }

    fn others() -> Self {
        if let Some(access) = Self::pretended() {
            return access;
        }
        noforgetti_core::detect::system_audio_allowed().map_or(Self::Unasked, |yes| if yes { Self::Yes } else { Self::No })
    }
}

impl Model {
    /// While the step about the permissions is shown its rows follow what the user answers, in macOS' own windows.
    fn watch_access(&mut self, cx: &mut Context<Self>) {
        if !cfg!(target_os = "macos") || !self.start.needs_access || std::mem::replace(&mut self.start.watching, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(700)).await;
                let go_on = this.update(cx, |m, cx| {
                    if m.onboarding_step() == ACCESS {
                        cx.notify();
                    }
                    m.start.watching = !m.config.onboarding.done;
                    m.start.watching
                });
                if !go_on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }
}

/// The two questions macOS asks, each at the click of its button, so that nobody meets them in the middle of a call.
#[cfg(target_os = "macos")]
fn access(cx: &App) -> AnyElement {
    let state = |id: &'static str, access: Access, ask: fn(&mut App), settings: fn(&mut App)| match access {
        Access::Yes => h_flex().gap_2().items_center().child(Icon::new(IconName::Check).small().text_color(Brand::accent(cx))).child(muted(t("Allowed", "Erlaubt"), cx)).into_any_element(),
        Access::Unasked => Button::new(id).outline().label(t("Allow…", "Erlauben…")).on_click(move |_, _, cx| ask(cx)).into_any_element(),
        Access::No => Button::new(id).outline().label(t("Open settings", "Einstellungen öffnen")).on_click(move |_, _, cx| settings(cx)).into_any_element(),
    };
    v_flex()
        .w_full()
        .max_w(px(600.))
        .gap(px(28.))
        .child(head(t("Two questions from macOS", "Zwei Fragen von macOS"), t(
            "macOS asks whether Noforgetti may listen. It does so only while a recording runs.",
            "macOS fragt, ob Noforgetti zuhören darf. Das tut es nur, solange eine Aufnahme läuft.",
        ), cx))
        .child(group(None, false, vec![
            row(
                t("Microphone", "Mikrofon"),
                Some(t("So your own words are in the note.", "Damit deine eigenen Worte in der Notiz stehen.").into()),
                state("allow-microphone", Access::microphone(), |_| noforgetti_core::detect::ask_for_microphone(|_| {}), crate::recording::open_mic_settings),
                cx,
            ),
            row(
                t("Sound of the call", "Ton des Gesprächs"),
                Some(t("So the others are in it, too.", "Damit auch die anderen darin stehen.").into()),
                state("allow-others", Access::others(), |cx| {
                    cx.background_executor().spawn(async {
                        if let Err(e) = recorder::ask_for_system_audio() {
                            log::warn!("macOS could not be asked about the sound of other programs: {e:#}");
                        }
                    }).detach();
                }, crate::recording::open_system_audio_settings),
                cx,
            ),
        ], cx))
        .into_any_element()
}

/// Only shown when Windows blocks the microphone for apps: where to switch it on.
#[cfg(not(target_os = "macos"))]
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
            Button::new("open-mic-settings").outline().label(t("Open settings", "Einstellungen öffnen")).on_click(|_, _, cx| crate::recording::open_mic_settings(cx)),
            cx,
        )], cx))
        .into_any_element()
}

fn start_mode(m: &Model, cx: &App) -> AnyElement {
    let mode = |id: &'static str, title: &str, body: &str, badge: Option<&str>, value: &'static str| {
        let chosen = m.config.recording.start_mode == value;
        let choose = move |cx: &mut App| app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.recording.start_mode = value.into()));
        // The whole card can be clicked, not only the words in it.
        div()
            .id((id, 0usize))
            .w_full()
            .px(px(20.))
            .py(px(16.))
            .rounded(px(12.))
            .border_1()
            .border_color(if chosen { cx.theme().ring } else { cx.theme().border })
            .bg(if chosen { cx.theme().group_box.blend(Brand::accent_soft(cx).opacity(0.45)) } else { cx.theme().group_box })
            .when(!chosen, |el| el.cursor_pointer().hover(|el| el.border_color(cx.theme().input)))
            .on_click(move |_, _, cx| choose(cx))
            .child(
                Radio::new(id).w_full().checked(chosen).on_click(move |_, _, cx| choose(cx))
                .child(
                    v_flex()
                        .pr(px(24.)) // the radio's dot and gap push its text column 24 px past the right edge
                        .flex_1()
                        .min_w_0()
                        .gap(px(6.))
                        // As high as the kit's own first line, or the mark sits above the middle of the words.
                        .child(h_flex().h(scaled(17.5)).gap_2().items_center().child(Label::new(title.to_string()).text_size(scaled(15.)).font_semibold()).when_some(badge, |el, b| el.child(super::badge(b, cx))))
                        .child(Label::new(body.to_string()).text_sm().line_height(scaled(22.)).text_color(cx.theme().muted_foreground)),
                ),
            )
    };
    v_flex()
        .w_full()
        .max_w(px(600.))
        .gap(px(28.))
        .child(head(t("When a call starts", "Wenn ein Gespräch beginnt"), t("Just let everyone know you are taking notes.", "Sag allen kurz Bescheid, dass du mitschreiben lässt."), cx))
        .child(
            v_flex()
                .gap(px(12.))
                .child(mode(
                    "mode-ask",
                    t("Ask first", "Erst fragen"),
                    t("Records at once and asks you: keep or discard?", "Nimmt sofort auf und fragt dich: behalten oder verwerfen?"),
                    None,
                    "Ask",
                ))
                .child(mode("mode-always", t("Always record", "Immer aufnehmen"), t("Every detected call is recorded.", "Jedes erkannte Gespräch wird aufgenommen."), None, "Always"))
                .child(mode("mode-manual", t("Only by hand", "Nur von Hand"), t("Nothing starts by itself. You press “Record”.", "Nichts startet von selbst. Du drückst auf „Aufnehmen“."), None, "Manual")),
        )
        .child(div().w_full().text_center().child(muted(t("You can change this any time under Auto-record.", "Ändern kannst du das jederzeit unter Automatik."), cx)))
        .into_any_element()
}

fn level(id: &'static str, value: f32, cx: &App) -> impl IntoElement + use<> {
    // Speech sits around 0.02 to 0.2 (RMS); a bar that only moves above 0.2 would look dead.
    div().w_32().rounded_full().bg(cx.theme().muted).child(Bar::new(id).value((value * 8.0).min(1.0) * 100.0).h_1p5())
}

/// The animation for the taskbar the user has.
fn tray_clip() -> &'static str {
    if crate::tray::taskbar_is_light() { crate::TRAY_PIN_LIGHT } else { crate::TRAY_PIN_DARK }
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
        .child(group(None, false, [
            m.offers_summary().then(|| row(
                t("A summary of every call", "Zusammenfassung zu jedem Gespräch"),
                Some(match local::download_size(local::recommended()) {
                    0 => t("The essentials, decisions and to-dos, at the top of the note. Written on this computer.", "Das Wichtigste, Entscheidungen und Aufgaben, oben in der Notiz. Entsteht auf diesem Rechner.").into(),
                    size => t("The essentials, decisions and to-dos, at the top of the note. Written on this computer; downloads {} once.", "Das Wichtigste, Entscheidungen und Aufgaben, oben in der Notiz. Entsteht auf diesem Rechner, lädt dafür einmal {}.")
                        .replace("{}", &i18n::size(size)).into(),
                }),
                super::settings::Calm::new("onboarding-summary").label(t("A summary of every call", "Zusammenfassung zu jedem Gespräch")).checked(m.start.summarise).on_click(|on: &bool, _, cx| {
                    let on = *on;
                    app::model(cx).update(cx, |m, cx| {
                        m.start.summarise = on;
                        cx.notify();
                    })
                }),
                cx,
            )),
            Some(row(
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
                    div()
                        .flex_none()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(img(tray_clip()).id("tray-pin").w(px(208.)).h(px(116.)).rounded(px(9.)))
                        .into_any_element()
                },
                cx,
            )),
            Some(row(
                t("Notes go to", "Notizen landen in"),
                Some(super::settings::middle_cut(&folder, 60).into()),
                Button::new("onboarding-folder").outline().label(t("Change…", "Ändern…")).on_click(|_, window, cx| super::pick_notes_folder(window, cx)),
                cx,
            )),
            Some(row(
                t("Check the sound", "Ton prüfen"),
                Some(t("Say something and play something. Both levels should move.", "Sag etwas und spiel etwas ab. Beide Pegel sollten sich bewegen.").into()),
                Button::new("onboarding-check").outline().loading(checking).label(t("Check", "Prüfen")).on_click(|_, _, cx| {
                    app::model(cx).update(cx, |m, cx| m.start_check(cx))
                }),
                cx,
            )),
            // The levels only while there is something to see.
            checking.then(|| wide_row(
                v_flex()
                    .gap_2()
                    .child(h_flex().gap_3().items_center().child(div().w_24().child(muted(t("Me", "Ich"), cx))).child(level("level-me", mic, cx)))
                    .child(h_flex().gap_3().items_center().child(div().w_24().child(muted(t("Participants", "Teilnehmer"), cx))).child(level("level-others", others, cx))),
            )),
        ].into_iter().flatten().collect(), cx))
        .child(div().w_full().text_center().child(muted(t("Tip: you can simply drag audio files and voice messages into the window.", "Tipp: Audiodateien und Sprachnachrichten kannst du einfach ins Fenster ziehen."), cx)))
        .into_any_element()
}
