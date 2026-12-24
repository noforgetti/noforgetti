//! Works ahead while a call runs, so the note is there soon after hanging up: every passage is transcribed as soon as it
//! was said, behind every other program, and its text is kept beside the audio.
//!
//! After the call the usual steps run over the whole recording. A passage that sounds exactly like one from here takes
//! its text, everything else is transcribed then: the microphone where it heard the speakers, a word list that changed.
//! So the note is the same as without this, only sooner. Who speaks when on the others' track is worked out ahead too,
//! and that stays in memory (`speakers::work_ahead`).

use crate::recorder::{RATE, Tail};
use crate::transcribe::{Live, Segment, Transcriber};
use crate::{config, echo, hardware, models, speakers};
use anyhow::Result;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Lies beside `mic.wav` and `system.wav` until the note is written.
pub const FILE: &str = "ahead.jsonl";

/// Memory that must be free besides the model's own, so the call app and everything else keep theirs.
const SPARE_GB: f64 = 3.0;

/// What a passage said, the language it was heard in and when its words begin; `None` when nothing was understood.
pub type Heard = Option<(String, String, Vec<f32>)>;

/// The passages known so far.
pub struct Ahead {
    known: HashMap<u64, Heard>,
    file: Option<File>,
}

impl Ahead {
    /// The passages kept in `dir`; new ones are added there. A line cut off by a crash is skipped.
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let bytes = std::fs::read(&path).unwrap_or_default();
        let known = bytes.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice::<(u64, Heard)>(l).ok()).collect();
        // A new line first: the last one may have been cut off.
        let file = File::options().create(true).append(true).open(path).and_then(|mut f| writeln!(f).map(|_| f)).ok();
        Self { known, file }
    }

    pub fn len(&self) -> usize {
        self.known.len()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    pub fn get(&self, key: u64) -> Option<&Heard> {
        self.known.get(&key)
    }

    pub fn keep(&mut self, key: u64, heard: &Heard) {
        if let (Some(file), Ok(line)) = (&mut self.file, serde_json::to_string(&(key, heard))) {
            let _ = writeln!(file, "{line}");
        }
        self.known.insert(key, heard.clone());
    }
}

/// Names a passage by its sound and by how it is transcribed (`setup`: model, language, word list).
pub fn key(setup: &str, samples: &[f32]) -> u64 {
    let mut hasher = DefaultHasher::new();
    setup.hash(&mut hasher);
    samples.iter().for_each(|s| hasher.write_u32(s.to_bits()));
    hasher.finish()
}

/// Whether this computer does it without anyone noticing: a strong processor, power from the socket, memory to spare. Not
/// on the graphics chip, which has the pictures of the call to draw.
pub fn worthwhile(settings: &config::Transcription) -> bool {
    let model = models::selected(&settings.model);
    if model.engine == models::Engine::Cohere {
        return false;
    }
    let needed = SPARE_GB + 2.0 * model.size() as f64 / 1e9;
    hardware::machine().fit() == hardware::Fit::Good && hardware::on_mains() && hardware::free_ram_gb().is_some_and(|free| free >= needed)
}

/// The recordings whose preview still has a model in memory.
static BUSY: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The preview of the recording in this folder, for as long as it is kept.
pub struct Preview(PathBuf);

impl Preview {
    pub fn of(dir: &Path) -> Self {
        BUSY.lock().unwrap().push(dir.to_path_buf());
        Self(dir.to_path_buf())
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let mut busy = BUSY.lock().unwrap();
        if let Some(i) = busy.iter().position(|dir| *dir == self.0) {
            busy.swap_remove(i);
        }
    }
}

