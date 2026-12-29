//! Turns "who uses the microphone" into call events: a call starts after two hits in a row and ends after six
//! misses in a row (2 s apart), so a short gap in the audio neither ends a call nor does a voice message
//! start one. While the call app still plays voices the call goes on, even without the microphone. The next call right
//! after one, in the same app or in another, gets its own recording. The decision logic (`Detector`) is plain data in,
//! events out, and is tested on every system; `Monitor` runs it on its own thread against the platform probe.

use super::apps::{self, App, Group};
use super::{platform, title};
use crate::config::Recording;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const POLL: Duration = Duration::from_secs(2);

/// While no program that makes calls is on the microphone, the system tells when one opens it, and only this often a look
/// is taken all the same, for the rare program it does not tell about. The app waits like this nearly all day.
const POLL_WAITING: Duration = Duration::from_secs(10);
/// The look after the system told: by then the microphone is surely open.
const AFTER_CHANGE: Duration = Duration::from_secs(1);
const START_AFTER_HITS: u32 = 2;

/// A voice message or dictation is over sooner than this (a minute and a half); a call whose playback nobody finds is
/// recorded from then on.
const SURELY_A_CALL: u32 = 45;

/// A browser that never says when it is in a call: microphone and playback together for this many looks (ten seconds).
const START_AFTER_HITS_UNSURE: u32 = 5;

const STOP_AFTER_MISSES: u32 = 6;

/// Some apps let go of the microphone while the user is muted. An app heard this many times without it is still in the
/// call (the tone after hanging up is over sooner), and then a pause between two speakers may last longer.
const LISTENING_AFTER: u32 = 3;
const STOP_AFTER_MISSES_LISTENING: u32 = 30;

/// Five minutes of sound without the microphone and without the call's window: that is a video, not a call.
const NO_CALL_AFTER: u32 = 150;

/// This many seconds without a look the computer slept: no call lasts through that, and whoever is in one again after
/// it is in the next.
const SLEPT: u64 = 300;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A call began and should be recorded now, from its first second. `ask`: show the card with Keep and
    /// Discard (mode "Ask"); otherwise record without asking (mode "Always", or the title is on the always
    /// list). Calls that must not be recorded (mode "Manual", the never list, paused) are not reported at all.
    Started { app: &'static App, browser: bool, title: String, ask: bool },
    /// The call's real title turned up after it started with a stand-in like "Teams meeting".
    TitleChanged { title: String },
    /// The real title that turned up is on the never list: this call should not have been recorded.
    Unwanted { title: String },
    /// The call reported by `Started` is over.
    Ended,
}

/// Watches for calls on its own thread until dropped.
pub struct Monitor {
    tx: Option<Sender<Msg>>,
    thread: Option<JoinHandle<()>>,
}

enum Msg {
    Rules(Recording),
    ByHand(bool),
    /// A program began or ended using the microphone.
    Microphone,
    Stop,
}

