//! Updates in the app: the state the Info page shows, the daily check, download and hand-over to the
//! installer, and the daily audio clean-up (both are "once a day, quietly, in the background").
//!
//! The rules: never installed during a recording or while a call is being
//! transcribed (it waits and installs when idle); offline mode and an organisation that fixes "no updates"
//! mean no connection at all; a failed check or download is its own state, never "up to date".

use crate::app::{self, Model};
use crate::install::Change;
use gpui_kit::*;
use noforgetti_core::download::Progress;
use noforgetti_core::hardware::since_boot;
use noforgetti_core::i18n::t;
use noforgetti_core::update::{self, Feed, Update, Version};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum State {
    Unchecked,
    Checking,
    /// When it was checked.
    UpToDate(Instant),
    Available(Update),
    Downloading(Update, Progress),
    /// Downloaded and verified; waits for "Restart and install".
    Ready(Update, PathBuf),
    /// The whole sentence the page shows.
    Failed(String),
}

pub struct Updates {
    pub state: State,
    /// "Update" was clicked: it installs once it is downloaded and nothing is being recorded or written.
    pub install_when_idle: bool,
    /// The card in the sidebar was closed; until the next start the dot at the app's name is enough.
    pub card_closed: bool,
    cancel: Arc<AtomicBool>,
    /// By `since_boot`: a computer that sleeps at night looks every day all the same.
    last_check: Option<f64>,
    /// After a failed check (often the Wi-Fi is not up yet at sign-in): when to try again, long before the next day.
    retry_at: Option<Instant>,
    last_cleanup: Option<f64>,
    last_rules: Option<f64>,
}

impl Default for Updates {
    fn default() -> Self {
        Self { state: State::Unchecked, install_when_idle: false, card_closed: false, cancel: Arc::default(), last_check: None, last_rules: None, retry_at: None, last_cleanup: None }
    }
}

/// In seconds.
const DAY: f64 = 24.0 * 3600.0;
/// Between two looks at the organisation's rules.
const RULES: f64 = 5.0 * 60.0;

impl Model {
    /// The organisation installed the app for everyone or fixes "no updates": they come from there, and this app opens no
    /// connection for them.
    pub fn updates_managed(&self) -> bool {
        crate::install::for_everyone() || self.policy.locked("updates.auto") && !self.config.updates.auto
    }

    /// Whether a recording runs or a call is being transcribed: nothing is installed then.
    pub fn busy(&self, cx: &App) -> bool {
        crate::recording::state(cx).read(cx).active.is_some() || self.note_work.iter().any(|(_, work)| work.strong_count() > 0) || self.jobs.iter().any(|j| !j.state.over())
    }

