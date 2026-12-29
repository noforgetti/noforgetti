//! Drops the others' words from my track. Played over speakers instead of a headset, a call reaches the
//! microphone too, so every sentence of the others is transcribed twice. What the speakers put there is taken out of the
//! sound, and where nothing but a rest of it is left the microphone is silenced (`silence_speakers`). In the text a line
//! of mine goes whose words the others' track has at the same moment (`remove_echo`): theirs is the clean copy.

use crate::cancel::{Filter, between, find};
use crate::transcribe::Segment;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

/// How long after their line mine may start and still be its echo, in seconds.
const TOLERANCE: f32 = 2.5;

/// How much earlier than their line mine may end and still be its echo. The speakers cannot be heard before they play, so
/// this only covers how differently the voice detector cuts the two tracks. When they repeat what I said ("0171, yes"),
/// theirs is the copy and mine stays.
const BEFORE: f32 = 0.3;

/// Share of a line's words that must also be in the others' lines around it.
const SIMILARITY: f32 = 0.6;

/// Lines this short ("Ja.", "Okay.", "Tschüss.") are said by both sides all the time, so alone they prove nothing.
const SHORT: usize = 4;

/// So many words in a row are an answer, and no rest of an echo that was heard differently.
const AN_ANSWER: usize = 3;

/// My lines without the echoes of `others`. Only in a call without a headset: `speakers` says that the microphone heard
/// them, or a longer line of mine came back from there. With a headset my own short answers stay even when the others
/// just said the same word.
pub fn remove_echo(me: Vec<Segment>, others: &[Segment], speakers: bool) -> Vec<Segment> {
    let mut reference: Vec<&Segment> = others.iter().collect();
    reference.sort_by(|a, b| a.start.total_cmp(&b.start));
    let before = me.len();
    let echo: Vec<bool> = me.iter().map(|line| is_echo(line, &reference)).collect();
    if !speakers && !me.iter().zip(&echo).any(|(line, &e)| e && words(&line.text).len() >= SHORT) {
        return me;
    }
    let kept: Vec<Segment> = me
        .into_iter()
        .zip(echo)
        .flat_map(|(line, echo)| {
            let whole = line.words.len();
            let mut parts = my_part(line, &reference);
            // Mostly theirs, and still my answer may stand at its end.
            if echo {
                parts.retain(|part| part.words.len() < whole && part.words.len() >= AN_ANSWER && 3 * in_their_words(part, &reference) < part.words.len());
            }
            parts
        })
        .collect();
    if kept.len() < before {
        log::info!("echo filter removed {} of my line(s)", before - kept.len());
    }
    kept
}

/// A line of mine without the others' words in it: talking right after them, or into their sentence, puts both into one
/// line. Several words in a row that they said at that very moment are theirs. Needs the time of every word.
fn my_part(line: Segment, others: &[&Segment]) -> Vec<Segment> {
    let timed = |line: &Segment| -> Vec<(String, f32)> {
        let words = line.text.split_whitespace().map(|w| w.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect());
        if has_times(line) { words.zip(line.words.iter().copied()).collect() } else { Vec::new() }
    };
    let mine = timed(&line);
    let theirs: Vec<(String, f32)> = others.iter().filter(|o| o.end + 1.0 > line.start && o.start - BEFORE < line.end).flat_map(|o| timed(o)).collect();
    let same = |a: &(String, f32), b: &(String, f32)| a.0 == b.0 && at_once(a.1, b.1);
    let mut echo = vec![false; mine.len()];
    for i in 0..mine.len() {
        let run = (0..theirs.len()).map(|j| mine[i..].iter().zip(&theirs[j..]).take_while(|(a, b)| same(a, b)).count()).max().unwrap_or(0);
        if run >= SHORT {
            echo[i..i + run].fill(true);
        }
    }
    if !echo.contains(&true) {
        return vec![line];
    }
    let text: Vec<&str> = line.text.split_whitespace().collect();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < echo.len() {
        let to = (i..echo.len()).find(|&k| echo[k] != echo[i]).unwrap_or(echo.len());
        if !echo[i] {
            let start = if i == 0 { line.start } else { line.words[i] };
            let end = line.words.get(to).copied().unwrap_or(line.end).max(start);
            parts.push(Segment { start, end, text: text[i..to].join(" "), words: line.words[i..to].to_vec() });
        }
        i = to;
    }
    parts
}

