//! Opening audio devices by name and keeping them open: when the headset is unplugged or the default
//! device changes in the middle of a call, the recording goes on on the new device.

use super::track::Source;
use super::{Event, Side, system};
use anyhow::{Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// How often the devices are looked at: whether the default changed, or a device went. One that broke is seen at `LOOK`.
const CHECK_EVERY: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(100);

/// How long the start of a recording waits for a second device while one is open, and for any at all.
const OPEN_WITH_ONE: Duration = Duration::from_secs(3);
const OPEN_AT_ALL: Duration = Duration::from_secs(10);
/// How long the end of a recording waits for the devices.
const CLOSE: Duration = Duration::from_secs(2);

/// How much sound Windows keeps for us. The default is 20 ms: a computer that is busy for a moment (a note being
/// written, a build, an update) then loses words. The size costs nothing, sound still comes every 10 ms.
const BUFFER_SECONDS: u32 = 1;

/// Seconds after a device is lost until the next one is opened: the system needs a moment to name its new default.
const REOPEN_AFTER: f64 = 0.3;

/// Seconds between tries while a device does not open.
const RETRY: f64 = 0.9;

/// Which device a slot wants. Names match by "contains", ignoring case.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// A microphone; empty = the default (Windows: the communications default).
    Mic(String),
    /// A playback device, recorded as loopback; empty = the default.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Output(String),
    /// Windows: the communications playback device, only if it is not the default one.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    CommsOutput,
    /// Windows: the playback device a call app uses, if it is neither of the two.
    /// With the name of the device the user chose, if they did: that one is recorded anyway.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    CallOutput(String),
    /// Windows: no further device, because the user chose one.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Nothing,
    /// macOS: whatever is played, on all devices.
    #[cfg(target_os = "macos")]
    Everything,
}

/// Keeps each device open on a thread of its own: a driver that hangs while a headset connects holds up neither the
/// other device nor the writing nor the end of the recording.
pub struct Devices {
    /// They tell a thread which device it is to have from now on. Dropped, they end the threads.
    wanted: Vec<(Side, Sender<Want>)>,
    closed: Receiver<()>,
}

