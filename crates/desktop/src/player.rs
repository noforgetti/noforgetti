//! Plays a note's audio: the call's tracks mixed, from any point, through the default output
//! device. The recorder's files are 16 kHz mono 16-bit WAV with a 44-byte header, so they are read straight from
//! disk and hardly anything is held in memory (a two-hour call stays at a few hundred kilobytes). Other files, a packed
//! recording or a transcribed voice message, are converted to such a WAV first, which is gone when the playing ends.
//!
//! cpal streams must stay on the thread that made them, so the player is a thread that owns the stream; the window
//! talks to it through a few atomics (`Shared`).

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use noforgetti_core::echo;
use noforgetti_core::recorder::RATE;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

const HEADER: u64 = 44;
/// How much audio is read from disk at once, per track.
const BLOCK: u64 = RATE as u64 * 4;
const NONE: u64 = u64::MAX;

/// One recorded part of a call: its tracks play together.
pub struct Part {
    pub files: Vec<PathBuf>,
}

#[derive(Default)]
struct Shared {
    playing: AtomicBool,
    /// Position in frames at 16 kHz.
    pos: AtomicU64,
    /// Total frames; 0 until the files are open.
    total: AtomicU64,
    /// Where to jump to (frames), or NONE.
    seek: AtomicU64,
    /// How fast it plays, in percent.
    speed: AtomicU32,
    stop: AtomicBool,
    error: Mutex<Option<String>>,
}

/// A handle to the playing thread. Dropping it ends playback.
pub struct Player {
    shared: Arc<Shared>,
}

impl Player {
    /// Opens the parts' files and the output device in the background; the first `play` or `seek` works as soon as
    /// they are ready.
    ///
    /// `mine`: from when to when the note has me speaking, in seconds. My microphone is heard there even while the others
    /// are louder.
    pub fn start(parts: Vec<Part>, mine: Vec<(f64, f64)>, start_at: f64, speed: u32, play: bool) -> Self {
        let shared = Arc::new(Shared { seek: AtomicU64::new(NONE), speed: AtomicU32::new(speed), ..Default::default() });
        shared.playing.store(play, Relaxed);
        shared.pos.store((start_at.max(0.0) * RATE as f64) as u64, Relaxed);
        let s = shared.clone();
        std::thread::spawn(move || {
            if let Err(e) = run(&s, parts, &mine) {
                log::warn!("playback: {e:#}");
                *s.error.lock().unwrap() = Some(format!("{e:#}"));
                s.playing.store(false, Relaxed);
            }
        });
        Self { shared }
    }

    pub fn playing(&self) -> bool {
        self.shared.playing.load(Relaxed)
    }

    pub fn set_playing(&self, on: bool) {
        self.shared.playing.store(on, Relaxed);
    }

    /// In percent; voices keep their pitch.
    pub fn set_speed(&self, percent: u32) {
        self.shared.speed.store(percent, Relaxed);
    }

    /// Seconds from the start of the call.
    pub fn position(&self) -> f64 {
        self.shared.pos.load(Relaxed) as f64 / RATE as f64
    }

    /// Seconds; 0 while the files are still opening.
    pub fn length(&self) -> f64 {
        self.shared.total.load(Relaxed) as f64 / RATE as f64
    }

    pub fn seek(&self, seconds: f64) {
        let frames = (seconds.max(0.0) * RATE as f64) as u64;
        self.shared.pos.store(frames, Relaxed); // shown at once, the stream jumps at its next block
        self.shared.seek.store(frames, Relaxed);
    }

    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().unwrap().clone()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
    }
}

/// One track of a part: raw samples on disk.
struct Track {
    file: File,
    frames: u64,
    /// Steps of `echo::FRAME` left out: there my microphone only heard the speakers, and both tracks together would
    /// say everything twice.
    muted: Vec<bool>,
}

impl Track {
    fn muted(&self, frame: u64) -> bool {
        self.muted.get(frame as usize / echo::FRAME).copied().unwrap_or(false)
    }

