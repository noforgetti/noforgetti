//! Tells the voices on a track apart, on this computer: `diarize` hears who speaks when, and every line, or every part of
//! a line in which the speaker changes, goes to the voice heard during its words. Every line then says "Participant 1",
//! "Participant 2" … or the name of a voice the user saved. A call with one other person keeps the plain label.
//! Also the library of saved voices.

use crate::diarize::{Activity, FRAME, MOST, Memory, Model};
use crate::i18n::t;
use crate::models::{EMBEDDING, VOICES};
use crate::recorder::RATE;
use crate::transcribe::{Cancelled, Segment, threads};
use crate::paths;
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use sherpa_onnx::{SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const SECOND: usize = RATE as usize;

/// How many people can be told apart.
pub const MOST_PEOPLE: u8 = MOST as u8;

/// Steps of `Activity` in a second.
const STEPS: f32 = (SECOND / FRAME) as f32;

/// From here on a voice counts as speaking.
const SPEAKS: f32 = 0.5;

/// How alike the prints of two voices must be to count as one person: someone who changed the microphone. In real
/// meetings two samples of one person measured 0.57 and more. Two people mostly stay below 0.42, but on a bad line they
/// reached 0.70: they are kept apart by how they talked (`join`) (Dec 2026).
const SAME_VOICE: f32 = 0.5;

/// More changes from one voice to the other than this are two people in a conversation, not one with two microphones.
const TURNS: usize = 6;

/// Stretches the model gave to one voice are two people when their prints are less alike than this on average. Single
/// stretches of two people measured 0.40 at most in 99 of 100 pairs, those of one person 0.45 and more in 95, but less in
/// noise: at 0.45 a loud party of five came out as seven, at 0.39 one of four people was lost (30 recordings, Dec 2026).
const ONE_VOICE: f32 = 0.42;

/// The same for a large round, where the model's voices are no help any more. Tried on six of 5 to 22 people; 0.50 puts
/// two people into one there, 0.60 makes two out of one (Dec 2026).
const ONE_OF_MANY: f32 = 0.55;

/// Who is told apart by sound must have been heard this long, in seconds. A single sentence that sounds like nobody else
/// goes to whoever is nearest: in large rounds these were scraps of people who had a voice already.
const A_PERSON: f32 = 10.0;

/// The same where there are more people than the model has voices, and many of them say little.
const ONE_IN_A_ROUND: f32 = 6.0;

/// How long another voice must be heard alone before a line changes over to it, in steps. In and out again takes twice
/// that; between two sentences it is a fifth. Tried on 60 recordings of real meetings (Dec 2026).
const CHANGE: f32 = 7.0;

/// A shorter piece of a line is not heard on its own, in seconds: a model makes a "Yeah" of any scrap.
const HEARABLE: f32 = 0.5;

/// So much of a word tells who says it, in seconds. Up to the next word there may be a pause, or somebody else already.
const WORD: f32 = 0.4;

/// Up to this much of a speaker's speech goes into the voiceprint compared with saved voices.
const PRINT_SECONDS: usize = 30;

fn not_loaded() -> &'static str {
    log::error!("could not load the speaker models");
    t(
        "The models that tell voices apart could not be loaded. Download the speech model again under Settings → Transcription.",
        "Die Modelle für die Stimmentrennung lassen sich nicht laden. Lade das Sprachmodell unter Einstellungen → Transkription neu.",
    )
}

/// Both speaker models are on disk (about 131 MB).
pub fn installed() -> bool {
    [&VOICES.file, &EMBEDDING.file].iter().all(|f| f.present())
}

/// The track's lines with a speaker each, and each new label's voiceprint (only when voices are remembered).
#[derive(Debug, Default)]
pub struct Separated {
    pub lines: Vec<(Segment, String)>,
    pub voiceprints: HashMap<String, Vec<f32>>,
    /// Each label stands for one voice. Without it the one label may be several people.
    pub told_apart: bool,
}

impl Separated {
    /// Every line keeps `label`.
    pub fn single(lines: &[Segment], label: &str) -> Self {
        Self { lines: lines.iter().map(|s| (s.clone(), label.to_string())).collect(), ..Self::default() }
    }
}

/// What was heard of the others' track while the call still runs. Only kept in memory: without it the note takes longer,
/// nothing else.
static AHEAD: Mutex<Option<Memory>> = Mutex::new(None);

/// A new call begins: what was heard of another one goes.
pub fn begin_ahead() {
    *AHEAD.lock().unwrap() = Some(Memory::default());
}

/// Listens to the next stretch of a call that is still running, on this thread alone, until `stop`.
pub fn work_ahead(samples: &[f32], stop: &AtomicBool) -> Result<()> {
    let mut model = Model::load(&VOICES.file.local(), 1)?;
    for part in samples.chunks(10 * SECOND) {
        // Taken away: the call was thrown away, or its note is being written.
        let mut ahead = AHEAD.lock().unwrap();
        let Some(memory) = ahead.as_mut().filter(|_| !stop.load(Ordering::Relaxed)) else { break };
        memory.feed(&mut model, part)?;
    }
    Ok(())
}

/// Forgets everything worked out ahead: the call was thrown away.
pub fn forget_ahead() {
    *AHEAD.lock().unwrap() = None;
}

/// Who speaks when in the whole track. `progress` gets 0..=1.
pub fn hear(samples: &[f32], progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Activity> {
    let ahead = {
        let mut ahead = AHEAD.lock().unwrap();
        if ahead.as_ref().is_some_and(|m| m.began(samples)) { ahead.take() } else { None }
    };
    let mut memory = ahead.unwrap_or_default();
    let known = memory.taken();
    let began = std::time::Instant::now();
    let mut model = Model::load(&VOICES.file.local(), threads() as usize)?;
    for part in samples[known..].chunks(10 * SECOND) {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        memory.feed(&mut model, part)?;
        progress(memory.taken() as f32 / samples.len() as f32);
    }
    let activity = memory.finish(&mut model)?;
    log::info!("listened to the voices in {:.0} s, {} s of the track were known", began.elapsed().as_secs_f32(), known / SECOND);
    Ok(activity)
}

/// How a track is told apart.
pub struct Wanted<'a> {
    /// What a single voice is called.
    pub label: &'a str,
    /// Turns a piece of the track into text, for a line in which the speaker changes and whose words have no times.
    pub recognize: &'a dyn Fn(&[f32]) -> String,
    /// The saved voices to recognise, `None` when voices are not remembered.
    pub library: Option<&'a VoiceLibrary>,
    /// How many people speak, 0 when nobody knows.
    pub people: u8,
}

