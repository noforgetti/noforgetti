//! One track on disk (microphone or "the others") fed by one or more sources, aligned to the wall clock.
//!
//! The rule that keeps the two tracks in step: every sample on disk stands for a place on the recording
//! clock. A device that delivers nothing (WASAPI loopback while the PC is silent, an unplugged headset)
//! is filled with silence by the clock instead of making its track shorter than the other.

use super::RATE;
use crate::hardware::since_boot;
use super::wav::WavWriter;
use std::sync::Mutex;

/// How far the file may lag behind the clock before silence is added for a quiet source. On a busy computer sound
/// arrives up to a second late, all at once (`devices::BUFFER_SECONDS`), and padding too eagerly would push it later
/// than it was.
const LAG: f64 = 1.3;

/// How far, in samples (200 ms), a device may be off the clock before its track is put right.
const SLIP: i64 = RATE as i64 / 5;

/// Below this peak (-50 dB) nobody speaks.
const QUIET: f32 = 0.003;

/// Time since the recording began, without the time it was paused. Tests drive it by hand.
pub struct Clock {
    time: Time,
    state: Mutex<PauseState>,
}

enum Time {
    /// `since_boot` when the recording began.
    Real(Mutex<f64>),
    /// The tests turn this one by hand.
    #[cfg_attr(not(test), allow(dead_code))]
    Manual(Mutex<f64>),
}

#[derive(Default)]
struct PauseState {
    total: f64,
    since: Option<f64>,
    /// The clock at the last look, to notice that the computer slept.
    last: Option<f64>,
    /// How long it slept, and where in the recording, until `take_sleep` fetches it.
    slept: Vec<(f64, f64)>,
}

/// The recorder looks at the clock several times a second; a jump this big between two looks means the
/// computer slept. That time is left out like a pause: the call did not go on, and filling it with silence
/// would write hours of nothing in one go.
const ASLEEP: f64 = 30.0;

impl Clock {
    pub fn real() -> Self {
        Self { time: Time::Real(Mutex::new(since_boot())), state: Mutex::default() }
    }

    /// Starts counting from now: opening the devices can take a second, which is not part of the call.
    pub fn restart(&self) {
        if let Time::Real(start) = &self.time {
            *start.lock().unwrap() = since_boot();
        }
    }

    #[cfg(test)]
    pub fn manual() -> Self {
        Self { time: Time::Manual(Mutex::new(0.0)), state: Mutex::default() }
    }

    #[cfg(test)]
    pub fn advance(&self, seconds: f64) {
        if let Time::Manual(t) = &self.time {
            *t.lock().unwrap() += seconds;
        }
    }

    fn now(&self) -> f64 {
        match &self.time {
            Time::Real(start) => since_boot() - *start.lock().unwrap(),
            Time::Manual(t) => *t.lock().unwrap(),
        }
    }

    /// Seconds of recording so far; stands still while paused.
    pub fn active(&self) -> f64 {
        let now = self.now();
        let mut s = self.state.lock().unwrap();
        if let Some(last) = s.last.filter(|&last| now - last > ASLEEP && s.since.is_none()) {
            log::info!("the computer slept for {:.0} s during the recording; that time is left out", now - last);
            let at = last - s.total;
            s.total += now - last;
            s.slept.push((at, now - last));
        }
        s.last = Some(now);
        now - s.total - s.since.map_or(0.0, |p| now - p)
    }

    pub fn pause(&self) {
        let now = self.now();
        self.state.lock().unwrap().since.get_or_insert(now);
    }

    pub fn resume(&self) {
        let now = self.now();
        let mut s = self.state.lock().unwrap();
        if let Some(p) = s.since.take() {
            s.total += now - p;
        }
    }

    /// How long it has been paused by now, in seconds; 0 while it runs.
    pub fn paused_for(&self) -> f64 {
        let now = self.now();
        self.state.lock().unwrap().since.map_or(0.0, |since| now - since)
    }

    /// Where in the recording the computer slept since the last question, and for how long, in seconds.
    pub fn take_sleep(&self) -> Vec<(f64, f64)> {
        std::mem::take(&mut self.state.lock().unwrap().slept)
    }

