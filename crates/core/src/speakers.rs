//! Tells the voices on the others' track apart, on this computer: pyannote finds who speaks when, a speaker
//! embedding and clustering group the turns (all through sherpa-onnx). Every line then says "Participant 1",
//! "Participant 2" … or the name of a voice the user saved. A call with one other person keeps the plain label.
//! Also the voice library and the check of names a summary model suggests for the numbered speakers.

use crate::i18n::t;
use crate::models::{EMBEDDING, ModelFile, SEGMENTATION};
use crate::recorder::RATE;
use crate::transcribe::{Segment, threads};
use crate::{ahead, paths, vocabulary};
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use sherpa_onnx::{
    FastClusteringConfig, OfflineSpeakerDiarization, OfflineSpeakerDiarizationConfig, OfflineSpeakerSegmentationModelConfig,
    OfflineSpeakerSegmentationPyannoteModelConfig, SpeakerEmbeddingExtractor, SpeakerEmbeddingExtractorConfig,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const SECOND: usize = RATE as usize;

/// The whole track is in memory (about 230 MB an hour, three times that with the models' buffers), so
/// longer calls keep one label.
const MAX_SECONDS: f32 = 3.0 * 3600.0;

/// Clustering distance: larger means fewer speakers. 0.55 found the right number on four test recordings;
/// 0.6 merged two similar female voices once, 0.5 split four into five (Dec 2026).
const CLUSTER_THRESHOLD: f32 = 0.55;

/// How alike the prints of two voices must be to count as one person. On real calls one person split into
/// several clusters measured 0.58 to 0.92 between the big ones, different voices 0.20 to 0.47 (Dec 2026).
const SAME_VOICE: f32 = 0.5;

/// How far the 10 s analysis window moves per step, as a share of its length. 0.5 found the same speakers as
/// the default 0.1 on the test call, four times faster.
const WINDOW_SHIFT: f32 = 0.5;

/// Lines at least this long get their own voiceprint; shorter ones are too unsure and keep the overlap.
const MIN_LINE_FOR_PRINT: f32 = 0.5;

/// How much closer a line must sound to another voice than to the one the overlap chose before it moves.
const CLEARLY_CLOSER: f32 = 0.1;

/// Below this length a voiceprint is less sure, so a line moves only with `CLEARLY_CLOSER_SHORT`. A short
/// "I'll do it" after a question was the line pyannote gave to the wrong voice most often (Dec 2026).
const SHORT_LINE: f32 = 1.2;
const CLEARLY_CLOSER_SHORT: f32 = 0.15;

/// Up to this much of a speaker's speech goes into the voiceprint compared with saved voices.
const PRINT_SECONDS: usize = 30;

/// With several parts, a voice heard for less than this in all is no person of its own: whoever begins to speak just
/// before a part ends has too unsure a print there and would be two. A guest with a single sentence in a long call counts
/// as the voice they sound most like.
const SNIPPETS: f32 = 10.0;

/// The middle of a longer line is enough to know its voice by.
const LINE_SECONDS: f32 = 5.0;

/// Who speaks when is worked out in parts of this length, each by itself, and their voices are joined afterwards. So
/// most of it can be done while the call still runs (`work_ahead`).
pub const PART: usize = 300 * SECOND;

/// A voice must speak this long inside a line before the line is cut there; shorter turns are a "yes" over
/// someone or a wobbly turn edge and stay with their neighbour.
const MIN_PIECE: f32 = 1.0;

/// Resolution when looking for the turn change inside a line, in seconds.
const STEP: f32 = 0.05;

fn not_loaded() -> &'static str {
    log::error!("could not load the speaker models");
    t(
        "The models that tell voices apart could not be loaded. Download the speech model again under Settings → Transcription.",
        "Die Modelle für die Stimmentrennung lassen sich nicht laden. Lade das Sprachmodell unter Einstellungen → Transkription neu.",
    )
}

/// Both speaker models are on disk (about 31 MB).
pub fn installed() -> bool {
    let models = paths::models_dir();
    [&SEGMENTATION.file, &EMBEDDING.file].iter().all(|f| f.present_in(&models))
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

/// A turn from pyannote, or a stretch inside a line, in seconds, with its cluster (-1: nobody).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    start: f32,
    end: f32,
    speaker: i32,
}

/// Parts worked out while the call ran, by their sound. Only kept in memory: without them it takes longer, nothing else.
static AHEAD: Mutex<BTreeMap<u64, Voices>> = Mutex::new(BTreeMap::new());

/// Who speaks when in a stretch of sound, in seconds from its start, and how each voice sounds that was heard long enough.
#[derive(Clone, Default)]
struct Voices {
    turns: Vec<Turn>,
    prints: BTreeMap<i32, Vec<f32>>,
}

/// Works out who speaks when in one whole `PART` of a call that is still running, on this thread alone. Nothing is kept
/// once `stop` is set: the call may have been thrown away.
pub fn work_ahead(part: &[f32], stop: &AtomicBool) {
    match who_speaks_when(part, 1, 0) {
        Ok(_) if stop.load(Ordering::Relaxed) => {}
        Ok(voices) => {
            AHEAD.lock().unwrap().insert(ahead::key("voices", part), voices);
        }
        Err(e) => log::warn!("voices ahead: {e:#}"),
    }
}

