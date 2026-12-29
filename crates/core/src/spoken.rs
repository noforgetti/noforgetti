//! When each word was said. Kept beside a conversation's audio for as long as that is there, so that the note plays from
//! any word and shows the one being heard. A file from somewhere else keeps its folder clean: its times lie in the data
//! folder.

use crate::transcribe::Line;
use crate::{paths, retention};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE: &str = "words.json";
/// Seconds a letter takes on average, for words nobody knows the time of.
const LETTER: f64 = 0.065;

/// A turn of the transcript as it was written, with the second each of its words begins.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub text: String,
    pub words: Vec<f32>,
}

/// Where the times for `audio` lie.
fn file_for(audio: &Path, recordings: &Path, data: &Path) -> PathBuf {
    if retention::inside(audio, recordings) {
        return audio.with_file_name(FILE);
    }
    elsewhere(audio, data)
}

/// The place in the data folder for the times of a file from somewhere else.
fn elsewhere(audio: &Path, data: &Path) -> PathBuf {
    let name = audio.to_string_lossy().bytes().fold(14695981039346656037u64, |h, b| (h ^ u64::from(b)).wrapping_mul(1099511628211));
    data.join("words").join(format!("{name:x}.json"))
}

fn place(audio: &Path) -> PathBuf {
    file_for(audio, &paths::recordings_dir(), &paths::data_dir())
}

/// The turns of a transcript, to the hundredth of a second.
pub fn turns(lines: &[Line]) -> Vec<Turn> {
    lines.iter().map(|l| Turn { text: l.text.clone(), words: l.words.iter().map(|t| (t * 100.0).round() / 100.0).collect() }).collect()
}

/// Keeps the times of a transcript beside its audio. Without them the note only plays less exactly, so a failure is no
/// more than a line in the log.
pub fn keep(audio: &Path, lines: &[Line]) {
    let turns = turns(lines);
    let file = place(audio);
    let write = || -> anyhow::Result<()> {
        std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
        Ok(std::fs::write(&file, serde_json::to_vec(&turns)?)?)
    };
    if let Err(e) = write() {
        log::warn!("the times of the words were not kept: {e:#}");
    }
}

/// The turns as they were written, or none.
pub fn load(audio: &Path) -> Vec<Turn> {
    std::fs::read(place(audio)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Forgets the times of a file from somewhere else, once its note is gone. Those of a recording go with its folder.
pub fn forget(audio: &Path) {
    if !retention::inside(audio, &paths::recordings_dir()) {
        let _ = std::fs::remove_file(place(audio));
    }
}

/// Forgets the times of files no note names any more: a note may be deleted without the app, and the times hold its whole
/// text. `named`: the audio of every note there is. The times of a note being written right now are younger than a day.
pub fn sweep(named: &[PathBuf]) -> usize {
    sweep_in(&paths::data_dir(), named, std::time::SystemTime::now())
}

fn sweep_in(data: &Path, named: &[PathBuf], now: std::time::SystemTime) -> usize {
    let known: std::collections::HashSet<PathBuf> = named.iter().map(|audio| elsewhere(audio, data)).collect();
    let files = std::fs::read_dir(data.join("words")).into_iter().flatten().flatten().map(|f| f.path());
    let old = |file: &Path| std::fs::metadata(file).and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age.as_secs() > 86_400));
    files.filter(|file| !known.contains(file) && old(file) && std::fs::remove_file(file).is_ok()).count()
}

/// Seconds it takes to say a word, about.
pub fn length(word: &str) -> f64 {
    (word.chars().count() as f64 * LETTER).max(0.2)
}

/// The second each word begins when `text` was said from `from` to `until`: spread by the length of the words.
pub fn spread(text: &str, from: f64, until: f64) -> Vec<f64> {
    let all = text.chars().count().max(1) as f64;
    let mut before = 0;
    text.split_whitespace()
        .map(|word| {
            let at = from + (until - from) * f64::from(before) / all;
            before += word.chars().count() as u32 + 1;
            at
        })
        .collect()
}

