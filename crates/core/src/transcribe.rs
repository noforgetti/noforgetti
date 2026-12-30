//! Turns 16 kHz tracks into timed text, fully on this computer: Silero VAD finds the speech, the selected
//! sherpa-onnx model decodes each passage. `transcribe_call` does a whole call: both tracks, echo filter,
//! speakers, and one transcript in time order.

use crate::models::{self, Engine, SpeechModel};
use crate::recorder::RATE;
use crate::{ahead::{self, Ahead, Heard}, callnames, cohere::Cohere, config, echo, i18n::t, pace, paths, speakers, spoken, vocabulary};
use anyhow::{Context, Result, anyhow, bail};
use sherpa_onnx::{
    OfflineCanaryModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineTransducerModelConfig, OfflineWhisperModelConfig, SileroVadModelConfig, VadModelConfig, VoiceActivityDetector,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// One passage of one track, in seconds from the track's start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pub start: f32,
    pub end: f32,
    pub text: String,
    /// When each word of the text begins; empty where the model does not say.
    pub words: Vec<f32>,
}

impl Segment {
    /// Whether it is known of every word when it begins.
    fn timed(&self) -> bool {
        !self.words.is_empty() && self.words.len() == self.text.split_whitespace().count()
    }

    /// When each word begins; where the model does not say, they are spread over the passage.
    fn times(&self) -> Vec<f32> {
        if self.timed() { self.words.clone() } else { spoken::spread(&self.text, self.start.into(), self.end.into()).into_iter().map(|t| t as f32).collect() }
    }

    /// Puts the words of a line that was heard later where they belong by their times. A single word there is mostly an
    /// "um", and words that stand beside it already were heard twice.
    fn take_in(&mut self, line: Segment) {
        let at = self.words.partition_point(|time| *time < line.words[0]);
        let mut text: Vec<&str> = self.text.split_whitespace().collect();
        let more: Vec<&str> = line.text.split_whitespace().collect();
        let bare = |word: &str| word.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "");
        let beside: HashSet<String> = text[at.saturating_sub(more.len())..(at + more.len()).min(text.len())].iter().map(|word| bare(word)).collect();
        if more.len() < 2 || more.iter().filter(|word| beside.contains(&bare(word))).count() * 2 >= more.len() {
            return;
        }
        let over = line.words[line.words.len() - 1] + spoken::length(more[more.len() - 1]) as f32;
        text.splice(at..at, more);
        self.text = text.join(" ");
        self.words.splice(at..at, line.words);
        self.end = self.end.max(over);
    }
}

/// The error a job returns when `cancel` was set; find it with `err.downcast_ref::<Cancelled>()`.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("cancelled")
    }
}

impl std::error::Error for Cancelled {}

const SECOND: usize = RATE as usize;

/// The voice detector takes samples in windows of this size.
const WINDOW: usize = 512;

/// A passage whose loudest 100 ms is quieter than this is noise the model turned into words.
const SILENCE_RMS: f32 = 0.004;

/// Half the logical processors: on hybrid CPUs that is the performance cores, and more threads measured
/// twice as slow there.
pub fn threads() -> i32 {
    (std::thread::available_parallelism().map_or(4, |n| n.get()) / 2).max(1) as i32
}

enum Recognizer {
    Onnx(OfflineRecognizer),
    Cohere(Cohere),
}

pub struct Transcriber {
    model: &'static SpeechModel,
    recognizer: Recognizer,
    vad: VadModelConfig,
    terms: Vec<String>,
    language: Option<String>,
    /// Every "um" and every word said twice stays, for models that can do either.
    verbatim: bool,
    /// Passages of this recording that are known already, see `ahead`.
    ahead: Option<RefCell<Ahead>>,
    /// Seconds of speech that no words came of.
    unheard: Cell<f32>,
    /// Why the model stopped hearing. The job fails with it: a note with a hole in it would pass for a whole one.
    broken: RefCell<Option<anyhow::Error>>,
}

impl Transcriber {
    /// Loads `model` (Parakeet takes about 650 MB of memory). Keep it for one job and drop it after:
    /// the app waiting in the tray should stay small. The word list is read here, so an edit applies to
    /// the next job.
    pub fn new(model: &'static SpeechModel, settings: &config::Transcription) -> Result<Self> {
        Self::open(model, settings, threads())
    }

    /// For the live preview while a call runs: one core, so the call app keeps the others. With half the
    /// cores (all performance cores of a hybrid laptop) Teams' sound stuttered while the Live page was open.
    pub fn for_preview(model: &'static SpeechModel, settings: &config::Transcription) -> Result<Self> {
        Self::open(model, settings, 1)
    }

    fn open(model: &'static SpeechModel, settings: &config::Transcription, num_threads: i32) -> Result<Self> {
        let models = &model.folder();
        if !model.installed_in(models) {
            bail!(t("The speech model is not downloaded yet.", "Das Sprachmodell ist noch nicht geladen."));
        }
        let language = model.language_for(&settings.language);
        let terms = vocabulary::terms(&settings.vocabulary);
        let recognizer = if model.engine == Engine::Cohere {
            Recognizer::Cohere(Cohere::start(models, model, language.as_deref(), settings.verbatim)?)
        } else {
            Recognizer::Onnx(onnx_recognizer(models, model, language.as_deref(), &terms, num_threads)?)
        };
        Ok(Self { model, recognizer, vad: vad_config(&models::vad_in(&paths::models_dir())?), terms, language, verbatim: settings.verbatim, ahead: None, unheard: Cell::new(0.0), broken: RefCell::new(None) })
    }

    /// Takes the text of passages that were transcribed while the call ran from `dir`, and keeps new ones there.
    pub fn with_ahead(self, dir: &Path) -> Self {
        Self { ahead: Some(RefCell::new(Ahead::open(dir))), ..self }
    }

    pub fn model(&self) -> &'static SpeechModel {
        self.model
    }

    /// The language the model was set to; `None` when it detects it.
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// The desktop spike's call: one 16 kHz mono WAV, no progress.
    pub fn transcribe(&self, wav: &Path) -> Result<Vec<Segment>> {
        self.transcribe_samples(&read_wav(wav)?, &mut |_| {}, &AtomicBool::new(false))
    }

    /// One track of 16 kHz mono samples. `progress` gets 0..=1; setting `cancel` stops with `Cancelled`.
    pub fn transcribe_samples(&self, samples: &[f32], progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Vec<Segment>> {
        Ok(self.run(samples, true, progress, cancel)?.0)
    }

    /// The segments and the language each passage was heard in (empty where the model does not say). Where the speech model
    /// skipped something inside a passage, or the detector missed somebody beside a humming engine, it listens once more;
    /// `closely`: wherever somebody may have spoken, for people far from the microphone and quiet ones beside loud ones.
    fn run(&self, samples: &[f32], closely: bool, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<(Vec<Segment>, Vec<String>)> {
        /// The share of the progress for hearing everything once, and up to where parts of it are listened to again. The
        /// rest is for what is heard with the words around it.
        const ONCE: f32 = 0.9;
        const AGAIN: f32 = 0.97;
        let vad = self.new_vad(SPEECH)?;
        let faint = closely.then(|| self.new_vad(FAINT)).transpose()?;
        let clear = self.new_vad(if closely { FAINT } else { SPEECH })?;
        let (mut out, mut langs, mut maybe, mut lows) = (Vec::new(), Vec::new(), Vec::new(), [0.0; 2]);
        let mut collect = |detector: &VoiceActivityDetector, filtered: bool| {
            while let Some(speech) = detector.front() {
                let start = speech.start().max(0) as usize;
                let end = start + speech.samples().len();
                if !filtered || hums(&samples[start.min(samples.len())..end.min(samples.len())], speech.samples()) {
                    maybe.push((start, end));
                }
                drop(speech);
                detector.pop();
            }
        };
        for (i, chunk) in samples.chunks(WINDOW).enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled.into());
            }
            vad.accept_waveform(chunk);
            self.drain(&vad, samples, 0, false, &|_, _| true, &mut out, &mut langs);
            if let Some(faint) = &faint {
                faint.accept_waveform(chunk);
                collect(faint, false);
            }
            clear.accept_waveform(&without_lows(chunk, &mut lows));
            collect(&clear, true);
            self.whole()?;
            if i % 32 == 0 {
                progress(ONCE * (i * WINDOW) as f32 / samples.len() as f32);
            }
        }
        vad.flush();
        self.drain(&vad, samples, 0, false, &|_, _| true, &mut out, &mut langs);
        if let Some(faint) = &faint {
            faint.flush();
            collect(faint, false);
        }
        clear.flush();
        collect(&clear, true);
        if !closely {
            let at = |s: f32| (s * RATE as f32) as usize;
            maybe.extend(out.iter().map(|line| (at(line.start), at(line.end))));
        }
        // Mostly it is noise after all: what is not understood here is no speech that went missing.
        let (sure, unheard) = (out.len(), self.unheard.get());
        let again = between(&joined(maybe), &heard(&out), samples.len());
        for (i, &(start, end)) in again.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled.into());
            }
            progress(ONCE + (AGAIN - ONCE) * i as f32 / again.len() as f32);
            let (mut more, mut in_language) = (Vec::new(), Vec::new());
            self.passage(samples, 0, (start, start, end, end), &mut more, &mut in_language);
            for (line, lang) in more.into_iter().zip(in_language) {
                match out[..sure].iter_mut().find(|around| around.start - 0.5 < line.start && line.start < around.end) {
                    Some(around) if around.timed() && line.timed() && line.words[0] < around.end => around.take_in(line),
                    // Said when that line was over: somebody answers. One word alone is mostly an "um".
                    Some(around) if around.timed() && line.timed() && line.words.len() < 2 => {}
                    _ => {
                        out.push(line);
                        langs.push(lang);
                    }
                }
            }
        }
        self.unheard.set(unheard);
        self.whole()?;
        log::info!("{} more passage(s) on listening closely", out.len() - sure);
        let mut both: Vec<_> = out.into_iter().zip(langs).collect();
        both.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
        (out, langs) = both.into_iter().unzip();
        self.in_context(samples, &mut out, &mut |p| progress(AGAIN + (1.0 - AGAIN) * p), cancel)?;
        progress(1.0);
        log::info!("transcribed {:.0} s with {}: {} passage(s)", samples.len() as f32 / RATE as f32, self.model.id, out.len());
        Ok((out, langs))
    }

    /// A "Ja." or a cough heard all by itself comes out in another language now and then ("Thank you." in the middle of a
    /// German call). A few words that nobody says anywhere else in the call are heard again, together with what was said
    /// around them, and what stands there then is taken.
    fn in_context(&self, samples: &[f32], out: &mut Vec<Segment>, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<()> {
        let (odd, said) = odd_ones(out);
        let at = |s: f32| ((s.max(0.0) * RATE as f32) as usize).min(samples.len());
        for (n, &i) in odd.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled.into());
            }
            progress(n as f32 / odd.len() as f32);
            let (start, end) = (out[i].start, out[i].end);
            let from = i.checked_sub(1).map_or(0.0, |before| out[before].end).max(start - 0.6);
            let to = out.get(i + 1).map_or(f32::MAX, |after| after.start).min(end + 0.2);
            let first = at(start - AROUND) as f32 / RATE as f32;
            let Some((text, _, words)) = self.decode(&samples[at(start - AROUND)..at(end + AROUND / 2.0)]) else { continue };
            let (text, words): (Vec<&str>, Vec<f32>) = text.split_whitespace().zip(words.iter().map(|t| first + t)).filter(|(_, t)| (from..to).contains(t)).unzip();
            let text = text.join(" ");
            if fits_better(&text, &out[i].text, &said) {
                (out[i].text, out[i].words) = (text, words);
            }
        }
        out.retain(|line| !line.text.is_empty());
        log::info!("{} passage(s) heard again with what was said around them", odd.len());
        self.whole()
    }

    /// Fails if the model could not hear something since the last time.
    fn whole(&self) -> Result<()> {
        self.broken.take().map_or(Ok(()), Err)
    }

    /// One passage of 16 kHz speech to text, e.g. a piece of a line cut where the speaker changes. Empty
    /// when nothing was understood.
    pub fn recognize(&self, samples: &[f32]) -> String {
        self.decode(samples).map(|(text, ..)| text).unwrap_or_default()
    }

    /// Live text during a call, one per track.
    pub fn live(&self) -> Result<Live> {
        Ok(Live { vad: self.new_vad(SPEECH)?, recent: Vec::new(), kept_from: 0, pending: Vec::new() })
    }

    fn new_vad(&self, speech: f32) -> Result<VoiceActivityDetector> {
        let mut config = self.vad.clone();
        config.silero_vad.threshold = speech;
        VoiceActivityDetector::create(&config, 60.0).ok_or_else(|| {
            log::error!("could not load the voice detector");
            anyhow!(not_loaded())
        })
    }

    /// Decodes every passage the detector has closed and `wanted` (its samples from, to) lets through. `audio` holds the
    /// track from sample `base` on; with `growing`, a passage waits until the sound after it is there too, so that it is
    /// cut exactly as in the finished track.
    #[allow(clippy::too_many_arguments)]
    fn drain(&self, vad: &VoiceActivityDetector, audio: &[f32], base: usize, growing: bool, wanted: &dyn Fn(usize, usize) -> bool, out: &mut Vec<Segment>, langs: &mut Vec<String>) {
        while let Some(speech) = vad.front() {
            let start = speech.start().max(0) as usize;
            let end = start + speech.samples().len();
            if growing && end + SECOND / 5 > base + audio.len() {
                break;
            }
            vad.pop();
            let at = |sample: usize| sample.clamp(base, base + audio.len()) - base;
            if peak_rms(&audio[at(start)..at(end)]) < SILENCE_RMS || !wanted(start, end) {
                continue;
            }
            // Silero reports speech a little late, which swallowed first words ("Guten Morgen" -> "Morgen"):
            // decode with 0.3 s lead-in and 0.2 s tail from the track instead of the detector's own samples.
            self.passage(audio, base, (start.saturating_sub(LEAD_IN), start, end, end + TAIL), out, langs);
        }
    }

    /// Hears the speech from `start` to `end` with the sound around it (`from`, `to`), in several pieces if it is long.
    fn passage(&self, audio: &[f32], base: usize, (from, start, end, to): (usize, usize, usize, usize), out: &mut Vec<Segment>, langs: &mut Vec<String>) {
        let at = |sample: usize| sample.clamp(base, base + audio.len()) - base;
        let mut edges = vec![start];
        edges.extend(cuts(&audio[at(start)..at(end)]).iter().map(|cut| start + cut));
        edges.push(end);
        for (i, edge) in edges.windows(2).enumerate() {
            let from = if i == 0 { from.max(base) } else { edge[0] };
            let to = if edge[1] == end { to } else { edge[1] };
            let (first, start, end) = (from as f32 / RATE as f32, edge[0] as f32 / RATE as f32, edge[1] as f32 / RATE as f32);
            if let Some((text, lang, words)) = self.decode(&audio[at(from)..at(to)]) {
                let words = words.iter().map(|t| (first + t).clamp(start, end)).collect();
                out.push(Segment { start, end, text, words });
                langs.push(lang);
            } else {
                self.unheard.set(self.unheard.get() + end - start);
            }
        }
    }

    fn decode(&self, samples: &[f32]) -> Heard {
        let Some(ahead) = &self.ahead else { return self.hear(samples) };
        let setup = format!("{} {:?} {:?}{}", self.model.dir, self.language, self.terms, if self.verbatim { " verbatim" } else { "" });
        let key = ahead::key(&setup, samples);
        if let Some(known) = ahead.borrow().get(key) {
            return known.clone();
        }
        let heard = self.hear(samples);
        if self.broken.borrow().is_none() {
            ahead.borrow_mut().keep(key, &heard);
        }
        heard
    }

    fn hear(&self, samples: &[f32]) -> Heard {
        let recognizer = match &self.recognizer {
            Recognizer::Onnx(recognizer) => recognizer,
            Recognizer::Cohere(cohere) => {
                let text = cohere.hear(samples).map_err(|e| *self.broken.borrow_mut() = Some(e)).ok()?;
                let text = vocabulary::respell(&without_inventions(&text, &mut Vec::new())?, &self.terms);
                return (!text.is_empty()).then(|| (text, String::new(), Vec::new()));
            }
        };
        let stream = recognizer.create_stream();
        if self.model.takes_vocabulary() && !self.terms.is_empty() {
            // The search that knows the word list prefers short answers and drops words, unless each one counts.
            stream.set_option("length_reward", "0.5");
        }
        stream.accept_waveform(RATE as i32, samples);
        recognizer.decode(&stream);
        let result = stream.get_result()?;
        let (text, tokens) = without_unknown(&result.text, &result.tokens);
        let mut text = text.trim().to_string();
        if self.model.engine == Engine::Whisper {
            text = whisper_clean(&text)?;
        }
        let (text, mut words) = timed_words(&text, &tokens, result.timestamps.as_deref().unwrap_or_default());
        // One time for a whole passage says nothing about who speaks where in it.
        if text.split_whitespace().any(without_spaces) {
            words.clear();
        }
        let text = without_inventions(&text, &mut words)?;
        let text = vocabulary::respell(&text, &self.terms);
        (!text.is_empty()).then(|| (text, result.lang.trim_matches(['<', '|', '>', ' ']).to_string(), words))
    }
}

