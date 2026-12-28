//! Names from the call app's own window. Teams shows who is speaking and whether the user is muted; read a few times
//! a second during the call (`detect::callwin`), that gives the voices of the recording their names. Nothing here
//! listens or sends anything: it only looks at what is on the user's screen anyway.
//!
//! A name is given to a *voice*, not to a moment: the reading lags, misses short interjections and sometimes marks
//! two people. Over a whole call one voice still falls clearly on one name. What is not clear stays "Participant 2".

use crate::speakers;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// One element of a window as accessibility tools see it.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub kind: Kind,
    pub name: String,
    pub id: String,
    pub class: String,
    pub kids: Vec<Node>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Button,
    MenuItem,
    /// Menus, tool bars and title bars: their entries are commands, never people.
    Bar,
    Text,
    #[default]
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub speaking: bool,
    /// The user's own tile.
    pub me: bool,
}

/// What one look at a call window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub people: Vec<Person>,
    /// None when the button does not say it in a language known here; then nobody counts as muted.
    pub muted: Option<bool>,
}

/// The class Teams puts on the frame around whoever is speaking.
const SPEAKING: &str = "vdi-frame-occlusion";

/// Reads a Teams window. None when it shows no running call: only that one has the button to hang up, and its id is
/// the same in every language.
pub fn look(window: &Node) -> Option<Look> {
    let mut found = Look { people: Vec::new(), muted: None };
    let mut in_call = false;
    walk(window, false, &mut |node, in_bar| {
        if node.id == "hangup-button" {
            in_call = true;
        } else if node.id == "microphone-button" {
            found.muted = muted(&node.name);
        } else if node.kind == Kind::MenuItem
            && !in_bar
            && let Some(person) = tile(node)
            && !found.people.iter().any(|p| p.name == person.name)
        {
            found.people.push(person);
        }
    });
    in_call.then_some(found)
}

/// Menus, tool bars and the layer pop-ups lie on: their entries are commands.
pub(crate) fn is_bar(node: &Node) -> bool {
    node.kind == Kind::Bar || node.class.split_whitespace().any(|c| c == "fluent-default-layer-host")
}

/// Whether `look` learns something from this element.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn counts(node: &Node, in_bar: bool) -> bool {
    BUTTONS.contains(&node.id.as_str()) || node.kind == Kind::MenuItem && !in_bar
}

/// The buttons to hang up and to mute; their ids are the same in every language.
const BUTTONS: [&str; 2] = ["hangup-button", "microphone-button"];

// ---- Looking all through a call --------------------------------------------------------------------------------------

/// Time between two looks; longer when a look itself takes long, so reading never takes more than a tenth of a core.
const EVERY: Duration = Duration::from_millis(500);
/// How often the call window is searched for while there is none.
const SEARCH: Duration = Duration::from_secs(5);
/// How often another call is looked for while the user is muted in the one that was found.
const SEARCH_MUTED: Duration = Duration::from_secs(30);

/// What reads the windows of the system.
pub trait Eyes {
    type Window: Clone + PartialEq;
    /// The windows a Teams call can be in.
    fn windows(&self) -> Vec<Self::Window>;
    /// `None` when the window shows no call.
    fn look(&self, window: &Self::Window) -> Option<Look>;
}

/// Looks at the call window until `clock` returns None (the recording is over).
pub fn follow<E: Eyes>(eyes: &E, mut keeper: Keeper, clock: &impl Fn() -> Option<f64>) {
    let mut call: Option<E::Window> = None;
    let mut searched: Option<Instant> = None;
    let mut said = false;
    let mut quiet = false;
    while let Some(at) = clock() {
        let began = Instant::now();
        let mut look = call.as_ref().and_then(|w| eyes.look(w));
        let muted = |look: &Option<Look>| look.as_ref().is_some_and(|l| l.muted == Some(true));
        // Teams moves a call to another window when it is popped out or shrunk to the small one. And a call in which
        // the user is muted may be the one on hold, while they talk in another: that one counts, or their words
        // would be left out.
        let search = searched.is_none_or(|s| s.elapsed() >= SEARCH);
        if search && look.is_none() || muted(&look) && !quiet || muted(&look) && searched.is_none_or(|s| s.elapsed() >= SEARCH_MUTED) {
            searched = Some(began);
            for window in eyes.windows() {
                if look.is_some() && call.as_ref() == Some(&window) {
                    continue;
                }
                if let Some(seen) = eyes.look(&window).filter(|l| look.is_none() || l.muted == Some(false)) {
                    (call, look) = (Some(window), Some(seen));
                    if !muted(&look) {
                        break;
                    }
                }
            }
            if look.is_none() {
                call = None;
            }
        }
        quiet = muted(&look);
        if let Some(l) = look.as_ref().filter(|_| !said) {
            said = true;
            log::info!("the call window can be read: {} people, muted {:?}", l.people.len(), l.muted);
        }
        keeper.see(at as f32, look.as_ref());
        std::thread::sleep(EVERY.max(began.elapsed() * 9));
    }
}