/// Labels the lines of a track (`samples`, 16 kHz). Whatever goes wrong, every line keeps the label; only cancelling is
/// an error. `progress` gets 0..=1.
pub fn separate(samples: &[f32], lines: &[Segment], wanted: &Wanted, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Separated> {
    if wanted.people == 1 {
        return Ok(Separated { told_apart: true, ..Separated::single(lines, wanted.label) });
    }
    if lines.is_empty() || !installed() {
        return Ok(Separated::single(lines, wanted.label));
    }
    // A mistake in here must not cost the text of a whole call.
    let told = AssertUnwindSafe(|| {
        // Lines without the times of their words are heard again where the speaker changes. That takes longer than the voices.
        let voices = if lines.iter().any(|line| line.words.is_empty()) { 0.3 } else { 1.0 };
        let activity = hear(samples, &mut |p| progress(voices * p), cancel)?;
        assign(&activity, samples, lines, wanted, &mut |p| progress(voices + (1.0 - voices) * p), cancel)
    });
    match std::panic::catch_unwind(told).unwrap_or_else(|_| Err(anyhow!("panic"))) {
        Ok(separated) => Ok(separated),
        Err(e) if e.is::<Cancelled>() => Err(e),
        Err(e) => {
            log::error!("speaker separation failed, everybody keeps one label: {e:#}");
            Ok(Separated::single(lines, wanted.label))
        }
    }
}

fn extractor() -> Result<SpeakerEmbeddingExtractor> {
    crate::diarize::runtime();
    let config = SpeakerEmbeddingExtractorConfig { model: Some(EMBEDDING.file.local().to_string_lossy().into_owned()), num_threads: threads(), ..Default::default() };
    SpeakerEmbeddingExtractor::create(&config).ok_or_else(|| anyhow!(not_loaded()))
}

/// Gives every line, or its parts, the voice that `activity` hears there.
fn assign(activity: &Activity, samples: &[f32], lines: &[Segment], wanted: &Wanted, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Separated> {
    let extractor = extractor()?;
    let mut voices = Voices::new(activity, &|stretches| voiceprint(&extractor, samples, stretches));
    voices.join(usize::from(wanted.people));
    if voices.people.is_empty() {
        return Ok(Separated::single(lines, wanted.label));
    }

    let mut out: Vec<(Segment, usize)> = Vec::with_capacity(lines.len());
    let mut cut = 0;
    for (i, line) in lines.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        progress(i as f32 / lines.len() as f32);
        let pieces = voices.pieces(line, &|from, to| (wanted.recognize)(slice(samples, from, to)));
        cut += usize::from(pieces.len() > 1);
        out.extend(pieces);
    }

    // Numbered in the order they first speak.
    let mut order: Vec<usize> = Vec::new();
    for (_, voice) in &out {
        if !order.contains(voice) {
            order.push(*voice);
        }
    }
    let prints: BTreeMap<usize, Vec<f32>> = voices.people.iter().filter_map(|p| Some((p.voices[0], p.print.clone()?))).collect();
    let names = name_voices(&order, &prints, wanted.library, wanted.label);
    let recognised = names.values().filter(|n| wanted.library.is_some_and(|l| l.voices().iter().any(|voice| &voice.name == *n))).count();
    // Voiceprints leave only when voices are remembered: they are biometric data.
    let voiceprints = match wanted.library {
        Some(_) => order.iter().filter_map(|v| prints.get(v).map(|p| (names[v].clone(), p.clone()))).collect(),
        None => HashMap::new(),
    };
    log::info!("speaker separation: {} voice(s), {cut} line(s) cut where the speaker changes, {recognised} recognised", order.len());
    Ok(Separated { lines: out.into_iter().map(|(s, v)| (s, names[&v].clone())).collect(), voiceprints, told_apart: true })
}

/// One person: the voices that are theirs (usually one), the longest first.
#[derive(Debug)]
struct Person {
    voices: Vec<usize>,
    seconds: f32,
    print: Option<Vec<f32>>,
}

/// From where to where a voice speaks alone, in steps.
type Stretch = (usize, usize);

struct Voices {
    /// How likely each voice speaks at every step.
    voices: Vec<Vec<f32>>,
    /// The model's voice each of them was part of.
    part_of: Vec<usize>,
    people: Vec<Person>,
    /// More people than the model has voices: they were already told apart by how they sound.
    large: bool,
}

impl Voices {
    /// `print`: how the voice in these stretches sounds, `None` when they are too short to tell.
    fn new(activity: &Activity, print: &dyn Fn(&[Stretch]) -> Option<Vec<f32>>) -> Self {
        let alone = stretches(activity);
        let known: RefCell<HashMap<Stretch, Option<Vec<f32>>>> = RefCell::default();
        let sound = |stretch: Stretch| known.borrow_mut().entry(stretch).or_insert_with(|| print(&[stretch])).clone();
        // With every place taken there may be more people than places.
        let full = (0..MOST).all(|v| alone.iter().filter(|s| s.0 == v).map(|(_, (a, b))| b - a).sum::<usize>() as f32 >= 2.0 * STEPS);

        // Whose each stretch is, first by the model's voices.
        let mut whose: Vec<usize> = alone.iter().map(|(v, _)| *v).collect();
        let (mut count, mut mixed) = (MOST, 0);
        let mut part_of: Vec<usize> = (0..MOST).collect();
        for v in 0..MOST {
            let (places, own): (Vec<usize>, Vec<(usize, Stretch)>) = alone.iter().copied().enumerate().filter(|(_, (voice, _))| *voice == v).unzip();
            let parts = split(&own, ONE_VOICE, full, &sound);
            let people = parts.iter().max().map_or(1, |most| most + 1);
            if people > 1 {
                log::info!("one voice is {people} people");
                places.iter().zip(&parts).filter(|(_, part)| **part > 0).for_each(|(&i, part)| whose[i] = count + part - 1);
                count += people - 1;
                part_of.resize(count, v);
                mixed += 1;
            }
        }
        // Two of the model's voices with several people each: then the others are not to be trusted either.
        let large = mixed > 1;
        if large {
            whose = split(&alone, ONE_OF_MANY, true, &sound);
            count = whose.iter().max().map_or(1, |most| most + 1).max(MOST);
            part_of = (0..count).collect(); // the model's voices say nothing any more
            log::info!("a large round, told apart by how everybody sounds");
        }

        let mut voices = vec![vec![0.0f32; activity.len()]; count];
        for v in 0..MOST {
            let own: Vec<(Stretch, usize)> = alone.iter().zip(&whose).filter(|((voice, _), _)| *voice == v).map(|((_, stretch), who)| (*stretch, *who)).collect();
            // A voice that was never alone stays as it is.
            let own = if own.is_empty() { vec![((0, activity.len()), v)] } else { own };
            for (i, (stretch, who)) in own.iter().enumerate() {
                // Up to the middle between two stretches it is whoever is nearer.
                let from = if i == 0 { 0 } else { (own[i - 1].0.1 + stretch.0) / 2 };
                let end = own.get(i + 1).map_or(activity.len(), |(next, _)| (stretch.1 + next.0) / 2);
                voices[*who][from..end].iter_mut().zip(&activity[from..end]).for_each(|(p, step)| *p = p.max(step[v]));
            }
        }
        let print = |v: usize| print(&alone.iter().zip(&whose).filter(|(_, who)| **who == v).map(|((_, stretch), _)| *stretch).collect::<Vec<_>>());
        let seconds = |v: usize| voices[v].iter().filter(|p| **p > SPEAKS).count() as f32 / STEPS;
        let mut people: Vec<Person> =
            (0..voices.len()).map(|v| Person { voices: vec![v], seconds: seconds(v), print: print(v) }).filter(|p| p.seconds > 0.0).collect();
        people.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));
        // Without a print it was hardly ever alone: a cough, a laugh or two people at once, and no person of its own.
        // Somebody did speak, though: then the one heard most stays.
        let mut most = true;
        people.retain(|p| std::mem::take(&mut most) || p.print.is_some());
        Self { voices, part_of, people, large }
    }

    /// How long two people were heard at the same moment, in seconds, and how often they took turns. Somebody who changes
    /// the microphone does so once or twice.
    fn beside(&self, a: &Person, b: &Person) -> (f32, usize) {
        let (mut both, mut turns, mut last, mut now, mut long) = (0, 0, None, None, 0);
        for step in 0..self.voices[0].len() {
            let speaks = (self.likely(a, step) > SPEAKS, self.likely(b, step) > SPEAKS);
            both += usize::from(speaks == (true, true));
            if speaks.0 != speaks.1 {
                long = if now == Some(speaks.0) { long + 1 } else { 1 };
                now = Some(speaks.0);
                // A second makes a turn.
                if long == STEPS as usize && last != now {
                    turns += usize::from(last.is_some());
                    last = now;
                }
            }
        }
        (both as f32 / STEPS, turns)
    }

    /// Whether both come from what the model took for one voice.
    fn of_one(&self, a: &Person, b: &Person) -> bool {
        a.voices.iter().any(|&a| b.voices.iter().any(|&b| self.part_of[a] == self.part_of[b]))
    }

    /// Joins voices that sound like one person, the closest pair first. With a known number of `people`, those heard
    /// least go until no more are left.
    fn join(&mut self, people: usize) {
        // On a telephone line everybody sounds alike: two people reached 0.70. Those who take turns show how much.
        let mut same = SAME_VOICE;
        for (i, a) in self.people.iter().enumerate() {
            for b in &self.people[..i] {
                let (Some(pa), Some(pb)) = (&a.print, &b.print) else { continue };
                if !self.of_one(a, b) && self.beside(a, b).1 > TURNS {
                    same = same.max(cosine(pa, pb) + 0.05);
                }
            }
        }
        // More than the edge of a turn at the same moment, or many turns: two people.
        let two = |voices: &Self, a: &Person, b: &Person| {
            let (both, turns) = voices.beside(a, b);
            both > 0.5 || turns > TURNS && !voices.of_one(a, b)
        };
        loop {
            let mut best: Option<(usize, usize, f32)> = None;
            for a in 0..self.people.len() {
                for b in a + 1..self.people.len() {
                    let (Some(pa), Some(pb)) = (&self.people[a].print, &self.people[b].print) else { continue };
                    let alike = cosine(pa, pb);
                    if !self.large && alike >= same && best.is_none_or(|(.., most)| alike > most) && !two(self, &self.people[a], &self.people[b]) {
                        best = Some((a, b, alike));
                    }
                }
            }
            if let Some((a, b, alike)) = best {
                let gone = self.people.remove(b);
                let stays = &mut self.people[a];
                log::info!("two voices are one person ({alike:.2})");
                if let (Some(print), Some(other)) = (&mut stays.print, &gone.print) {
                    *print = normalize(&print.iter().zip(other).map(|(x, y)| x * stays.seconds + y * gone.seconds).collect::<Vec<_>>());
                }
                stays.seconds += gone.seconds;
                stays.voices.extend(gone.voices);
            } else if people > 0 && self.people.len() > people {
                let least = (0..self.people.len()).min_by(|&a, &b| self.people[a].seconds.total_cmp(&self.people[b].seconds)).unwrap();
                self.people.remove(least);
            } else {
                return;
            }
        }
    }

    /// How likely the person speaks at this step.
    fn likely(&self, person: &Person, step: usize) -> f32 {
        person.voices.iter().filter_map(|&v| self.voices[v].get(step)).copied().fold(0.0, f32::max)
    }

    /// The line, cut where the speaker changes, each piece with its person's first voice.
    fn pieces(&self, line: &Segment, recognize: &dyn Fn(f32, f32) -> String) -> Vec<(Segment, usize)> {
        let voice = |person: usize| self.people[person].voices[0];
        let words: Vec<&str> = line.text.split_whitespace().collect();
        let timed = line.words.len() == words.len() && !words.is_empty();
        // With the time of every word the text is cut between two words; without, wherever the voice changes.
        let starts: Vec<f32> = if timed { line.words.clone() } else { (0..).map(|i| line.start + i as f32 * 0.1).take_while(|t| *t < line.end).collect() };
        let ends: Vec<f32> = starts.iter().skip(1).copied().chain([line.end]).collect();
        let mut runs: Vec<(usize, usize, usize)> = Vec::new(); // person, first and last unit
        let sentence = |i: usize| timed && words[i].ends_with(['.', '?', '!']);
        for (i, person) in self.path(&starts, &ends, &sentence).into_iter().enumerate() {
            match runs.last_mut() {
                Some(run) if run.0 == person => run.2 = i,
                _ => runs.push((person, i, i)),
            }
        }
        let whole = |person: usize| vec![(line.clone(), voice(person))];
        match runs[..] {
            [] => return whole(self.nearest(line.start, line.end)),
            [(person, ..)] => return whole(person),
            _ => {}
        }
        let span = |runs: &[(usize, usize, usize)], i: usize| (if i == 0 { line.start } else { starts[runs[i].1] }, if i + 1 == runs.len() { line.end } else { ends[runs[i].2] });
        let mut texts: Vec<String> = Vec::new();
        if timed {
            texts.extend(runs.iter().map(|&(_, a, b)| words[a..=b].join(" ")));
        } else {
            let hear = |runs: &[(usize, usize, usize)], i: usize| {
                let (start, end) = span(runs, i);
                if end - start < HEARABLE {
                    return String::new();
                }
                // The first and last word reach a little beyond the line.
                recognize(if i == 0 { start - 0.3 } else { start }, if i + 1 == runs.len() { end + 0.2 } else { end })
            };
            texts.extend((0..runs.len()).map(|i| hear(&runs, i)));
            // A piece nobody understands would lose words: it goes with the longer one beside it, and both are heard again.
            while let Some(i) = texts.iter().position(String::is_empty) {
                let long = |i: usize| runs[i].2 - runs[i].1;
                let other = if i == 0 || i + 1 < runs.len() && long(i + 1) > long(i - 1) { i + 1 } else { i - 1 };
                let person = runs[if long(i) > long(other) { i } else { other }].0;
                let first = i.min(other);
                runs[first] = (person, runs[first].1, runs[first + 1].2);
                runs.remove(first + 1);
                texts.remove(first + 1);
                if runs.len() == 1 {
                    return whole(person);
                }
                texts[first] = hear(&runs, first);
            }
        }
        let piece = |(i, text): (usize, String)| {
            let (person, a, b) = runs[i];
            let (start, end) = span(&runs, i);
            (Segment { start, end, text, words: if timed { line.words[a..=b].to_vec() } else { Vec::new() } }, voice(person))
        };
        texts.into_iter().enumerate().map(piece).collect()
    }

    /// The most likely person for each unit of a line, where every change costs `CHANGE`, and less after a unit that ends
    /// a `sentence`. Empty when nobody is heard.
    fn path(&self, starts: &[f32], ends: &[f32], sentence: &dyn Fn(usize) -> bool) -> Vec<usize> {
        let log = |p: f32| p.clamp(0.02, 0.98).ln();
        let full = CHANGE * (log(1.0) - log(0.0));
        let mut score = vec![0.0f32; self.people.len()];
        let mut from: Vec<Vec<usize>> = Vec::with_capacity(starts.len());
        let mut heard = false;
        for (i, (start, end)) in starts.iter().zip(ends).enumerate() {
            let change = if i > 0 && sentence(i - 1) { full / 5.0 } else { full };
            let best = (0..score.len()).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0);
            from.push((0..score.len()).map(|p| if score[best] - change > score[p] { best } else { p }).collect());
            let came: Vec<f32> = (0..score.len()).map(|p| score[p].max(score[best] - change)).collect();
            for (p, person) in self.people.iter().enumerate() {
                let steps = (start * STEPS) as usize..((end.min(start + WORD) * STEPS) as usize).max((start * STEPS) as usize + 1);
                score[p] = came[p] + steps.map(|step| self.likely(person, step)).inspect(|p| heard |= *p > SPEAKS).map(log).sum::<f32>();
            }
        }
        if !heard {
            return Vec::new();
        }
        let mut person = (0..score.len()).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0);
        let mut path = vec![person; starts.len()];
        for i in (1..starts.len()).rev() {
            person = from[i][person];
            path[i - 1] = person;
        }
        path
    }

    /// Whoever speaks nearest in time to a line in which nobody was heard.
    fn nearest(&self, start: f32, end: f32) -> usize {
        let (from, to) = ((start * STEPS) as usize, (end * STEPS) as usize);
        let speaks = |step: usize| (0..self.people.len()).find(|&p| self.likely(&self.people[p], step) > SPEAKS);
        (0..self.voices[0].len()).find_map(|d| from.checked_sub(d).and_then(speaks).or_else(|| speaks(to + d))).unwrap_or(0)
    }
}