/// Forgets everything worked out ahead: the call was thrown away.
pub fn forget_ahead() {
    AHEAD.lock().unwrap().clear();
}

fn model(file: &ModelFile) -> Option<String> {
    Some(paths::models_dir().join(file.path).to_string_lossy().into_owned())
}

fn extractor(threads: i32) -> Result<SpeakerEmbeddingExtractor> {
    let config = SpeakerEmbeddingExtractorConfig { model: model(&EMBEDDING.file), num_threads: threads, ..Default::default() };
    SpeakerEmbeddingExtractor::create(&config).ok_or_else(|| anyhow!(not_loaded()))
}

/// The voices in `samples`. The threshold decides how many there are, unless `people` says so.
fn who_speaks_when(samples: &[f32], threads: i32, people: u8) -> Result<Voices> {
    let config = OfflineSpeakerDiarizationConfig {
        segmentation: OfflineSpeakerSegmentationModelConfig {
            pyannote: OfflineSpeakerSegmentationPyannoteModelConfig { model: model(&SEGMENTATION.file), window_shift_ratio: WINDOW_SHIFT },
            num_threads: threads,
            ..Default::default()
        },
        embedding: SpeakerEmbeddingExtractorConfig { model: model(&EMBEDDING.file), num_threads: threads, ..Default::default() },
        clustering: FastClusteringConfig { num_clusters: if people > 1 { i32::from(people) } else { -1 }, threshold: CLUSTER_THRESHOLD, ..Default::default() },
        min_duration_on: 0.3,
        min_duration_off: 0.5,
    };
    let diarization = OfflineSpeakerDiarization::create(&config).ok_or_else(|| anyhow!(not_loaded()))?;
    // No result: nobody speaks in this part.
    let found = diarization.process(samples).map(|result| result.sort_by_start_time()).unwrap_or_default();
    let turns: Vec<Turn> = found.into_iter().map(|s| Turn { start: s.start, end: s.end, speaker: s.speaker }).collect();
    let extractor = extractor(threads)?;
    let speakers: BTreeSet<i32> = turns.iter().map(|t| t.speaker).collect();
    let prints = speakers.into_iter().filter_map(|c| Some((c, voiceprint(&extractor, samples, turns.iter().filter(|t| t.speaker == c))?))).collect();
    Ok(Voices { turns, prints })
}

/// Labels the lines of the others' track (`samples`, 16 kHz). `recognize` turns a piece of the track into
/// text, so a line in which the speaker changes can be cut in two. `voices` are the saved voices to
/// recognise, `None` when voices are not remembered. Whatever goes wrong, every line keeps `label`.
pub fn separate(
    samples: &[f32],
    lines: &[Segment],
    label: &str,
    recognize: &dyn Fn(&[f32]) -> String,
    voices: Option<&VoiceLibrary>,
    people: u8,
) -> Separated {
    if people == 1 {
        return Separated { told_apart: true, ..Separated::single(lines, label) };
    }
    if lines.len() < 2 || !installed() || samples.len() as f32 / RATE as f32 > MAX_SECONDS {
        return Separated::single(lines, label);
    }
    match try_separate(samples, lines, label, recognize, voices, people) {
        Ok(Some(separated)) => separated,
        Ok(None) => Separated::single(lines, label),
        Err(e) => {
            log::error!("speaker separation failed, the others keep one label: {e:#}");
            Separated::single(lines, label)
        }
    }
}

