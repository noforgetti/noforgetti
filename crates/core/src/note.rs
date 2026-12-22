//! The Markdown note of a call. It is written once the call is transcribed and later changed in place by
//! the summary, the user's own notes and renaming a speaker or the call. The note is the only record of
//! a call (the history reads it back, there is no database), so its layout stays the same as in the first
//! app, and every change leaves the rest of the file as it was, line endings included.

use crate::i18n::t;
use crate::names;
use crate::transcript::{self, Line, Speaker};
use anyhow::{Context, Result, anyhow, bail};
use regex::Regex;
use std::borrow::Cow;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use time::{Date, PrimitiveDateTime};

/// The folder in the notes folder that holds the notes, one subfolder per month.
pub const MEETINGS_FOLDER: &str = "Meetings";

/// A recorded call, or one recorded part of it, as the note describes it.
#[derive(Clone, Debug)]
pub struct Meeting {
    pub title: String,
    /// The app the call ran in ("Teams", "Zoom"); none for a transcribed file.
    pub app: Option<String>,
    /// When the call began. A call recorded in several parts (headset change, very long call) gives every
    /// part the same value, so the later parts are added to the note the first one started.
    pub call_start: PrimitiveDateTime,
    /// Start and end of this part, on the local clock.
    pub start: PrimitiveDateTime,
    pub end: PrimitiveDateTime,
    /// The speech model, e.g. "Parakeet"; empty leaves it out.
    pub model: String,
    /// Audio to list in the frontmatter: the kept recording or the file that was transcribed.
    pub audio: Vec<PathBuf>,
    /// The recording was rescued after a crash; the history marks it.
    pub recovered: bool,
    /// Stretches the user paused the recording (wall clock); each becomes a marker in the transcript.
    pub pauses: Vec<(PrimitiveDateTime, PrimitiveDateTime)>,
}

/// Writes the note for a call under `notes_dir` and returns its path. A later part of a call is added
/// to the note of its first part; anything else gets a new file, " (2)" if the name is taken. An
/// existing note is never overwritten.
pub fn write(notes_dir: &Path, meeting: &Meeting, lines: &[Line]) -> Result<PathBuf> {
    let path = note_path(notes_dir, meeting.call_start, &meeting.title);
    fs::create_dir_all(path.parent().unwrap_or(notes_dir)).with_context(|| format!("create {}", notes_dir.display()))?;
    let _lock = lock();

    if meeting.start > meeting.call_start && path.exists() {
        let nl = newline(&fs::read_to_string(&path)?);
        let section = with_newlines(&continued(meeting, lines), nl);
        fs::OpenOptions::new().append(true).open(&path)?.write_all(section.as_bytes())?;
        log::info!("Note continued with the next part of the call.");
        return Ok(path);
    }

    let path = unique(path);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).with_context(|| format!("create {}", path.display()))?;
    file.write_all(new_note(meeting, lines).as_bytes())?;
    log::info!("Note written ({} lines).", lines.len());
    Ok(path)
}

/// `<notes>/Meetings/2026-03/2026-03-04 1430 <title>.md`: sorted by date in any file manager, and the time
/// keeps two calls with the same title on one day apart.
pub fn note_path(notes_dir: &Path, call_start: PrimitiveDateTime, title: &str) -> PathBuf {
    let d = call_start.date();
    notes_dir
        .join(MEETINGS_FOLDER)
        .join(format!("{:04}-{:02}", d.year(), d.month() as u8))
        .join(format!("{} {:02}{:02} {}.md", date(d), call_start.hour(), call_start.minute(), safe_file_name(title, 80)))
}

/// Makes any text safe as one file or folder name: characters Windows or macOS refuse become a space,
/// trailing dots and spaces go (Windows drops them and the folder could not be opened), and an empty
/// result is "Untitled". At most `max` characters.
pub fn safe_file_name(value: &str, max: usize) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        let bad = c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        let c = if bad { ' ' } else { c };
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
    }
    let tidy = |s: &str| s.trim().trim_end_matches(['.', ' ']).to_string();
    let mut name = tidy(&out);
    if name.chars().count() > max {
        name = tidy(&name.chars().take(max).collect::<String>());
    }
    if name.is_empty() { t("Untitled", "Unbenannt").into() } else { name }
}

