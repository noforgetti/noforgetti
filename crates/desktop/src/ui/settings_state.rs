//! What the settings pages remember between frames and between pages: a running download keeps going when one
//! leaves the page, a sign-in waits for the browser, a test shows its result. The text fields are entities
//! (they need a window) created once with the main window and kept in a global.
//!
//! All the slow work runs on its own thread and reports through `run_job`; nothing here blocks the window.

use crate::app::{self, Model, Tone};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use noforgetti_core::download::Progress;
use noforgetti_core::i18n::t;
use noforgetti_core::summary::{self, api, chatgpt, local, ollama};
use noforgetti_core::{mend, models, recorder};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A download in progress: which model, how far, and the switch that stops it.
pub struct Job {
    pub id: &'static str,
    pub progress: Progress,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub enum Test {
    #[default]
    Idle,
    Running,
    /// `None`: it works; else the reason in plain words.
    Done(Option<String>),
}

/// The two meters of "Ton prüfen".
pub struct Sound {
    pub mic: f32,
    pub system: f32,
    /// The loudest the microphone got, and since when it is listened to.
    loudest: f32,
    since: std::time::Instant,
    stop: Arc<AtomicBool>,
}

impl Sound {
    /// Three seconds without the faintest sound: the microphone is off, blocked or the wrong one.
    pub fn nothing_heard(&self) -> bool {
        self.loudest < super::onboarding::SILENT && self.since.elapsed() > Duration::from_secs(3)
    }
}

#[derive(Default)]
pub struct SettingsState {
    /// The speech model being fetched; the old one stays active until it is done.
    pub speech: Option<Job>,
    /// A failed or cancelled download of a model, with the reason, for "Erneut laden".
    pub speech_failed: Option<(&'static str, String)>,
    pub llm: Option<Job>,
    pub llm_failed: Option<(&'static str, String)>,
    /// Models come from a folder, or app and models go into one.
    pub carrying: Option<crate::offline::Job>,
    /// Whether the model for summaries goes along; until somebody says so, it does when it is here.
    pub pack_summaries: Option<bool>,
    pub test: Test,
    pub chatgpt_user: Option<String>,
    /// Signing in: waits for the browser; the switch cancels it.
    pub chatgpt_signing_in: Option<Arc<AtomicBool>>,
    pub chatgpt_note: Option<String>,
    pub ollama_models: Vec<String>,
    pub api_models: Vec<String>,
    /// (slug, name) of the models the ChatGPT plan offers.
    pub chatgpt_models: Vec<(String, String)>,
    /// Lists opened under their row ("5 von 5 ›").
    pub open: Vec<&'static str>,
    pub key_saved: bool,
    pub sound: Option<Sound>,
}

impl SettingsState {
    pub fn is_open(&self, key: &str) -> bool {
        self.open.contains(&key)
    }
}

/// The text fields of the settings pages.
pub struct SettingsUi {
    pub name: Entity<InputState>,
    pub calendar: Entity<InputState>,
    pub vocabulary: Entity<TextareaState>,
    pub notice: Entity<TextareaState>,
    pub api_key: Entity<InputState>,
    pub api_model: Entity<InputState>,
    pub custom_endpoint: Entity<InputState>,
    pub ollama_url: Entity<InputState>,
    pub ollama_model: Entity<InputState>,
}

impl Global for SettingsUi {}

pub fn ui(cx: &App) -> &SettingsUi {
    cx.global::<SettingsUi>()
}

/// Creates the fields from the current settings and wires them to save at once. Called with the main window.
pub fn init(window: &mut Window, cx: &mut App) {
    let m = app::model(cx);
    let c = m.read(cx).config.clone();
    let vocabulary = cx.new(|cx| {
        TextareaState::new(window, cx)
            .rows(7)
            .default_value(c.transcription.vocabulary.join("\n"))
            .placeholder(t("For example:\nMia Przybylski\nNextcloud\nKubernetes", "Zum Beispiel:\nMia Przybylski\nNextcloud\nKubernetes"))
    });
    let notice = cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(c.consent_notice()));
    let api_model_hint = api::find(&c.summary.api_provider).and_then(|p| p.default_model).unwrap_or_default();
    let ui = SettingsUi {
        name: line(window, cx, &c.general.name, t("For example Mia", "Zum Beispiel Mia")),
        calendar: line(window, cx, "", "https://…/basic.ics"),
        vocabulary,
        notice,
        api_key: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(t("Paste key", "Schlüssel einfügen"))),
        api_model: line(window, cx, &c.summary.api_model, if api_model_hint.is_empty() { t("Model name", "Modellname") } else { api_model_hint }),
        custom_endpoint: line(window, cx, &c.summary.custom_endpoint, "http://localhost:1234/v1"),
        ollama_url: line(window, cx, &c.summary.ollama_url, "http://localhost:11434"),
        ollama_model: line(window, cx, &c.summary.ollama_model, "qwen2.5:7b"),
    };

