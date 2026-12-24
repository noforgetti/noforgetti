//! Who speaks when, up to eight voices: NVIDIA's Nemotron 3 Diarization, run through the ONNX Runtime that sherpa-onnx
//! already links. It listens to half a minute at a time and carries on a small memory of how every voice sounded, so a
//! person keeps their place from the first minute to the last, and it can listen while the call still runs.
//!
//! The model only computes one step; what it remembers between two steps is decided here, the way NVIDIA's NeMo and
//! sherpa-onnx (both Apache-2.0) do it: `Memory::remember` and `most_telling`.

use crate::models::VOICES;
use crate::recorder::RATE;
use anyhow::{Result, anyhow, bail};
use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use std::hash::{DefaultHasher, Hasher};
use std::path::Path;
use std::sync::OnceLock;

/// How many voices the model can tell apart.
pub const MOST: usize = 8;

/// Samples of one step of the answer: 10 ms.
pub const FRAME: usize = RATE as usize / 100;

// Everything below counts frames of 80 ms, as the model works inside. A step is 27.2 s and looks 3.2 s further ahead.
const STEP: usize = 340;
const AHEAD: usize = 40;
/// The latest frames, kept as they are.
const RECENT: usize = 40;
/// How many of them move on into the memory of voices at a time.
const MOVE: usize = 300;
/// The memory of voices: 21 s in all.
const CACHE: usize = 264;
/// Numbers per frame.
const WIDE: usize = 512;
/// Answers per frame.
const FINE: usize = 8;

/// Samples a whole step needs, from its first on.
const WINDOW: usize = ((STEP + AHEAD) * FINE - 1) * FRAME + 200;
/// Samples before a step that its first frame still hears.
const BEFORE: usize = 256;

/// How likely each voice speaks, every 10 ms.
pub type Activity = Vec<[f32; MOST]>;

/// The loaded model.
pub struct Model(Session);

impl Model {
    pub fn load(file: &Path, threads: usize) -> Result<Self> {
        let runtime = runtime().ok_or_else(|| anyhow!("the ONNX Runtime cannot run {}", VOICES.name))?;
        // The builder's errors cannot leave their thread, so they become text here.
        let build = || {
            let session = Session::builder(runtime).map_err(|e| e.to_string())?.with_intra_threads(threads).map_err(|e| e.to_string())?;
            // Without it, processors before 2019 or so (no VNNI) cut off sums in a model of 8-bit weights and hear nonsense.
            let mut session = session.with_config_entry("session.x64quantprecision", "1").map_err(|e| e.to_string())?;
            session.commit_from_file(file).map_err(|e| e.to_string())
        };
        build().map(Self).map_err(|e| anyhow!("{}: {e}", VOICES.name))
    }
}

/// Points `ort` at the ONNX Runtime that sherpa-onnx brought along, instead of a second one. It also has to be there
/// before any other model loads: the runtime ends with its last model, and one that loads in that moment fails.
pub(crate) fn runtime() -> Option<&'static Environment> {
    static RUNTIME: OnceLock<Option<Environment>> = OnceLock::new();
    let start = || {
        // SAFETY: the runtime is linked into this program and hands out a table that lives as long as it does; null means
        // that it is too old for the version asked for.
        let table = unsafe {
            let api = ((*ort_sys::OrtGetApiBase().as_ref()?).GetApi)(ort_sys::ORT_API_VERSION);
            api.as_ref()?.clone()
        };
        ort::set_api(table);
        ort::init().with_telemetry(false).build().inspect_err(|e| log::error!("ONNX Runtime: {e}")).ok()
    };
    RUNTIME.get_or_init(start).as_ref()
}

/// What has been heard of one track so far. Feed it the track bit by bit, then `finish`.
#[derive(Clone, Default)]
pub struct Memory {
    /// Fingerprint of the samples fed, to know the same track again.
    heard: DefaultHasher,
    taken: usize,
    last: f32,
    /// The samples still needed, high tones raised; the first is sample `from` of the track.
    waiting: Vec<f32>,
    from: usize,
    pub activity: Activity,
    /// The memory of voices (`cached` frames), then the latest frames.
    context: Vec<f32>,
    cached: usize,
    /// How likely each voice spoke in the frames of the memory; empty until it is full for the first time.
    saved: Activity,
}

impl Memory {
    /// How many samples of the track it has heard.
    pub fn taken(&self) -> usize {
        self.taken
    }