fn walk(node: &Node, in_bar: bool, see: &mut impl FnMut(&Node, bool)) {
    see(node, in_bar);
    let in_bar = in_bar || is_bar(node);
    for kid in &node.kids {
        walk(kid, in_bar, see);
    }
}

/// The window's structure in lines, every word but the known buttons' replaced by its length: enough to see why
/// names are missing, nothing to read along.
pub fn outline(node: &Node, depth: usize, out: &mut String) {
    use std::fmt::Write as _;
    let known = BUTTONS.contains(&node.id.as_str());
    let name = if known { node.name.clone() } else { format!("{} characters, {} commas", node.name.chars().count(), node.name.matches(',').count()) };
    // An id may hold a person's id or address: only its letters before the first digit or sign that is not a dash.
    let id: String = node.id.chars().take_while(|c| c.is_ascii_alphabetic() || *c == '-').collect();
    let _ = writeln!(out, "{}{:?} [{name}] #{id} .{}", " ".repeat(depth), node.kind, node.class);
    node.kids.iter().for_each(|k| outline(k, depth + 1, out));
}

/// What the microphone button offers says what is the case: "Unmute" means muted.
fn muted(button: &str) -> Option<bool> {
    let text = button.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if says(&["unmute", "aufheben", "mikrofon einschalten", "mikrofon aktivieren", "turn on mic"]) {
        Some(true)
    } else if says(&["mute", "stummschalten", "stumm schalten", "mikrofon ausschalten", "mikrofon deaktivieren", "turn off mic"]) {
        Some(false)
    } else {
        None
    }
}

/// A person's tile: a menu item whose label starts with the name, which stands inside once more as its own text.
fn tile(node: &Node) -> Option<Person> {
    let mut inner = None;
    walk(node, false, &mut |n, _| {
        if inner.is_none() && n.kind == Kind::Text && n.name.trim().chars().count() > 1 && node.name.starts_with(n.name.trim()) {
            inner = Some(n.name.trim().to_string());
        }
    });
    let fields: Vec<&str> = node.name.split(',').map(str::trim).collect();
    // Without that text the first part of a longer label ("Mia Schulz, muted, context menu is available").
    let raw = inner.or_else(|| (fields.len() >= 3).then(|| fields[0].to_string()))?;
    let rest = node.name.get(raw.len()..).unwrap_or_default().to_lowercase();
    let me = ["(sie)", "(du)", "(you)", "(ich)", "(vous)", "(toi)", "(tú)", "(tu)", "(usted)", "(você)", "(jij)", "(ty)", "(dig)", "(deg)", "(sinä)", "(вы)", "(ви)"].iter().any(|w| node.name.to_lowercase().contains(w))
        || rest.split(',').any(|f| matches!(f.trim(), "ich" | "me" | "you" | "sie" | "du"));
    let name = clean_name(&raw)?;
    // Teams in other languages marks it with other words; the name from the settings needs none.
    let me = me || crate::transcript::is_me(&name);
    let speaking = node.kids.last().is_some_and(|k| k.class.split_whitespace().any(|c| c == SPEAKING));
    Some(Person { name, speaking, me })
}

/// "Mia Schulz (Extern)" is Mia Schulz. Nothing without a letter, nothing as long as a sentence.
fn clean_name(raw: &str) -> Option<String> {
    let name = crate::names::tidy_name(raw.split(['(', '[', '|']).next().unwrap_or(raw));
    (name.chars().any(char::is_alphabetic) && name.chars().count() <= 60).then_some(name)
}

// ---- What a recording keeps ----------------------------------------------------------------------------------------

