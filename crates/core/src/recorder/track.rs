//! One track on disk (microphone or "the others") fed by one or more sources, aligned to the wall clock.
//!
//! The rule that keeps the two tracks in step: every sample on disk stands for a place on the recording
//! clock. A device that delivers nothing (WASAPI loopback while the PC is silent, an unplugged headset)
//! is filled with silence by the clock instead of making its track shorter than the other.

use super::RATE;
use super::wav::WavWriter;
use std::sync::Mutex;
use std::time::Instant;

/// How far the file may lag behind the clock before silence is added for a quiet source. Real audio
/// arrives in bursts of up to a few hundred ms, and padding too eagerly would push it later than it was.
const LAG: f64 = 0.5;

/// Time since the recording began, without the time it was paused. Tests drive it by hand.
pub struct Clock {
    time: Time,
    state: Mutex<PauseState>,
}

enum Time {
    Real(Mutex<Instant>),
    Manual(Mutex<f64>),
}

#[derive(Default)]
struct PauseState {
    total: f64,
    since: Option<f64>,
    /// The clock at the last look, to notice that the computer slept.
    last: Option<f64>,
}

/// The recorder looks at the clock several times a second; a jump this big between two looks means the
/// computer slept. That time is left out like a pause: the call did not go on, and filling it with silence
/// would write hours of nothing in one go.
const ASLEEP: f64 = 30.0;

impl Clock {
    pub fn real() -> Self {
        Self { time: Time::Real(Mutex::new(Instant::now())), state: Mutex::default() }
    }

    /// Starts counting from now: opening the devices can take a second, which is not part of the call.
    pub fn restart(&self) {
        if let Time::Real(start) = &self.time {
            *start.lock().unwrap() = Instant::now();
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
            Time::Real(start) => start.lock().unwrap().elapsed().as_secs_f64(),
            Time::Manual(t) => *t.lock().unwrap(),
        }
    }

    /// Seconds of recording so far; stands still while paused.
    pub fn active(&self) -> f64 {
        let now = self.now();
        let mut s = self.state.lock().unwrap();
        if let Some(last) = s.last.filter(|&last| now - last > ASLEEP && s.since.is_none()) {
            log::info!("the computer slept for {:.0} s during the recording; that time is left out", now - last);
            s.total += now - last;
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

    pub fn is_paused(&self) -> bool {
        self.state.lock().unwrap().since.is_some()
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
        std::sync::Arc::new(Self {
            clock,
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
        if mono.is_empty() || self.clock.is_paused() {
            return;
        }
        let expected = samples_at(self.clock.active());
        let mut s = self.inner.lock().unwrap();
        // A gap of more than 200 ms before this chunk means the device sent nothing: fill it with silence.
        let incoming = (mono.len() as f64 / s.resampler.ratio) as u64;
        if expected > s.produced + incoming + RATE as u64 / 5 {
            let gap = expected - incoming - s.produced;
            s.silence(gap);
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

    pub fn finalize(self) -> std::io::Result<()> {
        self.writer.finalize()
    }
}

/// Streaming linear-interpolation resampler to 16 kHz.
// Simplification: no low-pass before decimating, so a little aliasing; speech models don't mind. Use rubato if quality tests say so.
pub struct Resampler {
    pub ratio: f64,
    t: f64,
    prev: f32,
}

impl Resampler {
    pub fn new(in_rate: u32) -> Self {
        Self { ratio: in_rate as f64 / RATE as f64, t: 0.0, prev: 0.0 }
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let Some(&last) = input.last() else { return };
        let get = |i: isize| if i < 0 { self.prev } else { input[i as usize] };
        // Strictly below the last index, so `i + 1` stays inside; the last sample is used as `prev` next time.
        while self.t < (input.len() - 1) as f64 {
            let i = self.t.floor();
            let (a, b) = (get(i as isize), get(i as isize + 1));
            out.push(a + (b - a) * (self.t - i) as f32);
            self.t += self.ratio;
        }
        self.t -= input.len() as f64;
        self.prev = last;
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
        assert!((m - s).abs() <= RATE as i64, "{m} vs {s}");
        assert!(s >= 19 * RATE as i64, "silent track did not follow the clock: {s}");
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
        assert!(out.iter().all(|&s| (s - 0.5).abs() < 1e-6 || s == 0.0));
    }
}