    /// "Check now": looks for a newer version in the background.
    pub fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.config.privacy.offline || self.updates_managed() || matches!(self.updates.state, State::Checking | State::Downloading(..)) {
            return;
        }
        // One that waits for the end of a recording goes on waiting.
        let known = self.updates.state.clone();
        if !matches!(known, State::Ready(..)) {
            self.updates.state = State::Checking;
        }
        self.updates.last_check = Some(since_boot());
        self.updates.retry_at = None;
        cx.notify();
        let beta = self.config.updates.beta;
        let task = cx.background_executor().spawn(async move { update::check(&Feed::from_env(), &Version::current(), beta, update::platform()) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |m, cx| m.checked(known, result, cx)).ok();
        })
        .detach();
    }

    fn checked(&mut self, known: State, result: anyhow::Result<Option<Update>>, cx: &mut Context<Self>) {
        self.updates.state = match result {
            // A download that is already done for this version stays.
            Ok(Some(found)) => match known {
                State::Ready(u, file) if u.version >= found.version => State::Ready(u, file),
                _ => {
                    self.updates.state = State::Available(found);
                    // "Update" was clicked, and by the end of the recording there is a newer one.
                    if self.updates.install_when_idle {
                        self.download_update(cx);
                    }
                    return cx.notify();
                }
            },
            Ok(None) => {
                self.updates.install_when_idle = false;
                State::UpToDate(Instant::now())
            }
            Err(e) => {
                log::warn!("update check failed: {e:#}");
                self.updates.retry_at = Some(Instant::now() + Duration::from_secs(30 * 60));
                // What is known to be there still is.
                if matches!(known, State::Available(_) | State::Ready(..)) {
                    self.updates.state = known;
                    return cx.notify();
                }
                let why = format!("{e:#}");
                // An answer from the server says what it was; everything else is "no connection".
                let why = if why.contains("HTTP ") { why } else { t("no connection to GitHub", "keine Verbindung zu GitHub").into() };
                State::Failed(format!("{}: {why}", t("The check failed", "Die Prüfung ist fehlgeschlagen")))
            }
        };
        cx.notify();
    }

    /// The version that can be installed with one click.
    pub fn waiting_update(&self) -> Option<String> {
        match &self.updates.state {
            State::Available(u) | State::Ready(u, _) if !self.updates_managed() => Some(u.version.to_string()),
            _ => None,
        }
    }

    /// "Update", the one click: downloads it, proves it genuine and installs it.
    pub fn update_now(&mut self, cx: &mut Context<Self>) {
        self.updates.install_when_idle = true;
        self.updates.card_closed = false;
        match self.updates.state {
            State::Available(_) => self.download_update(cx),
            _ => self.install_if_idle(cx),
        }
    }

    /// Downloads the update (with progress) and proves it genuine.
    fn download_update(&mut self, cx: &mut Context<Self>) {
        let State::Available(found) = self.updates.state.clone() else { return };
        self.updates.cancel.store(false, Ordering::Relaxed);
        self.updates.state = State::Downloading(found.clone(), Progress::default());
        cx.notify();
        let progress = Arc::new(Mutex::new(Progress::default()));
        let finished = Arc::new(AtomicBool::new(false));
        let (cancel, shared, done, update_to_get) = (self.updates.cancel.clone(), progress.clone(), finished.clone(), found.clone());
        let task = cx.background_executor().spawn(async move {
            let result = update::download(&update_to_get, &update::updates_dir(), &update::public_key_pem(), |p| *shared.lock().unwrap() = p, &cancel);
            done.store(true, Ordering::Relaxed);
            result
        });
        cx.spawn(async move |this, cx| {
            while !finished.load(Ordering::Relaxed) {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let now = *progress.lock().unwrap();
                this.update(cx, |m, cx| {
                    if let State::Downloading(_, p) = &mut m.updates.state {
                        *p = now;
                        cx.notify();
                    }
                })
                .ok();
            }
            let result = task.await;
            this.update(cx, |m, cx| m.downloaded(found, result, cx)).ok();
        })
        .detach();
    }

    fn downloaded(&mut self, found: Update, result: anyhow::Result<PathBuf>, cx: &mut Context<Self>) {
        self.updates.state = match result {
            Ok(file) => {
                self.updates.state = State::Ready(found, file);
                return self.install_if_idle(cx);
            }
            Err(_) if self.updates.cancel.load(Ordering::Relaxed) => State::Available(found),
            Err(e) => {
                log::warn!("update download failed: {e:#}");
                State::Failed(format!("{}: {e:#}", t("The update could not be loaded", "Das Update konnte nicht geladen werden")))
            }
        };
        self.updates.install_when_idle = false;
        cx.notify();
    }

    pub fn cancel_download(&mut self, cx: &mut Context<Self>) {
        self.updates.cancel.store(true, Ordering::Relaxed);
        cx.notify();
    }

    /// Installs what was asked for and is ready, now or (from `tick`) after the recording that is running.
    fn install_if_idle(&mut self, cx: &mut Context<Self>) {
        if self.updates.install_when_idle
            && !self.busy(cx)
            && let State::Ready(_, file) = self.updates.state.clone()
        {
            self.start_installer(&file, cx);
        }
        cx.notify();
    }

    /// One message for each new version, and none while a call runs: whoever has the window in front sees the card there.
    fn tell_about_update(&mut self, cx: &mut Context<Self>) {
        let State::Available(found) = &self.updates.state else { return };
        let version = found.version.to_string();
        if self.config.general.told_about_update == version || self.updates_managed() {
            return;
        }
        self.set(cx, |c| c.general.told_about_update = version.clone());
        if cx.active_window().is_none() && self.config.general.notifications {
            // Afterwards: the message looks at the settings, which are being changed right now.
            cx.defer(move |cx| {
                let title = t("Noforgetti {} is here", "Noforgetti {} ist da").replace("{}", &version);
                crate::notify::system(cx, "nf:settings:about", &title, t("Click to see what is new.", "Ein Klick zeigt, was neu ist."));
            });
        }
    }

    /// Starts the installer (the downloaded exe) and ends this app, which the installer then replaces.
    fn start_installer(&mut self, file: &std::path::Path, cx: &mut Context<Self>) {
        match crate::install::spawn_installer(file) {
            Ok(()) => {
                log::info!("Handing over to the installer.");
                cx.quit();
            }
            Err(e) => {
                log::warn!("installer not started: {e:#}");
                self.updates.install_when_idle = false;
                self.updates.state = State::Failed(format!("{}: {e:#}", t("The update could not be installed", "Das Update konnte nicht installiert werden")));
                cx.notify();
            }
        }
    }

    /// Every half minute: installs what waited for the end of a recording, runs the daily check and clean-up.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let busy = self.busy(cx);
        if !busy {
            self.tell_about_update(cx);
            if self.updates.install_when_idle && matches!(self.updates.state, State::Ready(..)) {
                return self.install_if_idle(cx);
            }
            // An update that arrived while a call was recorded (`--install` found the app busy).
            if let Some(staged) = crate::install::staged_update() {
                return self.start_installer(&staged, cx);
            }
            // The IT put a new version in place or removed the app. Whoever has the window in front finishes first.
            if cx.active_window().is_none() {
                match crate::install::changed() {
                    Change::No => {}
                    Change::Replaced => return crate::install::restart(crate::main_window(cx).is_some()),
                    Change::Removed => {
                        log::info!("Noforgetti was removed from this computer.");
                        return cx.quit();
                    }
                }
            }
        }
        // What the organisation fixes from now on, or no longer.
        if self.updates.last_rules.is_none_or(|t| since_boot() - t >= RULES) {
            self.updates.last_rules = Some(since_boot());
            if let Some(rules) = noforgetti_core::policy::Policy::changed() {
                self.policy = rules;
                self.set(cx, |_| {});
            }
        }
        if self.changed_by_hand() {
            self.set(cx, |_| {});
        }
        let due = |last: Option<f64>| last.is_none_or(|t| since_boot() - t >= DAY);
        // Nothing goes online before the first "Let's go", beside which this very switch is.
        let started = self.config.onboarding.done || self.config.onboarding.step > 0;
        if started && self.config.updates.auto && (due(self.updates.last_check) || self.updates.retry_at.is_some_and(|at| Instant::now() >= at)) {
            // Counted even when nothing is done, so a switched-off check does not fire the moment it is on.
            if self.config.privacy.offline || self.updates_managed() {
                self.updates.last_check = Some(since_boot());
            } else {
                self.check_updates(cx);
            }
        }
        // Which audio is old, the notes say: not before they are read.
        if self.history_read && due(self.updates.last_cleanup) {
            self.updates.last_cleanup = Some(since_boot());
            self.clean_up_audio(cx);
        }
    }

    /// Deletes audio and transcripts older than "Keep audio" and "Keep transcripts" say, in the background; then the history
    /// is read again.
    pub fn clean_up_audio(&mut self, cx: &mut Context<Self>) {
        let words = self.config.recording.keep_transcript_days;
        let days = self.config.recording.keep_audio_days;
        let remember = self.config.transcription.remember_voices;
        let entries = self.entries.clone();
        let task = cx.background_executor().spawn(async move {
            let recordings = noforgetti_core::paths::recordings_dir();
            // Prints of unnamed speakers go after 90 days, also when no note is written any more, and all of them when a rule
            // turned the recognising off while the app was closed.
            let _ = noforgetti_core::speakers::VoiceLibrary::update(|lib| {
                if !remember {
                    lib.forget_recent();
                }
            });
            // What no note points at (finished folders without audio, old scratch folders) goes whatever the days say.
            noforgetti_core::retention::sweep(&recordings, days, noforgetti_core::recorder::unix_now());
            // No notes at all more likely means that their folder is out of reach.
            if !entries.is_empty() {
                noforgetti_core::spoken::sweep(&entries.iter().flat_map(|e| &e.parts).flat_map(|p| p.audio.clone()).collect::<Vec<_>>());
            }
            let today = noforgetti_core::note::local_now().date();
            let changed = noforgetti_core::retention::delete_old_transcripts(&entries, &recordings, words, today);
            changed + if days <= 0 { 0 } else { noforgetti_core::retention::delete_old_audio(&entries, &recordings, days, std::time::SystemTime::now()) }
        });
        cx.spawn(async move |this, cx| {
            if task.await > 0 {
                this.update(cx, |m, cx| {
                    m.refresh_history(cx);
                })
                .ok();
            }
        })
        .detach();
    }
}