    /// The track's loudness curve, read through in steps.
    fn levels(&mut self) -> Result<Vec<f32>> {
        let (mut levels, mut bytes) = (Vec::new(), vec![0; echo::FRAME * 2 * 500]);
        self.file.seek(SeekFrom::Start(HEADER))?;
        let mut left = self.frames as usize * 2;
        while left > 0 {
            let part = &mut bytes[..left.min(echo::FRAME * 2 * 500)];
            self.file.read_exact(part)?;
            left -= part.len();
            let samples: Vec<f32> = part.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect();
            levels.extend(echo::levels(&samples));
        }
        Ok(levels)
    }
}

struct Segment {
    start: u64,
    frames: u64,
    tracks: Vec<Track>,
}

struct Mixer {
    segments: Vec<Segment>,
    total: u64,
    /// The mixed audio of `[block_start, block_start + block.len())`.
    block: Vec<f32>,
    block_start: u64,
    scratch: Vec<u8>,
}

impl Mixer {
    fn open(parts: &[Part]) -> Result<Self> {
        let mut segments = Vec::new();
        let mut start = 0;
        for part in parts {
            let mut tracks = Vec::new();
            for path in &part.files {
                let file = open_wav(path, &copies())?;
                let frames = file.metadata()?.len().saturating_sub(HEADER) / 2;
                tracks.push(Track { file, frames, muted: Vec::new() });
            }
            if let [mic, system] = &mut tracks[..]
                && part.files[0].file_stem().is_some_and(|name| name == "mic")
            {
                mic.muted = echo::only_speakers(&mic.levels()?, &system.levels()?);
            }
            let frames = tracks.iter().map(|t| t.frames).max().unwrap_or(0);
            if frames > 0 {
                segments.push(Segment { start, frames, tracks });
                start += frames;
            }
        }
        if segments.is_empty() {
            return Err(anyhow!(noforgetti_core::i18n::t("The audio file is empty.", "Die Audiodatei ist leer.")));
        }
        Ok(Self { segments, total: start, block: Vec::new(), block_start: 0, scratch: Vec::new() })
    }

    /// Leaves nothing out of my microphone between these seconds.
    fn hear(&mut self, mine: &[(f64, f64)]) {
        for seg in &mut self.segments {
            let step = |secs: f64| ((secs * RATE as f64 - seg.start as f64).max(0.0) / echo::FRAME as f64) as usize;
            for track in &mut seg.tracks {
                let steps = track.muted.len();
                mine.iter().for_each(|&(from, to)| track.muted[step(from).min(steps)..step(to).min(steps)].fill(false));
            }
        }
    }

    /// The sample at `frame`, from the cached block (read when the position left it). Silence past the end.
    fn sample(&mut self, frame: u64) -> f32 {
        if frame < self.block_start || frame >= self.block_start + self.block.len() as u64 {
            self.fill(frame);
        }
        self.block.get((frame - self.block_start) as usize).copied().unwrap_or(0.0)
    }

    // Limit: file reads happen in the audio callback, fine for a local disk, a ring buffer on its own thread
    // if a slow network drive ever stutters.
    fn fill(&mut self, from: u64) {
        let to = (from + BLOCK).min(self.total);
        self.block.clear();
        self.block.resize(to.saturating_sub(from) as usize, 0.0);
        self.block_start = from;
        for seg in &mut self.segments {
            let (a, b) = (from.max(seg.start), to.min(seg.start + seg.frames));
            if a >= b {
                continue;
            }
            for track in &mut seg.tracks {
                let begin = a - seg.start;
                let want = (b - a).min(track.frames.saturating_sub(begin));
                if want == 0 || track.file.seek(SeekFrom::Start(HEADER + begin * 2)).is_err() {
                    continue;
                }
                self.scratch.resize(want as usize * 2, 0);
                if track.file.read_exact(&mut self.scratch).is_err() {
                    continue;
                }
                for (i, s) in self.scratch.chunks_exact(2).enumerate() {
                    // From one step to the next the muting fades, so that it does not click.
                    let at = begin + i as u64;
                    let into = (at % echo::FRAME as u64) as f32 / echo::FRAME as f32;
                    let gain = if track.muted(at) { 0.0 } else { 1.0 - into } + if track.muted(at + echo::FRAME as u64) { 0.0 } else { into };
                    self.block[(a - from) as usize + i] += i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0 * gain;
                }
            }
        }
        for s in &mut self.block {
            *s = s.clamp(-1.0, 1.0);
        }
    }
}