    pub fn is_paused(&self) -> bool {
        self.state.lock().unwrap().since.is_some()
    }
}

/// "Don't record my microphone": what it hears becomes silence before anything is written, and the clock runs on. Shared
/// between the app, which switches it, and the source that delivers the sound.
pub struct Mute {
    /// Nothing that was heard before this moment of the recording is kept; endless while it is on.
    until: Mutex<f64>,
}

impl Default for Mute {
    fn default() -> Self {
        Self { until: Mutex::new(f64::NEG_INFINITY) }
    }
}

impl Mute {
    pub fn on(&self) {
        *self.until.lock().unwrap() = f64::INFINITY;
    }

    /// `now` on the recording's clock. Sound arrives late: what was said before the click stays out all the same.
    pub fn off(&self, now: f64) {
        *self.until.lock().unwrap() = now;
    }

    pub fn is_on(&self) -> bool {
        *self.until.lock().unwrap() == f64::INFINITY
    }

    /// How many of `count` samples at `rate`, the first of them heard at `from`, are not to be kept.
    fn covers(&self, from: f64, count: usize, rate: f64) -> usize {
        let until = *self.until.lock().unwrap();
        (((until - from) * rate).ceil().max(0.0) as usize).min(count)
    }
}

fn samples_at(seconds: f64) -> u64 {
    (seconds.max(0.0) * RATE as f64) as u64
}

/// What a source delivered since the last look, for the level meter and the silence warnings.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stats {
    pub peak: f32,
    pub rms: f32,
}

/// One audio stream (one device) already at 16 kHz, waiting to be written. Devices push into it from their
/// own thread.
pub struct Source {
    clock: std::sync::Arc<Clock>,
    mute: std::sync::Arc<Mute>,
    inner: Mutex<SourceInner>,
}

struct SourceInner {
    resampler: Resampler,
    /// Samples ever produced, silence included: the position on the clock this source has reached.
    produced: u64,
    /// Silence added after the first real audio: what the device did not deliver while it was running. A
    /// loopback is also quiet while the PC plays nothing, so only a large share in a call means lost sound.
    filled: u64,
    pending: Vec<f32>,
    received: bool,
    peak: f32,
    sum_sq: f64,
    count: u64,
    scratch: Vec<f32>,
}

impl Source {
    pub fn new(clock: std::sync::Arc<Clock>, in_rate: u32) -> std::sync::Arc<Self> {
        Self::with_mute(clock, in_rate, Default::default())
    }

