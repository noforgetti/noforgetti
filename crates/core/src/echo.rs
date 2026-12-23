//! Drops the others' words from my track. Played over speakers instead of a headset, a call reaches the
//! microphone too, so every sentence of the others is transcribed twice. Cancelling that sample by sample is
//! unreliable (the two devices run on separate clocks, the delay drifts over a long call). Two rougher checks are
//! not: how loud the microphone is while the others speak (`silence_speakers`), and in the text a line of mine whose
//! words the others' track has at the same moment (`remove_echo`). Their track is the clean copy, so mine goes.

use crate::transcribe::Segment;
use std::collections::{HashMap, HashSet};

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
    let kept: Vec<Segment> = me.into_iter().zip(echo).filter(|(_, e)| !e).map(|(line, _)| line).collect();
    if kept.len() < before {
        log::info!("echo filter removed {} of my line(s)", before - kept.len());
    }
    kept
}

/// Silences the stretches of my microphone in which it only hears the speakers: there its loudness follows the
/// others' track, a moment later and at a steady lower level. What is clearly louder than that is my own voice and
/// stays, also in the middle of their sentence. With a headset nothing follows, and nothing is touched. The text check
/// above still takes what slips through. Returns whether the speakers were heard for more than a few seconds.
pub fn silence_speakers(mic: &mut [f32], system: &[f32]) -> bool {
    let mut silenced = 0;
    let only = only_speakers(&levels(mic), &levels(system));
    for (frame, only) in mic.chunks_mut(FRAME).zip(only) {
        if only {
            frame.fill(0.0);
            silenced += 1;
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

/// The frames of my microphone that only hear the speakers, from the loudness curves of both tracks.
pub fn only_speakers(mine: &[f32], theirs: &[f32]) -> Vec<bool> {
    const PART: usize = 3000; // a minute: the two devices' clocks drift apart over a long call
    let mut only = vec![false; mine.len()];
    for from in (0..mine.len().min(theirs.len())).step_by(PART) {
        let to = (from + PART).min(mine.len());
        let Some((lag, gain)) = leak(&mine[from..to], theirs, from) else { continue };
        // What the speakers put into the microphone at each moment, with the room's short reverberation.
        let mut tail = 0.0f32;
        let expected: Vec<f32> = (from..to)
            .map(|i| {
                let around = (i as isize - lag - 3..=i as isize - lag + 3).filter_map(|j| theirs.get(usize::try_from(j).ok()?)).fold(0.0f32, |a, b| a.max(*b));
                tail = around.max(tail * 0.8);
                tail * gain
            })
            .collect();
        // Mine: above that. Half a second around it stays too, so that no word loses its quiet beginning or end. Rather a
        // rest of echo, which the text check takes, than a word of mine cut up.
        let loud: Vec<bool> = (from..to).map(|i| mine[i] > (expected[i - from] * 1.25).max(0.001)).collect();
        for i in from..to {
            let near = &loud[(i - from).saturating_sub(25)..(i - from + 26).min(loud.len())];
            // A few loud frames are a click, not a word.
            only[i] = expected[i - from] > 0.0005 && near.iter().filter(|l| **l).count() < 6;
        }
    }
    only
}

/// Whether the microphone hears the speakers in this part, and then how many frames later and how loud. `from` is where
/// the part starts in `theirs`. My own voice coming back from the others arrives in their track later than in mine, so
/// only the other order counts.
fn leak(mine: &[f32], theirs: &[f32], from: usize) -> Option<(isize, f32)> {
    let log = |x: f32| x.max(0.0003).ln();
    let their = |i: usize, lag: isize| theirs.get(usize::try_from((from + i) as isize - lag).ok()?).copied();
    // Around their speech, pauses between words included: while I talk alone, the two curves say nothing.
    let speaking = |i: usize| (-25..=25).step_by(5).any(|d| their(i, d).is_some_and(|t| t > 0.005));
    let around: Vec<usize> = (0..mine.len()).filter(|&i| speaking(i)).collect();
    // Follows: correlation of the two loudness curves there.
    let follows = |lag: isize| -> f32 {
        let pairs: Vec<(f32, f32)> = around.iter().filter_map(|&i| Some((log(mine[i]), log(their(i, lag)?)))).collect();
        let n = pairs.len().max(1) as f32;
        let (a, b) = pairs.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
        let (ab, aa, bb) = pairs.iter().fold((0.0, 0.0, 0.0), |(ab, aa, bb), (x, y)| (ab + (x - a) * (y - b), aa + (x - a).powi(2), bb + (y - b).powi(2)));
        if aa * bb > 0.0 { ab / (aa * bb).sqrt() } else { 0.0 }
    };
    let (lag, how) = (-5..=30).map(|lag| (lag, follows(lag))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    if how < 0.5 {
        return None;
    }
    // Their level in my microphone: the usual ratio while they speak, whatever I say in between.
    let mut ratios: Vec<f32> = (0..mine.len()).filter_map(|i| their(i, lag).filter(|t| *t > 0.005).map(|t| mine[i] / t)).collect();
    if ratios.len() < 100 {
        return None; // under two seconds of speech prove nothing
    }
    ratios.sort_by(f32::total_cmp);
    Some((lag, ratios[ratios.len() / 2]))
}

/// Whether `line` repeats what `others` (sorted by start) said around the same time. Also for live text.
pub fn is_echo(line: &Segment, others: &[&Segment]) -> bool {
    let wanted = words(&line.text);
    if wanted.is_empty() {
        return false;
    }
    // A bag rather than a set: three "ja" only cancel three "ja".
    let mut available: HashMap<String, usize> = HashMap::new();
    let mut pairs: HashSet<(String, String)> = HashSet::new();
    for other in others {
        if other.end + TOLERANCE < line.start {
            continue;
        }
        if other.start - BEFORE > line.end {
            break;
        }
        let said = words(&other.text);
        pairs.extend(said.windows(2).map(|w| (w[0].clone(), w[1].clone())));
        for word in said {
            *available.entry(word).or_default() += 1;
        }
    }
    // In half a minute of their talk every common word comes up, so the words of "yes, it is like that" are always
    // there. An echo has them in the same order: a word counts only beside a neighbour it has over there too.
    let beside = |i: usize| i + 1 < wanted.len() && pairs.contains(&(wanted[i].clone(), wanted[i + 1].clone()));
    let matched = (0..wanted.len())
        .filter(|&i| wanted.len() == 1 || beside(i) || i > 0 && beside(i - 1))
        .filter(|&i| available.get_mut(&wanted[i]).is_some_and(|n| *n > 0 && { *n -= 1; true }))
        .count();
    matched as f32 / wanted.len() as f32 >= SIMILARITY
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
        // They speak from 2 to 20 s, I answer from 25 to 35 s and also cut in from 12 to 14 s. The speakers reach the
        // microphone 80 ms later at a third of their level, in a room that is never quite silent.
        let theirs = voice(40, 2, 20, 0.5, 7);
        let (mine, cut_in, room) = (voice(40, 25, 35, 0.5, 11), voice(40, 12, 14, 0.8, 13), voice(40, 0, 40, 0.0006, 17));
        let clean: Vec<f32> = (0..theirs.len()).map(|i| mine[i] + cut_in[i] + room[i]).collect();
        let mut mic: Vec<f32> = (0..theirs.len()).map(|i| clean[i] + if i >= 1_280 { theirs[i - 1_280] / 3.0 } else { 0.0 }).collect();
        assert!(silence_speakers(&mut mic, &theirs));
        assert!(loudness(&mic, 3, 11) < 0.002 && loudness(&mic, 15, 20) < 0.002, "{} {}", loudness(&mic, 3, 11), loudness(&mic, 15, 20));
        assert!(loudness(&mic, 25, 35) > 0.99 * loudness(&clean, 25, 35), "my answer is whole");
        assert!(loudness(&mic, 12, 14) > 0.9 * loudness(&clean, 12, 14), "what I say in between too");
        // With a headset the microphone follows nobody: not a sample changes.
        let mut headset = clean.clone();
        assert!(!silence_speakers(&mut headset, &theirs));
        assert!(headset == clean);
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