pub fn unique(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let end = path.extension().unwrap_or_default().to_string_lossy().into_owned();
    (2..1000)
        .map(|i| path.with_file_name(format!("{stem} ({i}).{end}")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| path.with_file_name(format!("{stem} ({}).{end}", std::process::id())))
}

pub(crate) fn new_note(m: &Meeting, lines: &[Line]) -> String {
    let title = one_line(&m.title);
    let mut s = String::from("---\ntype: meeting\n");
    let _ = writeln!(s, "title: {}", yaml(&title));
    let _ = writeln!(s, "date: {}\nstart: {}\nend: {}\nduration: {}\nsource: noforgetti", date(m.start.date()), hm(m.start), hm(m.end), short_duration(m));
    if let Some(app) = &m.app {
        let _ = writeln!(s, "app: {}", yaml(app));
    }
    if m.recovered {
        s.push_str("recovered: true\n");
    }
    if !m.audio.is_empty() {
        s.push_str("audio:\n");
        for file in &m.audio {
            let _ = writeln!(s, "  - {}", yaml(&file.to_string_lossy()));
        }
    }
    s.push_str(&speakers_yaml(lines));
    s.push_str("tags:\n  - meeting\n");
    // Obsidian tags take letters, digits and dashes only: "Phone Link" becomes "phonelink".
    let tag: String = m.app.as_deref().unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    if !tag.is_empty() {
        let _ = writeln!(s, "  - {tag}");
    }
    s.push_str("  - auto-transcribed\n---\n\n");
    let _ = write!(s, "# {title}\n\n{}\n\n{}\n\n", info_line(m, true), t("## Transcript", "## Transkript"));
    s.push_str(&transcript_markdown(lines, m));
    s
}

/// The voices of the other side in the order they first speak ("Participant 1", or a name), as a `speakers:` list
/// for the frontmatter: Obsidian can then list and filter calls by person, and renaming a speaker renames it there.
/// The user and an other side whose voices were not told apart are not people of their own. Empty without any.
fn speakers_yaml(lines: &[Line]) -> String {
    let mut names: Vec<String> = Vec::new();
    for turn in transcript::turns(lines) {
        if matches!(turn.speaker, Speaker::Participant(_) | Speaker::Named(_)) && !names.contains(&turn.speaker.label()) {
            names.push(turn.speaker.label());
        }
    }
    if names.is_empty() {
        return String::new();
    }
    names.iter().fold(String::from("speakers:\n"), |mut s, n| {
        let _ = writeln!(s, "  - {}", yaml(n));
        s
    })
}

static SPEAKERS_LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^speakers:[ \t]*\r?\n(?:[ \t]+- .*\r?\n)*").unwrap());

/// The frontmatter's `speakers:` list made anew from `lines`, in place of the old one or before `tags:`.
fn with_speakers(text: &str, lines: &[Line]) -> String {
    let front = frontmatter(text);
    if front.is_empty() {
        return text.to_string();
    }
    let nl = newline(text);
    let list = with_newlines(&speakers_yaml(lines), nl);
    let new_front = match SPEAKERS_LIST.find(front) {
        Some(m) => format!("{}{list}{}", &front[..m.start()], &front[m.end()..]),
        None => match front.find(&format!("{nl}tags:")) {
            Some(at) => format!("{}{nl}{list}{}", &front[..at], &front[at + nl.len()..]),
            None => front.to_string(),
        },
    };
    format!("{new_front}{}", &text[front.len()..])
}

/// The note with an `invited:` list in its frontmatter: who the calendar had for this call. The speakers are who was
/// heard. A list that is there stays.
pub fn with_invited(text: &str, people: &[String]) -> String {
    let (front, nl) = (frontmatter(text), newline(text));
    match front.find(&format!("{nl}tags:")) {
        Some(at) if !people.is_empty() && front_list(text, "invited").is_empty() => {
            let list = people.iter().fold(format!("{nl}invited:"), |s, p| s + &format!("{nl}  - {}", yaml(&one_line(p))));
            format!("{}{list}{}", &text[..at], &text[at..])
        }
        _ => text.to_string(),
    }
}

/// Those of the invited whose names are known in full. A single first name is left out: spelling every "will" like
/// Will would harm more than it helps.
pub fn full_names(people: &[String]) -> Vec<String> {
    people.iter().filter(|p| !p.contains('@') && p.contains(' ')).take(30).cloned().collect()
}

fn continued(m: &Meeting, lines: &[Line]) -> String {
    format!("\n---\n\n## {} — {}\n\n{}\n\n{}", hm(m.start), one_line(&m.title), info_line(m, false), transcript_markdown(lines, m))
}

/// "> [!info] Recorded 2026-03-04 14:30–15:15 (45m) · transcribed locally with `Parakeet`". The history
/// reads start, end and model back from this line, one per recorded part.
fn info_line(m: &Meeting, with_model: bool) -> String {
    let mut line = format!("> [!info] {} {} {}–{} ({})", t("Recorded", "Aufgenommen"), date(m.start.date()), hm(m.start), hm(m.end), short_duration(m));
    if with_model && !m.model.is_empty() {
        let _ = write!(line, " · {} `{}`", t("transcribed locally with", "lokal transkribiert mit"), m.model);
    }
    line
}

/// "**[00:01:02] Mia:** text" per turn, the form every other part (search, export, renaming) reads.
/// A pause becomes "_(Recording paused 14:10–14:14)_" before the first turn that starts after it began
/// (turn times are seconds from the part's start, so the wall clock is `m.start` plus them).
fn transcript_markdown(lines: &[Line], m: &Meeting) -> String {
    let turns = transcript::turns(lines);
    let mut pauses: Vec<_> = m.pauses.iter().filter(|(from, to)| to > from).collect();
    pauses.sort();
    let mut pauses = pauses.into_iter().peekable();
    let marker = |(from, to): &(PrimitiveDateTime, PrimitiveDateTime)| {
        format!("_({} {}–{})_\n\n", t("Recording paused", "Aufnahme pausiert"), hm(*from), hm(*to))
    };
    let mut s = String::new();
    for turn in &turns {
        let secs = turn.start.max(0.0) as u64;
        while let Some(p) = pauses.next_if(|(from, _)| *from <= m.start + time::Duration::seconds(secs as i64)) {
            s.push_str(&marker(p));
        }
        let _ = write!(s, "**[{:02}:{:02}:{:02}] {}:** {}\n\n", secs / 3600, secs / 60 % 60, secs % 60, turn.speaker.label(), turn.text);
    }
    for p in pauses {
        s.push_str(&marker(p));
    }
    if turns.is_empty() {
        s.push_str(&format!("{}\n\n", t("_No speech was detected in this recording._", "_In dieser Aufnahme wurde keine Sprache erkannt._")));
    }
    s
}

/// The note with its transcript made anew from the kept audio ("Neu transkribieren"): everything below the
/// transcript heading is replaced and the model in the info line updated. Title, frontmatter, summary and the
/// user's own notes stay as they are. Pause markers are kept, placed by their clock time as when the note was
/// written. `None` for a note this cannot be done for: no transcript heading, or a call recorded in several
/// parts, whose later parts have no audio of their own in the note.
pub fn retranscribed(text: &str, lines: &[Line], model: &str) -> Option<String> {
    static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## \d\d:\d\d — ").unwrap());
    static PAUSE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"_\((?:Recording paused|Aufnahme pausiert) (\d\d):(\d\d)–(\d\d):(\d\d)\)_").unwrap());
    static MODEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(> \[!info\] .*`)[^`]*(`)").unwrap());
    if PART.is_match(text) {
        return None;
    }
    let heading = TRANSCRIPT_HEADING.find(text)?;
    let nl = newline(text);
    let day = front_value(text, "date").and_then(|d| Date::parse(&d, time::macros::format_description!("[year]-[month]-[day]")).ok())?;
    let clock = |h: &str, m: &str| Some(day.with_hms(h.parse().ok()?, m.parse().ok()?, 0).ok()?);
    let start = front_value(text, "start").and_then(|s| s.split_once(':').and_then(|(h, m)| clock(h, m)))?;
    let pauses = PAUSE.captures_iter(&text[heading.end()..]).filter_map(|c| Some((clock(&c[1], &c[2])?, clock(&c[3], &c[4])?))).collect();
    let m = Meeting { title: String::new(), app: None, call_start: start, start, end: start, model: model.into(), audio: Vec::new(), recovered: false, pauses };
    let head = MODEL.replace(&text[..heading.end()], |c: &regex::Captures| format!("{}{model}{}", &c[1], &c[2]));
    // Only the transcript is replaced: a section the user added after it ("## Follow-up") stays.
    static NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## ").unwrap());
    let end = NEXT.find(&text[heading.end()..]).map_or(text.len(), |m| heading.end() + m.start());
    let lines = keep_names(&text[heading.end()..end], lines);
    let tail = if end < text.len() { format!("{nl}{}", &text[end..]) } else { String::new() };
    Some(with_speakers(&format!("{head}{nl}{nl}{}{tail}", with_newlines(&transcript_markdown(&lines, &m), nl)), &lines))
}

/// Names the user gave in the old transcript, carried over to the voices of the new one: each newly numbered voice
/// takes the name of the old speaker it overlaps most in time, if that speaker was named (not "Participant 2" and
/// not the user). A name goes to one voice only.
fn keep_names(old: &str, lines: &[Line]) -> Vec<Line> {
    static TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\*\*\[(\d{1,2}):(\d{2}):(\d{2})\] ([^:*]+):\*\*").unwrap());
    let numbered = |name: &str| name.rsplit_once(' ').is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let generic = |name: &str| crate::transcript::is_me(name) || ["Participants", "Teilnehmer"].contains(&name);
    // Old turns as (from, to, name), each until the next one starts.
    let starts: Vec<(f64, String)> = TURN
        .captures_iter(old)
        .map(|c| (c[1].parse::<f64>().unwrap_or(0.0) * 3600.0 + c[2].parse::<f64>().unwrap_or(0.0) * 60.0 + c[3].parse::<f64>().unwrap_or(0.0), c[4].trim().to_string()))
        .collect();
    let old_turns: Vec<(f64, f64, &str)> =
        starts.iter().enumerate().map(|(i, (s, n))| (*s, starts.get(i + 1).map_or(f64::MAX, |n| n.0), n.as_str())).collect();
    let mut overlap: std::collections::HashMap<(String, &str), f64> = std::collections::HashMap::new();
    for l in lines.iter().filter(|l| matches!(l.speaker, Speaker::Participant(_))) {
        for (from, to, name) in old_turns.iter().filter(|(_, _, n)| !numbered(n) && !generic(n)) {
            let o = (l.end.min(*to) - l.start.max(*from)).max(0.0);
            if o > 0.0 {
                *overlap.entry((l.speaker.label(), name)).or_default() += o;
            }
        }
    }
    // Biggest overlaps first; each voice and each name once.
    let mut pairs: Vec<((String, &str), f64)> = overlap.into_iter().collect();
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut names: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for ((voice, name), _) in pairs {
        if !names.contains_key(&voice) && !names.values().any(|n| n == name) {
            names.insert(voice, name.to_string());
        }
    }
    lines
        .iter()
        .map(|l| match names.get(&l.speaker.label()) {
            Some(name) if matches!(l.speaker, Speaker::Participant(_)) => Line { speaker: Speaker::Named(name.clone()), ..l.clone() },
            _ => l.clone(),
        })
        .collect()
}

/// The note text for the spike in the desktop app, which shows the transcript without saving a full note.
pub fn markdown(title: &str, me: &[crate::transcribe::Segment], others: &[crate::transcribe::Segment]) -> String {
    fn track(segments: &[crate::transcribe::Segment], speaker: Speaker) -> impl Iterator<Item = Line> + '_ {
        segments.iter().map(move |s| Line { start: s.start.into(), end: s.end.into(), speaker: speaker.clone(), text: s.text.clone() })
    }
    let lines: Vec<Line> = track(me, Speaker::Me).chain(track(others, Speaker::Others)).collect();
    let spike = Meeting { title: title.into(), app: None, call_start: local_now(), start: local_now(), end: local_now(), model: String::new(), audio: Vec::new(), recovered: false, pauses: Vec::new() };
    format!("# {title}\n\n{}\n\n{}", t("## Transcript", "## Transkript"), transcript_markdown(&lines, &spike))
}

/// "45m" or "1h 5m", at least "1m": the frontmatter and info line format of the first version.
fn short_duration(m: &Meeting) -> String {
    let minutes = (m.end - m.start).whole_minutes().max(0);
    if minutes >= 60 { format!("{}h {}m", minutes / 60, minutes % 60) } else { format!("{}m", minutes.max(1)) }
}

pub(crate) fn date(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month() as u8, d.day())
}

pub(crate) fn hm(t: PrimitiveDateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// Now on this computer's clock: notes and the history use local wall-clock time, like the user does.
pub fn local_now() -> PrimitiveDateTime {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    PrimitiveDateTime::new(now.date(), now.time())
}

/// A title on one line: a line break from a window caption would break the frontmatter.
fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

pub(crate) fn yaml(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

// ---- Reading and changing a note ----------------------------------------------------------------

/// Every read-change-write of a note holds this, so the summary, the user's notes and a rename never
/// undo each other.
fn lock() -> MutexGuard<'static, ()> {
    static NOTE_FILES: Mutex<()> = Mutex::new(());
    NOTE_FILES.lock().unwrap_or_else(|e| e.into_inner())
}

const BOM: &[u8] = b"\xEF\xBB\xBF";

/// The note's text, without a byte order mark. A file that came from Yogurt reads like a note of ours.
pub fn read(path: &Path) -> Result<String> {
    Ok(ours(path, decode(&read_bytes(path)?)?).into_owned())
}

/// `text` of the file at `path` in the layout everything here reads.
pub fn ours<'a>(path: &Path, text: &'a str) -> Cow<'a, str> {
    crate::yogurt::as_note(path, text).map_or(Cow::Borrowed(text), Cow::Owned)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|_| anyhow!(t("The note could not be read. The file was moved or deleted.", "Die Notiz ließ sich nicht lesen. Die Datei wurde verschoben oder gelöscht.")))
}

/// Strict: a note in another encoding is refused, because writing it back would replace characters.
fn decode(bytes: &[u8]) -> Result<&str> {
    std::str::from_utf8(bytes.strip_prefix(BOM).unwrap_or(bytes))
        .map_err(|_| anyhow!(t("The note is not UTF-8 text and was left unchanged.", "Die Notiz ist kein UTF-8-Text und wurde nicht verändert.")))
}

/// The note at `path`, or, when it was renamed while something long ran on it (a summary), the one note in the same
/// folder with the date and start `text` had. None when there is no single such note.
pub fn find_moved(path: &Path, text: &str) -> Option<PathBuf> {
    if path.exists() {
        return Some(path.to_path_buf());
    }
    let (date, start) = (front_value(text, "date")?, front_value(text, "start")?);
    let same = |p: &Path| read(p).is_ok_and(|t| front_value(&t, "date").as_ref() == Some(&date) && front_value(&t, "start").as_ref() == Some(&start));
    let found: Vec<PathBuf> =
        fs::read_dir(path.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "md") && same(p)).collect();
    if found.len() == 1 { found.into_iter().next() } else { None }
}

/// Two changes to the same note put together: the user's in the editor (`mine`) and what the app wrote meanwhile
/// (`theirs`, a summary arriving), both made to `base`. Works when they touch different places, the usual case;
/// None when they overlap.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Option<String> {
    if theirs == base || theirs == mine {
        return Some(mine.to_string());
    }
    if mine == base {
        return Some(theirs.to_string());
    }
    // The changed stretch of each side: (where it starts, where it ends in `base`, where it ends in the side).
    let span = |other: &str| {
        let pre: usize = base.chars().zip(other.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
        let suf: usize = base[pre..].chars().rev().zip(other[pre..].chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
        (pre, base.len() - suf, other.len() - suf)
    };
    let ((m0, m1, me), (t0, t1, te)) = (span(mine), span(theirs));
    if m1 <= t0 {
        Some(format!("{}{}{}", &mine[..me], &base[m1..t0], &theirs[t0..]))
    } else if t1 <= m0 {
        Some(format!("{}{}{}", &theirs[..te], &base[t1..m0], &mine[m0..]))
    } else {
        None
    }
}

/// Reads the note, applies `change` and writes the result back if it differs; returns whether it did.
/// The new text goes to a file beside the note first and is then swapped in, so a crash or a full disk
/// never leaves half a note. A byte order mark stays as it was.
pub fn update(path: &Path, change: impl FnOnce(&str) -> String) -> Result<bool> {
    let _lock = lock();
    let bytes = read_bytes(path)?;
    let text = ours(path, decode(&bytes)?);
    let changed = change(&text);
    if changed == text {
        return Ok(false);
    }
    let temp = path.with_extension("md.tmp");
    let bom = if bytes.starts_with(BOM) { BOM } else { b"" };
    // A virus scanner or a sync client can hold a note for a moment, a fresh one above all: a few tries.
    let replace = || {
        let mut tried = fs::rename(&temp, path);
        for _ in 0..5 {
            if tried.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            tried = fs::rename(&temp, path);
        }
        tried
    };
    let written = fs::write(&temp, [bom, changed.as_bytes()].concat()).and_then(|_| replace());
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written.with_context(|| t("The note could not be saved.", "Die Notiz ließ sich nicht speichern."))?;
    Ok(true)
}

static FRONTMATTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n.*?\r?\n---[ \t]*(?:\r?\n|\z)").unwrap());

/// The frontmatter block with its closing line, or "" when the note has none.
pub fn frontmatter(text: &str) -> &str {
    FRONTMATTER.find(text).map_or("", |m| m.as_str())
}

/// The note without its frontmatter.
pub fn body(text: &str) -> &str {
    &text[frontmatter(text).len()..]
}

/// A plain `key: value` from the frontmatter, quotes removed.
pub fn front_value(text: &str, key: &str) -> Option<String> {
    frontmatter(text).lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(':').map(|v| unquote(v.trim())))
}

/// The items of a `key:` list in the frontmatter ("  - item" lines).
pub fn front_list(text: &str, key: &str) -> Vec<String> {
    let front = frontmatter(text);
    let mut lines = front.lines().skip_while(|l| l.trim_end() != format!("{key}:")).skip(1);
    std::iter::from_fn(|| lines.next().and_then(|l| l.trim_start().strip_prefix("- ").filter(|_| l.starts_with([' ', '\t']))))
        .map(|item| unquote(item.trim()))
        .collect()
}

fn unquote(value: &str) -> String {
    match value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        Some(inner) => inner.replace("\\\"", "\"").replace("\\\\", "\\"),
        // Other editors write 'text', where a quote inside is doubled and a backslash is only a backslash.
        None => match value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
            Some(inner) => inner.replace("''", "'"),
            None => value.to_string(),
        },
    }
}

/// "\r\n" when the note uses Windows line ends (written by the first version or edited on Windows), else "\n".
pub(crate) fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

pub(crate) fn with_newlines(text: &str, nl: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', nl)
}

/// Notes are written in the app's language at the time; a later summary or heading follows the note.
/// Older notes show it only in their speaker labels.
pub fn is_german(text: &str) -> bool {
    static GERMAN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^## Transkript\b|\*\*(?:\[[^\]]*\] )?(?:Ich|Teilnehmer(?: \d+)?):\*\*").unwrap());
    GERMAN.is_match(text)
}

static SECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## ").unwrap());
static TRANSCRIPT_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?Rm)^## (?:Transcript|Transkript)[ \t]*$").unwrap());

// ---- Summary --------------------------------------------------------------------------------------

static SUMMARY_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## (?:Summary|Zusammenfassung)[ \t]*(?:\r?\n|\z)").unwrap());
// Older notes say "Generated by" / "Automatisch erstellt mit".
static SUMMARY_FOOTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^_(?:AI summary by|KI-Zusammenfassung von|Generated by|Automatisch erstellt mit) .*_[ \t]*(?:\r?\n|\z)").unwrap()
});

/// A "## Summary" heading is Noforgetti's only when its footer line follows before the next section; the
/// range runs up to and including that footer. A summary the user wrote by hand is never replaced.
fn find_summary(text: &str) -> Option<Range<usize>> {
    for heading in SUMMARY_HEADING.find_iter(text) {
        let footer = SUMMARY_FOOTER.find_at(text, heading.end())?;
        match SECTION.find_at(text, heading.end()) {
            Some(next) if next.start() < footer.start() => continue,
            _ => return Some(heading.start()..footer.end()),
        }
    }
    None
}

/// Whether the note has a summary written by Noforgetti.
pub fn has_summary(text: &str) -> bool {
    find_summary(text).is_some()
}

/// The summary without its heading and footer, or none.
pub fn summary_text(text: &str) -> Option<String> {
    let section = &text[find_summary(text)?];
    let lines: Vec<&str> = section.lines().skip(1).filter(|l| !SUMMARY_FOOTER.is_match(&format!("{l}\n"))).collect();
    Some(lines.join("\n").trim().to_string())
}

/// The note with `summary` in it: replacing Noforgetti's earlier summary, else on top of the user's own
/// notes, else before the transcript. `source` names the model ("Qwen 3.5, on this computer"), `template`
/// the summary template when it is not the standard one. The EU AI Act (Art. 50) wants AI-generated text
/// marked for people and for machines: the footer says it in words, the frontmatter in two keys.
/// Heading and footer follow the note's language, not the app's.
pub fn apply_summary(text: &str, summary: &str, source: &str, now: PrimitiveDateTime, template: Option<&str>) -> String {
    let german = is_german(text);
    let nl = newline(text);
    let kind = template.map(|name| if german { format!(", Vorlage {name}") } else { format!(", template {name}") }).unwrap_or_default();
    let stamp = format!("{} {}", date(now.date()), hm(now));
    let (heading, footer) = if german {
        ("## Zusammenfassung", format!("_KI-Zusammenfassung von {source} am {stamp}{kind}. Bitte vor dem Weitergeben prüfen._"))
    } else {
        ("## Summary", format!("_AI summary by {source} on {stamp}{kind}. Please review before sharing._"))
    };
    let block = [heading, "", &with_newlines(summary.trim(), nl), "", &footer].join(nl) + nl;

    let placed = if let Some(old) = find_summary(text) {
        format!("{}{block}{}", &text[..old.start], &text[old.end..])
    } else if let Some(at) = my_notes_range(text).map(|r| r.start).or_else(|| TRANSCRIPT_HEADING.find(text).map(|m| m.start())) {
        format!("{}{block}{nl}{}", &text[..at], &text[at..])
    } else {
        // A note without a transcript heading (written by hand): append.
        format!("{text}{}{block}", nl.repeat(if text.ends_with('\n') { 1 } else { 2 }))
    };
    mark_ai_summary(&placed, source, nl)
}

/// `ai-generated: summary` and `ai-model: "…"` in the frontmatter; a note without one stays as it is.
fn mark_ai_summary(text: &str, source: &str, nl: &str) -> String {
    static AI_LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^ai-(?:generated|model): .*\r?\n").unwrap());
    let front = frontmatter(text);
    if front.is_empty() {
        return text.to_string();
    }
    let mut block = AI_LINES.replace_all(front, "").into_owned();
    let close = block.rfind("---").unwrap_or(block.len());
    block.insert_str(close, &format!("ai-generated: summary{nl}ai-model: {}{nl}", yaml(source)));
    block + &text[front.len()..]
}

// ---- The user's own notes --------------------------------------------------------------------------

/// The "## My notes" / "## Meine Notizen" section, up to the next section.
fn my_notes_range(text: &str) -> Option<Range<usize>> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## (?:My notes|Meine Notizen)[ \t]*\r?\n").unwrap());
    let heading = HEADING.find(text)?;
    Some(heading.start()..SECTION.find_at(text, heading.end()).map_or(text.len(), |m| m.start()))
}

pub fn has_my_notes(text: &str) -> bool {
    my_notes_range(text).is_some()
}

/// The note with the notes the user typed during the call as their own section between summary and
/// transcript: replaced when there is one, removed when `notes` is empty. The summary builds on them.
pub fn apply_my_notes(text: &str, notes: &str) -> String {
    let nl = newline(text);
    let block = if notes.trim().is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = with_newlines(notes.trim(), nl).split(nl).map(my_notes_line).collect();
        [if is_german(text) { "## Meine Notizen" } else { "## My notes" }, "", &lines.join(nl), "", ""].join(nl)
    };

    if let Some(old) = my_notes_range(text) {
        return format!("{}{block}{}", &text[..old.start], &text[old.end..]);
    }
    if block.is_empty() {
        return text.to_string();
    }
    match TRANSCRIPT_HEADING.find(text) {
        Some(at) => format!("{}{block}{}", &text[..at.start()], &text[at.start()..]),
        None => format!("{text}{}{block}", nl.repeat(if text.ends_with('\n') { 1 } else { 2 })),
    }
}

/// A "## " heading of the user's would end the section early, so it goes one level down. Notes are typed
/// one point per line, which Markdown would run together into one paragraph: plain lines become list
/// items, lines that already are Markdown (list, heading, quote, table, code) stay as typed.
fn my_notes_line(line: &str) -> String {
    let line = match line.strip_prefix("## ").or_else(|| line.strip_prefix("# ")) {
        Some(rest) => format!("### {rest}"),
        None => line.to_string(),
    };
    let s = line.trim_start_matches([' ', '\t']).as_bytes();
    let spaced = |at: usize| matches!(s.get(at), Some(b' ' | b'\t'));
    let digits = s.iter().take_while(|b| b.is_ascii_digit()).count();
    let markdown = (matches!(s.first(), Some(b'-' | b'*' | b'+')) && spaced(1))
        || (digits > 0 && matches!(s.get(digits), Some(b'.' | b')')) && spaced(digits + 1))
        || matches!(s.first(), Some(b'>' | b'|' | b'#'))
        || s.starts_with(b"```");
    if line.trim().is_empty() || markdown { line } else { format!("- {line}") }
}