    window.subscribe(&ui.name, cx, |field, ev: &InputEvent, _, cx| {
        if matches!(ev, InputEvent::Change) {
            let v = field.read(cx).value().trim().to_string();
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.general.name = v));
        }
    })
    .detach();

    window.subscribe(&ui.calendar, cx, |_, ev: &InputEvent, _, cx| match ev {
        InputEvent::Change => app::model(cx).update(cx, |m, cx| m.calendar_link_typed(cx)),
        InputEvent::PressEnter { .. } => app::model(cx).update(cx, |m, cx| m.connect_calendar(None, cx)),
        _ => {}
    })
    .detach();

    // A word can also come onto the list from a note.
    window
        .observe(&m, cx, |m, window, cx| {
            let (field, saved) = (self::ui(cx).vocabulary.clone(), m.read(cx).config.transcription.vocabulary.clone());
            if noforgetti_core::vocabulary::parse(&field.read(cx).value()) != noforgetti_core::vocabulary::tidy(&saved) {
                field.update(cx, |f, cx| f.set_value(saved.join("\n"), window, cx));
            }
        })
        .detach();

    // Word list: every change is kept at once.
    window.subscribe(&ui.vocabulary, cx, |field, ev: &InputEvent, _, cx| {
        if matches!(ev, InputEvent::Change) {
            let terms = noforgetti_core::vocabulary::parse(&field.read(cx).value());
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.transcription.vocabulary = terms));
        }
    })
    .detach();

    // The note for the chat: a field left empty goes back to the saved text.
    window.subscribe(&ui.notice, cx, |field, ev: &InputEvent, window, cx| match ev {
        InputEvent::Change => {
            let text = field.read(cx).value().to_string();
            if !text.trim().is_empty() {
                let default = noforgetti_core::config::default_consent_notice();
                app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.privacy.consent_notice = if text == default { String::new() } else { text }));
            }
        }
        InputEvent::Blur => {
            if field.read(cx).value().trim().is_empty() {
                let saved = app::model(cx).read(cx).config.consent_notice();
                field.update(cx, |f, cx| f.set_value(saved, window, cx));
            }
        }
        _ => {}
    })
    .detach();

    // The key is saved when the field is left or Enter is pressed, then the field is emptied: a key is never shown.
    window.subscribe(&ui.api_key, cx, |field, ev: &InputEvent, window, cx| {
        if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            let key = field.read(cx).value().trim().to_string();
            if !key.is_empty() {
                field.update(cx, |f, cx| f.set_value("", window, cx));
                app::model(cx).update(cx, |m, cx| m.save_api_key(&key, cx));
            }
        }
    })
    .detach();

    window.subscribe(&ui.api_model, cx, |field, ev: &InputEvent, _, cx| {
        if matches!(ev, InputEvent::Change) {
            let v = field.read(cx).value().trim().to_string();
            app::model(cx).update(cx, |m, cx| m.set(cx, |c| c.summary.api_model = v));
        }
    })
    .detach();
    // The consent to send every call was given for one server, not for the one typed now.
    window.subscribe(&ui.custom_endpoint, cx, |field, ev: &InputEvent, window, cx| match ev {
        InputEvent::Change => {
            let v = field.read(cx).value().trim().to_string();
            app::model(cx).update(cx, |m, cx| {
                m.set(cx, |c| {
                    c.summary.background_consent &= c.summary.custom_endpoint == v;
                    c.summary.custom_endpoint = v;
                })
            });
        }
        InputEvent::Blur => {
            app::model(cx).update(cx, |m, cx| m.refresh_models(cx));
            super::settings_summary::check_consent(window, cx);
        }
        _ => {}
    })
    .detach();
    window.subscribe(&ui.ollama_url, cx, |field, ev: &InputEvent, window, cx| match ev {
        InputEvent::Change => {
            let v = field.read(cx).value().trim().to_string();
            app::model(cx).update(cx, |m, cx| {
                m.set(cx, |c| {
                    c.summary.background_consent &= c.summary.ollama_url == v;
                    c.summary.ollama_url = v;
                })
            });
        }
        InputEvent::Blur => {
            app::model(cx).update(cx, |m, cx| m.refresh_models(cx));
            super::settings_summary::check_consent(window, cx);
        }
        _ => {}
    })
    .detach();
    window.subscribe(&ui.ollama_model, cx, |field, ev: &InputEvent, window, cx| match ev {
        InputEvent::Change => {
            let v = field.read(cx).value().trim().to_string();
            super::settings_summary::set_ollama_model(v, cx);
        }
        InputEvent::Blur => super::settings_summary::check_consent(window, cx),
        _ => {}
    })
    .detach();

    cx.set_global(ui);
    // Who is signed in is read once here; sign-in and sign-out keep it up to date.
    let user = chatgpt::Account::new().signed_in_as();
    m.update(cx, |m, cx| {
        m.settings.chatgpt_user = user;
        m.refresh_models(cx);
    });
}

