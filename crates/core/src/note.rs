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
    /// A sentence above the transcript, as when the file is incomplete; empty for none.
    pub remark: String,
}

/// Writes the note for a call under `notes_dir` and returns its path. A later part of a call is added
/// to the note of its first part; anything else gets a new file, " (2)" if the name is taken. An
/// existing note is never overwritten.
pub fn write(notes_dir: &Path, meeting: &Meeting, lines: &[Line]) -> Result<PathBuf> {
    let path = note_path(notes_dir, meeting.call_start, &meeting.title);
    fs::create_dir_all(path.parent().unwrap_or(notes_dir)).map_err(|e| not_saved(e, notes_dir))?;
    let _lock = lock();

    if meeting.start > meeting.call_start && path.exists() {
        let nl = newline(&fs::read_to_string(&path)?);
        let section = with_newlines(&continued(meeting, lines), nl);
        let mut file = fs::OpenOptions::new().append(true).open(&path).map_err(|e| not_saved(e, notes_dir))?;
        let before = file.metadata()?.len();
        // Half a section would be followed by a whole one at the next try.
        file.write_all(section.as_bytes()).inspect_err(|_| drop(file.set_len(before))).map_err(|e| not_saved(e, notes_dir))?;
        log::info!("Note continued with the next part of the call.");
        return Ok(path);
    }

    let path = unique(path);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| not_saved(e, notes_dir))?;
    if let Err(e) = file.write_all(new_note(meeting, lines).as_bytes()) {
        // Half a note would stay in the list, with a whole one beside it after the next try.
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(not_saved(e, notes_dir));
    }
    log::info!("Note written ({} lines).", lines.len());
    Ok(path)
}

/// Why a note could not be written, in words; what the system said goes along for the log.
fn not_saved(e: std::io::Error, notes_dir: &Path) -> anyhow::Error {
    let text = if disk_full(&e) {
        disk_full_text().to_string()
    } else {
        format!("{} {}", t("The note cannot be saved. May Noforgetti write to this folder?", "Die Notiz lässt sich nicht speichern. Darf Noforgetti in diesen Ordner schreiben?"), notes_dir.display())
    };
    anyhow::Error::new(e).context(text)
}

fn disk_full_text() -> &'static str {
    t("The disk is full. Free some space, then try again.", "Die Festplatte ist voll. Schaff etwas Platz, dann versuch es noch einmal.")
}

/// What to say when something failed because the room ran out, wherever that was; none for any other reason.
pub fn no_room(e: &anyhow::Error) -> Option<&'static str> {
    let full = e.chain().any(|e| match e.downcast_ref::<hound::Error>() {
        Some(hound::Error::IoError(e)) => disk_full(e),
        _ => e.downcast_ref::<std::io::Error>().is_some_and(disk_full),
    });
    full.then(disk_full_text)
}

/// Whether there is no room left, on the disk or in the share the user has of it.
pub fn disk_full(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull, WriteZero};
    matches!(e.kind(), StorageFull | QuotaExceeded | WriteZero)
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

/// Makes any text safe as one file or folder name: characters Windows or macOS refuse become a space, and so do those that
/// Obsidian cannot link to (`[ ] # ^`),
/// trailing dots and spaces go (Windows drops them and the folder could not be opened), and an empty
/// result is "Untitled". At most `max` characters.
pub fn safe_file_name(value: &str, max: usize) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        let bad = c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '[' | ']' | '#' | '^');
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