// ---- Renaming ---------------------------------------------------------------------------------------

/// The name as a speaker label, or none when it cannot be one: empty, longer than 60 characters, or with
/// a character that would break the transcript line format.
pub fn clean_speaker_name(name: &str) -> Option<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = (1..=60).contains(&name.chars().count()) && !name.contains([':', '*', '[', ']', '#', '|']);
    fits.then_some(name)
}

/// The note with speaker `from` called `to` in every transcript line ("**[00:01:02] from:**" and
/// "**from:**"). A numbered label such as "Participant 2" is no ordinary word, so it is also replaced
/// in the summary; a plain one like "Participants" is left alone there. A name suggested for `from`
/// is settled with it.
pub fn rename_speaker(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() || from == to {
        return text.to_string();
    }
    let front = frontmatter(text);
    let line = Regex::new(&format!(r"(\*\*(?:\[\d{{1,2}}:\d{{2}}:\d{{2}}\] )?){}(:\*\*)", regex::escape(from))).unwrap();
    let mut renamed = line.replace_all(&text[front.len()..], |c: &regex::Captures| format!("{}{to}{}", &c[1], &c[2])).into_owned();
    if from.rsplit_once(' ').is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        renamed = replace_whole(&renamed, from, to);
    }
    // The frontmatter's speakers list follows; a name that is already there is not listed twice.
    let item = |name: &str| Regex::new(&format!(r"(?m)^([ \t]+- ){}(\r?\n)", regex::escape(&yaml(name)))).unwrap();
    let front = if item(to).is_match(front) { item(from).replace(front, "").into_owned() } else { item(from).replace(front, |c: &regex::Captures| format!("{}{}{}", &c[1], yaml(to), &c[2])).into_owned() };
    names::drop_suggested_name(&format!("{front}{renamed}"), from)
}

