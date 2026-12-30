//! Everything around a running call: the detection monitor starts a
//! recording by the rules in the settings, the user starts and stops one by hand, the recorder's events feed the
//! pill, the card, the Live page and the icon, and a stopped call goes to the pipeline with its app, title and
//! pauses. At start, calls the app did not finish are rescued.
//!
//! The state is one entity, `Call`, held as a global: the card, the pill, the Live page and the tray all read it
//! and nothing else. Every change goes through the functions here.

use crate::app::{self, JobState, JobView, Route, Section};
use gpui_kit::*;
use noforgetti_core::detect::{self, Attention};
use noforgetti_core::i18n::{clock, t};
use noforgetti_core::{models, note};
use noforgetti_core::pipeline::{CallMeta, Event as JobEvent, JobId, Source};
use noforgetti_core::recorder::{self, Decision, Event, Options, Recording, Side, Warning};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use time::PrimitiveDateTime;

/// How long the card waits for an answer before it becomes the pill.
pub const CARD_SECONDS: u64 = 20;

/// One call being recorded.
pub struct Active {
    rec: Option<Recording>,
    pub dir: PathBuf,
    pub title: String,
    /// The title it has without the calendar, and the call window's own, if that says something.
    pub called: String,
    window: Option<String>,
    /// "Teams", "3CX"; none for a recording started by hand.
    pub app: Option<String>,
    /// The title is the app's stand-in ("Teams-Gespräch"): remembering it would silence every unnamed call.
    pub stand_in: bool,
    /// The user typed the title: the call window's own title no longer replaces it.
    pub named: bool,
    pub by_hand: bool,
    pub call_start: PrimitiveDateTime,
    /// The same moment in Unix seconds.
    began: i64,
    /// "Fragen" mode: not yet answered with Keep or Discard.
    pub asking: bool,
    /// The question was answered with Keep: nothing throws this recording away any more.
    kept: bool,
    /// While asking: the card is open (else the question sits in the pill).
    pub card: bool,
    pub paused: bool,
    /// "Don't record my microphone": only the others go into the recording.
    pub without_me: bool,
    pub receiving: bool,
    /// RMS of the microphone and of the others, 0..1.
    pub levels: (f32, f32),
    pub warnings: Vec<Warning>,
    pub write_failed: Option<String>,
    /// "Aufnahme läuft auf ‚…‘ weiter." for the Live page.
    pub notice: Option<String>,
    /// The second the clocks show.
    shown: u64,
}

impl Active {
    pub fn seconds(&self) -> u64 {
        self.rec.as_ref().map_or(0.0, |r| r.elapsed()) as u64
    }

    /// The short problem for the pill, if one is open.
    pub fn warning_text(&self) -> Option<&'static str> {
        // A recording that cannot be saved is lost; everything else can wait.
        if self.write_failed.is_some() { Some(t("Disk full?", "Festplatte voll?")) } else { self.warnings.first().map(|w| w.short()) }
    }
}

/// What the call turned into after the stop, for the Live page and the pill.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    None,
    /// The card's two seconds of "Verworfen. Nichts wurde gespeichert."
    Discarded,
    Writing { job: JobId, title: String },
    /// Too short to become a note: said on the Live page instead of a silent "no recording".
    TooShort,
    Done { note: PathBuf, title: String, seconds: f64 },
    Failed { title: String, error: String },
}