fn try_separate(
    samples: &[f32],
    lines: &[Segment],
    label: &str,
    recognize: &dyn Fn(&[f32]) -> String,
    voices: Option<&VoiceLibrary>,
    people: u8,
) -> Result<Option<Separated>> {
    let began = std::time::Instant::now();
    // Not everybody speaks in every part, so their number only helps with a single one.
    let alone = if samples.len() <= PART { people } else { 0 };
    let Voices { mut turns, mut prints } = Voices::default();
    let mut ahead = 0;
    for (i, part) in samples.chunks(PART).enumerate() {
        let known = AHEAD.lock().unwrap().remove(&ahead::key("voices", part));
        ahead += usize::from(known.is_some());
        let found = known.map_or_else(|| who_speaks_when(part, threads(), alone), Ok)?;
        let (from, first) = ((i * PART) as f32 / RATE as f32, 1000 * i as i32);
        turns.extend(found.turns.into_iter().map(|t| Turn { start: t.start + from, end: t.end + from, speaker: t.speaker + first }));
        prints.extend(found.prints.into_iter().map(|(c, print)| (c + first, print)));
    }
    if turns.is_empty() {
        return Ok(None);
    }
    let extractor = extractor(threads())?;
    let embed = |from: f32, to: f32| {
        let spare = ((to - from - LINE_SECONDS) / 2.0).max(0.0);
        embed(&extractor, slice(samples, from + spare, to - spare))
    };

    join_alike(&mut turns, &mut prints, people.into());
    // A guess at the true number of people: not when it is known.
    if people == 0 {
        drop_phantoms(&mut prints, &turns, if samples.len() > PART { SNIPPETS } else { 0.0 });
    }

    // With no voice sure enough, a track in fragments, the others keep one label rather than a number per
    // snippet (a call with one person whose sound kept dropping out came out as nine voices, Dec 2026).
    if prints.is_empty() {
        return Ok(None);
    }
    fold_unsure(&mut turns, &prints, &embed);

    // When people talk over each other at a turn change, speech recognition hears one long line. Cut it
    // where the voice changes and recognise each piece on its own, so "I'll do it" stays with whoever said it.
    let mut out: Vec<(Segment, i32)> = Vec::with_capacity(lines.len());
    let mut split = 0;
    for line in lines {
        let mut runs = runs(&turns, line.start, line.end);
        // pyannote sometimes gives part of one person's sentence to a similar voice: such a piece goes to the
        // voice it clearly sounds like, and neighbours with the same voice join up.
        if runs.len() > 1 {
            runs = by_voice(&embed, &prints, runs);
        }
        // Turn edges between two similar voices can be a second off, and a cut there would split one
        // person's sentence. So each piece must also sound most like the voice it is cut for.
        if runs.len() > 1 && !runs.iter().all(|r| sounds_like(&embed, r, &prints, runs.iter().map(|o| o.speaker))) {
            runs.clear();
        }
        let pieces: Vec<(Segment, i32)> = if runs.len() > 1 {
            runs.iter()
                .filter_map(|r| {
                    let text = recognize(slice(samples, r.start, r.end));
                    (!text.is_empty()).then(|| (Segment { start: r.start, end: r.end, text }, r.speaker))
                })
                .collect()
        } else {
            Vec::new()
        };
        if pieces.len() > 1 {
            split += 1;
            out.extend(pieces);
        } else {
            out.push((line.clone(), dominant(&turns, line.start, line.end)));
        }
    }

    // Each line goes to whoever talks most during it. Turn edges can be seconds off, so every line that
    // sounds clearly like another voice goes to that voice instead.
    let mut moved = 0;
    if prints.len() >= 2 {
        for (line, cluster) in &mut out {
            let length = line.end - line.start;
            if length < MIN_LINE_FOR_PRINT {
                continue;
            }
            let margin = if length < SHORT_LINE { CLEARLY_CLOSER_SHORT } else { CLEARLY_CLOSER };
            if let Some(better) = embed(line.start, line.end).and_then(|print| closer(&prints, &print, *cluster, margin)) {
                *cluster = better;
                moved += 1;
            }
        }
    }

    // Numbered in the order they first speak.
    let mut order: Vec<i32> = Vec::new();
    for (_, c) in &out {
        if !order.contains(c) {
            order.push(*c);
        }
    }
    let names = name_clusters(&order, &prints, voices, label);
    let recognised = names.values().filter(|n| voices.is_some_and(|v| v.voices().iter().any(|voice| &voice.name == *n))).count();
    // Voiceprints leave only when voices are remembered: they are biometric data.
    let voiceprints = match voices {
        Some(_) => order.iter().filter_map(|c| prints.get(c).map(|p| (names[c].clone(), p.clone()))).collect(),
        None => HashMap::new(),
    };
    log::info!("speaker separation: {} voice(s), {split} line(s) cut at a turn change, {moved} moved by voice, {recognised} recognised, {ahead} part(s) known, {:.0} s", order.len(), began.elapsed().as_secs_f32());
    Ok(Some(Separated { lines: out.into_iter().map(|(s, c)| (s, names[&c].clone())).collect(), voiceprints, told_apart: true }))
}

/// Joins voices whose prints sound alike, the closest pair first: every part of the track has its own voices, and on a
/// compressed call line pyannote splits one person into many (an 11-minute call with one colleague came out as ten).
/// With a known number of `people` it goes on until no more are left. The joined voice's print is the mean of both,
/// weighted by how long each spoke.
fn join_alike(turns: &mut [Turn], prints: &mut BTreeMap<i32, Vec<f32>>, people: usize) {
    let mut heard: BTreeMap<i32, f32> = BTreeMap::new();
    turns.iter().for_each(|t| *heard.entry(t.speaker).or_default() += t.end - t.start);
    let seconds = |heard: &BTreeMap<i32, f32>, c: i32| heard.get(&c).copied().unwrap_or(0.0);
    let mut joined: BTreeMap<i32, i32> = BTreeMap::new();
    while people == 0 || prints.len() > people {
        let closest = prints
            .iter()
            .flat_map(|(&a, pa)| prints.range(a + 1..).map(move |(&b, pb)| (a, b, cosine(pa, pb))))
            .max_by(|x, y| x.2.total_cmp(&y.2));
        let Some((a, b, score)) = closest else { break };
        if people == 0 && score < SAME_VOICE {
            break;
        }
        let (wa, wb) = (seconds(&heard, a), seconds(&heard, b));
        let pb = prints.remove(&b).unwrap_or_default();
        if let Some(pa) = prints.get_mut(&a) {
            *pa = normalize(&pa.iter().zip(&pb).map(|(x, y)| x * wa + y * wb).collect::<Vec<_>>());
        }
        heard.insert(a, wa + wb);
        joined.values_mut().filter(|to| **to == b).for_each(|to| *to = a);
        joined.insert(b, a);
    }
    for turn in turns {
        turn.speaker = joined.get(&turn.speaker).copied().unwrap_or(turn.speaker);
    }
}