/// A one-line field with its saved text and a hint for when it is empty.
fn line(window: &mut Window, cx: &mut App, value: &str, hint: &str) -> Entity<InputState> {
    let (value, hint) = (value.to_string(), hint.to_string());
    cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(hint))
}

/// What a job thread says: progress while it works, then its result.
pub enum Ev<M, T> {
    Progress(M),
    Done(T),
}

/// Runs `work` on its own thread and hands what it reports to `on`, on the window's thread. `work` gets a
/// function to report with; the last thing `on` sees is `Done`.
pub fn run_job<M: Send + 'static, T: Send + 'static>(
    cx: &mut Context<Model>,
    work: impl FnOnce(&dyn Fn(M)) -> T + Send + 'static,
    on: impl Fn(&mut Model, Ev<M, T>, &mut Context<Model>) + 'static,
) {
    let (tx, rx) = async_channel::unbounded();
    let progress = tx.clone();
    std::thread::spawn(move || {
        let result = work(&|m| {
            let _ = progress.send_blocking(Ev::Progress(m));
        });
        let _ = tx.send_blocking(Ev::Done(result));
    });
    cx.spawn(async move |this, cx| {
        while let Ok(ev) = rx.recv().await {
            let done = matches!(ev, Ev::Done(_));
            if this.update(cx, |m, cx| on(m, ev, cx)).is_err() || done {
                break;
            }
        }
    })
    .detach();
}

fn fail(e: &anyhow::Error) -> String {
    format!("{e:#}")
}

impl Model {
    pub fn toggle_open(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let open = &mut self.settings.open;
        match open.iter().position(|k| *k == key) {
            Some(i) => {
                open.remove(i);
            }
            None => open.push(key),
        }
        cx.notify();
    }

    // ---- Speech models ------------------------------------------------------------------------------------