/// Takes the speakers out of my microphone, minute by minute, wherever it hears the others' track. What I say
/// in the middle of their sentence stays, also when I am quieter than they are. Where only a rest of them is left, it is
/// silenced. With a headset nothing follows, and nothing is touched. The text check above still takes what slips through.
/// Returns whether the speakers were heard for more than a few seconds. Takes minutes for a call of hours: `progress` gets
/// 0..=1, and setting `cancel` ends it where it is.
pub fn silence_speakers(mic: &mut [f32], system: &[f32], progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> bool {
    /// The filter starts this many frames before the delay found: the loudest moment is not the first.
    const EARLY: usize = 3;
    let (mine, theirs) = (levels(mic), levels(system));
    // The delay in samples and what is known of the way; the last delay in frames; and how fast it wanders, which stays the
    // same all call.
    let mut filter: Option<(f64, Filter)> = None;
    let mut last = None;
    let mut wander = 0.0;
    let mut silenced = 0;
    let frames = mine.len().min(theirs.len());
    for from in (0..frames).step_by(PART) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        progress(from as f32 / frames as f32);
        let to = (from + PART).min(mine.len());
        let end = (to * FRAME).min(mic.len());
        let heard = &mut mic[from * FRAME..end];
        let sound = find(heard, system, from * FRAME, earliest(last) * FRAME as isize..LATEST * FRAME as isize);
        // A microphone that changes the sound itself still follows in loudness.
        let loudness = || Some((leak(&mine[from..to], &theirs, from, last)?.0 as f64 * FRAME as f64, wander));
        let Some((place, slope)) = sound.or_else(loudness) else {
            filter = None;
            continue;
        };
        (last, wander) = (Some((place / FRAME as f64) as isize), slope);
        let played = |delay: f64| -> Vec<f32> { (0..heard.len()).map(|i| between(system, (from * FRAME + i) as f64 - delay - slope * i as f64)).collect() };
        let start = place - (EARLY * FRAME) as f64;
        let (delay, filter) = match &mut filter {
            Some(known) if (start - known.0).abs() <= (2 * FRAME) as f64 => known,
            // The first time, or the delay has jumped: it learns this minute once before it counts.
            other => {
                let known = other.insert((start, Filter::new()));
                known.1.run(heard, &played(start));
                known
            }
        };
        let echo = filter.run(heard, &played(*delay));
        *delay += slope * heard.len() as f64;
        let left: Vec<f32> = heard.iter().zip(&echo).map(|(h, e)| h - e).collect();
        let (left_levels, echo_levels) = (levels(&left), levels(&echo));
        // The echo around each moment, and how much of it stays where I say nothing: the lowest fifth, for I may talk through
        // most of a minute.
        let around: Vec<f32> = (0..echo_levels.len()).map(|i| echo_levels[i.saturating_sub(5)..(i + 3).min(echo_levels.len())].iter().fold(0.0, |a, b| b.max(a))).collect();
        let mut rest: Vec<f32> = (0..echo_levels.len()).filter(|&i| echo_levels[i] > 0.002).map(|i| left_levels[i] / echo_levels[i]).collect();
        rest.sort_by(f32::total_cmp);
        // Mine is clearly louder than that. Where the filter does little, as with a microphone that changes the sound itself,
        // much stays, and only what is louder than all of it counts.
        let rest = rest.get(rest.len() / 5).map_or(1.0, |r| (r * 2.5).max(0.25));
        // Echo that my loudness does not follow is far quieter than my voice: taken out it is, but nothing falls silent.
        let audible = leak(&mine[from..to], &theirs, from, last).is_some();
        let loud: Vec<bool> = (0..around.len()).map(|i| left_levels[i] > (around[i] * rest).max(0.001)).collect();
        for (i, frame) in heard.chunks_mut(FRAME).enumerate() {
            // My words without an echo stay as they are, sample by sample: they may have been transcribed already.
            if around[i] < 0.0005 {
                continue;
            }
            if audible && mostly_quiet(&loud, i) {
                frame.fill(0.0);
                silenced += 1;
            } else {
                frame.copy_from_slice(&left[i * FRAME..][..frame.len()]);
            }
        }
    }
    if silenced > 0 {
        log::info!("the speakers were heard in the microphone: {} s silenced there", silenced / 50);
    }
    silenced > 5 * 50
}