impl Devices {
    /// Opens the devices. None when not a single one is there; one that shows up later is still taken.
    pub fn open(slots: Vec<Slot>, events: &Sender<Event>) -> Result<Option<Self>> {
        let ((ready_tx, ready), (closed_tx, closed)) = (channel(), channel());
        let mut wanted = Vec::new();
        for slot in slots {
            let (side, (want_tx, wants)) = (slot.side, channel());
            let (ready, closed, events) = (ready_tx.clone(), closed_tx.clone(), events.clone());
            std::thread::Builder::new().name("audio device".into()).spawn(move || {
                slot.run(&wants, &ready, &events);
                let _ = closed.send(());
            })?;
            wanted.push((side, want_tx));
        }
        drop(ready_tx);
        // The slower one (a webcam takes seconds) joins the recording when it is there.
        let (began, mut any, mut answers) = (Instant::now(), false, 0);
        while answers < wanted.len() && began.elapsed() < if any { OPEN_WITH_ONE } else { OPEN_AT_ALL } {
            match ready.recv_timeout(LOOK) {
                Ok(open) => (any, answers) = (any | open, answers + 1),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Ok(any.then_some(Self { wanted, closed }))
    }

    /// The user chose other devices while it records. Each goes on until the new one runs.
    pub fn change(&self, mic: Want, playback: Vec<Want>) {
        let (mut mic, mut playback) = (Some(mic), playback.into_iter());
        for (side, tx) in &self.wanted {
            if let Some(want) = if *side == Side::Mic { mic.take() } else { playback.next() } {
                let _ = tx.send(want);
            }
        }
    }

    /// Closes them; one that hangs is left to itself after a moment.
    pub fn close(mut self) {
        let (began, devices) = (Instant::now(), std::mem::take(&mut self.wanted).len());
        for _ in 0..devices {
            if self.closed.recv_timeout(CLOSE.saturating_sub(began.elapsed())).is_err() {
                log::warn!("an audio device does not close");
                return;
            }
        }
    }
}

pub struct Slot {
    side: Side,
    want: Want,
    source: Arc<Source>,
    open: Option<(cpal::Stream, String)>,
    /// The tap `open` records from. It goes after the stream (fields are dropped in this order).
    #[cfg(target_os = "macos")]
    tap: Option<Tapped>,
    /// Samples a second and channels of a playback device when it was opened.
    format: Option<(u32, u16)>,
    /// The number of the stream whose sound counts. While another device opens, the old one keeps recording.
    live: Arc<AtomicU32>,
    opened: u32,
    errored: Arc<AtomicBool>,
    /// Discontinuities the device reported: logged once at the end instead of each time.
    glitches: Arc<AtomicU32>,
    ever_opened: bool,
    /// The open device was taken because a call app uses it. It stays when the app falls silent for a moment.
    following: bool,
    retry_at: f64,
    /// Counts the pieces of sound the device delivered.
    beats: Arc<AtomicU32>,
    pulse: Pulse,
    /// Set by a microphone's stream whenever it delivers anything but digital silence.
    sounded: Arc<AtomicBool>,
    mute: Deaf,
    /// The device that was open last.
    last: String,
}

/// Notices a microphone that is open but delivers nothing any more (a hung driver, some headsets after standby). A
/// working one always delivers, silence too. Each time in vain it waits twice as long, so a device that needs its time
/// is not opened over and over.
struct Pulse {
    beats: u32,
    since: f64,
    patience: f64,
}

impl Default for Pulse {
    fn default() -> Self {
        Self { beats: 0, since: 0.0, patience: 5.0 }
    }
}

impl Pulse {
    fn stopped(&mut self, beats: u32, now: f64) -> bool {
        if beats != self.beats {
            *self = Self { beats, since: now, ..Self::default() };
        } else if now - self.since >= self.patience {
            (self.since, self.patience) = (now, (self.patience * 2.0).min(60.0));
            return true;
        }
        false
    }
}

/// A tap that is being recorded from, and what is known about it.
#[cfg(target_os = "macos")]
struct Tapped {
    _tap: crate::coreaudio::Tap,
    /// Where the Mac played when it was made.
    output: Option<crate::coreaudio::Output>,
    /// Set by the stream whenever it delivers anything but digital silence.
    sounded: Arc<AtomicBool>,
    deaf: Deaf,
}

/// Notices a device that delivers nothing but zeros: a tap although a program plays (macOS sometimes leaves one like that
/// for minutes), a microphone after the headset came back or the laptop was closed. Only a new stream hears again. A
/// switch on the headset looks the same, so each time in vain it waits twice as long.
struct Deaf {
    since: f64,
    patience: f64,
}

impl Default for Deaf {
    fn default() -> Self {
        Self { since: 0.0, patience: Self::FIRST }
    }
}

impl Deaf {
    const FIRST: f64 = 10.0;

    fn is_it(&mut self, now: f64, sounded: bool, plays: impl FnOnce() -> bool) -> bool {
        if sounded {
            *self = Self { since: now, patience: Self::FIRST };
        } else if now - self.since >= self.patience {
            self.since = now;
            if plays() {
                self.patience = (self.patience * 2.0).min(600.0);
                return true;
            }
        }
        false
    }
}

/// What `refresh` found.
struct Switched {
    side: Side,
    name: String,
}

impl Slot {
    pub fn new(side: Side, want: Want, source: Arc<Source>) -> Self {
        Self { side, want, source, open: None, #[cfg(target_os = "macos")] tap: None, format: None, live: Default::default(), opened: 0, errored: Default::default(), glitches: Default::default(), ever_opened: false, following: false, retry_at: 0.0, beats: Default::default(), pulse: Default::default(), sounded: Default::default(), mute: Default::default(), last: String::new() }
    }

    /// Opens the device, says whether that worked, and looks after it until nobody can want another one any more.
    fn run(mut self, wants: &Receiver<Want>, ready: &Sender<bool>, events: &Sender<Event>) {
        let host = cpal::default_host();
        let began = Instant::now();
        let mut looked = None::<Instant>;
        let mut default = None;
        loop {
            let now = began.elapsed().as_secs_f64();
            // Sound goes to a new default at once, and until it is recorded there, words go missing: up to a second at the
            // regular check. A call may also stay on the old one, which another slot takes over in the same moment. Windows
            // changes its default and the one for calls one after the other. Asking for both is cheap.
            let moved = (matches!(&self.want, Want::Output(name) if name.trim().is_empty()) || matches!(self.want, Want::CommsOutput | Want::CallOutput(_))) && {
                let is = (host.default_output_device().and_then(|d| d.id().ok()), system::default_name(false, true));
                default.replace(is.clone()).is_some_and(|was| was != is)
            };
            if moved || looked.is_none_or(|l| l.elapsed() >= CHECK_EVERY) || self.is_urgent(now) {
                // A driver that panics while its device comes or goes must not end the recording: this device is opened
                // again.
                let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.refresh(&host, now)));
                if let Some(s) = found.unwrap_or_else(|_| self.crashed(now)) {
                    log::info!("recording continues on another device ({:?})", s.side);
                    let _ = events.send(Event::DeviceSwitched { side: s.side, name: s.name });
                }
                if looked.replace(Instant::now()).is_none() {
                    // Only the start of the recording waits for this; later nobody hears it.
                    let _ = ready.send(self.open.is_some());
                }
            }
            match wants.recv_timeout(LOOK) {
                Ok(want) if want == self.want => {}
                Ok(want) => (self.want, self.following, self.retry_at, looked) = (want, false, 0.0, None),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        // The glitches it reported and the silence put in where it delivered nothing, so the log of every call shows
        // whether sound went missing (a microphone fills nothing; a loopback only while the PC plays nothing).
        log::info!("audio ({:?}): {} glitches, {:.1} s filled with silence", self.side, self.glitches.load(Ordering::Relaxed), self.source.filled_seconds());
    }

    /// The device just broke, or another one is due after that: look now instead of at the next regular check.
    fn is_urgent(&self, now: f64) -> bool {
        self.errored.load(Ordering::Relaxed) || (self.open.is_none() && self.ever_opened && now >= self.retry_at)
    }

    /// A driver panicked in `refresh`. It may have been that of another device that was only looked at, so what runs goes
    /// on; a stream that died with it reports that itself.
    fn crashed(&mut self, now: f64) -> Option<Switched> {
        log::warn!("an audio driver crashed ({:?})", self.side);
        self.retry_at = now + 2.0;
        None
    }

    /// Looks at the devices again (call about once a second, with wall-clock seconds): opens the wanted
    /// device, or moves to another one when the old is gone, broke, or is no longer the default.
    fn refresh(&mut self, host: &cpal::Host, now: f64) -> Option<Switched> {
        #[cfg(target_os = "macos")]
        if matches!(self.want, Want::Everything) {
            return self.refresh_tap(host, now);
        }
        if self.errored.swap(false, Ordering::Relaxed) && self.open.take().is_some() {
            self.retry_at = now + REOPEN_AFTER;
        }
        // Only a microphone: a loopback is also silent while the PC plays nothing.
        if self.open.is_some() && matches!(self.want, Want::Mic(_)) && self.pulse.stopped(self.beats.load(Ordering::Relaxed), now) {
            log::warn!("the microphone delivers nothing any more, opening it again");
            self.open = None;
        }
        if self.open.is_some() && matches!(self.want, Want::Mic(_)) && self.mute.is_it(now, self.sounded.swap(false, Ordering::Relaxed), || true) {
            log::info!("the microphone delivers only zeros, opening it again");
            self.open = None;
        }
        if now < self.retry_at {
            return None;
        }
        let held = self.open.as_ref().filter(|_| self.following).map(|(_, name)| name.as_str());
        let (desired, following) = resolve(host, &self.want, held);
        self.following = following;
        match (&self.open, desired) {
            (Some((_, current)), Some((device, name))) if *current == name && !self.has_changed(&device) => None,
            (_, Some((device, name))) => {
                // The old device goes on until the new one runs (a webcam takes seconds to open), and stays when the
                // new one does not open.
                match self.open_device(&device) {
                    Ok(stream) => {
                        log::info!("audio device opened ({:?})", self.side);
                        let same = std::mem::replace(&mut self.last, name.clone()) == name;
                        self.open = Some((stream, name.clone()));
                        // Whatever the replaced device reported last is not about this one.
                        self.errored.store(false, Ordering::Relaxed);
                        let switched = (self.ever_opened && !same).then(|| Switched { side: self.side, name });
                        self.ever_opened = true;
                        self.pulse.since = now;
                        self.mute.since = now;
                        switched
                    }
                    Err(e) => {
                        log::warn!("could not open audio device ({:?}): {e:#}", self.side);
                        self.retry_at = now + if self.open.is_some() { 2.0 } else { RETRY };
                        None
                    }
                }
            }
            // The optional second and third device are the same as the default now: record it once only.
            (Some(_), None) if matches!(self.want, Want::CommsOutput | Want::CallOutput(_) | Want::Nothing) => {
                self.open = None;
                None
            }
            // Nothing wanted is there (no default device at all): keep what runs until it fails.
            _ => {
                self.retry_at = now + RETRY;
                None
            }
        }
    }

    /// `refresh` for the tap: it is made anew when it broke, when the Mac plays on another device or in another format
    /// (AirPods go over to telephone sound for a call), and when it has gone deaf. The old one goes on until then.
    #[cfg(target_os = "macos")]
    fn refresh_tap(&mut self, host: &cpal::Host, now: f64) -> Option<Switched> {
        if self.errored.swap(false, Ordering::Relaxed) && self.open.take().is_some() {
            self.tap = None;
            self.retry_at = now + REOPEN_AFTER;
        }
        if now < self.retry_at {
            return None;
        }
        let output = crate::coreaudio::default_output();
        let mut patience = Deaf::FIRST;
        if let Some(t) = self.tap.as_mut().filter(|_| self.open.is_some()) {
            let deaf = t.deaf.is_it(now, t.sounded.swap(false, Ordering::Relaxed), || crate::coreaudio::clients().iter().any(|c| c.plays));
            if !deaf && t.output == output {
                return None;
            }
            if deaf {
                log::info!("nothing but silence from the Mac although something plays, listening anew");
                patience = t.deaf.patience;
            }
        }
        let opened = crate::coreaudio::Tap::open().and_then(|tap| {
            let id = cpal::DeviceId::new(cpal::HostId::CoreAudio, tap.uid.clone());
            // It is there a moment after it was made.
            let device = (0..20).find_map(|n| {
                std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 50 }));
                host.device_by_id(&id)
            });
            let device = device.ok_or_else(|| anyhow!("the tap's device is not there"))?;
            let sounded = Arc::new(AtomicBool::new(false));
            Ok((self.open_with(&device, false, Some(sounded.clone()))?, tap, sounded))
        });
        match opened {
            Ok((stream, tap, sounded)) => {
                log::info!("audio device opened ({:?})", self.side);
                let name = output.as_ref().map(|o| o.name.clone()).unwrap_or_default();
                let moved = self.tap.as_ref().is_some_and(|t| t.output.as_ref().map(|o| &o.name) != output.as_ref().map(|o| &o.name));
                self.open = Some((stream, name.clone()));
                self.tap = Some(Tapped { _tap: tap, output, sounded, deaf: Deaf { since: now, patience } });
                self.errored.store(false, Ordering::Relaxed);
                self.ever_opened = true;
                (moved && !name.is_empty()).then_some(Switched { side: self.side, name })
            }
            Err(e) => {
                log::warn!("what the Mac plays cannot be recorded: {e:#}");
                self.retry_at = now + if self.open.is_some() { 2.0 } else { RETRY };
                None
            }
        }
    }