/// The parts of a call as one WAV file, both sides together, as they are played.
pub fn save(parts: &[Part], mine: &[(f64, f64)], out: &Path) -> Result<()> {
    let mut mixer = Mixer::open(parts)?;
    mixer.hear(mine);
    let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut wav = hound::WavWriter::create(out, spec).with_context(|| format!("create {}", out.display()))?;
    for from in (0..mixer.total).step_by(BLOCK as usize) {
        mixer.fill(from);
        for s in &mixer.block {
            wav.write_sample((s * i16::MAX as f32) as i16)?;
        }
    }
    Ok(wav.finalize()?)
}

/// How much sound is made at once: 20 ms.
const PIECE: usize = RATE as usize / 50;
/// How far a piece may lie beside its place: a period of the deepest voice.
const REACH: usize = RATE as usize / 100;

/// Reads the audio faster or slower without moving the voices: every piece is taken from about where it is due, at the
/// spot that goes on most smoothly from the piece before, and faded in.
#[derive(Default)]
struct Tempo {
    /// Where the audio is, in frames.
    pos: f64,
    /// Where the piece played last goes on in the recording.
    next: u64,
    piece: Vec<f32>,
    at: usize,
}

impl Tempo {
    fn new(pos: u64) -> Self {
        Self { pos: pos as f64, next: pos, ..Self::default() }
    }

    fn sample(&mut self, percent: u32, mut read: impl FnMut(u64) -> f32) -> f32 {
        if self.at == self.piece.len() {
            self.piece = (0..PIECE as u64).map(|i| read(self.next + i)).collect();
            self.at = 0;
            if percent == 100 {
                self.next += PIECE as u64;
                self.pos = self.next as f64;
            } else {
                let from = (self.pos as u64).saturating_sub(REACH as u64);
                let around: Vec<f32> = (0..(PIECE + 2 * REACH) as u64).map(|i| read(from + i)).collect();
                let alike = |by: usize| {
                    let there = &around[by..by + PIECE];
                    self.piece.iter().zip(there).map(|(a, b)| a * b).sum::<f32>() / (there.iter().map(|s| s * s).sum::<f32>() + 1e-6).sqrt()
                };
                let best = (0..=2 * REACH).step_by(2).max_by(|a, b| alike(*a).total_cmp(&alike(*b))).unwrap_or(REACH);
                for (i, s) in self.piece.iter_mut().enumerate() {
                    let fade = i as f32 / PIECE as f32;
                    *s = *s * (1.0 - fade) + around[best + i] * fade;
                }
                self.next = from + (best + PIECE) as u64;
                self.pos += PIECE as f64 * f64::from(percent) / 100.0;
            }
        }
        self.at += 1;
        self.piece[self.at - 1]
    }
}

fn copies() -> PathBuf {
    noforgetti_core::paths::data_dir().join("playing")
}