/// The app's line under "Settings" in the sidebar: "v2.0.0 · Up to date", or the update that is waiting.
pub fn version_line(m: &Model) -> String {
    let v = Version::current();
    if m.config.privacy.offline && !matches!(m.updates.state, State::Ready(..)) {
        return format!("v{v} · {}", t("Offline", "Offline"));
    }
    if m.updates_managed() {
        return format!("v{v}");
    }
    let status = match &m.updates.state {
        State::Available(u) | State::Downloading(u, _) | State::Ready(u, _) => format!("{} {}", t("Update", "Update"), u.version) + " " + t("available", "verfügbar"),
        State::UpToDate(_) => t("Up to date", "Aktuell").into(),
        State::Failed(_) => t("check failed", "Prüfung fehlgeschlagen").into(),
        State::Unchecked | State::Checking => t("not checked yet", "noch nicht geprüft").into(),
    };
    format!("v{v} · {status}")
}

/// The one call from `main`: the half-minute tick, and (development builds) a state to look at.
pub fn setup(cx: &mut App) {
    update::clean_downloads(std::time::Duration::from_secs(600));
    crate::install::clean_staged();
    let _ = crate::install::changed(); // remembers what this start was made from
    let model = app::model(cx);
    if cfg!(debug_assertions) {
        if let Some(fake) = std::env::var("NOFORGETTI_UPDATE_FAKE").ok().filter(|f| !f.is_empty()) {
            model.update(cx, |m, cx| m.fake_state(&fake, cx));
        }
    }
    // A test does not wait half a minute each time (development builds).
    let often = cfg!(debug_assertions) && std::env::var_os("NOFORGETTI_UPDATE_OFTEN").is_some();
    let (first, every) = if often { (1, 1) } else { (20, 30) };
    cx.spawn(async move |cx| {
        // Not at the very start: the window and the first transcription come first.
        cx.background_executor().timer(Duration::from_secs(first)).await;
        loop {
            cx.update(|cx| model.update(cx, |m, cx| m.tick(cx)));
            cx.background_executor().timer(Duration::from_secs(every)).await;
        }
    })
    .detach();
}