    /// The playback device runs in another format than it was opened in (a headset that went over to telephone sound, the
    /// setting in Windows): what it plays may no longer arrive, and nothing says so. A microphone is noticed by its pulse.
    fn has_changed(&self, device: &cpal::Device) -> bool {
        let Some(format) = self.format.filter(|_| !matches!(self.want, Want::Mic(_))) else { return false };
        let changed = device.default_output_config().is_ok_and(|now| (now.sample_rate(), now.channels()) != format);
        if changed {
            log::info!("the playback device changed its format, opening it again");
        }
        changed
    }

    /// With the long buffer, or with the driver's own if it refuses that.
    fn open_device(&mut self, device: &cpal::Device) -> Result<cpal::Stream> {
        self.open_with(device, cfg!(windows), None).or_else(|e| {
            if !cfg!(windows) {
                return Err(e);
            }
            log::warn!("audio device refused the long buffer ({:?}): {e:#}", self.side);
            self.open_with(device, false, None)
        })
    }

    /// `sounded` is set as soon as the device delivers anything but digital silence.
    fn open_with(&mut self, device: &cpal::Device, long_buffer: bool, sounded: Option<Arc<AtomicBool>>) -> Result<cpal::Stream> {
        // The tap is a device to record from, like a microphone.
        let output = !matches!(self.want, Want::Mic(_)) && sounded.is_none();
        let sounded = sounded.unwrap_or_else(|| self.sounded.clone());
        // An input stream on an output device is WASAPI loopback: everything the PC plays.
        let cfg = if output { device.default_output_config()? } else { device.default_input_config()? };
        let rate = cfg.sample_rate();
        let channels = cfg.channels() as usize;
        self.opened += 1;
        let id = self.opened;
        let (source, live, errored, glitches) = (self.source.clone(), self.live.clone(), self.errored.clone(), self.glitches.clone());
        let alive = self.live.clone();
        let beats = self.beats.clone();
        let on_error = move |e: cpal::Error| {
            // An old stream that is being replaced has nothing more to say.
            if alive.load(Ordering::Relaxed) > id {
                return;
            }
            if breaks_stream(e.kind()) {
                log::warn!("audio stream error: {e}");
                errored.store(true, Ordering::Relaxed);
            } else if e.kind() == cpal::ErrorKind::Xrun {
                glitches.fetch_add(1, Ordering::Relaxed);
            }
        };
        let mut mono = Vec::new();
        let mut stream_config: cpal::StreamConfig = cfg.clone().into();
        if long_buffer {
            stream_config.buffer_size = cpal::BufferSize::Fixed(rate * BUFFER_SECONDS);
        }
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                stream_config,
                move |data: &[f32], info: &cpal::InputCallbackInfo| if live.load(Ordering::Relaxed) == id {
                    if data.iter().any(|s| *s != 0.0) { sounded.store(true, Ordering::Relaxed); }
                    beats.fetch_add(1, Ordering::Relaxed); feed(&source, data, channels, late(info, data.len() / channels.max(1), rate), &mut mono, |s| s)
                },
                on_error,
                None,
            )?,
            cpal::SampleFormat::I16 => device.build_input_stream(
                stream_config,
                move |data: &[i16], info: &cpal::InputCallbackInfo| if live.load(Ordering::Relaxed) == id {
                    if data.iter().any(|s| *s != 0) { sounded.store(true, Ordering::Relaxed); }
                    beats.fetch_add(1, Ordering::Relaxed); feed(&source, data, channels, late(info, data.len() / channels.max(1), rate), &mut mono, |s| s as f32 / 32768.0) },
                on_error,
                None,
            )?,
            cpal::SampleFormat::I32 => device.build_input_stream(
                stream_config,
                move |data: &[i32], info: &cpal::InputCallbackInfo| if live.load(Ordering::Relaxed) == id {
                    if data.iter().any(|s| *s != 0) { sounded.store(true, Ordering::Relaxed); }
                    beats.fetch_add(1, Ordering::Relaxed); feed(&source, data, channels, late(info, data.len() / channels.max(1), rate), &mut mono, |s| s as f32 / 2_147_483_648.0) },
                on_error,
                None,
            )?,
            f => return Err(anyhow!("unsupported sample format {f:?}")),
        };
        stream.play()?;
        self.source.set_rate(rate);
        self.live.store(id, Ordering::Relaxed);
        self.format = Some((rate, cfg.channels()));
        Ok(stream)
    }
}