/// Removes converted copies the app did not live to remove itself, also from the temp folder, where they lay before.
pub fn clear_copies() {
    for dir in [copies(), std::env::temp_dir().join("noforgetti-play")] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A WAV of the form the recorder writes, open for reading: the file itself, or a converted copy of anything else. The
/// copy loses its name at once and lives only as long as it is open: a call whose audio is deleted, by its age or with
/// its note, must not go on lying somewhere else.
fn open_wav(path: &Path, copies: &Path) -> Result<File> {
    if is_plain_wav(path) {
        return File::open(path).with_context(|| format!("open {}", path.display()));
    }
    static COPY: AtomicU32 = AtomicU32::new(0);
    let copy = copies.join(format!("{}-{}.wav", std::process::id(), COPY.fetch_add(1, Relaxed)));
    std::fs::create_dir_all(copies)?;
    let opened = noforgetti_core::audio_file::convert(path, &copy).and_then(|_| File::open(&copy).with_context(|| format!("open {}", copy.display())));
    let _ = std::fs::remove_file(&copy);
    opened
}

fn is_plain_wav(path: &Path) -> bool {
    let mut head = [0u8; 44];
    let Ok(mut f) = File::open(path) else { return false };
    f.read_exact(&mut head).is_ok()
        && &head[0..4] == b"RIFF"
        && &head[8..16] == b"WAVEfmt "
        && head[20..22] == [1, 0]
        && head[22..24] == [1, 0]
        && head[24..28] == RATE.to_le_bytes()
        && head[34..36] == [16, 0]
        && &head[36..40] == b"data"
}

/// What to read when the speakers fail. The system's own words, always English and meant for programmers, go to the log.
fn no_sound(e: impl std::fmt::Display) -> anyhow::Error {
    log::warn!("playback device: {e}");
    anyhow!(noforgetti_core::i18n::t("The speakers stopped responding. Press play again.", "Der Lautsprecher reagiert nicht mehr. Drück noch einmal auf Abspielen."))
}

fn run(shared: &Arc<Shared>, parts: Vec<Part>, mine: &[(f64, f64)]) -> Result<()> {
    let mut mixer = Mixer::open(&parts)?;
    mixer.hear(mine);
    shared.total.store(mixer.total, Relaxed);
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| anyhow!(noforgetti_core::i18n::t("No speakers or headset found.", "Kein Lautsprecher und kein Headset gefunden.")))?;
    let cfg = device.default_output_config().map_err(no_sound)?;
    let channels = cfg.channels() as usize;
    let step = RATE as f64 / cfg.sample_rate() as f64;
    let errored = shared.clone();
    let on_error = move |e: cpal::Error| {
        // A glitch while the computer is busy is over the next moment.
        if noforgetti_core::recorder::breaks_stream(e.kind()) {
            *errored.error.lock().unwrap() = Some(no_sound(e).to_string());
        }
    };
    play_stream(shared, mixer, &device, cfg, channels, step, on_error)
}