    /// Whether what it heard is the beginning of `track`.
    pub fn began(&self, track: &[f32]) -> bool {
        let Some(beginning) = track.get(..self.taken) else { return false };
        let mut hasher = DefaultHasher::new();
        beginning.iter().for_each(|s| hasher.write_u32(s.to_bits()));
        hasher.finish() == self.heard.finish()
    }

    /// Listens on, as far as whole steps go.
    pub fn feed(&mut self, model: &mut Model, samples: &[f32]) -> Result<()> {
        self.take(samples);
        while self.taken - self.activity.len() * FRAME >= WINDOW {
            self.step(model)?;
        }
        Ok(())
    }

    /// The track is over: listens to the rest.
    pub fn finish(mut self, model: &mut Model) -> Result<Activity> {
        while self.taken - self.activity.len() * FRAME >= FRAME {
            self.step(model)?;
        }
        Ok(self.activity)
    }

    fn take(&mut self, samples: &[f32]) {
        self.waiting.reserve(samples.len());
        for &s in samples {
            self.heard.write_u32(s.to_bits());
            self.waiting.push(if self.taken == 0 { s } else { s - 0.97 * self.last });
            self.last = s;
            self.taken += 1;
        }
    }

    fn step(&mut self, model: &mut Model) -> Result<()> {
        let first = self.activity.len() * FRAME;
        let whole = (self.taken - first).min(WINDOW) / FRAME;
        // One empty frame more at the end, as the model was trained.
        let frames = ((STEP + AHEAD) * FINE).min(whole + 1);
        let done = (STEP * FINE).min(whole);

        // The step's samples with a little before them; silence before the track begins and after it ends.
        let size = (frames - 1) * FRAME + 2 * BEFORE;
        let mut window = vec![0.0f32; size];
        let start = first as isize - BEFORE as isize;
        for (i, sample) in window.iter_mut().enumerate() {
            let at = start + i as isize - self.from as isize;
            *sample = usize::try_from(at).ok().and_then(|at| self.waiting.get(at)).copied().unwrap_or(0.0);
        }
        let known = self.context.len() / WIDE;
        let answer = model.0.run(ort::inputs![
            "frontend/preemphasized" => Tensor::from_array(([1, size], window))?,
            "chunk_mel_length" => Tensor::from_array(((), vec![whole as i64]))?,
            "context_embeds" => Tensor::from_array(([1, known, WIDE], self.context.clone()))?,
            "context_length" => Tensor::from_array(((), vec![known as i64]))?,
        ])?;
        let (_, logits) = answer["logits"].try_extract_tensor::<f32>()?;
        let (_, embeds) = answer["embeds"].try_extract_tensor::<f32>()?;
        let (_, silence) = answer["silence"].try_extract_tensor::<f32>()?;
        if logits.len() < (known * FINE + done) * MOST || silence.len() != WIDE {
            bail!("{} answered in another shape", VOICES.name);
        }
        let likely = |frame: usize| -> [f32; MOST] { std::array::from_fn(|v| 1.0 / (1.0 + (-logits[frame * MOST + v]).exp())) };
        self.activity.extend((known * FINE..known * FINE + done).map(likely));
        if whole > done {
            self.remember(known, embeds, silence, &likely);
        }

        let keep = (self.activity.len() * FRAME).saturating_sub(BEFORE);
        self.waiting.drain(..(keep - self.from).min(self.waiting.len()));
        self.from = keep;
        Ok(())
    }

    /// Carries a step over to the next: the latest frames as they are, and of the older ones those that tell most about
    /// each voice.
    fn remember(&mut self, known: usize, embeds: &[f32], silence: &[f32], likely: &dyn Fn(usize) -> [f32; MOST]) {
        let end = known + STEP;
        let recent = end - self.cached;
        if recent <= RECENT {
            self.context = embeds[..end * WIDE].to_vec();
            return;
        }
        let older = self.cached + recent.min(MOVE.max(recent - RECENT));
        if older <= CACHE {
            self.context = embeds[..end * WIDE].to_vec();
            self.cached = older;
            return;
        }
        let mut spoke = std::mem::take(&mut self.saved);
        for frame in spoke.len()..older {
            let mut mean = [0.0; MOST];
            (0..FINE).for_each(|k| likely(frame * FINE + k).iter().zip(&mut mean).for_each(|(p, m)| *m += p / FINE as f32));
            spoke.push(mean);
        }
        self.context.clear();
        for frame in most_telling(&spoke) {
            self.context.extend_from_slice(frame.map_or(silence, |f| &embeds[f * WIDE..(f + 1) * WIDE]));
            self.saved.push(frame.map_or([0.0; MOST], |f| spoke[f]));
        }
        self.context.extend_from_slice(&embeds[older * WIDE..end * WIDE]);
        self.cached = CACHE;
    }
}