/// Whether a stream error means the stream is gone and the device must be opened again. A rerouted stream,
/// a glitch (WASAPI flags a discontinuity on many headsets, during a Teams call several times a second) or
/// refused real-time priority all leave the stream running: reopening for those lost two of every three
/// seconds of a call (Dec 2026).
pub fn breaks_stream(kind: cpal::ErrorKind) -> bool {
    !matches!(kind, cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied)
}

/// How long ago the last frame of a piece was recorded.
fn late(info: &cpal::InputCallbackInfo, frames: usize, rate: u32) -> f64 {
    let t = info.timestamp();
    let age = t.callback.duration_since(t.capture).as_secs_f64();
    // Never more than the buffer holds: a driver without a proper clock must not move the sound.
    (age - frames as f64 / rate as f64).clamp(0.0, BUFFER_SECONDS as f64 + 0.1)
}

fn feed<T: Copy>(source: &Source, data: &[T], channels: usize, late: f64, mono: &mut Vec<f32>, f: impl Fn(T) -> f32) {
    downmix(data, channels, mono, f);
    source.push_late(mono, late);
}

pub fn downmix<T: Copy>(data: &[T], channels: usize, out: &mut Vec<f32>, f: impl Fn(T) -> f32) {
    out.clear();
    out.extend(data.chunks(channels.max(1)).map(|frame| frame.iter().map(|&s| f(s)).sum::<f32>() / channels.max(1) as f32));
}

