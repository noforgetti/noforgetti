//! The app's state: settings, where the window is, and what runs (recording, jobs). One `Model` entity, held
//! as a global, so the main window, the card, the pill and the tray all read and change the same thing.

use gpui_kit::*;
use noforgetti_core::config::Config;
use noforgetti_core::history::{Entry, Hit, History};
use noforgetti_core::pipeline::{Event, JobId, Pipeline, Source};
use noforgetti_core::policy::Policy;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What kind of in-window message it is: the kind picks the message's icon and its quiet tint.
pub use gpui_kit::component::notification::NotificationType as Tone;

/// Where the main window is. Going back always returns to where one came from (a note opened from "Ask"
/// goes back to "Ask"), so routes that are entered from elsewhere carry the route to return to.
#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    History,
    Ask,
    /// "Automatik": what happens when a call starts, which apps count, the remembered conversations.
    Auto,
    Live,
    Note { path: std::path::PathBuf, back: Box<Route> },
    Settings { section: Section, back: Box<Route> },
}

impl Route {
    /// For tests and screenshots: `--route history`, `ask`, `settings:privacy`.
    pub fn parse(s: &str) -> Option<Route> {
        match s.split_once(':') {
            Some(("note", path)) => Some(Route::Note { path: path.into(), back: Box::new(Route::History) }),
            Some(("settings", sec)) => Section::ALL.into_iter().find(|x| x.id() == sec).map(|section| Route::Settings { section, back: Box::new(Route::History) }),
            _ => match s {
                "history" => Some(Route::History),
                "ask" => Some(Route::Ask),
                "auto" => Some(Route::Auto),
                "live" => Some(Route::Live),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Recording,
    Transcription,
    Summary,
    Privacy,
    Assistants,
    License,
    About,
}

impl Section {
    /// In the order of the settings sidebar: the app and how a call becomes a note, then (under "Noforgetti") the
    /// licence and the about page.
    pub const ALL: [Section; 8] = [
        Section::General,
        Section::Recording,
        Section::Transcription,
        Section::Summary,
        Section::Privacy,
        Section::Assistants,
        Section::License,
        Section::About,
    ];

    pub fn title(self) -> &'static str {
        use noforgetti_core::i18n::t;
        match self {
            Section::Recording => t("Recording", "Aufnahme"),
            Section::Transcription => t("Transcription", "Transkription"),
            Section::Summary => t("Summary", "Zusammenfassung"),
            Section::General => t("General", "Allgemein"),
            Section::Privacy => t("Privacy", "Datenschutz"),
            Section::Assistants => t("AI assistants", "KI-Assistenten"),
            Section::License => t("Licence", "Lizenz"),
            Section::About => t("About", "Info"),
        }
    }

    pub fn icon(self) -> gpui_kit::component::Icon {
        use gpui_kit::assets::IconName as Lucide;
        use gpui_kit::component::{Icon, IconName};
        match self {
            Section::Recording => Icon::new(IconName::Mic),
            Section::Transcription => Icon::new(IconName::FileText),
            Section::Summary => Icon::new(IconName::BookOpen),
            Section::General => Icon::new(IconName::Settings2),
            Section::Privacy => Icon::new(IconName::EyeOff),
            Section::Assistants => Icon::new(Lucide::Sparkles),
            Section::License => Icon::new(IconName::Building2),
            Section::About => Icon::new(IconName::Info),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Section::Recording => "recording",
            Section::Transcription => "transcription",
            Section::Summary => "summary",
            Section::General => "general",
            Section::Privacy => "privacy",
            Section::Assistants => "assistants",
            Section::License => "license",
            Section::About => "about",
        }
    }
}

/// A job of the pipeline as the history shows it: a line with progress, an error, or waiting for a model.
#[derive(Clone, Debug)]
pub struct JobView {
    pub id: JobId,
    pub title: String,
    pub state: JobState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobState {
    Waiting,
    Model(String),
    Transcribing(f32),
    /// Another step with its own words: "Wird zusammengefasst …", "Notizordner nicht erreichbar …".
    Status(String),
    Failed(String),
}

pub struct Model {
    pub config: Config,
    /// The same settings for the pipeline thread, which reads them at the start of every job.
    pub shared: Arc<Mutex<Config>>,
    pub policy: Policy,
    pub route: Route,
    pub pipeline: Pipeline,
    pub jobs: Vec<JobView>,
    /// The watched folder, once it is set (Settings → General).
    pub watched: Option<noforgetti_core::audio_file::Watched>,
    /// Jobs for files from the watched folder: the file counts as done once its job ends.
    watched_jobs: Vec<(JobId, std::path::PathBuf)>,
    /// Reads the notes, always beside the window (`look`).
    history: Arc<Mutex<History>>,
    /// Counts the looks into the notes folder: only the newest one's answer is shown.
    looks: Arc<AtomicU64>,
    /// Whether the whole notes folder has been read once: until then the list holds the newest calls at most.
    pub history_read: bool,
    /// Whether it is being read again right now.
    reading: bool,
    pub entries: Vec<Entry>,
    /// How many rows the list draws. It grows as the user scrolls: drawing years of calls at every tick of the recording's
    /// clock costs.
    pub rows: usize,
    pub query: String,
    /// What the search found, once it has, and for which words: `query` may be a letter further.
    pub hits: Option<Vec<Hit>>,
    pub hits_for: String,
    /// Shown in the window as a short in-window message (top right, five seconds), with its kind.
    pub toast: Option<(Tone, SharedString)>,
    /// What the settings pages keep: running downloads, sign-in, test results (ui/settings_state.rs).
    pub settings: crate::ui::settings_state::SettingsState,
    /// The licence as the pages show it (`ui/license.rs`) and the first start's own memory (`ui/onboarding.rs`).
    pub lic: crate::ui::license::Ui,
    pub start: crate::ui::onboarding::Start,
    /// Counts openings of a note, so the note view reads the file afresh each time one is opened.
    pub note_opened: u64,
    /// The second to show first in the note that was just opened (a source in "Fragen").
    pub note_seek: Option<f64>,
    /// Summaries started from a note, by the note: the flag lives as long as the work does, whatever note is open by then.
    pub note_work: Vec<(std::path::PathBuf, std::sync::Weak<std::sync::atomic::AtomicBool>)>,
    pub ask: crate::ui::ask::AskState,
    /// The connected calendars and their appointments (`calendar.rs`).
    pub calendar: crate::calendar::State,
    /// The update state the Info page shows (see `update.rs`).
    pub updates: crate::update::Updates,
    /// Window-level details: keyboard selection, the settings search, shortcut capture (`shell.rs`).
    pub shell: crate::shell::Shell,
}

/// Rows the list of conversations begins with, and how many more it draws each time its end comes near.
pub const ROWS: usize = 100;

impl Model {
    pub fn new(config: Config, pipeline: Pipeline, shared: Arc<Mutex<Config>>) -> Self {
        let history = Arc::new(Mutex::new(History::new(&config.notes_dir(), &noforgetti_core::paths::recordings_dir())));
        Self { config, shared, policy: Policy::load(), route: Route::History, pipeline, jobs: Vec::new(), watched: None, watched_jobs: Vec::new(), history, looks: Default::default(), history_read: false, reading: false, entries: Vec::new(), rows: ROWS, query: String::new(), hits: None, hits_for: String::new(), toast: None, settings: Default::default(), lic: Default::default(), start: Default::default(), note_opened: 0, note_seek: None, note_work: Vec::new(), ask: Default::default(), calendar: Default::default(), updates: Default::default(), shell: Default::default() }
    }

    /// Asks the notes something beside the window: there can be years of them, or the folder lies on a slow network drive.
    pub fn look<T: Send + 'static>(&self, cx: &App, ask: impl FnOnce(&mut History) -> T + Send + 'static) -> Task<T> {
        let history = self.history.clone();
        cx.background_executor().spawn(async move { ask(&mut history.lock().unwrap_or_else(|e| e.into_inner())) })
    }

    /// The first look into a notes folder: the newest calls at once, then all of them.
    pub fn open_history(&mut self, cx: &mut Context<Self>) {
        self.reading = true;
        let newest = self.look(cx, |history| history.newest(ROWS));
        cx.spawn(async move |this, cx| {
            let newest = newest.await;
            let _ = this.update(cx, |m, cx| {
                if !m.history_read {
                    m.entries = newest;
                    cx.notify();
                }
                m.refresh_history(cx);
            });
        })
        .detach();
    }

    /// Reads the notes folder again (cheap: unchanged notes come from the cache), and an open search with it: a deleted
    /// note must not stay among the hits, a new one belongs there.
    pub fn refresh_history(&mut self, cx: &mut Context<Self>) {
        self.read_history(true, cx);
    }

    /// Without `again` only the search, in the calls known. While the folder is being read again it is read with this one
    /// too, whose answer replaces that one's.
    fn read_history(&mut self, again: bool, cx: &mut Context<Self>) {
        self.reading |= again;
        let known = (!self.reading).then(|| self.entries.clone());
        let (looks, query) = (self.looks.clone(), self.query.trim().to_string());
        let this_one = looks.fetch_add(1, Ordering::Relaxed) + 1;
        let look = self.look(cx, move |history| {
            // Typed on meanwhile: the next one is already waiting.
            (looks.load(Ordering::Relaxed) == this_one).then(|| {
                let entries = known.unwrap_or_else(|| history.entries());
                let hits = (!query.is_empty()).then(|| history.search_in(entries.clone(), &query));
                (entries, hits, query)
            })
        });
        cx.spawn(async move |this, cx| {
            let Some((entries, hits, query)) = look.await else { return };
            let _ = this.update(cx, |m, cx| {
                if m.looks.load(Ordering::Relaxed) == this_one {
                    (m.entries, m.hits, m.hits_for, m.history_read, m.reading) = (entries, hits, query, true, false);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        // Up to twenty of these come a second, and only the whole percent is shown.
        if let Event::Progress { id, fraction } = &event {
            let percent = |f: f32| (f * 100.0) as u32;
            if self.jobs.iter().any(|j| j.id == *id && matches!(j.state, JobState::Transcribing(f) if percent(f) == percent(*fraction))) {
                return;
            }
        }
        // The call's story goes on (Live page, pill, notification); after this update, so it may read the model.
        let for_call = event.clone();
        cx.defer(move |cx| crate::recording::on_job(for_call, cx));
        let finished = if let Event::Done { note, title, .. } = &event { Some((note.clone(), title.clone())) } else { None };
        match event {
            Event::Queued { id, title } => {
                if !self.jobs.iter().any(|j| j.id == id) {
                    self.jobs.insert(0, JobView { id, title, state: JobState::Waiting });
                }
            }
            Event::Model { id, text, .. } => self.set_job(id, JobState::Model(text)),
            Event::Progress { id, fraction } => self.set_job(id, JobState::Transcribing(fraction)),
            Event::Status { id, text } => self.set_job(id, JobState::Status(text)),
            Event::Done { id, .. } | Event::Discarded { id } | Event::Summarised { id, .. } => {
                if let Some((note, title)) = finished.filter(|_| self.config.summary.auto && noforgetti_core::summary::model_missing(&self.config)) {
                    self.summarise_later(note, title);
                }
                self.watched_job_ended(id);
                self.jobs.retain(|j| j.id != id);
                self.refresh_history(cx);
            }
            Event::Failed { id, error } => {
                self.watched_job_ended(id);
                self.set_job(id, JobState::Failed(error))
            }
            Event::SummaryFailed { id, error } => {
                self.jobs.retain(|j| j.id != id);
                let title = noforgetti_core::i18n::t("The summary did not work", "Die Zusammenfassung hat nicht geklappt");
                self.say(Tone::Error, format!("{title}: {error}"));
                // It ran in the background, often with the window closed: the system says it too.
                cx.defer(move |cx| crate::notify::system(cx, "nf:history", title, &error));
            }
        }
        cx.notify();
    }

    fn set_job(&mut self, id: JobId, state: JobState) {
        if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
            j.state = state;
        }
    }

    pub fn search(&mut self, query: String, cx: &mut Context<Self>) {
        // What was found so far stays until the new answer is there, a moment later.
        if query.trim().is_empty() {
            self.hits = None;
        }
        (self.query, self.rows) = (query, ROWS);
        self.read_history(false, cx);
        cx.notify();
    }

    /// The X on a job line: a running job stops (its recording is kept and the line offers „Erneut versuchen“),
    /// a failed one is „Verwerfen“: the line goes, and a recording's audio with it.
    pub fn cancel_job(&mut self, id: JobId, cx: &mut Context<Self>) {
        self.pipeline.cancel(id);
        if self.jobs.iter().any(|j| j.id == id && matches!(j.state, JobState::Failed(_))) {
            self.pipeline.discard(id);
            self.jobs.retain(|j| j.id != id);
        }
        cx.notify();
    }

    /// „Erneut versuchen“ on a failed line: the same recording or file goes through the queue again.
    pub fn retry_job(&mut self, id: JobId, cx: &mut Context<Self>) {
        if let Some(new) = self.pipeline.retry(id) {
            if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                (j.id, j.state) = (new, JobState::Waiting);
            }
            crate::recording::job_retried(id, new, cx);
        }
        cx.notify();
    }

    pub fn open_note(&mut self, path: std::path::PathBuf, back: Route, cx: &mut Context<Self>) {
        self.open_note_at(path, back, None, cx);
    }

    /// A `.nflicense` (or `.json`) the user opened or dropped: checked, copied, the licence page shows it.
    pub fn import_license(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        match noforgetti_core::license::import(path) {
            Ok(_) => {
                self.refresh_license();
                self.say(Tone::Success, noforgetti_core::i18n::t("Licence loaded. Thank you!", "Lizenz geladen. Danke!"));
                self.open_settings(Section::License, cx);
            }
            Err(e) => self.say(Tone::Error, format!("{e:#}")),
        }
        cx.notify();
    }

    pub fn transcribe_files(&mut self, files: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        for file in noforgetti_core::audio_file::expand(files) {
            let id = self.pipeline.enqueue(Source::File(file.clone()));
            let title = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            // The line appears now, not when the worker gets to it.
            self.jobs.insert(0, JobView { id, title, state: JobState::Waiting });
        }
        if !matches!(self.route, Route::History) {
            self.route = Route::History;
        }
        cx.notify();
    }

    /// New audio in the watched folder goes into the queue like a dropped file, without leaving the page the user is
    /// on. A file counts once it has not changed for half a minute, so a sync still writing it is not read half.
    pub fn check_watched_folder(&mut self, cx: &mut Context<Self>) {
        let folder = self.config.general.watch_folder.trim().to_string();
        if folder.is_empty() || !std::path::Path::new(&folder).is_dir() {
            self.watched = None;
            return;
        }
        if self.watched.as_ref().is_none_or(|w| w.folder() != std::path::Path::new(&folder)) {
            let state = noforgetti_core::paths::data_dir().join("watched.json");
            self.watched = Some(noforgetti_core::audio_file::Watched::open(std::path::Path::new(&folder), &state));
        }
        let new = self.watched.as_mut().map(|w| w.take_new(std::time::Duration::from_secs(30))).unwrap_or_default();
        for file in new {
            log::info!("new file in the watched folder");
            let id = self.pipeline.enqueue(Source::File(file.clone()));
            self.watched_jobs.push((id, file.clone()));
            let title = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            self.jobs.insert(0, JobView { id, title, state: JobState::Waiting });
            cx.notify();
        }
    }

    fn watched_job_ended(&mut self, id: JobId) {
        if let Some(i) = self.watched_jobs.iter().position(|(j, _)| *j == id) {
            let (_, file) = self.watched_jobs.remove(i);
            if let Some(w) = &mut self.watched {
                w.finished(&file);
            }
        }
    }

    /// "Neu transkribieren": the note's transcript is made again from its kept audio. Its line shows in the
    /// conversations like a new recording's, so that is where the user goes.
    pub fn transcribe_again(&mut self, note: std::path::PathBuf, title: String, people: u8, cx: &mut Context<Self>) {
        let id = self.pipeline.enqueue(Source::Redo { note, title: title.clone(), people });
        self.jobs.insert(0, JobView { id, title, state: JobState::Waiting });
        self.go(Route::History, cx);
        cx.notify();
    }

    /// Changes settings, applies the organisation's rules again (a locked setting cannot change) and saves at once:
    /// there is no "Save" button anywhere.
    pub fn set(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Config)) {
        let before = self.config.clone();
        change(&mut self.config);
        self.policy.apply(&mut self.config);
        if self.config != before {
            *self.shared.lock().unwrap() = self.config.clone();
            noforgetti_core::http::set_offline(self.config.privacy.offline);
            if before.general.notes_folder != self.config.general.notes_folder {
                self.history = Arc::new(Mutex::new(History::new(&self.config.notes_dir(), &noforgetti_core::paths::recordings_dir())));
                (self.entries, self.history_read) = (Vec::new(), false);
                self.open_history(cx);
            }
            if let Err(e) = self.config.save() {
                log::warn!("settings not saved: {e:#}");
                // Said once, not at every click; otherwise everything is gone after the next start without a word.
                if !std::mem::replace(&mut self.shell.save_failed, true) {
                    self.say(Tone::Error, format!("{}: {e:#}", noforgetti_core::i18n::t("Your settings could not be saved", "Deine Einstellungen konnten nicht gespeichert werden")));
                }
            } else {
                self.shell.save_failed = false;
            }
            // Turned off: no print of an unnamed speaker stays. Saved voices stay until they are forgotten.
            if before.transcription.remember_voices && !self.config.transcription.remember_voices {
                let _ = noforgetti_core::speakers::VoiceLibrary::update(|lib| lib.forget_recent());
            }
            if before.general.name != self.config.general.name {
                noforgetti_core::transcript::set_my_name(&self.config.general.name);
            }
            if before.general.language != self.config.general.language {
                noforgetti_core::i18n::set_language(&self.config.general.language);
                cx.refresh_windows();
            }
        }
        cx.notify();
    }

    /// A short message in the window (top right, a few seconds). The same text again replaces the one shown.
    pub fn say(&mut self, tone: Tone, text: impl Into<SharedString>) {
        self.toast = Some((tone, text.into()));
    }

    pub fn go(&mut self, route: Route, cx: &mut Context<Self>) {
        self.stop_sound_check();
        self.route = route;
        cx.notify();
    }

    pub fn open_settings(&mut self, section: Section, cx: &mut Context<Self>) {
        let back = match &self.route {
            Route::Settings { back, .. } => back.clone(),
            other => Box::new(other.clone()),
        };
        self.shell.last_section = Some(section);
        self.go(Route::Settings { section, back }, cx);
    }

    /// "Einstellungen" without a target (menu, Ctrl+,, the icon's menu): the page one looked at last.
    pub fn open_settings_last(&mut self, cx: &mut Context<Self>) {
        let section = self.shell.last_section.unwrap_or(Section::General);
        self.open_settings(section, cx);
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        let to = match &self.route {
            Route::Note { back, .. } | Route::Settings { back, .. } => (**back).clone(),
            _ => Route::History,
        };
        self.go(to, cx);
    }
}

pub struct Shared(pub Entity<Model>);
impl Global for Shared {}

pub fn model(cx: &App) -> Entity<Model> {
    cx.global::<Shared>().0.clone()
}