/// Whether two voices are surely two people, and not one with another microphone: the second talks for a while, and in
/// turns with the first. `lines`: label and length in seconds, in the order they were said.
pub fn take_turns<'a>(lines: impl Iterator<Item = (&'a str, f32)>, first: &str, second: &str) -> bool {
    const WHILE: f32 = 20.0;
    const TURNS: usize = 6;
    let both: Vec<(&str, f32)> = lines.filter(|(label, _)| *label == first || *label == second).collect();
    let seconds = |of: Option<&str>| both.iter().filter(|(label, _)| of.is_none_or(|of| of == *label)).map(|(_, s)| s).sum::<f32>();
    seconds(Some(second)) >= WHILE.max(0.1 * seconds(None)) && both.windows(2).filter(|w| w[0].0 != w[1].0).count() >= TURNS
}

/// "Participant 2" in the app language; the notes and `is_numbered` know both languages.
pub fn participant(n: usize) -> String {
    format!("{} {n}", t("Participant", "Teilnehmer"))
}

/// Saved voices these match, each name at most once (the closest match wins); the rest numbered.
fn name_voices(order: &[usize], prints: &BTreeMap<usize, Vec<f32>>, voices: Option<&VoiceLibrary>, label: &str) -> HashMap<usize, String> {
    let mut names = HashMap::new();
    if let Some(voices) = voices {
        let mut matches: Vec<(usize, String, f32)> =
            order.iter().filter_map(|c| prints.get(c).and_then(|p| voices.find(p)).map(|(name, score)| (*c, name, score))).collect();
        matches.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (c, name, _) in matches {
            if !names.values().any(|n| n == &name) {
                names.insert(c, name);
            }
        }
    }
    let mut number = 0;
    for &c in order {
        names.entry(c).or_insert_with(|| {
            number += 1;
            if order.len() == 1 { label.to_string() } else { participant(number) }
        });
    }
    names
}