/// One line of the live preview.
#[derive(Clone, Debug)]
pub struct LiveLine {
    pub side: Side,
    pub start: f32,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LiveStatus {
    /// No worker yet: starts when the Live page is first shown.
    #[default]
    Idle,
    Loading,
    Running,
    /// The speech model is not on this computer yet.
    NoModel,
    /// The model is there but did not start; the note is written after the call all the same.
    Failed,
}

#[derive(Default)]
pub struct LiveText {
    pub status: LiveStatus,
    pub lines: Vec<LiveLine>,
    /// What the user typed under "Deine Notizen".
    pub notes: String,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

/// What belongs to a job after the stop. (The user's own notes need no carrying: the pipeline reads `notes.txt`
/// from the recording's folder, where they are saved while typing.)
struct JobInfo {
    recovered: bool,
    dir: PathBuf,
    /// "Verwerfen" was said when the call had just ended: it goes as soon as the pipeline lets go of it.
    unwanted: bool,
}

pub struct Call {
    pub active: Option<Active>,
    pub after: After,
    /// Bumped with every change of `after`, so a timer that ends a state does not end a newer one.
    after_gen: u64,
    /// Eight seconds after "Notiz fertig" the pill goes; the Live page keeps saying it. While the note is written the user
    /// can hide it.
    pub pill_dismissed: bool,
    pub live: LiveText,
    /// A request for the main window to ask "Aufnahme verwerfen?" (shortcut, menu at the icon, Live page), and about which
    /// recording: the call may end, and the next one begin, while the question is open.
    pub discard_dialog: Option<PathBuf>,
    /// The recording that question is open for.
    pub asked_about: Option<PathBuf>,
    /// "Aufnahme beenden und Noforgetti schließen?"
    pub quit_dialog: bool,
    /// Something went wrong that the icon keeps showing until the next recording or a look at the history.
    pub problem: Option<String>,
    jobs: HashMap<JobId, JobInfo>,
    monitor: Option<detect::Monitor>,
}

pub struct CallState(pub Entity<Call>);
impl Global for CallState {}

pub fn state(cx: &App) -> Entity<Call> {
    cx.global::<CallState>().0.clone()
}

/// Reads the call without keeping a borrow: `f` gets the state, nothing can be left open.
pub fn read<R>(cx: &App, f: impl FnOnce(&Call) -> R) -> R {
    f(state(cx).read(cx))
}

fn change(cx: &mut App, f: impl FnOnce(&mut Call)) {
    state(cx).update(cx, |c, cx| {
        f(c);
        cx.notify();
    });
}

fn config(cx: &App) -> noforgetti_core::config::Config {
    app::model(cx).read(cx).config.clone()
}

pub fn init(cx: &mut App) {
    let rules = config(cx).recording;
    let (tx, rx) = async_channel::unbounded();
    let monitor = detect::Monitor::start(&rules, move |e| {
        let _ = tx.send_blocking(e);
    });
    let call = cx.new(|_| Call {
        active: None,
        after: After::None,
        after_gen: 0,
        pill_dismissed: false,
        live: LiveText::default(),
        discard_dialog: None,
        asked_about: None,
        quit_dialog: false,
        problem: None,
        jobs: HashMap::new(),
        monitor: Some(monitor),
    });
    cx.set_global(CallState(call.clone()));
    crate::notify::init(cx);
    cx.spawn(async move |cx| {
        while let Ok(event) = rx.recv().await {
            cx.update(|cx| on_detect(event, cx));
        }
    })
    .detach();

    // New rules (apps switched off, start mode, remembered titles, pause) reach the monitor at once.
    let mut last = rules;
    let model = app::model(cx);
    cx.observe(&model, move |m, cx| {
        let rules = m.read(cx).config.recording.clone();
        if rules != last {
            if (&rules.microphone, &rules.playback) != (&last.microphone, &last.playback) {
                read(cx, |c| c.active.as_ref().and_then(|a| a.rec.as_ref()).map(|r| r.set_devices(&rules.microphone, &rules.playback)));
            }
            last = rules.clone();
            read(cx, |c| c.monitor.as_ref().map(|m| m.update(&rules)));
        }
        // Jobs coming and going and a paused automatic change the icon.
        crate::tray::refresh(cx);
    })
    .detach();

    // The card, the pill and the icon follow the state.
    cx.observe(&call, |_, cx| {
        crate::overlay::sync(cx);
        crate::tray::refresh(cx);
    })
    .detach();
    crate::overlay::init(cx);
    recover_unfinished(cx);
    cx.on_app_quit(|_| {
        noforgetti_core::pipeline::let_go();
        async {}
    })
    .detach();
    #[cfg(debug_assertions)]
    fake_call(cx);
}

/// For tests without a real call (debug builds only): `--fake-call Teams:Weekly sync:20` lets the detection
/// report a Teams call called "Weekly sync" two seconds after the start, and its end 20 seconds later. The rules
/// still apply as they do for a real call (start mode, remembered titles); the rest of the flow is the real one.
#[cfg(debug_assertions)]
fn fake_call(cx: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let Some(spec) = args.iter().position(|a| a == "--fake-call").and_then(|i| args.get(i + 1)) else { return };
    let mut parts = spec.splitn(3, ':');
    let (id, title, secs) = (parts.next().unwrap_or("Teams"), parts.next().unwrap_or("Weekly sync").to_string(), parts.next().and_then(|s| s.parse::<u64>().ok()));
    let Some(app) = detect::APPS.iter().find(|a| a.id == id) else { return };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(2)).await;
        let rules = cx.update(|cx| config(cx).recording);
        let ask = !matches!(rules.start_mode.as_str(), "Always") && !rules.always_titles.iter().any(|t| t.eq_ignore_ascii_case(&title));
        if rules.start_mode == "Manual" || rules.never_titles.iter().any(|t| t.eq_ignore_ascii_case(&title)) {
            return;
        }
        cx.update(|cx| on_detect(detect::Event::Started { app, browser: false, title: title.clone(), ask }, cx));
        if let Some(secs) = secs {
            cx.background_executor().timer(Duration::from_secs(secs)).await;
            cx.update(|cx| on_detect(detect::Event::Ended, cx));
        }
    })
    .detach();
}

// ---- starting -----------------------------------------------------------------------------------------

/// The icon, the menu and the shortcut: starts a recording by hand, or ends the running one.
pub fn toggle(cx: &mut App) {
    if read(cx, |c| c.active.is_some()) {
        stop(cx);
    } else {
        start_by_hand(cx);
    }
}

/// The button in the window: like `toggle`, and a new recording takes the user to the Live page.
pub fn toggle_from_window(cx: &mut App) {
    if read(cx, |c| c.active.is_some()) {
        stop(cx);
    } else {
        start_by_hand(cx);
        app::model(cx).update(cx, |m, cx| m.go(Route::Live, cx));
    }
}

/// The command line's `--start-recording`: a recording by hand, unless one is running.
pub fn start(cx: &mut App) {
    if read(cx, |c| c.active.is_none()) {
        start_by_hand(cx);
    }
}

/// A recording by hand has no call window to name it: "Gespräch 14:30" tells a day's recordings apart in the list,
/// in Obsidian and in the file names until the user or the summary gives a better title.
fn start_by_hand(cx: &mut App) {
    let now = note::local_now();
    begin(cx, format!("{} {:02}:{:02}", t("Conversation", "Gespräch"), now.hour(), now.minute()), None, false, true, false);
}

fn on_detect(event: detect::Event, cx: &mut App) {
    match event {
        detect::Event::Started { app, browser, title, ask } => {
            // A second call during a recording starts nothing, and neither does any before the first start is through:
            // the user has not yet read what the app does.
            if read(cx, |c| c.active.is_some()) {
                return;
            }
            if !app::model(cx).read(cx).config.onboarding.done {
                if cx.windows().is_empty() {
                    crate::notify::not_set_up(cx);
                }
                return;
            }
            let stand_in = title == detect::title::stand_in(app);
            let name = if browser && app.id != "Browser" { format!("{} ({})", app.short, t("browser", "Browser")) } else { app.short.to_string() };
            log::info!("the detection starts a recording ({})", app.id);
            begin(cx, title, Some(name), ask, false, stand_in);
        }
        detect::Event::TitleChanged { title } => {
            change(cx, |c| {
                if let Some(a) = c.active.as_mut() {
                    (a.called, a.window, a.stand_in) = (title.clone(), Some(title), false);
                }
            });
            retitle(cx);
        }
        // On the never list, but its name came late. What the user has kept, named or started stays theirs.
        detect::Event::Unwanted { title } => {
            if read(cx, |c| c.active.as_ref().is_some_and(|a| a.kept || a.named || a.by_hand)) {
                on_detect(detect::Event::TitleChanged { title }, cx);
            } else if read(cx, |c| c.active.is_some()) {
                log::info!("this call is never recorded, the recording is thrown away");
                discard(cx, true);
            }
        }
        detect::Event::Ended => {
            // The call is over; a recording the user started by hand is theirs to end.
            if read(cx, |c| c.active.as_ref().is_some_and(|a| !a.by_hand)) {
                log::info!("the call is over, the recording ends");
                stop(cx);
            }
        }
    }
}