/// The model as sherpa-onnx runs it, on the processor.
fn onnx_recognizer(models: &Path, model: &SpeechModel, language: Option<&str>, terms: &[String], num_threads: i32) -> Result<OfflineRecognizer> {
    let file = |part: &str, ext: &str| {
        model.files.iter().find(|f| f.name().contains(part) && f.name().ends_with(ext)).map(|f| path(&models.join(f.path)))
    };
    let onnx = |part: &str| file(part, ".onnx");

    let mut cfg = OfflineRecognizerConfig::default();
    let m = &mut cfg.model_config;
    match model.engine {
        Engine::Transducer => {
            m.transducer = OfflineTransducerModelConfig { encoder: onnx("encoder"), decoder: onnx("decoder"), joiner: onnx("joiner") };
            m.model_type = Some("nemo_transducer".into());
        }
        Engine::Canary => {
            m.canary = OfflineCanaryModelConfig {
                encoder: onnx("encoder"),
                decoder: onnx("decoder"),
                src_lang: language.map(String::from),
                tgt_lang: language.map(String::from),
                use_pnc: true,
            }
        }
        Engine::Cohere => unreachable!("it has a server of its own"),
        Engine::Omnilingual => m.omnilingual.model = onnx("model"),
        Engine::Whisper => {
            m.whisper = OfflineWhisperModelConfig {
                encoder: onnx("encoder"),
                decoder: onnx("decoder"),
                // Empty lets Whisper detect the language.
                language: Some(language.unwrap_or_default().into()),
                task: Some("transcribe".into()),
                ..Default::default()
            }
        }
    }
    m.tokens = file("tokens", ".txt");
    m.num_threads = num_threads;
    m.provider = Some("cpu".into());
    cfg.decoding_method = Some("greedy_search".into());

    // Steering needs beam search. Without a word list it makes about 3 % fewer mistakes for half as much processor
    // time again, which nobody notices in the text but everybody hears in the fan.
    let hotwords = match (&m.tokens, model.takes_vocabulary() && !terms.is_empty()) {
        (Some(tokens), true) => write_hotwords(Path::new(tokens), terms)?,
        _ => None,
    };
    if let Some(file) = &hotwords {
        cfg.decoding_method = Some("modified_beam_search".into());
        cfg.max_active_paths = 4;
        cfg.hotwords_file = Some(path(file));
        cfg.hotwords_score = vocabulary::BOOST;
    }

    log::info!("loading {} ({}, {} threads)", model.id, language.unwrap_or("language detected"), m.num_threads);
    crate::diarize::runtime();
    let recognizer = OfflineRecognizer::create(&cfg);
    // Read while loading; it holds the user's names, so it does not stay on disk.
    if let Some(file) = hotwords {
        let _ = std::fs::remove_file(file);
    }
    recognizer.ok_or_else(|| {
        log::error!("could not load the speech model {}", model.id);
        anyhow!(not_loaded())
    })
}

/// Whether this "word" is a stretch of Japanese, Chinese, Thai and the like, which write no spaces between words.
fn without_spaces(word: &str) -> bool {
    let unspaced = |c: char| matches!(c, '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' | '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}');
    word.chars().filter(|c| unspaced(*c)).count() > 8
}

/// Parakeet writes "<unk>" for a sign it has no letter for. Before a number that is the paragraph sign ("in<unk> 70
/// Absatz 6"), elsewhere a quotation mark that nobody misses.
fn without_unknown(text: &str, tokens: &[String]) -> (String, Vec<String>) {
    const UNKNOWN: &str = "<unk>";
    let (mut out, mut signs) = (String::with_capacity(text.len()), Vec::new());
    for (i, part) in text.split(UNKNOWN).enumerate() {
        if i > 0 {
            signs.push(if part.trim_start().starts_with(|c: char| c.is_ascii_digit()) { " §" } else { "" });
            out.push_str(signs[i - 1]);
        }
        out.push_str(part);
    }
    let mut signs = signs.into_iter();
    let tokens = tokens.iter().map(|token| if token == UNKNOWN { signs.next().unwrap_or_default().to_string() } else { token.clone() }).collect();
    (out, tokens)
}

/// The text and when each of its words begins: with the token that has a space before it. sherpa-onnx drops the space
/// before a currency sign ("a$34 job"), which spoils the text and leaves more times than words, so it is put back.
fn timed_words(text: &str, tokens: &[String], times: &[f32]) -> (String, Vec<f32>) {
    let mut letters = Vec::new(); // what the tokens spell: the letter, its time, whether a space comes before it
    let mut space = true;
    for (token, &time) in tokens.iter().zip(times) {
        for c in token.chars() {
            if matches!(c, ' ' | '\u{2581}') {
                space = true;
            } else {
                letters.push((c, time, std::mem::take(&mut space)));
            }
        }
    }
    let (mut spelled, mut starts, mut next) = (String::with_capacity(text.len()), Vec::new(), letters.iter());
    for word in text.split_whitespace() {
        for (i, c) in word.chars().enumerate() {
            let Some(&(_, time, first)) = next.next().filter(|letter| letter.0 == c) else {
                return (text.to_string(), letters.iter().filter(|letter| letter.2).map(|letter| letter.1).collect());
            };
            if i == 0 || first && "$€£¥".contains(c) {
                if !starts.is_empty() {
                    spelled.push(' ');
                }
                starts.push(time);
            }
            spelled.push(c);
        }
    }
    (spelled, starts)
}

/// Where to cut a passage that is too long to be heard in one go, each time at the quietest moment. The voice detector
/// ends a passage at a pause, and a lively round makes none for minutes: Whisper hears no more than 30 s, and the
/// memory the other models need grows with the length.
fn cuts(passage: &[f32]) -> Vec<usize> {
    const TENTH: usize = SECOND / 10;
    let loud: Vec<f32> = loudness(passage).collect();
    let (mut cuts, mut from) = (Vec::new(), 0);
    while loud.len() - from > 290 {
        let around = |i: usize| loud[i - 1] + loud[i] + loud[i + 1];
        from = (from + 150..from + 270).min_by(|&a, &b| around(a).total_cmp(&around(b))).unwrap();
        cuts.push(from * TENTH + TENTH / 2);
    }
    cuts
}