/// Drops the prints of voices that are most likely one person split in two: less than a tenth of all speech and
/// never three seconds at a stretch, or less than `least` seconds in all. The two voices heard most always stay. In a
/// 36-minute call whose sound kept dropping out, every snippet-sized cluster gathered a print and the call came out as
/// twelve voices (Dec 2026). The rule follows OpenWhispr's guard against phantom speakers.
fn drop_phantoms(prints: &mut BTreeMap<i32, Vec<f32>>, turns: &[Turn], least: f32) {
    let mut heard: BTreeMap<i32, (f32, f32)> = BTreeMap::new(); // seconds in all, longest turn
    for t in turns {
        let (all, longest) = heard.entry(t.speaker).or_default();
        *all += t.end - t.start;
        *longest = longest.max(t.end - t.start);
    }
    let total: f32 = heard.values().map(|h| h.0).sum();
    let mut most: Vec<i32> = heard.keys().copied().collect();
    most.sort_by(|a, b| heard[b].0.total_cmp(&heard[a].0));
    most.truncate(2);
    prints.retain(|c, _| most.contains(c) || heard.get(c).is_some_and(|&(all, longest)| all >= least && (all >= 0.1 * total || longest >= 3.0)));
}

/// A voice heard only in snippets (not 2 s of steady speech, so no print) is too unsure to be a person of its
/// own: its turns go to the sure voice they sound most like, or to the one nearest in time.
fn fold_unsure(turns: &mut [Turn], prints: &BTreeMap<i32, Vec<f32>>, embed: &dyn Fn(f32, f32) -> Option<Vec<f32>>) {
    let sure: Vec<Turn> = turns.iter().filter(|t| prints.contains_key(&t.speaker)).copied().collect();
    for turn in turns.iter_mut().filter(|t| !prints.contains_key(&t.speaker)) {
        turn.speaker = embed(turn.start, turn.end)
            .and_then(|print| prints.iter().max_by(|a, b| cosine(a.1, &print).total_cmp(&cosine(b.1, &print))).map(|(c, _)| *c))
            .unwrap_or_else(|| dominant(&sure, turn.start, turn.end));
    }
}

/// "Participant 2" in the app language; the notes and `is_numbered` know both languages.
pub fn participant(n: usize) -> String {
    format!("{} {n}", t("Participant", "Teilnehmer"))
}