pub fn new_note(m: &Meeting, lines: &[Line]) -> String {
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
            let _ = writeln!(s, "  - {}", yaml(&short_path(file)));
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

static SPEAKERS_LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^speakers:[ \t]*(?:\[.*\][ \t]*)?\r?\n(?:[ \t]*- .*\r?\n)*").unwrap());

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
/// (turn times are seconds of audio from the part's start, so the wall clock is `m.start` plus them and the pauses so far).
fn transcript_markdown(lines: &[Line], m: &Meeting) -> String {
    let turns = transcript::turns(lines);
    let mut pauses: Vec<_> = m.pauses.iter().filter(|(from, to)| to > from).collect();
    pauses.sort();
    let mut pauses = pauses.into_iter().peekable();
    let marker = |(from, to): &(PrimitiveDateTime, PrimitiveDateTime)| {
        format!("_({} {}–{})_\n\n", t("Recording paused", "Aufnahme pausiert"), hm(*from), hm(*to))
    };
    let mut s = if m.remark.is_empty() { String::new() } else { format!("_({})_\n\n", m.remark) };
    let mut paused = time::Duration::ZERO;
    for turn in &turns {
        let secs = turn.start.max(0.0) as u64;
        while let Some(p) = pauses.next_if(|(from, _)| *from <= m.start + paused + time::Duration::seconds(secs as i64)) {
            s.push_str(&marker(p));
            paused += p.1 - p.0;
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
    // A clock time before the one it follows is past midnight.
    let next = |time: PrimitiveDateTime, before: PrimitiveDateTime| if time < before { time + time::Duration::DAY } else { time };
    let pause = |c: regex::Captures| {
        let from = next(clock(&c[1], &c[2])?, start);
        Some((from, next(next(clock(&c[3], &c[4])?, start), from)))
    };
    let pauses = PAUSE.captures_iter(&text[heading.end()..]).filter_map(pause).collect();
    // The file is as incomplete as before.
    static REMARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*_\(((?:This file is|Diese Datei ist) .+)\)_").unwrap());
    let remark = REMARK.captures(&text[heading.end()..]).map(|c| c[1].to_string()).unwrap_or_default();
    let m = Meeting { title: String::new(), app: None, call_start: start, start, end: start, model: model.into(), audio: Vec::new(), recovered: false, pauses, remark };
    let head = MODEL.replace(&text[..heading.end()], |c: &regex::Captures| format!("{}{model}{}", &c[1], &c[2]));
    // Only the transcript is replaced: a section the user added after it ("## Follow-up") stays.
    static NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## ").unwrap());
    let end = NEXT.find(&text[heading.end()..]).map_or(text.len(), |m| heading.end() + m.start());
    let lines = keep_names(&text[heading.end()..end], lines);
    let tail = if end < text.len() { format!("{nl}{}", &text[end..]) } else { String::new() };
    Some(refresh_speakers(&format!("{head}{nl}{nl}{}{tail}", with_newlines(&transcript_markdown(&lines, &m), nl))))
}

/// The note without the words that were said, for "Keep transcripts". What was made of them stays: the summary, the user's
/// own notes and sections, who was there and how long it took. None when there is no transcript any more, and when there is
/// no summary: then nothing would be left of the call.
pub fn without_transcript(text: &str, day: Date) -> Option<String> {
    let heading = TRANSCRIPT_HEADING.find(text).filter(|_| has_summary(text))?;
    let nl = newline(text);
    let (mut parts, mut rest, mut said, mut inside) = (String::new(), String::new(), false, true);
    for line in text[heading.end()..].split_inclusive('\n') {
        let bare = line.trim_end();
        // The next part of the call belongs to it ("## 15:30 — Title"), a section of the user's does not.
        inside = if bare.starts_with("## ") { is_part_heading(&bare[3..]) } else { inside };
        if !inside {
            rest.push_str(line);
        } else if bare.starts_with("## ") || crate::history::begins_part(bare) {
            let _ = write!(parts, "{bare}{nl}{nl}");
        } else {
            said |= bare.starts_with("**[");
        }
    }
    if !said {
        return None;
    }
    // The times in the summary led to lines that are gone.
    let bare = crate::summary::evidence::without_times(&summary_text(text)?);
    let gone = if is_german(text) { format!("_(Das Transkript wurde am {:02}.{:02}.{} gelöscht, wie eingestellt.)_", day.day(), u8::from(day.month()), day.year()) } else { format!("_(The transcript was deleted on {}, as set.)_", date(day)) };
    let head = set_summary_text(&text[..heading.end()], &bare);
    Some(format!("{head}{nl}{nl}{gone}{nl}{}{parts}{rest}", if parts.is_empty() && rest.is_empty() { "" } else { nl }))
}

/// "15:30 — Title", as the heading of a later part of a call is written.
pub fn is_part_heading(rest: &str) -> bool {
    static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d\d:\d\d — ").unwrap());
    PART.is_match(rest)
}

fn keep_names(old: &str, lines: &[Line]) -> Vec<Line> {
    let names = kept_names(old, lines);
    let named = |l: &Line| names.get(&l.speaker.label()).map_or(l.speaker.clone(), |name| Speaker::Named(name.clone()));
    lines.iter().map(|l| Line { speaker: named(l), ..l.clone() }).collect()
}

/// Names the user gave in the old transcript, for the voices of the new one: each voice without a name takes that of
/// the old speaker who talked during at least half of what it says, if that speaker had one (not "Participant 2" and
/// not the user). A name goes to one voice only. Label to name.
pub fn kept_names(old: &str, lines: &[Line]) -> std::collections::HashMap<String, String> {
    static TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\*\*\[(\d{1,2}):(\d{2}):(\d{2})\] ([^:*]+):\*\*").unwrap());
    let generic = |name: &str| crate::transcript::is_me(name) || ["Participants", "Teilnehmer"].contains(&name);
    // Old turns as (from, to, name), each until the next one starts.
    let starts: Vec<(f64, String)> = TURN
        .captures_iter(old)
        .map(|c| (c[1].parse::<f64>().unwrap_or(0.0) * 3600.0 + c[2].parse::<f64>().unwrap_or(0.0) * 60.0 + c[3].parse::<f64>().unwrap_or(0.0), c[4].trim().to_string()))
        .collect();
    let old_turns: Vec<(f64, f64, &str)> =
        starts.iter().enumerate().map(|(i, (s, n))| (*s, starts.get(i + 1).map_or(f64::MAX, |n| n.0), n.as_str())).collect();
    let mut overlap: std::collections::HashMap<(String, &str), f64> = std::collections::HashMap::new();
    let mut said: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for l in lines.iter().filter(|l| matches!(l.speaker, Speaker::Participant(_) | Speaker::Others)) {
        *said.entry(l.speaker.label()).or_default() += l.end - l.start;
        for (from, to, name) in old_turns.iter().filter(|(_, _, n)| !crate::speakers::is_numbered(n) && !generic(n)) {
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
    for ((voice, name), overlap) in pairs {
        if overlap >= 0.5 * said[&voice] && !names.contains_key(&voice) && !names.values().any(|n| n == name) {
            names.insert(voice, name.to_string());
        }
    }
    names
}

/// The note text for the spike in the desktop app, which shows the transcript without saving a full note.
pub fn markdown(title: &str, me: &[crate::transcribe::Segment], others: &[crate::transcribe::Segment]) -> String {
    fn track(segments: &[crate::transcribe::Segment], speaker: Speaker) -> impl Iterator<Item = Line> + '_ {
        segments.iter().map(move |s| Line { start: s.start.into(), end: s.end.into(), speaker: speaker.clone(), text: s.text.clone() })
    }
    let lines: Vec<Line> = track(me, Speaker::Me).chain(track(others, Speaker::Others)).collect();
    let spike = Meeting { title: title.into(), app: None, call_start: local_now(), start: local_now(), end: local_now(), model: String::new(), audio: Vec::new(), recovered: false, pauses: Vec::new(), remark: String::new() };
    format!("# {title}\n\n{}\n\n{}", t("## Transcript", "## Transkript"), transcript_markdown(&lines, &spike))
}

/// "45m" or "1h 5m", at least "1m", for the frontmatter and the info line.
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

/// A moment (Unix seconds) as this computer's clock shows it then: before or after the clocks change it is another hour.
pub fn local_at(unix: i64) -> PrimitiveDateTime {
    let at = time::OffsetDateTime::from_unix_timestamp(unix).unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let at = at.to_offset(time::UtcOffset::local_offset_at(at).unwrap_or(time::UtcOffset::UTC));
    PrimitiveDateTime::new(at.date(), at.time())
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

/// Writes a file and waits until it is on the disk. Swapped in before that, a power cut can leave an empty file under
/// the name of the good one.
pub fn write_through(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    std::io::Write::write_all(&mut file, bytes)?;
    file.sync_all()
}

/// Moves a file to the bin.
pub fn to_bin(path: &Path) -> Result<()> {
    Ok(bin().delete(path)?)
}

/// The recycle bin, or the Trash on the Mac.
pub(crate) fn bin() -> trash::TrashContext {
    #[allow(unused_mut)]
    let mut bin = trash::TrashContext::new();
    // Not by remote control of the Finder, which needs a permission of its own and plays a sound.
    #[cfg(target_os = "macos")]
    trash::macos::TrashContextExtMacos::set_delete_method(&mut bin, trash::macos::DeleteMethod::NsFileManager);
    bin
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
    // A summary changes the head of the note and its middle. Compared by themselves, what is typed between the two (the
    // title) does not count as the same place.
    let [b, m, t] = [base, mine, theirs].map(|text| frontmatter(text).len());
    if base[..b] == mine[..m] && base[..b] != theirs[..t] {
        return merge(&base[b..], &mine[m..], &theirs[t..]).map(|rest| format!("{}{rest}", &theirs[..t]));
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
    let written = write_through(&temp, &[bom, changed.as_bytes()].concat()).and_then(|_| {
        keep_marks(path, &temp);
        replace()
    });
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written.with_context(|| t("The note could not be saved", "Die Notiz ließ sich nicht speichern"))?;
    Ok(true)
}

/// What the Finder keeps beside a file (tags, comments) goes along to the one that takes its place.
pub(crate) fn keep_marks(_from: &Path, _to: &Path) {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let name = |path: &Path| std::ffi::CString::new(path.as_os_str().as_bytes());
        if let (Ok(from), Ok(to)) = (name(_from), name(_to)) {
            // SAFETY: two paths that end with a zero, and no state to keep. A note without marks is no error.
            unsafe { libc::copyfile(from.as_ptr(), to.as_ptr(), std::ptr::null_mut(), libc::COPYFILE_XATTR) };
        }
    }
}

static FRONTMATTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n.*?\r?\n---[ \t]*(?:\r?\n|\z)").unwrap());

/// The frontmatter block with its closing line, or "" when the note has none.
pub fn frontmatter(text: &str) -> &str {
    FRONTMATTER.find(text).map_or("", |m| m.as_str())
}

/// From the heading of the transcript on; a note without one is all transcript.
pub fn from_transcript(text: &str) -> &str {
    TRANSCRIPT_HEADING.find(text).map_or(text, |heading| &text[heading.end()..])
}

/// The note without its frontmatter.
pub fn body(text: &str) -> &str {
    &text[frontmatter(text).len()..]
}

/// A file as a note names it, with `~` for the home folder: a note that is passed on does not carry the name of its
/// writer's account.
pub fn short_path(file: &Path) -> String {
    let short = dirs::home_dir().and_then(|home| Some(Path::new("~").join(file.strip_prefix(home).ok()?)));
    short.as_deref().unwrap_or(file).to_string_lossy().into_owned()
}

/// The file behind a name from `short_path`; older notes carry the whole path.
pub fn full_path(name: &str) -> PathBuf {
    let below_home = name.strip_prefix("~/").or_else(|| name.strip_prefix("~\\"));
    below_home.and_then(|rest| Some(dirs::home_dir()?.join(rest))).unwrap_or_else(|| PathBuf::from(name))
}

/// A plain `key: value` from the frontmatter, quotes removed.
pub fn front_value(text: &str, key: &str) -> Option<String> {
    frontmatter(text).lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(':').map(|v| unquote(v.trim())))
}

/// The items of a `key:` list in the frontmatter: "  - item" lines, also without the indent, or `[a, b]` behind the key, as
/// other programs write it.
pub fn front_list(text: &str, key: &str) -> Vec<String> {
    let front = frontmatter(text);
    let mut lines = front.lines().skip_while(|l| !l.strip_prefix(key).is_some_and(|rest| rest.starts_with(':')));
    let Some(head) = lines.next().and_then(|l| l.split_once(':')).map(|(_, rest)| rest.trim()) else { return Vec::new() };
    if let Some(inside) = head.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return inside.split(',').map(|item| unquote(item.trim())).filter(|item| !item.is_empty()).collect();
    }
    std::iter::from_fn(|| lines.next().and_then(|l| l.trim_start().strip_prefix("- "))).filter(|_| head.is_empty()).map(|item| unquote(item.trim())).collect()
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

/// "\r\n" when the note uses Windows line ends (edited on Windows), else "\n".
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

/// The note with `markdown` as the words of its summary; heading and footer stay. Empty, the whole section goes.
pub fn set_summary_text(text: &str, markdown: &str) -> String {
    let Some(old) = find_summary(text) else { return text.to_string() };
    if markdown.trim().is_empty() {
        return format!("{}{}", &text[..old.start], text[old.end..].trim_start_matches(['\r', '\n']));
    }
    let nl = newline(text);
    let section = &text[old.clone()];
    let heading = section.lines().next().unwrap_or_default().trim_end();
    let footer = SUMMARY_FOOTER.find(section).map_or("", |footer| footer.as_str());
    let words = with_newlines(below_a_section(markdown.trim_matches(['\r', '\n'])).trim_end(), nl);
    format!("{}{heading}{nl}{nl}{words}{nl}{nl}{footer}{}", &text[..old.start], &text[old.end..])
}

/// Headings as large as those of the sections would cut the section they stand in short, so they go down to the third level.
fn below_a_section(markdown: &str) -> String {
    let mut code = false;
    let lines = markdown.lines().map(|line| {
        code ^= line.trim_start().starts_with("```");
        match line.strip_prefix("## ").or_else(|| line.strip_prefix("# ")).filter(|_| !code) {
            Some(rest) => format!("### {rest}"),
            None => line.to_string(),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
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

/// The user's own notes without their heading.
pub fn my_notes(text: &str) -> Option<&str> {
    let section = &text[my_notes_range(text)?];
    Some(section.split_once('\n').map_or("", |(_, notes)| notes).trim_matches(['\r', '\n']))
}

/// The note with the notes the user typed during the call as their own section between summary and
/// transcript: replaced when there is one, removed when `notes` is empty. The summary builds on them.
pub fn apply_my_notes(text: &str, notes: &str) -> String {
    set_my_notes(text, &notes.trim().lines().map(my_notes_line).collect::<Vec<_>>().join("\n"))
}

/// The same with notes that are Markdown already.
pub fn set_my_notes(text: &str, markdown: &str) -> String {
    let nl = newline(text);
    let block = if markdown.trim().is_empty() {
        String::new()
    } else {
        let words = with_newlines(below_a_section(markdown.trim_matches(['\r', '\n'])).trim_end(), nl);
        [if is_german(text) { "## Meine Notizen" } else { "## My notes" }, "", &words, "", ""].join(nl)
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

/// The name as a speaker label: without the characters that would break the transcript line format, and no longer than
/// 60 characters. None when nothing is left.
pub fn clean_speaker_name(name: &str) -> Option<String> {
    let plain: String = name.replace('[', "(").replace(']', ")").chars().filter(|c| !matches!(c, ':' | '*' | '#' | '|')).collect();
    let name = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.chars().take(60).collect::<String>().trim().to_string();
    name.chars().any(char::is_alphanumeric).then_some(name)
}

/// The note with speaker `from` called `to` in every transcript line ("**[00:01:02] from:**" and
/// "**from:**"), in our summary and in the frontmatter. A numbered label such as "Participant 2" is no ordinary word,
/// so it is replaced everywhere. A name suggested for `from` is settled with it.
pub fn rename_speaker(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() || from == to {
        return text.to_string();
    }
    let front = frontmatter(text);
    let line = Regex::new(&format!(r"(\*\*(?:\[\d{{1,2}}:\d{{2}}:\d{{2}}\] )?){}(:\*\*)", regex::escape(from))).unwrap();
    let mut renamed = line.replace_all(&text[front.len()..], |c: &regex::Captures| format!("{}{to}{}", &c[1], &c[2])).into_owned();
    if crate::speakers::is_numbered(from) {
        renamed = replace_whole(&renamed, from, to);
    } else if let Some(summary) = crate::summary::summary_section(&renamed).map(str::to_string) {
        renamed = renamed.replacen(&summary, &rename_in_summary(&summary, from, to), 1);
    }
    refresh_speakers(&names::drop_suggested_name(&format!("{front}{renamed}"), from))
}

/// A summary with speaker `from` called `to`: a numbered label or a full name wherever it stands, a single word such as
/// "Eva" or "Mai" only where the summary names who does something ("- [ ] Eva: …", "**Eva**").
pub fn rename_in_summary(summary: &str, from: &str, to: &str) -> String {
    if from.contains(' ') {
        return replace_whole(summary, from, to);
    }
    let who = Regex::new(&format!(r"(?m)(^[ \t]*[-*] (?:\[[ xX]\] )?|\*\*){}(:?\*\*|:)", regex::escape(from))).unwrap();
    who.replace_all(summary, |c: &regex::Captures| format!("{}{to}{}", &c[1], &c[2])).into_owned()
}

/// Which speakers got another name between two states of a note, old name and new. None when more than names changed:
/// a line went to somebody else, or the transcript is a new one.
pub fn renamed_speakers(before: &str, now: &str) -> Option<Vec<(String, String)>> {
    let who = |text: &str| LABEL.captures_iter(body(text)).map(|c| c[1].trim().to_string()).collect::<Vec<_>>();
    let (before, now) = (who(before), who(now));
    let mut names: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let same = before.len() == now.len() && before.into_iter().zip(now).all(|(old, new)| *names.entry(old).or_insert_with(|| new.clone()) == new);
    same.then(|| names.into_iter().filter(|(old, new)| old != new).collect())
}

static LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\*\*\[[^\]]*\] ([^:*]+):\*\*").unwrap());

/// One line of the transcript given to another speaker: the turn at `clock` ("00:01:02") that `from` speaks goes
/// to `to`, for the line speaker separation gave to the wrong voice. The frontmatter's speakers list follows.
pub fn set_line_speaker(text: &str, clock: &str, from: &str, to: &str) -> String {
    let line = Regex::new(&format!(r"(?m)^\*\*\[{}\] {}:\*\*", regex::escape(clock), regex::escape(from))).unwrap();
    let changed = line.replace(text, regex::NoExpand(&format!("**[{clock}] {to}:**")));
    refresh_speakers(&changed)
}

/// One line of the transcript with other words: the turn at `clock` that `who` says as `old`. `new` holds what takes its
/// place, each piece with its time: more than one cuts the turn, none takes it out.
pub fn set_line_text(text: &str, clock: &str, who: &str, old: &str, new: &[(String, String)]) -> String {
    let line = Regex::new(&format!(r"(?m)^\*\*\[{}\] {}:\*\*[ \t]*{}[ \t]*(?:(?:\r?\n)+|\z)", regex::escape(clock), regex::escape(who), regex::escape(old))).unwrap();
    let Some(found) = line.find(text) else { return text.to_string() };
    let gap = &found.as_str()[found.as_str().trim_end().len()..];
    let nl = newline(text);
    let rest = &text[found.end()..];
    // What follows in a paragraph of its own is still theirs, and not of whoever spoke before.
    if new.iter().all(|(_, words)| words.trim().is_empty()) && rest.lines().next().is_some_and(|line| !line.trim().is_empty() && goes_on(line)) {
        return refresh_speakers(&format!("{}**[{clock}] {who}:** {rest}", &text[..found.start()]));
    }
    let pieces: Vec<String> = new.iter().map(|(clock, words)| format!("**[{clock}] {who}:** {}", one_line(words))).collect();
    let put = if pieces.is_empty() { String::new() } else { pieces.join(&format!("{nl}{nl}")) + gap };
    refresh_speakers(&format!("{}{put}{}", &text[..found.start()], &text[found.end()..]))
}

/// The note with every turn on one line: whoever edits a note may write a turn in several paragraphs, and what follows the
/// first of them belongs to the same speaker. For everything that reads a transcript line by line.
pub fn whole_turns(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut turn: Option<usize> = None;
    for line in text.lines() {
        if line.trim().is_empty() {
            lines.push(String::new());
        } else if let Some(i) = turn.filter(|_| goes_on(line)) {
            lines.truncate(i + 1);
            lines[i] = format!("{} {}", lines[i].trim_end(), line.trim());
        } else {
            turn = line.starts_with("**").then_some(lines.len()).filter(|_| line.contains(":**"));
            lines.push(line.to_string());
        }
    }
    lines.join("\n")
}

/// Whether a line of the transcript goes on with the turn above it, and is no turn, pause, heading or info of its own.
fn goes_on(line: &str) -> bool {
    !["**", "_(", ">", "#", "---"].iter().any(|start| line.starts_with(start))
}

/// The transcript without the turns before (or after) turn number `nth`, the one at `clock`: the small talk before a meeting,
/// or what the microphone still heard when it was over. Pauses and the heads of later parts stay. When the note is not the
/// one this was asked about any more, nothing changes.
pub fn cut_transcript(text: &str, nth: usize, clock: &str, before: bool) -> String {
    let (mut out, mut turn, mut gone) = (String::with_capacity(text.len()), 0, false);
    let front = frontmatter(text).len();
    for line in body(text).split_inclusive('\n') {
        if let Some(label) = LABEL.find(line) {
            if turn == nth && !label.as_str().starts_with(&format!("**[{clock}]")) {
                return text.to_string();
            }
            gone = if before { turn < nth } else { turn > nth };
            turn += 1;
        } else if !line.trim().is_empty() && !goes_on(line) {
            gone = false;
        }
        if !gone {
            out.push_str(line);
        }
    }
    if turn <= nth { text.to_string() } else { refresh_speakers(&format!("{}{out}", &text[..front])) }
}

/// The word a corrected line put right: what stood there and what stands there now. `None` when more than one place changed,
/// or when it is an everyday word ("wir" for "ihr"), which is right in other places. Up to three words count as one name.
pub fn corrected_word(old: &str, new: &str) -> Option<(String, String)> {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.split_whitespace().collect(), new.split_whitespace().collect());
    let first = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let last = old[first..].iter().rev().zip(new[first..].iter().rev()).take_while(|(a, b)| a == b).count();
    // A word that stayed between two changed ones: several places were corrected, not one name.
    if old[first..old.len() - last].iter().any(|w| new[first..new.len() - last].contains(w)) {
        return None;
    }
    let changed = |words: &[&str]| words[first..words.len() - last].join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let (from, to) = (changed(&old), changed(&new));
    let short = |words: &str| (1..=3).contains(&words.split_whitespace().count()) && words.chars().count() >= 3;
    // A name or a term has a capital letter or a digit somewhere.
    let named = |words: &str| words.chars().any(|c| c.is_uppercase() || c.is_ascii_digit());
    let written_alike = from.to_lowercase() == to.to_lowercase() && !named(&to);
    (short(&from) && short(&to) && named(&to) && !written_alike && from != to && !to.contains(|c| ".!?".contains(c))).then_some((from, to))
}

/// Replaces a word wherever the transcript and the summary have it, but not in the frontmatter or in who speaks.
pub fn replace_word(text: &str, from: &str, to: &str) -> String {
    let front = frontmatter(text).len();
    let lines = text[front..].split_inclusive('\n').map(|line| {
        let label = LABEL.find(line).map_or(0, |m| m.end());
        format!("{}{}", &line[..label], replace_whole(&line[label..], from, to))
    });
    text[..front].to_string() + &lines.collect::<String>()
}

/// How often `replace_word` would find a word.
pub fn count_word(text: &str, word: &str) -> usize {
    replace_word(text, word, "\u{1}").matches('\u{1}').count()
}

/// The frontmatter's speakers list read again from the transcript: every label but the user's and an other side whose
/// voices were not told apart, in the order they first speak. A note without a list gets one before `tags:`.
fn refresh_speakers(text: &str) -> String {
    let (front, nl) = (frontmatter(text), newline(text));
    let mut names: Vec<&str> = Vec::new();
    let mut spoken = false;
    for c in LABEL.captures_iter(body(text)) {
        spoken = true;
        let name = c.get(1).map_or("", |m| m.as_str().trim());
        if !crate::transcript::is_me(name) && !["Participants", "Teilnehmer"].contains(&name) && !names.contains(&name) {
            names.push(name);
        }
    }
    let list = if names.is_empty() { String::new() } else { names.iter().fold(format!("speakers:{nl}"), |s, n| format!("{s}  - {}{nl}", yaml(n))) };
    let place = SPEAKERS_LIST.find(front).map(|m| m.range()).or_else(|| front.find(&format!("{nl}tags:")).map(|at| at + nl.len()..at + nl.len()));
    match place {
        Some(old) if spoken => format!("{}{list}{}{}", &front[..old.start], &front[old.end..], &text[front.len()..]),
        _ => text.to_string(),
    }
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
/// the recordings on disk are named after it and found by it. Unchanged when the title is no longer
/// `old` (renamed by hand meanwhile). A note whose heading was deleted is named by its frontmatter alone.
pub fn retitle(text: &str, old: &str, title: &str) -> String {
    if self::title(text).as_deref() != Some(old) {
        return text.to_string();
    }
    let title = one_line(title);
    let text = match HEADING.find(text) {
        Some(heading) => format!("{}# {title}{}", &text[..heading.start()], &text[heading.end()..]),
        None => text.to_string(),
    };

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
    fs::rename(path, &target).with_context(|| t("The note could not be renamed, perhaps it is open in another program", "Die Notiz ließ sich nicht umbenennen, vielleicht ist sie in einem anderen Programm offen"))?;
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
    // Opened from the Finder, a program on the Mac does not know where Homebrew puts things.
    #[cfg(target_os = "macos")]
    command.env("PATH", format!("{}:/opt/homebrew/bin:/usr/local/bin", std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".into())));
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

    const OLD: &str = "---\ntitle: \"Weekly\"\nsource: noforgetti\nspeakers:\n  - \"Mia\"\ntags:\n  - meeting\n---\n\n# Weekly\n\n> [!info] Aufgenommen 2026-03-04 14:30–15:15 (45m) · lokal transkribiert mit `Parakeet`\n\n\
        ## Zusammenfassung\n\n### Aufgaben\n- [ ] Mia: Angebot schicken (bis Mittwoch) [02:30]\n\n_KI-Zusammenfassung von Qwen am 2026-03-04 15:20. Bitte vor dem Weitergeben prüfen._\n\n\
        ## Meine Notizen\n\n- Preis\n\n## Transkript\n\n**[00:00:01] Mia:** Geheim.\n\n_(Aufnahme pausiert 14:40–14:44)_\n\n**[00:02:30] Ich:** Auch geheim.\n\n";

    #[test]
    fn a_note_can_lose_its_words_and_keep_what_was_made_of_them() {
        let day = time::macros::date!(2026 - 12 - 31);
        let bare = without_transcript(OLD, day).unwrap();
        assert!(!bare.to_lowercase().contains("geheim") && !bare.contains("pausiert") && !bare.contains("[02:30]"), "{bare}");
        assert!(bare.ends_with("## Transkript\n\n_(Das Transkript wurde am 31.12.2026 gelöscht, wie eingestellt.)_\n"), "{bare}");
        for kept in ["- [ ] Mia: Angebot schicken (bis Mittwoch)\n", "_KI-Zusammenfassung von Qwen", "## Meine Notizen\n\n- Preis\n", "  - \"Mia\"\n", "14:30–15:15 (45m)"] {
            assert!(bare.contains(kept), "{kept}: {bare}");
        }
        assert_eq!(without_transcript(&bare, day), None, "once is enough");

        // Without a summary nothing would be left; one the user wrote by hand is not known to be one.
        let summary = summary_section_of(OLD);
        assert_eq!(without_transcript(&OLD.replace(&summary, ""), day), None);
        assert_eq!(without_transcript("# Einkaufsliste\n\n- Milch\n", day), None);

        // A later part of the call goes too, with its place in the history kept; what the user wrote below stays.
        let more = format!("{OLD}---\n\n## 16:10 — Weekly\n\n> [!info] Aufgenommen 2026-03-04 16:10–16:20 (10m)\n\n**[00:00:01] Mia:** Geheim.\n\n## Nachtrag\n\nAngerufen.\n");
        let bare = without_transcript(&more, day).unwrap();
        assert!(!bare.contains("Geheim") && bare.contains("16:10–16:20 (10m)") && bare.ends_with("## Nachtrag\n\nAngerufen.\n"), "{bare}");
        let windows = without_transcript(&more.replace('\n', "\r\n"), day).unwrap();
        assert_eq!(windows.replace("\r\n", "\n"), bare);
        assert!(!windows.replace("\r\n", "").contains('\n'));
    }

    fn summary_section_of(text: &str) -> String {
        text[find_summary(text).unwrap()].to_string()
    }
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
            remark: String::new(),
        }
    }

    fn line(speaker: Speaker, start: f64, text: &str) -> Line {
        Line { start, end: start + 2.0, speaker, text: text.into() }
    }

    #[test]
    fn says_in_words_why_a_note_is_not_saved() {
        let said = |e: std::io::Error| not_saved(e, Path::new("Notizen"));
        let full = said(std::io::ErrorKind::StorageFull.into());
        assert!(full.to_string().contains(t("disk is full", "Festplatte ist voll")), "{full}");
        // The folder is named, and only the log hears what the system said.
        let locked = said(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(locked.to_string().ends_with("Notizen") && !locked.to_string().contains("permission"), "{locked}");
        assert!(format!("{locked:#}").contains("permission"), "{locked:#}");
        // However deep it lies, and through the writer of sound files.
        let sound = anyhow::Error::new(hound::Error::IoError(std::io::ErrorKind::StorageFull.into())).context("Cannot write").context("import");
        assert!(no_room(&full).is_some() && no_room(&sound).is_some() && no_room(&locked).is_none());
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
    fn a_misheard_name_is_replaced_everywhere_but_an_everyday_word_is_not_offered() {
        let word = |old: &str, new: &str| corrected_word(old, new);
        let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(word("Frau Kaschinski, bitte.", "Frau Kaszynski, bitte."), pair("Kaschinski", "Kaszynski"));
        assert_eq!(word("Wir nehmen next cloud dafür.", "Wir nehmen Nextcloud dafür."), pair("next cloud", "Nextcloud"));
        assert_eq!(word("Das macht Ab Works.", "Das macht Abbvorx."), pair("Ab Works", "Abbvorx"));
        for (old, new) in [
            ("Habt wir das?", "Habt ihr das?"),
            ("Kaschinski sagt Montag.", "Kaszynski sagt Dienstag."),
            ("Gut so.", "Gut so. Danke."),
            ("Er kommt morgen vielleicht noch vorbei.", "Er kommt Montag früh mit dem Bus."),
            ("Hallo.", ""),
        ] {
            assert_eq!(word(old, new), None, "{old} / {new}");
        }

        let note = "---\ntitle: \"Ada\"\n---\n\n# T\n\n## Summary\n\nAda calls Adam.\n\n## Transcript\n\n**[00:00:01] Ada:** Ada here, Ada's phone.\n";
        assert_eq!(count_word(note, "Ada"), 3);
        assert_eq!(replace_word(note, "Ada", "Aida"), note.replace("Ada calls", "Aida calls").replace("Ada here, Ada's", "Aida here, Aida's"));
    }

    #[test]
    fn a_line_can_be_corrected_cut_in_two_and_taken_out() {
        let note = "---\ntitle: \"T\"\nspeakers:\n  - \"Mia\"\n  - \"Tom\"\ntags:\n  - meeting\n---\n\n# T\n\n## Transcript\n\n**[00:00:01] Mia:** Hallo (Welt). Ja, genau.\n\n**[00:00:09] Tom:** Gut.\n";
        let set = |old: &str, new: &[(&str, &str)]| set_line_text(note, "00:00:01", "Mia", old, &new.iter().map(|(c, t)| (c.to_string(), t.to_string())).collect::<Vec<_>>());
        let old = "Hallo (Welt). Ja, genau.";
        assert_eq!(set(old, &[("00:00:01", "Hallo $1 Welt.")]), note.replace(old, "Hallo $1 Welt."));
        assert_eq!(set(old, &[("00:00:01", "Hallo (Welt)."), ("00:00:03", "Ja, genau.")]), note.replace(old, "Hallo (Welt).\n\n**[00:00:03] Mia:** Ja, genau."));
        assert_eq!(set(old, &[]), note.replace("**[00:00:01] Mia:** Hallo (Welt). Ja, genau.\n\n", "").replace("  - \"Mia\"\n", ""));
        assert_eq!(set("Hallo", &[("00:00:01", "x")]), note, "another program changed the line meanwhile: it stays");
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
        // The title typed while the summary goes into the head and below the title.
        let (typed, summed) = ("---\ndate: 1\n---\n# Budget\n\nHallo.\n", "---\ndate: 1\nmodel: Qwen\n---\n# Call\n\n## Summary\n\nHallo.\n");
        let both = "---\ndate: 1\nmodel: Qwen\n---\n# Budget\n\n## Summary\n\nHallo.\n";
        assert_eq!(merge("---\ndate: 1\n---\n# Call\n\nHallo.\n", typed, summed).unwrap(), both);
    }

    #[test]
    fn a_second_pause_stands_where_it_was_made() {
        let _english = crate::i18n::test_language(false);
        // Half an hour's break after five minutes, a minute's after another five: 14:30 + 5 + 30 + 5.
        let pauses = vec![(datetime!(2026-03-04 14:35), datetime!(2026-03-04 15:05)), (datetime!(2026-03-04 15:10), datetime!(2026-03-04 15:11))];
        let lines = [line(Speaker::Me, 10.0, "One."), line(Speaker::Others, 360.0, "Two."), line(Speaker::Me, 660.0, "Three.")];
        let text = transcript_markdown(&lines, &Meeting { pauses, ..meeting("Weekly") });
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what} in {text}"));
        assert!(at("One.") < at("14:35–15:05") && at("14:35–15:05") < at("Two.") && at("Two.") < at("15:10–15:11") && at("15:10–15:11") < at("Three."), "{text}");
    }

    #[test]
    fn an_incomplete_file_is_named_above_its_transcript() {
        let _english = crate::i18n::test_language(false);
        let dir = tempfile::tempdir().unwrap();
        let m = Meeting { remark: "This file is incomplete.".into(), ..meeting("Weekly") };
        let text = fs::read_to_string(write(dir.path(), &m, &[line(Speaker::Others, 0.0, "Old words.")]).unwrap()).unwrap();
        assert!(text.contains("\n\n_(This file is incomplete.)_\n\n**[00:00:00]"), "{text}");
        let new = retranscribed(&text.replace('\n', "\r\n"), &[line(Speaker::Others, 0.0, "New words.")], "Cohere").unwrap();
        assert!(new.contains("\r\n\r\n_(This file is incomplete.)_\r\n\r\n**[00:00:00]") && new.contains("New words."), "{new}");
    }

    #[test]
    fn a_second_paragraph_stays_with_who_said_it() {
        let note = "## Transcript\n\n**[00:00:01] Me:** Fine.\n\n**[00:00:05] Mia:** Hello.\n\nOne more thing.\n\n**[00:00:09] Me:** Bye.\n";
        let without = set_line_text(note, "00:00:05", "Mia", "Hello.", &[]);
        assert_eq!(without, note.replace("Hello.\n\nOne more thing.", "One more thing."));
        assert_eq!(set_line_text(&without, "00:00:05", "Mia", "One more thing.", &[]), note.replace("**[00:00:05] Mia:** Hello.\n\nOne more thing.\n\n", ""));
    }

    #[test]
    fn a_moment_is_shown_with_the_clock_of_its_day() {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        assert!((local_at(now) - local_now()).abs() < time::Duration::seconds(5));
        // Half a year apart it is the same hour in UTC, and here one more or less where the clocks change.
        let (winter, summer) = (datetime!(2027-01-15 12:00 UTC), datetime!(2027-07-15 12:00 UTC));
        let shift = |at: time::OffsetDateTime| time::UtcOffset::local_offset_at(at).unwrap_or(time::UtcOffset::UTC).whole_hours();
        assert_eq!(local_at(summer.unix_timestamp()).hour() as i8 - local_at(winter.unix_timestamp()).hour() as i8, shift(summer) - shift(winter));
    }

    #[test]
    fn pauses_past_midnight_stay_where_they_were() {
        let _german = crate::i18n::test_language(true);
        let (mut m, dir) = (meeting("Nachtschicht"), tempfile::tempdir().unwrap());
        (m.call_start, m.start, m.end) = (datetime!(2026-12-28 23:30), datetime!(2026-12-28 23:30), datetime!(2026-12-29 00:40));
        m.pauses = vec![(datetime!(2026-12-28 23:50), datetime!(2026-12-29 00:05)), (datetime!(2026-12-29 00:20), datetime!(2026-12-29 00:25))];
        let lines = [line(Speaker::Me, 60.0, "Vorher."), line(Speaker::Me, 1500.0, "Dazwischen."), line(Speaker::Me, 2700.0, "Nachher.")];
        let first = fs::read_to_string(write(dir.path(), &m, &lines).unwrap()).unwrap();
        let order = ["Vorher", "23:50–00:05", "Dazwischen", "00:20–00:25", "Nachher"].map(|part| first.find(part).unwrap());
        assert!(order.is_sorted(), "{first}");
        assert_eq!(retranscribed(&first, &lines, "Parakeet").unwrap(), first);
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
    fn a_note_does_not_carry_the_name_of_the_account() {
        let home = dirs::home_dir().unwrap();
        let file = home.join("rec").join("mic.flac");
        let dir = tempfile::tempdir().unwrap();
        let text = fs::read_to_string(write(dir.path(), &Meeting { audio: vec![file.clone()], ..meeting("x") }, &[]).unwrap()).unwrap();
        assert!(!text.contains(yaml(&home.to_string_lossy()).trim_matches('"')), "{text}");
        assert_eq!(full_path(&front_list(&text, "audio")[0]), file);
        // Notes from before carry the whole path.
        assert_eq!(full_path(&file.to_string_lossy()), file);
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
    fn summary_and_own_notes_change_without_touching_the_rest() {
        let note = "# T\r\n\r\n## Zusammenfassung\r\n\r\nAlt.\r\n\r\n_KI-Zusammenfassung von Q am 2026-12-18 10:00. Bitte vor dem Weitergeben prüfen._\r\n\r\n## Transkript\r\n\r\n**[00:00:01] Ich:** Hallo.\r\n";
        let new = set_summary_text(note, "Neu.\n\n## Groß\n\n- Punkt\n");
        assert_eq!(new, note.replace("Alt.", "Neu.\r\n\r\n### Groß\r\n\r\n- Punkt"));
        assert_eq!(set_summary_text(&new, "Alt."), note);
        let gone = set_summary_text(note, " \n");
        assert!(!has_summary(&gone) && gone.starts_with("# T\r\n\r\n## Transkript"), "{gone}");
        assert_eq!(set_summary_text(&gone, "Neu."), gone, "there is no place for it");

        assert_eq!(my_notes(note), None);
        let mine = set_my_notes(note, "Ein Satz.\n\n- [ ] Punkt");
        assert_eq!(my_notes(&mine), Some("Ein Satz.\r\n\r\n- [ ] Punkt"));
        assert_eq!(set_my_notes(&mine, ""), note);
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
        assert_eq!(clean_speaker_name("**Mia** [Extern] | Contoso:"), Some("Mia (Extern) Contoso".into()));
        assert_eq!(clean_speaker_name(&"Mia ".repeat(40)).map(|n| n.chars().count()), Some(59));
        assert_eq!((clean_speaker_name(""), clean_speaker_name(" [*] ")), (None, None));
    }

    #[test]
    fn a_corrected_name_goes_into_the_summary_and_the_list_but_not_into_what_was_said() {
        let _german = crate::i18n::test_language(true);
        let note = "---\ntitle: \"Anruf\"\ntags:\n  - call\n---\n\n# Anruf\n\n## Transkript\n\n**[00:00:01] Teilnehmer:** Im Mai kommt Mai Lin.\n\n**[00:00:04] Ich:** Gut.\n";
        let note = apply_summary(note, "- Im Mai geht es los, sagt **Teilnehmer**.\n- [ ] Teilnehmer: Angebot schicken", "Qwen", datetime!(2026-12-15 10:00), None);
        let mai = rename_speaker(&note, "Teilnehmer", "Mai");
        assert!(mai.contains("sagt **Mai**.\n- [ ] Mai: Angebot"), "{mai}");
        assert!(frontmatter(&mai).contains("speakers:\n  - \"Mai\"\ntags:"), "{mai}");
        let mia = rename_speaker(&mai, "Mai", "Mia");
        assert!(mia.contains("- Im Mai geht es los, sagt **Mia**.\n- [ ] Mia: Angebot") && mia.contains("**[00:00:01] Mia:** Im Mai kommt Mai Lin."), "{mia}");
        // Another program wrote the list without quotation marks.
        let eva = rename_speaker(&mia.replace("  - \"Mia\"", "  - Mia"), "Mia", "Eva Brandt");
        assert!(frontmatter(&eva).contains("speakers:\n  - \"Eva Brandt\"\ntags:"), "{eva}");

        assert_eq!(renamed_speakers(&note, &eva), Some(vec![("Teilnehmer".into(), "Eva Brandt".into())]));
        assert_eq!(renamed_speakers(&note, &note), Some(vec![]));
        assert_eq!(renamed_speakers(&eva, &set_line_speaker(&eva, "00:00:04", "Ich", "Eva Brandt").replace("Gut", "Schön")), Some(vec![("Ich".into(), "Eva Brandt".into())]));
        let more = format!("{eva}\n**[00:00:09] Ich:** Bis dann.\n");
        assert_eq!(renamed_speakers(&more, &set_line_speaker(&more, "00:00:09", "Ich", "Tom")), None, "one of two lines went to somebody else");
        assert_eq!(renamed_speakers(&eva, &more), None);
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
        let headless = retitle("---\ntitle: \"Teams Meeting\"\n---\n\nText\n", "Teams Meeting", "Umzug");
        assert_eq!((title(&headless).as_deref(), headless.contains("# ")), (Some("Umzug"), false));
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
    fn lists_written_by_other_programs_are_read_and_replaced_whole() {
        for list in ["speakers:\n- Mia\n- Ben\n", "speakers: [Mia, \"Ben\"]\n", "speakers:\n  - Mia\n  - Ben\n"] {
            let note = format!("---\ntitle: A\n{list}tags: [meeting]\n---\n# A\n\n## Transcript\n\n**[00:00:01] Mia:** Hi.\n\n**[00:00:02] Ben:** Hi.\n");
            assert_eq!(front_list(&note, "speakers"), ["Mia", "Ben"], "{list}");
            let renamed = rename_speaker(&note, "Mia", "Lin");
            assert!(renamed.starts_with("---\ntitle: A\nspeakers:\n  - \"Lin\"\n  - \"Ben\"\ntags: [meeting]\n---\n"), "{renamed}");
        }
        assert!(front_list("---\nspeakers: []\n---\n", "speakers").is_empty());
    }

    #[test]
    fn the_small_talk_before_a_meeting_can_go() {
        let note = "---\ntitle: \"Weekly\"\nspeakers:\n  - Mia\n  - Ben\ntags: [meeting]\n---\n\n# Weekly\n\n## Transcript\n\n**[00:00:05] Mia:** Is it raining at yours?\n\n**[00:00:09] Me:** All day.\n\n_(Recording paused 14:10–14:14)_\n\n**[00:01:00] Ben:** Let's begin.\n\n**[00:02:00] Me:** Yes.\n";
        let cut = cut_transcript(note, 2, "00:01:00", true);
        assert_eq!(body(&cut), "\n# Weekly\n\n## Transcript\n\n_(Recording paused 14:10–14:14)_\n\n**[00:01:00] Ben:** Let's begin.\n\n**[00:02:00] Me:** Yes.\n");
        assert!(cut.contains("  - \"Ben\"") && !cut.contains("Mia"), "who only made small talk is no speaker any more: {cut}");
        let end = cut_transcript(note, 1, "00:00:09", false);
        assert!(end.contains("All day.") && end.contains("paused") && !end.contains("begin") && !end.contains("Yes."));
        // A turn of several paragraphs goes as a whole.
        let long = note.replace("Is it raining at yours?", "Is it raining at yours?\n\nIt is here.");
        assert_eq!(body(&cut_transcript(&long, 2, "00:01:00", true)), body(&cut));
        assert!(whole_turns(&long).contains("**[00:00:05] Mia:** Is it raining at yours? It is here.\n\n**[00:00:09]"), "{}", whole_turns(&long));
        assert_eq!(whole_turns(note), note.trim_end());
        // The note changed meanwhile: another line stands there now.
        assert_eq!(cut_transcript(note, 1, "00:01:00", true), note);
        assert_eq!(cut_transcript(note, 9, "00:01:00", true), note);
    }

    #[test]
    fn after_note_commands_keep_each_value_in_one_argument() {
        assert_eq!(split_command(r#""C:\My Scripts\file.cmd" -Note {note} "{title}""#), [r"C:\My Scripts\file.cmd", "-Note", "{note}", "{title}"]);
        assert!(split_command("   ").is_empty());
    }
}
