//! Drops the others' words from my track. Played over speakers instead of a headset, a call reaches the
//! microphone too, so every sentence of the others is transcribed twice. Cancelling that in the signal is
//! unreliable (the two devices run on separate clocks, the delay drifts over a long call), but in the text
//! the copy is obvious: a line of mine whose words the others' track has at the same moment is echo. Their
//! track is the clean copy, so mine is what goes.

use crate::transcribe::Segment;
use std::collections::HashMap;

/// How far apart the two tracks' lines may be and still be compared, in seconds.
const TOLERANCE: f32 = 2.5;

/// Share of a line's words that must also be in the others' lines around it.
const SIMILARITY: f32 = 0.6;

/// My lines without the echoes of `others`.
pub fn remove_echo(me: Vec<Segment>, others: &[Segment]) -> Vec<Segment> {
    let mut reference: Vec<&Segment> = others.iter().collect();
    reference.sort_by(|a, b| a.start.total_cmp(&b.start));
    let before = me.len();
    let kept: Vec<Segment> = me.into_iter().filter(|line| !is_echo(line, &reference)).collect();
    if kept.len() < before {
        log::info!("echo filter removed {} of my line(s)", before - kept.len());
    }
    kept
}

/// Whether `line` repeats what `others` (sorted by start) said around the same time. Also for live text.
pub fn is_echo(line: &Segment, others: &[&Segment]) -> bool {
    let wanted = words(&line.text);
    if wanted.is_empty() {
        return false;
    }
    // A bag rather than a set: three "ja" only cancel three "ja".
    let mut available: HashMap<String, usize> = HashMap::new();
    for other in others {
        if other.end + TOLERANCE < line.start {
            continue;
        }
        if other.start - TOLERANCE > line.end {
            break;
        }
        for word in words(&other.text) {
            *available.entry(word).or_default() += 1;
        }
    }
    let matched = wanted
        .iter()
        .filter(|w| available.get_mut(*w).is_some_and(|n| *n > 0 && { *n -= 1; true }))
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
        Segment { start, end: start + 3.0, text: text.into() }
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
        let kept: Vec<_> = remove_echo(me, &others).into_iter().map(|s| s.text).collect();
        assert_eq!(kept, ["Guten Morgen zusammen.", "Der Preis ist zu hoch.", "Ja, ja, ja, genau so."]);
    }

    #[test]
    fn far_apart_in_time_is_not_echo() {
        let others = [seg(100.0, "Danke für die Einladung")];
        assert_eq!(remove_echo(vec![seg(10.0, "Danke für die Einladung")], &others).len(), 1);
    }
}