/// The appointment this call belongs to names it and says who was invited; without a clear one the window's title
/// counts. What the user typed always stays.
fn retitle(cx: &mut App) {
    let appointments = app::model(cx).read(cx).appointments().to_vec();
    change(cx, |c| {
        let Some(a) = c.active.as_mut() else { return };
        let phone = detect::APPS.iter().any(|app| app.group == detect::Group::Phone && [app.id, app.name, app.short].contains(&a.app.as_deref().unwrap_or_default()));
        let found = noforgetti_core::calendar::fitting(&appointments, a.began, a.window.as_deref(), phone);
        let title = found.map_or(&a.called, |f| &f.title).clone();
        if let Some(r) = &a.rec {
            r.set_people(found.map(|f| f.people.clone()).unwrap_or_default());
            if !a.named {
                r.set_title(&title);
            }
        }
        if !a.named {
            a.title = title;
        }
    });
}

/// The appointments were read again: a running call may now have one.
pub fn name_after_appointment(cx: &mut App) {
    if read(cx, |c| c.active.is_some()) {
        retitle(cx);
    }
}

/// Starts the recorder. `ask` is "Fragen" mode: the recording runs and the card asks Keep or Discard. The devices open beside
/// the window: a Bluetooth headset takes seconds, and until it answers the pill and the page say "Starte …".
fn begin(cx: &mut App, title: String, app_name: Option<String>, ask: bool, by_hand: bool, stand_in: bool) {
    let cfg = config(cx);
    // "Ton prüfen" would go on listening beside the call.
    app::model(cx).update(cx, |m, _| m.stop_sound_check());
    let dir = new_dir();
    let mut options = Options::from_config(&cfg.recording);
    options.title = title.clone();
    options.app = app_name.clone();
    options.decision = if ask { Decision::Pending } else { Decision::Kept };
    // Presenting or a full-screen app: no card, the question goes straight into the pill.
    let card = ask && detect::attention() != Attention::Presenting;
    change(cx, |c| {
        c.problem = None;
        c.after = After::None;
        c.after_gen += 1;
        c.live = LiveText::default();
        c.active = Some(Active {
            rec: None,
            dir: dir.clone(),
            window: (!by_hand && !stand_in).then(|| title.clone()),
            called: title.clone(),
            title,
            began: unix_now() as i64,
            app: app_name,
            stand_in,
            named: false,
            by_hand,
            call_start: note::local_now(),
            asking: ask,
            kept: false,
            card,
            paused: false,
            without_me: false,
            receiving: false,
            levels: (0.0, 0.0),
            warnings: Vec::new(),
            write_failed: None,
            notice: None,
            shown: 0,
        });
        if by_hand && let Some(m) = &c.monitor {
            m.recording_by_hand(true);
        }
    });
    let opening = {
        let dir = dir.clone();
        cx.background_executor().spawn(async move { Recording::start_with(&dir, options) })
    };
    cx.spawn(async move |cx| {
        let started = opening.await;
        cx.update(|cx| match started {
            Ok(rec) => take_over(cx, &dir, rec),
            Err(e) => did_not_start(cx, &dir, &e),
        });
    })
    .detach();
}

/// The devices are open: the call goes on with this recorder, and hears what the user has said to it meanwhile.
fn take_over(cx: &mut App, dir: &std::path::Path, rec: Recording) {
    let mut rec = Some(rec);
    let chosen = config(cx).recording;
    change(cx, |c| {
        let Some(a) = c.active.as_mut().filter(|a| a.dir == dir) else { return };
        if let Some(rec) = &rec
            && a.kept
        {
            rec.set_decision(Decision::Kept);
        }
        if let Some(rec) = &rec
            && a.named
        {
            rec.set_title(&a.title);
        }
        if let Some(rec) = &rec {
            rec.set_devices(&chosen.microphone, &chosen.playback);
            if a.paused {
                rec.pause();
            }
            if a.without_me {
                rec.record_microphone(false);
            }
        }
        a.rec = rec.take();
    });
    // Stopped or thrown away before it began.
    if let Some(unwanted) = rec {
        if let Err(e) = unwanted.discard() {
            log::warn!("a recording that was stopped at once: {e:#}");
        }
        return;
    }
    pump(cx);
    retitle(cx);
    app::model(cx).update(cx, |m, cx| m.freshen_calendar(cx));
    work_ahead(cx);
}

fn did_not_start(cx: &mut App, dir: &std::path::Path, e: &anyhow::Error) {
    log::warn!("recording did not start: {e:#}");
    if !read(cx, |c| c.active.as_ref().is_some_and(|a| a.dir == dir)) {
        return;
    }
    let text = format!("{} {e}", t("The recording could not start.", "Die Aufnahme ließ sich nicht starten."));
    change(cx, |c| {
        c.active = None;
        c.problem = Some(text.clone());
        if let Some(m) = &c.monitor {
            m.recording_by_hand(false);
        }
    });
    say(cx, app::Tone::Error, text.clone());
    crate::notify::system(cx, "nf:settings:recording", t("Recording failed", "Aufnahme fehlgeschlagen"), &text);
}

/// A short message in the window.
fn say(cx: &mut App, tone: app::Tone, text: String) {
    app::model(cx).update(cx, |m, cx| {
        m.say(tone, text);
        cx.notify();
    });
}

/// The user has read what went wrong; the icon goes back to normal.
pub fn problem_read(cx: &mut App) {
    change(cx, |c| c.problem = None);
}