    /// One that `mute` can silence: the microphone.
    pub fn with_mute(clock: std::sync::Arc<Clock>, in_rate: u32, mute: std::sync::Arc<Mute>) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            clock,
            mute,
            inner: Mutex::new(SourceInner {
                resampler: Resampler::new(in_rate),
                produced: 0,
                filled: 0,
                pending: Vec::new(),
                received: false,
                peak: 0.0,
                sum_sq: 0.0,
                count: 0,
                scratch: Vec::new(),
            }),
        })
    }

    /// Forgets everything delivered so far; used when the clock restarts after the devices opened.
    pub fn reset(&self) {
        let mut s = self.inner.lock().unwrap();
        (s.produced, s.filled, s.received, s.peak, s.sum_sq, s.count) = (0, 0, false, 0.0, 0.0, 0);
        s.pending.clear();
    }

    /// The device changed (new headset, other sample rate): later samples are read at the new rate.
    pub fn set_rate(&self, in_rate: u32) {
        self.inner.lock().unwrap().resampler = Resampler::new(in_rate);
    }

    /// Mono samples as the device delivers them. Dropped while the recording is paused.
    pub fn push(&self, mono: &[f32]) {
        self.push_late(mono, 0.0);
    }

    /// Like `push`, for samples whose last one was recorded `late` seconds ago: after a stall a second of sound arrives
    /// in one go, and each piece belongs where it was heard, not where it arrived.
    pub fn push_late(&self, mono: &[f32], late: f64) {
        if mono.is_empty() || self.clock.is_paused() {
            return;
        }
        let end = self.clock.active() - late;
        let expected = samples_at(end);
        let mut s = self.inner.lock().unwrap();
        let rate = s.resampler.ratio * RATE as f64;
        let mut silenced = Vec::new();
        let mono = match self.mute.covers(end - mono.len() as f64 / rate, mono.len(), rate) {
            0 => mono,
            n => {
                silenced.resize(n, 0.0);
                silenced.extend_from_slice(&mono[n..]);
                &silenced
            }
        };
        let incoming = (mono.len() as f64 / s.resampler.ratio) as u64;
        let quiet = mono.iter().all(|x| x.abs() < QUIET);
        let behind = expected as i64 - (s.produced + incoming) as i64;
        // Missing time means the device sent nothing: it is filled with silence. A small deficit (a device clock
        // that runs a little slow) waits for a quiet moment, or the silence would land inside a word.
        if behind > (if quiet { SLIP } else { 2 * SLIP }) {
            s.silence(behind as u64);
        } else if quiet && behind < -SLIP {
            // Ahead of the clock (late sound after silence was already written, or a device clock that runs fast): a
            // quiet piece is left out, so the tracks come together again without losing a word.
            return;
        }
        s.received = true;
        let mut out = std::mem::take(&mut s.scratch);
        out.clear();
        s.resampler.push(mono, &mut out);
        for &x in &out {
            s.peak = s.peak.max(x.abs());
            s.sum_sq += (x * x) as f64;
        }
        s.count += out.len() as u64;
        s.produced += out.len() as u64;
        s.pending.extend_from_slice(&out);
        s.scratch = out;
    }

    /// Adds silence up to a position on the clock, if the source is behind it.
    fn pad_to(&self, position: u64) {
        let mut s = self.inner.lock().unwrap();
        if position > s.produced {
            let gap = position - s.produced;
            s.silence(gap);
        }
    }

    /// Seconds of silence added since the device first delivered audio (see SourceInner::filled).
    pub fn filled_seconds(&self) -> f64 {
        self.inner.lock().unwrap().filled as f64 / RATE as f64
    }

    /// True once any audio arrived: the recording is really receiving.
    pub fn received(&self) -> bool {
        self.inner.lock().unwrap().received
    }

    pub fn take_stats(&self) -> Stats {
        let mut s = self.inner.lock().unwrap();
        let rms = if s.count == 0 { 0.0 } else { (s.sum_sq / s.count as f64).sqrt() as f32 };
        let stats = Stats { peak: s.peak, rms };
        (s.peak, s.sum_sq, s.count) = (0.0, 0.0, 0);
        stats
    }

    fn available(&self) -> usize {
        self.inner.lock().unwrap().pending.len()
    }

    fn drain_into(&self, mix: &mut [f32]) {
        let mut s = self.inner.lock().unwrap();
        let n = mix.len();
        for (m, x) in mix.iter_mut().zip(s.pending.drain(..n)) {
            *m += x;
        }
    }
}

impl SourceInner {
    fn silence(&mut self, n: u64) {
        self.pending.resize(self.pending.len() + n as usize, 0.0);
        self.produced += n;
        if self.received {
            self.filled += n;
        }
    }
}

/// A WAV file and the sources mixed into it. The microphone has one source; "the others" has one per
/// playback device being recorded (on Windows the default and the communications device, if they differ).
pub struct Track {
    pub sources: Vec<std::sync::Arc<Source>>,
    writer: WavWriter,
}

impl Track {
    pub fn new(writer: WavWriter) -> Self {
        Self { sources: Vec::new(), writer }
    }

    pub fn written(&self) -> u64 {
        self.writer.samples()
    }