fn play_stream(
    shared: &Arc<Shared>,
    mut mixer: Mixer,
    device: &cpal::Device,
    cfg: cpal::SupportedStreamConfig,
    channels: usize,
    step: f64,
    on_error: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<()> {
    let s = shared.clone();
    let mut tempo = Tempo::new(s.pos.load(Relaxed));
    // The device's frames lie between these two samples, `between` of the way.
    let (mut now, mut then, mut between) = (0.0, 0.0, 0.0);
    let mut next = move |out: &mut dyn Iterator<Item = &mut [f32]>| {
        let jump = s.seek.swap(NONE, Relaxed);
        if jump != NONE {
            tempo = Tempo::new(jump);
        }
        let total = mixer.total as f64;
        let playing = s.playing.load(Relaxed);
        let speed = s.speed.load(Relaxed);
        for frame in out {
            let mut v = 0.0;
            if playing && tempo.pos < total {
                between += step;
                while between >= 1.0 {
                    between -= 1.0;
                    now = then;
                    then = tempo.sample(speed, |frame| mixer.sample(frame));
                }
                v = now + (then - now) * between as f32;
            }
            frame.fill(v);
        }
        if playing && tempo.pos >= total {
            // Reached the end: stop and rewind, so the next "play" starts over.
            s.playing.store(false, Relaxed);
            tempo = Tempo::default();
        }
        s.pos.store(tempo.pos as u64, Relaxed);
    };
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            cfg.into(),
            move |data: &mut [f32], _: &_| next(&mut data.chunks_mut(channels)),
            on_error,
            None,
        ),
        cpal::SampleFormat::I16 => {
            let mut buf: Vec<f32> = Vec::new();
            device.build_output_stream(
                cfg.into(),
                move |data: &mut [i16], _: &_| {
                    buf.resize(data.len(), 0.0);
                    next(&mut buf.chunks_mut(channels));
                    for (o, s) in data.iter_mut().zip(&buf) {
                        *o = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    }
                },
                on_error,
                None,
            )
        }
        f => return Err(no_sound(format!("unsupported sample format {f:?}"))),
    };
    let stream = stream.map_err(no_sound)?;
    // The stream runs only while something plays: Windows does not go to sleep over a running one, however silent.
    let mut runs = false;
    while !shared.stop.load(Relaxed) {
        let plays = shared.playing.load(Relaxed);
        if plays && !runs {
            stream.play().map_err(no_sound)?;
        } else if runs && !plays {
            let _ = stream.pause();
        }
        runs = plays;
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(stream);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_of_a_call_are_saved_as_one_file() {
        let dir = std::env::temp_dir().join(format!("nf-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        // One side in the first second, the other in the second; the second part goes on after it.
        for (name, level) in [("mic.wav", [8000i16, 0]), ("system.wav", [0, 4000]), ("later.wav", [2000, 2000])] {
            let mut wav = hound::WavWriter::create(dir.join(name), spec).unwrap();
            level.iter().flat_map(|l| std::iter::repeat_n(*l, RATE as usize)).for_each(|s| wav.write_sample(s).unwrap());
            wav.finalize().unwrap();
        }
        let part = |names: &[&str]| Part { files: names.iter().map(|n| dir.join(n)).collect() };
        let out = dir.join("call.wav");
        save(&[part(&["mic.wav", "system.wav"]), part(&["later.wav"])], &[(0.0, 1.0)], &out).unwrap();
        let heard: Vec<i16> = hound::WavReader::open(&out).unwrap().samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(heard.len(), 4 * RATE as usize);
        for (second, level) in [(0, 8000), (1, 4000), (2, 2000), (3, 2000)] {
            let middle = i32::from(heard[second * RATE as usize + RATE as usize / 2]);
            assert!((middle - level).abs() < 5, "second {second}: {middle}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_converted_copy_can_be_read_and_lies_nowhere() {
        let dir = std::env::temp_dir().join(format!("nf-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (voice, copies) = (dir.join("voice.wav"), dir.join("playing"));
        let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut wav = hound::WavWriter::create(&voice, spec).unwrap();
        (0..2 * 48_000).for_each(|_| wav.write_sample(5000i16).unwrap());
        wav.finalize().unwrap();

        let mut file = open_wav(&voice, &copies).unwrap();
        assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 0);
        let mut heard = Vec::new();
        file.read_to_end(&mut heard).unwrap();
        assert!((heard.len() as i64 - HEADER as i64 - 2 * i64::from(RATE)).abs() < 200, "{} bytes", heard.len());
        assert!(open_wav(&dir.join("gone.flac"), &copies).is_err());
        assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_voice_keeps_its_pitch_at_any_speed() {
        // A tone of 200 Hz crosses zero 400 times a second.
        let tone = |frame: u64| (frame as f32 / RATE as f32 * 200.0 * std::f32::consts::TAU).sin();
        for percent in [50, 75, 100, 125, 150, 200] {
            let mut tempo = Tempo::new(RATE as u64);
            let heard: Vec<f32> = (0..RATE * 2).map(|_| tempo.sample(percent, tone)).collect();
            let crossings = heard.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
            assert!((790..=810).contains(&crossings), "{percent} %: {crossings}");
            assert!(heard.iter().skip(400).collect::<Vec<_>>().chunks(80).all(|c| c.iter().any(|s| s.abs() > 0.8)), "{percent} %: no holes");
            let gone = tempo.pos / RATE as f64 - 1.0;
            assert!((gone - 2.0 * f64::from(percent) / 100.0).abs() < 0.05, "{percent} %: {gone} s of the recording in two seconds");
        }
    }
}