fn new_dir() -> PathBuf {
    let root = noforgetti_core::paths::recordings_dir();
    let secs = unix_now();
    let mut dir = root.join(secs.to_string());
    let mut n = 1;
    while dir.exists() {
        dir = root.join(format!("{secs}-{n}"));
        n += 1;
    }
    dir
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A moment in Unix seconds on this computer's clock.
fn local_from_unix(secs: u64) -> PrimitiveDateTime {
    note::local_at(secs as i64)
}

// ---- while recording ----------------------------------------------------------------------------------

/// Every 100 ms: the recorder's events into the state. Ends with the recording.
fn pump(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            if !cx.update(tick) {
                break;
            }
        }
    })
    .detach();
}

enum Follow {
    MaxLength,
    WriteFailed(String),
    DeviceSwitched(String),
    /// Nobody has spoken for a long time, or the recording has been paused for as long.
    Reminder(Warning),
    /// The recorder thread is gone without being asked to stop.
    Ended,
}

/// One pass over the events; false when nothing records any more. The views hear of what they show, the levels aside: the
/// Live page looks at those by itself.
fn tick(cx: &mut App) -> bool {
    let mut follow = Vec::new();
    let mut alive = true;
    state(cx).update(cx, |c, cx| {
        let Some(a) = &mut c.active else {
            alive = false;
            return;
        };
        // Another call is starting by now, and has a pump of its own.
        let Some(rec) = &a.rec else {
            alive = false;
            return;
        };
        let before = (a.paused, a.receiving, a.shown);
        a.paused = rec.is_paused();
        a.receiving = rec.is_receiving();
        a.shown = rec.elapsed() as u64;
        let mut news = false;
        while let Ok(event) = rec.events.try_recv() {
            news |= !matches!(event, Event::Levels { .. });
            match event {
                Event::Receiving => a.receiving = true,
                Event::Levels { mic, system } => a.levels = (mic, system),
                Event::Warning(w) => {
                    if !a.warnings.contains(&w) {
                        log::info!("recording problem: {w:?}");
                        // Whether it goes on at all comes before which side is silent.
                        let first = matches!(w, Warning::Still | Warning::Paused);
                        a.warnings.insert(if first { 0 } else { a.warnings.len() }, w);
                        if first {
                            follow.push(Follow::Reminder(w));
                        }
                    }
                }
                Event::WarningEnded(w) => a.warnings.retain(|x| *x != w),
                Event::DeviceSwitched { name, .. } => {
                    let text = recorder::switched_text(&name);
                    a.notice = Some(text.clone());
                    follow.push(Follow::DeviceSwitched(text));
                }
                Event::MaxLength => follow.push(Follow::MaxLength),
                Event::WriteFailed(e) => {
                    a.write_failed = Some(e.clone());
                    follow.push(Follow::WriteFailed(e));
                }
            }
        }
        // A recorder that died must not leave the pill saying it records: stop hands over or rescues what is on disk.
        if rec.has_ended() && !follow.iter().any(|f| matches!(f, Follow::MaxLength)) {
            log::warn!("the recorder ended by itself");
            follow.push(Follow::Ended);
        }
        if news || before != (a.paused, a.receiving, a.shown) {
            cx.notify();
        }
    });
    for f in follow {
        match f {
            Follow::DeviceSwitched(text) => {
                // "Aufnahme läuft auf ‚Laptop-Mikrofon‘ weiter." as a short message in the window.
                say(cx, app::Tone::Info, text);
                // The Live page says it; the notice goes after a while so it never looks permanent.
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(Duration::from_secs(8)).await;
                    cx.update(|cx| {
                        change(cx, |c| {
                            if let Some(a) = c.active.as_mut() {
                                a.notice = None;
                            }
                        })
                    });
                })
                .detach();
            }
            Follow::Reminder(w) => {
                let title = if w == Warning::Paused { t("Recording still paused", "Aufnahme noch pausiert") } else { t("Still recording", "Die Aufnahme läuft noch") };
                crate::notify::system(cx, "nf:live", title, w.text());
            }
            Follow::Ended => {
                stop(cx);
                alive = false;
            }
            Follow::MaxLength => {
                let hours = config(cx).recording.max_hours;
                crate::notify::system(
                    cx,
                    "nf:history",
                    t("Recording ended", "Aufnahme beendet"),
                    &t("The recording stopped by itself after {} hours.", "Die Aufnahme wurde nach {} Stunden von selbst beendet.").replace("{}", &format!("{hours}")),
                );
                stop(cx);
                alive = false;
            }
            Follow::WriteFailed(e) => {
                let text = format!("{} {e}", t("The recording cannot be saved. Is the disk full? Then free some space.", "Die Aufnahme lässt sich nicht speichern. Ist die Festplatte voll? Dann schaff etwas Platz."));
                change(cx, |c| c.problem = Some(text.clone()));
                say(cx, app::Tone::Error, text.clone());
                crate::notify::system(cx, "nf:live", t("Recording problem", "Problem bei der Aufnahme"), &text);
            }
        }
    }
    alive
}

pub fn pause_or_resume(cx: &mut App) {
    change(cx, |c| {
        let Some(a) = &mut c.active else { return };
        a.paused = !a.paused;
        a.levels = (0.0, 0.0);
        // While the devices open there is no recorder yet: `take_over` tells it.
        match &a.rec {
            Some(r) if a.paused => r.pause(),
            Some(r) => r.resume(),
            None => {}
        }
    });
}

/// Leaves the user's own microphone out of the recording, or takes it in again.
pub fn microphone_off_or_on(cx: &mut App) {
    change(cx, |c| {
        let Some(a) = &mut c.active else { return };
        a.without_me = !a.without_me;
        a.levels.0 = 0.0;
        if let Some(rec) = &a.rec {
            rec.record_microphone(!a.without_me);
        }
    });
}

/// What switches it, as it is now.
pub fn microphone_label(without_me: bool) -> &'static str {
    if without_me { t("Record my microphone again", "Mein Mikrofon wieder aufnehmen") } else { t("Don't record my microphone", "Mein Mikrofon nicht aufnehmen") }
}