/// One line of the transcript given to another speaker: the turn at `clock` ("00:01:02") that `from` speaks goes
/// to `to`, for the line speaker separation gave to the wrong voice. The frontmatter's speakers list follows.
pub fn set_line_speaker(text: &str, clock: &str, from: &str, to: &str) -> String {
    let line = Regex::new(&format!(r"(?m)^\*\*\[{}\] {}:\*\*", regex::escape(clock), regex::escape(from))).unwrap();
    let changed = line.replace(text, regex::NoExpand(&format!("**[{clock}] {to}:**")));
    refresh_speakers(&changed)
}

/// The frontmatter's speakers list read again from the transcript, if the note has one: every label but the user's
/// and an other side whose voices were not told apart, in the order they first speak.
fn refresh_speakers(text: &str) -> String {
    static LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\*\*\[[^\]]*\] ([^:*]+):\*\*").unwrap());
    let front = frontmatter(text);
    let Some(list) = SPEAKERS_LIST.find(front) else { return text.to_string() };
    let mut names: Vec<&str> = Vec::new();
    for c in LABEL.captures_iter(body(text)) {
        let name = c.get(1).map_or("", |m| m.as_str().trim());
        if !crate::transcript::is_me(name) && !["Participants", "Teilnehmer"].contains(&name) && !names.contains(&name) {
            names.push(name);
        }
    }
    let nl = newline(text);
    let new_list = if names.is_empty() {
        String::new()
    } else {
        names.iter().fold(format!("speakers:{nl}"), |s, n| format!("{s}  - {}{nl}", yaml(n)))
    };
    format!("{}{new_list}{}{}", &front[..list.start()], &front[list.end()..], &text[front.len()..])
}