impl Monitor {
    /// Starts watching with these settings. `events` is called on the monitor's thread.
    pub fn start(rules: &Recording, mut events: impl FnMut(Event) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut rules = rules.clone();
        let told = tx.clone();
        let thread = std::thread::Builder::new()
            .name("call-monitor".into())
            .spawn(move || {
                // Created here: the probe's COM objects belong to this thread.
                let mut probe = platform::Probe::new();
                let mut watched = probe.watch(move || drop(told.send(Msg::Microphone)));
                let mut detector = Detector::default();
                // Some versions of Windows 11 no longer note who opens the microphone. A call that was found without
                // having been told of would have been found up to ten seconds late, so from then on it is looked for. One
                // that runs already at the first look says nothing about that.
                let (mut told_of_it, mut tells) = (true, true);
                let mut next = Instant::now() + POLL;
                log::info!("call monitor started");
                loop {
                    match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                        Ok(Msg::Rules(new)) => rules = new,
                        Ok(Msg::ByHand(on)) => detector.by_hand(on),
                        Ok(Msg::Microphone) => {
                            watched = probe.watch_on();
                            told_of_it = true;
                            next = next.min(Instant::now() + AFTER_CHANGE);
                        }
                        Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {
                            let waited = detector.waits();
                            let event = detector.poll(&rules, unix_now(), &mut probe, platform::window_titles);
                            if tells && watched && waited && !detector.waits() && !std::mem::take(&mut told_of_it) {
                                log::info!("the system did not tell that a program opened the microphone; looking every two seconds from now on");
                                tells = false;
                            }
                            next = Instant::now() + if watched && tells && detector.waits() { POLL_WAITING } else { POLL };
                            if let Some(event) = event {
                                events(event);
                            }
                        }
                    }
                }
            })
            .expect("start the call monitor thread");
        Self { tx: Some(tx), thread: Some(thread) }
    }

    /// New settings (apps switched off, start mode, remembered titles, pause) apply from the next poll.
    pub fn update(&self, rules: &Recording) {
        self.send(Msg::Rules(rules.clone()));
    }

    /// The user started (`true`) or stopped or discarded (`false`) a recording by hand, or the app stopped one
    /// itself (time limit). While a recording runs by hand nothing starts by itself and its end is the user's.
    /// After a stop, the call that is still going is left alone until it ends, so it does not start again.
    pub fn recording_by_hand(&self, on: bool) {
        self.send(Msg::ByHand(on));
    }

    fn send(&self, msg: Msg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(msg);
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.send(Msg::Stop); // ends the thread's wait at once
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What one poll found on the microphone.
#[derive(Clone, Debug)]
struct Seen {
    app: &'static App,
    browser: bool,
    /// The process holding the microphone; its windows name the call.
    process: String,
    /// Only a guess: a browser that uses the microphone and plays something.
    unsure: bool,
}

impl Seen {
    fn holds(&self, process: &str) -> bool {
        if self.browser { process == self.process } else { apps::for_process(process) == Some(self.app) }
    }
}

/// The call being followed, whether it was reported or is left alone.
struct Call {
    seen: Seen,
    title: String,
    stand_in: bool,
    reported: bool,
    /// The app let go of the microphone and no window has shown the call's title since: maybe this call is over.
    gap: bool,
}

impl Call {
    fn is_in(&self, seen: &Seen) -> bool {
        self.seen.app == seen.app && self.seen.browser == seen.browser
    }
}

/// What the system says about sound; the tests have their own.
trait Sound {
    /// The programs using a microphone now.
    fn mic_users(&mut self) -> Vec<String>;
    /// Whether this program plays something that can be heard now.
    fn is_heard(&mut self, process: &str) -> bool;
    /// Whether this program has a playback running, silent or not.
    fn plays(&mut self, process: &str) -> bool;
    /// Whether this program itself says that it is in a call; `None` if it never does.
    fn in_call(&mut self, _process: &str) -> Option<bool> {
        None
    }
    /// Whether the names of windows can be read here. They tell a meeting in the browser from anything else.
    fn sees_windows(&self) -> bool {
        true
    }
}

impl Sound for platform::Probe {
    fn mic_users(&mut self) -> Vec<String> {
        platform::Probe::mic_users(self)
    }

    fn is_heard(&mut self, process: &str) -> bool {
        platform::Probe::is_heard(self, process)
    }

    fn plays(&mut self, process: &str) -> bool {
        platform::Probe::plays(self, process)
    }

    #[cfg(target_os = "macos")]
    fn in_call(&mut self, process: &str) -> Option<bool> {
        platform::Probe::in_call(self, process)
    }

    #[cfg(target_os = "macos")]
    fn sees_windows(&self) -> bool {
        false
    }
}

/// The browsers on the microphone that are in a call as far as can be told without their windows, each with whether that
/// is only a guess.
fn browser_calls(users: &[String], sound: &mut impl Sound) -> Vec<(String, bool)> {
    if sound.sees_windows() {
        return Vec::new();
    }
    let mut calls = Vec::new();
    for browser in users.iter().filter(|p| apps::is_browser(p)) {
        match sound.in_call(browser) {
            Some(true) => calls.push((browser.clone(), false)),
            Some(false) => {}
            None if sound.plays(browser) => calls.push((browser.clone(), true)),
            None => {}
        }
    }
    calls
}

#[derive(Default)]
struct Detector {
    hits: u32,
    misses: u32,
    /// How often the call's app was heard since it let go of the microphone.
    heard: u32,
    /// Looks since the call's app let go of the microphone.
    away: u32,
    /// When the last look was, in Unix seconds.
    looked: u64,
    call: Option<Call>,
    /// Calls that are not recorded and still hold the microphone while another one is followed, each with how often it
    /// was not seen there since. They neither hide the other call nor ask again when it is over.
    aside: Vec<(Seen, u32)>,
    by_hand: bool,
    /// A program that makes calls was on the microphone at the last look.
    near: bool,
}

impl Detector {
    fn by_hand(&mut self, on: bool) {
        self.by_hand = on;
        if !on && let Some(call) = &mut self.call {
            call.reported = false;
        }
    }

    /// Nothing that looks like a call: the next one begins with a program opening the microphone.
    fn waits(&self) -> bool {
        self.call.is_none() && self.aside.is_empty() && !self.near
    }

    /// One poll. `titles` gives the visible window titles of a process, only asked when needed.
    fn poll(
        &mut self,
        rules: &Recording,
        now: u64,
        sound: &mut impl Sound,
        titles: impl Fn(&str) -> Vec<String>,
    ) -> Option<Event> {
        let slept = now.saturating_sub(std::mem::replace(&mut self.looked, now)) > SLEPT;
        if slept && let Some(call) = self.call.take() {
            log::info!("the computer slept, the call is over ({})", call.seen.app.id);
            (self.hits, self.misses, self.heard, self.away) = (0, 0, 0, 0);
            return call.reported.then_some(Event::Ended);
        }

        // Paused: nothing new starts, but a call that is already running still ends.
        if self.call.is_none() && rules.automation_paused_until.is_some_and(|until| now < until) {
            self.hits = 0;
            self.misses = 0;
            self.near = false;
            return None;
        }

        let users = sound.mic_users();
        let pages = browser_calls(&users, sound);
        // A browser already on the microphone may open a meeting without the system telling anything new.
        self.near = users.iter().any(|p| apps::is_browser(p) || apps::for_process(p).is_some());
        self.aside.retain_mut(|(seen, missed)| {
            *missed = if users.iter().any(|p| seen.holds(p)) { 0 } else { *missed + 1 };
            *missed < STOP_AFTER_MISSES
        });
        if !self.by_hand
            && let Some(left) = self.call.as_ref().filter(|call| !call.reported).map(|call| call.seen.clone())
        {
            self.aside.push((left, 0));
            if self.new_call(rules, &users, &pages, &titles).is_some() {
                (self.call, self.hits, self.misses, self.heard) = (None, 0, 0, 0);
            } else {
                self.aside.pop();
            }
        }
        let seen = self.look(rules, &users, &pages, &titles);
        // Another app on the microphone is not this call: this one ends as if nobody used the microphone, and then the
        // other one starts.
        let Some(seen) = seen.filter(|seen| self.call.as_ref().is_none_or(|call| call.is_in(seen))) else {
            self.hits = 0;
            if let Some(call) = &mut self.call {
                call.gap = true;
            }
            self.away += 1;
            // Muted, and the app itself says that it is still in the call: that counts more than any sound.
            if self.call.as_ref().is_some_and(|call| sound.in_call(&call.seen.process) == Some(true)) {
                (self.misses, self.away, self.heard) = (0, 0, self.heard.max(LISTENING_AFTER));
                return None;
            }
            let titled = sound.sees_windows();
            // A messenger or phone app shows no call in its windows, and a chat that beeps now and then is no call either.
            let over = |call: &Call| match call.seen.app.group {
                Group::Phone => self.away >= NO_CALL_AFTER,
                Group::Meetings => self.heard >= NO_CALL_AFTER && (!titled || !call.stand_in && !shows(&call.seen, &call.title, &titles)),
            };
            if self.call.as_ref().is_some_and(|call| !over(call) && still_heard(call, sound, &titles)) {
                self.heard += 1;
                self.misses = 0;
                return None;
            }
            self.misses += 1;
            let patience = if self.heard >= LISTENING_AFTER { STOP_AFTER_MISSES_LISTENING } else { STOP_AFTER_MISSES };
            if self.misses >= patience && let Some(call) = self.call.take() {
                (self.heard, self.away) = (0, 0);
                log::info!("call ended ({})", call.seen.app.id);
                return call.reported.then_some(Event::Ended);
            }
            return None;
        };
        (self.misses, self.heard, self.away) = (0, 0, 0);
        self.hits += 1;

        if let Some(call) = &mut self.call {
            // Out of one meeting and into the next within seconds: the microphone was free in between, the old
            // meeting's window is gone and another one is there. A title that changes without such a gap is the same
            // call, for example when somebody joins a call between two.
            if call.gap && !call.stand_in {
                call.gap = !shows(&seen, &call.title, &titles);
                if call.gap && resolve(&seen, &titles).is_some() {
                    log::info!("the next call follows at once ({})", seen.app.id);
                    self.hits = 1;
                    return self.call.take().is_some_and(|call| call.reported).then_some(Event::Ended);
                }
            }
            // Otherwise only a stand-in title may still give way to the real one.
            if !(call.reported && call.stand_in) {
                return None;
            }
            let title = resolve(&seen, &titles)?;
            log::info!("call title found ({})", seen.app.id);
            (call.title, call.stand_in) = (title.clone(), false);
            let unwanted = !self.by_hand && listed(&rules.never_titles, &title);
            return Some(if unwanted { Event::Unwanted { title } } else { Event::TitleChanged { title } });
        }
        if self.hits < if seen.unsure { START_AFTER_HITS_UNSURE } else { START_AFTER_HITS } {
            return None;
        }
        // Talking to a messenger may be a voice message, and to a browser with a chat open dictation.
        if self.hits < SURELY_A_CALL && (seen.browser || seen.app.has_voice_messages()) && !sound.plays(&seen.process) {
            return None;
        }

        let (title, stand_in) = match resolve(&seen, &titles) {
            Some(title) => (title, false),
            None => (title::stand_in(seen.app), true),
        };
        // A guess is always asked about, unless the user said "always" to exactly this.
        let ask = if self.by_hand { None } else { decide(rules, &title).map(|ask| ask || seen.unsure && !listed(&rules.always_titles, &title)) };
        log::info!(
            "call detected: {}{}, {}",
            seen.app.id,
            if seen.browser { " in the browser" } else { "" },
            match ask {
                _ if self.by_hand => "a recording by hand runs",
                Some(true) => "asking",
                Some(false) => "recording",
                None => "not recorded (manual mode or never list)",
            }
        );
        let event = ask.map(|ask| Event::Started { app: seen.app, browser: seen.browser, title: title.clone(), ask });
        self.call = Some(Call { seen, title, stand_in, reported: event.is_some(), gap: false });
        event
    }

    /// The call on the microphone now: a switched-on app first; a browser only while one of its windows shows
    /// a meeting, because browsers use the microphone for dictation and voice messages too.
    fn look(&self, rules: &Recording, users: &[String], pages: &[(String, bool)], titles: &impl Fn(&str) -> Vec<String>) -> Option<Seen> {
        let on = |app: &&App| app.is_on(&rules.disabled_apps);
        // The call being followed comes first: another app beside it on the microphone changes nothing.
        if let Some(call) = self.call.as_ref().filter(|c| !c.seen.browser)
            && let Some(p) = users.iter().find(|p| apps::for_process(p).filter(on) == Some(call.seen.app))
        {
            return Some(Seen { process: p.clone(), ..call.seen.clone() });
        }
        // Once a browser call runs, the meeting tab need not stay the visible one: this browser on the microphone keeps it.
        // One whose page nobody saw lasts as long as the browser says so.
        if let Some(call) = self.call.as_ref().filter(|c| c.seen.browser)
            && if call.seen.app == apps::in_browser() && !call.seen.unsure { pages.iter().any(|(p, _)| *p == call.seen.process) } else { users.contains(&call.seen.process) }
        {
            return Some(call.seen.clone());
        }
        self.new_call(rules, users, pages, titles)
    }

    /// A call on the microphone that is not one of those left aside.
    fn new_call(&self, rules: &Recording, users: &[String], pages: &[(String, bool)], titles: &impl Fn(&str) -> Vec<String>) -> Option<Seen> {
        let on = |app: &&App| app.is_on(&rules.disabled_apps);
        let aside = |app: &App, browser: bool| self.aside.iter().any(|(seen, _)| seen.app == app && seen.browser == browser);
        if let Some(seen) = users.iter().find_map(|p| apps::for_process(p).filter(on).filter(|app| !aside(app, false)).map(|app| Seen { app, browser: false, process: p.clone(), unsure: false })) {
            return Some(seen);
        }
        let by_window = users.iter().filter(|p| apps::is_browser(p)).find_map(|browser| {
            titles(browser)
                .iter()
                .find_map(|caption| apps::for_browser_title(&title::strip_browser_suffix(caption)).filter(on).find(|app| !aside(app, true)))
                .map(|app| Seen { app, browser: true, process: browser.clone(), unsure: false })
        });
        by_window.or_else(|| {
            let app = Some(apps::in_browser()).filter(on).filter(|app| !aside(app, true))?;
            pages.first().map(|(browser, unsure)| Seen { app, browser: true, process: browser.clone(), unsure: *unsure })
        })
    }
}

/// Whether the call goes on although its app has let go of the microphone: the app still plays sound. A browser plays
/// anything, so there one of its windows must still show the meeting.
fn still_heard(call: &Call, sound: &mut impl Sound, titles: &impl Fn(&str) -> Vec<String>) -> bool {
    let shows_meeting = || titles(&call.seen.process).iter().any(|c| apps::for_browser_title(&title::strip_browser_suffix(c)).any(|app| app == call.seen.app));
    (!call.seen.browser || shows_meeting()) && sound.is_heard(&call.seen.process)
}

/// Whether one of the call's windows carries this title.
fn shows(seen: &Seen, title: &str, titles: &impl Fn(&str) -> Vec<String>) -> bool {
    let name = |caption: &String| if seen.browser { title::clean_browser(caption) } else { title::clean(caption) };
    titles(&seen.process).iter().filter_map(name).any(|name| name == title)
}

/// The call's real title from its windows, `None` when no window names it. Only the process that holds the
/// microphone counts, so a Teams window in the background never names a Zoom call. Only apps whose windows carry the
/// call's name are asked (`App::names_calls`), and never their main window.
fn resolve(seen: &Seen, titles: &impl Fn(&str) -> Vec<String>) -> Option<String> {
    if !seen.app.names_calls() {
        return None;
    }
    if seen.browser {
        return titles(&seen.process)
            .iter()
            .filter(|caption| apps::for_browser_title(&title::strip_browser_suffix(caption)).any(|app| app == seen.app))
            .find_map(|caption| title::clean_browser(caption));
    }
    titles(&seen.process).iter().filter(|caption| !title::is_main_window(caption)).find_map(|caption| title::clean(caption))
}

fn listed(list: &[String], title: &str) -> bool {
    list.iter().any(|t| t.to_lowercase() == title.to_lowercase())
}

/// Whether a detected call is recorded: `None` leaves it alone, `Some(ask)` records it, asking or not.
/// "Only by hand" promises that nothing starts by itself (IT may have fixed it for that), so a title remembered as "always"
/// answers the question of the card and nothing more. The never list wins over everything.
fn decide(rules: &Recording, title: &str) -> Option<bool> {
    if listed(&rules.never_titles, title) {
        return None;
    }
    match rules.start_mode.to_ascii_lowercase().as_str() {
        "manual" => None,
        "always" => Some(false),
        _ => Some(!listed(&rules.always_titles, title)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake world: who uses the microphone and which windows are open, per process.
    #[derive(Default)]
    struct World {
        mic: Vec<&'static str>,
        plays: Vec<&'static str>,
        /// Programs that only listen: no playback runs.
        dictated: Vec<&'static str>,
        windows: Vec<(&'static str, &'static str)>,
        /// A Mac: no names of windows, but some programs say whether they are in a call.
        mac: bool,
        says: Vec<(&'static str, bool)>,
    }

    impl Sound for &World {
        fn mic_users(&mut self) -> Vec<String> {
            self.mic.iter().map(|s| s.to_string()).collect()
        }

        fn is_heard(&mut self, process: &str) -> bool {
            self.plays.contains(&process)
        }

        fn plays(&mut self, process: &str) -> bool {
            !self.dictated.contains(&process)
        }

        fn in_call(&mut self, process: &str) -> Option<bool> {
            self.says.iter().find(|(p, _)| *p == process).map(|(_, says)| *says)
        }

        fn sees_windows(&self) -> bool {
            !self.mac
        }
    }

    impl World {
        fn poll(&self, d: &mut Detector, rules: &Recording) -> Option<Event> {
            self.poll_at(d, rules, 1_000)
        }

        fn poll_at(&self, d: &mut Detector, rules: &Recording, now: u64) -> Option<Event> {
            let titles = |p: &str| self.windows.iter().filter(|(proc, _)| proc.eq_ignore_ascii_case(p)).map(|(_, t)| t.to_string()).collect();
            d.poll(rules, now, &mut &*self, titles)
        }

        /// Polls `n` times and returns every event.
        fn polls(&self, d: &mut Detector, rules: &Recording, n: usize) -> Vec<Event> {
            (0..n).filter_map(|_| self.poll(d, rules)).collect()
        }
    }

    fn teams() -> World {
        World { mic: vec!["ms-teams"], windows: vec![("ms-teams", "Chat | Microsoft Teams"), ("ms-teams", "Weekly sync | Microsoft Teams")], ..World::default() }
    }

    fn started(events: &[Event]) -> Option<(&'static str, bool, String, bool)> {
        events.iter().find_map(|e| match e {
            Event::Started { app, browser, title, ask } => Some((app.id, *browser, title.clone(), *ask)),
            _ => None,
        })
    }

    #[test]
    fn a_call_goes_on_while_its_app_still_plays_voices() {
        let rules = Recording::default();
        let mut d = Detector::default();
        teams().polls(&mut d, &rules, 3);
        let muted = World { plays: vec!["ms-teams"], windows: teams().windows, ..World::default() };
        assert_eq!(muted.polls(&mut d, &rules, 100), [], "muted, the others talk");
        let pause = World { windows: teams().windows, ..World::default() };
        assert_eq!(pause.polls(&mut d, &rules, 20), [], "nobody says anything for 40 seconds");
        assert_eq!(muted.polls(&mut d, &rules, 1), []);
        assert_eq!(teams().polls(&mut d, &rules, 5), [], "unmuted: still the same call");
        assert_eq!(pause.polls(&mut d, &rules, 6), [Event::Ended], "hung up");
    }

    #[test]
    fn waits_for_the_system_only_when_no_call_is_near() {
        let rules = Recording::default();
        let mut d = Detector::default();
        assert!(d.waits());
        World { mic: vec!["obs64"], ..World::default() }.poll(&mut d, &rules);
        assert!(d.waits(), "a program that never makes calls");
        World { mic: vec!["chrome"], ..World::default() }.poll(&mut d, &rules);
        assert!(!d.waits(), "dictation, and a meeting may open in the next tab");
        teams().poll(&mut d, &rules);
        assert!(!d.waits(), "the second look decides");
        teams().poll(&mut d, &rules);
        World::default().poll(&mut d, &rules);
        assert!(!d.waits(), "the call is not over after one look");
        World::default().polls(&mut d, &rules, 6);
        assert!(d.waits());
    }

    #[test]
    fn a_call_that_is_not_recorded_hides_no_other() {
        let rules = Recording { never_titles: vec!["Weekly sync".into()], ..Recording::default() };
        let mut d = Detector::default();
        assert_eq!(teams().polls(&mut d, &rules, 5), []);
        let mut both = teams();
        both.mic.push("Zoom");
        assert_eq!(started(&both.polls(&mut d, &rules, 3)).map(|s| s.0), Some("Zoom"));
        assert_eq!(both.polls(&mut d, &rules, 20), []);
        assert_eq!(teams().polls(&mut d, &rules, 20), [Event::Ended], "Zoom is over, Teams still goes on and is still not asked about");
        // Thrown away by hand: the same.
        let (rules, mut d) = (Recording::default(), Detector::default());
        assert!(started(&teams().polls(&mut d, &rules, 3)).is_some());
        d.by_hand(false);
        assert_eq!(started(&both.polls(&mut d, &rules, 3)).map(|s| s.0), Some("Zoom"));
        assert_eq!(teams().polls(&mut d, &rules, 20), [Event::Ended]);
        assert_eq!(World::default().polls(&mut d, &rules, 10), []);
        assert!(started(&teams().polls(&mut d, &rules, 3)).is_some(), "the next Teams call is a new one");
    }

    #[test]
    fn a_video_after_the_call_does_not_go_on_forever() {
        let rules = Recording::default();
        let mut d = Detector::default();
        teams().polls(&mut d, &rules, 3);
        let video = World { plays: vec!["ms-teams"], windows: vec![("ms-teams", "Chat | Microsoft Teams")], ..World::default() };
        assert_eq!(video.polls(&mut d, &rules, 100), [], "three minutes: perhaps only another window in front");
        assert_eq!(video.polls(&mut d, &rules, 100), [Event::Ended]);
    }

    #[test]
    fn a_chat_that_beeps_after_the_call_does_not_keep_it_open() {
        let rules = Recording::default();
        let mut d = Detector::default();
        let call = World { mic: vec!["Discord"], ..World::default() };
        assert!(started(&call.polls(&mut d, &rules, 3)).is_some());
        let (beep, still) = (World { plays: vec!["Discord"], ..World::default() }, World::default());
        let ended = (0..200).position(|i| if i % 10 == 0 { &beep } else { &still }.poll(&mut d, &rules) == Some(Event::Ended));
        assert!(ended.is_some_and(|at| at < 185), "{ended:?}");
    }

    #[test]
    fn a_voice_message_and_dictation_beside_a_chat_are_no_calls() {
        let rules = Recording::default();
        let mut d = Detector::default();
        let message = World { mic: vec!["WhatsApp.Root"], dictated: vec!["WhatsApp.Root"], ..World::default() };
        assert_eq!(message.polls(&mut d, &rules, 40), []);
        assert_eq!(World::default().polls(&mut d, &rules, 10), []);
        let call = World { mic: vec!["WhatsApp.Root"], ..World::default() };
        assert!(started(&call.polls(&mut d, &rules, 2)).is_some(), "it rings");
        let dictation = World { mic: vec!["msedge"], dictated: vec!["msedge"], windows: vec![("msedge", "Chat | Microsoft Teams - Microsoft Edge")], ..World::default() };
        assert_eq!(dictation.polls(&mut Detector::default(), &rules, 20), []);
        assert!(started(&dictation.polls(&mut Detector::default(), &rules, 60)).is_some(), "nobody dictates for so long");
    }

    #[test]
    fn a_call_ends_when_the_computer_slept() {
        let rules = Recording::default();
        let mut d = Detector::default();
        teams().polls(&mut d, &rules, 3);
        assert_eq!(teams().poll_at(&mut d, &rules, 1_100), None, "a moment");
        assert_eq!(teams().poll_at(&mut d, &rules, 4_000), Some(Event::Ended));
        assert!(started(&[teams().poll_at(&mut d, &rules, 4_002), teams().poll_at(&mut d, &rules, 4_004)].into_iter().flatten().collect::<Vec<_>>()).is_some());
    }

    #[test]
    fn the_tone_after_hanging_up_or_music_elsewhere_keeps_no_call_open() {
        let rules = Recording::default();
        let mut d = Detector::default();
        teams().polls(&mut d, &rules, 3);
        let tone = World { plays: vec!["ms-teams", "Spotify"], ..World::default() };
        assert_eq!(tone.polls(&mut d, &rules, 1), []);
        let music = World { plays: vec!["Spotify"], ..World::default() };
        assert_eq!(music.polls(&mut d, &rules, 6), [Event::Ended]);
        // A browser plays anything: only the meeting's own window counts.
        let meet = World { mic: vec!["chrome"], windows: vec![("chrome", "Meet - Weekly sync - Google Chrome")], ..World::default() };
        assert!(started(&meet.polls(&mut d, &rules, 3)).is_some());
        let muted = World { plays: vec!["chrome"], windows: vec![("chrome", "Meet - Weekly sync - Google Chrome")], ..World::default() };
        assert_eq!(muted.polls(&mut d, &rules, 2), []);
        let video = World { plays: vec!["chrome"], windows: vec![("chrome", "Cats - YouTube - Google Chrome")], ..World::default() };
        assert_eq!(video.polls(&mut d, &rules, 6), [Event::Ended]);
    }

    #[test]
    fn starts_after_two_hits_and_ends_after_six_misses() {
        let rules = Recording::default();
        let mut d = Detector::default();
        assert_eq!(teams().poll(&mut d, &rules), None);
        let events = teams().polls(&mut d, &rules, 1);
        assert_eq!(started(&events), Some(("Teams", false, "Weekly sync".into(), true)));
        assert!(teams().polls(&mut d, &rules, 20).is_empty());
        let quiet = World::default();
        assert!(quiet.polls(&mut d, &rules, 5).is_empty(), "five misses are a gap, not the end");
        assert_eq!(teams().polls(&mut d, &rules, 1), vec![], "the call goes on");
        assert_eq!(quiet.polls(&mut d, &rules, 6), vec![Event::Ended]);
    }

    #[test]
    fn a_single_hit_starts_nothing() {
        let rules = Recording::default();
        let mut d = Detector::default();
        for _ in 0..5 {
            assert_eq!(teams().poll(&mut d, &rules), None);
            assert_eq!(World::default().poll(&mut d, &rules), None);
        }
    }

    #[test]
    fn modes_and_remembered_titles_decide_what_is_recorded() {
        let rules = |mode: &str, always: &[&str], never: &[&str]| Recording {
            start_mode: mode.into(),
            always_titles: always.iter().map(|s| s.to_string()).collect(),
            never_titles: never.iter().map(|s| s.to_string()).collect(),
            ..Recording::default()
        };
        let ask_of = |rules: &Recording| started(&teams().polls(&mut Detector::default(), rules, 3)).map(|s| s.3);
        assert_eq!(ask_of(&rules("Ask", &[], &[])), Some(true));
        assert_eq!(ask_of(&rules("Always", &[], &[])), Some(false));
        assert_eq!(ask_of(&rules("Manual", &[], &[])), None);
        assert_eq!(ask_of(&rules("Ask", &["weekly SYNC"], &[])), Some(false), "remembered: no question any more");
        assert_eq!(ask_of(&rules("Manual", &["Weekly sync"], &[])), None, "by hand means by hand");
        assert_eq!(ask_of(&rules("Always", &[], &["Weekly sync"])), None);
        assert_eq!(ask_of(&rules("Ask", &["Weekly sync"], &["Weekly sync"])), None, "never wins");

        // A call left alone is not reported as ended either.
        let mut d = Detector::default();
        assert!(teams().polls(&mut d, &rules("Manual", &[], &[]), 5).is_empty());
        assert!(World::default().polls(&mut d, &rules("Manual", &[], &[]), 10).is_empty());
    }

    #[test]
    fn switched_off_apps_are_not_calls() {
        let rules = Recording { disabled_apps: vec!["teams".into()], ..Recording::default() };
        assert!(teams().polls(&mut Detector::default(), &rules, 5).is_empty());
        let both = World { mic: vec!["ms-teams", "Zoom"], ..World::default() };
        assert_eq!(started(&both.polls(&mut Detector::default(), &rules, 2)).map(|s| s.0), Some("Zoom"));
    }

    #[test]
    fn unknown_programs_and_noforgetti_itself_are_not_calls() {
        let world = World { mic: vec!["noforgetti", "SoundRecorder", "ZoomIt"], ..World::default() };
        assert!(world.polls(&mut Detector::default(), &Recording::default(), 5).is_empty());
    }

    #[test]
    fn pause_keeps_new_calls_out_but_lets_a_running_one_end() {
        let paused = Recording { automation_paused_until: Some(2_000), ..Recording::default() };
        let mut d = Detector::default();
        for _ in 0..5 {
            assert_eq!(teams().poll_at(&mut d, &paused, 1_000), None);
        }
        assert!(started(&[teams().poll_at(&mut d, &paused, 2_000), teams().poll_at(&mut d, &paused, 2_002)].into_iter().flatten().collect::<Vec<_>>()).is_some(), "the pause is over");

        let until_switched_on = Recording { automation_paused_until: Some(u64::MAX), ..Recording::default() };
        let mut d = Detector::default();
        assert!(started(&teams().polls(&mut d, &Recording::default(), 2)).is_some());
        assert_eq!(World::default().polls(&mut d, &until_switched_on, 6), vec![Event::Ended]);
    }

    #[test]
    fn a_second_call_during_a_call_starts_nothing() {
        let rules = Recording::default();
        let mut d = Detector::default();
        assert!(started(&teams().polls(&mut d, &rules, 2)).is_some());
        let zoom_too = World { mic: vec!["Zoom", "ms-teams"], ..World::default() };
        assert!(zoom_too.polls(&mut d, &rules, 20).is_empty());
        let muted_beside = World { mic: vec!["Zoom"], plays: vec!["ms-teams"], ..World::default() };
        assert!(muted_beside.polls(&mut d, &rules, 20).is_empty(), "the first one can still be heard");
    }

    #[test]
    fn the_next_call_right_after_one_gets_its_own_recording() {
        let rules = Recording::default();
        let teams_shows = |title: &'static str| World { mic: vec!["ms-teams"], windows: vec![("ms-teams", "Chat | Microsoft Teams"), ("ms-teams", title)], ..World::default() };
        let gap = World { windows: vec![("ms-teams", "Chat | Microsoft Teams")], ..World::default() };

        // From one Teams meeting into the next, without the twelve seconds that end a call.
        let mut d = Detector::default();
        assert!(started(&teams().polls(&mut d, &rules, 5)).is_some());
        assert_eq!(gap.polls(&mut d, &rules, 1), []);
        let events = teams_shows("Budget | Microsoft Teams").polls(&mut d, &rules, 3);
        assert_eq!(events[0], Event::Ended);
        assert_eq!(started(&events[1..]).map(|s| s.2).as_deref(), Some("Budget"));

        // The same meeting after a gap, and a call between two that a third one joins, go on.
        let mut d = Detector::default();
        assert!(started(&teams().polls(&mut d, &rules, 5)).is_some());
        assert_eq!(gap.polls(&mut d, &rules, 3), []);
        assert_eq!(teams().polls(&mut d, &rules, 5), []);
        assert_eq!(teams_shows("Weekly sync, Mia Schulz | Microsoft Teams").polls(&mut d, &rules, 5), []);

        // Out of Teams and into Zoom.
        let zoom = World { mic: vec!["Zoom"], ..World::default() };
        let events = zoom.polls(&mut d, &rules, 10);
        assert_eq!(events[0], Event::Ended);
        assert_eq!(started(&events).map(|s| s.0), Some("Zoom"));
    }

    #[test]
    fn recording_by_hand_keeps_detection_out_and_a_stop_is_not_undone() {
        let rules = Recording::default();
        let mut d = Detector::default();
        d.by_hand(true);
        assert!(teams().polls(&mut d, &rules, 5).is_empty(), "no second recording");
        d.by_hand(false);
        assert!(teams().polls(&mut d, &rules, 5).is_empty(), "the call the user stopped does not start again");
        assert!(World::default().polls(&mut d, &rules, 6).is_empty(), "and its end is not reported");
        assert!(started(&teams().polls(&mut d, &rules, 2)).is_some(), "the next call is recorded again");

        // Stopping a detected recording by hand: no restart, no Ended.
        d.by_hand(false);
        assert!(teams().polls(&mut d, &rules, 5).is_empty());
        assert!(World::default().polls(&mut d, &rules, 6).is_empty());
    }

    #[test]
    fn browsers_count_only_with_a_meeting_window_and_then_by_microphone_alone() {
        let rules = Recording::default();
        let mut d = Detector::default();
        let dictation = World { mic: vec!["msedge"], windows: vec![("msedge", "Inbox - Outlook - Persönlich - Microsoft Edge")], ..World::default() };
        assert!(dictation.polls(&mut d, &rules, 5).is_empty());
        let meet = World { mic: vec!["chrome"], windows: vec![("msedge", "Meet - abc - Microsoft Edge"), ("chrome", "Meet – Projekt - Phase 2 - Google Chrome")], ..World::default() };
        assert_eq!(started(&meet.polls(&mut d, &rules, 2)), Some(("GoogleMeet", true, "Projekt - Phase 2".into(), true)));
        let other_tab = World { mic: vec!["chrome"], windows: vec![("chrome", "Gmail - Google Chrome")], ..World::default() };
        assert!(other_tab.polls(&mut d, &rules, 10).is_empty(), "the meeting tab went to the background");
        assert_eq!(World::default().polls(&mut d, &rules, 6), vec![Event::Ended]);

        let off = Recording { disabled_apps: vec!["GoogleMeet".into()], ..Recording::default() };
        assert!(meet.polls(&mut Detector::default(), &off, 5).is_empty());
    }

    #[test]
    fn a_stand_in_title_gives_way_to_the_real_one_once() {
        let rules = Recording::default();
        let mut d = Detector::default();
        let no_window = World { mic: vec!["CiscoCollabHost"], windows: vec![("CiscoCollabHost", "Webex")], ..World::default() };
        let (_, _, title, _) = started(&no_window.polls(&mut d, &rules, 2)).unwrap();
        assert!(title::is_stand_in(apps::by_id("Webex").unwrap(), &title), "{title}");
        let named = World { mic: vec!["CiscoCollabHost"], windows: vec![("CiscoCollabHost", "Kundentermin Müller")], ..World::default() };
        assert_eq!(named.polls(&mut d, &rules, 3), vec![Event::TitleChanged { title: "Kundentermin Müller".into() }]);
        let renamed = World { mic: vec!["CiscoCollabHost"], windows: vec![("CiscoCollabHost", "Chat with Mia")], ..World::default() };
        assert!(renamed.polls(&mut d, &rules, 3).is_empty(), "a real title stays");
    }

    #[test]
    fn an_app_whose_windows_name_no_call_gets_a_plain_title() {
        let rules = Recording::default();
        // What these apps really show; none of it is the call.
        for (process, caption) in [
            ("Zoom", "Zoom Meeting 40-Minutes"),
            ("Zoom", "Zoom Workplace - Licensed account"),
            ("GoTo", "GoTo Meeting"),
            ("WhatsApp.Root", "Voice call"),
            ("slack", "Jonas Weber (DM) - Contoso - Slack"),
            ("Discord", "#general | Discord"),
            ("Telegram", "Lunch crew"),
            ("PhoneExperienceHost", "Smartphone-Link"),
            ("3CXSoftphone", "3CX"),
        ] {
            let world = World { mic: vec![process], windows: vec![(process, caption)], ..World::default() };
            let (id, _, title, _) = started(&world.polls(&mut Detector::default(), &rules, 2)).unwrap();
            assert!(title::is_stand_in(apps::by_id(id).unwrap(), &title), "{process}: {title}");
        }
        for (caption, id) in [
            ("Chat | Lunch crew | Microsoft Teams - Google Chrome", "Teams"),
            ("Meet - abc-defg-hij - Google Chrome", "GoogleMeet"),
            ("(3) WhatsApp - Google Chrome", "WhatsApp"),
            ("Zoom Meeting - Google Chrome", "Zoom"),
        ] {
            let world = World { mic: vec!["chrome"], windows: vec![("chrome", caption)], ..World::default() };
            let (seen, browser, title, _) = started(&world.polls(&mut Detector::default(), &rules, 2)).unwrap();
            assert!(browser && seen == id && title::is_stand_in(apps::by_id(id).unwrap(), &title), "{caption}: {title}");
        }
    }

    #[test]
    fn phone_apps_are_named_after_the_app() {
        let world = World { mic: vec!["3CXSoftphone"], windows: vec![("3CXSoftphone", "3CX")], ..World::default() };
        let (id, _, title, _) = started(&world.polls(&mut Detector::default(), &Recording::default(), 2)).unwrap();
        assert_eq!(id, "3CX");
        assert!(title::is_stand_in(apps::by_id("3CX").unwrap(), &title), "{title}");
    }

    #[test]
    fn windows_of_other_apps_never_name_the_call() {
        let world = World { mic: vec!["Zoom"], windows: vec![("ms-teams", "Weekly sync | Microsoft Teams")], ..World::default() };
        let (_, _, title, _) = started(&world.polls(&mut Detector::default(), &Recording::default(), 2)).unwrap();
        assert!(title::is_stand_in(apps::by_id("Zoom").unwrap(), &title), "{title}");
    }

    const CHROME: &str = "com.google.Chrome";
    const SAFARI: &str = "com.apple.Safari";

    #[test]
    fn a_call_in_a_browser_is_found_without_its_window() {
        let always = Recording { start_mode: "Always".into(), ..Recording::default() };
        let page = |says| World { mic: vec![CHROME], mac: true, says: vec![(CHROME, says)], ..World::default() };
        assert_eq!(page(false).polls(&mut Detector::default(), &always, 100), [], "dictation, however long");
        let mut d = Detector::default();
        let (id, browser, title, ask) = started(&page(true).polls(&mut d, &always, 2)).unwrap();
        assert!(id == "Browser" && browser && !ask && title::is_stand_in(apps::in_browser(), &title), "{title}");
        let muted = World { mac: true, says: vec![(CHROME, true)], ..World::default() };
        assert_eq!(muted.polls(&mut d, &always, 1_000), [], "half an hour of listening");
        assert_eq!(page(false).polls(&mut d, &always, 5), []);
        assert!(page(false).polls(&mut d, &always, 40).contains(&Event::Ended), "hung up, and dictating since");
        let off = Recording { disabled_apps: vec!["Browser".into()], ..always };
        assert_eq!(page(true).polls(&mut Detector::default(), &off, 5), []);
    }

    #[test]
    fn a_browser_that_says_nothing_is_asked_about() {
        let always = Recording { start_mode: "Always".into(), ..Recording::default() };
        let call = World { mic: vec![SAFARI], mac: true, ..World::default() };
        let mut d = Detector::default();
        assert_eq!(call.polls(&mut d, &always, 4), [], "a moment of both is nothing yet");
        assert_eq!(started(&call.polls(&mut d, &always, 1)).map(|s| (s.0, s.3)), Some(("Browser", true)), "asks, also in the mode that never does");
        assert_eq!(World { mac: true, ..World::default() }.polls(&mut d, &always, 6), [Event::Ended]);
        let dictation = World { mic: vec![SAFARI], dictated: vec![SAFARI], mac: true, ..World::default() };
        assert_eq!(dictation.polls(&mut Detector::default(), &always, 100), []);
    }

    #[test]
    fn a_video_after_a_call_without_a_name_ends_it() {
        let rules = Recording::default();
        let mut d = Detector::default();
        let teams = "com.microsoft.teams2";
        assert!(started(&World { mic: vec![teams], mac: true, ..World::default() }.polls(&mut d, &rules, 3)).is_some());
        let video = World { plays: vec![teams], mac: true, ..World::default() };
        assert_eq!(video.polls(&mut d, &rules, 140), [], "perhaps muted");
        assert_eq!(video.polls(&mut d, &rules, 100), [Event::Ended]);
    }

    /// A call with one colleague while the main window, in front, shows a group chat (Dec 2026): the chat
    /// named the call and so slipped it past the never list.
    #[test]
    fn the_main_window_never_names_the_call() {
        let main = ("ms-teams", "Chat | Lunch crew | Contoso | mia@contoso.com | Microsoft Teams");
        let rules = Recording { never_titles: vec!["Jonas Weber".into()], ..Recording::default() };
        // Named only seconds after it began: then it is known that it is one of those.
        let mut late = Detector::default();
        assert!(started(&World { windows: vec![], ..teams() }.polls(&mut late, &rules, 3)).is_some());
        let jonas = World { windows: vec![("ms-teams", "Jonas Weber | Microsoft Teams")], ..teams() };
        assert_eq!(jonas.polls(&mut late, &rules, 1), [Event::Unwanted { title: "Jonas Weber".into() }]);
        let call = World { mic: vec!["ms-teams"], windows: vec![main, ("ms-teams", "Jonas Weber | Contoso | mia@contoso.com | Microsoft Teams")], ..World::default() };
        assert!(call.polls(&mut Detector::default(), &rules, 3).is_empty(), "the call's own window decides");

        let only_main = World { mic: vec!["ms-teams"], windows: vec![main], ..World::default() };
        let mut d = Detector::default();
        let (_, _, title, _) = started(&only_main.polls(&mut d, &rules, 2)).unwrap();
        assert!(title::is_stand_in(apps::by_id("Teams").unwrap(), &title), "{title}");
        let window = World { mic: vec!["ms-teams"], windows: vec![main, ("ms-teams", "Weekly sync | Microsoft Teams")], ..World::default() };
        assert_eq!(window.polls(&mut d, &rules, 3), vec![Event::TitleChanged { title: "Weekly sync".into() }]);
    }
}