/// What the user typed as the title. Leaving the field untouched changes nothing; an emptied field keeps the last title.
pub fn set_title(cx: &mut App, title: &str) {
    let title = title.trim().to_string();
    if read(cx, |c| c.active.as_ref().is_none_or(|a| a.title == title)) {
        return;
    }
    change(cx, |c| {
        if let Some(a) = &mut c.active {
            a.named = true;
            if title.is_empty() {
                return;
            }
            if let Some(r) = &a.rec {
                r.set_title(&title);
            }
            a.title = title;
        }
    });
}

/// "Behalten" on the card or in the pill. With `remember`, the call is recorded without asking from now on.
pub fn keep(cx: &mut App, remember: bool) {
    let title = read(cx, |c| c.active.as_ref().map(|a| a.called.clone()));
    change(cx, |c| {
        if let Some(a) = &mut c.active {
            a.asking = false;
            a.kept = true;
            a.card = false;
            if let Some(r) = &a.rec {
                r.set_decision(Decision::Kept);
            }
        }
    });
    if let (true, Some(title)) = (remember, title) {
        remember_title(cx, title, true);
    }
}

/// The card's "Verwerfen": stops, deletes everything and says so for two seconds. With `remember`, the call
/// is never recorded again.
pub fn discard_from_card(cx: &mut App, remember: bool) {
    let title = read(cx, |c| c.active.as_ref().map(|a| a.called.clone()));
    discard(cx, true);
    if let (true, Some(title)) = (remember, title) {
        remember_title(cx, title, false);
    }
}

/// "Verwerfen" on the pill. In the first minute that is the answer to the question; later there is a conversation to lose,
/// and the window asks once more, as everywhere else.
pub fn discard_from_pill(cx: &mut App) {
    if read(cx, |c| c.active.as_ref().is_some_and(|a| a.seconds() < 60)) {
        discard_from_card(cx, false);
    } else {
        request_discard(cx);
    }
}

fn remember_title(cx: &mut App, title: String, always: bool) {
    app::model(cx).update(cx, |m, cx| {
        m.set(cx, |c| {
            let (add, drop) = if always { (&mut c.recording.always_titles, &mut c.recording.never_titles) } else { (&mut c.recording.never_titles, &mut c.recording.always_titles) };
            drop.retain(|x| !x.eq_ignore_ascii_case(&title));
            if !add.iter().any(|x| x.eq_ignore_ascii_case(&title)) {
                add.push(title.clone());
            }
        })
    });
}

/// The card shrinks into the pill without an answer: the question stays open there.
pub fn shrink_card(cx: &mut App) {
    change(cx, |c| {
        if let Some(a) = &mut c.active {
            a.card = false;
        }
    });
}

/// Asks "Aufnahme verwerfen?" in the main window (it comes forward and takes the focus).
pub fn request_discard(cx: &mut App) {
    let Some(dir) = read(cx, |c| c.active.as_ref().map(|a| a.dir.clone())) else { return };
    change(cx, |c| c.discard_dialog = Some(dir));
    crate::open_main(cx);
}

/// "Verwerfen" in that question. The recording it was asked about goes, and never the one of the next call: when it is
/// over by now, what is becoming its note goes.
pub fn discard_asked(cx: &mut App, dir: &std::path::Path) {
    if read(cx, |c| c.active.as_ref().is_some_and(|a| a.dir == dir)) {
        return discard(cx, false);
    }
    let Some(id) = read(cx, |c| c.jobs.iter().find(|(_, job)| job.dir == dir).map(|(id, _)| *id)) else { return already_a_note(cx) };
    let over = app::model(cx).read(cx).jobs.iter().any(|j| j.id == id && j.state.over());
    change(cx, |c| {
        if let Some(job) = c.jobs.get_mut(&id) {
            job.unwanted = true;
        }
    });
    if over {
        app::model(cx).update(cx, |m, cx| m.discard_job(id, cx));
    } else {
        app::model(cx).update(cx, |m, cx| m.cancel_job(id, cx));
    }
}

fn already_a_note(cx: &mut App) {
    let text = t("The conversation has become a note by now. You can delete it in the list.", "Aus dem Gespräch ist inzwischen eine Notiz geworden. Löschen kannst du sie in der Liste.");
    say(cx, app::Tone::Info, text.to_string());
}

/// Stops and deletes everything recorded so far.
pub fn discard(cx: &mut App, said: bool) {
    let rec = state(cx).update(cx, |c, cx| {
        let rec = c.active.take().and_then(|mut a| a.rec.take());
        stop_live(c);
        c.live = LiveText::default();
        c.discard_dialog = None;
        if let Some(m) = &c.monitor {
            m.recording_by_hand(false);
        }
        cx.notify();
        rec
    });
    let Some(rec) = rec else { return };
    noforgetti_core::speakers::forget_ahead();
    if let Err(e) = rec.discard() {
        log::warn!("discarding the recording: {e:#}");
    }
    if said {
        set_after(cx, After::Discarded);
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            cx.update(|cx| clear_after(cx, |a| *a == After::Discarded));
        })
        .detach();
    } else {
        set_after(cx, After::None);
    }
}

/// "Ausblenden" on the pill while the note is written. What comes after that is shown again.
pub fn dismiss_pill(cx: &mut App) {
    change(cx, |c| c.pill_dismissed = true);
}

fn set_after(cx: &mut App, after: After) {
    change(cx, |c| {
        c.after = after;
        c.after_gen += 1;
        c.pill_dismissed = false;
    });
}

/// Ends a post-recording state once it has been shown long enough.
fn clear_after(cx: &mut App, is: impl FnOnce(&After) -> bool) {
    change(cx, |c| {
        if is(&c.after) {
            c.after = After::None;
            c.after_gen += 1;
        }
    });
}

// ---- stopping -----------------------------------------------------------------------------------------

