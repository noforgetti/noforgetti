//! Plays a note's audio: the call's tracks mixed, from any point, through the default output
//! device. The recorder's files are 16 kHz mono 16-bit WAV with a 44-byte header, so they are read straight from
//! disk and hardly anything is held in memory (a two-hour call stays at a few hundred kilobytes). Other files, a transcribed
//! voice message for example, are converted to such a WAV in the temp folder first.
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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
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
    pub fn start(parts: Vec<Part>, mine: Vec<(f64, f64)>, start_at: f64, play: bool) -> Self {
        let shared = Arc::new(Shared { seek: AtomicU64::new(NONE), ..Default::default() });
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
                let path = as_wav(path)?;
                let file = File::open(&path).with_context(|| format!("open {}", path.display()))?;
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

/// A WAV of the form the recorder writes: the file itself, or a converted copy for anything else.
fn as_wav(path: &Path) -> Result<PathBuf> {
    if is_plain_wav(path) {
        return Ok(path.to_path_buf());
    }
    let dir = std::env::temp_dir().join("noforgetti-play");
    std::fs::create_dir_all(&dir)?;
    let key = format!("{:x}", path.to_string_lossy().bytes().fold(14695981039346656037u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211)));
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let out = dir.join(format!("{key}-{size}.wav"));
    if !out.is_file() {
        noforgetti_core::audio_file::convert(path, &out)?;
    }
    Ok(out)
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

fn run(shared: &Arc<Shared>, parts: Vec<Part>, mine: &[(f64, f64)]) -> Result<()> {
    let mut mixer = Mixer::open(&parts)?;
    mixer.hear(mine);
    shared.total.store(mixer.total, Relaxed);
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| anyhow!(noforgetti_core::i18n::t("No speakers or headset found.", "Kein Lautsprecher und kein Headset gefunden.")))?;
    let cfg = device.default_output_config()?;
    let channels = cfg.channels() as usize;
    let step = RATE as f64 / cfg.sample_rate() as f64;
    let errored = shared.clone();
    let on_error = move |e: cpal::Error| {
        if e.kind() != cpal::ErrorKind::DeviceChanged {
            log::warn!("playback stream: {e}");
            *errored.error.lock().unwrap() = Some(e.to_string());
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
    let mut pos = s.pos.load(Relaxed) as f64;
    let mut next = move |out: &mut dyn Iterator<Item = &mut [f32]>| {
        let jump = s.seek.swap(NONE, Relaxed);
        if jump != NONE {
            pos = jump as f64;
        }
        let total = mixer.total as f64;
        let playing = s.playing.load(Relaxed);
        for frame in out {
            let mut v = 0.0;
            if playing && pos < total {
                let (a, f) = (pos as u64, pos.fract() as f32);
                let (x, y) = (mixer.sample(a), mixer.sample(a + 1));
                v = x + (y - x) * f;
                pos += step;
            }
            frame.fill(v);
        }
        if playing && pos >= total {
            // Reached the end: stop and rewind, so the next "play" starts over.
            s.playing.store(false, Relaxed);
            pos = 0.0;
        }
        s.pos.store(pos as u64, Relaxed);
    };
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            cfg.into(),
            move |data: &mut [f32], _: &_| next(&mut data.chunks_mut(channels)),
            on_error,
            None,
        )?,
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
            )?
        }
        f => return Err(anyhow!("unsupported sample format {f:?}")),
    };
    // The stream runs only while something plays: Windows does not go to sleep over a running one, however silent.
    let mut runs = false;
    while !shared.stop.load(Relaxed) {
        let plays = shared.playing.load(Relaxed);
        if plays && !runs {
            stream.play()?;
        } else if runs && !plays {
            let _ = stream.pause();
        }
        runs = plays;
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(stream);
    Ok(())
}
