//! Names from the call app's own window. Teams, Zoom and Google Meet show who is speaking and whether the user is muted;
//! read a few times a second during the call (`detect::callwin`), that gives the voices of the recording their names.
//! Nothing here listens or sends anything: it only looks at what is on the user's screen anyway.
//!
//! A name is given to a *voice*, not to a moment: the reading lags, misses short interjections and sometimes marks
//! two people. Over a whole call one voice still falls clearly on one name. What is not clear stays "Participant 2".

use crate::speakers;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod meet;
mod teams;
mod zoom;

pub use zoom::WINDOW_CLASSES as ZOOM_CLASSES;

/// The call apps whose window can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Teams,
    Zoom,
    Meet,
}

impl App {
    /// Those a recording may belong to. `of` is the app it was started for ("Teams", "Google Meet (browser)"), None when
    /// it was started by hand. A call known to be another app's has no window here.
    pub fn wanted(of: Option<&str>) -> Vec<App> {
        match of {
            None => vec![App::Teams, App::Zoom, App::Meet],
            Some(name) if name.contains("Teams") => vec![App::Teams],
            Some(name) if name.contains("Zoom") => vec![App::Zoom],
            Some(name) if name.contains("Google Meet") => vec![App::Meet],
            // On the Mac nobody can see which page it is.
            Some("Browser") => vec![App::Teams, App::Meet],
            Some(_) => Vec::new(),
        }
    }

    /// The app a page in a browser belongs to, by its title.
    pub fn in_browser(title: &str) -> Option<App> {
        crate::detect::apps::for_browser_title(title).find_map(|app| match app.id {
            "Teams" => Some(App::Teams),
            "GoogleMeet" => Some(App::Meet),
            _ => None,
        })
    }
}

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
    /// What a Mac calls a group of tabs, and Zoom uses for a person's tile.
    Tab,
    /// A page in a browser.
    Page,
    #[default]
    Other,
}

impl Node {
    fn has(&self, class: &str) -> bool {
        self.class.split_whitespace().any(|c| c == class)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub name: String,
    pub speaking: bool,
    /// The user's own tile.
    pub me: bool,
    /// None where the window does not say it.
    pub muted: Option<bool>,
    /// The one large tile beside small ones.
    pub big: bool,
}

/// What one look at a call window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// In the order of the window.
    pub people: Vec<Person>,
    /// None when the button does not say it in a language known here; then nobody counts as muted.
    pub muted: Option<bool>,
    /// Somebody is there who is not among `people`.
    pub more: bool,
    /// Who speaks shows only in how the tiles move from one look to the next.
    by_order: bool,
}

/// Reads a window of `app`. None when it shows no running call.
pub fn look(app: App, window: &Node) -> Option<Look> {
    match app {
        App::Teams => teams::look(window),
        App::Zoom => zoom::look(window),
        App::Meet => meet::look(window),
    }
}

/// Menus, tool bars and the layer pop-ups lie on: their entries are commands.
pub(crate) fn is_bar(node: &Node) -> bool {
    node.kind == Kind::Bar || node.has("fluent-default-layer-host")
}

/// Whether `look` learns something from this element of a Teams window.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn counts(node: &Node, in_bar: bool) -> bool {
    teams::BUTTONS.contains(&node.id.as_str()) || node.kind == Kind::MenuItem && !in_bar
}

/// The user's own tile where the app does not mark it: the one person whose name fits one of theirs.
fn find_own(look: &mut Look, names: &[String]) {
    if look.people.iter().any(|p| p.me) {
        return;
    }
    let mut own = look.people.iter_mut().filter(|p| names.iter().any(|name| same_name(&p.name, name)));
    if let (Some(person), None) = (own.next(), own.next()) {
        person.me = true;
    }
}

/// "Jan", "Jan Holm" and "Jan-Peter Holm" may be the same person, "Jan Meier" is somebody else.
fn same_name(a: &str, b: &str) -> bool {
    let words = |name: &str| name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (mut few, mut many) = (words(a), words(b));
    if few.len() > many.len() {
        std::mem::swap(&mut few, &mut many);
    }
    !few.is_empty() && few.iter().all(|w| many.contains(w))
}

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
    /// The windows a call can be in.
    fn windows(&self) -> Vec<Self::Window>;
    /// `None` when the window shows no call.
    fn look(&self, window: &Self::Window) -> Option<Look>;
    /// The user's name in the system, which is often the one they have in a call, too.
    fn account(&self) -> Option<String> {
        None
    }
}