fn name_of(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|d| d.name().to_owned())
}

fn find(devices: impl Iterator<Item = cpal::Device>, name: &str, exact: bool) -> Option<(cpal::Device, String)> {
    let lower = name.to_lowercase();
    devices.filter_map(|d| name_of(&d).map(|n| (d, n))).find(|(_, n)| if exact { n == name } else { n.to_lowercase().contains(&lower) })
}

/// The device to record from now, and whether it was taken because a call app uses it. `held`: the open device, if it
/// was taken for that reason.
fn resolve(host: &cpal::Host, want: &Want, held: Option<&str>) -> (Option<(cpal::Device, String)>, bool) {
    let outputs = || host.output_devices().into_iter().flatten();
    match want {
        Want::Mic(name) if name.trim().is_empty() => {
            let default = system::default_name(true, true);
            let used = system::used_by_calls(true);
            if let Some(name) = follow(&used, &[default.as_deref()], held)
                && let Some(found) = find(host.input_devices().into_iter().flatten(), &name, true)
            {
                return (Some(found), true);
            }
        }
        Want::CallOutput(chosen) => {
            let used = system::used_by_calls(false);
            let mut comms = system::default_name(false, true);
            let mut default = host.default_output_device().and_then(|d| name_of(&d));
            if let Some((_, name)) = Some(chosen).filter(|c| !c.is_empty()).and_then(|c| find(outputs(), c, false)) {
                (default, comms) = (Some(name), None);
            }
            let found = follow(&used, &[default.as_deref(), comms.as_deref()], held).and_then(|name| find(outputs(), &name, true));
            let following = found.is_some();
            return (found, following);
        }
        _ => {}
    }
    (resolve_default(host, want), false)
}