/// The second each word of `text` begins: a turn of the note as it reads now, which starts at `from` and is over by
/// `until`. `heard` are the turns as they were written. Words the user put in since lie between their neighbours.
pub fn times(text: &str, from: f64, until: f64, heard: &[Turn]) -> Vec<f64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let bare = |word: &str| word.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let now: Vec<String> = words.iter().map(|w| bare(w)).collect();
    // The note writes whole seconds. A turn may have grown by what was joined to it.
    let known: Vec<(String, f64)> = heard
        .iter()
        .filter(|turn| turn.words.last().is_some_and(|last| f64::from(*last) >= from) && f64::from(turn.words[0]) <= until + 60.0)
        .flat_map(|turn| turn.text.split_whitespace().zip(&turn.words))
        .map(|(word, at)| (bare(word), f64::from(*at)))
        .filter(|(_, at)| *at >= from)
        .take(now.len() * 2 + 60)
        .collect();
    // The longest run of words both have in common, in order.
    let (n, m) = (now.len(), known.len());
    let mut common = vec![0u16; (n + 1) * (m + 1)];
    let cell = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            common[cell(i, j)] = if now[i] == known[j].0 { common[cell(i + 1, j + 1)] + 1 } else { common[cell(i + 1, j)].max(common[cell(i, j + 1)]) };
        }
    }
    let mut out: Vec<Option<f64>> = vec![None; n];
    let (mut i, mut j, mut last) = (0, 0, from);
    while i < n && j < m {
        if now[i] == known[j].0 {
            if known[j].1 >= last {
                last = known[j].1;
                out[i] = Some(last);
            }
            (i, j) = (i + 1, j + 1);
        } else if common[cell(i + 1, j)] >= common[cell(i, j + 1)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    // What lies between two known words, before the first and after the last.
    let mut i = 0;
    while i < n {
        if out[i].is_some() {
            i += 1;
            continue;
        }
        let end = (i..n).find(|&k| out[k].is_some()).unwrap_or(n);
        let first = i.saturating_sub(1);
        let gap = words[first..end].join(" ");
        let start = out[first].unwrap_or(from);
        let stop = if end < n { out[end].unwrap_or(until) } else { (start + gap.chars().count() as f64 * LETTER).min(until.max(start)) };
        let spread = spread(&gap, start, stop);
        for k in i..end {
            out[k] = Some(spread[k - first]);
        }
        i = end;
    }
    out.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(text: &str, words: &[f32]) -> Turn {
        Turn { text: text.into(), words: words.to_vec() }
    }

    #[test]
    fn words_keep_their_times_when_the_user_corrects_the_text() {
        let heard = [turn("Guten Morgen Mia.", &[3.2, 3.6, 4.1]), turn("Hallo zusammen, das Budget steht.", &[5.1, 5.6, 6.4, 6.6, 7.2])];
        assert_eq!(times("Guten Morgen Mia.", 3.0, 5.0, &heard), [3.2f32, 3.6, 4.1].map(f64::from));
        // One word corrected, one put in: they lie between their neighbours, the rest stays exact.
        let now = times("Hallo zusammen, unser neues Budget steht!", 5.0, 9.0, &heard);
        assert!(now.is_sorted() && now.len() == 6, "{now:?}");
        assert!((now[4] - 6.6).abs() < 0.01 && (now[5] - 7.2).abs() < 0.01 && now[2] > 5.6 && now[3] < 6.6, "{now:?}");
        // The second half of a turn that was cut in two.
        assert!((times("das Budget steht.", 6.0, 9.0, &heard)[1] - 6.6).abs() < 0.01);
    }

    #[test]
    fn without_known_times_the_words_are_spread() {
        let now = times("eins zwei drei", 10.0, 60.0, &[]);
        assert!(now[0] == 10.0 && now[1] > 10.2 && now[2] < 11.0, "{now:?}");
        // Never past the next turn, and nothing for nothing.
        assert!(times("eins zwei drei vier", 10.0, 10.5, &[]).iter().all(|t| *t < 10.5));
        assert!(times("", 1.0, 2.0, &[]).is_empty());
    }

    #[test]
    fn the_times_lie_beside_a_recording_and_never_in_a_foreign_folder() {
        let (recordings, data) = (Path::new("/data/recordings"), Path::new("/data"));
        assert_eq!(file_for(Path::new("/data/recordings/a/mic.flac"), recordings, data), Path::new("/data/recordings/a/words.json"));
        let foreign = file_for(Path::new("/music/interview.mp3"), recordings, data);
        assert!(foreign.starts_with("/data/words") && foreign != file_for(Path::new("/music/other.mp3"), recordings, data));
    }

    #[test]
    fn times_no_note_names_any_more_go_after_a_day() {
        let data = tempfile::tempdir().unwrap();
        let (kept, gone) = (PathBuf::from("/music/interview.mp3"), PathBuf::from("/music/other.mp3"));
        std::fs::create_dir_all(data.path().join("words")).unwrap();
        [&kept, &gone].iter().for_each(|audio| std::fs::write(elsewhere(audio, data.path()), "[]").unwrap());
        let now = std::time::SystemTime::now();
        assert_eq!(sweep_in(data.path(), &[kept.clone()], now), 0, "its note may be on the way");
        assert_eq!(sweep_in(data.path(), &[kept.clone()], now + std::time::Duration::from_secs(90_000)), 1);
        assert!(elsewhere(&kept, data.path()).exists() && !elsewhere(&gone, data.path()).exists());
    }
}