/// Looks at the call window until `clock` returns None (the recording is over).
pub fn follow<E: Eyes>(eyes: &E, mut keeper: Keeper, clock: &impl Fn() -> Option<f64>) {
    let mut call: Option<E::Window> = None;
    let mut searched: Option<Instant> = None;
    let mut said = false;
    let mut quiet = false;
    let mut order = zoom::Order::default();
    let (mut looks, mut marked) = (0, 0);
    let own: Vec<String> = crate::transcript::my_name().into_iter().chain(eyes.account()).collect();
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
                    if call.as_ref() != Some(&window) {
                        order = zoom::Order::default();
                    }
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
        if let Some(l) = &mut look {
            find_own(l, &own);
            order.mark(l);
            looks += 1;
            marked += u32::from(l.people.iter().any(|p| p.speaking));
            if !said {
                said = true;
                log::info!("the call window can be read: {} people, muted {:?}", l.people.len(), l.muted);
            }
        }
        keeper.see(at as f32, look.as_ref());
        std::thread::sleep(EVERY.max(began.elapsed() * 9));
    }
    if looks > 0 {
        // Never anybody: the app looks different now, and names are missing.
        log::info!("the call window was read {looks} times and said who speaks {marked} times");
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
    let name = match zoom::state(node) {
        _ if teams::BUTTONS.contains(&node.id.as_str()) || node.id == "audio" => node.name.clone(),
        // Behind the name: whether somebody is heard and seen.
        Some(state) => format!("…{state}"),
        None => format!("{} characters, {} commas", node.name.chars().count(), node.name.matches(',').count()),
    };
    // An id may hold a person's id or address: only its letters before the first digit or other sign.
    let id: String = node.id.chars().take_while(|c| c.is_ascii_alphabetic() || matches!(c, '-' | '.')).collect();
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
    /// There were more people than the window showed.
    #[serde(default)]
    pub more: bool,
    /// The user's own tile was known, so nobody in `speaking` and `others` is the user.
    #[serde(default)]
    pub me: bool,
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
        let mark = Mark { at, speaking: others(true), others: others(false), muted: self.heed_mute && look.and_then(|l| l.muted).unwrap_or(false), before, more: look.is_some_and(|l| l.more), me: look.is_some_and(|l| l.people.iter().any(|p| p.me)) };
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

/// Whether the window left people out for more than a moment (somebody may appear a little later than they are counted).
fn left_out(marks: &[Mark]) -> bool {
    let until = |i: usize| marks.get(i + 1).map_or(f32::MAX, |next| next.at);
    marks.iter().enumerate().filter(|(_, m)| m.more).map(|(i, m)| until(i) - m.at).sum::<f32>() > 5.0
}

/// The user's own tile where nothing on it said so: whoever is marked again and again when the microphone begins to hear
/// somebody and the others are silent. `mine` and `theirs`: when was spoken on each track.
pub fn own_name(marks: &[Mark], mine: &[(f32, f32)], theirs: &[(f32, f32)]) -> Option<String> {
    if marks.iter().any(|m| m.me) {
        return None;
    }
    let mut votes: HashMap<&str, (u32, u32)> = HashMap::new();
    let mut before: &[String] = &[];
    for mark in marks {
        if let [name] = mark.speaking.as_slice()
            && before != mark.speaking.as_slice()
        {
            let heard = |lines: &[(f32, f32)]| lines.iter().map(|(from, to)| (to.min(mark.at + 0.3) - from.max(mark.at - 1.5)).max(0.0)).sum::<f32>();
            let (me, them) = (heard(mine), heard(theirs));
            let vote = votes.entry(name).or_default();
            vote.0 += u32::from(me > them + 0.3);
            vote.1 += u32::from(them > me + 0.3);
        }
        before = &mark.speaking;
    }
    let mut own = votes.into_iter().filter(|(_, (me, them))| *me >= 3 && *me >= 4 * them);
    match (own.next(), own.next()) {
        (Some((name, _)), None) => Some(name.to_string()),
        _ => None,
    }
}

/// The marks with the user taken out of them.
pub fn without(marks: &[Mark], name: &str) -> Vec<Mark> {
    let mut marks = marks.to_vec();
    for mark in &mut marks {
        mark.speaking.retain(|n| n != name);
        mark.others.retain(|n| n != name);
    }
    marks
}

/// Whether the window showed one other person at most, all through the call, and at least once.
pub fn one_other(marks: &[Mark]) -> bool {
    if left_out(marks) {
        return false;
    }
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
    if left_out(marks) {
        return HashMap::new();
    }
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

    pub(super) fn node(kind: Kind, name: &str, kids: Vec<Node>) -> Node {
        Node { kind, name: name.into(), kids, ..Node::default() }
    }

    pub(super) fn class(kind: Kind, name: &str, class: &str, kids: Vec<Node>) -> Node {
        Node { class: class.into(), ..node(kind, name, kids) }
    }

    pub(super) fn with_id(id: &str, name: &str) -> Node {
        Node { kind: Kind::Button, name: name.into(), id: id.into(), ..Node::default() }
    }

    #[test]
    fn a_recording_looks_only_at_windows_of_its_own_app() {
        assert_eq!(App::wanted(Some("Teams (Browser)")), [App::Teams]);
        assert_eq!(App::wanted(Some("Zoom")), [App::Zoom]);
        assert_eq!(App::wanted(Some("Google Meet (browser)")), [App::Meet]);
        assert_eq!(App::wanted(Some("Browser")), [App::Teams, App::Meet]);
        assert!(App::wanted(Some("3CX")).is_empty() && App::wanted(Some("Jitsi (browser)")).is_empty());
        assert_eq!(App::wanted(None).len(), 3, "by hand: it may be any");
        for (title, app) in [("Meet - abc-defg-hij", Some(App::Meet)), ("Meet – Weekly planning", Some(App::Meet)), ("Google Meet", Some(App::Meet)), ("Weekly | Microsoft Teams", Some(App::Teams)), ("Swim Meet - Results", None), ("Zoom", None)] {
            assert_eq!(App::in_browser(title), app, "{title}");
        }
    }

    #[test]
    fn the_own_tile_is_found_by_name() {
        let names = ["Jan".to_string(), "Jan-Peter Holm".to_string()];
        let own = |people: &[&str]| {
            let mut look = Look { people: people.iter().map(|n| Person { name: n.to_string(), ..Person::default() }).collect(), ..Look::default() };
            find_own(&mut look, &names);
            look.people.into_iter().find(|p| p.me).map(|p| p.name)
        };
        assert_eq!(own(&["Mia Schulz", "Jan Holm"]).as_deref(), Some("Jan Holm"));
        assert_eq!(own(&["Mia Schulz", "jan"]).as_deref(), Some("jan"));
        assert_eq!(own(&["Mia Schulz", "Jan Holm", "Jan"]), None, "two that fit: not guessed");
        assert_eq!(own(&["Mia Schulz", "Peter Meier"]), None);
    }

    #[test]
    fn the_own_tile_is_found_by_ear() {
        // Zoom moves the user's tile like any other: marked each time when their microphone begins to hear them.
        let who = ["Jan", "Mia", "Jan", "Ben", "Jan", "Mia"];
        let marks: Vec<Mark> = who.iter().enumerate().map(|(i, name)| Mark { at: i as f32 * 10.0 + 0.7, speaking: vec![name.to_string()], others: vec!["Ben".into(), "Mia".into(), "Jan".into()], ..Mark::default() }).collect();
        let lines = |mine: bool| who.iter().enumerate().filter(|(_, name)| (**name == "Jan") == mine).map(|(i, _)| (i as f32 * 10.0, i as f32 * 10.0 + 9.0)).collect::<Vec<_>>();
        assert_eq!(own_name(&marks, &lines(true), &lines(false)).as_deref(), Some("Jan"));
        assert_eq!(own_name(&marks[..4], &lines(true), &lines(false)), None, "twice may be chance");
        let known: Vec<Mark> = marks.iter().map(|m| Mark { me: true, ..m.clone() }).collect();
        assert_eq!(own_name(&known, &lines(true), &lines(false)), None, "the window said who the user is");
        let rest = without(&marks, "Jan");
        assert!(rest.iter().all(|m| m.others == ["Ben", "Mia"]) && rest[0].speaking.is_empty() && rest[1].speaking == ["Mia"]);
    }

    #[test]
    fn people_the_window_does_not_show_leave_the_others_unnamed() {
        let mia = |at: f32, more: bool| Mark { at, more, others: vec!["Mia".into()], ..Mark::default() };
        assert!(one_other(&[mia(1.0, true), mia(3.0, false)]), "for a moment they were counted before they were shown");
        assert!(!one_other(&[mia(1.0, false), mia(30.0, true)]));
        assert_eq!(named(&[(0.0, 2.0, "Teilnehmer")], &[mia(1.0, true)]).0, ["Teilnehmer"]);
    }

    fn mark(at: f32, speaking: &[&str], muted: bool) -> Mark {
        Mark { at, before: at, speaking: speaking.iter().map(|s| s.to_string()).collect(), others: vec!["Ben Vogt".into(), "Mia Schulz".into()], muted, ..Mark::default() }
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
        let mia = |speaking| Look { people: vec![Person { name: "Mia".into(), speaking, ..Person::default() }, Person { name: "Jan".into(), speaking: true, me: true, ..Person::default() }], muted: Some(false), ..Look::default() };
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
            let person = |name: &str| Person { name: name.into(), speaking: true, ..Person::default() };
            match *window {
                "on hold" => Some(Look { people: vec![person("Jonas")], muted: Some(true), ..Look::default() }),
                "talking" => Some(Look { people: vec![person("Mia")], muted: Some(false), ..Look::default() }),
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