    /// Writes what is ready. `finish` pads every source to the clock without the usual lag: the last call.
    pub fn advance(&mut self, clock: &Clock, finish: bool) -> std::io::Result<()> {
        let now = clock.active();
        let target = samples_at(if finish { now } else { now - LAG });
        for s in &self.sources {
            s.pad_to(target);
        }
        // With no source (macOS system audio is not built yet) the track is silence by the clock alone.
        let ready = self.sources.iter().map(|s| s.available()).min().unwrap_or_else(|| target.saturating_sub(self.written()) as usize);
        if ready == 0 {
            return Ok(());
        }
        let mut mix = vec![0.0f32; ready];
        for s in &self.sources {
            s.drain_into(&mut mix);
        }
        let pcm: Vec<i16> = mix.iter().map(|x| (x.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect();
        self.writer.append(&pcm)
    }

    /// The louder of the sources since the last call.
    pub fn take_stats(&self) -> Stats {
        self.sources.iter().map(|s| s.take_stats()).fold(Stats::default(), |a, b| Stats { peak: a.peak.max(b.peak), rms: a.rms.max(b.rms) })
    }

    pub fn flush_header(&mut self) -> std::io::Result<()> {
        self.writer.flush_header()
    }

    #[cfg(test)]
    pub fn finalize(self) -> std::io::Result<()> {
        self.writer.finalize()
    }
}

/// Streaming resampler to 16 kHz: a windowed sinc, so what 16 kHz cannot hold (above 8 kHz) is filtered out. Without
/// the filter the hiss of an "s" folds back into the speech as noise.
pub struct Resampler {
    pub ratio: f64,
    /// Where the next output sample lies in `buf`.
    t: f64,
    buf: Vec<f32>,
    /// `PHASES` ready-made filters, one per fraction of an input sample.
    filters: Vec<f32>,
    /// Input samples to each side that count.
    half: usize,
}

const PHASES: usize = 256;

impl Resampler {
    pub fn new(in_rate: u32) -> Self {
        let ratio = in_rate as f64 / RATE as f64;
        // 24 samples of the slower side each way: flat to 6.5 kHz, gone (-70 dB) where folding would reach the speech.
        let stretch = ratio.max(1.0);
        let half = (24.0 * stretch).ceil() as usize;
        let cutoff = if ratio == 1.0 { 1.0 } else { 0.925 / stretch };
        let mut filters = Vec::with_capacity((PHASES + 1) * 2 * half);
        for phase in 0..=PHASES {
            let frac = phase as f64 / PHASES as f64;
            let row: Vec<f64> = (0..2 * half)
                .map(|i| {
                    // Distance from the output's place to input sample `floor - half + 1 + i`.
                    let x = i as f64 - half as f64 + 1.0 - frac;
                    let sinc = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * cutoff * x) };
                    let w = (x / half as f64).clamp(-1.0, 1.0);
                    sinc * (0.42 + 0.5 * (std::f64::consts::PI * w).cos() + 0.08 * (2.0 * std::f64::consts::PI * w).cos())
                })
                .collect();
            let sum: f64 = row.iter().sum();
            filters.extend(row.iter().map(|v| (v / sum) as f32));
        }
        // Starts with silence on both sides, so as many samples come out as go in (1.5 ms later).
        Self { ratio, t: half as f64 - 1.0, buf: vec![0.0; 2 * half - 1], filters, half }
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.buf.extend_from_slice(input);
        let n = 2 * self.half;
        loop {
            let at = self.t.floor() as usize;
            if at + self.half >= self.buf.len() {
                break;
            }
            let row = ((self.t - at as f64) * PHASES as f64).round() as usize * n;
            let from = at + 1 - self.half;
            out.push(self.buf[from..from + n].iter().zip(&self.filters[row..row + n]).map(|(a, b)| a * b).sum());
            self.t += self.ratio;
        }
        let done = (self.t.floor() as usize + 1 - self.half).min(self.buf.len());
        self.buf.drain(..done);
        self.t -= done as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn the_time_the_computer_slept_is_left_out() {
        let clock = Clock::manual();
        clock.advance(10.0);
        assert_eq!(clock.active(), 10.0);
        clock.advance(3600.0); // asleep for an hour
        assert_eq!(clock.active(), 10.0);
        clock.advance(2.0);
        assert_eq!(clock.active(), 12.0);
        assert_eq!(clock.take_sleep(), [(10.0, 3600.0)]);
        assert!(clock.take_sleep().is_empty());
    }

    #[test]
    fn a_muted_microphone_leaves_silence_and_keeps_its_place() {
        let (clock, mute) = (Arc::new(Clock::manual()), Arc::new(Mute::default()));
        let source = Source::with_mute(clock.clone(), RATE, mute.clone());
        // Half a second each; `late` as after a stall.
        let mut half = |late: f64| {
            clock.advance(0.5);
            source.push_late(&[0.5; RATE as usize / 2], late);
        };
        half(0.0);
        mute.on();
        assert!(mute.is_on());
        half(0.0);
        half(0.0);
        assert_eq!(source.take_stats().peak, 0.5, "what came before");
        half(0.0);
        assert_eq!(source.take_stats(), Stats::default(), "not even the level shows it");
        // Off a quarter of a second into the next piece, at 2.25 s.
        mute.off(2.25);
        half(0.0);
        half(0.0);
        assert!(!mute.is_on());
        let heard: Vec<f32> = std::mem::take(&mut source.inner.lock().unwrap().pending);
        assert_eq!(heard.len(), 3 * RATE as usize, "no gap and nothing too much");
        let loud = |from: f64, to: f64| heard[(from * RATE as f64) as usize..(to * RATE as f64) as usize].iter().filter(|x| x.abs() > 0.1).count() as f64 / ((to - from) * RATE as f64);
        assert!(loud(0.0, 0.49) > 0.99 && loud(0.51, 2.24) == 0.0 && loud(2.26, 2.99) > 0.99, "{} {} {}", loud(0.0, 0.49), loud(0.51, 2.24), loud(2.26, 2.99));
    }

    #[test]
    fn a_pause_goes_on_while_the_computer_sleeps() {
        let clock = Clock::manual();
        clock.advance(10.0);
        assert_eq!((clock.active(), clock.paused_for()), (10.0, 0.0));
        clock.pause();
        clock.advance(4.0 * 3600.0);
        assert_eq!((clock.active(), clock.paused_for()), (10.0, 4.0 * 3600.0));
        assert!(clock.take_sleep().is_empty(), "no second pause inside the first");
        clock.resume();
        clock.advance(1.0);
        assert_eq!((clock.active(), clock.paused_for()), (11.0, 0.0));
    }

    fn track(name: &str, clock: &Arc<Clock>, rates: &[u32]) -> Track {
        track_at(name, clock, rates).0
    }

    fn track_at(name: &str, clock: &Arc<Clock>, rates: &[u32]) -> (Track, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("nf-track-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.wav");
        let mut t = Track::new(WavWriter::create(&path).unwrap());
        t.sources = rates.iter().map(|&r| Source::new(clock.clone(), r)).collect();
        (t, path)
    }

    /// 10 ms of a constant at the source's rate, as a device callback would deliver it.
    fn tick(clock: &Clock, src: Option<&Source>, rate: u32, level: f32) {
        clock.advance(0.01);
        if let Some(s) = src {
            s.push(&vec![level; rate as usize / 100]);
        }
    }

    #[test]
    fn a_silent_loopback_stays_as_long_as_the_microphone() {
        let clock = Arc::new(Clock::manual());
        let mut mic = track("mic", &clock, &[48_000]);
        let mut sys = track("sys", &clock, &[48_000]);
        // 20 s; only the microphone ever delivers anything.
        for i in 0..2000 {
            tick(&clock, Some(&mic.sources[0]), 48_000, 0.1);
            if i % 10 == 0 {
                mic.advance(&clock, false).unwrap();
                sys.advance(&clock, false).unwrap();
            }
        }
        // While running, both are within the lag of the clock, and of each other.
        let (m, s) = (mic.written() as i64, sys.written() as i64);
        let lag = ((LAG + 0.2) * RATE as f64) as i64;
        assert!((m - s).abs() <= lag, "{m} vs {s}");
        assert!(s >= 20 * RATE as i64 - lag, "silent track did not follow the clock: {s}");
        mic.advance(&clock, true).unwrap();
        sys.advance(&clock, true).unwrap();
        let total = (20.0 * RATE as f64) as i64;
        assert!((mic.written() as i64 - total).abs() <= 2, "{}", mic.written());
        assert!((sys.written() as i64 - total).abs() <= 2, "{}", sys.written());
    }

    #[test]
    fn audio_after_a_long_gap_lands_where_it_belongs() {
        let clock = Arc::new(Clock::manual());
        let (mut sys, path) = track_at("gap", &clock, &[16_000]);
        for _ in 0..1000 {
            clock.advance(0.01); // 10 s of nothing, and nobody called advance(): a stalled UI thread
        }
        for _ in 0..100 {
            tick(&clock, Some(&sys.sources[0]), 16_000, 0.5);
        }
        sys.advance(&clock, true).unwrap();
        let total = 11 * RATE as u64;
        assert!(sys.written().abs_diff(total) <= 2, "{}", sys.written());
        sys.finalize().unwrap();
        let pcm: Vec<i16> = hound::WavReader::open(path).unwrap().samples::<i16>().map(Result::unwrap).collect();
        assert!(pcm[..9 * RATE as usize].iter().all(|&x| x == 0), "the gap must be silent");
        assert!(pcm[pcm.len() - RATE as usize / 2 - 2..pcm.len() - 2] /* the resampler holds back a sample, which the clock pads */.iter().all(|&x| x > 10_000), "the tone must be at the end");
    }

    #[test]
    fn silence_put_in_counts_only_once_the_device_was_heard() {
        let clock = Arc::new(Clock::manual());
        let mut sys = track("filled", &clock, &[48_000]);
        // 3 s before the device sends anything (a loopback while the PC is quiet): not counted.
        for i in 0..300 {
            tick(&clock, None, 48_000, 0.0);
            if i % 10 == 0 {
                sys.advance(&clock, false).unwrap();
            }
        }
        // 2 s of sound, 2 s in which the device delivers nothing, 2 s of sound.
        for (with_sound, n) in [(true, 200), (false, 200), (true, 200)] {
            for i in 0..n {
                tick(&clock, with_sound.then(|| &*sys.sources[0]), 48_000, 0.3);
                if i % 10 == 0 {
                    sys.advance(&clock, false).unwrap();
                }
            }
        }
        let filled = sys.sources[0].filled_seconds();
        assert!((filled - 2.0).abs() < 0.1, "{filled}");
    }

    #[test]
    fn two_playback_devices_are_mixed() {
        let clock = Arc::new(Clock::manual());
        let mut sys = track("mix", &clock, &[16_000, 16_000]);
        for _ in 0..200 {
            clock.advance(0.01);
            sys.sources[0].push(&[0.25; 160]);
            sys.sources[1].push(&[0.25; 160]);
        }
        let stats = sys.sources[0].take_stats();
        assert!((stats.rms - 0.25).abs() < 1e-3 && (stats.peak - 0.25).abs() < 1e-6, "{stats:?}");
        sys.advance(&clock, true).unwrap();
        sys.finalize().unwrap();
    }

    #[test]
    fn paused_time_is_not_recorded() {
        let clock = Arc::new(Clock::manual());
        let mut mic = track("pause", &clock, &[16_000]);
        for _ in 0..100 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.1);
        }
        clock.pause();
        for _ in 0..500 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.9); // dropped
            mic.advance(&clock, false).unwrap();
        }
        clock.resume();
        for _ in 0..100 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.1);
        }
        mic.advance(&clock, true).unwrap();
        assert!((clock.active() - 2.0).abs() < 1e-6, "{}", clock.active());
        assert!(mic.written().abs_diff(2 * RATE as u64) <= 2, "{}", mic.written());
    }

    #[test]
    fn resampler_handles_every_rate_and_chunk_size() {
        // 16 kHz in (ratio 1) once read past the end of the chunk; odd sizes and rates catch the rest.
        for rate in [8_000u32, 16_000, 22_050, 44_100, 48_000] {
            for chunk in [1usize, 2, 3, 160, 320, 441, 480, 1024] {
                let mut r = Resampler::new(rate);
                let mut out = Vec::new();
                let total = rate as usize; // one second
                let mut fed = 0;
                while fed < total {
                    let n = chunk.min(total - fed);
                    r.push(&vec![0.25; n], &mut out);
                    fed += n;
                }
                assert!((out.len() as i64 - RATE as i64).abs() <= 2, "rate {rate} chunk {chunk}: {}", out.len());
            }
        }
    }

    #[test]
    fn resampler_keeps_duration_across_chunks() {
        let mut r = Resampler::new(48_000);
        let mut out = Vec::new();
        for _ in 0..100 {
            r.push(&[0.5; 480], &mut out); // 100 x 10 ms
        }
        assert!((out.len() as i64 - 16_000).abs() <= 1, "{}", out.len());
        assert!(out[60..].iter().all(|&s| (s - 0.5).abs() < 1e-3));
    }

    /// Loudness of a tone after the resampler, 1 = unchanged.
    fn gain(rate: u32, freq: f64) -> f64 {
        let input: Vec<f32> = (0..rate).map(|i| (i as f64 * freq * std::f64::consts::TAU / rate as f64).sin() as f32).collect();
        let mut r = Resampler::new(rate);
        let mut out = Vec::new();
        input.chunks(441).for_each(|c| r.push(c, &mut out));
        let mid = &out[1000..15_000];
        (mid.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / mid.len() as f64 * 2.0).sqrt()
    }

    #[test]
    fn speech_passes_untouched_and_hiss_does_not_fold_back() {
        for rate in [44_100, 48_000, 96_000] {
            for freq in [100.0, 1000.0, 3400.0, 6000.0] {
                let g = gain(rate, freq);
                assert!((0.95..1.05).contains(&g), "{freq} Hz at {rate}: {g}");
            }
            for freq in [9000.0, 10_000.0, 12_000.0, 15_000.0] {
                let g = gain(rate, freq);
                assert!(g < 0.003, "{freq} Hz at {rate} comes back at {g}");
            }
        }
        assert!((0.95..1.05).contains(&gain(8_000, 3000.0)), "a Bluetooth headset at 8 kHz");
        assert!((gain(16_000, 7000.0) - 1.0).abs() < 1e-3, "16 kHz stays as it is");
    }

    #[test]
    fn sound_that_arrives_late_lands_where_it_was_heard() {
        let clock = Arc::new(Clock::manual());
        let (mut mic, path) = track_at("late", &clock, &[16_000]);
        // One second on time, then the computer stalls for 0.9 s and the ten missing pieces come at once.
        for _ in 0..100 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.2);
            mic.advance(&clock, false).unwrap();
        }
        clock.advance(0.9);
        mic.advance(&clock, false).unwrap();
        for piece in 0..90 {
            mic.sources[0].push_late(&[0.4; 160], 0.9 - 0.01 * (piece + 1) as f64);
        }
        for _ in 0..100 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.6);
        }
        mic.advance(&clock, true).unwrap();
        assert!(mic.sources[0].filled_seconds() < 0.01, "nothing was missing");
        mic.finalize().unwrap();
        let pcm: Vec<i16> = hound::WavReader::open(path).unwrap().samples::<i16>().map(Result::unwrap).collect();
        let at = |s: f64| pcm[(s * RATE as f64) as usize] as f32 / i16::MAX as f32;
        assert!((at(0.5) - 0.2).abs() < 0.01 && (at(1.5) - 0.4).abs() < 0.01 && (at(2.5) - 0.6).abs() < 0.01, "{} {} {}", at(0.5), at(1.5), at(2.5));
    }

    #[test]
    fn a_track_that_ran_ahead_comes_back_in_a_quiet_moment() {
        let clock = Arc::new(Clock::manual());
        let mic = track("ahead", &clock, &[16_000]);
        // Silence was written for a stalled device, then the late second arrives in one go.
        clock.advance(1.0);
        mic.sources[0].push(&[0.3; 160]);
        mic.sources[0].push(&vec![0.3; 16_000]);
        let ahead = |s: &Source, c: &Clock| s.inner.lock().unwrap().produced as i64 - samples_at(c.active()) as i64;
        assert!(ahead(&mic.sources[0], &clock) > 15_000);
        for _ in 0..100 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.3);
        }
        assert!(ahead(&mic.sources[0], &clock) > 15_000, "speech is never cut");
        for _ in 0..100 {
            tick(&clock, Some(&mic.sources[0]), 16_000, 0.0005);
        }
        assert!(ahead(&mic.sources[0], &clock) <= SLIP + 160, "{}", ahead(&mic.sources[0], &clock));
    }
}