/// The installer asks to quit: yes, unless a recording runs or a call is being transcribed.
pub fn quit_if_idle(cx: &mut App) {
    let model = app::model(cx);
    if model.read(cx).busy(cx) {
        log::info!("Asked to quit while busy: staying.");
    } else {
        cx.quit();
    }
}

impl Model {
    /// For looking at the Info page: `NOFORGETTI_UPDATE_FAKE=checking|uptodate|available|downloading|ready|waiting|failed`.
    fn fake_state(&mut self, name: &str, cx: &mut Context<Self>) {
        let fake = Update {
            version: Version::parse("2.1.0").unwrap(),
            url: String::new(),
            sha256: String::new(),
            signature: String::new(),
            notes: "- Calls end faster after the last person leaves.\n- The Info page shows the update state.\n- Fixes a rare crash when the headset changes.".into(),
        };
        self.updates.state = match name {
            "checking" => State::Checking,
            "uptodate" => State::UpToDate(Instant::now() - Duration::from_secs(300)),
            "available" => State::Available(fake),
            "downloading" => State::Downloading(fake, Progress { done: 40_000_000, total: Some(100_000_000), speed: 8_500_000.0 }),
            "ready" => State::Ready(fake, PathBuf::new()),
            "waiting" => {
                self.updates.install_when_idle = true;
                State::Ready(fake, PathBuf::new())
            }
            "failed" => State::Failed(format!("{}: {}", t("The check failed", "Die Prüfung ist fehlgeschlagen"), t("no connection to GitHub", "keine Verbindung zu GitHub"))),
            _ => State::Unchecked,
        };
        cx.notify();
    }
}

/// `noforgetti --update [--silent]`: look, download, verify and install without a window (scripts, RMM,
/// and the end-to-end test). Ignores the "check automatically" setting, as a click on "Check now" does.
pub fn run_cli(args: &[String]) -> Option<i32> {
    if !args.iter().any(|a| a == "--update") {
        return None;
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS).ok();
    }
    let say = |text: &str| println!("{text}");
    let beta = noforgetti_core::config::Config::load().updates.beta || args.iter().any(|a| a == "--beta");
    let found = match update::check(&Feed::from_env(), &Version::current(), beta, update::platform()) {
        Ok(Some(found)) => found,
        Ok(None) => {
            say(&t("Noforgetti is up to date.", "Noforgetti ist aktuell."));
            return Some(0);
        }
        Err(e) => {
            say(&format!("{}: {e:#}", t("The check failed", "Die Prüfung ist fehlgeschlagen")));
            return Some(1);
        }
    };
    say(&t("Version {v} is available.", "Version {v} ist da.").replace("{v}", &found.version.to_string()));
    let mut last = 101;
    let file = update::download(&found, &update::updates_dir(), &update::public_key_pem(), |p| {
        if let Some(percent) = p.percent().filter(|&c| c / 10 != last / 10) {
            last = percent;
            println!("{percent} %");
        }
    }, &AtomicBool::new(false));
    match file.and_then(|f| crate::install::spawn_installer(&f)) {
        Ok(()) => {
            say(&t("The update is installing.", "Das Update wird installiert."));
            Some(0)
        }
        Err(e) => {
            say(&format!("{e:#}"));
            Some(1)
        }
    }
}