/// What the window showed from `at` on (seconds of the recording, pauses left out), until the next mark.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub at: f32,
    /// Who was marked as speaking, the user left out.
    #[serde(default)]
    pub speaking: Vec<String>,
    /// Everyone on the picture but the user.
    #[serde(default)]
    pub others: Vec<String>,
    #[serde(default)]
    pub muted: bool,
    /// When the window was last looked at before `at`, still showing what the mark before says.
    #[serde(default)]
    pub before: f32,
}

const FILE: &str = "window.jsonl";

/// Writes the marks beside the recording as they come, only when something changed, so a crash keeps them.
pub struct Keeper {
    file: PathBuf,
    last: Option<Mark>,
    looked: f32,
    /// Whether being muted in this window silences the microphone of this recording.
    heed_mute: bool,
}

impl Keeper {
    pub fn new(dir: &Path, heed_mute: bool) -> Self {
        Self { file: dir.join(FILE), last: None, looked: 0.0, heed_mute }
    }

    /// `look` is None when no call window could be read; then nobody speaks and nobody is muted.
    pub fn see(&mut self, at: f32, look: Option<&Look>) {
        let others = |speaking: bool| {
            let mut names: Vec<String> =
                look.map_or_else(Vec::new, |l| l.people.iter().filter(|p| !p.me && (p.speaking || !speaking)).map(|p| p.name.clone()).collect());
            names.sort();
            names
        };
        let before = std::mem::replace(&mut self.looked, at);
        let mark = Mark { at, speaking: others(true), others: others(false), muted: self.heed_mute && look.and_then(|l| l.muted).unwrap_or(false), before };
        if self.last.as_ref().is_some_and(|l| Mark { at, before, ..l.clone() } == mark) || (self.last.is_none() && look.is_none()) {
            return;
        }
        let written = serde_json::to_string(&mark)
            .map_err(std::io::Error::from)
            .and_then(|line| std::fs::OpenOptions::new().create(true).append(true).open(&self.file)?.write_all(format!("{line}\n").as_bytes()));
        match written {
            Ok(()) => self.last = Some(mark),
            Err(e) => log::warn!("what the call window shows was not kept: {e}"),
        }
    }
}