/// Live text for one track while a call runs: feed it the new samples every few seconds, it returns the
/// passages that ended since. sherpa-onnx streams only with separate streaming models, so this runs the
/// loaded model on each passage the voice detector closes: a line appears a moment after someone stops talking,
/// and no second model sits in memory.
pub struct Live {
    vad: VoiceActivityDetector,
    /// The last stretch of the track, for the lead-in; `recent[0]` is sample `kept_from`.
    recent: Vec<f32>,
    kept_from: usize,
    pending: Vec<f32>,
}

impl Live {
    /// Times are seconds since the first sample fed. `wanted` may leave a passage out (its samples from, to).
    pub fn feed(&mut self, transcriber: &Transcriber, samples: &[f32], wanted: &dyn Fn(usize, usize) -> bool) -> Vec<Segment> {
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() / WINDOW * WINDOW;
        let (mut out, mut langs) = (Vec::new(), Vec::new());
        for chunk in self.pending[..whole].chunks(WINDOW) {
            self.recent.extend_from_slice(chunk);
            self.vad.accept_waveform(chunk);
            transcriber.drain(&self.vad, &self.recent, self.kept_from, true, wanted, &mut out, &mut langs);
        }
        self.pending.drain(..whole);
        // A passage still being spoken is needed from its beginning. Most are over within 15 s, a lively round can go on
        // for minutes; the limit keeps memory flat over hours.
        let keep = if self.vad.detected() || !self.vad.is_empty() { 180 } else { 30 };
        let excess = self.recent.len().saturating_sub(keep * SECOND);
        self.recent.drain(..excess);
        self.kept_from += excess;
        out
    }
}

/// The sound without the lows, for the voice detector. An engine, a fridge or an air conditioner hums below the voices,
/// and the detector is deaf to people beside it whom the speech model, which gets everything, understands. Only for
/// what [`hums`]: elsewhere it cuts passages worse (Dec 2026). A high pass of the second order at 200 Hz; `state` goes
/// from one chunk of a track to the next.
fn without_lows(chunk: &[f32], state: &mut [f32; 2]) -> Vec<f32> {
    // Left to fade out in silence, the state gets so small that processors take a hundred times as long for each sample.
    if chunk.iter().all(|&x| x == 0.0) {
        *state = [0.0; 2];
        return chunk.to_vec();
    }
    let (sin, cos) = (std::f32::consts::TAU * 200.0 / RATE as f32).sin_cos();
    let alpha = sin * std::f32::consts::FRAC_1_SQRT_2;
    let (a0, a1, a2) = (1.0 + alpha, -2.0 * cos, 1.0 - alpha);
    let (b0, b1) = ((1.0 + cos) / 2.0 / a0, -(1.0 + cos) / a0);
    chunk
        .iter()
        .map(|&x| {
            let y = b0 * x + state[0];
            *state = [b1 * x - a1 / a0 * y + state[1], b0 * x - a2 / a0 * y];
            y
        })
        .collect()
}

/// Whether something hums louder than all that is left `without_lows`. Where nothing hums, the filtered copy finds no
/// speech that was missing, only noise the speech model makes words of, and in the user's microphone the others from the
/// speakers. Voices alone have up to 2.4 times the power with their lows, beside a fridge or an engine it is 7 to 50
/// times (Dec 2026).
fn hums(all: &[f32], without_lows: &[f32]) -> bool {
    let power = |samples: &[f32]| samples.iter().map(|s| s * s).sum::<f32>();
    power(all) > 4.0 * power(without_lows)
}

/// How sure the voice detector must be, from 0 to 1, that something is speech.
const SPEECH: f32 = 0.4;

/// The same for listening closely. Used for everything, it would run separate passages into one, and a passage in two
/// languages loses words. The user's microphone in a call is not listened to closely: what is left there of the others
/// from the speakers would become text (Dec 2026).
const FAINT: f32 = 0.15;

/// A passage is heard with this much of the sound before and after it, in samples.
const LEAD_IN: usize = SECOND * 3 / 10;
const TAIL: usize = SECOND / 5;

/// Seconds of the call heard before a passage that made no sense by itself, and half of it after.
const AROUND: f32 = 10.0;

fn bare_words(text: &str) -> impl Iterator<Item = String> {
    text.split_whitespace().map(|word| word.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "")).filter(|word| !word.is_empty())
}

/// How many words of the text are `said` elsewhere in the call, and how many it has.
fn familiar(text: &str, said: &HashSet<String>) -> (usize, usize) {
    bare_words(text).fold((0, 0), |(known, all), word| (known + usize::from(said.contains(&word)), all + 1))
}

/// Whether `new` belongs to the call more than `old` and loses none of its familiar words. Nothing at all is better only
/// than what the model makes of a cough: any other word may have been said, however strange it is.
fn fits_better(new: &str, old: &str, said: &HashSet<String>) -> bool {
    const COUGH: [&str; 16] = ["thank", "you", "yeah", "yes", "okay", "oh", "uh", "um", "mm", "hmm", "mmhmm", "uhhuh", "so", "the", "its", "whats"];
    let ((known, all), (known_before, all_before)) = (familiar(new, said), familiar(old, said));
    match all {
        0 => known_before == 0 && bare_words(old).all(|word| COUGH.contains(&word.as_str())),
        _ => known >= known_before && known * all_before > known_before * all,
    }
}

/// The short passages of which most words are said nowhere in the longer ones, and the words of those. Figures are not
/// among them: they say nothing about the language.
fn odd_ones(lines: &[Segment]) -> (Vec<usize>, HashSet<String>) {
    let long = |line: &&Segment| bare_words(&line.text).count() > ODD;
    let said: HashSet<String> = lines.iter().filter(long).flat_map(|line| bare_words(&line.text)).filter(|word| word.contains(char::is_alphabetic)).collect();
    // Too little was said to tell what is odd.
    if said.len() < 50 {
        return (Vec::new(), said);
    }
    let odd = (0..lines.len()).filter(|&i| lines[i].timed() && !long(&&lines[i]) && matches!(familiar(&lines[i].text, &said), (known, all) if known * 2 < all)).collect();
    (odd, said)
}

/// The most words of a passage that may have been misheard for want of a sentence around it.
const ODD: usize = 6;

/// When something was understood, in samples: every word as long as it takes to say it, or the whole line where the model
/// gives no times.
fn heard(lines: &[Segment]) -> Vec<(usize, usize)> {
    let at = |s: f32| (s * RATE as f32) as usize;
    let mut out = Vec::new();
    for line in lines {
        if !line.timed() {
            out.push((at(line.start).saturating_sub(LEAD_IN), at(line.end) + TAIL));
            continue;
        }
        for (word, &start) in line.text.split_whitespace().zip(&line.words) {
            // A figure is a word of its own when spoken.
            let long: f32 = word.chars().map(|c| if c.is_ascii_digit() { 0.45 } else { 0.07 }).sum();
            out.push((at(start - 0.1), at(start + 0.2 + long)));
        }
    }
    out
}