/// The device to follow a call app to: one it uses that is not recorded as a default anyway. While the app is silent
/// (`used` empty) the one held so far stays, unless it has become a default.
fn follow(used: &[String], defaults: &[Option<&str>], held: Option<&str>) -> Option<String> {
    let is_default = |name: &str| defaults.contains(&Some(name));
    if used.is_empty() {
        return held.filter(|h| !is_default(h)).map(str::to_owned);
    }
    // A call that uses a default device is recorded there; with several, the one held so far wins over jumping.
    if defaults.len() == 1 && used.iter().any(|u| is_default(u)) {
        return None;
    }
    let others: Vec<&String> = used.iter().filter(|u| !is_default(u)).collect();
    others.iter().find(|u| Some(u.as_str()) == held).or(others.first()).map(|u| u.to_string())
}

fn resolve_default(host: &cpal::Host, want: &Want) -> Option<(cpal::Device, String)> {
    // The device that is the default now, not "the default, whichever that is": Windows ends a stream of the latter the
    // moment another device becomes it, and the old one could not go on until the new one runs.
    let by_default = |d: Option<cpal::Device>| {
        let d = d?;
        let itself = d.id().ok().filter(|_| cfg!(windows)).and_then(|id| host.device_by_id(&id));
        let d = itself.unwrap_or(d);
        name_of(&d).map(|n| (d, n))
    };
    match want {
        Want::Mic(name) | Want::Output(name) => {
            let input = matches!(want, Want::Mic(_));
            let all = || -> Box<dyn Iterator<Item = cpal::Device>> {
                match if input { host.input_devices() } else { host.output_devices() } {
                    Ok(it) => Box::new(it),
                    Err(_) => Box::new(std::iter::empty()),
                }
            };
            if !name.trim().is_empty() {
                // An unplugged named device falls back to the default, as before: a call beats a preference.
                if let Some(found) = find(all(), name.trim(), false) {
                    return Some(found);
                }
            } else if input && let Some(comms) = system::default_name(true, true) {
                if let Some(found) = find(all(), &comms, true) {
                    return Some(found);
                }
            }
            by_default(if input { host.default_input_device() } else { host.default_output_device() })
        }
        Want::CommsOutput => {
            let comms = system::default_name(false, true)?;
            let default = host.default_output_device().and_then(|d| name_of(&d));
            if default.as_deref() == Some(comms.as_str()) {
                return None;
            }
            find(host.output_devices().ok()?, &comms, true)
        }
        Want::CallOutput(_) | Want::Nothing => None,
        #[cfg(target_os = "macos")]
        Want::Everything => None, // see `refresh_tap`
    }
}