/// Replaces `from` where no letter or digit touches it: "Participant 2" but not "Participant 20".
fn replace_whole(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, _) in text.match_indices(from) {
        let before = text[..at].chars().next_back();
        let after = text[at + from.len()..].chars().next();
        if at >= last && !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric) {
            out.push_str(&text[last..at]);
            out.push_str(to);
            last = at + from.len();
        }
    }
    out + &text[last..]
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?Rm)^# (.+?)[ \t]*$").unwrap());

/// The note's title: its heading, else the frontmatter title.
pub fn title(text: &str) -> Option<String> {
    HEADING.captures(text).map(|c| c[1].trim().to_string()).or_else(|| front_value(text, "title"))
}

/// The note with heading and frontmatter title set to `title`. The first title stays as `recorded-as`:
/// the recordings on disk are named after it and found by it. Unchanged when the heading is no longer
/// `old` (renamed by hand meanwhile).
pub fn retitle(text: &str, old: &str, title: &str) -> String {
    let Some(heading) = HEADING.captures(text).filter(|c| c[1].trim() == old).and_then(|c| c.get(0)) else {
        return text.to_string();
    };
    let title = one_line(title);
    let text = format!("{}# {title}{}", &text[..heading.start()], &text[heading.end()..]);

    static FRONT_TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?Rm)^title: .*$").unwrap());
    let front = frontmatter(&text);
    let Some(line) = FRONT_TITLE.find(front) else { return text };
    let keep = if front.contains("\nrecorded-as: ") { String::new() } else { format!("{}recorded-as: {}", newline(&text), yaml(old)) };
    format!("{}title: {}{keep}{}", &text[..line.start()], yaml(&title), &text[line.end()..])
}