/// The stretches of several detectors in order, those that overlap or nearly touch as one.
fn joined(mut stretches: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    stretches.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (start, end) in stretches {
        match out.last_mut() {
            Some(last) if start <= last.1 + LEAD_IN + TAIL => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

/// What of the stretches that may be speech (`maybe`) lies outside what was `heard` already, if there is room for a word or
/// two. The speech model skips whole sentences now and then, mostly where the voice or the language changes: in lively
/// talks a tenth of what it left out came back this way (Dec 2026).
fn between(maybe: &[(usize, usize)], heard: &[(usize, usize)], len: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for &(start, end) in maybe {
        let (mut from, to) = (start.saturating_sub(LEAD_IN), (end + TAIL).min(len));
        for &(a, b) in heard {
            if b > from && a < to {
                out.push((from, a.max(from)));
                from = b;
            }
        }
        out.push((from, to.max(from)));
    }
    out.retain(|(a, b)| b - a >= SECOND * 6 / 5);
    out
}

fn vad_config(file: &Path) -> VadModelConfig {
    VadModelConfig {
        silero_vad: SileroVadModelConfig {
            model: Some(path(file)),
            threshold: SPEECH,
            min_silence_duration: 0.5,
            min_speech_duration: 0.25,
            // Short passages keep times fine for the echo filter and the speakers; turns join them again.
            max_speech_duration: 15.0,
            window_size: WINDOW as i32,
        },
        sample_rate: RATE as i32,
        num_threads: 1,
        provider: Some("cpu".into()),
        ..Default::default()
    }
}

fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The terms as model tokens in a temporary file; `None` when the tokens can spell none of them.
fn write_hotwords(tokens: &Path, terms: &[String]) -> Result<Option<PathBuf>> {
    let text = std::fs::read_to_string(tokens).with_context(|| format!("read {}", tokens.display()))?;
    let known: HashSet<String> = text.lines().filter_map(|l| l.rsplit_once(' ').map(|(token, _)| token.to_string())).collect();
    let lines = vocabulary::tokenize(terms, &known);
    log::info!("word list: {} of {} term(s) steer the decoder", lines.len(), terms.len());
    if lines.is_empty() {
        return Ok(None);
    }
    let file = std::env::temp_dir().join(format!("noforgetti-hotwords-{}-{:?}.txt", std::process::id(), std::thread::current().id()));
    std::fs::write(&file, lines.join("\n"))?;
    Ok(Some(file))
}

/// Loudest 100 ms (RMS) of a passage.
fn peak_rms(samples: &[f32]) -> f32 {
    loudness(samples).fold(0.0, f32::max)
}

fn not_loaded() -> &'static str {
    t(
        "The speech model could not be loaded. Download it again under Settings → Transcription.",
        "Das Sprachmodell lässt sich nicht laden. Lade es unter Einstellungen → Transkription neu.",
    )
}

/// The loudness of each tenth of a second.
pub fn loudness(samples: &[f32]) -> impl Iterator<Item = f32> + '_ {
    samples.chunks(SECOND / 10).map(|w| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt())
}

/// A microphone at the far end of the room, or a call app turned down low, gives a track so quiet that speech passes for
/// silence. Such a track is made louder as a whole, so loud and quiet voices keep their distance. Any other one, and one
/// with nothing in it, stays as it is, sample for sample. Returns whether it was raised.
pub fn raise(samples: &mut [f32]) -> bool {
    let Some(gain) = missing_loudness(samples) else { return false };
    log::info!("a very quiet track is made {gain:.0} times louder");
    samples.iter_mut().for_each(|s| *s = (*s * gain).clamp(-1.0, 1.0));
    true
}

/// How many times louder `raise` makes a track; `None` for one that stays as it is.
fn missing_loudness(samples: &[f32]) -> Option<f32> {
    const NOTHING: f32 = 0.0003; // -70 dB
    const QUIET: f32 = 0.018; // -35 dB; ordinary recordings reach -25 to -8 dB
    const RAISED: f32 = 0.1; // -20 dB, with room for the peaks
    // Pure zeros are a computer that played nothing. They say nothing about how loud people are.
    let mut heard: Vec<f32> = loudness(samples).filter(|l| *l > 0.00001).collect();
    heard.sort_unstable_by(f32::total_cmp);
    heard.get(heard.len() * 99 / 100).filter(|l| (NOTHING..QUIET).contains(*l)).map(|loud| RAISED / loud)
}

/// Whisper writes these for silence or noise; they are never speech.
fn whisper_clean(text: &str) -> Option<String> {
    const NOISE: &[&str] = &["blank_audio", "silence", "music", "inaudible", "applause", "laughter", "noise"];
    const INVENTED: &[&str] = &["you", "thank you.", "thanks for watching!", ".", "..."];
    let (mut kept, mut rest) = (String::new(), text);
    while let Some(i) = rest.find(['[', '(']) {
        let close = if rest[i..].starts_with('[') { ']' } else { ')' };
        match rest[i + 1..].find(close) {
            Some(j) if NOISE.contains(&rest[i + 1..i + 1 + j].trim().to_lowercase().as_str()) => {
                kept.push_str(&rest[..i]);
                kept.push(' ');
                rest = &rest[i + 2 + j..];
            }
            _ => {
                kept.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    kept.push_str(rest);
    let text = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty() && !INVENTED.iter().any(|i| i.eq_ignore_ascii_case(&text))).then_some(text)
}

/// Speech models have learned from subtitled films: in noise they write the subtitles' credits, or one phrase over and
/// over. Such a line goes; a phrase said several times in a row is kept once, and so are its words in `starts`.
fn without_inventions(text: &str, starts: &mut Vec<f32>) -> Option<String> {
    const CREDITS: &[&str] = &[
        "amara.org", "untertitelung des zdf", "untertitel im auftrag des zdf", "untertitelung im auftrag des zdf", "untertitel von stephanie geiges",
        "copyright wdr", "subtitles by the amara", "sous-titres réalisés", "sous-titrage st'", "sous-titrage société", "subtítulos realizados", "subtítulos por la comunidad",
        "sottotitoli creati", "sottotitoli e revisione", "legendas pela comunidade", "napisy stworzone",
    ];
    const ALONE: &[&str] = &["thanks for watching", "thank you for watching", "danke fürs zuschauen", "vielen dank fürs zuschauen", "vielen dank für's zuschauen"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 14 && CREDITS.iter().any(|c| lower.contains(c)) || ALONE.contains(&lower.trim_matches(|c: char| !c.is_alphanumeric())) {
        return None;
    }
    let same = |a: &str, b: &str| a.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case(b.trim_matches(|c: char| !c.is_alphanumeric()));
    // A dictated number may well be "null, null, null, null, null, null".
    const DIGITS: &[&str] = &[
        "null", "nul", "zéro", "cero", "nula", "nulla", "noll", "nolla", "nulis", "nulle", "nič", "ноль", "нуль", "нула", "μηδέν", "eins", "zwei", "zwo", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zero", "oh", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    let digit = |w: &str| w.chars().any(|c| c.is_ascii_digit()) || DIGITS.contains(&w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str());
    let mut kept: Vec<usize> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        // "ja, ja, ja" is how people talk; six times one word or four times one phrase is not.
        let looped = (1..=8).find_map(|n| {
            let times = (1..).take_while(|k| i + (k + 1) * n <= words.len() && (0..n).all(|j| same(words[i + j], words[i + k * n + j]))).count() + 1;
            (times >= if n == 1 { 6 } else { 4 } && !words[i..i + n].iter().all(|w| digit(w))).then_some((n, times))
        });
        let (n, times) = looped.unwrap_or((1, 1));
        kept.extend(i..i + n);
        i += n * times;
    }
    if kept.len() == words.len() {
        return Some(text.to_string()).filter(|t| !t.is_empty());
    }
    if starts.len() == words.len() {
        *starts = kept.iter().map(|&i| starts[i]).collect();
    }
    Some(kept.iter().map(|&i| words[i]).collect::<Vec<_>>().join(" "))
}

/// A 16-bit 16 kHz mono WAV, as the recorder writes it; other files are converted before.
pub fn read_wav(path: &Path) -> Result<Vec<f32>> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("{} {}", crate::i18n::t("Cannot read the recording:", "Die Aufnahme ist nicht zu lesen:"), path.display()))?;
    let spec = r.spec();
    if spec.sample_rate != RATE || spec.channels != 1 || spec.bits_per_sample != 16 || spec.sample_format != hound::SampleFormat::Int {
        bail!("{} is not 16-bit 16 kHz mono", path.display());
    }
    Ok(r.samples::<i16>().map(|s| s.unwrap_or(0) as f32 / i16::MAX as f32).collect())
}

/// A track that waits beside the recording while the other one is worked on: 230 MB for every hour. Without room on the
/// disk it waits in memory.
struct Aside {
    file: PathBuf,
    /// Only what could not be written.
    track: Option<Vec<f32>>,
}

impl Aside {
    fn new(track: Vec<f32>, file: PathBuf) -> Self {
        let write = || -> std::io::Result<()> {
            let mut out = std::io::BufWriter::new(std::fs::File::create(&file)?);
            track.iter().try_for_each(|s| out.write_all(&s.to_le_bytes()))?;
            out.flush()
        };
        let written = write().is_ok();
        Self { file, track: (!written).then_some(track) }
    }

    fn back(mut self) -> Result<Vec<f32>> {
        if let Some(track) = self.track.take() {
            return Ok(track);
        }
        let file = std::fs::File::open(&self.file)?;
        let samples = file.metadata()?.len() as usize / 4;
        let mut track = Vec::with_capacity(samples);
        let (mut file, mut sample) = (std::io::BufReader::new(file), [0; 4]);
        for _ in 0..samples {
            file.read_exact(&mut sample)?;
            track.push(f32::from_le_bytes(sample));
        }
        Ok(track)
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// One line of a call's transcript: a turn of one speaker.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start: f32,
    pub end: f32,
    pub speaker: String,
    pub text: String,
    /// When each word of the text begins.
    pub words: Vec<f32>,
}

#[derive(Debug, Default)]
pub struct Transcript {
    /// Both tracks in time order; consecutive lines of one speaker are joined into one turn.
    pub lines: Vec<Line>,
    /// The language the model was set to, or the one it heard most; `None` when the model does not say.
    pub language: Option<String>,
    /// The others' voiceprints by label, only with `remember_voices` on (they are biometric data). The
    /// pipeline hands them to `VoiceLibrary::keep_recent` once the note exists, so naming a speaker in the
    /// note can remember the voice.
    pub voiceprints: HashMap<String, Vec<f32>>,
    /// The computer played no voice and several spoke into the microphone: people around one table.
    pub room: bool,
    /// The voices on the other side were told apart, so one label is one person.
    pub told_apart: bool,
    /// Who else spoke into the user's microphone during the call, colleagues beside them: their labels in `lines`.
    pub beside: Vec<String>,
    /// Seconds in which the others spoke and the model wrote nothing, as with a language it does not know.
    pub unheard: f32,
}

/// The label of the microphone track.
pub fn me_label() -> &'static str {
    t("Me", "Ich")
}

/// The label of the others' track when speakers are not told apart.
pub fn others_label() -> &'static str {
    t("Participants", "Teilnehmer")
}

/// Consecutive lines of one speaker closer than this become one turn.
const TURN_GAP: f32 = 4.0;

/// A whole call: my microphone and what the computer played (either may be missing, e.g. an imported file
/// is `system` only). `window` is what the call app's window showed meanwhile (`callnames`), empty without. Loads the
/// selected model for this job only. `progress` gets 0..=1; setting `cancel`
/// stops with `Cancelled`.
pub fn transcribe_call(
    mic: Option<&Path>,
    system: Option<&Path>,
    window: &[callnames::Mark],
    settings: &config::Transcription,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<Transcript> {
    // The preview of this very call puts its model away first: two at once are too much for a small computer.
    if let Some(dir) = system.or(mic).and_then(Path::parent) {
        ahead::wait_until_over(dir);
    }
    let began = std::time::Instant::now();
    let folder = system.or(mic).and_then(Path::parent);
    let place = mic.map(|file| file.with_extension("aside"));
    let mut mic = mic.map(read_wav).transpose()?.unwrap_or_default();
    // Muted in the call means nobody heard it: a word to someone in the room does not belong in the note.
    for (from, to) in callnames::muted_stretches(window, mic.len() as f32 / RATE as f32) {
        let at = |s: f32| ((s * RATE as f32) as usize).min(mic.len());
        let (from, to) = (at(from), at(to));
        mic[from..to].fill(0.0);
    }
    let played = || -> Result<Vec<f32>> {
        let mut track = system.map(read_wav).transpose()?.unwrap_or_default();
        raise(&mut track);
        Ok(track)
    };
    // Louder first: speakers turned up over a quiet call are heard in the microphone all the same.
    let mut system = played()?;
    // The first tenth of the progress, where there are two tracks to compare.
    let echo = if mic.is_empty() || system.is_empty() { 0.0 } else { 0.1 };
    let speakers_heard = echo::silence_speakers(&mut mic, &system, &mut |p| progress(echo * p), cancel);
    if cancel.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    let mut progress = |p: f32| progress(echo + (1.0 - echo) * p);

    // Progress follows the audio length; telling speakers apart gets the last fifth, and more where it means hearing
    // lines again.
    let model = models::selected(&settings.model);
    let text = if model.engine == Engine::Cohere { 0.6 } else { 0.8 };
    let total = (mic.len() + system.len()).max(1) as f32;
    let length = mic.len().max(system.len()) as f32 / RATE as f32;
    let (mic_share, system_share) = (text * mic.len() as f32 / total, text * system.len() as f32 / total);
    // One track at a time from here on, and the speech model only now: together they are too much for a small computer.
    let aside = place.map(|file| Aside::new(std::mem::take(&mut mic), file));
    let mut transcriber = Transcriber::new(model, settings)?;
    // What was transcribed while the call ran lies beside the recording.
    if let Some(dir) = folder.filter(|d| d.join(ahead::FILE).is_file()) {
        transcriber = transcriber.with_ahead(dir);
    }
    let (others, heard) = transcriber.run(&system, true, &mut |p| progress(p * system_share), cancel)?;
    let unheard = transcriber.unheard.take();
    if let Some(aside) = aside {
        system = Vec::new();
        mic = aside.back()?;
    }
    // Nobody on the computer's side: people around a table, perhaps all of them far from the microphone.
    let table = others.iter().map(|s| s.end - s.start).sum::<f32>() < 10.0;
    if table {
        raise(&mut mic);
    }
    // A quiet one is heard twice (below), and the progress knows that beforehand.
    let once = if !table && missing_loudness(&mic).is_some() { 0.5 } else { 1.0 };
    let (mut me, mut langs) = transcriber.run(&mic, table, &mut |p| progress(system_share + p * once * mic_share), cancel)?;
    // Beside a call, a quiet microphone is a user far from it, who talks when the others do not, or one who only listens
    // while somebody talks in the room, and that is nobody's business.
    if !table && raise(&mut mic) {
        let (louder, languages) = transcriber.run(&mic, false, &mut |p| progress(system_share + (once + p * (1.0 - once)) * mic_share), cancel)?;
        if in_turns(&louder, &others) {
            (me, langs) = (louder, languages);
        }
    }
    langs.extend(heard);
    let me = echo::remove_echo(me, &others, speakers_heard);
    let known = transcriber.ahead.as_ref().map_or(0, |a| a.borrow().len());
    log::info!("text after {:.0} s ({known} passage(s) known)", began.elapsed().as_secs_f32());
    if known == 0 {
        pace::remember(model.id, began.elapsed().as_secs_f32(), length);
    }
    let language = transcriber.language.clone();
    // Only lines without the times of their words are listened to again. Otherwise the speech model goes before the ones
    // for voices come: 700 MB that a small computer does not have twice.
    let timed = me.iter().chain(&others).all(|line| !line.words.is_empty());
    let transcriber = (!timed).then_some(transcriber);

    let voices = settings.remember_voices.then(speakers::VoiceLibrary::load);
    let mut tell_apart = |track: &[f32], lines: &[Segment], label: &str, people: u8, share: (f32, f32)| {
        let wanted = speakers::Wanted { label, recognize: &|piece| transcriber.as_ref().map_or_else(String::new, |t| t.recognize(piece)), library: voices.as_ref(), people };
        speakers::separate(track, lines, &wanted, &mut |p| progress(text + (1.0 - text) * (share.0 + (share.1 - share.0) * p)), cancel)
    };
    // (Almost) nobody spoke on the computer's side: a meeting around one table, everyone at this microphone, perhaps with
    // a short video in between. Which of the voices is the user's cannot be heard, so all get a number; with one voice it
    // stays "Me".
    let mut around_table = speakers::Separated::default();
    let mut at_mine = speakers::Separated::default();
    if settings.separate_speakers && hardly_spoke(&others, &me) {
        around_table = tell_apart(&mic, &me, me_label(), settings.people, (0.0, 0.5))?;
    } else if settings.separate_speakers {
        // Several people may share the user's microphone in a call. Only what was said there needs listening to.
        let (said, moved) = only_lines(&mic, &me);
        at_mine = tell_apart(&said, &moved, me_label(), 0, (0.0, 0.25))?;
        beside_me(&mut at_mine, &said);
        move_back(&mut at_mine.lines, &moved, &me);
    }
    drop(mic);
    let room = around_table.lines.iter().map(|(_, speaker)| speaker).collect::<HashSet<_>>().len() > 1;
    let mut separated = if settings.separate_speakers && !room {
        if system.is_empty() {
            system = played()?;
        }
        tell_apart(&system, &others, others_label(), settings.people, (0.25, 1.0))?
    } else {
        speakers::Separated::single(&others, others_label())
    };
    log::info!("voices after {:.0} s", began.elapsed().as_secs_f32());
    if let Some(transcriber) = &transcriber {
        transcriber.whole()?;
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }

    let mut said: Vec<callnames::Said> = separated.lines.iter_mut().map(|(s, speaker)| callnames::Said { start: s.start, end: s.end, speaker }).collect();
    let spoken = |lines: &[Segment]| lines.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>();
    // Zoom does not say which tile is the user's; their microphone does.
    let shown = match callnames::own_name(window, &spoken(&me), &spoken(&others)) {
        Some(name) => std::borrow::Cow::Owned(callnames::without(window, &name)),
        None => window.into(),
    };
    let named = callnames::name_voices(&mut said, &shown, separated.told_apart);
    if !named.is_empty() {
        separated.voiceprints = separated.voiceprints.into_iter().map(|(label, print)| (named.get(&label).cloned().unwrap_or(label), print)).collect();
    }

    let beside = count_on(&mut separated, &mut at_mine);
    let mine = if room {
        separated.voiceprints = around_table.voiceprints;
        around_table.lines
    } else if beside.is_empty() {
        speakers::Separated::single(&me, me_label()).lines
    } else {
        separated.voiceprints.extend(at_mine.voiceprints);
        at_mine.lines
    };
    let lines: Vec<Line> = mine.into_iter().chain(separated.lines).map(|(s, speaker)| Line { start: s.start, end: s.end, speaker, words: s.times(), text: s.text }).collect();
    progress(1.0);
    Ok(Transcript {
        lines: turns(lines),
        language: language.or_else(|| most_common(langs)),
        voiceprints: separated.voiceprints,
        room,
        told_apart: separated.told_apart,
        beside,
        unheard,
    })
}

/// The track with nothing but its lines, one after the other, and the lines where they are then.
fn only_lines(track: &[f32], lines: &[Segment]) -> (Vec<f32>, Vec<Segment>) {
    let mut out: Vec<f32> = Vec::new();
    let moved = lines
        .iter()
        .map(|line| {
            let from = ((line.start - 0.2).max(0.0) * RATE as f32) as usize;
            let to = (((line.end + 0.2) * RATE as f32) as usize).min(track.len());
            let by = out.len() as f32 / RATE as f32 - from as f32 / RATE as f32;
            out.extend_from_slice(&track[from.min(to)..to]);
            Segment { start: line.start + by, end: line.end + by, words: line.words.iter().map(|w| w + by).collect(), text: line.text.clone() }
        })
        .collect();
    (out, moved)
}

/// The pieces of `moved` lines back to where the lines were.
fn move_back(pieces: &mut [(Segment, String)], moved: &[Segment], lines: &[Segment]) {
    for (piece, _) in pieces {
        let i = moved.partition_point(|line| line.start <= piece.start + 0.01).saturating_sub(1);
        let Some(by) = moved.get(i).map(|line| lines[i].start - line.start) else { continue };
        piece.start += by;
        piece.end += by;
        piece.words.iter_mut().for_each(|w| *w += by);
    }
}

/// Which voice at the user's microphone is theirs during a call: the one nearest to it, so the loudest. It becomes "Me",
/// and so does every voice that is not surely somebody else: one that only comes before or after another is the user with
/// another microphone.
fn beside_me(at_mine: &mut speakers::Separated, track: &[f32]) {
    let mut voices: HashMap<String, (f32, Vec<f32>)> = HashMap::new(); // seconds, loudness of each line
    for (line, speaker) in &at_mine.lines {
        let (seconds, levels) = voices.entry(speaker.clone()).or_default();
        *seconds += line.end - line.start;
        let at = |s: f32| ((s.max(0.0) * RATE as f32) as usize).min(track.len());
        levels.push(peak_rms(&track[at(line.start)..at(line.end).max(at(line.start))]));
    }
    voices.values_mut().for_each(|(_, levels)| levels.sort_unstable_by(f32::total_cmp));
    let middle = |levels: &[f32]| levels[levels.len() / 2];
    let loudest = voices.values().map(|v| middle(&v.1)).fold(0.0, f32::max);
    // Of those as near as the loudest (3 dB) the one who talks most.
    let near = voices.iter().filter(|(_, v)| middle(&v.1) >= 0.7 * loudest);
    let Some(me) = near.max_by(|a, b| a.1.0.total_cmp(&b.1.0)).map(|(speaker, _)| speaker.clone()) else { return };
    let said = || at_mine.lines.iter().map(|(line, speaker)| (speaker.as_str(), line.end - line.start));
    let others: HashSet<String> = voices.into_keys().filter(|speaker| *speaker != me && speakers::take_turns(said(), &me, speaker)).collect();
    at_mine.voiceprints.retain(|speaker, _| others.contains(speaker));
    at_mine.lines.iter_mut().filter(|(_, speaker)| !others.contains(speaker)).for_each(|(_, speaker)| *speaker = me_label().into());
}

/// Numbers the people beside the user after those on the other side, and returns their labels.
fn count_on(others: &mut speakers::Separated, at_mine: &mut speakers::Separated) -> Vec<String> {
    let mut beside: Vec<String> = Vec::new();
    for (_, speaker) in &at_mine.lines {
        if speaker != me_label() && !beside.contains(speaker) {
            beside.push(speaker.clone());
        }
    }
    if beside.is_empty() {
        return beside;
    }
    let rename = |of: &mut speakers::Separated, names: &HashMap<String, String>| {
        of.lines.iter_mut().for_each(|(_, speaker)| if let Some(name) = names.get(speaker) { *speaker = name.clone() });
        of.voiceprints = std::mem::take(&mut of.voiceprints).into_iter().map(|(speaker, print)| (names.get(&speaker).cloned().unwrap_or(speaker), print)).collect();
    };
    if others.told_apart {
        rename(others, &HashMap::from([(others_label().to_string(), speakers::participant(1))]));
    }
    // After the highest, not after how many there are: the call's window may have named some of them.
    let taken = |s: &str| s.rsplit(' ').next().and_then(|n| n.parse::<usize>().ok());
    let mut number = others.lines.iter().filter(|(_, s)| speakers::is_numbered(s)).filter_map(|(_, s)| taken(s)).max().unwrap_or(0);
    // A saved voice keeps its name.
    let names: HashMap<String, String> = beside
        .iter()
        .filter(|speaker| speakers::is_numbered(speaker))
        .map(|speaker| {
            number += 1;
            (speaker.clone(), speakers::participant(number))
        })
        .collect();
    rename(at_mine, &names);
    beside.into_iter().map(|speaker| names.get(&speaker).cloned().unwrap_or(speaker)).collect()
}

/// Whether `me` talks with the others and not beside them: into what they say less than half as often as chance would have it.
fn in_turns(me: &[Segment], others: &[Segment]) -> bool {
    let end = me.iter().chain(others).map(|s| s.end).fold(1.0, f32::max);
    let spoke = |lines: &[Segment]| lines.iter().map(|s| s.end - s.start).sum::<f32>();
    let over: f32 = me.iter().flat_map(|m| others.iter().map(move |o| (m.end.min(o.end) - m.start.max(o.start)).max(0.0))).sum();
    over < 0.5 * spoke(me) * spoke(others) / end
}

/// Whether the computer's side was as good as silent: under ten seconds of speech, and little beside the microphone's.
fn hardly_spoke(others: &[Segment], me: &[Segment]) -> bool {
    let spoke = |lines: &[Segment]| lines.iter().map(|s| s.end - s.start).sum::<f32>();
    spoke(others) < 10.0f32.min(spoke(me) / 10.0) || others.is_empty()
}

/// An imported file: one track, so it counts as "the others" and goes through speaker separation like a
/// call's system track. Same progress and cancel rules as `transcribe_call`.
pub fn transcribe_file(wav: &Path, settings: &config::Transcription, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Transcript> {
    transcribe_call(None, Some(wav), &[], settings, progress, cancel)
}

/// Silences the moments in which this side only hears the `other` one: that one is clearly louder (10 dB) for a fifth of a
/// second around them. Whoever talks at the same time is louder on their own side than that and stays, untouched.
fn silence_other_side(side: &mut [f32], other: &[f32]) {
    const AROUND: usize = 10;
    let (mine, theirs) = (echo::levels(side), echo::levels(other));
    let loudest = |levels: &[f32], i: usize| levels[i.saturating_sub(AROUND).min(levels.len())..(i + AROUND + 1).min(levels.len())].iter().fold(0.0f32, |a, &b| a.max(b));
    for (i, frame) in side.chunks_mut(echo::FRAME).enumerate() {
        if loudest(&mine, i) * 3.16 < loudest(&theirs, i) {
            frame.fill(0.0);
        }
    }
}

/// One side of a recording that keeps two apart. What it hears of the `other` one is taken out first.
pub fn transcribe_side(wav: &Path, other: &Path, settings: &config::Transcription, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Transcript> {
    let own = wav.with_extension("own.wav");
    let mut side = read_wav(wav)?;
    silence_other_side(&mut side, &read_wav(other)?);
    let mut out = crate::recorder::WavWriter::create(&own)?;
    out.append(&side.iter().map(|s| (s * i16::MAX as f32).round() as i16).collect::<Vec<_>>())?;
    out.finalize()?;
    drop(side);
    transcribe_file(&own, settings, progress, cancel)
}

/// Both sides as one transcript, the people numbered in the order they speak. A saved voice keeps its name.
pub fn join_sides(sides: [Transcript; 2]) -> Transcript {
    /// Before a label that only means something on its own side.
    const OF_SIDE: char = '\u{1}';
    let mut all = Transcript { told_apart: true, ..Default::default() };
    let mut voices = Vec::new();
    for (i, side) in sides.into_iter().enumerate() {
        let of = |label: String| if label == others_label() || speakers::is_numbered(&label) { format!("{OF_SIDE}{i}{label}") } else { label };
        all.lines.extend(side.lines.into_iter().map(|line| Line { speaker: of(line.speaker), ..line }));
        voices.extend(side.voiceprints.into_iter().map(|(label, print)| (of(label), print)));
        all.language = all.language.or(side.language);
        all.unheard += side.unheard;
    }
    all.lines = turns(all.lines);
    let mut names: HashMap<String, String> = HashMap::new();
    let mut number = 0;
    for line in &mut all.lines {
        let name = names.entry(line.speaker.clone()).or_insert_with(|| {
            if !line.speaker.starts_with(OF_SIDE) {
                return line.speaker.clone();
            }
            number += 1;
            speakers::participant(number)
        });
        line.speaker = name.clone();
    }
    all.voiceprints = voices.into_iter().filter_map(|(label, print)| Some((names.get(&label)?.clone(), print))).collect();
    all
}

/// Lines of both tracks in time order, consecutive lines of one speaker joined: reads like a conversation. A turn
/// stops growing after a minute, so a long talk (a lecture, a monologue) keeps a time stamp now and then to jump to.
fn turns(mut lines: Vec<Line>) -> Vec<Line> {
    const LONGEST: f32 = 60.0;
    lines.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        match out.last_mut() {
            Some(last) if last.speaker == line.speaker && line.start - last.end <= TURN_GAP && last.end - last.start < LONGEST => {
                last.end = last.end.max(line.end);
                last.text = format!("{} {}", last.text, line.text);
                last.words.extend(line.words);
            }
            _ => out.push(line),
        }
    }
    out
}

fn most_common(langs: Vec<String>) -> Option<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for lang in langs.into_iter().filter(|l| !l.is_empty()) {
        *counts.entry(lang).or_default() += 1;
    }
    counts.into_iter().max_by_key(|(_, n)| *n).map(|(lang, _)| lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: f32, end: f32, speaker: &str, text: &str) -> Line {
        Line { start, end, speaker: speaker.into(), text: text.into(), words: vec![start; text.split_whitespace().count()] }
    }

    #[test]
    fn a_side_keeps_its_own_voice_and_loses_the_other_one() {
        // A second each: I talk, they talk, both at once with me the quieter one, nobody.
        let voice = |loud: [f32; 4], pitch: f32| -> Vec<f32> { (0..64_000).map(|i| (i as f32 * pitch).sin() * loud[i / 16_000]).collect() };
        let (me, they) = (voice([0.3, 0.0, 0.15, 0.0], 0.1), voice([0.0, 0.3, 0.3, 0.0], 0.17));
        let mut side: Vec<f32> = me.iter().zip(&they).map(|(m, t)| m + 0.12 * t).collect();
        let before = side.clone();
        silence_other_side(&mut side, &they.iter().zip(&me).map(|(t, m)| t + 0.12 * m).collect::<Vec<_>>());
        assert_eq!(side[..16_000], before[..16_000], "my words stay as they are");
        assert!(side[20_000..28_000].iter().all(|&s| s == 0.0), "theirs are gone");
        assert_eq!(side[32_000..48_000], before[32_000..48_000], "both at once stays");
    }

    #[test]
    fn two_sides_become_one_talk_with_numbered_people() {
        let side = |lines: Vec<Line>, voice: &str| Transcript { lines, voiceprints: HashMap::from([(voice.to_string(), vec![voice.len() as f32])]), ..Default::default() };
        let (both, second) = (others_label(), speakers::participant(2));
        let right = side(vec![line(0.0, 1.0, both, "Hello."), line(5.0, 6.0, both, "Yes.")], both);
        let left = side(vec![line(2.0, 3.0, &second, "Hi."), line(5.5, 7.0, "Mia Berg", "Good.")], &second);
        let all = join_sides([left, right]);
        let said: Vec<(&str, &str)> = all.lines.iter().map(|l| (l.speaker.as_str(), l.text.as_str())).collect();
        let (one, two) = (speakers::participant(1), speakers::participant(2));
        assert_eq!(said, [(one.as_str(), "Hello."), (&two, "Hi."), (&one, "Yes."), ("Mia Berg", "Good.")]);
        assert_eq!(all.voiceprints, HashMap::from([(one.clone(), vec![both.len() as f32]), (two.clone(), vec![second.len() as f32])]));
    }

    #[test]
    fn a_track_set_aside_comes_back_as_it_was_and_leaves_nothing() {
        let dir = std::env::temp_dir().join(format!("noforgetti-aside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let track: Vec<f32> = (0..50_000).map(|i| (i as f32 * 0.1).sin() / 3.0).collect();
        let file = dir.join("mic.aside");
        let aside = Aside::new(track.clone(), file.clone());
        assert!(aside.track.is_none() && file.is_file());
        assert_eq!(aside.back().unwrap(), track);
        assert!(!file.exists());
        drop(Aside::new(track.clone(), file.clone())); // cancelled in between
        assert!(!file.exists());
        // Nowhere to write: it stays in memory.
        assert_eq!(Aside::new(track.clone(), dir.join("no").join("mic.aside")).back().unwrap(), track);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_short_video_does_not_make_a_meeting_in_one_room_a_call() {
        let said = |seconds: f32| vec![Segment { end: seconds, ..Default::default() }];
        assert!(hardly_spoke(&[], &said(5.0)) && hardly_spoke(&said(8.0), &said(600.0)));
        assert!(!hardly_spoke(&said(8.0), &said(20.0)) && !hardly_spoke(&said(30.0), &said(3600.0)));
    }

    #[test]
    fn turns_interleave_tracks_and_join_one_speaker() {
        let lines = vec![
            line(5.0, 7.0, "Teilnehmer 1", "Gut, danke."),
            line(0.0, 2.0, "Ich", "Hallo."),
            line(2.5, 4.0, "Ich", "Wie geht's?"),
            line(7.5, 9.0, "Teilnehmer 2", "Mir auch."),
            line(20.0, 21.0, "Teilnehmer 2", "Noch etwas."), // long pause: a new turn
        ];
        let t = turns(lines);
        let said: Vec<_> = t.iter().map(|l| (l.speaker.as_str(), l.text.as_str())).collect();
        assert_eq!(
            said,
            [("Ich", "Hallo. Wie geht's?"), ("Teilnehmer 1", "Gut, danke."), ("Teilnehmer 2", "Mir auch."), ("Teilnehmer 2", "Noch etwas.")]
        );
        assert_eq!((t[0].start, t[0].end), (0.0, 4.0));
        assert_eq!(t[0].words, [0.0, 2.5, 2.5]);

        // Five minutes of one voice without a pause: a new time stamp about every minute.
        let talk: Vec<Line> = (0..60).map(|i| line(i as f32 * 5.0, i as f32 * 5.0 + 4.5, "Teilnehmer 1", "Satz.")).collect();
        assert_eq!(turns(talk).len(), 5);
    }

    #[test]
    fn a_colleague_at_my_microphone_is_not_me_but_my_second_microphone_is() {
        let _german = crate::i18n::test_language(true);
        let line = |start: f32, end: f32| Segment { start, end, text: "Satz.".into(), words: vec![start] };
        let apart = |of: &[(f32, f32, usize)]| speakers::Separated {
            lines: of.iter().map(|&(start, end, n)| (line(start, end), speakers::participant(n))).collect(),
            voiceprints: HashMap::from([(speakers::participant(1), vec![1.0]), (speakers::participant(2), vec![2.0])]),
            told_apart: true,
        };
        let labels = |s: &speakers::Separated| s.lines.iter().map(|(_, l)| l.clone()).collect::<Vec<_>>();
        // The first voice is quiet, so further away; they take turns eight times.
        let turns: Vec<(f32, f32, usize)> = (0..16).map(|i| (i as f32 * 5.0, i as f32 * 5.0 + 5.0, i % 2 + 1)).collect();
        let track = |quiet: fn(usize) -> bool| -> Vec<f32> { (0..80 * SECOND).map(|i| (i as f32 * 0.2).sin() * if quiet(i / (5 * SECOND)) { 0.05 } else { 0.3 }).collect() };
        let mut mine = apart(&turns);
        beside_me(&mut mine, &track(|part| part % 2 == 0));
        assert_eq!(labels(&mine)[..3], ["Teilnehmer 1", "Ich", "Teilnehmer 1"]);
        // The other side was one voice: it gets a number too, and mine count on.
        let mut others = speakers::Separated { told_apart: true, ..speakers::Separated::single(&[line(1.0, 2.0)], others_label()) };
        assert_eq!(count_on(&mut others, &mut mine), ["Teilnehmer 2"]);
        assert_eq!((labels(&others), labels(&mine)[0].as_str()), (vec!["Teilnehmer 1".to_string()], "Teilnehmer 2"));
        assert_eq!(mine.voiceprints, HashMap::from([("Teilnehmer 2".to_string(), vec![1.0])]));
        // The call's window named the first voice over there: the second keeps its number, and mine come after it.
        let mut mine = apart(&turns);
        beside_me(&mut mine, &track(|part| part % 2 == 0));
        let mut others = apart(&[(1.0, 2.0, 1), (3.0, 4.0, 2)]);
        others.lines[0].1 = "Mia".into();
        assert_eq!(count_on(&mut others, &mut mine), ["Teilnehmer 3"]);

        // From the headset to the laptop's microphone in the middle: two voices, one after the other, one person.
        let changed: Vec<(f32, f32, usize)> = (0..16).map(|i| (i as f32 * 5.0, i as f32 * 5.0 + 5.0, i / 8 + 1)).collect();
        let mut mine = apart(&changed);
        beside_me(&mut mine, &track(|part| part >= 8));
        assert!(labels(&mine).iter().all(|l| l == "Ich") && mine.voiceprints.is_empty());
    }

    #[test]
    fn a_quiet_microphone_in_a_call_is_the_user_only_if_they_answer() {
        let line = |start: f32, end: f32| Segment { start, end, text: "x".into(), words: Vec::new() };
        let others: Vec<Segment> = (0..20).map(|i| line(i as f32 * 20.0, i as f32 * 20.0 + 12.0)).collect();
        let answers: Vec<Segment> = (0..20).map(|i| line(i as f32 * 20.0 + 11.5, i as f32 * 20.0 + 18.0)).collect();
        let television: Vec<Segment> = (0..57).map(|i| line(i as f32 * 7.0, i as f32 * 7.0 + 6.0)).collect();
        assert!(in_turns(&answers, &others) && !in_turns(&television, &others) && !in_turns(&[], &others));
    }

    #[test]
    fn lines_alone_and_back_again() {
        let track: Vec<f32> = (0..60 * SECOND).map(|i| i as f32).collect();
        let lines = [10.0, 40.0].map(|start| Segment { start, end: start + 4.0, text: "a b".into(), words: vec![start, start + 2.0] });
        let (short, moved) = only_lines(&track, &lines);
        assert!((short.len() as f32 / SECOND as f32 - 8.8).abs() < 0.01);
        assert!((moved[1].start - 4.6).abs() < 0.01 && short[(moved[1].start * SECOND as f32) as usize] as usize / SECOND == 40);
        let mut pieces: Vec<(Segment, String)> = moved.iter().cloned().map(|s| (s, String::new())).collect();
        pieces.push((Segment { start: moved[1].start + 2.0, ..moved[1].clone() }, String::new()));
        move_back(&mut pieces, &moved, &lines);
        assert!((pieces[0].0.start - 10.0).abs() < 0.01 && (pieces[1].0.end - 44.0).abs() < 0.01 && (pieces[2].0.start - 42.0).abs() < 0.01 && (pieces[1].0.words[1] - 42.0).abs() < 0.01);
    }

    #[test]
    fn a_sign_the_model_does_not_know_leaves_no_trace() {
        let tokens = |s: &str| s.split('|').map(String::from).collect::<Vec<_>>();
        let (text, heard) = without_unknown("in<unk> 70 Absatz", &tokens(" in|<unk>| |7|0| Absatz"));
        assert_eq!(text, "in § 70 Absatz");
        assert_eq!(timed_words(&text, &heard, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]), (text.clone(), vec![0.1, 0.2, 0.4, 0.6]));
        let (text, heard) = without_unknown("intitulé<unk> Reprendre<unk>.", &tokens(" intitulé|<unk>| Reprendre|<unk>|."));
        assert_eq!(text, "intitulé Reprendre.");
        assert_eq!(timed_words(&text, &heard, &[0.1, 0.2, 0.3, 0.4, 0.5]), (text.clone(), vec![0.1, 0.3]));
    }

    #[test]
    fn a_word_begins_with_the_token_that_has_a_space() {
        let tokens = [" Gu", "ten", " Tag", ",", " Mia", "."].map(String::from);
        let text = "Guten Tag, Mia.";
        assert_eq!(timed_words(text, &tokens, &[0.3, 0.4, 0.8, 1.0, 1.2, 1.5]), (text.to_string(), vec![0.3, 0.8, 1.2]));
        assert_eq!(timed_words(text, &tokens, &[]), (text.to_string(), vec![]));
        // The space before a sum of money comes back, and with it as many words as times.
        let tokens = [" a", " ", "$", "3", "4", " job"].map(String::from);
        assert_eq!(timed_words("a$34 job", &tokens, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]), ("a $34 job".to_string(), vec![0.1, 0.3, 0.6]));
    }

    #[test]
    fn what_the_model_skipped_goes_where_it_was_said() {
        let line = |text: &str, words: &[f32]| Segment { start: words[0], end: words[0] + 20.0, text: text.into(), words: words.to_vec() };
        let mut around = line("So prior received", &[4.0, 4.5, 16.0]);
        // Speech all along, and nothing between "prior" and "received" but silence of the model; a long number takes its time.
        assert_eq!(between(&[(4 * SECOND, 17 * SECOND)], &heard(&[around.clone()]), 60 * SECOND).len(), 1);
        assert!(between(&[(4 * SECOND, 7 * SECOND)], &heard(&[line("208735.", &[4.0])]), 60 * SECOND).is_empty());
        around.take_in(line("to this meeting", &[5.2, 5.4, 5.6]));
        assert_eq!((around.text.as_str(), around.words.len()), ("So prior to this meeting received", 6));
        assert!(around.words.is_sorted());
        // An "um" is no loss, and "received it" is the next word once more.
        around.take_in(line("Um", &[8.0]));
        around.take_in(line("Received it", &[15.0, 15.4]));
        assert_eq!(around.words.len(), 6);
    }

    #[test]
    fn a_few_words_that_do_not_belong_to_the_call_stand_out() {
        let line = |text: &str| Segment { text: text.into(), words: vec![0.0; text.split_whitespace().count()], ..Default::default() };
        let mut lines: Vec<Segment> = (0..10).map(|i| line(&format!("Ja, wir haben das Angebot{i} für die Praxis{i} heute noch einmal genau{i} besprochen und{i} gerechnet{i}."))).collect();
        lines.extend(["Thank you.", "Ja, genau1.", "Angebot2 Solen", "Yeah, it's das", "Das Angebot3 for the Praxis4 heute noch besprochen."].map(line));
        let (odd, said) = odd_ones(&lines);
        assert_eq!(odd, [10, 13], "an answer in the call's own words and a whole sentence stay as they are");
        assert!(fits_better("Ja, das", "Yeah, it's das", &said) && fits_better("", "Thank you.", &said));
        assert!(!fits_better("", "Yeah, it's das", &said) && !fits_better("Ja", "Ja, das Schnitzel", &said) && !fits_better("Merci.", "Thank you.", &said));
        assert!(!fits_better("", "Perfekt.", &said) && !fits_better("1, 4", "Artikel eins, Absatz vier", &said));
        assert!(odd_ones(&lines[10..]).0.is_empty(), "nothing to compare with");
    }

    #[test]
    fn the_detector_hears_voices_but_no_humming() {
        let tone = |hertz: f32| (0..SECOND).map(|i| (std::f32::consts::TAU * hertz * i as f32 / RATE as f32).sin()).collect::<Vec<_>>();
        let filtered = |sound: &[f32]| {
            let mut state = [0.0; 2];
            sound.chunks(WINDOW).flat_map(|chunk| without_lows(chunk, &mut state)).collect::<Vec<_>>()
        };
        let level = |hertz: f32| peak_rms(&filtered(&tone(hertz))[SECOND / 2..]) / peak_rms(&tone(hertz)[SECOND / 2..]);
        assert!(level(50.0) < 0.07 && level(1000.0) > 0.99, "{} {}", level(50.0), level(1000.0));
        let mut state = [1e-30; 2];
        assert!(without_lows(&[0.0; WINDOW], &mut state) == [0.0; WINDOW] && state == [0.0; 2]);
        let voice = tone(400.0);
        let beside_an_engine: Vec<f32> = voice.iter().zip(tone(50.0)).map(|(v, hum)| v + 3.0 * hum).collect();
        assert!(!hums(&voice, &filtered(&voice)) && hums(&beside_an_engine, &filtered(&beside_an_engine)));
    }

    #[test]
    fn only_what_lies_between_the_passages_is_listened_to_closely() {
        let line = |start: f32, end: f32| Segment { start, end, text: "a".into(), words: vec![] };
        let s = |seconds: f32| (seconds * SECOND as f32) as usize;
        // A quiet voice before and between two loud ones, and one of its own; 0.8 s after the last one is no room for a word.
        let maybe = [(s(10.0), s(40.0)), (s(50.0), s(52.0))];
        let found = between(&maybe, &heard(&[line(12.0, 20.0), line(25.0, 39.5)]), s(60.0));
        assert_eq!(found.iter().map(|(a, b)| (a / 1600, b / 1600)).collect::<Vec<_>>(), [(97, 117), (202, 247), (497, 522)]);
        assert!(between(&maybe[..1], &heard(&[line(10.0, 40.0)]), s(60.0)).is_empty());
        // Two detectors that heard the same one after the other give one stretch.
        assert_eq!(joined(vec![(s(50.0), s(52.0)), (s(10.0), s(20.0)), (s(20.4), s(30.0)), (s(12.0), s(14.0))]), [(s(10.0), s(30.0)), (s(50.0), s(52.0))]);
    }

    #[test]
    fn a_passage_without_a_pause_is_cut_where_it_is_quietest() {
        assert!(cuts(&vec![0.1; 29 * SECOND]).is_empty());
        let mut talk = vec![0.1; 70 * SECOND];
        talk[20 * SECOND..20 * SECOND + SECOND / 2].fill(0.01);
        let at = cuts(&talk);
        assert!((at[0] as f32 / SECOND as f32 - 20.25).abs() < 0.2, "{at:?}");
        let edges: Vec<usize> = [0].into_iter().chain(at).chain([talk.len()]).collect();
        assert!(edges.windows(2).all(|e| (2 * SECOND..=29 * SECOND).contains(&(e[1] - e[0]))), "{edges:?}");
    }

    #[test]
    fn whisper_noise_is_dropped() {
        assert_eq!(whisper_clean("[BLANK_AUDIO]"), None);
        assert_eq!(whisper_clean("Thank you."), None);
        assert_eq!(whisper_clean("Hallo (Musik) [ music ] zusammen").as_deref(), Some("Hallo (Musik) zusammen"));
    }

    #[test]
    fn invented_credits_and_loops_go_and_real_speech_stays() {
        for invented in ["Untertitel der Amara.org-Community", "Untertitelung des ZDF, 2020", "Thanks for watching!", "Vielen Dank fürs Zuschauen."] {
            assert_eq!(without_inventions(invented, &mut Vec::new()), None, "{invented}");
        }
        for real in ["Vielen Dank.", "Ja, ja, ja, genau.", "Die Untertitel von dem Video fehlen noch.", "Wir müssen das Angebot, also das Angebot für Müller, noch schicken.", "Can we get the subtitles by the end of the week?", "Die Nummer ist null null null null null null sieben.", "Call 0 0 0 0 0 0 0 1."] {
            assert_eq!(without_inventions(real, &mut Vec::new()).as_deref(), Some(real));
        }
        let mut starts: Vec<f32> = (0..13).map(|i| i as f32).collect();
        assert_eq!(without_inventions("Gut. Und dann, und dann, und dann, und dann, und dann ist Schluss.", &mut starts).unwrap(), "Gut. Und dann, ist Schluss.");
        assert_eq!(starts, [0.0, 1.0, 2.0, 11.0, 12.0]);
        assert_eq!(without_inventions("so so so so so so so so", &mut Vec::new()).unwrap(), "so");
    }

    #[test]
    fn silence_is_quiet_and_speech_is_not() {
        assert!(peak_rms(&vec![0.001; SECOND]) < SILENCE_RMS);
        let mut loud = vec![0.0; SECOND];
        loud[8000..9000].fill(0.1);
        assert!(peak_rms(&loud) > SILENCE_RMS);
    }

    #[test]
    fn only_a_very_quiet_track_is_made_louder() {
        // Two seconds of a voice in eight seconds of a computer that plays nothing.
        let track = |volume: f32| -> Vec<f32> { (0..10 * SECOND).map(|i| if i < 2 * SECOND { (i as f32 * 0.2).sin() * volume } else { 0.0 }).collect() };
        let mut quiet = track(0.004);
        assert!(raise(&mut quiet));
        assert!((0.09..0.11).contains(&peak_rms(&quiet)) && quiet[3 * SECOND] == 0.0, "{}", peak_rms(&quiet));
        for same in [track(0.05), track(0.0001), vec![0.0; SECOND], Vec::new()] {
            let mut samples = same.clone();
            assert!(!raise(&mut samples) && samples == same);
        }
        assert_eq!(most_common(vec!["de".into(), "".into(), "en".into(), "de".into()]).as_deref(), Some("de"));
    }
}

/// Live tests with the real models in `paths::models_dir()`:
/// `cargo test -p noforgetti-core -- --ignored --nocapture`. Speech comes from the Windows voices.
#[cfg(all(test, windows))]
pub(crate) mod live {
    use super::*;

    /// Says each (voice, text) with that Windows voice into one 16 kHz mono WAV, 0.6 s apart.
    pub(crate) fn say(file: &Path, parts: &[(&str, &str)]) {
        let script = parts
            .iter()
            .map(|(voice, text)| {
                format!(
                    "$s.SelectVoice('Microsoft {voice}'); $p = New-Object System.Speech.Synthesis.PromptBuilder; \
                     $p.AppendText('{}'); $p.AppendBreak([TimeSpan]::FromMilliseconds(600)); $s.Speak($p)",
                    text.replace('\'', "''")
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        let ps = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono); \
             $ErrorActionPreference = 'Stop'; $s.SetOutputToWaveFile('{}', $f); {script}; $s.SetOutputToNull(); $s.Dispose()",
            file.display()
        );
        // PowerShell 7 sees the newer voices (Katja, Stefan); Windows PowerShell 5.1 only "Hedda Desktop".
        let run = |shell: &str| std::process::Command::new(shell).args(["-NoProfile", "-Command", &ps]).status();
        let ok = run("pwsh").or_else(|_| run("powershell")).unwrap().success();
        assert!(ok, "Windows speech synthesis failed");
    }

    pub(crate) fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("noforgetti-live-tests");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    /// Word error rate: edits between the word lists over the reference length, ignoring case and punctuation.
    pub(crate) fn wer(reference: &str, heard: &str) -> f32 {
        let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
        let (r, h) = (words(reference), words(heard));
        let mut row: Vec<usize> = (0..=h.len()).collect();
        for i in 1..=r.len() {
            let mut prev = row[0];
            row[0] = i;
            for j in 1..=h.len() {
                let here = row[j];
                row[j] = (prev + usize::from(r[i - 1] != h[j - 1])).min(row[j] + 1).min(row[j - 1] + 1);
                prev = here;
            }
        }
        row[h.len()] as f32 / r.len() as f32
    }

    const SENTENCE: &str = "Guten Morgen zusammen. Wir besprechen heute das Angebot für die Kanzlei Müller und die Termine im Frühjahr.";

    /// Tuning aid: transcribes a real recording (`NOFORGETTI_TUNE_WAV`, 16 kHz mono) with several voice
    /// detector settings and writes one transcript per setting into `NOFORGETTI_TUNE_OUT`, in the note's line
    /// form, to be compared with a reference transcript.
    #[test]
    #[ignore]
    fn voice_detector_settings_on_a_real_call() {
        let (Ok(wav), Ok(out)) = (std::env::var("NOFORGETTI_TUNE_WAV"), std::env::var("NOFORGETTI_TUNE_OUT")) else { return };
        let samples = read_wav(Path::new(&wav)).unwrap();
        let settings = config::Transcription::default();
        let only = std::env::var("NOFORGETTI_TUNE_ONLY").unwrap_or_default();
        // name, min silence, min speech, max speech
        for (name, silence, speech, max) in [
            ("now", 0.5, 0.25, 15.0),
            ("s30", 0.3, 0.1, 15.0),
            ("max8", 0.5, 0.25, 8.0),
        ] {
            if !only.is_empty() && !only.split(',').any(|o| o == name) {
                continue;
            }
            let mut t = Transcriber::new(models::selected(&settings.model), &settings).unwrap();
            let v = &mut t.vad.silero_vad;
            (v.min_silence_duration, v.min_speech_duration, v.max_speech_duration) = (silence, speech, max);
            let started = std::time::Instant::now();
            let lines = t.transcribe_samples(&samples, &mut |_| {}, &AtomicBool::new(false)).unwrap();
            let text: String = lines
                .iter()
                .map(|s| { let s0 = s.start as u64; format!("**[{:02}:{:02}:{:02}] Teilnehmer:** {}\n\n", s0 / 3600, s0 / 60 % 60, s0 % 60, s.text) })
                .collect();
            std::fs::write(Path::new(&out).join(format!("{name}.md")), text).unwrap();
            println!("{name}: {} passages, {:.0} s", lines.len(), started.elapsed().as_secs_f32());
        }
    }

    /// Two people at one microphone and a computer that plays nothing: each gets a label. One alone stays "Me".
    #[test]
    #[ignore]
    fn people_around_one_microphone_are_told_apart() {
        let (table, alone) = (temp("table.wav"), temp("alone.wav"));
        let offer = "Guten Morgen, wir besprechen heute das Angebot für die Kanzlei Müller und danach die Termine.";
        let answer = "Ich habe die Zahlen gestern noch einmal geprüft, der Preis liegt bei neunundfünfzig Euro.";
        say(&table, &[("Hedda", offer), ("Stefan", answer), ("Hedda", answer), ("Stefan", offer)]);
        say(&alone, &[("Hedda", offer), ("Hedda", answer)]);
        let run = |wav: &Path| transcribe_call(Some(wav), None, &[], &config::Transcription::default(), &mut |_| {}, &AtomicBool::new(false)).unwrap();
        let t = run(&table);
        let said: Vec<&str> = t.lines.iter().map(|l| l.speaker.as_str()).collect();
        assert!(t.room);
        assert_eq!(said, [speakers::participant(1), speakers::participant(2), speakers::participant(1), speakers::participant(2)]);
        let t = run(&alone);
        assert!(!t.room && t.lines.iter().all(|l| l.speaker == me_label()));
    }

    /// What was transcribed while the call ran is taken over, and the transcript is word for word the same.
    #[test]
    #[ignore]
    fn working_ahead_changes_nothing_but_the_wait() {
        let dir = temp("ahead").with_extension("");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mic, system) = (dir.join("mic.wav"), dir.join("system.wav"));
        let ask = "Guten Morgen, wir besprechen heute das Angebot für die Kanzlei Müller und danach die Termine.";
        say(&mic, &[("Hedda", ask)]);
        // The first one talks on for longer than one passage may last.
        let talk = "Ich habe die Zahlen gestern noch einmal geprüft und der Preis liegt bei neunundfünfzig Euro und dazu kommen die Kosten für die Einrichtung und für die Schulung der Leute vor Ort und für die Fahrten und ".repeat(3);
        say(&system, &[("Stefan", &talk), ("Stefan", "Dann machen wir das so.")]);
        // As the recorder writes them: the header of a file from the Windows voices is longer.
        for wav in [&mic, &system] {
            let samples: Vec<i16> = hound::WavReader::open(wav).unwrap().samples::<i16>().map(Result::unwrap).collect();
            let mut file = crate::recorder::WavWriter::create(wav).unwrap();
            file.append(&samples).unwrap();
            file.finalize().unwrap();
        }
        let settings = config::Transcription::default();
        let run = || transcribe_call(Some(&mic), Some(&system), &[], &settings, &mut |_| {}, &AtomicBool::new(false)).unwrap().lines;
        let plain = run();
        let transcriber = Transcriber::for_preview(models::selected(&settings.model), &settings).unwrap().with_ahead(&dir);
        let (stop, said) = (AtomicBool::new(false), std::cell::Cell::new(0));
        let started = std::time::Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(12));
                stop.store(true, Ordering::Relaxed);
            });
            ahead::follow(&dir, &transcriber, &stop, &mut |_, _| said.set(said.get() + 1)).unwrap();
        });
        assert!(started.elapsed().as_secs() < 25);
        let known = Ahead::open(&dir).len();
        assert!(said.get() > 0 && known >= said.get(), "{known} known, {} said", said.get());
        assert_eq!(run(), plain);
        // Only the passage still open at the end of each track is new.
        assert!(Ahead::open(&dir).len() <= known + 2, "{} instead of {known}", Ahead::open(&dir).len());
    }

    #[test]
    #[ignore]
    fn every_installed_model_transcribes_german() {
        let wav = temp("german.wav");
        say(&wav, &[("Hedda", SENTENCE)]);
        let samples = read_wav(&wav).unwrap();
        let settings = config::Transcription { language: "de".into(), ..Default::default() };
        let mut tried = 0;
        for model in models::SPEECH.iter().filter(|m| m.installed()) {
            let started = std::time::Instant::now();
            let t = Transcriber::new(model, &settings).unwrap();
            let loaded = started.elapsed();
            let text = t.transcribe_samples(&samples, &mut |_| {}, &AtomicBool::new(false)).unwrap().into_iter().map(|s| s.text).collect::<Vec<_>>().join(" ");
            let error = wer(SENTENCE, &text);
            println!("{}: WER {:.0} % (load {:.1} s, total {:.1} s): {text}", model.id, error * 100.0, loaded.as_secs_f32(), started.elapsed().as_secs_f32());
            assert!(error <= 0.2, "{} heard: {text}", model.id);
            tried += 1;
        }
        assert!(tried > 0, "no speech model installed in {}", paths::models_dir().display());
    }

    #[test]
    #[ignore]
    fn the_word_list_steers_parakeet() {
        let wav = temp("names.wav");
        let said = "Ich habe gestern mit Frau Wojciechowski über Noforgetti und Sherpa gesprochen.";
        say(&wav, &[("Stefan", said)]);
        let samples = read_wav(&wav).unwrap();
        let hear = |vocabulary: &[&str]| {
            let settings = config::Transcription { vocabulary: vocabulary.iter().map(|v| v.to_string()).collect(), ..Default::default() };
            let t = Transcriber::new(&models::SPEECH[0], &settings).unwrap();
            t.transcribe_samples(&samples, &mut |_| {}, &AtomicBool::new(false)).unwrap().into_iter().map(|s| s.text).collect::<Vec<_>>().join(" ")
        };
        let plain = hear(&[]);
        let steered = hear(&["Wojciechowski", "Noforgetti"]);
        println!("without list: {plain}\nwith list:    {steered}");
        assert!(steered.contains("Noforgetti") && steered.contains("Wojciechowski"), "{steered}");
    }

    #[test]
    #[ignore]
    fn live_feed_gives_lines_while_the_track_grows() {
        let wav = temp("live.wav");
        say(&wav, &[("Hedda", "Erster Satz für die Live-Notizen."), ("Hedda", "Und hier kommt der zweite Satz.")]);
        let samples = read_wav(&wav).unwrap();
        let t = Transcriber::new(&models::SPEECH[0], &Default::default()).unwrap();
        let mut live = t.live().unwrap();
        // Three seconds at a time, as the app reads the growing file; one second of silence closes the last passage.
        let mut lines = Vec::new();
        for chunk in samples.chunks(3 * SECOND).chain([&vec![0.0; SECOND][..]]) {
            lines.extend(live.feed(&t, chunk, &|_, _| true));
        }
        println!("{lines:?}");
        assert!(lines.len() >= 2 && lines[0].text.contains("Erster") && lines.last().unwrap().text.contains("zweite"), "{lines:?}");
    }

    #[test]
    #[ignore]
    fn a_whole_call_with_echo_and_two_other_voices() {
        let (mic, system) = (temp("call-mic.wav"), temp("call-system.wav"));
        say(&system, &[
            ("Stefan", "Guten Tag, hier spricht Stefan aus dem Vertrieb. Ich habe das Angebot gestern verschickt und warte auf Ihre Rückmeldung."),
            ("Katja", "Und ich bin Katja aus der Buchhaltung. Die Rechnung geht nächste Woche raus, sobald der Auftrag bestätigt ist."),
            ("Stefan", "Wunderbar, dann machen wir es genau so. Ich schicke Ihnen heute noch die Unterlagen."),
        ]);
        say(&mic, &[("Hedda", "Vielen Dank, das klingt gut für uns.")]);
        // Echo: the others leak into the microphone at a third of their level, after my own sentence.
        let mut mic_samples = read_wav(&mic).unwrap();
        let theirs = read_wav(&system).unwrap();
        mic_samples.resize(mic_samples.len().max(theirs.len()), 0.0);
        let after = mic_samples.len() - theirs.len();
        for (i, s) in theirs.iter().enumerate().skip(after) {
            mic_samples[i] += s / 3.0;
        }
        // And I cut in while they talk: that must stay although the speakers are in the microphone too.
        let cut_in = temp("call-cut-in.wav");
        say(&cut_in, &[("Hedda", "Moment bitte, welche Lieferadresse steht auf der Rechnung?")]);
        for (i, s) in read_wav(&cut_in).unwrap().iter().enumerate() {
            mic_samples[after + 9 * RATE as usize + i] += s;
        }
        write_wav(&mic, &mic_samples);

        let settings = config::Transcription::default();
        let mut last = 0.0;
        let call = transcribe_call(Some(&mic), Some(&system), &[], &settings, &mut |p| { assert!(p >= last); last = p; }, &AtomicBool::new(false)).unwrap();
        for l in &call.lines {
            println!("[{:5.1}-{:5.1}] {}: {}", l.start, l.end, l.speaker, l.text);
        }
        let speakers: HashSet<_> = call.lines.iter().map(|l| l.speaker.as_str()).collect();
        assert!(speakers.contains(me_label()), "{speakers:?}");
        assert_eq!(speakers.len(), 3, "me and two other voices: {speakers:?}");
        let mine: String = call.lines.iter().filter(|l| l.speaker == me_label()).map(|l| l.text.as_str()).collect();
        assert!(!mine.contains("Buchhaltung") && !mine.contains("Vertrieb"), "echo was not removed: {mine}");
        assert!(mine.contains("Lieferadresse") && mine.contains("Vielen Dank") && mine.contains("klingt gut"), "my own words are missing: {mine}");
        assert!(last == 1.0);
    }

    fn write_wav(file: &Path, samples: &[f32]) {
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(file, spec).unwrap();
        for s in samples {
            w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
        }
        w.finalize().unwrap();
    }
}
