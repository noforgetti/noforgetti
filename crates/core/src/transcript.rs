//! What was said in a call: timed lines with a speaker. Transcription fills it per track (the microphone is
//! "me", the call's sound is "the others"), speaker separation then numbers or names the others, and the
//! note writer turns it into Markdown.

use crate::i18n::t;
use serde::{Deserialize, Serialize};

/// Lines of one speaker closer together than this become one paragraph, so the note reads like a
/// conversation instead of a list of fragments.
const MERGE_GAP: f64 = 4.0;
/// A speaker who talks on gets a new paragraph about every minute, with its own time to click and play from;
/// one long monologue would otherwise be a single block without any way in.
const MAX_TURN: f64 = 60.0;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Speaker {
    /// The microphone: the user.
    Me,
    /// The call's track while its voices are not told apart.
    Others,
    /// One voice of the call's track, numbered from 1 in the order they first speak.
    Participant(u32),
    /// A voice the user named, or one recognised as a saved voice.
    Named(String),
}

/// The user's name from the settings. Beside the texts' language it is the only thing a label depends on.
static MY_NAME: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// Takes the name for the user's own lines; empty means "Ich". A colon or an asterisk would break the note's lines.
pub fn set_my_name(name: &str) {
    let clean: String = name.chars().filter(|c| !matches!(c, ':' | '*' | '[' | ']') && !c.is_control()).collect();
    *MY_NAME.write().unwrap_or_else(|e| e.into_inner()) = clean.trim().to_string();
}

/// The name from the settings, if one is set.
pub fn my_name() -> Option<String> {
    Some(MY_NAME.read().unwrap_or_else(|e| e.into_inner()).clone()).filter(|n| !n.is_empty())
}

/// Whether a label stands for the user: "Ich", "Me" or the name from the settings.
pub fn is_me(label: &str) -> bool {
    label == "Me" || label == "Ich" || (!label.is_empty() && *MY_NAME.read().unwrap_or_else(|e| e.into_inner()) == label)
}

impl Speaker {
    /// The label in the note, in the current language: "Ich", "Teilnehmer", "Teilnehmer 2" or the name.
    pub fn label(&self) -> String {
        match self {
            Speaker::Me => match MY_NAME.read().unwrap_or_else(|e| e.into_inner()).as_str() {
                "" => t("Me", "Ich").into(),
                name => name.into(),
            },
            Speaker::Others => t("Participants", "Teilnehmer").into(),
            Speaker::Participant(n) => format!("{} {n}", t("Participant", "Teilnehmer")),
            Speaker::Named(name) => name.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Seconds from the start of the recording.
    pub start: f64,
    pub end: f64,
    pub speaker: Speaker,
    pub text: String,
}

/// The lines in the order they were said, with consecutive lines of one speaker joined into a turn when
/// the pause between them is short. The two tracks arrive one after the other; this interleaves them.
pub fn turns(lines: &[Line]) -> Vec<Line> {
    let mut ordered: Vec<&Line> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    ordered.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));

    let mut turns: Vec<Line> = Vec::new();
    for line in ordered {
        match turns.last_mut() {
            Some(last) if last.speaker == line.speaker && line.start - last.end <= MERGE_GAP && last.end - last.start < MAX_TURN => {
                last.end = last.end.max(line.end);
                last.text = format!("{} {}", last.text, line.text.trim());
            }
            _ => turns.push(Line { text: line.text.trim().to_string(), ..line.clone() }),
        }
    }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(speaker: Speaker, start: f64, end: f64, text: &str) -> Line {
        Line { start, end, speaker, text: text.into() }
    }

    #[test]
    fn a_long_monologue_is_split_about_every_minute() {
        let lines: Vec<Line> = (0..30).map(|i| line(Speaker::Me, i as f64 * 5.0, i as f64 * 5.0 + 4.5, "A sentence.")).collect();
        let turns = turns(&lines);
        assert_eq!(turns.len(), 3, "150 s of talk in about one-minute paragraphs");
        assert!(turns.iter().all(|t| t.end - t.start <= 65.0));
        assert_eq!(turns.iter().map(|t| t.text.matches("A sentence.").count()).sum::<usize>(), 30, "nothing lost");
    }

    #[test]
    fn interleaves_tracks_and_joins_close_lines_of_one_speaker() {
        let them = Speaker::Others;
        let turns = turns(&[
            line(Speaker::Me, 40.0, 42.0, "Yes, sorry."),
            line(them.clone(), 0.0, 2.0, "Hello."),
            line(them.clone(), 3.0, 5.0, "How are you?"),   // 1 s after the previous line: same turn
            line(them.clone(), 30.0, 32.0, "Anyone there?"), // 25 s later: a new turn
        ]);
        let texts: Vec<&str> = turns.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["Hello. How are you?", "Anyone there?", "Yes, sorry."]);
        assert_eq!(turns[0].end, 5.0);
    }

    #[test]
    fn labels_follow_the_language_and_round_trip_as_json() {
        let _german = crate::i18n::test_language(true);
        assert_eq!(Speaker::Me.label(), "Ich");
        assert_eq!(Speaker::Participant(2).label(), "Teilnehmer 2");
        assert_eq!(Speaker::Named("Mia".into()).label(), "Mia");

        let l = line(Speaker::Participant(2), 1.5, 2.0, "Hallo");
        assert_eq!(serde_json::from_str::<Line>(&serde_json::to_string(&l).unwrap()).unwrap(), l);
    }
}