/// Saved voices the clusters match, each name at most once (the closest match wins); the rest numbered.
fn name_clusters(order: &[i32], prints: &BTreeMap<i32, Vec<f32>>, voices: Option<&VoiceLibrary>, label: &str) -> HashMap<i32, String> {
    let mut names = HashMap::new();
    if let Some(voices) = voices {
        let mut matches: Vec<(i32, String, f32)> =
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

/// Who speaks when inside the line `start..end`. Where two voices overlap, the one the moment lies deeper
/// inside wins, so the cut falls in the middle of the overlap. Runs shorter than `MIN_PIECE` join their
/// neighbour. Empty when part of the line belongs to nobody.
fn runs(turns: &[Turn], start: f32, end: f32) -> Vec<Turn> {
    let mut runs: Vec<Turn> = Vec::new();
    let mut silent = Vec::new(); // moments no turn covers: the pauses between voices
    let mut t = start;
    while t < end {
        let (mut speaker, mut depth) = (-1, 0.0);
        for turn in turns.iter().filter(|turn| t >= turn.start && t < turn.end) {
            let inside = (t - turn.start).min(turn.end - t);
            if speaker < 0 || inside > depth {
                (speaker, depth) = (turn.speaker, inside);
            }
        }
        if speaker < 0 {
            silent.push(t);
        }
        let to = (t + STEP).min(end);
        match runs.last_mut() {
            // A pause inside the line belongs to whoever spoke before it.
            Some(last) if speaker < 0 || last.speaker == speaker => last.end = to,
            _ => runs.push(Turn { start: t, end: to, speaker }),
        }
        t += STEP;
    }

    // Fold the shortest run into a neighbour until every run is long enough.
    while runs.len() > 1 {
        let len = |r: &Turn| r.end - r.start;
        let (i, shortest) = runs.iter().enumerate().map(|(i, r)| (i, len(r))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if shortest >= MIN_PIECE {
            break;
        }
        let into = if i == 0 {
            1
        } else if i == runs.len() - 1 || len(&runs[i - 1]) >= len(&runs[i + 1]) {
            i - 1
        } else {
            i + 1
        };
        let gone = runs[i];
        let target = &mut runs[into];
        (target.start, target.end) = (target.start.min(gone.start), target.end.max(gone.end));
        if target.speaker < 0 {
            target.speaker = gone.speaker;
        }
        runs.remove(i);
        runs.dedup_by(|later, earlier| {
            let same = later.speaker == earlier.speaker;
            if same {
                earlier.end = later.end;
            }
            same
        });
    }
    if runs.iter().any(|r| r.speaker < 0) {
        return Vec::new();
    }

    // pyannote tends to notice a new voice up to a second late. When one voice stops and the next starts
    // there is usually a short pause just before the turn it reports: cut there.
    let pauses = pauses(&silent);
    for k in 1..runs.len() {
        let cut = runs[k].start;
        let Some(&(from, to)) = pauses
            .iter()
            .filter(|(from, to)| *to > cut - 1.5 && *from < cut + 0.3 && to - from >= 0.2)
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
        else {
            continue;
        };
        let middle = (from + to) / 2.0;
        if middle - runs[k - 1].start >= MIN_PIECE / 2.0 && runs[k].end - middle >= MIN_PIECE / 2.0 {
            runs[k - 1].end = middle;
            runs[k].start = middle;
        }
    }
    runs
}

/// Consecutive silent moments as (from, to).
fn pauses(silent: &[f32]) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < silent.len() {
        let mut j = i;
        while j + 1 < silent.len() && silent[j + 1] - silent[j] < STEP * 1.5 {
            j += 1;
        }
        out.push((silent[i], silent[j] + STEP));
        i = j + 1;
    }
    out
}

fn by_voice(embed: &dyn Fn(f32, f32) -> Option<Vec<f32>>, prints: &BTreeMap<i32, Vec<f32>>, runs: Vec<Turn>) -> Vec<Turn> {
    let mut voiced: Vec<Turn> = Vec::new();
    for mut run in runs {
        if prints.len() > 1 {
            if let Some(better) = embed(run.start, run.end).and_then(|print| closer(prints, &print, run.speaker, CLEARLY_CLOSER)) {
                run.speaker = better;
            }
        }
        match voiced.last_mut() {
            Some(last) if last.speaker == run.speaker => last.end = run.end,
            _ => voiced.push(run),
        }
    }
    voiced
}

/// The voice `print` sounds like by at least `margin` more than like `current`, if there is one.
fn closer(prints: &BTreeMap<i32, Vec<f32>>, print: &[f32], current: i32, margin: f32) -> Option<i32> {
    let (best, score) = prints.iter().map(|(c, p)| (*c, cosine(p, print))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    let own = prints.get(&current).map_or(-1.0, |p| cosine(p, print));
    (best != current && score - own >= margin).then_some(best)
}

fn sounds_like(
    embed: &dyn Fn(f32, f32) -> Option<Vec<f32>>,
    run: &Turn,
    prints: &BTreeMap<i32, Vec<f32>>,
    candidates: impl Iterator<Item = i32>,
) -> bool {
    let (Some(own), Some(print)) = (prints.get(&run.speaker), embed(run.start, run.end)) else { return false };
    let score = cosine(own, &print);
    candidates.filter(|&c| c != run.speaker).filter_map(|c| prints.get(&c)).all(|p| cosine(p, &print) < score)
}

/// Whoever talks most during `start..end`; a line no turn covers (pyannote missed it) goes to the speaker
/// nearest in time.
fn dominant(turns: &[Turn], start: f32, end: f32) -> i32 {
    let mut overlap: HashMap<i32, f32> = HashMap::new();
    let (mut best, mut most) = (-1, 0.0);
    for turn in turns {
        let shared = end.min(turn.end) - start.max(turn.start);
        if shared <= 0.0 {
            continue;
        }
        let total = overlap.entry(turn.speaker).or_default();
        *total += shared;
        if *total > most {
            (best, most) = (turn.speaker, *total);
        }
    }
    if best >= 0 {
        return best;
    }
    let distance = |t: &Turn| (t.start - end).abs().min((t.end - start).abs());
    turns.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).map_or(-1, |t| t.speaker)
}

fn voiceprint<'a>(extractor: &SpeakerEmbeddingExtractor, samples: &[f32], turns: impl Iterator<Item = &'a Turn>) -> Option<Vec<f32>> {
    let mut long: Vec<&Turn> = turns.filter(|t| t.end - t.start >= 1.0).collect();
    long.sort_by(|a, b| (b.end - b.start).total_cmp(&(a.end - a.start)));
    let mut speech = Vec::new();
    for turn in long {
        speech.extend_from_slice(slice(samples, turn.start, turn.end));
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
        Self::load_from(&Self::file())
    }

    fn load_from(file: &Path) -> Self {
        let library = match std::fs::read_to_string(file) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                // The next save writes a fresh file: the named voices stay in the copy and are not lost for good.
                log::warn!("voices.json unreadable ({e}), starting empty; the old file is kept as voices.json.broken");
                let _ = std::fs::copy(file, file.with_extension("json.broken"));
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        Self { file: file.to_path_buf(), ..library }
    }

    /// Loads the file, applies `change` and saves it, with no other change in between.
    pub fn update(change: impl FnOnce(&mut Self)) -> Result<()> {
        Self::update_at(&Self::file(), change)
    }

    fn update_at(file: &Path, change: impl FnOnce(&mut Self)) -> Result<()> {
        let _lock = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut library = Self::load_from(file);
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

    /// The saved voice closest to `print`, if it is close enough, with its similarity.
    pub fn find(&self, print: &[f32]) -> Option<(String, f32)> {
        self.voices
            .iter()
            .map(|v| (v, cosine(&v.embedding, print)))
            .filter(|(_, score)| *score >= MATCH_THRESHOLD)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(v, score)| (v.name.clone(), score))
    }

    /// Adds a sample to `name`'s voice; a running average, so each call makes it steadier.
    pub fn remember(&mut self, name: &str, print: &[f32]) {
        let print = normalize(print);
        match self.voices.iter_mut().find(|v| v.name.to_lowercase() == name.to_lowercase()) {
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

    /// Removes the voice and every print kept under that name with recent notes.
    pub fn forget(&mut self, name: &str) -> bool {
        for note in &mut self.recent {
            note.speakers.remove(name);
        }
        self.recent.retain(|n| !n.speakers.is_empty());
        let before = self.voices.len();
        self.voices.retain(|v| v.name.to_lowercase() != name.to_lowercase());
        self.voices.len() < before
    }

    /// A deleted note takes the voiceprints of its speakers with it.
    pub fn forget_note(&mut self, note: &Path) {
        self.recent.retain(|n| !same_file(&n.note, note));
    }

    /// "Recognise voices" switched off: no print of an unnamed speaker stays; named voices stay until forgotten.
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

    /// After a speaker in a note was renamed, the voiceprint follows the new name.
    pub fn rename_recent(&mut self, note: &Path, from: &str, to: &str) {
        if let Some(n) = self.recent.iter_mut().find(|n| same_file(&n.note, note)) {
            if let Some(print) = n.speakers.remove(from) {
                n.speakers.insert(to.to_string(), print);
            }
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        let full = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().into_owned();
        if cfg!(windows) { full.to_lowercase() } else { full }
    };
    key(a) == key(b)
}

/// The question for the summary model when a note has numbered speakers. Send the labels, a blank line and
/// the start of the transcript (about 6,000 characters: that is where people say who they are); check the
/// answer with `suggested_names`.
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

/// Label -> name from the summary model's answer to `names_prompt` (a JSON object, maybe wrapped in text).
/// The model can be wrong, so these are suggestions the user takes or dismisses. Kept are only labels that
/// were asked about, names that really occur in `transcript`, and names given to one label only.
pub fn suggested_names(answer: &str, labels: &[String], transcript: &str) -> BTreeMap<String, String> {
    let (Some(open), Some(close)) = (answer.find('{'), answer.rfind('}')) else { return BTreeMap::new() };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(answer.get(open..=close).unwrap_or("")) else {
        return BTreeMap::new();
    };
    let found: BTreeMap<String, String> = map
        .into_iter()
        .filter(|(label, _)| labels.contains(label))
        .filter_map(|(label, value)| Some((label, person_name(value.as_str()?)?)))
        // A name that nobody said in the call is the model's guess, not something it heard.
        .filter(|(_, name)| vocabulary::has_word(transcript, name))
        .collect();
    // One name for two voices: the model mixed them up, so neither suggestion holds.
    found.iter().filter(|(_, name)| found.values().filter(|n| n.to_lowercase() == name.to_lowercase()).count() == 1).map(|(l, n)| (l.clone(), n.clone())).collect()
}

/// Words a model writes when it has no name; none of them is one.
const NOT_NAMES: &[&str] = &[
    "unknown", "unbekannt", "none", "null", "keiner", "niemand", "nobody", "me", "ich", "you", "du", "speaker", "sprecher", "participant",
    "participants", "teilnehmer", "teilnehmerin", "host", "moderator", "hallo", "hello", "hi", "hey", "servus", "moin", "danke", "thanks",
    "ja", "nein", "yes", "no", "okay", "ok", "alle", "everyone",
];

/// A model asked for people sometimes names who is speaking instead: "Firma Lindner", "the IT".
const NOT_PEOPLE: &[&str] = &[
    "firma", "company", "team", "abteilung", "department", "gmbh", "ag", "kg", "inc", "ltd", "llc", "kunde", "kundin", "customer", "client",
    "vertrieb", "sales", "support", "service", "marketing", "einkauf", "buchhaltung", "accounting", "lager", "office", "büro", "chef", "chefin",
    "boss", "manager", "leitung", "geschäftsführung", "kollege", "kollegin", "colleague", "admin", "technik",
];

/// A first name or a full name: letters, at most three words, capitalised, not a role or an acronym.
fn person_name(value: &str) -> Option<String> {
    let name = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_end_matches('.').to_string();
    let words: Vec<&str> = name.split(' ').collect();
    let shaped = words.len() <= 3
        && words.iter().all(|w| {
            w.chars().next().is_some_and(char::is_alphabetic) && w.chars().all(|c| c.is_alphabetic() || "'’.-".contains(c))
        });
    let lower = name.to_lowercase();
    let ok = (2..=40).contains(&name.chars().count())
        && shaped
        && name.chars().next().is_some_and(char::is_uppercase)
        && !NOT_NAMES.contains(&lower.as_str())
        && !is_numbered(&name)
        && !words.iter().any(|w| NOT_PEOPLE.contains(&w.to_lowercase().as_str()) || (w.chars().count() > 1 && !w.chars().any(char::is_lowercase)));
    ok.then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(start: f32, end: f32, speaker: i32) -> Turn {
        Turn { start, end, speaker }
    }

    #[test]
    fn voices_that_sound_alike_become_one() {
        let mut prints = BTreeMap::from([(0, normalize(&[1.0, 0.0])), (1, normalize(&[0.9, 0.3])), (2, normalize(&[0.0, 1.0]))]);
        let mut turns = [turn(0.0, 10.0, 0), turn(10.0, 12.0, 1), turn(12.0, 20.0, 2), turn(20.0, 25.0, 1)];
        join_alike(&mut turns, &mut prints, 0);
        assert_eq!(turns.map(|t| t.speaker), [0, 0, 2, 0], "0 and 1 sound alike, 2 does not");
        assert_eq!(prints.keys().copied().collect::<Vec<_>>(), [0, 2]);
        assert!(cosine(&prints[&0], &[1.0, 0.0]) > 0.9, "the joined print leans to the voice heard longer");
    }

    #[test]
    fn a_known_number_of_people_joins_the_parts_down_to_it() {
        // Two parts with two voices each, and the second person sounds different enough to stay apart by ear alone.
        let mut prints = BTreeMap::from([
            (0, normalize(&[1.0, 0.0, 0.0])),
            (1, normalize(&[0.0, 1.0, 0.0])),
            (1000, normalize(&[0.95, 0.1, 0.0])),
            (1001, normalize(&[0.0, 0.5, 1.0])),
        ]);
        let mut turns = [turn(0.0, 10.0, 0), turn(10.0, 20.0, 1), turn(300.0, 310.0, 1000), turn(310.0, 320.0, 1001)];
        join_alike(&mut turns, &mut prints, 2);
        assert_eq!(turns.map(|t| t.speaker), [0, 1, 0, 1]);
    }

    #[test]
    fn small_voices_without_a_long_turn_are_phantoms() {
        let print = || vec![1.0, 0.0];
        let mut prints = BTreeMap::from([(0, print()), (1, print()), (2, print()), (3, print()), (4, print())]);
        let mut turns = vec![turn(0.0, 30.0, 0), turn(30.0, 32.0, 1), turn(40.0, 60.0, 2), turn(60.0, 64.0, 3)];
        // Voices 0 and 2 are heard most. Voice 3 is small but once spoke 4 s; voice 1 (2 s) and voice 4 (five
        // snippets of a second) are under a tenth of the 61 s.
        turns.extend((0..5).map(|i| turn(70.0 + i as f32 * 2.0, 71.0 + i as f32 * 2.0, 4)));
        drop_phantoms(&mut prints, &turns, 0.0);
        assert_eq!(prints.keys().copied().collect::<Vec<_>>(), [0, 2, 3], "1 and 4 are small and never spoke 3 s at once");
        drop_phantoms(&mut prints, &turns, 10.0);
        assert_eq!(prints.keys().copied().collect::<Vec<_>>(), [0, 2], "3 was heard for 4 s in all");
    }

    #[test]
    fn voices_heard_only_in_snippets_join_a_sure_one() {
        let prints = BTreeMap::from([(0, vec![1.0, 0.0]), (1, vec![0.0, 1.0])]);
        let mut turns = [turn(0.0, 5.0, 0), turn(5.2, 5.8, 7), turn(10.0, 15.0, 1), turn(16.0, 16.5, 8), turn(1.0, 1.4, 9)];
        // Snippet 7 sounds like voice 1; 8 and 9 are too short to say, so time decides.
        let embed = |from: f32, _: f32| (from == 5.2).then(|| vec![0.1, 0.9]);
        fold_unsure(&mut turns, &prints, &embed);
        assert_eq!(turns.map(|t| t.speaker), [0, 1, 1, 1, 0]);
    }

    #[test]
    fn a_line_is_cut_where_the_voice_changes() {
        // Voice 0 until 4.0, a pause, voice 1 from 4.4 (pyannote reports it at 4.8, late).
        let turns = [turn(0.0, 4.0, 0), turn(4.8, 9.0, 1)];
        let r = runs(&turns, 0.5, 8.0);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].speaker, r[1].speaker), (0, 1));
        // The cut moved into the pause before the reported turn.
        assert!((r[0].end - 4.4).abs() < 0.1, "{r:?}");
        assert_eq!((r[0].start, r[1].end), (0.5, 8.0));
    }

    #[test]
    fn a_short_interjection_stays_with_its_neighbour() {
        // A half-second "ja" of voice 1 inside voice 0's sentence is no reason to cut.
        let turns = [turn(0.0, 3.0, 0), turn(3.0, 3.5, 1), turn(3.5, 7.0, 0)];
        let r = runs(&turns, 0.0, 7.0);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].speaker, 0);
        // A pause inside the line belongs to whoever spoke before it.
        assert_eq!(runs(&[turn(0.0, 1.0, 0)], 0.0, 5.0).len(), 1);
        // The line starts where no voice is: no cut at all.
        assert!(runs(&[turn(2.0, 5.0, 0)], 0.0, 5.0).is_empty());
    }

    #[test]
    fn a_line_goes_to_whoever_talks_most() {
        let turns = [turn(0.0, 2.0, 0), turn(2.0, 6.0, 1), turn(10.0, 12.0, 2)];
        assert_eq!(dominant(&turns, 1.0, 5.0), 1);
        // No turn covers it: the nearest one in time.
        assert_eq!(dominant(&turns, 8.5, 9.5), 2);
    }

    #[test]
    fn clusters_get_saved_names_or_numbers_in_speaking_order() {
        let prints = BTreeMap::from([(7, vec![1.0, 0.0]), (3, vec![0.0, 1.0])]);
        // Other tests switch the app language, so check the shape rather than the exact words.
        let names = name_clusters(&[7, 3], &prints, None, "Teilnehmer");
        assert!(names[&7].ends_with(" 1") && names[&3].ends_with(" 2") && is_numbered(&names[&7]));
        assert_eq!(name_clusters(&[3], &prints, None, "Teilnehmer")[&3], "Teilnehmer");

        let mut voices = VoiceLibrary::default();
        voices.remember("Mia", &[0.1, 0.9]);
        let names = name_clusters(&[7, 3], &prints, Some(&voices), "Teilnehmer");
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
            l.remember("mia", &[0.0, 2.0, 0.0]);
            l.keep_recent(note, HashMap::from([("Teilnehmer 2".to_string(), vec![0.0, 0.0, 1.0])]));
        })
        .unwrap();
        let library = VoiceLibrary::load_from(&file);
        assert_eq!(library.voices().len(), 1);
        assert_eq!(library.voices()[0].count, 2);
        // The average of both samples, normalised.
        assert!(library.find(&[1.0, 1.0, 0.0]).is_some_and(|(name, score)| name == "Mia" && score > 0.99));
        assert!(library.find(&[0.0, 0.0, 1.0]).is_none());
        assert_eq!(library.recent_voice(note, "Teilnehmer 2"), Some(&[0.0, 0.0, 1.0][..]));

        VoiceLibrary::update_at(&file, |l| {
            l.rename_recent(note, "Teilnehmer 2", "Tom");
            assert!(l.forget("MIA"));
        })
        .unwrap();
        let library = VoiceLibrary::load_from(&file);
        assert!(library.voices().is_empty());
        assert!(library.recent_voice(note, "Tom").is_some());
        VoiceLibrary::update_at(&file, |l| l.forget_note(Path::new("./notes/call.md"))).unwrap();
        assert!(VoiceLibrary::load_from(&file).recent_voice(note, "Tom").is_none());
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn suggested_names_must_be_people_who_were_heard() {
        let labels: Vec<String> = ["Teilnehmer 1", "Teilnehmer 2", "Teilnehmer 3"].map(String::from).to_vec();
        let transcript = "Teilnehmer 1: Hallo, hier ist Mia Schulz. Teilnehmer 2: Danke Mia, Jonas hier von der Firma Lindner.";
        let answer = r#"Sure: {"Teilnehmer 1": "Mia Schulz", "Teilnehmer 2": "Jonas", "Teilnehmer 3": "Firma Lindner", "Teilnehmer 9": "Eva"}"#;
        let names = suggested_names(answer, &labels, transcript);
        assert_eq!(names, BTreeMap::from([("Teilnehmer 1".into(), "Mia Schulz".into()), ("Teilnehmer 2".into(), "Jonas".into())]));
        // Not said in the call, or one name for two voices: no suggestion.
        assert!(suggested_names(r#"{"Teilnehmer 1": "Eva"}"#, &labels, transcript).is_empty());
        assert!(suggested_names(r#"{"Teilnehmer 1": "Mia", "Teilnehmer 2": "Mia"}"#, &labels, transcript).is_empty());
        assert!(suggested_names("no idea", &labels, transcript).is_empty());
        for bad in ["IT", "unbekannt", "Teilnehmer 2", "mia", "Anna Lena Maria Schulz"] {
            assert_eq!(person_name(bad), None, "{bad}");
        }
        assert!(is_numbered("Participant 12") && !is_numbered("Participants") && !is_numbered("Teilnehmer x"));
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
        let separated = separate(&samples, &lines, "Teilnehmer", &|piece| t.recognize(piece), None, 0);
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
        let one = separate(&samples, &lines, "Teilnehmer", &|piece| t.recognize(piece), None, 1);
        assert!(one.lines.iter().all(|(_, w)| w == "Teilnehmer"));
    }
}