/// Renames a call: heading, frontmatter title and file name, which keeps its date and time. Returns the
/// note's new path (the history's id for it).
pub fn rename(path: &Path, title: &str) -> Result<PathBuf> {
    let title = one_line(title);
    if title.is_empty() {
        bail!(t("Please enter a title.", "Bitte einen Titel eingeben."));
    }
    update(path, |text| match self::title(text) {
        Some(old) => retitle(text, &old, &title),
        None => text.to_string(),
    })?;

    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let stamp = stem.get(..16).filter(|s| PrimitiveDateTime::parse(s.trim_end(), time::macros::format_description!("[year]-[month]-[day] [hour][minute]")).is_ok());
    let target = path.with_file_name(format!("{}{}.md", stamp.unwrap_or_default(), safe_file_name(&title, 80)));
    let same = target.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    if target == path {
        return Ok(target);
    }
    // A change of case only is the same file on Windows and macOS: rename it as it is.
    let target = if same { target } else { unique(target) };
    fs::rename(path, &target).with_context(|| t("The note could not be renamed. Is it open in another program?", "Die Notiz ließ sich nicht umbenennen. Ist sie noch in einem anderen Programm geöffnet?"))?;
    Ok(target)
}

// ---- After a note is written -------------------------------------------------------------------------

/// Runs the user's command once a note is written, e.g. a script that files it somewhere, in the
/// background. Call titles come from whoever organised the call, so they never go through a shell: the
/// command is split into program and arguments, `{note}`, `{title}` and `{date}` are filled into single
/// arguments, and the values are also given as NOFORGETTI_NOTE, NOFORGETTI_TITLE and NOFORGETTI_DATE.
pub fn run_after_note_command(command: &str, note: &Path, title: &str, day: Date) {
    let mut parts = split_command(command);
    if parts.is_empty() {
        return;
    }
    let program = parts.remove(0);
    let (note_text, day) = (note.to_string_lossy().into_owned(), date(day));
    let fill = |arg: &str| {
        [("{note}", note_text.as_str()), ("{title}", title), ("{date}", day.as_str())]
            .iter()
            .fold(arg.to_string(), |a, (key, value)| Regex::new(&format!("(?i){}", regex::escape(key))).unwrap().replace_all(&a, regex::NoExpand(value)).into_owned())
    };
    let mut command = std::process::Command::new(&program);
    command
        .args(parts.iter().map(|a| fill(a)))
        .env("NOFORGETTI_NOTE", &note_text)
        .env("NOFORGETTI_TITLE", title)
        .env("NOFORGETTI_DATE", &day)
        .current_dir(note.parent().unwrap_or(Path::new(".")))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up after every call
    }
    // Only the exit code is logged: the command's output may quote the note.
    std::thread::spawn(move || match command.status() {
        Ok(status) => log::info!("After-note command finished: {status}."),
        Err(e) => log::warn!("After-note command could not start: {e}"),
    });
}