/// Ends the recording and hands both tracks to the pipeline.
pub fn stop(cx: &mut App) {
    let taken = state(cx).update(cx, |c, cx| {
        let a = c.active.take();
        if let Some(m) = &c.monitor {
            m.recording_by_hand(false);
        }
        stop_live(c);
        cx.notify();
        a
    });
    let Some(mut a) = taken else { return };
    let Some(rec) = a.rec.take() else { return };
    let title = if a.title.trim().is_empty() { t("Conversation", "Gespräch").to_string() } else { a.title.clone() };
    // What a recorder that broke has written is there all the same.
    let tracks = rec.stop().or_else(|e| {
        log::warn!("recording did not finish cleanly: {e:#}");
        recorder::recover(&a.dir).map_err(|_| e)
    });
    match tracks {
        Ok(tracks) => {
            // The end from the start and what was recorded, not from the clock: a call across the autumn clock
            // change would otherwise last minus an hour and be thrown away as too short.
            let paused: u64 = tracks.pauses.iter().map(|p| p.to.unwrap_or_else(unix_now).saturating_sub(p.from)).sum();
            let end = a.call_start + time::Duration::seconds_f64(tracks.duration.max(1.0) + paused as f64);
            let meta = CallMeta {
                title: title.clone(),
                app: a.app.clone(),
                call_start: a.call_start,
                start: a.call_start,
                end,
                recovered: false,
                pauses: tracks.pauses.iter().map(|p| (local_from_unix(p.from), local_from_unix(p.to.unwrap_or_else(unix_now)))).collect(),
            };
            enqueue(cx, a.dir.clone(), meta, false);
        }
        Err(e) => {
            // The files stay as they are; the next start tries again.
            let error = format!("{e:#}");
            set_after(cx, After::Failed { title, error: error.clone() });
            crate::notify::system(cx, "nf:history", t("Recording problem", "Problem bei der Aufnahme"), &error);
        }
    }
}

/// `rescued`: found at start-up, not a call that just ended, so the pill and the Live page have nothing to say.
fn enqueue(cx: &mut App, dir: PathBuf, meta: CallMeta, rescued: bool) {
    let title = meta.title.clone();
    let recovered = meta.recovered;
    let id = app::model(cx).update(cx, |m, cx| {
        let id = m.pipeline.enqueue(Source::Call { dir: dir.clone(), meta });
        // The line is in the history at once, before the worker starts.
        if !m.jobs.iter().any(|j| j.id == id) {
            m.jobs.insert(0, JobView::new(id, title.clone(), JobState::Waiting));
        }
        cx.notify();
        id
    });
    change(cx, |c| {
        c.jobs.insert(id, JobInfo { recovered, dir, unwanted: false });
    });
    if !rescued {
        set_after(cx, After::Writing { job: id, title });
    }
}

/// Said once, when the speech model has turned out to be too much for this computer.
fn suggest_a_quicker_model(cx: &mut App) {
    let Some(slow) = noforgetti_core::pace::news().and_then(|id| models::get(&id)) else { return };
    app::model(cx).update(cx, |m, cx| {
        let best = models::recommended_here(&m.config.general.language).0;
        if best.id != slow.id && m.config.transcription.model == slow.id && !m.policy.locked("transcription.model") {
            m.say(app::Tone::Info, t("{slow} takes long on this computer. {best} is quicker, you can choose it under Settings → Transcription.", "{slow} braucht auf diesem Rechner lange. {best} ist schneller, wählen kannst du es unter Einstellungen → Transkription.")
                .replace("{slow}", slow.name).replace("{best}", best.name));
            cx.notify();
        }
    });
}

/// The pipeline's events: a note that is written ends the call's story (pill, Live page, notification).
pub fn on_job(event: JobEvent, cx: &mut App) {
    match event {
        JobEvent::Done { id, note: path, title, seconds } => {
            suggest_a_quicker_model(cx);
            let info = state(cx).update(cx, |c, _| c.jobs.remove(&id));
            // No entry: a file. Whoever looks at the window sees it there; for several files the last one says it.
            let Some(info) = info else {
                if cx.active_window().is_none() && app::model(cx).read(cx).jobs.iter().all(|j| j.state.over()) {
                    crate::notify::note_ready(cx, &path, &title, seconds);
                }
                return;
            };
            app::model(cx).update(cx, |m, cx| m.refresh_history(cx));
            if info.unwanted {
                already_a_note(cx);
            }
            if info.recovered {
                return;
            }
            let was_ours = read(cx, |c| matches!(&c.after, After::Writing { job, .. } if *job == id));
            if was_ours {
                set_after(cx, After::Done { note: path.clone(), title: title.clone(), seconds });
                // Whoever waits on the Live page for the note gets it at once, not a card that says it is ready.
                let note = path.clone();
                app::model(cx).update(cx, |m, cx| {
                    if matches!(m.route, app::Route::Live) {
                        m.open_note(note, app::Route::History, cx);
                    }
                });
                let gen_ = read(cx, |c| c.after_gen);
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(Duration::from_secs(8)).await;
                    cx.update(|cx| change(cx, |c| c.pill_dismissed |= c.after_gen == gen_));
                })
                .detach();
            }
            // Without the pill (switched off, or someone else's call) the note arrives as a system message.
            let pill_shows_it = was_ours && config(cx).recording.show_pill;
            if !pill_shows_it {
                crate::notify::note_ready(cx, &path, &title, seconds);
            }
        }
        JobEvent::Failed { id, error } => {
            // The entry stays: „Erneut versuchen“ goes on with the same story (`job_retried`).
            let known = state(cx).update(cx, |c, _| c.jobs.contains_key(&id));
            if !known && cx.active_window().is_none() {
                crate::notify::system(cx, "nf:history", t("File not transcribed", "Datei nicht transkribiert"), &error);
            }
            if known {
                change(cx, |c| {
                    if matches!(&c.after, After::Writing { job, .. } if *job == id) {
                        c.after = After::Failed { title: String::new(), error: error.clone() };
                        c.after_gen += 1;
                    }
                });
                crate::notify::system(
                    cx,
                    "nf:history",
                    t("No note yet", "Noch keine Notiz"),
                    &format!("{error} {}", t("Your recording is still there. Open Noforgetti and press “Try again”.", "Die Aufnahme ist noch da. Öffne Noforgetti und drück „Erneut versuchen“.")),
                );
            }
        }
        // The user did that, so nobody needs to be told.
        JobEvent::Cancelled { id, .. } => {
            if read(cx, |c| matches!(&c.after, After::Writing { job, .. } if *job == id)) {
                set_after(cx, After::None);
            }
            if read(cx, |c| c.jobs.get(&id).is_some_and(|job| job.unwanted)) {
                app::model(cx).update(cx, |m, cx| m.discard_job(id, cx));
            }
        }
        JobEvent::Summarised { note, title, .. } => crate::notify::summary_ready(cx, &note, &title),
        JobEvent::Discarded { id } => {
            // Shorter than the minimum: nothing is kept, and the Live page says why instead of going quiet.
            state(cx).update(cx, |c, _| c.jobs.remove(&id));
            if read(cx, |c| matches!(&c.after, After::Writing { job, .. } if *job == id)) {
                set_after(cx, After::TooShort);
            }
        }
        _ => {}
    }
}