/// Where a voice speaks alone, for half a second and more, in the order of time; pauses of up to half a second belong to it.
fn stretches(activity: &Activity) -> Vec<(usize, Stretch)> {
    let mut all: Vec<(usize, Stretch)> = Vec::new();
    for (i, step) in activity.iter().enumerate() {
        let mut speaking = (0..MOST).filter(|&v| step[v] > SPEAKS);
        let (Some(voice), None) = (speaking.next(), speaking.next()) else { continue };
        match all.last_mut() {
            Some((last, stretch)) if *last == voice && (i - stretch.1) as f32 <= STEPS / 2.0 => stretch.1 = i + 1,
            _ => all.push((voice, (i, i + 1))),
        }
    }
    all.retain(|(_, (a, b))| (b - a) as f32 >= STEPS / 2.0);
    all
}

/// Which person each stretch belongs to, by how it sounds: 0 for all of them when it is one, as nearly always within one
/// voice of the model. That knows eight voices, and once in a while takes two people for one. `thorough`, for when there may
/// be more people than that, looks at every stretch and not only at some, and lets people count who say less.
fn split(stretches: &[(usize, Stretch)], alike: f32, thorough: bool, sound: &dyn Fn(Stretch) -> Option<Vec<f32>>) -> Vec<usize> {
    /// So many stretches show whether there are two.
    const SOME: usize = 30;
    /// Seconds of a stretch that are looked at, from its middle.
    const PART: f32 = 5.0;
    let seconds = |i: usize| (stretches[i].1.1 - stretches[i].1.0) as f32 / STEPS;
    let sound = |i: usize| {
        let ((a, b), over) = (stretches[i].1, ((seconds(i) - PART).max(0.0) * STEPS / 2.0) as usize);
        sound((a + over, b - over))
    };
    let long: Vec<usize> = (0..stretches.len()).filter(|&i| seconds(i) >= 3.0).collect();
    let every = if thorough { 1 } else { long.len().div_ceil(SOME).max(1) };
    let mut known: Vec<(usize, Vec<f32>)> = long.iter().step_by(every).filter_map(|&i| Some((i, sound(i)?))).collect();
    let group = groups(&known.iter().map(|(_, print)| print.as_slice()).collect::<Vec<_>>(), alike);
    let mut heard = vec![0.0; group.iter().max().map_or(0, |most| most + 1)];
    known.iter().zip(&group).for_each(|((i, _), &group)| heard[group] += seconds(*i));
    let least = if thorough { ONE_IN_A_ROUND } else { A_PERSON };
    let people: Vec<usize> = (0..heard.len()).filter(|&group| heard[group] >= least).collect();
    if people.len() < 2 {
        return vec![0; stretches.len()];
    }
    let person = |group: usize| people.iter().position(|&p| p == group);
    let mut middle = vec![vec![0.0; known[0].1.len()]; people.len()];
    for ((_, print), &group) in known.iter().zip(&group) {
        if let Some(person) = person(group) {
            middle[person].iter_mut().zip(print).for_each(|(sum, x)| *sum += x);
        }
    }
    let nearest = |print: &[f32]| (0..middle.len()).max_by(|&a, &b| cosine(&middle[a], print).total_cmp(&cosine(&middle[b], print))).unwrap_or(0);
    let mut parts: Vec<usize> = known.iter().zip(&group).map(|((_, print), &group)| person(group).unwrap_or_else(|| nearest(print))).collect();
    for i in (0..stretches.len()).filter(|&i| seconds(i) >= 2.0) {
        if known.iter().all(|(k, _)| *k != i) && let Some(print) = sound(i) {
            parts.push(nearest(&print));
            known.push((i, print));
        }
    }
    // The short ones go with the nearest in time of the same voice.
    let away = |(a, x): (usize, Stretch), (b, y): (usize, Stretch)| (a != b, y.0.saturating_sub(x.1).max(x.0.saturating_sub(y.1)));
    (0..stretches.len()).map(|i| known.iter().zip(&parts).min_by_key(|((k, _), _)| away(stretches[i], stretches[*k])).map_or(0, |(_, part)| *part)).collect()
}