    /// A click on a model: one that is on the disk is used at once; any other is fetched first and the old one
    /// stays active until it is done.
    pub fn pick_speech(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(model) = models::get(id) else { return };
        if self.settings.speech.is_some() || self.policy.locked("transcription.model") {
            return;
        }
        let missing = models::missing(model, self.config.transcription.separate_speakers);
        if missing.is_empty() {
            self.settings.speech_failed = None;
            return self.set(cx, |c| c.transcription.model = id.into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.settings.speech = Some(Job { id, progress: Progress::default(), cancel: cancel.clone() });
        self.settings.speech_failed = None;
        cx.notify();
        let stop = cancel.clone();
        run_job(
            cx,
            move |report: &dyn Fn(Progress)| -> Result<(), String> {
                let total: u64 = missing.iter().map(|f| f.size).sum();
                let mut before = 0;
                for f in missing {
                    let at = before;
                    let report = |p: Progress| report(Progress { done: at + p.done, total: Some(total), speed: p.speed });
                    crate::offline::on_request(|| mend::fetch(f, report, &stop)).map_err(|e| fail(&e))?;
                    before += f.size;
                }
                Ok(())
            },
            move |m, ev, cx| match ev {
                Ev::Progress(p) => {
                    if let Some(j) = m.settings.speech.as_mut() {
                        j.progress = p;
                    }
                    cx.notify();
                }
                Ev::Done(result) => {
                    m.settings.speech = None;
                    match result {
                        Ok(()) => m.set(cx, |c| c.transcription.model = id.into()),
                        Err(_) if cancel.load(Ordering::Relaxed) => {
                            let kept = models::selected(&m.config.transcription.model).name;
                            m.say(Tone::Info, t("Download cancelled. {} stays active.", "Download abgebrochen. {} bleibt aktiv.").replace("{}", kept));
                        }
                        Err(e) => m.settings.speech_failed = Some((id, e)),
                    }
                    cx.notify();
                }
            },
        );
    }

    pub fn cancel_speech(&mut self, cx: &mut Context<Self>) {
        if let Some(j) = &self.settings.speech {
            j.cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    pub fn delete_speech(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(model) = models::get(id) else { return };
        if model.id == models::selected(&self.config.transcription.model).id || self.settings.speech.as_ref().is_some_and(|j| j.id == id) {
            return;
        }
        if let Err(e) = models::delete(model) {
            self.say(Tone::Error, format!("{}: {e}", t("Could not delete", "Löschen nicht möglich")));
        }
        cx.notify();
    }

    pub fn delete_unused_speech(&mut self, cx: &mut Context<Self>) {
        for model in models::unused(&self.config.transcription.model) {
            self.delete_speech(model.id, cx);
        }
    }

    // ---- Built-in summary model -----------------------------------------------------------------------------

    pub fn install_llm(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(model) = local::MODELS.iter().find(|m| m.id == id) else { return };
        if self.settings.llm.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.settings.llm = Some(Job { id, progress: Progress::default(), cancel: cancel.clone() });
        self.settings.llm_failed = None;
        cx.notify();
        let stop = cancel.clone();
        run_job(
            cx,
            move |report: &dyn Fn(Progress)| crate::offline::on_request(|| local::install(model, |p| report(p), &stop)).map_err(|e| fail(&e)),
            move |m, ev, cx| match ev {
                Ev::Progress(p) => {
                    if let Some(j) = m.settings.llm.as_mut() {
                        j.progress = p;
                    }
                    cx.notify();
                }
                Ev::Done(result) => {
                    m.settings.llm = None;
                    match result {
                        Ok(()) => {
                            m.set(cx, |c| c.summary.local_model = id.into());
                            m.summarise_waiting();
                        }
                        Err(_) if cancel.load(Ordering::Relaxed) => {}
                        Err(e) => m.settings.llm_failed = Some((id, e)),
                    }
                    cx.notify();
                }
            },
        );
    }

    /// A note finished while the built-in model was still downloading is summarised as soon as the model is there, also
    /// after a restart. One that has its summary (transcribed again) keeps it.
    pub fn summarise_later(&mut self, note: PathBuf, title: String) {
        if noforgetti_core::note::read(&note).is_ok_and(|text| !noforgetti_core::note::has_summary(&text)) {
            summary::wait(&note, &title);
        }
    }

    pub fn summarise_waiting(&mut self) {
        // One the user has summarised by hand meanwhile keeps that summary. And nothing goes to an online service that
        // was chosen since, unless the user agreed to that.
        let wanted = self.config.summary.auto && summary::background_allowed(&self.config);
        let open = |note: &PathBuf| noforgetti_core::note::read(note).is_ok_and(|text| !noforgetti_core::note::has_summary(&text));
        let waiting: Vec<_> = summary::waiting().into_iter().filter(|(note, _)| wanted && open(note)).collect();
        summary::keep_waiting(&waiting);
        for (note, title) in waiting {
            self.pipeline.enqueue(noforgetti_core::pipeline::Source::Summary { note, title });
        }
    }

    /// The built-in model is not wanted: no start fetches it again, and nothing waits for it any more.
    fn without_llm(&mut self, cx: &mut Context<Self>) {
        if summary::model_missing(&self.config) {
            summary::keep_waiting(&[]);
            self.set(cx, |c| c.summary.auto = false);
        }
    }

    /// Every call is to be summarised by the built-in model and it is not there yet: fetches it, after the speech
    /// model and without asking again. Also continues a download that a restart cut short.
    pub fn fetch_llm_if_wanted(&mut self, cx: &mut Context<Self>) {
        // In offline mode only while the first start runs, whose click has allowed it.
        let wanted = self.config.onboarding.done && self.config.summary.auto && (!self.config.privacy.offline || self.start.once);
        if wanted && local::supported() && summary::model_missing(&self.config) {
            self.install_llm(local::model(&self.config.summary.local_model).id, cx);
        }
    }

    pub fn cancel_llm(&mut self, cx: &mut Context<Self>) {
        if let Some(j) = &self.settings.llm {
            j.cancel.store(true, Ordering::Relaxed);
        }
        self.without_llm(cx);
        cx.notify();
    }

    pub fn remove_llm(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(model) = local::MODELS.iter().find(|m| m.id == id) else { return };
        if let Err(e) = local::uninstall(model) {
            self.say(Tone::Error, fail(&e));
        }
        self.without_llm(cx);
        cx.notify();
    }

    // ---- Providers --------------------------------------------------------------------------------------------

    /// "Verbindung testen": sends no transcript.
    pub fn test_summary(&mut self, cx: &mut Context<Self>) {
        if matches!(self.settings.test, Test::Running) {
            return;
        }
        self.settings.test = Test::Running;
        cx.notify();
        let config = self.config.clone();
        let tested = config.summary.clone();
        run_job(
            cx,
            move |_: &dyn Fn(())| summary::test_connection(&config, &AtomicBool::new(false)),
            move |m, ev, cx| {
                if let Ev::Done(reason) = ev {
                    // Another provider or model was chosen meanwhile: this says nothing about it.
                    m.settings.test = if m.config.summary == tested { Test::Done(reason) } else { Test::Idle };
                    cx.notify();
                }
            },
        );
    }

    /// Reads which models the chosen provider offers, for the lists next to the model fields.
    pub fn refresh_models(&mut self, cx: &mut Context<Self>) {
        let config = self.config.clone();
        let asked = config.summary.api_provider.clone();
        match summary::provider(&config) {
            summary::Provider::Ollama => run_job(
                cx,
                move |_: &dyn Fn(())| ollama::models(&config.summary.ollama_url).unwrap_or_default(),
                |m, ev, cx| {
                    if let Ev::Done(list) = ev {
                        m.settings.ollama_models = list;
                        cx.notify();
                    }
                },
            ),
            summary::Provider::Api => run_job(
                cx,
                move |_: &dyn Fn(())| api::find(&config.summary.api_provider).and_then(|p| api::list_models(&config, p).ok()).unwrap_or_default(),
                move |m, ev, cx| {
                    // The answer of a slow provider does not belong under the one chosen since.
                    if let Ev::Done(list) = ev
                        && m.config.summary.api_provider == asked
                    {
                        m.settings.api_models = list;
                        cx.notify();
                    }
                },
            ),
            summary::Provider::ChatGpt if self.settings.chatgpt_user.is_some() => run_job(
                cx,
                |_: &dyn Fn(())| chatgpt::list_models().map(|v| v.into_iter().map(|m| (m.slug, m.name)).collect::<Vec<_>>()).unwrap_or_default(),
                |m, ev, cx| {
                    if let Ev::Done(list) = ev {
                        m.settings.chatgpt_models = list;
                        cx.notify();
                    }
                },
            ),
            _ => {}
        }
    }

    pub fn save_api_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let id = self.config.summary.api_provider.clone();
        match summary::secrets::Secrets::new().set(&id, key) {
            Ok(()) => {
                self.settings.key_saved = true;
                self.settings.test = Test::Idle;
                self.refresh_models(cx);
                // "Gespeichert." stays for two seconds.
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let _ = this.update(cx, |m, cx| {
                        m.settings.key_saved = false;
                        cx.notify();
                    });
                })
                .detach();
            }
            Err(e) => self.say(Tone::Error, fail(&e)),
        }
        cx.notify();
    }

    pub fn remove_api_key(&mut self, cx: &mut Context<Self>) {
        let _ = summary::secrets::Secrets::new().set(&self.config.summary.api_provider, "");
        self.settings.api_models.clear();
        self.settings.test = Test::Idle;
        cx.notify();
    }

    pub fn chatgpt_sign_in(&mut self, cx: &mut Context<Self>) {
        if self.settings.chatgpt_signing_in.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.settings.chatgpt_signing_in = Some(cancel.clone());
        self.settings.chatgpt_note = None;
        cx.notify();
        let stop = cancel.clone();
        run_job(
            cx,
            move |_: &dyn Fn(())| -> Result<(String, bool), String> {
                let account = chatgpt::Account::new();
                let user = account.sign_in(&|url| chatgpt::open_browser(url), &stop).map_err(|e| fail(&e))?;
                Ok((user, account.take_welcome()))
            },
            move |m, ev, cx| {
                if let Ev::Done(result) = ev {
                    m.settings.chatgpt_signing_in = None;
                    match result {
                        Ok((user, welcome)) => {
                            m.settings.chatgpt_user = Some(user);
                            m.refresh_models(cx);
                            if welcome {
                                m.say(Tone::Success, t(
                                    "Summaries now use your ChatGPT plan. Manage usage in your ChatGPT settings.",
                                    "Zusammenfassungen nutzen jetzt dein ChatGPT-Abo. Die Nutzung verwaltest du in deinen ChatGPT-Einstellungen.",
                                ));
                            }
                        }
                        Err(_) if cancel.load(Ordering::Relaxed) => {}
                        Err(e) => m.settings.chatgpt_note = Some(e),
                    }
                    cx.notify();
                }
            },
        );
    }

    pub fn chatgpt_cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = &self.settings.chatgpt_signing_in {
            c.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    pub fn chatgpt_sign_out(&mut self, cx: &mut Context<Self>) {
        self.settings.chatgpt_user = None;
        self.settings.chatgpt_models.clear();
        self.settings.test = Test::Idle;
        cx.notify();
        run_job(
            cx,
            |_: &dyn Fn(())| chatgpt::Account::new().sign_out(),
            |m, ev, cx| {
                if let Ev::Done(confirmed) = ev {
                    m.settings.chatgpt_note = (!confirmed).then(|| {
                        t(
                            "Signed out on this computer, but OpenAI did not confirm it (offline?). To be sure, disconnect Noforgetti in your ChatGPT settings.",
                            "Auf diesem Rechner abgemeldet, aber OpenAI hat es nicht bestätigt (offline?). Trenne Noforgetti zur Sicherheit in deinen ChatGPT-Einstellungen.",
                        )
                        .to_string()
                    });
                    cx.notify();
                }
            },
        );
    }

    // ---- Sound check --------------------------------------------------------------------------------------------

    /// Leaving the page or closing the window ends the check: it would keep the microphone open.
    pub fn stop_sound_check(&mut self) {
        if let Some(s) = self.settings.sound.take() {
            s.stop.store(true, Ordering::Relaxed);
        }
    }

    /// "Ton prüfen": opens both devices like a recording and shows their levels, writes nothing that stays.
    pub fn toggle_sound_check(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.settings.sound.take() {
            s.stop.store(true, Ordering::Relaxed);
            return cx.notify();
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.settings.sound = Some(Sound { mic: 0.0, system: 0.0, loudest: 0.0, since: std::time::Instant::now(), stop: stop.clone() });
        cx.notify();
        let options = recorder::Options { decision: recorder::Decision::Kept, ..recorder::Options::from_config(&self.config.recording) };
        // Switched off and on again, the one before is still closing its devices: its end is not this one's.
        let this_one = stop.clone();
        let current = move |m: &Model| m.settings.sound.as_ref().is_some_and(|s| Arc::ptr_eq(&s.stop, &this_one));
        let dir = crate::recording::sound_check_dir();
        run_job(
            cx,
            move |report: &dyn Fn((f32, f32))| -> Result<(), String> {
                let rec = recorder::Recording::start_with(&dir, options).map_err(|e| fail(&e))?;
                while !stop.load(Ordering::Relaxed) {
                    match rec.events.recv_timeout(Duration::from_millis(100)) {
                        Ok(recorder::Event::Levels { mic, system }) => report((mic, system)),
                        Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        Err(_) => break,
                    }
                }
                rec.discard().map_err(|e| fail(&e))
            },
            move |m, ev, cx| {
                let current = current(m);
                match ev {
                    Ev::Progress((mic, system)) => {
                        if let Some(s) = m.settings.sound.as_mut().filter(|_| current) {
                            s.mic = mic;
                            s.loudest = s.loudest.max(mic);
                            s.system = system;
                        }
                    }
                    Ev::Done(result) => {
                        if current {
                            m.settings.sound = None;
                        }
                        if let Err(e) = result {
                            m.say(Tone::Error, e);
                        }
                    }
                }
                cx.notify();
            },
        );
    }
}