/// A failed job went into the queue again under a new id: its story (rescued or not) goes with it.
pub fn job_retried(old: JobId, new: JobId, cx: &mut App) {
    change(cx, |c| {
        if let Some(info) = c.jobs.remove(&old) {
            c.jobs.insert(new, info);
        }
    });
}

// ---- leaving the app and the start-up rescue -----------------------------------------------------------

/// Whether quitting now loses work: a file, a repeated transcript or a summary that is not done. (A call's recording is
/// taken up again at the next start.)
pub fn unfinished_work(cx: &App) -> bool {
    let m = app::model(cx).read(cx);
    m.note_work.iter().any(|(_, work)| work.strong_count() > 0) || read(cx, |c| m.jobs.iter().any(|j| !j.state.over() && !c.jobs.contains_key(&j.id)))
}

/// "Beenden" in the menu at the icon: while recording or with work that would be lost, a dialog asks first.
pub fn request_quit(cx: &mut App) {
    if read(cx, |c| c.active.is_some()) || unfinished_work(cx) {
        change(cx, |c| c.quit_dialog = true);
        crate::open_main(cx);
    } else {
        cx.quit();
    }
}

/// Quits with a recording running without losing it: the recording is finished properly but not transcribed, so the
/// next start makes its note like any other that waits (not as one rescued from a crash).
pub fn quit_now(cx: &mut App) {
    let rec = state(cx).update(cx, |c, _| c.active.take().and_then(|mut a| a.rec.take()));
    if let Some(rec) = rec
        && let Err(e) = rec.stop()
    {
        log::warn!("the recording was not finished before quitting; the next start rescues it: {e:#}");
    }
    cx.quit();
}

/// Where sound checks record their few seconds. One place of our own, so that clearing up after one that was cut off
/// needs no search through a temporary folder with tens of thousands of files.
fn sound_checks() -> PathBuf {
    noforgetti_core::paths::data_dir().join("sound-check")
}

/// A folder for one sound check: the one before may still be closing its devices, and deletes its own.
pub fn sound_check_dir() -> PathBuf {
    static CHECKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    sound_checks().join(CHECKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string())
}

/// Every recording that has no note yet becomes one: calls the app did not finish (crash, power loss, quit while
/// recording), and finished calls whose transcription failed or was cut off by the app ending, or whose notes
/// folder could not be reached. Nothing a person recorded stays in the recordings folder without a note.
fn recover_unfinished(cx: &mut App) {
    // A sound check that the app did not live to finish leaves its few seconds behind.
    let _ = std::fs::remove_dir_all(sound_checks());
    crate::player::clear_copies();
    // What is there now: a call that begins while they are read is not among them.
    let folders = recorder::folders(&noforgetti_core::paths::recordings_dir());
    let rescue = cx.background_executor().spawn(async move {
        let rescued = |u: recorder::Unfinished| match recorder::recover(&u.dir) {
            Ok(tracks) => Some((u, tracks)),
            Err(e) => {
                log::warn!("a recording could not be rescued: {e:#}");
                None
            }
        };
        recorder::find_waiting(folders).into_iter().filter_map(rescued).collect::<Vec<_>>()
    });
    cx.spawn(async move |cx| {
        let waiting = rescue.await;
        cx.update(|cx| write_up(waiting, cx));
    })
    .detach();
}

fn write_up(waiting: Vec<(recorder::Unfinished, recorder::Tracks)>, cx: &mut App) {
    let mut titles = Vec::new();
    for (u, tracks) in waiting {
        let s = &u.session;
        let crashed = s.state == recorder::State::Recording;
        let paused: u64 = tracks.pauses.iter().map(|p| p.to.unwrap_or(p.from).saturating_sub(p.from)).sum();
        let title = if s.title.trim().is_empty() { t("Conversation", "Gespräch").to_string() } else { s.title.clone() };
        let start = local_from_unix(s.started);
        let meta = CallMeta {
            title: title.clone(),
            app: s.app.clone(),
            call_start: start,
            start,
            end: start + time::Duration::seconds_f64(tracks.duration.max(1.0) + paused as f64),
            recovered: crashed,
            pauses: tracks.pauses.iter().map(|p| (local_from_unix(p.from), local_from_unix(p.to.unwrap_or(p.from)))).collect(),
        };
        // Three times the app ended while it was transcribed: it waits in the history until the user tries again.
        if s.tries >= 3 {
            log::warn!("the app ended {} times while a recording was transcribed; it waits in {}", s.tries, u.dir.display());
            let error = t(
                "Noforgetti was closed several times while working on it. Your recording is still there: press “Try again”.",
                "Noforgetti wurde dabei mehrmals beendet. Die Aufnahme ist noch da: Drück „Erneut versuchen“.",
            ).to_string();
            let source = Source::Call { dir: u.dir.clone(), meta };
            let id = app::model(cx).update(cx, |m, cx| {
                let id = m.pipeline.set_aside(source);
                m.jobs.insert(0, JobView::new(id, title, JobState::Failed(error)));
                cx.notify();
                id
            });
            change(cx, |c| {
                c.jobs.insert(id, JobInfo { recovered: crashed, dir: u.dir.clone(), unwanted: false });
            });
            continue;
        }
        log::info!("a recording without a note is transcribed now (crashed: {crashed})");
        enqueue(cx, u.dir.clone(), meta, true);
        titles.push(title);
    }
    if !titles.is_empty() {
        crate::notify::recovered(cx, &titles);
    }
}