/// Splits at spaces outside double quotes; the quotes themselves go.
fn split_command(command: &str) -> Vec<String> {
    let (mut parts, mut current, mut quoted, mut started) = (Vec::new(), String::new(), false, false);
    for c in command.trim().chars() {
        match c {
            '"' => (quoted, started) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if started {
                    parts.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        parts.push(current);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    fn meeting(title: &str) -> Meeting {
        Meeting {
            title: title.into(),
            app: Some("Teams".into()),
            call_start: datetime!(2026-03-04 14:30),
            start: datetime!(2026-03-04 14:30),
            end: datetime!(2026-03-04 15:15),
            model: "Parakeet".into(),
            audio: Vec::new(),
            recovered: false,
            pauses: Vec::new(),
        }
    }

    fn line(speaker: Speaker, start: f64, text: &str) -> Line {
        Line { start, end: start + 2.0, speaker, text: text.into() }
    }

    #[test]
    fn writes_a_new_note_with_frontmatter_at_the_dated_path() {
        let _english = crate::i18n::test_language(false);
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), &meeting("Weekly sync"), &[line(Speaker::Others, 0.0, "Hello everyone.")]).unwrap();

        assert_eq!(path, dir.path().join("Meetings").join("2026-03").join("2026-03-04 1430 Weekly sync.md"));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(
            "---\ntype: meeting\ntitle: \"Weekly sync\"\ndate: 2026-03-04\nstart: 14:30\nend: 15:15\nduration: 45m\nsource: noforgetti\napp: \"Teams\"\ntags:\n  - meeting\n  - teams\n  - auto-transcribed\n---\n\n# Weekly sync\n\n"
        ), "{text}");
        assert!(text.contains("> [!info] Recorded 2026-03-04 14:30–15:15 (45m) · transcribed locally with `Parakeet`\n\n## Transcript\n\n"));
        assert!(text.contains("**[00:00:00] Participants:** Hello everyone.\n"));
        assert_eq!(front_value(&text, "title").as_deref(), Some("Weekly sync"));
    }

    #[test]
    fn the_other_sides_voices_are_listed_in_the_frontmatter_and_follow_renames() {
        let _english = crate::i18n::test_language(false);
        let dir = tempfile::tempdir().unwrap();
        let lines = [line(Speaker::Me, 0.0, "Hi."), line(Speaker::Participant(2), 3.0, "Hello."), line(Speaker::Participant(1), 1.0, "Morning."), line(Speaker::Participant(2), 9.0, "Again.")];
        let path = write(dir.path(), &meeting("Weekly"), &lines).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("speakers:\n  - \"Participant 1\"\n  - \"Participant 2\"\ntags:\n"), "first to speak first, the user left out: {text}");

        let named = rename_speaker(&text, "Participant 1", "Mia Schulz");
        assert!(frontmatter(&named).contains("  - \"Mia Schulz\"\n  - \"Participant 2\"\n"), "{named}");
        // Both voices were Mia: she is listed once.
        let merged = rename_speaker(&named, "Participant 2", "Mia Schulz");
        assert_eq!(frontmatter(&merged).matches("Mia Schulz").count(), 1, "{merged}");

        // One line was Participant 2's, not Mia's; then Mia's last line goes to Participant 2 too, and she is gone.
        let one_line = set_line_speaker(&named, "00:00:01", "Mia Schulz", "Participant 2");
        assert!(one_line.contains("**[00:00:01] Participant 2:** Morning.") && one_line.contains("**[00:00:03] Participant 2:** Hello."), "{one_line}");
        assert!(frontmatter(&one_line).contains("speakers:\n  - \"Participant 2\"\ntags:"), "{one_line}");
        assert_eq!(set_line_speaker(&named, "00:09:59", "Mia Schulz", "X"), named, "no such line: nothing changes");

        let one_voice = write(dir.path(), &meeting("Other"), &[line(Speaker::Others, 0.0, "Hello.")]).unwrap();
        assert!(!fs::read_to_string(one_voice).unwrap().contains("speakers:"), "an other side not told apart has no people of its own");

        let again = retranscribed(&text, &[line(Speaker::Participant(1), 0.0, "New."), line(Speaker::Participant(2), 2.0, "Too."), line(Speaker::Participant(3), 4.0, "Three.")], "Parakeet").unwrap();
        assert!(frontmatter(&again).contains("speakers:\n  - \"Participant 1\"\n  - \"Participant 2\"\n  - \"Participant 3\"\ntags:"), "{again}");
    }

    #[test]
    fn an_edit_and_a_summary_arriving_meanwhile_are_put_together() {
        let base = "# Call\n\n## Transcript\n\n**[00:00:01] Mia:** Hello wrold.\n";
        let mine = base.replace("wrold", "world");
        let theirs = base.replace("## Transcript", "## Summary\n\nThey met.\n\n## Transcript");
        let both = merge(base, &mine, &theirs).unwrap();
        assert_eq!(both, "# Call\n\n## Summary\n\nThey met.\n\n## Transcript\n\n**[00:00:01] Mia:** Hello world.\n");
        assert_eq!(merge(base, &mine, base).unwrap(), mine);
        assert_eq!(merge(base, base, &theirs).unwrap(), theirs);
        // Both changed the same sentence (the summary written again while the user corrected it): not guessed.
        let old = theirs.as_str();
        let clash = old.replace("They met.", "They talked.");
        let redone = old.replace("They met.", "They agreed.");
        assert!(merge(old, &clash, &redone).is_none());
        // Umlauts at the edges of a change keep their bytes whole.
        assert_eq!(merge("aäb", "aäXb", "Yaäb").unwrap(), "YaäXb");
    }

    #[test]
    fn a_transcript_made_again_replaces_only_the_transcript() {
        let _english = crate::i18n::test_language(false);
        let dir = tempfile::tempdir().unwrap();
        let m = Meeting { pauses: vec![(datetime!(2026-03-04 14:40), datetime!(2026-03-04 14:45))], ..meeting("Weekly") };
        let path = write(dir.path(), &m, &[line(Speaker::Others, 0.0, "Old words."), line(Speaker::Me, 900.0, "After the pause.")]).unwrap();
        let text = apply_my_notes(&fs::read_to_string(&path).unwrap(), "- my point").replace('\n', "\r\n");

        let new = retranscribed(&text, &[line(Speaker::Participant(1), 2.0, "New words."), line(Speaker::Me, 960.0, "Later.")], "Cohere").unwrap();
        // Frontmatter and title stay; only the list of speakers is new.
        assert!(SPEAKERS_LIST.replace(&new, "").starts_with(&text[..text.find("> [!info]").unwrap()]), "{new}");
        assert!(frontmatter(&new).contains("speakers:\r\n  - \"Participant 1\"\r\ntags:"), "{new}");
        assert!(new.contains("transcribed locally with `Cohere`\r\n"), "{new}");
        assert!(new.contains("## My notes\r\n\r\n- my point\r\n"), "{new}");
        assert!(!new.contains("Old words."));
        assert!(new.contains("**[00:00:02] Participant 1:** New words.\r\n\r\n_(Recording paused 14:40–14:45)_\r\n\r\n**[00:16:00] Me:** Later.\r\n"), "{new}");
        assert!(!new.replace("\r\n", "").contains('\n'), "line endings stay Windows ones");

        // A name the user gave stays with the new voice that speaks at the same times.
        let named = rename_speaker(&new, "Participant 1", "Mia");
        let again = retranscribed(&named, &[line(Speaker::Participant(2), 2.5, "Hi again."), line(Speaker::Participant(1), 1000.0, "Someone else.")], "Parakeet").unwrap();
        assert!(again.contains("] Mia:** Hi again.") && again.contains("] Participant 1:** Someone else."), "{again}");

        // A section the user added after the transcript stays.
        let added = format!("{new}\r\n## Follow-up\r\n\r\n- call Mia back\r\n");
        let kept = retranscribed(&added, &[line(Speaker::Me, 1.0, "Fresh.")], "Parakeet").unwrap();
        assert!(kept.contains("**[00:00:01] Me:** Fresh.") && !kept.contains("New words."), "{kept}");
        assert!(kept.ends_with("\r\n## Follow-up\r\n\r\n- call Mia back\r\n"), "{kept}");

        let two_parts = format!("{text}\n---\n\n## 16:30 — Weekly\n\n> [!info] Recorded 2026-03-04 16:30–16:40 (10m)\n\n**[00:00:00] Me:** Part two.\n");
        assert!(retranscribed(&two_parts, &[], "Parakeet").is_none(), "a call in several parts is not made again");
    }

    #[test]
    fn later_parts_of_a_call_share_its_note_and_other_calls_never_overwrite_one() {
        let dir = tempfile::tempdir().unwrap();
        let first = write(dir.path(), &meeting("Weekly"), &[line(Speaker::Me, 1.0, "Part one.")]).unwrap();
        let original = fs::read_to_string(&first).unwrap();

        let part = Meeting { start: datetime!(2026-03-04 16:30), end: datetime!(2026-03-04 16:40), ..meeting("Weekly") };
        assert_eq!(write(dir.path(), &part, &[line(Speaker::Me, 0.0, "Part two.")]).unwrap(), first);
        let text = fs::read_to_string(&first).unwrap();
        assert!(text.starts_with(&original));
        assert!(text[original.len()..].contains("## 16:30 — Weekly"));
        assert!(!text[original.len()..].contains("type: meeting"));

        // Another call with the same title in the same minute: its own note.
        let second = write(dir.path(), &meeting("Weekly"), &[]).unwrap();
        assert_eq!(second.file_name().unwrap(), "2026-03-04 1430 Weekly (2).md");
        assert_eq!(fs::read_to_string(&first).unwrap(), text);
    }

    #[test]
    fn a_pause_is_marked_where_it_happened() {
        let _german = crate::i18n::test_language(true);
        let dir = tempfile::tempdir().unwrap();
        let m = Meeting { pauses: vec![(datetime!(2026-03-04 14:40), datetime!(2026-03-04 14:44))], ..meeting("P") };
        let lines = [line(Speaker::Me, 60.0, "Vorher."), line(Speaker::Me, 1000.0, "Nachher.")];
        let text = fs::read_to_string(write(dir.path(), &m, &lines).unwrap()).unwrap();
        let (a, b, c) = (text.find("Vorher").unwrap(), text.find("(Aufnahme pausiert 14:40–14:44)").unwrap(), text.find("Nachher").unwrap());
        assert!(a < b && b < c, "{text}");
    }

    #[test]
    fn audio_and_the_crash_mark_go_into_the_frontmatter() {
        let dir = tempfile::tempdir().unwrap();
        let m = Meeting { audio: vec![PathBuf::from(r"C:\rec\a_system.m4a")], recovered: true, app: None, ..meeting("x") };
        let text = fs::read_to_string(write(dir.path(), &m, &[]).unwrap()).unwrap();
        assert!(text.contains("recovered: true\naudio:\n  - \"C:\\\\rec\\\\a_system.m4a\"\ntags:\n  - meeting\n  - auto-transcribed\n"), "{text}");
        assert_eq!(front_list(&text, "audio"), [r"C:\rec\a_system.m4a"]);
    }

    #[test]
    fn titles_become_safe_file_names() {
        let _english = crate::i18n::test_language(false);
        assert_eq!(safe_file_name("Q3: Budget / Plan?", 80), "Q3 Budget Plan");
        assert_eq!(safe_file_name("..", 80), "Untitled");
        assert_eq!(safe_file_name("Weekly. ", 80), "Weekly");
        assert_eq!(safe_file_name("a\nb\tc", 80), "a b c");
        assert_eq!(safe_file_name(&"x".repeat(100), 80).len(), 80);
        let path = note_path(Path::new("n"), datetime!(2026-12-18 09:05), "../../etc/passwd");
        assert_eq!(path, Path::new("n").join("Meetings").join("2026-12").join("2026-12-18 0905 .. .. etc passwd.md"));
    }

    const GERMAN_NOTE: &str = "---\ntype: meeting\ntitle: \"Weekly\"\nsource: noforgetti\n---\n\n# Weekly\n\n## Transkript\n\n**[00:00:01] Ich:** Hallo.\n";

    #[test]
    fn my_notes_go_before_the_transcript_and_are_replaced_or_removed_later() {
        let note = body(GERMAN_NOTE);
        let first = apply_my_notes(note, "Firewall bis März\nPortliste");
        assert_eq!(first, "\n# Weekly\n\n## Meine Notizen\n\n- Firewall bis März\n- Portliste\n\n## Transkript\n\n**[00:00:01] Ich:** Hallo.\n");
        let second = apply_my_notes(&first, "Nur noch das");
        assert!(second.contains("## Meine Notizen\n\n- Nur noch das\n\n## Transkript"));
        assert_eq!(apply_my_notes(&second, "  "), note);

        let typed = apply_my_notes(note, "Firewall\n- schon Liste\n1. Nummer\n> Zitat\n\nNach Leerzeile\n## Budget");
        assert!(typed.contains("- Firewall\n- schon Liste\n1. Nummer\n> Zitat\n\n- Nach Leerzeile\n### Budget\n"), "{typed}");
    }

    #[test]
    fn the_summary_goes_on_top_and_is_marked_as_ai_generated() {
        let with_notes = apply_my_notes(GERMAN_NOTE, "Firewall");
        let now = datetime!(2026-12-15 10:00);
        let once = apply_summary(&with_notes, "### Kurzfassung\nGut.", "Ollama (q)", now, None);
        assert!(once.find("## Zusammenfassung").unwrap() < once.find("## Meine Notizen").unwrap());
        assert!(once.contains("_KI-Zusammenfassung von Ollama (q) am 2026-12-15 10:00. Bitte vor dem Weitergeben prüfen._\n"));
        assert!(once.contains("source: noforgetti\nai-generated: summary\nai-model: \"Ollama (q)\"\n---\n"));
        assert_eq!(summary_text(&once).as_deref(), Some("### Kurzfassung\nGut."));

        let again = apply_summary(&once, "Neu.", "Qwen", now, Some("Kundengespräch"));
        assert_eq!(again.matches("## Zusammenfassung").count(), 1);
        assert_eq!(again.matches("ai-model:").count(), 1);
        assert!(again.contains("ai-model: \"Qwen\"") && again.contains(", Vorlage Kundengespräch."));
        assert!(again.contains("## Meine Notizen\n\n- Firewall"));

        // Windows line ends stay Windows line ends.
        let crlf = GERMAN_NOTE.replace('\n', "\r\n");
        let summarised = apply_summary(&crlf, "Gut.\nSehr gut.", "Qwen", now, None);
        assert!(!summarised.replace("\r\n", "").contains('\n'));
        assert_eq!(summary_text(&summarised).as_deref(), Some("Gut.\nSehr gut."));
    }

    #[test]
    fn a_summary_written_by_hand_is_kept() {
        let hand = GERMAN_NOTE.replace("## Transkript", "## Zusammenfassung\n\nMeine eigene.\n\n## Transkript");
        assert!(!has_summary(&hand));
        assert!(apply_summary(&hand, "KI.", "Qwen", datetime!(2026-12-15 10:00), None).contains("Meine eigene."));
    }

    const ENGLISH_NOTE: &str = "# Weekly\n\n## Summary\n\n- **Participant 2:** sends the offer\n- The participants agreed. Participant 20 was not there.\n\n## Transcript\n\n**[00:00:01] Participant 2:** Hello.\n\n**[00:00:04] Me:** Hi, Participant 2 here?\n\n**[00:00:06] Participants:** Yes.\n\n**Participant 2:** A line without a time.\n";

    #[test]
    fn renames_a_numbered_speaker_everywhere_but_a_plain_one_only_as_speaker() {
        let renamed = rename_speaker(ENGLISH_NOTE, "Participant 2", "Mia");
        for expected in ["**[00:00:01] Mia:** Hello.", "**Mia:** A line without a time.", "- **Mia:** sends the offer", "Hi, Mia here?", "Participant 20 was not there."] {
            assert!(renamed.contains(expected), "{expected}");
        }
        let plain = rename_speaker(ENGLISH_NOTE, "Participants", "Team Nord");
        assert!(plain.contains("**[00:00:06] Team Nord:** Yes.") && plain.contains("The participants agreed."));

        assert_eq!(clean_speaker_name("  Mia   Beispiel "), Some("Mia Beispiel".into()));
        assert_eq!(clean_speaker_name("Dr. Ünal-Schmidt"), Some("Dr. Ünal-Schmidt".into()));
        assert_eq!(clean_speaker_name("Mia: the boss"), None);
        assert_eq!(clean_speaker_name("**Mia**"), None);
        assert_eq!(clean_speaker_name(""), None);
    }

    #[test]
    fn retitling_keeps_the_recorded_name_and_leaves_a_hand_made_title_alone() {
        let note = "---\ntype: meeting\ntitle: \"Teams Meeting\"\nsource: noforgetti\n---\n\n# Teams Meeting\n\nText.\n";
        let renamed = retitle(note, "Teams Meeting", "Server-Umzug");
        assert!(renamed.contains("title: \"Server-Umzug\"\nrecorded-as: \"Teams Meeting\"\n"));
        assert!(renamed.contains("\n# Server-Umzug\n"));
        let again = retitle(&renamed, "Server-Umzug", "Umzug");
        assert_eq!(again.matches("recorded-as:").count(), 1);

        let by_hand = note.replace("# Teams Meeting", "# Mein Titel");
        assert_eq!(retitle(&by_hand, "Teams Meeting", "Server-Umzug"), by_hand);
    }

    #[test]
    fn renaming_a_note_renames_the_file_and_keeps_its_date() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), &meeting("Teams Meeting"), &[]).unwrap();
        let renamed = rename(&path, "Budget: 2027").unwrap();
        assert_eq!(renamed.file_name().unwrap(), "2026-03-04 1430 Budget 2027.md");
        assert!(!path.exists());
        let text = read(&renamed).unwrap();
        assert!(text.contains("\n# Budget: 2027\n") && text.contains("recorded-as: \"Teams Meeting\""));
        assert!(rename(&renamed, "  ").is_err());
    }

    #[test]
    fn updating_keeps_the_byte_order_mark_and_refuses_other_encodings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("n.md");
        fs::write(&path, b"\xEF\xBB\xBF# A\n").unwrap();
        assert!(update(&path, |t| t.replace("# A", "# B")).unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"\xEF\xBB\xBF# B\n");
        assert!(!update(&path, |t| t.to_string()).unwrap());

        fs::write(&path, b"# M\xFCller\n").unwrap(); // Latin-1
        assert!(update(&path, |t| t.to_uppercase()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"# M\xFCller\n");
    }

    #[test]
    fn after_note_commands_keep_each_value_in_one_argument() {
        assert_eq!(split_command(r#""C:\My Scripts\file.cmd" -Note {note} "{title}""#), [r"C:\My Scripts\file.cmd", "-Note", "{note}", "{title}"]);
        assert!(split_command("   ").is_empty());
    }
}
