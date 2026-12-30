//! Records the microphone and what the PC plays as two 16 kHz mono WAV tracks, and never loses a call.
//!
//! Two tracks instead of a mix: the speech model then knows which lines are "me" and which are "the others"
//! without guessing, and one side talking over the other doesn't garble both.
//!
//! How a call survives trouble:
//! - the WAV headers are rewritten every 5 s and `session.json` sits next to them, so after a crash
//!   `find_waiting` + `recover` turn the folder back into two valid tracks (module `session`);
//! - both tracks follow the wall clock: a device that delivers nothing is padded with silence, so the two
//!   files always have the same length (module `track`);
//! - if the headset is unplugged or the default device changes, the recording moves to the new device and
//!   says so with `Event::DeviceSwitched` (module `devices`).
//!
//! A `Recording` runs on its own thread (cpal streams must stay on the thread that made them). The UI polls
//! `Recording::events` (about ten `Levels` a second) and calls `pause`, `stop` and so on.

mod devices;
mod monitor;
mod session;
mod track;
mod wav;

#[cfg(windows)]
#[path = "system_windows.rs"]
mod system;
#[cfg(not(windows))]
#[path = "system_macos.rs"]
mod system;

use anyhow::{Context, Result, anyhow, bail};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use track::{Clock, Mute, Source, Track};

pub use devices::{breaks_stream, list as list_devices};
#[cfg(target_os = "macos")]
pub use devices::ask_for_system_audio;
pub use monitor::Warning;
pub use session::{Decision, Pause, Session, State, Unfinished, find_waiting, folders, mark_done, recover, unix_now};
pub use wav::Tail;
pub(crate) use wav::WavWriter;

pub const RATE: u32 = 16_000;

/// Set to a folder with `mic.wav` and `system.wav`: the recording plays these in real time instead
/// of opening devices. End-to-end tests use it to run a whole call (synthetic voices included)
/// without a microphone, speakers or the macOS audio permissions.
pub const FAKE_AUDIO_VAR: &str = "NOFORGETTI_FAKE_AUDIO";

/// How often the WAV headers are rewritten: a crash costs at most this much audio (plus a moment).
const FLUSH_EVERY: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(100);

/// Whoever opens the computer after this long is not in the recorded call any more: a recording started by hand and
/// forgotten must not go on the next morning. Nor must one that was paused this long: no other call is recorded beside it.
const OVER_AFTER: f64 = 3.0 * 3600.0;

/// Leaves the microphone alone, so that a test of what the computer plays records nobody in the room.
const NO_MICROPHONE_VAR: &str = "NOFORGETTI_NO_MICROPHONE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// "Du"
    Mic,
    /// "Die anderen"
    System,
}

/// The finished tracks.
#[derive(Clone, Debug)]
pub struct Tracks {
    pub mic: PathBuf,
    pub system: PathBuf,
    /// Seconds of audio in each file (paused time is not in it).
    pub duration: f64,
    /// For "(Aufnahme pausiert 14:10–14:14)" in the note.
    pub pauses: Vec<Pause>,
}

/// Why nothing more can be written, in words. Only a reason nobody has words for is shown as the system says it.
fn cannot_save(e: &std::io::Error) -> String {
    use crate::i18n::t;
    if crate::note::disk_full(e) {
        return t("The disk is full, so the recording cannot be saved. Free some space.", "Die Festplatte ist voll, die Aufnahme lässt sich nicht speichern. Schaff etwas Platz.").to_string();
    }
    format!("{} ({e})", t("The recording cannot be saved. Is the drive still connected?", "Die Aufnahme lässt sich nicht speichern. Ist das Laufwerk noch verbunden?"))
}

#[derive(Clone, Debug)]
pub enum Event {
    /// Audio really arrives now; until then the pill says "Starte …" and the clock does not run.
    Receiving,
    /// RMS of each track (0..1; speech is typically 0.02-0.2), about ten times a second while recording.
    Levels { mic: f32, system: f32 },
    /// A track has been silent too long (`Warning::text`), until `WarningEnded`.
    Warning(Warning),
    WarningEnded(Warning),
    /// The recording moved to another device: "Aufnahme läuft auf ‚…‘ weiter." (`switched_text`).
    DeviceSwitched { side: Side, name: String },
    /// The recording reached `max_hours` and finalised itself; `stop` hands over the tracks.
    MaxLength,
    /// The disk refused audio (full, or the folder vanished): the sentence to show. Said once; the recording keeps trying.
    WriteFailed(String),
}