// ---- live preview --------------------------------------------------------------------------------------

fn stop_live(c: &mut Call) {
    if let Some(stop) = c.live.stop.take() {
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Transcribes the running call while it goes on: for the Live page as soon as someone looks, and without anyone looking
/// where the computer has power to spare, so that the note is there soon after hanging up (`noforgetti_core::ahead`).
pub fn start_live(cx: &mut App) {
    let Some((dir, running)) = read(cx, |c| c.active.as_ref().map(|a| (a.dir.clone(), c.live.status != LiveStatus::Idle))) else { return };
    if running {
        return;
    }
    let settings = noforgetti_core::pipeline::call_settings(&dir, &config(cx)).0;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    change(cx, |c| {
        c.live.status = LiveStatus::Loading;
        c.live.stop = Some(stop.clone());
    });
    let (tx, rx) = async_channel::unbounded::<LiveMsg>();
    let this = stop.clone();
    std::thread::Builder::new()
        .name("live-transcript".into())
        .spawn(move || live_worker(dir, settings, stop, tx))
        .ok();
    cx.spawn(async move |cx| {
        while let Ok(msg) = rx.recv().await {
            cx.update(|cx| {
                change(cx, |c| match msg {
                    // Still busy with a passage of the call before: it is not part of this one.
                    _ if !c.live.stop.as_ref().is_some_and(|s| std::sync::Arc::ptr_eq(s, &this)) => {}
                    LiveMsg::Status(s) => c.live.status = s,
                    LiveMsg::Line(side, s) => {
                        let at = c.live.lines.iter().position(|l| l.start > s.start).unwrap_or(c.live.lines.len());
                        c.live.lines.insert(at, LiveLine { side, start: s.start, text: s.text });
                    }
                })
            });
        }
    })
    .detach();
}

/// A call that lasts longer than half a minute is transcribed while it runs, where nobody notices.
fn work_ahead(cx: &mut App) {
    let Some(dir) = read(cx, |c| c.active.as_ref().map(|a| a.dir.clone())) else { return };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(30)).await;
        cx.update(|cx| {
            if read(cx, |c| c.active.as_ref().is_some_and(|a| a.dir == dir)) && noforgetti_core::ahead::worthwhile(&config(cx).transcription) {
                start_live(cx);
            }
        });
    })
    .detach();
}

enum LiveMsg {
    Status(LiveStatus),
    Line(Side, noforgetti_core::transcribe::Segment),
}

/// Transcribes the running recording a few seconds behind the speaker.
fn live_worker(dir: PathBuf, settings: noforgetti_core::config::Transcription, stop: std::sync::Arc<std::sync::atomic::AtomicBool>, tx: async_channel::Sender<LiveMsg>) {
    use noforgetti_core::{ahead, models, transcribe};
    let model = models::selected(&settings.model);
    if !models::missing(model, false).is_empty() {
        let _ = tx.send_blocking(LiveMsg::Status(LiveStatus::NoModel));
        return;
    }
    let _preview = ahead::Preview::of(&dir);
    if settings.separate_speakers && noforgetti_core::speakers::installed() && ahead::worthwhile(&settings) {
        let (dir, stop) = (dir.clone(), stop.clone());
        std::thread::Builder::new().name("voices-ahead".into()).spawn(move || ahead::voices(&dir, &stop)).ok();
    }
    let followed = transcribe::Transcriber::for_preview(model, &settings).and_then(|transcriber| {
        let transcriber = transcriber.with_ahead(&dir);
        let _ = tx.send_blocking(LiveMsg::Status(LiveStatus::Running));
        ahead::follow(&dir, &transcriber, &stop, &mut |mine, segment| {
            let _ = tx.send_blocking(LiveMsg::Line(if mine { Side::Mic } else { Side::System }, segment));
        })
    });
    if let Err(e) = followed {
        log::warn!("live transcription unavailable: {e:#}");
        let _ = tx.send_blocking(LiveMsg::Status(LiveStatus::Failed));
    }
}

/// "Wird beim Tippen gespeichert": the notes also go to a file next to the audio, so a crash keeps them.
pub fn set_notes(cx: &mut App, text: &str) {
    change(cx, |c| {
        c.live.notes = text.to_string();
        if let Some(a) = &c.active {
            // Beside it first: on a full disk what was typed before stays.
            let (file, fresh) = (a.dir.join("notes.txt"), a.dir.join("notes.tmp"));
            if let Err(e) = std::fs::write(&fresh, text).and_then(|()| std::fs::rename(&fresh, &file)) {
                log::warn!("the typed notes were not saved: {e}");
            }
        }
    });
}

/// The page of the system's settings where the microphone is allowed.
pub fn open_mic_settings(cx: &mut App) {
    cx.open_url(if cfg!(windows) { "ms-settings:privacy-microphone" } else { "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone" });
}

/// The page of macOS' settings where apps may hear what others play.
pub fn open_system_audio_settings(cx: &mut App) {
    cx.open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture");
}

/// Where "Gerät wählen" goes.
pub fn choose_device(cx: &mut App) {
    app::model(cx).update(cx, |m, cx| m.open_settings(Section::Recording, cx));
}

/// What the button for recording says: "Record", "Live · 3:07" or "Paused · 3:07", so that a forgotten pause is seen on
/// every page.
pub fn button_label(cx: &App) -> String {
    let word = if read(cx, |c| c.active.as_ref().is_some_and(|a| a.paused)) { t("Paused", "Pausiert") } else { "Live" };
    clock_text(cx).map_or_else(|| t("Record", "Aufnehmen").to_string(), |clock| format!("{word} · {clock}"))
}

/// "3:07" of the running call, `None` without one.
pub fn clock_text(cx: &App) -> Option<String> {
    read(cx, |c| c.active.as_ref().map(|a| clock(a.seconds())))
}