/// Samples per step of the loudness curves: 20 ms at 16 kHz.
pub const FRAME: usize = 320;

/// The loudness of each `FRAME` of a track.
pub fn levels(track: &[f32]) -> Vec<f32> {
    track.chunks(FRAME).map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt()).collect()
}

/// Frames looked at together, a minute: the two devices' clocks drift apart over a long call.
const PART: usize = 3000;

/// Whether nobody speaks around a frame. Half a second counts, so that no word loses its quiet beginning or end. Rather a
/// rest of echo, which the text check takes, than a word of mine cut up. A few loud frames are a click, not a word.
fn mostly_quiet(loud: &[bool], frame: usize) -> bool {
    loud[frame.saturating_sub(25)..(frame + 26).min(loud.len())].iter().filter(|l| **l).count() < 6
}

/// The frames of my microphone that only hear the speakers, from the loudness curves of both tracks alone: enough to
/// play a call back and to choose what to transcribe while it runs. What is clearly louder than their steady level there
/// is my own voice.
pub fn only_speakers(mine: &[f32], theirs: &[f32]) -> Vec<bool> {
    let mut only = vec![false; mine.len()];
    for (from, found) in leaks(mine, theirs) {
        let to = (from + PART).min(mine.len());
        let Some((lag, gain)) = found else { continue };
        // What the speakers put into the microphone at each moment, with the room's short reverberation.
        let mut tail = 0.0f32;
        let expected: Vec<f32> = (from..to)
            .map(|i| {
                let around = (i as isize - lag - 3..=i as isize - lag + 3).filter_map(|j| theirs.get(usize::try_from(j).ok()?)).fold(0.0f32, |a, b| a.max(*b));
                tail = around.max(tail * 0.8);
                tail * gain
            })
            .collect();
        let loud: Vec<bool> = (from..to).map(|i| mine[i] > (expected[i - from] * 1.25).max(0.001)).collect();
        for i in from..to {
            only[i] = expected[i - from] > 0.0005 && mostly_quiet(&loud, i - from);
        }
    }
    only
}

/// `leak` minute by minute, each with the frame it starts at. Where the delay has wandered is remembered over minutes in
/// which the others say nothing or I am muted.
fn leaks(mine: &[f32], theirs: &[f32]) -> Vec<(usize, Option<(isize, f32)>)> {
    let mut last = None;
    let parts = (0..mine.len().min(theirs.len())).step_by(PART);
    parts
        .map(|from| {
            let found = leak(&mine[from..(from + PART).min(mine.len())], theirs, from, last);
            last = found.map(|(lag, _)| lag).or(last);
            (from, found)
        })
        .collect()
}

/// The longest delay the speakers' echo may have, in frames.
const LATEST: isize = 30;

/// The shortest one: a little less than none, and less still once the delay of the minute `before` has wandered there.
fn earliest(before: Option<isize>) -> isize {
    before.map_or(-5, |lag| (lag - 3).clamp(-25, -5))
}