/// Which frames stay in the memory of voices, voice after voice and in time order; `None` is silence. Each voice gets
/// its best frames first: clearly this voice and nobody else. A frame may stay for two voices.
fn most_telling(spoke: &[[f32; MOST]]) -> Vec<Option<usize>> {
    const EACH: usize = CACHE / MOST - 1;
    let ln2 = std::f64::consts::LN_2;
    let mut scored: Vec<(f64, usize)> = Vec::with_capacity(MOST * (spoke.len() + 1));
    for voice in 0..MOST {
        let mut scores: Vec<f64> = spoke
            .iter()
            .enumerate()
            .map(|(t, likely)| {
                let quiet = |v: usize| (1.0 - f64::from(likely[v])).max(0.25).ln();
                let p = f64::from(likely[voice]);
                let others: f64 = (0..MOST).filter(|v| *v != voice).map(quiet).sum();
                // The newer frames a touch higher.
                if p > 0.5 { p.ln() + others + ln2 + if t >= CACHE { 0.05 } else { 0.0 } } else { f64::NEG_INFINITY }
            })
            .collect();
        let newer = |t: usize| if t >= CACHE { 0.05 } else { 0.0 };
        if (0..scores.len()).filter(|&t| scores[t] - newer(t) > 0.0).count() >= EACH / 2 {
            (0..scores.len()).filter(|&t| scores[t] - newer(t) <= 0.0).collect::<Vec<_>>().into_iter().for_each(|t| scores[t] = f64::NEG_INFINITY);
        }
        let mut best: Vec<usize> = (0..scores.len()).collect();
        best.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
        for (rank, &t) in best.iter().take(EACH * 3 / 2).enumerate() {
            scores[t] += if rank < EACH * 3 / 4 { 3.0 * ln2 } else { ln2 };
        }
        // One place for silence between two voices.
        scores.push(f64::INFINITY);
        let from = scored.len();
        scored.extend(scores.into_iter().enumerate().map(|(t, score)| (score, from + t)));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut places: Vec<usize> = scored.iter().take(CACHE).filter(|(score, _)| *score > f64::NEG_INFINITY).map(|(_, place)| *place).collect();
    places.sort_unstable();
    let mut frames: Vec<Option<usize>> = places.into_iter().map(|p| p % (spoke.len() + 1)).map(|t| (t < spoke.len()).then_some(t)).collect();
    frames.resize(CACHE, None);
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(voice: usize, likely: f32) -> [f32; MOST] {
        std::array::from_fn(|v| if v == voice { likely } else { 0.01 })
    }

    #[test]
    fn the_memory_keeps_every_voice_even_a_rare_one() {
        // Voice 0 speaks for 500 frames, voice 1 for 20 in the middle: both stay, and the rare one entirely.
        let mut spoke: Vec<_> = (0..500).map(|_| frame(0, 0.99)).collect();
        spoke.splice(200..220, (0..20).map(|_| frame(1, 0.95)));
        let kept = most_telling(&spoke);
        assert_eq!(kept.len(), CACHE);
        let of = |voice: usize| kept.iter().flatten().filter(|&&t| spoke[t][voice] > 0.5).count();
        assert_eq!(of(1), 20);
        assert!(of(0) > 100, "{}", of(0));
        // Voice after voice, each in time order, silence in between.
        let first_of_1 = kept.iter().position(|f| f.is_some_and(|t| (200..220).contains(&t))).unwrap();
        assert!(kept[..first_of_1].iter().flatten().is_sorted());
        assert_eq!(kept[first_of_1 - 1], None);
    }

    #[test]
    fn a_track_is_known_again_only_with_the_same_beginning() {
        let track: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.1).sin()).collect();
        let mut memory = Memory::default();
        memory.take(&track[..400]);
        memory.take(&track[400..600]);
        assert!(memory.began(&track) && memory.taken() == 600);
        assert!(!memory.began(&track[..500]), "shorter than what it heard");
        let mut other = track.clone();
        other[10] = 0.5;
        assert!(!memory.began(&other));
    }
}