/// The marks of a recording; empty without any. A line cut off by a crash is left out.
pub fn marks(dir: &Path) -> Vec<Mark> {
    std::fs::read_to_string(dir.join(FILE)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

// ---- Muted ---------------------------------------------------------------------------------------------------------

/// What a look may be late by, on top of the time between two looks.
const LATE: f32 = 0.5;

/// The stretches in which the user was muted in the call. A stretch ends with the last look that still saw it: the first
/// words after unmuting count more than a moment of silence.
pub fn muted_stretches(marks: &[Mark], length: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut since = None;
    for mark in marks {
        match (since, mark.muted) {
            (None, true) => since = Some(mark.at),
            (Some(start), false) => {
                out.push((start, mark.before - LATE));
                since = None;
            }
            _ => {}
        }
    }
    if let Some(start) = since {
        out.push((start, length));
    }
    out.retain(|(from, to)| to > from);
    out
}

// ---- Names ---------------------------------------------------------------------------------------------------------

/// How far the frame around the speaker lags behind the voice.
const LAG: f32 = 0.7;

/// One line of the others' track as names are given to it.
pub struct Said<'a> {
    pub start: f32,
    pub end: f32,
    /// "Participant 2", or a name a saved voice already gave.
    pub speaker: &'a mut String,
}

/// Whether the window showed anybody but the user.
pub fn anyone(marks: &[Mark]) -> bool {
    marks.iter().any(|m| !m.others.is_empty() || !m.speaking.is_empty())
}

/// Whether the window showed one other person at most, all through the call, and at least once.
pub fn one_other(marks: &[Mark]) -> bool {
    let mut names = marks.iter().flat_map(|m| m.others.iter().chain(&m.speaking));
    names.next().is_some_and(|first| names.all(|n| n == first))
}

/// Gives the voices the names the window showed while they spoke. `told_apart`: each label is one voice; without it the
/// one label may be several people and only takes a name as a whole when no other was ever marked. Returns old label →
/// new label for every voice that got one as a whole (for its saved voiceprint).
pub fn name_voices(lines: &mut [Said], marks: &[Mark], told_apart: bool) -> HashMap<String, String> {
    // Only moments with exactly one marked person say who a voice is.
    let spans: Vec<(f32, f32, &str)> = marks
        .iter()
        .enumerate()
        .filter(|(_, m)| m.speaking.len() == 1)
        .map(|(i, m)| (m.at - LAG, marks.get(i + 1).map_or(f32::MAX, |next| next.at - LAG), m.speaking[0].as_str()))
        .collect();
    if spans.is_empty() {
        return only_other(lines, marks);
    }
    let seconds = |start: f32, end: f32| {
        let mut by_name: HashMap<&str, f32> = HashMap::new();
        for (from, to, name) in &spans {
            let overlap = end.min(*to) - start.max(*from);
            if overlap > 0.0 {
                *by_name.entry(name).or_default() += overlap;
            }
        }
        by_name
    };

    let mut voices: HashMap<String, (f32, HashMap<&str, f32>)> = HashMap::new();
    for line in lines.iter() {
        let voice = voices.entry(line.speaker.clone()).or_default();
        voice.0 += line.end - line.start;
        for (name, s) in seconds(line.start, line.end) {
            *voice.1.entry(name).or_default() += s;
        }
    }
    let mut named: Vec<(f32, String, String)> = voices
        .into_iter()
        .filter_map(|(label, (spoken, by_name))| {
            let mut ranked: Vec<(&str, f32)> = by_name.into_iter().collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
            let (name, most) = *ranked.first()?;
            let second = ranked.get(1).map_or(0.0, |r| r.1);
            let marked: f32 = ranked.iter().map(|r| r.1).sum();
            // Clear means: seen long enough (a voice that said little: most of it), and nearly always this one person.
            let long_enough = most >= 5.0 || (most >= 1.5 && most >= 0.6 * spoken);
            (long_enough && most >= 0.6 * marked && second <= if told_apart { 0.2 * marked } else { 0.0 }).then(|| (spoken, label, name.to_string()))
        })
        .collect();
    // Several people in a meeting room share its one name: whoever talks most has it, the others get it with a number.
    named.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut shared: HashMap<String, Vec<String>> = HashMap::new();
    let mut names: HashMap<String, String> = HashMap::new();
    for (_, label, name) in named {
        let people = shared.entry(name.clone()).or_default();
        let somebody_else = people.iter().all(|other| speakers::take_turns(lines.iter().map(|l| (l.speaker.as_str(), l.end - l.start)), other, &label));
        if somebody_else {
            people.push(label.clone());
        }
        let number = people.len();
        names.insert(label, if somebody_else && number > 1 { format!("{name} ({number})") } else { name });
    }
    let named = names;

    for line in lines.iter_mut() {
        if let Some(name) = named.get(line.speaker.as_str()) {
            *line.speaker = name.clone();
            continue;
        }
        // Two people in one voice, or voices not told apart at all: line by line, where the window was clear.
        let length = line.end - line.start;
        if let Some((name, s)) = seconds(line.start, line.end).into_iter().max_by(|a, b| a.1.total_cmp(&b.1))
            && s >= 1.0
            && s >= 0.6 * length
        {
            *line.speaker = name.to_string();
        }
    }
    named
}

/// Nobody was ever marked, but the whole time the window showed one and the same other person: it is them. Only when
/// the recording holds a single voice, for two people may sit in front of one camera.
fn only_other(lines: &mut [Said], marks: &[Mark]) -> HashMap<String, String> {
    let mut names: Vec<&String> = marks.iter().flat_map(|m| &m.others).collect();
    names.sort();
    names.dedup();
    let mut labels: Vec<String> = lines.iter().map(|l| l.speaker.clone()).collect();
    labels.sort();
    labels.dedup();
    let ([name], [label]) = (names.as_slice(), labels.as_slice()) else { return HashMap::new() };
    lines.iter_mut().for_each(|l| *l.speaker = name.to_string());
    HashMap::from([(label.clone(), name.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: Kind, name: &str, kids: Vec<Node>) -> Node {
        Node { kind, name: name.into(), kids, ..Node::default() }
    }

    fn with_id(id: &str, name: &str) -> Node {
        Node { kind: Kind::Button, name: name.into(), id: id.into(), ..Node::default() }
    }

    fn person(name: &str, label: &str, speaking: bool) -> Node {
        let frame = Node { class: if speaking { "ui-box vdi-frame-occlusion".into() } else { "ui-box".into() }, ..Node::default() };
        node(Kind::MenuItem, label, vec![node(Kind::Other, "", vec![node(Kind::Text, name, vec![])]), frame])
    }

    fn call(mic: &str, tiles: Vec<Node>) -> Node {
        let bar = node(Kind::Bar, "", vec![with_id("hangup-button", "Verlassen"), with_id("microphone-button", mic), node(Kind::MenuItem, "Mehr, Aktionen, Menü", vec![])]);
        node(Kind::Other, "Besprechung | Microsoft Teams", vec![bar, node(Kind::Other, "", tiles)])
    }

    #[test]
    fn a_teams_window_says_who_speaks_and_who_is_muted() {
        let window = call(
            "Stummschaltung aufheben (STRG+UMSCHALT+M)",
            vec![
                person("Mia Schulz (Extern)", "Mia Schulz (Extern), Video ist ein, Kontextmenü ist verfügbar", true),
                person("Ben Vogt", "Ben Vogt, stummgeschaltet, Kontextmenü ist verfügbar", false),
                person("Paul Katio", "Paul Katio, Ich, Kontextmenü ist verfügbar", false),
            ],
        );
        let seen = look(&window).unwrap();
        assert_eq!(seen.muted, Some(true));
        let people: Vec<(&str, bool, bool)> = seen.people.iter().map(|p| (p.name.as_str(), p.speaking, p.me)).collect();
        assert_eq!(people, [("Mia Schulz", true, false), ("Ben Vogt", false, false), ("Paul Katio", false, true)]);

        assert_eq!(look(&call("Mute (Ctrl+Shift+M)", vec![])).unwrap().muted, Some(false));
        assert_eq!(look(&call("Désactiver le micro", vec![])).unwrap().muted, None, "an unknown language is not guessed");
        assert_eq!(look(&node(Kind::Other, "Kalender | Microsoft Teams", vec![person("Mia", "Mia, a, b", true)])), None, "no call, no names");
    }

    fn mark(at: f32, speaking: &[&str], muted: bool) -> Mark {
        Mark { at, before: at, speaking: speaking.iter().map(|s| s.to_string()).collect(), others: vec!["Ben Vogt".into(), "Mia Schulz".into()], muted }
    }

    fn named(lines: &[(f32, f32, &str)], marks: &[Mark]) -> (Vec<String>, HashMap<String, String>) {
        let one_label = lines.iter().all(|l| l.2 == "Teilnehmer");
        let mut labels: Vec<String> = lines.iter().map(|l| l.2.to_string()).collect();
        let mut said: Vec<Said> = lines.iter().zip(&mut labels).map(|(l, speaker)| Said { start: l.0, end: l.1, speaker }).collect();
        let voices = name_voices(&mut said, marks, !one_label);
        (labels, voices)
    }

    #[test]
    fn a_voice_gets_the_name_the_window_showed() {
        // The frame comes 0.7 s after the voice; at 21 s both are marked, which says nothing.
        let marks = [mark(0.7, &["Mia Schulz"], false), mark(10.7, &["Ben Vogt"], false), mark(20.7, &["Ben Vogt", "Mia Schulz"], false), mark(24.0, &[], false)];
        let (labels, voices) = named(&[(0.0, 10.0, "Teilnehmer 1"), (10.0, 20.0, "Teilnehmer 2"), (20.5, 23.0, "Teilnehmer 1"), (30.0, 31.0, "Teilnehmer 3")], &marks);
        assert_eq!(labels, ["Mia Schulz", "Ben Vogt", "Mia Schulz", "Teilnehmer 3"], "a voice nobody was marked for keeps its number");
        assert_eq!(voices.get("Teilnehmer 2").map(String::as_str), Some("Ben Vogt"));

        // Voices not told apart: line by line, and a line the window was unclear about stays as it was.
        let (labels, voices) = named(&[(0.0, 10.0, "Teilnehmer"), (10.0, 20.0, "Teilnehmer"), (20.5, 23.0, "Teilnehmer")], &marks);
        assert_eq!(labels, ["Mia Schulz", "Ben Vogt", "Teilnehmer"]);
        assert!(voices.is_empty());
    }

    #[test]
    fn people_in_one_meeting_room_stay_apart() {
        let marks = [mark(0.7, &["Raum 3"], false)];
        // Two of them talk in turns; a third voice is heard once, after them: one of the two at another microphone.
        let mut lines: Vec<(f32, f32, &str)> = (0..12).map(|i| (i as f32 * 6.0, i as f32 * 6.0 + if i % 2 == 0 { 6.0 } else { 5.0 }, if i % 2 == 0 { "Teilnehmer 1" } else { "Teilnehmer 2" })).collect();
        lines.push((80.0, 105.0, "Teilnehmer 3"));
        let (labels, voices) = named(&lines, &marks);
        assert_eq!((labels[0].as_str(), labels[1].as_str(), labels[12].as_str()), ("Raum 3", "Raum 3 (2)", "Raum 3"));
        assert_eq!(voices["Teilnehmer 2"], "Raum 3 (2)");
    }

    #[test]
    fn one_other_person_needs_no_mark() {
        let alone = [Mark { at: 1.0, others: vec!["Mia Schulz".into()], ..Mark::default() }];
        assert_eq!(named(&[(0.0, 2.0, "Teilnehmer"), (5.0, 6.0, "Teilnehmer")], &alone).0, ["Mia Schulz", "Mia Schulz"]);
        assert_eq!(named(&[(0.0, 2.0, "Teilnehmer 1"), (5.0, 6.0, "Teilnehmer 2")], &alone).0, ["Teilnehmer 1", "Teilnehmer 2"], "two voices, one name: not guessed");
        assert_eq!(named(&[(0.0, 2.0, "Teilnehmer 1")], &[]).0, ["Teilnehmer 1"]);
        assert!(one_other(&alone) && !one_other(&[]) && !one_other(&[mark(1.0, &[], false)]));
    }

    #[test]
    fn muted_time_ends_before_the_first_words() {
        let marks = [mark(0.0, &[], false), mark(10.0, &[], true), mark(12.0, &["Mia Schulz"], true), mark(30.0, &[], false), mark(40.0, &[], true), Mark { before: 40.0, ..mark(41.0, &[], false) }, mark(50.0, &[], true)];
        assert_eq!(muted_stretches(&marks, 60.0), [(10.0, 29.5), (50.0, 60.0)], "a second of muting is not cut out");
        // The window was hidden for a while: when the button changed is not known, so only what was seen counts.
        let hidden = [mark(10.0, &[], true), Mark { before: 14.0, ..mark(30.0, &[], false) }];
        assert_eq!(muted_stretches(&hidden, 60.0), [(10.0, 13.5)]);
    }

    #[test]
    fn marks_survive_a_crash_and_only_changes_are_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut keeper = Keeper::new(dir.path(), true);
        let mia = |speaking| Look { people: vec![Person { name: "Mia".into(), speaking, me: false }, Person { name: "Paul".into(), speaking: true, me: true }], muted: Some(false) };
        keeper.see(0.5, None);
        keeper.see(1.0, Some(&mia(true)));
        keeper.see(1.5, Some(&mia(true)));
        keeper.see(2.0, Some(&mia(false)));
        keeper.see(2.5, None);
        std::fs::OpenOptions::new().append(true).open(dir.path().join(FILE)).unwrap().write_all(b"{\"at\":3.").unwrap();
        let read = marks(dir.path());
        assert_eq!(read.iter().map(|m| (m.at, m.speaking.len(), m.others.len())).collect::<Vec<_>>(), [(1.0, 1, 1), (2.0, 0, 1), (2.5, 0, 0)]);
        assert!(marks(&dir.path().join("nothing")).is_empty());
    }

    /// Two calls at once, one of them on hold.
    struct Desk(std::cell::Cell<u32>);

    impl Eyes for Desk {
        type Window = &'static str;

        fn windows(&self) -> Vec<&'static str> {
            vec!["chat", "on hold", "talking"]
        }

        fn look(&self, window: &&'static str) -> Option<Look> {
            self.0.set(self.0.get() + 1);
            let person = |name: &str| Person { name: name.into(), speaking: true, me: false };
            match *window {
                "on hold" => Some(Look { people: vec![person("Jonas")], muted: Some(true) }),
                "talking" => Some(Look { people: vec![person("Mia")], muted: Some(false) }),
                _ => None,
            }
        }
    }

    #[test]
    fn the_call_the_user_talks_in_is_the_one_that_counts() {
        let dir = std::env::temp_dir().join(format!("noforgetti-follow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (desk, at) = (Desk(0.into()), std::cell::Cell::new(0.0));
        follow(&desk, Keeper::new(&dir, true), &|| {
            at.set(at.get() + 1.0);
            (at.get() < 4.0).then_some(at.get())
        });
        let marks = marks(&dir);
        assert!(marks.len() == 1 && marks[0].speaking == ["Mia"] && !marks[0].muted, "{marks:?}");
        assert_eq!(desk.0.get(), 3 + 2, "found once, then only that one is read");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