/// Whether the microphone hears the speakers in this part, and then how many frames later and how loud. `from` is where
/// the part starts in `theirs`. My own voice coming back from the others arrives in their track later than in mine, so
/// only the other order counts, unless the delay of the minute `before` has wandered there: the clocks of two devices
/// differ, and the tracks are only brought together once they are a few tenths of a second apart.
fn leak(mine: &[f32], theirs: &[f32], from: usize, before: Option<isize>) -> Option<(isize, f32)> {
    let log = |x: f32| x.max(0.0003).ln();
    let their = |i: usize, lag: isize| theirs.get(usize::try_from((from + i) as isize - lag).ok()?).copied();
    // Around their speech, pauses between words included: while I talk alone, the two curves say nothing.
    let speaking = |i: usize| (-25..=25).step_by(5).any(|d| their(i, d).is_some_and(|t| t > 0.005));
    // Muted in the call the microphone is empty, and that says nothing either.
    let around: Vec<usize> = (0..mine.len()).filter(|&i| mine[i] > 0.0 && speaking(i)).collect();
    // Follows: correlation of the two loudness curves there.
    let follows = |lag: isize| -> f32 {
        let pairs: Vec<(f32, f32)> = around.iter().filter_map(|&i| Some((log(mine[i]), log(their(i, lag)?)))).collect();
        let n = pairs.len().max(1) as f32;
        let (a, b) = pairs.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
        let (ab, aa, bb) = pairs.iter().fold((0.0, 0.0, 0.0), |(ab, aa, bb), (x, y)| (ab + (x - a) * (y - b), aa + (x - a).powi(2), bb + (y - b).powi(2)));
        if aa * bb > 0.0 { ab / (aa * bb).sqrt() } else { 0.0 }
    };
    let (lag, how) = (earliest(before)..=LATEST).map(|lag| (lag, follows(lag))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    if how < 0.5 {
        return None;
    }
    // Their level in my microphone: the usual ratio while they speak, whatever I say in between.
    let mut ratios: Vec<f32> = around.iter().copied().filter_map(|i| their(i, lag).filter(|t| *t > 0.005).map(|t| mine[i] / t)).collect();
    if ratios.len() < 100 {
        return None; // under two seconds of speech prove nothing
    }
    ratios.sort_by(f32::total_cmp);
    Some((lag, ratios[ratios.len() / 2]))
}

/// Whether a word of mine at `mine` can be theirs from `theirs`: the speakers are heard a moment after they play. Who
/// reads a number or a date back needs longer than that, and my own voice coming back from them is later in their track.
fn at_once(mine: f32, theirs: f32) -> bool {
    (-BEFORE..1.0).contains(&(mine - theirs))
}

/// How many words of a line they say around it too, in whatever order: what is left of an echo that was heard differently.
fn in_their_words(line: &Segment, others: &[&Segment]) -> usize {
    let near = others.iter().filter(|o| o.end + TOLERANCE > line.start && o.start - TOLERANCE < line.end);
    let theirs: HashSet<String> = near.flat_map(|o| words(&o.text)).collect();
    words(&line.text).iter().filter(|word| theirs.contains(*word)).count()
}

/// Whether the time of every word is known.
fn has_times(line: &Segment) -> bool {
    !line.words.is_empty() && line.text.split_whitespace().count() == line.words.len()
}

/// Whether `line` is what `others` (sorted by start) said at the same time: word by word where the times are known,
/// otherwise around the line.
fn is_echo(line: &Segment, others: &[&Segment]) -> bool {
    let wanted = timed_words(line);
    if wanted.is_empty() {
        return false;
    }
    // A bag rather than a set: three "ja" only cancel three "ja".
    let mut available: HashMap<String, Vec<Option<f32>>> = HashMap::new();
    let mut pairs: HashSet<(String, String)> = HashSet::new();
    for other in others {
        if other.end + TOLERANCE < line.start {
            continue;
        }
        if other.start - BEFORE > line.end {
            break;
        }
        let said = timed_words(other);
        pairs.extend(said.windows(2).map(|w| (w[0].0.clone(), w[1].0.clone())));
        for (word, time) in said {
            available.entry(word).or_default().push(time);
        }
    }
    // In half a minute of their talk every common word comes up, so the words of "yes, it is like that" are always
    // there. An echo has them in the same order: a word counts only beside a neighbour it has over there too.
    let beside = |i: usize| i + 1 < wanted.len() && pairs.contains(&(wanted[i].0.clone(), wanted[i + 1].0.clone()));
    let fits = |mine: Option<f32>, theirs: Option<f32>| mine.zip(theirs).is_none_or(|(mine, theirs)| at_once(mine, theirs));
    let matched = (0..wanted.len())
        .filter(|&i| wanted.len() == 1 || beside(i) || i > 0 && beside(i - 1))
        .filter(|&i| {
            let Some(times) = available.get_mut(&wanted[i].0) else { return false };
            times.iter().position(|&time| fits(wanted[i].1, time)).map(|k| times.swap_remove(k)).is_some()
        })
        .count();
    matched as f32 / wanted.len() as f32 >= SIMILARITY
}

/// The words of a line, each with its time where it is known.
fn timed_words(line: &Segment) -> Vec<(String, Option<f32>)> {
    let timed = has_times(line);
    let split = line.text.split_whitespace().enumerate();
    split.flat_map(|(i, w)| words(w).into_iter().map(move |word| (word, i))).map(|(word, i)| (word, timed.then(|| line.words[i]))).collect()
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f32, text: &str) -> Segment {
        Segment { start, end: start + 3.0, text: text.into(), ..Default::default() }
    }

    #[test]
    fn drops_my_copy_of_their_words_and_keeps_mine() {
        let others = [seg(10.0, "Der Preis liegt bei neunundfünfzig Euro pro Person."), seg(30.0, "Ja, ja.")];
        let me = vec![
            seg(0.0, "Guten Morgen zusammen."),
            seg(11.0, "der Preis liegt bei 59 Euro pro Person"), // echo, one word heard differently
            seg(20.0, "Der Preis ist zu hoch."),                 // my own answer, a few shared words
            seg(30.5, "Ja, ja, ja, genau so."),                  // only two of my three "ja" are theirs
        ];
        let kept: Vec<_> = remove_echo(me, &others, false).into_iter().map(|s| s.text).collect();
        assert_eq!(kept, ["Guten Morgen zusammen.", "Der Preis ist zu hoch.", "Ja, ja, ja, genau so."]);
    }

    #[test]
    fn their_words_leave_a_line_that_holds_mine_too() {
        let timed = |start: f32, text: &str| {
            let words: Vec<f32> = (0..text.split_whitespace().count()).map(|i| start + 0.3 * i as f32).collect();
            Segment { start, end: start + 0.3 * words.len() as f32, text: text.into(), words }
        };
        let others = [timed(10.0, "Wir liefern dann am Montag nach Kiel.")];
        let left = |me: Segment| remove_echo(vec![me], &others, true).into_iter().map(|s| (s.text, (s.start * 10.0).round() as i32)).collect::<Vec<_>>();
        // The speakers and I in one line, they first.
        let both = timed(10.1, "wir liefern dann am Montag nach Kiel. Nein, erst Freitag geht es bei uns.");
        assert_eq!(left(both), [("Nein, erst Freitag geht es bei uns.".into(), 122)]);
        // Their long sentence and my short answer.
        let long = [timed(10.0, "Wir liefern dann am Montag nach Kiel passt das für euch?")];
        let mine = timed(10.1, "Wir liefern dann am Montag nach Kiel passt das für euch? Nein, erst Freitag.");
        assert_eq!(remove_echo(vec![mine], &long, true).into_iter().map(|s| s.text).collect::<Vec<_>>(), ["Nein, erst Freitag."]);
        // All theirs, with two words heard differently.
        assert!(remove_echo(vec![timed(10.1, "Wir liefern dann am Montag nach Köln passt was für euch?")], &long, true).is_empty());
        // Repeating their words afterwards is mine.
        let later = timed(12.4, "Also ihr liefert dann am Montag nach Kiel, das passt für uns alle sehr gut.");
        assert_eq!(left(later.clone()), [(later.text, 124)]);
    }

    #[test]
    fn what_i_read_back_and_my_voice_coming_back_stay_mine() {
        let timed = |start: f32, text: &str| {
            let words: Vec<f32> = (0..text.split_whitespace().count()).map(|i| start + 0.3 * i as f32).collect();
            Segment { start, end: start + 0.3 * words.len() as f32, text: text.into(), words }
        };
        let left = |me: Vec<Segment>, others: &[Segment], speakers: bool| remove_echo(me, others, speakers).len();
        // They name the date, I read it back at once; later we both say "Ja.".
        let others = [timed(10.0, "Also Dienstag um 14 Uhr im Büro."), timed(39.0, "Ja.")];
        let me = vec![timed(12.4, "Dienstag um 14 Uhr im Büro, passt."), timed(40.2, "Ja.")];
        assert_eq!(left(me.clone(), &others, false), 2);
        assert_eq!(left(me, &others, true), 2);
        // My own sentence comes back from their side 0.6 s later.
        let back = [timed(10.6, "Wir liefern dann am Montag nach Kiel.")];
        assert_eq!(left(vec![timed(10.0, "Wir liefern dann am Montag nach Kiel.")], &back, false), 1);
        // The same sentence out of my speakers is theirs.
        assert_eq!(left(vec![timed(10.75, "wir liefern dann Montag nach Kiel.")], &back, false), 0);
    }

    /// Speech-like noise: syllables of changing loudness, silent outside `from..to` (seconds).
    fn voice(seconds: usize, from: usize, to: usize, level: f32, seed: u32) -> Vec<f32> {
        let mut x = seed;
        let mut noise = move || { x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (x >> 16) as f32 / 32_768.0 - 1.0 };
        let mut loud = 0.0;
        (0..seconds * 16_000)
            .map(|i| {
                if i % 2_400 == 0 { loud = noise().abs() * level; }
                if (from * 16_000..to * 16_000).contains(&i) { noise() * loud } else { 0.0 }
            })
            .collect()
    }

    fn loudness(x: &[f32], from: usize, to: usize) -> f32 {
        let part = &x[from * 16_000..to * 16_000];
        (part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32).sqrt()
    }

    #[test]
    fn speakers_in_the_microphone_go_and_my_voice_stays() {
        // They speak from 1 to 11 s, I answer from 13 to 17 s and also cut in from 6 to 8 s, only half as loud as they are
        // there. The speakers reach the microphone 80 ms later at a third of their level, in a room never quite silent.
        let theirs = voice(18, 1, 11, 0.5, 7);
        let (mine, cut_in, room) = (voice(18, 13, 17, 0.5, 11), voice(18, 6, 8, 0.09, 13), voice(18, 0, 18, 0.0006, 17));
        let clean: Vec<f32> = (0..theirs.len()).map(|i| mine[i] + cut_in[i] + room[i]).collect();
        let mut mic: Vec<f32> = (0..theirs.len()).map(|i| clean[i] + if i >= 1_280 { theirs[i - 1_280] / 3.0 } else { 0.0 }).collect();
        let silence = |mic: &mut [f32]| silence_speakers(mic, &theirs, &mut |_| {}, &AtomicBool::new(false));
        assert!(silence(&mut mic));
        assert!(loudness(&mic, 1, 5) < 0.002 && loudness(&mic, 9, 11) < 0.002, "{} {}", loudness(&mic, 1, 5), loudness(&mic, 9, 11));
        assert!(mic[13 * 16_000..17 * 16_000] == clean[13 * 16_000..17 * 16_000], "my answer is untouched");
        // What is wrong with my words in between is well below them. Noise is harder than speech, which leaves gaps to learn in.
        let wrong: Vec<f32> = mic.iter().zip(&clean).map(|(m, c)| m - c).collect();
        assert!(loudness(&wrong, 6, 8) < 0.45 * loudness(&clean, 6, 8), "{} {}", loudness(&wrong, 6, 8), loudness(&clean, 6, 8));
        // With a headset the microphone follows nobody: not a sample changes.
        let mut headset = clean.clone();
        assert!(!silence(&mut headset));
        assert!(headset == clean);
    }

    #[test]
    fn a_long_call_says_how_far_it_is_and_can_be_stopped() {
        let theirs = voice(200, 0, 200, 0.5, 7);
        let mic: Vec<f32> = theirs.iter().map(|s| s / 3.0).collect();
        let (mut seen, cancel) = (Vec::new(), AtomicBool::new(false));
        silence_speakers(&mut mic.clone(), &theirs, &mut |p| seen.push(p), &cancel);
        assert_eq!(seen.iter().map(|p| (p * 10.0).round() as i32).collect::<Vec<_>>(), [0, 3, 6, 9]);
        // Stopped after the first minute: the rest was not touched.
        let mut stopped = mic.clone();
        silence_speakers(&mut stopped, &theirs, &mut |_| cancel.store(true, Ordering::Relaxed), &cancel);
        assert!(stopped[61 * 16_000..] == mic[61 * 16_000..] && stopped[..60 * 16_000] != mic[..60 * 16_000]);
    }

    #[test]
    fn a_microphone_whose_clock_is_slow_is_followed_over_a_quiet_minute() {
        // The echo comes 60 ms earlier each minute, and in the third nobody speaks.
        let theirs = levels(&[voice(120, 0, 120, 0.5, 7), voice(60, 0, 0, 0.0, 7), voice(60, 0, 60, 0.5, 9)].concat());
        let heard = |i: usize| theirs.get(i + [5, 8, 8, 11][i / PART]).map_or(0.0005, |t| t / 3.0 + 0.0005);
        let mine: Vec<f32> = (0..theirs.len()).map(heard).collect();
        let lags: Vec<_> = leaks(&mine, &theirs).into_iter().map(|(_, found)| found.map(|(lag, _)| lag)).collect();
        assert_eq!(lags, [Some(-5), Some(-8), None, Some(-11)]);
    }

    #[test]
    fn with_a_headset_my_short_answers_stay() {
        // They say "Okay, bis morgen.", I answer "Okay." a second later: no longer line of mine came back, so the
        // microphone does not hear the speakers and my answer is mine.
        let others = [seg(10.0, "Okay, bis morgen."), seg(20.0, "Tschüss.")];
        let me = vec![seg(5.0, "Dann machen wir das so."), seg(11.0, "Okay."), seg(21.0, "Tschüss.")];
        assert_eq!(remove_echo(me.clone(), &others, false).len(), 3);
        // The microphone did hear the speakers: then the short ones are theirs.
        assert_eq!(remove_echo(me, &others, true).len(), 1);
    }

    #[test]
    fn what_they_repeat_after_me_stays_mine() {
        // I say the number, they read it back: theirs is the copy, and my later "Okay." stays too.
        let others = [seg(13.6, "Also die Nummer ist null eins sieben eins."), seg(20.0, "Okay, danke.")];
        let me = vec![seg(10.0, "Die Nummer ist null eins sieben eins."), seg(20.5, "Okay.")];
        assert_eq!(remove_echo(me, &others, false).len(), 2);
    }

    #[test]
    fn common_words_in_another_order_are_no_echo() {
        let long = "Ich glaube das ist so ja und dann haben wir auch noch die Sache mit dem Vertrag und da ist es ja nicht so einfach";
        let others = [Segment { start: 10.0, end: 25.0, text: long.into(), ..Default::default() }];
        let mine = |text: &str| vec![Segment { start: 15.0, end: 17.0, text: text.into(), ..Default::default() }];
        assert_eq!(remove_echo(mine("Ja, das haben wir auch so."), &others, true).len(), 1);
        assert!(remove_echo(mine("noch die Sache mit dem Vertrag"), &others, true).is_empty());
    }

    #[test]
    fn far_apart_in_time_is_not_echo() {
        let others = [seg(100.0, "Danke für die Einladung")];
        assert_eq!(remove_echo(vec![seg(10.0, "Danke für die Einladung")], &others, true).len(), 1);
    }
}