/// Puts prints together that sound alike `enough` on average, the closest first, and numbers the groups.
fn groups(prints: &[&[f32]], enough: f32) -> Vec<usize> {
    let mut members: Vec<Vec<usize>> = (0..prints.len()).map(|i| vec![i]).collect();
    // How alike two groups are, summed over all pairs.
    let mut alike: Vec<Vec<f32>> = prints.iter().map(|a| prints.iter().map(|b| cosine(a, b)).collect()).collect();
    loop {
        let mut best: Option<(usize, usize, f32)> = None;
        for a in 0..members.len() {
            for b in a + 1..members.len() {
                let mean = alike[a][b] / (members[a].len() * members[b].len()) as f32;
                if mean >= enough && best.is_none_or(|(.., most)| mean > most) {
                    best = Some((a, b, mean));
                }
            }
        }
        let Some((a, b, _)) = best else { break };
        let gone = members.remove(b);
        members[a].extend(gone);
        let row = alike.remove(b);
        alike[a].iter_mut().zip(&row).for_each(|(x, y)| *x += y);
        for other in &mut alike {
            let last = other.remove(b);
            other[a] += last;
        }
    }
    let mut part = vec![0; prints.len()];
    members.iter().enumerate().for_each(|(group, of)| of.iter().for_each(|&i| part[i] = group));
    part
}

/// How a voice sounds, from the longest of its stretches; `None` when those are less than two seconds.
fn voiceprint(extractor: &SpeakerEmbeddingExtractor, samples: &[f32], stretches: &[Stretch]) -> Option<Vec<f32>> {
    let mut longest = stretches.to_vec();
    longest.sort_by_key(|(a, b)| std::cmp::Reverse(b - a));
    let mut speech = Vec::new();
    for (a, b) in longest {
        speech.extend_from_slice(&samples[(a * FRAME).min(samples.len())..(b * FRAME).min(samples.len())]);
        if speech.len() >= PRINT_SECONDS * SECOND {
            break;
        }
    }
    if speech.len() < 2 * SECOND { None } else { embed(extractor, &speech) }
}

fn embed(extractor: &SpeakerEmbeddingExtractor, speech: &[f32]) -> Option<Vec<f32>> {
    let stream = extractor.create_stream()?;
    stream.accept_waveform(RATE as i32, speech);
    stream.input_finished();
    if !extractor.is_ready(&stream) {
        return None;
    }
    extractor.compute(&stream).map(|v| normalize(&v))
}

fn slice(samples: &[f32], from: f32, to: f32) -> &[f32] {
    let a = ((from.max(0.0) * RATE as f32) as usize).min(samples.len());
    let b = ((to.max(0.0) * RATE as f32) as usize).clamp(a, samples.len());
    &samples[a..b]
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let (mut dot, mut na, mut nb) = (0.0f64, 0.0f64, 0.0f64);
    for (x, y) in a.iter().zip(b) {
        dot += (x * y) as f64;
        na += (x * x) as f64;
        nb += (y * y) as f64;
    }
    if na == 0.0 || nb == 0.0 { 0.0 } else { (dot / (na * nb).sqrt()) as f32 }
}

fn normalize(v: &[f32]) -> Vec<f32> {
    let norm = v.iter().map(|x| (x * x) as f64).sum::<f64>().sqrt();
    if norm == 0.0 { v.to_vec() } else { v.iter().map(|x| (*x as f64 / norm) as f32).collect() }
}

/// Cosine similarity above which a speaker counts as a saved voice; tuned on the WeSpeaker ResNet34 model.
pub const MATCH_THRESHOLD: f32 = 0.55;
/// By how much a saved voice has to be closer than everybody else's: brothers sound alike, and a wrong name is worse
/// than a number.
const CLEARLY: f32 = 0.05;

/// How long the voiceprints of a note's unnamed speakers are kept for naming.
const RECENT_FOR: u64 = 90 * 24 * 3600;

/// The pipeline and the window both change the file; each change reads it fresh under this lock, so a
/// "Forget" during a transcription is not undone when the pipeline saves.
static FILE_LOCK: Mutex<()> = Mutex::new(());