/// „Aufnahme läuft auf ‚Laptop-Mikrofon‘ weiter.“
pub fn switched_text(name: &str) -> String {
    crate::i18n::t("Recording continues on '{}'.", "Aufnahme läuft auf ‚{}‘ weiter.").replace("{}", name)
}

pub struct Options {
    pub title: String,
    /// The detected app ("Teams"), none for a manual start.
    pub app: Option<String>,
    /// Device names from the settings; empty = default.
    pub microphone: String,
    pub playback: String,
    /// A recording ends by itself after this long (forgotten calls); at most 24. `from_config` allows at least 0.1.
    pub max_hours: f32,
    /// A crash before the user answered "Behalten?" still keeps the recording; this is only what the
    /// session file says so the app can show the card again.
    pub decision: Decision,
    /// Reads who speaks and whether the user is muted from the window of a Teams call.
    pub read_call_window: bool,
    /// Plays WAV files instead of opening devices; defaults to `NOFORGETTI_FAKE_AUDIO`.
    pub fake_audio: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            title: String::new(),
            app: None,
            microphone: String::new(),
            playback: String::new(),
            max_hours: 6.0,
            decision: Decision::Kept,
            read_call_window: false,
            fake_audio: std::env::var_os(FAKE_AUDIO_VAR).filter(|v| !v.is_empty()).map(PathBuf::from),
        }
    }
}

impl Options {
    pub fn from_config(c: &crate::config::Recording) -> Self {
        Self {
            microphone: c.microphone.clone(),
            playback: c.playback.clone(),
            max_hours: c.max_hours.clamp(0.1, 24.0),
            read_call_window: c.read_call_window,
            decision: if c.start_mode == "Ask" { Decision::Pending } else { Decision::Kept },
            ..Self::default()
        }
    }
}

enum Cmd {
    Pause,
    Resume,
    Title(String),
    People(Vec<String>),
    Decision(Decision),
    /// The microphone and the playback device by name, empty for the default.
    Devices(String, String),
    Stop,
    Discard,
    Abort,
}

/// A recording in progress. Dropping it finishes the files (so quitting the app never loses a call);
/// call `stop` to get the tracks.
pub struct Recording {
    pub dir: PathBuf,
    pub started: Instant,
    /// Levels, warnings, device switches. Poll it with `try_recv` from the UI.
    pub events: Receiver<Event>,
    ctl: Sender<Cmd>,
    clock: Arc<Clock>,
    mute: Arc<Mute>,
    receiving: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<Option<Tracks>>>>,
    /// Gone with the recording: the reader of the call window ends by it.
    _running: Arc<Running>,
}

static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// Whether a call is being recorded right now.
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed) > 0
}

/// When the others were last heard in a recording, in milliseconds since the first question or answer. 0: never.
static OTHERS_HEARD: AtomicU64 = AtomicU64::new(0);

fn milliseconds() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Whether the recording that runs has had sound from the others within `time`.
pub fn others_heard_within(time: Duration) -> bool {
    let last = OTHERS_HEARD.load(Ordering::Relaxed);
    running() && last != 0 && milliseconds().saturating_sub(last) <= time.as_millis() as u64
}

struct Running;