/// Listens for a moment to what the Mac plays. That is when macOS asks the user whether this app may.
#[cfg(target_os = "macos")]
pub fn ask_for_system_audio() -> Result<()> {
    let tap = crate::coreaudio::Tap::open()?;
    let host = cpal::default_host();
    let id = cpal::DeviceId::new(cpal::HostId::CoreAudio, tap.uid.clone());
    let device = (0..20).find_map(|_| {
        std::thread::sleep(Duration::from_millis(50));
        host.device_by_id(&id)
    });
    let device = device.ok_or_else(|| anyhow!("the tap's device is not there"))?;
    let config: cpal::StreamConfig = device.default_input_config()?.into();
    let stream = device.build_input_stream(config, |_: &[f32], _: &cpal::InputCallbackInfo| {}, |_| {}, None)?;
    stream.play()?;
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

/// The names of the devices to choose from in the settings.
pub fn list(side: Side) -> Vec<String> {
    let host = cpal::default_host();
    let devices = match side {
        Side::Mic => host.input_devices(),
        Side::System => host.output_devices(),
    };
    let mut names: Vec<String> = devices.into_iter().flatten().filter_map(|d| name_of(&d)).collect();
    #[cfg(target_os = "macos")]
    names.retain(|name| !system::is_made_up(name));
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::ErrorKind::*;

    #[test]
    fn the_recording_follows_the_devices_a_call_app_uses() {
        let used = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mic = |u: &[&str], held| follow(&used(u), &[Some("Laptop")], held);
        assert_eq!(mic(&[], None), None, "no call: the default");
        assert_eq!(mic(&["Laptop"], None), None);
        assert_eq!(mic(&["Headset"], None).as_deref(), Some("Headset"), "Teams is set to the headset");
        assert_eq!(mic(&[], Some("Headset")).as_deref(), Some("Headset"), "the app let go for a moment");
        assert_eq!(mic(&["Laptop"], Some("Headset")), None, "changed back in the app");
        assert_eq!(mic(&["Headset", "Laptop"], None), None, "two programs: the default wins");
        let out = |u: &[&str], held| follow(&used(u), &[Some("Speakers"), Some("Speakers")], held);
        assert_eq!(out(&["Speakers"], None), None, "recorded as the default already");
        assert_eq!(out(&["Speakers", "Headset"], None).as_deref(), Some("Headset"));
        assert_eq!(out(&["Monitor", "Headset"], Some("Headset")).as_deref(), Some("Headset"), "no jumping");
    }

    #[test]
    fn a_deaf_tap_is_noticed_and_silence_does_not_wear_it_out() {
        let mut deaf = Deaf { since: 0.0, patience: Deaf::FIRST };
        assert!(!(1..60).any(|t| deaf.is_it(t.into(), t % 9 == 0, || true)), "it hears");
        assert!(!(60..200).any(|t| deaf.is_it(t.into(), false, || false)), "nobody plays anything");
        let anew = (200..1000).filter(|t| deaf.is_it((*t).into(), false, || true)).count();
        assert!((4..=7).contains(&anew), "a program that plays silence all day: {anew}");
        assert!(!deaf.is_it(1000.0, true, || true));
        assert!(deaf.is_it(1010.0, false, || true), "it had heard something, so it is watched closely again");
    }

    #[test]
    fn glitches_keep_the_stream_and_a_lost_device_reopens_it() {
        for kind in [Xrun, DeviceChanged, RealtimeDenied] {
            assert!(!breaks_stream(kind), "{kind:?}");
        }
        for kind in [DeviceNotAvailable, StreamInvalidated, BackendError, Other] {
            assert!(breaks_stream(kind), "{kind:?}");
        }
    }
}