/// Voices the user has named, as voiceprints in `voices.json` in the data folder, never sent anywhere. A
/// voiceprint is biometric data: nothing is stored unless "Recognise voices" is on (`remember_voices`, only
/// for people who agreed), and `forget` removes a voice for good. Besides the named voices it keeps the prints
/// of each new note's unnamed speakers for 90 days, so naming "Participant 2" in a note can remember that voice.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceLibrary {
    voices: Vec<Voice>,
    recent: Vec<RecentNote>,
    #[serde(skip)]
    file: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Voice {
    pub name: String,
    /// Normalised running average of every sample remembered.
    pub embedding: Vec<f32>,
    pub count: u32,
    /// Unix seconds.
    pub updated: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct RecentNote {
    note: PathBuf,
    written: u64,
    speakers: BTreeMap<String, Vec<f32>>,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl VoiceLibrary {
    pub fn file() -> PathBuf {
        paths::data_dir().join("voices.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::file()).unwrap_or_else(|e| {
            log::warn!("voices.json cannot be read now: {e:#}");
            Self::default()
        })
    }

    /// An error is a file that is there and cannot be read now, held by a virus scanner for one: nobody may save over it.
    fn load_from(file: &Path) -> Result<Self> {
        let library = match std::fs::read(file) {
            Ok(text) => serde_json::from_slice(&text).unwrap_or_else(|e| {
                // The next save writes a fresh file: the named voices stay in the copy and are not lost for good.
                log::warn!("voices.json unreadable ({e}), starting empty; the old file is kept as voices.json.broken");
                let _ = std::fs::copy(file, file.with_extension("json.broken"));
                Self::default()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self { file: file.to_path_buf(), ..library })
    }

    /// Loads the file, applies `change` and saves it, with no other change in between.
    pub fn update(change: impl FnOnce(&mut Self)) -> Result<()> {
        Self::update_at(&Self::file(), change)
    }

    fn update_at(file: &Path, change: impl FnOnce(&mut Self)) -> Result<()> {
        let _lock = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut library = Self::load_from(file)?;
        change(&mut library);
        library.save()
    }

    fn save(&mut self) -> Result<()> {
        let now = now();
        self.recent.retain(|n| now.saturating_sub(n.written) <= RECENT_FOR);
        // Nothing to keep and no file yet: no file at all, so turning nothing on leaves no trace.
        if self.voices.is_empty() && self.recent.is_empty() && !self.file.exists() {
            return Ok(());
        }
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string(self)?)?;
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }

    pub fn voices(&self) -> &[Voice] {
        &self.voices
    }

    /// The saved voice closest to `print`, with its similarity: if it is close enough and nobody else is nearly as close.
    pub fn find(&self, print: &[f32]) -> Option<(String, f32)> {
        let score = |v: &Voice| cosine(&v.embedding, print);
        let best = self.voices.iter().max_by(|a, b| score(a).total_cmp(&score(b)))?;
        let other = self.voices.iter().filter(|v| v.name.to_lowercase() != best.name.to_lowercase()).map(score).fold(0.0, f32::max);
        (score(best) >= MATCH_THRESHOLD && score(best) - other >= CLEARLY).then(|| (best.name.clone(), score(best)))
    }

    /// Adds a sample to `name`'s voice; a running average, so each call makes it steadier. One that sounds different is
    /// kept beside it: the same person on the phone, or another one of that name.
    pub fn remember(&mut self, name: &str, print: &[f32]) {
        let print = normalize(print);
        match self.voices.iter_mut().find(|v| v.name.to_lowercase() == name.to_lowercase() && cosine(&v.embedding, &print) >= SAME_VOICE) {
            Some(v) => {
                let n = v.count as f32;
                let mean: Vec<f32> = v.embedding.iter().zip(&print).map(|(old, new)| (old * n + new) / (n + 1.0)).collect();
                v.embedding = normalize(&mean);
                v.count += 1;
                v.updated = now();
            }
            None => self.voices.push(Voice { name: name.to_string(), embedding: print, count: 1, updated: now() }),
        }
    }

    /// Removes the voice and every print kept under that name with recent notes, and what an unreadable file left behind.
    pub fn forget(&mut self, name: &str) -> bool {
        for note in &mut self.recent {
            note.speakers.retain(|label, _| label.to_lowercase() != name.to_lowercase());
        }
        self.recent.retain(|n| !n.speakers.is_empty());
        let _ = std::fs::remove_file(self.file.with_extension("json.broken"));
        let before = self.voices.len();
        self.voices.retain(|v| v.name.to_lowercase() != name.to_lowercase());
        self.voices.len() < before
    }

    /// A deleted note takes the voiceprints of its speakers with it.
    pub fn forget_note(&mut self, note: &Path) {
        self.recent.retain(|n| !same_file(&n.note, note));
    }

    /// "Recognise voices" switched off: no print of an unnamed speaker stays; named voices stay until forgotten.
    /// How many prints of speakers from recent notes are kept beside the saved voices.
    pub fn recent_prints(&self) -> usize {
        self.recent.iter().map(|n| n.speakers.len()).sum()
    }

    pub fn forget_recent(&mut self) {
        self.recent.clear();
    }

    /// Keeps the voiceprints of a new note's speakers by label, so they can be named later.
    pub fn keep_recent(&mut self, note: &Path, speakers: HashMap<String, Vec<f32>>) {
        self.forget_note(note);
        if !speakers.is_empty() {
            self.recent.push(RecentNote { note: note.to_path_buf(), written: now(), speakers: speakers.into_iter().collect() });
        }
    }

    /// The voiceprint a note's speaker had when the note was written.
    pub fn recent_voice(&self, note: &Path, label: &str) -> Option<&[f32]> {
        self.recent.iter().find(|n| same_file(&n.note, note))?.speakers.get(label).map(Vec::as_slice)
    }

    /// A note has a new file name: its voiceprints go along.
    pub fn move_note(&mut self, from: &Path, to: &Path) {
        self.recent.iter_mut().filter(|n| same_file(&n.note, from)).for_each(|n| n.note = to.to_path_buf());
    }

    /// After a speaker in a note was renamed: the voiceprint follows the new name, and so does the voice that was saved
    /// from it under the old one. `remember` saves it.
    pub fn rename(&mut self, note: &Path, from: &str, to: &str, remember: bool) {
        let Some(n) = self.recent.iter_mut().find(|n| same_file(&n.note, note)) else { return };
        let Some(print) = n.speakers.remove(from) else { return };
        // Two voices became one person: the print that carried the name stays.
        n.speakers.entry(to.to_string()).or_insert_with(|| print.clone());
        if let Some(saved) = self.voices.iter_mut().find(|v| v.name == from && v.count == 1 && cosine(&v.embedding, &print) > 0.999) {
            saved.name = to.to_string();
        } else if remember {
            self.remember(to, &print);
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        let full = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().into_owned();
        // Neither Windows nor a Mac tells capital letters apart in names of files.
        if cfg!(any(windows, target_os = "macos")) { full.to_lowercase() } else { full }
    };
    key(a) == key(b)
}

/// The question for the summary model when a note has numbered speakers. Send the labels, a blank line and
/// the start of the transcript (about 6,000 characters: that is where people say who they are); check the
/// answer with `names::parse_suggested_names`.
pub fn names_prompt() -> &'static str {
    t(
        "In a call transcript some speakers only have a number, such as \"Participant 1\". Find out what these people are called: because they introduce themselves (\"Mia here\") or are addressed by name and answer. Only names of people (a first name or a full name), never companies, departments or roles. Reply only with a JSON object from the number to the name, such as {\"Participant 1\": \"Mia\"}. Leave out every number you are not sure about; when in doubt, {}.",
        "Im Transkript eines Gesprächs tragen manche Sprecher nur eine Nummer, etwa „Teilnehmer 1“. Finde heraus, wie diese Personen heißen: weil sie sich vorstellen („Hier ist Mia“) oder mit ihrem Namen angesprochen werden und darauf antworten. Nur Namen von Personen (Vorname oder Vor- und Nachname), nie Firmen, Abteilungen oder Rollen. Antworte nur mit einem JSON-Objekt von der Nummer auf den Namen, etwa {\"Teilnehmer 1\": \"Mia\"}. Lass jede Nummer weg, bei der du dir nicht sicher bist; im Zweifel {}.",
    )
}

/// A label speaker separation numbered, in either language ("Participant 3", "Teilnehmer 3").
pub fn is_numbered(label: &str) -> bool {
    ["Participant ", "Teilnehmer "].iter().any(|p| {
        label.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The voices heard, as (voice, from, to) in seconds; the later ones win nothing, all of them speak.
    fn heard(turns: &[(usize, f32, f32)]) -> Activity {
        let length = turns.iter().map(|t| (t.2 * STEPS) as usize).max().unwrap_or(0);
        let mut activity = vec![[0.01; MOST]; length];
        for &(voice, from, to) in turns {
            activity[(from * STEPS) as usize..(to * STEPS) as usize].iter_mut().for_each(|step| step[voice] = 0.99);
        }
        activity
    }

    fn line(start: f32, end: f32, text: &str, words: &[f32]) -> Segment {
        Segment { start, end, text: text.into(), words: words.to_vec() }
    }

    fn said(pieces: Vec<(Segment, usize)>) -> Vec<(String, usize)> {
        pieces.into_iter().map(|(s, v)| (s.text, v)).collect()
    }

    /// Every voice sounds different, and like `sounds` where that says something.
    fn prints<'a>(activity: &'a Activity, sounds: &'a dyn Fn(usize, f32) -> Option<[f32; 2]>) -> impl Fn(&[Stretch]) -> Option<Vec<f32>> + 'a {
        move |stretches| {
            let from = stretches.first()?.0;
            let voice = activity[from].iter().position(|p| *p > SPEAKS)?;
            let own = (0..MOST).map(|v| if v == voice { 1.0 } else { 0.0 }).collect();
            let long = stretches.iter().map(|(a, b)| b - a).sum::<usize>() as f32 >= 2.0 * STEPS;
            long.then(|| sounds(voice, from as f32 / STEPS).map_or(own, |s| normalize(&s)))
        }
    }

    fn voices(activity: &Activity) -> Voices {
        Voices::new(activity, &prints(activity, &|_, _| None))
    }

    fn unheard(_: f32, _: f32) -> String {
        panic!("the words have times, nothing is transcribed twice")
    }

    #[test]
    fn a_line_is_cut_between_the_words_where_the_speaker_changes() {
        let activity = heard(&[(0, 0.0, 4.0), (1, 4.2, 9.0), (2, 20.0, 30.0)]);
        let voices = voices(&activity);
        let cut = voices.pieces(&line(0.5, 8.0, "Wer macht das? Ich mach das.", &[0.6, 1.5, 2.8, 4.3, 4.8, 5.5]), &unheard);
        assert_eq!((cut[0].0.start, cut[0].0.end, cut[1].0.start, cut[1].0.end), (0.5, 4.3, 4.3, 8.0));
        assert_eq!(said(cut), [("Wer macht das?".into(), 0), ("Ich mach das.".into(), 1)]);
        // Nobody was heard there: whoever speaks nearest in time.
        assert_eq!(said(voices.pieces(&line(16.0, 17.0, "Hm.", &[16.1]), &unheard)), [("Hm.".into(), 2)]);
        assert_eq!(said(voices.pieces(&line(10.0, 11.0, "Hm.", &[10.1]), &unheard)), [("Hm.".into(), 1)]);
    }

    #[test]
    fn a_yes_over_someone_does_not_cut_the_sentence() {
        // Voice 1 says "ja" while voice 0 goes on, and once for a moment in a gap.
        let activity = heard(&[(0, 0.0, 3.0), (1, 1.0, 1.6), (1, 3.0, 3.2), (0, 3.2, 7.0), (1, 10.0, 15.0)]);
        let voices = voices(&activity);
        assert_eq!(voices.pieces(&line(0.0, 7.0, "eins zwei drei vier", &[0.1, 1.2, 3.0, 4.0]), &unheard).len(), 1);
    }

    #[test]
    fn without_word_times_the_pieces_are_transcribed_again() {
        let activity = heard(&[(0, 0.0, 4.0), (1, 4.0, 9.0)]);
        let voices = voices(&activity);
        let long = line(0.5, 8.0, "Wer macht das? Ich.", &[]);
        let again = |from: f32, to: f32| if from < 1.0 { assert!(from < 0.3 && (to - 4.0).abs() < 0.2); "Wer macht das?".to_string() } else { "Ich.".to_string() };
        assert_eq!(said(voices.pieces(&long, &again)), [("Wer macht das?".into(), 0), ("Ich.".into(), 1)]);
        // A piece nobody understands: no word is lost.
        assert_eq!(said(voices.pieces(&long, &|from, _| if from < 1.0 { "Wer".into() } else { String::new() })), [("Wer macht das? Ich.".into(), 1)]);
        // It takes only the piece beside it along, not the whole line.
        let voices = self::voices(&heard(&[(0, 0.0, 4.0), (1, 4.0, 9.0), (0, 9.0, 12.0)]));
        let again = |from: f32, to: f32| match (from < 1.0, to > 10.0) { (true, _) => "Wer macht das?".to_string(), (_, false) => "Ich.".into(), _ if from > 8.0 => String::new(), _ => "Ich. Gut.".into() };
        assert_eq!(said(voices.pieces(&line(0.5, 11.0, "Wer macht das? Ich. Gut.", &[]), &again)), [("Wer macht das?".into(), 0), ("Ich. Gut.".into(), 1)]);
    }

    #[test]
    fn a_noise_is_no_person_and_a_changed_microphone_no_second_one() {
        // Voice 2 coughs and is too short for a print. Voice 3 sounds like voice 0 and never speaks at the same time; voice 4 does.
        let activity = heard(&[(0, 0.0, 30.0), (1, 30.0, 50.0), (2, 50.0, 51.0), (3, 60.0, 70.0), (4, 25.0, 45.0), (4, 80.0, 85.0)]);
        let sounds = |v: usize, _: f32| Some(match v { 0 => [1.0, 0.0], 3 => [1.0, 0.05], 4 => [0.9, 0.3], _ => [0.0, 1.0] });
        let mut voices = Voices::new(&activity, &prints(&activity, &sounds));
        assert_eq!(voices.people.iter().map(|p| p.voices.clone()).collect::<Vec<_>>(), [[0], [4], [1], [3]]);
        voices.join(0);
        assert_eq!(voices.people.iter().map(|p| p.voices.clone()).collect::<Vec<_>>(), [vec![0, 3], vec![4], vec![1]]);
        assert_eq!(voices.people[0].seconds, 40.0);
        assert_eq!(said(voices.pieces(&line(61.0, 62.0, "Bin wieder da.", &[]), &unheard)), [("Bin wieder da.".into(), 0)]);
        // Someone knows that there were two.
        voices.join(2);
        assert_eq!(voices.people.len(), 2);
    }

    #[test]
    fn people_who_take_turns_on_a_bad_line_stay_two() {
        // Voices 0 and 1 sound alike and take turns all the time. 2 and 3 are as alike and come one after the other.
        let turns: Vec<_> = (0..10).map(|i| (i % 2, i as f32 * 10.0, i as f32 * 10.0 + 9.0)).chain([(2, 100.0, 110.0), (3, 110.0, 120.0)]).collect();
        let activity = heard(&turns);
        let sounds = |v: usize, _: f32| Some(match v { 0 => [1.0, 0.0], 1 => [0.7, 0.7], 2 => [0.0, 1.0], _ => [-0.7, 0.7] });
        let mut voices = Voices::new(&activity, &prints(&activity, &sounds));
        voices.join(0);
        assert_eq!(voices.people.len(), 4);
    }

    #[test]
    fn two_people_in_one_voice_come_apart() {
        // Somebody else speaks from 20 to 30 and from 60 to 64, and the model hears the same voice.
        let activity = heard(&[(0, 0.0, 10.0), (0, 20.0, 30.0), (0, 40.0, 50.0), (0, 51.0, 52.0), (0, 60.0, 64.0), (1, 65.0, 75.0)]);
        let sounds = |v: usize, at: f32| (v == 0).then(|| if (20.0..30.0).contains(&at) || at > 59.0 { [0.1, 1.0] } else { [1.0, 0.1] });
        let voices = Voices::new(&activity, &prints(&activity, &sounds));
        assert_eq!(voices.people.len(), 3);
        let who = |from: f32| voices.pieces(&line(from, from + 1.0, "Ja.", &[from + 0.1]), &unheard)[0].1;
        assert!(who(1.0) == who(41.0) && who(41.0) == who(51.0) && who(21.0) == who(61.0));
        assert!(who(1.0) != who(21.0) && who(66.0) == 1);
    }

    #[test]
    fn a_large_round_has_more_people_than_the_model_has_voices() {
        // Each of the eight voices is two people who sound a little alike, and in the first two there is a third. The last
        // sentence sounds like nobody, and most like the second.
        let turns: Vec<_> = (0..19).map(|i| (i % MOST, i as f32 * 12.0, i as f32 * 12.0 + if i < 18 { 11.0 } else { 4.0 })).collect();
        let sound = |stretches: &[Stretch]| {
            let who = (stretches.first()?.0 as f32 / STEPS / 12.0) as usize;
            let mut print = vec![0.0; 19];
            print[who] = 1.0;
            if who == 18 {
                print[1] = 0.3;
            }
            if (MOST..2 * MOST).contains(&who) {
                print[who - MOST] = 0.58; // 0.5 alike
            }
            Some(normalize(&print))
        };
        let mut voices = Voices::new(&heard(&turns), &sound);
        assert!(voices.large);
        voices.join(0);
        assert_eq!(voices.people.len(), 18);
        let who = |from: f32| voices.pieces(&line(from + 1.0, from + 2.0, "Ja.", &[from + 1.1]), &unheard)[0].1;
        assert_eq!(turns.iter().map(|(_, from, _)| who(*from)).collect::<std::collections::HashSet<_>>().len(), 18);
        assert_eq!(who(216.0), who(12.0));
    }

    #[test]
    fn voices_get_saved_names_or_numbers_in_speaking_order() {
        let prints = BTreeMap::from([(7, vec![1.0, 0.0]), (3, vec![0.0, 1.0])]);
        // Other tests switch the app language, so check the shape rather than the exact words.
        let names = name_voices(&[7, 3], &prints, None, "Teilnehmer");
        assert!(names[&7].ends_with(" 1") && names[&3].ends_with(" 2") && is_numbered(&names[&7]));
        assert_eq!(name_voices(&[3], &prints, None, "Teilnehmer")[&3], "Teilnehmer");

        let mut voices = VoiceLibrary::default();
        voices.remember("Mia", &[0.1, 0.9]);
        let names = name_voices(&[7, 3], &prints, Some(&voices), "Teilnehmer");
        assert!(names[&7].ends_with(" 1") && names[&3] == "Mia");
    }

    #[test]
    fn the_voice_library_remembers_recognises_and_forgets() {
        let file = std::env::temp_dir().join(format!("noforgetti-voices-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let note = Path::new("notes/call.md");
        VoiceLibrary::update_at(&file, |l| l.forget_recent()).unwrap();
        assert!(!file.exists(), "nothing to keep leaves no file");

        VoiceLibrary::update_at(&file, |l| {
            l.remember("Mia", &[2.0, 0.0, 0.0]);
            l.remember("mia", &[1.6, 1.2, 0.0]);
            // Quite another sound, on the phone: kept beside it, not mixed into a voice nobody has.
            l.remember("Mia", &[0.0, 0.0, 1.0]);
            l.keep_recent(note, HashMap::from([("Teilnehmer 2".to_string(), vec![0.0, 0.6, 0.8])]));
        })
        .unwrap();
        let library = VoiceLibrary::load_from(&file).unwrap();
        assert_eq!(library.voices().iter().map(|v| v.count).collect::<Vec<_>>(), [2, 1]);
        // The average of both samples, normalised.
        assert!(library.find(&[3.0, 1.0, 0.0]).is_some_and(|(name, score)| name == "Mia" && score > 0.99));
        assert!(library.find(&[0.0, 1.0, 0.0]).is_none());
        assert_eq!(library.recent_voice(note, "Teilnehmer 2"), Some(&[0.0, 0.6, 0.8][..]));

        let moved = Path::new("notes/Angebot.md");
        VoiceLibrary::update_at(&file, |l| {
            assert!(l.forget("MIA"));
            l.move_note(note, moved);
            l.rename(moved, "Teilnehmer 2", "Tom", true);
            // It was Ben: his voice does not stay as Tom's.
            l.rename(moved, "Tom", "Ben", false);
        })
        .unwrap();
        let library = VoiceLibrary::load_from(&file).unwrap();
        assert_eq!(library.voices().iter().map(|v| (v.name.as_str(), v.count)).collect::<Vec<_>>(), [("Ben", 1)]);
        assert!(library.recent_voice(moved, "Ben").is_some() && library.recent_voice(note, "Ben").is_none());
        VoiceLibrary::update_at(&file, |l| l.forget_note(Path::new("./notes/Angebot.md"))).unwrap();
        assert!(VoiceLibrary::load_from(&file).unwrap().recent_voice(moved, "Ben").is_none());
        // A file that cannot be read now is not written over: here a folder has its name.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(VoiceLibrary::update_at(&file, |l| l.remember("Eva", &[1.0])).is_err());
        let _ = std::fs::remove_dir(&file);
    }

    #[test]
    fn a_voice_as_close_to_two_people_gets_no_name() {
        let mut library = VoiceLibrary::default();
        library.remember("Tom", &[1.0, 0.0]);
        library.remember("Ben", &[0.0, 1.0]);
        assert!(library.find(&[1.0, 0.98]).is_none() && library.find(&[1.0, 0.5]).is_some_and(|(name, _)| name == "Tom"));
        // Two samples of one person do not stand in each other's way.
        library.remember("TOM", &[0.6, 0.8]);
        assert!(library.find(&[0.95, 0.3]).is_some());
    }

    #[test]
    fn numbered_labels_are_known_in_both_languages() {
        assert!(is_numbered("Participant 12") && !is_numbered("Participants") && !is_numbered("Teilnehmer x") && !is_numbered("Raum 2"));
    }
}

#[cfg(all(test, windows))]
mod live {
    use super::*;
    use crate::transcribe::live::{say, temp};
    use crate::transcribe::{Transcriber, read_wav};
    use crate::{config, models};
    use std::sync::atomic::AtomicBool;

    #[test]
    #[ignore]
    fn two_voices_are_told_apart() {
        let wav = temp("two-voices.wav");
        say(&wav, &[
            ("Stefan", "Guten Tag, ich rufe wegen der Rechnung vom letzten Monat an, da stimmt ein Betrag nicht."),
            ("Hedda", "Das tut mir leid, ich schaue sofort nach. Können Sie mir die Rechnungsnummer nennen?"),
            ("Stefan", "Ja, natürlich, die Nummer steht oben rechts auf der ersten Seite des Schreibens."),
            ("Hedda", "Danke, ich habe sie gefunden und korrigiere den Betrag noch heute für Sie."),
        ]);
        let samples = read_wav(&wav).unwrap();
        let t = Transcriber::new(&models::SPEECH[0], &config::Transcription::default()).unwrap();
        let lines = t.transcribe_samples(&samples, &mut |_| {}, &AtomicBool::new(false)).unwrap();
        let started = std::time::Instant::now();
        let tell = |people| {
            let wanted = Wanted { label: "Teilnehmer", recognize: &|piece| t.recognize(piece), library: None, people };
            separate(&samples, &lines, &wanted, &mut |_| {}, &AtomicBool::new(false)).unwrap()
        };
        let separated = tell(0);
        println!("separation took {:.1} s", started.elapsed().as_secs_f32());
        for (line, who) in &separated.lines {
            println!("[{:5.1}-{:5.1}] {who}: {}", line.start, line.end, line.text);
        }
        let who = |word: &str| separated.lines.iter().find(|(l, _)| l.text.contains(word)).map(|(_, w)| w.clone()).unwrap();
        assert_ne!(who("Rechnung vom"), who("tut mir leid"));
        assert_eq!(who("Rechnung vom"), who("oben rechts"));
        assert_eq!(who("tut mir leid"), who("korrigiere"));
        assert!(separated.voiceprints.is_empty(), "no prints leave without remember_voices");
        // The user knows better: one person stays one, whatever the voices sound like.
        let one = tell(1);
        assert!(one.lines.iter().all(|(_, w)| w == "Teilnehmer"));
    }
}