impl Running {
    fn new() -> Self {
        RUNNING.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Recording {
    /// Records into `dir` with the default options (and `NOFORGETTI_FAKE_AUDIO`, if set).
    pub fn start(dir: &Path) -> Result<Self> {
        Self::start_with(dir, Options::default())
    }

    pub fn start_with(dir: &Path, options: Options) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        // A call known to be another app's has no Teams window; one started by hand may well be a Teams call.
        let read_window = options.read_call_window && options.fake_audio.is_none() && options.app.as_ref().is_none_or(|a| a.contains("Teams"));
        // Muted in a Teams call that runs beside it says nothing about a voice memo or a talk in the room.
        let heed_mute = options.app.is_some();
        let (clock, mute) = (Arc::new(Clock::real()), Arc::new(Mute::default()));
        let receiving = Arc::new(AtomicBool::new(false));
        let (events_tx, events) = channel();
        let (ctl, ctl_rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let thread = {
            let (dir, clock, mute, receiving) = (dir.to_owned(), clock.clone(), mute.clone(), receiving.clone());
            std::thread::Builder::new().name("recorder".into()).spawn(move || {
                let engine = match Engine::new(&dir, options, clock, mute, events_tx, receiving) {
                    Ok(engine) => {
                        let _ = ready_tx.send(Ok(()));
                        engine
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return Ok(None);
                    }
                };
                engine.run(ctl_rx)
            })?
        };
        // A driver that hangs while a device opens (Bluetooth headsets do) must not freeze the app: after a while
        // the start counts as failed. Should the devices open later after all, that recording ends at once,
        // because nobody holds its controls, and stays on disk like any other.
        let ready = match ready_rx.recv_timeout(std::time::Duration::from_secs(20)) {
            Ok(ready) => ready,
            Err(RecvTimeoutError::Timeout) => bail!(crate::i18n::t(
                "The microphone or the speakers did not respond. Unplug the headset and plug it in again, or choose another device. A security program may also be blocking the recording.",
                "Mikrofon oder Lautsprecher antworten nicht. Steck das Headset ab und wieder an oder wähl ein anderes Gerät. Auch ein Schutzprogramm kann die Aufnahme sperren."
            )),
            Err(RecvTimeoutError::Disconnected) => bail!(went_wrong()),
        };
        if let Err(e) = ready {
            let _ = thread.join();
            for f in ["mic.wav", "system.wav", session::FILE] {
                let _ = std::fs::remove_file(dir.join(f));
            }
            let _ = std::fs::remove_dir(dir);
            return Err(e);
        }
        let running = Arc::new(Running::new());
        #[cfg(any(windows, target_os = "macos"))]
        if read_window {
            let (dir, clock, running) = (dir.to_owned(), clock.clone(), Arc::downgrade(&running));
            let reader = move || crate::detect::callwin::watch(&dir, heed_mute, || running.upgrade().map(|_| clock.active()));
            if let Err(e) = std::thread::Builder::new().name("call window".into()).spawn(reader) {
                log::warn!("the call window is not read: {e}");
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = (read_window, heed_mute);
        Ok(Self { dir: dir.to_owned(), started: Instant::now(), events, ctl, clock, mute, receiving, thread: Some(thread), _running: running })
    }

    /// Recording seconds so far, without paused time. Show "Starte …" instead while `!is_receiving()`.
    pub fn elapsed(&self) -> f64 {
        self.clock.active()
    }

    pub fn is_receiving(&self) -> bool {
        self.receiving.load(Ordering::Relaxed)
    }

    pub fn is_paused(&self) -> bool {
        self.clock.is_paused()
    }

    /// The recorder stopped by itself: it reached the time limit, or it crashed (a driver panicking when a headset
    /// is pulled). Either way `stop` takes what is on disk from here.
    pub fn has_ended(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| t.is_finished())
    }

    /// Pauses: nothing is recorded and the clock stands still; the note will say when.
    pub fn pause(&self) {
        if !self.clock.is_paused() {
            self.clock.pause();
            let _ = self.ctl.send(Cmd::Pause);
        }
    }

    pub fn resume(&self) {
        if self.clock.is_paused() {
            self.clock.resume();
            let _ = self.ctl.send(Cmd::Resume);
        }
    }

    /// Whether the microphone is recorded: without it, its track is silence and everything else goes on. It counts from
    /// this moment. The others in the call hear the user all the same.
    pub fn record_microphone(&self, on: bool) {
        if on { self.mute.off(self.clock.active()) } else { self.mute.on() }
    }

    pub fn set_title(&self, title: &str) {
        let _ = self.ctl.send(Cmd::Title(title.to_owned()));
    }

    /// Who was invited to this call, for the note.
    pub fn set_people(&self, people: Vec<String>) {
        let _ = self.ctl.send(Cmd::People(people));
    }

    /// The user chose other devices in the settings; it goes on without a gap.
    pub fn set_devices(&self, microphone: &str, playback: &str) {
        let _ = self.ctl.send(Cmd::Devices(microphone.to_owned(), playback.to_owned()));
    }

    /// "Behalten" on the card.
    pub fn set_decision(&self, decision: Decision) {
        let _ = self.ctl.send(Cmd::Decision(decision));
    }

    /// Ends the recording and finalises both files.
    pub fn stop(mut self) -> Result<Tracks> {
        let _ = self.ctl.send(Cmd::Stop);
        match self.join()? {
            Some(tracks) => Ok(tracks),
            None => bail!(went_wrong()),
        }
    }

    /// "Verwerfen": stops and deletes the whole folder, session file included.
    pub fn discard(mut self) -> Result<()> {
        let _ = self.ctl.send(Cmd::Discard);
        let _ = self.join();
        // First of all: should a virus scanner hold one of the files, the next start deletes the folder instead of making a
        // note of it.
        let _ = std::fs::write(self.dir.join(session::DISCARDED), "");
        std::fs::remove_dir_all(&self.dir).with_context(|| format!("delete {}", self.dir.display()))
    }

    /// Stops the way a crash would: nothing is finalised, the files stay as they are. For tests.
    #[doc(hidden)]
    pub fn crash_for_test(mut self) {
        let _ = self.ctl.send(Cmd::Abort);
        let _ = self.join();
    }

    fn join(&mut self) -> Result<Option<Tracks>> {
        match self.thread.take() {
            Some(t) => t.join().map_err(|_| anyhow!(went_wrong()))?,
            None => Ok(None),
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if self.thread.is_some() {
            let _ = self.ctl.send(Cmd::Stop);
            let _ = self.join();
        }
    }
}

/// The recorder broke. What it had written is on the disk and becomes a note when the app starts.
fn went_wrong() -> &'static str {
    crate::i18n::t(
        "Something went wrong while recording. Restart Noforgetti, and what was recorded becomes a note.",
        "Bei der Aufnahme ist etwas schiefgegangen. Starte Noforgetti neu, dann wird aus dem Aufgenommenen eine Notiz.",
    )
}

/// Everything that lives on the recorder thread.
struct Engine {
    dir: PathBuf,
    clock: Arc<Clock>,
    mute: Arc<Mute>,
    events: Sender<Event>,
    receiving: Arc<AtomicBool>,
    announced: bool,
    mic: Track,
    system: Track,
    devices: Option<devices::Devices>,
    fake: Option<Fake>,
    monitor: monitor::SilenceMonitor,
    stillness: monitor::Stillness,
    pause_mentioned: bool,
    session: Session,
    max_seconds: f64,
    /// When writing failed last.
    write_failed: Option<Instant>,
    last_flush: Instant,
}

impl Engine {
    fn new(dir: &Path, o: Options, clock: Arc<Clock>, mute: Arc<Mute>, events: Sender<Event>, receiving: Arc<AtomicBool>) -> Result<Self> {
        let open = |name: &str| wav::WavWriter::create(&dir.join(name)).with_context(|| format!("{} {}", crate::i18n::t("Cannot write:", "Lässt sich nicht schreiben:"), dir.join(name).display()));
        let (mut mic, mut system) = (Track::new(open("mic.wav")?), Track::new(open("system.wav")?));
        let session = Session::new(&o.title, o.app.clone(), o.decision, session::unix_now());
        session.save(dir)?;
        let (mut devices, mut fake) = (None, None);
        if let Some(source) = &o.fake_audio {
            let mut inputs = Vec::new();
            for (track, name, mute) in [(&mut mic, "mic.wav", mute.clone()), (&mut system, "system.wav", Arc::default())] {
                // A missing side is silence, like a call where only one side speaks.
                let (rate, samples) = read_any_wav(&source.join(name)).unwrap_or((RATE, Vec::new()));
                let src = Source::with_mute(clock.clone(), rate, mute);
                track.sources.push(src.clone());
                inputs.push((src, rate, samples));
            }
            fake = Some(Fake { pos: vec![0; inputs.len()], inputs });
        } else {
            let mic_src = Source::with_mute(clock.clone(), RATE, mute.clone());
            mic.sources.push(mic_src.clone());
            let mut slots = vec![devices::Slot::new(Side::Mic, devices::Want::Mic(o.microphone.clone()), mic_src)];
            if std::env::var_os(NO_MICROPHONE_VAR).is_some_and(|v| !v.is_empty()) {
                slots.clear();
            }
            for want in system::wants(&o.playback) {
                let src = Source::new(clock.clone(), RATE);
                system.sources.push(src.clone());
                slots.push(devices::Slot::new(Side::System, want, src));
            }
            devices = devices::Devices::open(slots, &events)?;
            // A recording without any device is an error now, not an hour of silence.
            if devices.is_none() {
                bail!(crate::i18n::t(
                    "No microphone and no speaker found. Plug one in and start the recording again.",
                    "Kein Mikrofon und kein Lautsprecher gefunden. Schließ eins an und starte die Aufnahme noch einmal."
                ));
            }
            clock.restart();
            // What the first device delivered while the others were still opening predates the clock.
            for src in mic.sources.iter().chain(&system.sources) {
                src.reset();
            }
        }
        let now = Instant::now();
        Ok(Self {
            dir: dir.to_owned(),
            clock,
            mute,
            events,
            receiving,
            announced: false,
            mic,
            system,
            devices,
            fake,
            monitor: Default::default(),
            stillness: Default::default(),
            pause_mentioned: false,
            session,
            max_seconds: o.max_hours.clamp(0.0, 24.0) as f64 * 3600.0,
            write_failed: None,
            last_flush: now,
        })
    }

    fn run(mut self, ctl: Receiver<Cmd>) -> Result<Option<Tracks>> {
        keep_awake(true); // ends with this thread
        loop {
            match ctl.recv_timeout(TICK) {
                Ok(Cmd::Pause) => {
                    keep_awake(false);
                    self.paused();
                }
                Ok(Cmd::Resume) => {
                    keep_awake(true);
                    self.session.end_pause(session::unix_now());
                    self.save_session();
                }
                Ok(Cmd::Title(t)) => {
                    self.session.title = t;
                    self.save_session();
                }
                Ok(Cmd::People(people)) => {
                    self.session.people = people;
                    self.save_session();
                }
                Ok(Cmd::Decision(d)) => {
                    self.session.decision = d;
                    self.save_session();
                }
                Ok(Cmd::Devices(microphone, playback)) => {
                    if let Some(devices) = &self.devices {
                        devices.change(devices::Want::Mic(microphone), system::wants(&playback));
                    }
                }
                Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => return self.finish().map(Some),
                Ok(Cmd::Discard) => return Ok(None),
                Ok(Cmd::Abort) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {
                    self.tick();
                    if self.note_sleep() > OVER_AFTER {
                        log::info!("recording ended: the computer slept for hours");
                        return self.finish().map(Some);
                    }
                    if self.clock.paused_for() > OVER_AFTER {
                        log::info!("recording ended: it was paused for hours");
                        // Nobody came back to it: the call ended where the pause began.
                        self.session.pauses.pop();
                        return self.finish().map(Some);
                    }
                    if self.clock.active() >= self.max_seconds {
                        log::info!("recording stopped by itself after the maximum length");
                        let tracks = self.finish()?;
                        let _ = self.events.send(Event::MaxLength);
                        return Ok(Some(tracks));
                    }
                }
            }
        }
    }

    fn paused(&mut self) {
        self.session.begin_pause(self.clock.active(), session::unix_now());
        self.save_session();
        let _ = self.events.send(Event::Levels { mic: 0.0, system: 0.0 });
    }

    fn save_session(&mut self) {
        self.session.updated = session::unix_now();
        self.session.audio_seconds = self.clock.active();
        if let Err(e) = self.session.save(&self.dir) {
            log::warn!("session.json not saved: {e:#}");
        }
    }

    fn tick(&mut self) {
        let active = self.clock.active();
        if let Some(fake) = &mut self.fake {
            fake.feed(active);
        }
        self.write(false);

        let announce = !self.announced && [&self.mic, &self.system].iter().any(|t| t.sources.iter().any(|s| s.received()));
        if announce {
            self.announced = true;
            self.receiving.store(true, Ordering::Relaxed);
            let _ = self.events.send(Event::Receiving);
        }

        let mut changes = Vec::new();
        monitor::flip(&mut self.pause_mentioned, self.clock.paused_for() >= monitor::PAUSED_AFTER, Warning::Paused, &mut changes);
        if !self.clock.is_paused() {
            let (mic, system) = (self.mic.take_stats(), self.system.take_stats());
            let _ = self.events.send(Event::Levels { mic: mic.rms, system: system.rms });
            if system.peak > monitor::SILENCE_PEAK {
                OTHERS_HEARD.store(milliseconds(), Ordering::Relaxed);
            }
            // Warnings start counting when audio really arrives, not when the devices are opened.
            if self.announced {
                if self.mute.is_on() {
                    self.monitor.microphone_off(active);
                }
                changes.extend(self.monitor.update(active, mic.peak, system.peak, crate::detect::microphone_blocked, crate::detect::system_audio_blocked));
                changes.extend(self.stillness.update(active, mic.rms, system.rms));
            }
        }
        for change in changes {
            let _ = self.events.send(match change {
                monitor::Change::Started(w) => Event::Warning(w),
                monitor::Change::Ended(w) => Event::WarningEnded(w),
            });
        }

        if self.last_flush.elapsed() >= FLUSH_EVERY {
            self.last_flush = Instant::now();
            for t in [&mut self.mic, &mut self.system] {
                if let Err(e) = t.flush_header() {
                    log::warn!("header not updated: {e}");
                }
            }
            self.save_session();
        }
    }

    /// Puts the time the computer slept into the session as a pause; returns the longest one in seconds.
    fn note_sleep(&mut self) -> f64 {
        let slept = self.clock.take_sleep();
        for &(at, seconds) in &slept {
            self.session.slept(at, seconds, session::unix_now());
            self.save_session();
        }
        slept.iter().fold(0.0, |longest, &(_, seconds)| longest.max(seconds))
    }

    fn write(&mut self, finish: bool) {
        for t in [&mut self.mic, &mut self.system] {
            if let Err(e) = t.advance(&self.clock, finish) {
                log::warn!("writing audio failed: {e}");
                // Said once, and again when it had worked for a while in between.
                if self.write_failed.replace(Instant::now()).is_none_or(|last| last.elapsed() > Duration::from_secs(60)) {
                    let _ = self.events.send(Event::WriteFailed(cannot_save(&e)));
                }
            }
        }
    }

    /// Closes the devices, pads both tracks to the end of the clock, finalises the files.
    fn finish(&mut self) -> Result<Tracks> {
        if let Some(devices) = self.devices.take() {
            devices.close();
        }
        let duration = self.clock.active();
        self.note_sleep();
        self.write(true);
        for t in [&mut self.mic, &mut self.system] {
            t.flush_header()?;
        }
        let now = session::unix_now();
        self.session.end_pause(now);
        self.session.state = State::Stopped;
        self.session.ended = Some(now);
        self.save_session();
        log::info!("recording finished after {duration:.0} s");
        Ok(Tracks { mic: self.dir.join("mic.wav"), system: self.dir.join("system.wav"), duration, pauses: self.session.pauses.clone() })
    }
}

/// Asks the system not to go to sleep by itself: in a long call nobody touches the keyboard. The screen may still turn
/// off. Belongs to the calling thread and ends with it.
fn keep_awake(on: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        // SAFETY: takes flags only.
        if unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) } == 0 {
            log::warn!("the computer cannot be kept awake");
        }
    }
    #[cfg(target_os = "macos")]
    {
        thread_local!(static AWAKE: std::cell::RefCell<Option<crate::mac::KeepAwake>> = const { std::cell::RefCell::new(None) });
        AWAKE.with_borrow_mut(|awake| *awake = on.then(|| crate::mac::KeepAwake::new("Noforgetti records a call")));
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = on;
}

/// Test mode: the WAV files of `NOFORGETTI_FAKE_AUDIO` as the two devices.
struct Fake {
    inputs: Vec<(Arc<Source>, u32, Vec<f32>)>,
    pos: Vec<usize>,
}

impl Fake {
    /// Pushes what a real device would have delivered by now. By the clock rather than by counting ticks: a
    /// busy machine oversleeps, and fixed chunks would then fall behind and get padded with silence.
    fn feed(&mut self, active: f64) {
        for ((src, rate, samples), pos) in self.inputs.iter().zip(&mut self.pos) {
            let due = ((active * *rate as f64) as usize).min(samples.len());
            if *pos < due {
                src.push(&samples[*pos..due]);
                *pos = due;
            }
        }
    }
}

/// Any PCM WAV (mono or stereo, 16-bit or float) as mono samples at its own rate.
fn read_any_wav(path: &Path) -> Result<(u32, Vec<f32>)> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("{} {}", crate::i18n::t("Cannot read the recording:", "Die Aufnahme ist nicht zu lesen:"), path.display()))?;
    let spec = r.spec();
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap_or(0.0)).collect(),
        hound::SampleFormat::Int => {
            let scale = (1u64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap_or(0) as f32 / scale).collect()
        }
    };
    let mut mono = Vec::new();
    devices::downmix(&interleaved, spec.channels as usize, &mut mono, |s| s);
    Ok((spec.sample_rate, mono))
}

#[cfg(test)]
mod tests;