/// Waits until the preview of the recording in `dir` has ended, ten seconds at most. It has been told to stop.
pub fn wait_until_over(dir: &Path) {
    let began = std::time::Instant::now();
    while BUSY.lock().unwrap().iter().any(|busy| busy == dir) && began.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Transcribes the running recording in `dir` until `stop`; `said` gets each passage (`true`: from the microphone).
pub fn follow(dir: &Path, transcriber: &Transcriber, stop: &AtomicBool, said: &mut dyn FnMut(bool, Segment)) -> Result<()> {
    hardware::behind_everything();
    let mut system = Track::open(dir, "system.wav", transcriber)?;
    let mut mic = Track::open(dir, "mic.wav", transcriber)?;
    while !stop.load(Ordering::Relaxed) {
        // The others first: whether my microphone only hears them shows in their track.
        for s in system.advance(transcriber, |_, _, _| true)? {
            said(false, s);
        }
        let theirs = &system.levels;
        for s in mic.advance(transcriber, |mine, from, to| !only_echo(mine, theirs, from, to))? {
            said(true, s);
        }
        if system.idle && mic.idle {
            std::thread::sleep(Duration::from_millis(1500));
        }
    }
    Ok(())
}

/// Listens to who speaks when on the others' track of the running recording in `dir`, until `stop`; on the microphone's
/// when the computer is silent in the first minutes, for that is a meeting around a table. On a thread of its
/// own: it takes longer than the text may wait. A few minutes at a time, so its model is not in memory all along.
pub fn voices(dir: &Path, stop: &AtomicBool) {
    const PART: usize = 180 * RATE as usize;
    hardware::behind_everything();
    let Ok(mut tail) = Tail::open(&dir.join("system.wav")) else { return };
    speakers::begin_ahead();
    let mut first = true;
    let mut part: Vec<f32> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        part.extend(tail.read_new(PART - part.len()).unwrap_or_default());
        if part.len() < PART {
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        let silent = |track: &[f32]| crate::transcribe::loudness(track).filter(|l| *l > 0.002).count() < 50; // tenths of a second
        if first && silent(&part) {
            let Ok(table) = Tail::open(&dir.join("mic.wav")) else { return };
            (tail, first) = (table, false);
            part.clear();
            continue;
        }
        first = false;
        if let Err(e) = speakers::work_ahead(&part, stop) {
            log::warn!("voices ahead: {e:#}");
            return;
        }
        part.clear();
    }
}

/// Whether more than half of a passage of my microphone is the others from the speakers. It is silenced after the call.
fn only_echo(mine: &[f32], theirs: &[f32], from: usize, to: usize) -> bool {
    const AROUND: usize = 3000; // a minute shows how the one follows the other
    let first = to.saturating_sub(AROUND).min(from);
    if first >= to || to > mine.len().min(theirs.len()) {
        return false;
    }
    let only = echo::only_speakers(&mine[first..to], &theirs[first..to]);
    only[from - first..].iter().filter(|o| **o).count() * 2 > to - from
}

/// One track of the running recording.
struct Track {
    tail: Tail,
    live: Live,
    /// Loudness of everything read so far, and the samples that do not fill a step of it yet.
    levels: Vec<f32>,
    rest: Vec<f32>,
    /// Caught up with the recording.
    idle: bool,
}

impl Track {
    fn open(dir: &Path, name: &str, transcriber: &Transcriber) -> Result<Self> {
        Ok(Self { tail: Tail::open(&dir.join(name))?, live: transcriber.live()?, levels: Vec::new(), rest: Vec::new(), idle: true })
    }

    /// The next seconds, a few at a time: both tracks stay in step, and a stop is not waited for.
    fn advance(&mut self, transcriber: &Transcriber, wanted: impl Fn(&[f32], usize, usize) -> bool) -> Result<Vec<Segment>> {
        const STEP: usize = 5 * RATE as usize;
        // A file that cannot be read right now (a virus scanner holds it) is read the next time.
        let samples = self.tail.read_new(STEP).unwrap_or_default();
        self.idle = samples.len() < STEP;
        self.rest.extend_from_slice(&samples);
        let whole = self.rest.len() / echo::FRAME * echo::FRAME;
        self.levels.extend(echo::levels(&self.rest[..whole]));
        self.rest.drain(..whole);
        let frame = |sample: usize| sample / echo::FRAME;
        Ok(self.live.feed(transcriber, &samples, &|from, to| wanted(&self.levels, frame(from), frame(to))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passages_come_back_by_their_sound_and_their_setup() {
        let dir = std::env::temp_dir().join(format!("nf-ahead-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join(FILE));
        let (hello, noise) = (key("parakeet", &[0.1, 0.2]), key("parakeet", &[0.0]));
        let mut ahead = Ahead::open(&dir);
        assert!(ahead.is_empty());
        ahead.keep(hello, &Some(("Hallo \"Mia\"".into(), "de".into(), vec![0.3, 0.9])));
        ahead.keep(noise, &None);
        drop(ahead);
        // The app died in the middle of a line, and of an "ü".
        File::options().append(true).open(dir.join(FILE)).unwrap().write_all(b"[12,[\"H\xc3").unwrap();
        let mut ahead = Ahead::open(&dir);
        assert_eq!(ahead.len(), 2);
        assert_eq!(ahead.get(hello), Some(&Some(("Hallo \"Mia\"".into(), "de".into(), vec![0.3, 0.9]))));
        assert_eq!(ahead.get(noise), Some(&None));
        assert_eq!(ahead.get(key("whisper", &[0.1, 0.2])), None, "another model");
        ahead.keep(key("parakeet", &[0.3]), &None);
        drop(ahead);
        assert_eq!(Ahead::open(&dir).len(), 3, "the cut line spoils nothing");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_what_the_speakers_say_is_left_out() {
        // The others talk in bursts; my microphone hears them quieter and a moment later.
        let burst = |i: usize| if (i / 40) % 3 == 0 { 0.1 + 0.05 * ((i % 7) as f32 / 7.0) } else { 0.0002 };
        let theirs: Vec<f32> = (0..3000).map(burst).collect();
        let echo: Vec<f32> = (0..3000).map(|i| if i < 5 { 0.0002 } else { theirs[i - 5] * 0.2 }).collect();
        assert!(only_echo(&echo, &theirs, 2880, 2920));
        let mut both = echo.clone();
        both[2800..3000].fill(0.2);
        assert!(!only_echo(&both, &theirs, 2800, 3000), "my own voice");
        assert!(!only_echo(&vec![0.0002; 3000], &theirs, 2880, 2920), "a headset");
        assert!(!only_echo(&echo, &theirs[..10], 2880, 2920), "their track is behind");
    }
}
