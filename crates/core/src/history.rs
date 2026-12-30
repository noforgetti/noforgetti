//! The history: the calls in the notes folder, newest first, read back from the notes Noforgetti wrote.
//! The notes are the only source of truth; there is no database to drift out of sync when people move,
//! edit or delete files. A note is read again only when its file changed.

use crate::i18n::{self, t};
use crate::note::{self, MEETINGS_FOLDER};
use anyhow::{Result, anyhow};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::io::Read as _;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;
use time::{Date, Duration, Month, PrimitiveDateTime, Time};

/// One recorded part of a call; a note gains a section for each (headset change, very long call).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub start: PrimitiveDateTime,
    pub duration: Duration,
    /// Its audio tracks that still exist.
    pub audio: Vec<PathBuf>,
}

/// A call as the history lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The note file, which is also the call's id.
    pub path: PathBuf,
    pub title: String,
    pub start: PrimitiveDateTime,
    /// All parts together.
    pub duration: Duration,
    /// "Teams", "Zoom"; none for a transcribed file.
    pub app: Option<String>,
    pub parts: Vec<Part>,
    /// The start of the transcript in one line: "Mia: Hallo zusammen.  Ich: Hallo Mia."
    pub excerpt: String,
    /// The speech model that transcribed it.
    pub model: String,
    pub has_summary: bool,
    /// Rescued after a crash.
    pub recovered: bool,
    /// What it belongs to (`project`).
    pub project: Option<String>,
}

/// A call found by the history search, with where the words are, for marking them.
#[derive(Clone, Debug)]
pub struct Hit {
    pub entry: Entry,
    /// Byte ranges in `entry.title`.
    pub title_marks: Vec<Range<usize>>,
    /// The start of the transcript, or the passage of the summary or transcript with the first match.
    pub excerpt: String,
    /// Byte ranges in `excerpt`.
    pub excerpt_marks: Vec<Range<usize>>,
}

/// A call that answers a question best (for "Ask" and the MCP server), with what matters in it.
#[derive(Clone, Debug)]
pub struct Found {
    pub entry: Entry,
    pub score: f64,
    pub summary: String,
    /// Transcript lines with a word of the question, each with the line before it.
    pub passages: Vec<String>,
}

pub struct History {
    folder: PathBuf,
    recordings: PathBuf,
    cache: HashMap<PathBuf, ((Option<SystemTime>, u64), Option<Entry>)>,
    /// Whole notes read for the search, by the same stamp: typing a query does not read every note again per key.
    texts: HashMap<PathBuf, ((Option<SystemTime>, u64), std::sync::Arc<str>)>,
}

impl History {
    /// The history of the notes in `notes_dir`. `recordings_dir` is where Noforgetti keeps the audio it
    /// records: only audio from there is ever deleted with a note.
    pub fn new(notes_dir: &Path, recordings_dir: &Path) -> Self {
        // Only the notes' own folder: a notes folder can be a whole Obsidian vault.
        Self { folder: notes_dir.join(MEETINGS_FOLDER), recordings: recordings_dir.to_path_buf(), cache: HashMap::new(), texts: HashMap::new() }
    }

    /// Every call, newest first. Only notes whose file changed since the last call are read again.
    pub fn entries(&mut self) -> Vec<Entry> {
        let mut files = Vec::new();
        markdown_files(&self.folder, &mut files);
        self.read(files)
    }

    /// The newest calls by the names of their notes, which begin with the date: what a first look shows while the rest is
    /// still to be read. That can take a while after years of calls, with a virus scanner that looks at each note first.
    pub fn newest(&mut self, count: usize) -> Vec<Entry> {
        let mut files = Vec::new();
        markdown_files(&self.folder, &mut files);
        // Other notes in the same folder ("Shopping list.md") would come before every date.
        files.retain(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with(|c: char| c.is_ascii_digit())));
        files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
        files.truncate(count);
        self.read(files)
    }

    fn read(&mut self, files: Vec<PathBuf>) -> Vec<Entry> {
        let mut cache = HashMap::with_capacity(files.len());
        let mut loose = None;
        for path in files {
            let Ok(meta) = fs::metadata(&path) else { continue };
            let stamp = (meta.modified().ok(), meta.len());
            let entry = match self.cache.remove(&path) {
                Some((known, entry)) if known == stamp => entry,
                _ => match read_head(&path) {
                    Ok(text) => parse(&path, &text, &self.recordings, loose.get_or_insert_with(|| loose_audio(&self.recordings))),
                    Err(e) => {
                        // Not remembered: a sync client or a virus scanner may hold the file for a moment, and the
                        // note must show again at the next look, not only once the file changes.
                        log::warn!("History: a note could not be read: {e}");
                        continue;
                    }
                },
            };
            cache.insert(path, (stamp, entry));
        }
        self.cache = cache;

        let mut list: Vec<Entry> = self.cache.values().filter_map(|(_, e)| e.clone()).collect();
        list.iter_mut().for_each(only_kept_audio);
        list.sort_by(|a, b| b.start.cmp(&a.start).then_with(|| a.path.cmp(&b.path)));
        list
    }

    /// The call with this id (note path); none for any other file.
    pub fn entry(&mut self, path: &Path) -> Option<Entry> {
        let mut all = self.entries();
        let at = all.iter().position(|e| same_path(&e.path, path)).or_else(|| {
            // The Finder writes "ü" as two characters. An assistant gives the id back with one, and to the disk that is the same.
            #[cfg(target_os = "macos")]
            {
                use std::os::unix::fs::MetadataExt as _;
                let file = |path: &Path| std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
                let wanted = file(path)?;
                all.iter().position(|e| file(&e.path) == Some(wanted))
            }
            #[cfg(not(target_os = "macos"))]
            None
        })?;
        Some(all.swap_remove(at))
    }

    /// Calls whose title, summary, own notes or transcript contain every word of `query` (ignoring case), newest first;
    /// all of them for an empty query. Words in quotation marks belong together.
    pub fn search(&mut self, query: &str) -> Vec<Hit> {
        let entries = self.entries();
        self.search_in(entries, query)
    }

    /// `search` in the calls just read, without going through the folder again: for every key typed.
    pub fn search_in(&mut self, entries: Vec<Entry>, query: &str) -> Vec<Hit> {
        let terms = wanted(query);
        // As the notes are compared, without upper case.
        let folded_terms: Vec<String> = terms.iter().map(|term| term.chars().flat_map(folded).collect()).collect();
        let known: std::collections::HashSet<&PathBuf> = entries.iter().map(|e| &e.path).collect();
        self.texts.retain(|path, _| known.contains(path));
        let mut hits = Vec::new();
        for entry in entries {
            let title_marks = find_terms(&entry.title, &terms);
            let mut excerpt = entry.excerpt.clone();
            let mut excerpt_marks = find_terms(&excerpt, &terms);
            // A row shows two lines: what stands further back in the beginning of the call would not be seen there.
            let seen = |mark: &Range<usize>| mark.start < 120;
            let shown = |term: &String| !find_all(&entry.title, term).is_empty() || find_all(&entry.excerpt, term).first().is_some_and(seen);
            if !terms.iter().all(shown) {
                let missing: Vec<&String> = terms.iter().zip(&folded_terms).filter(|(term, _)| find_all(&entry.title, term).is_empty()).map(|(_, folded)| folded).collect();
                let Some(text) = self.text(&entry.path) else { continue };
                // Most notes are ruled out here, before every line of them is prepared for showing.
                if !missing.iter().all(|term| contains(&text, term)) {
                    continue;
                }
                let Some(found) = passage(&entry.title, &text, &terms) else { continue };
                excerpt = found;
                excerpt_marks = find_terms(&excerpt, &terms);
            }
            hits.push(Hit { entry, title_marks, excerpt, excerpt_marks });
        }
        hits
    }

    /// The whole note, read again only when its file changed.
    fn text(&mut self, path: &Path) -> Option<std::sync::Arc<str>> {
        let meta = fs::metadata(path).ok()?;
        let stamp = (meta.modified().ok(), meta.len());
        if let Some((_, text)) = self.texts.get(path).filter(|(known, _)| *known == stamp) {
            return Some(text.clone());
        }
        let text: std::sync::Arc<str> = note::read(path).ok()?.into();
        self.texts.insert(path.to_path_buf(), (stamp, text.clone()));
        Some(text)
    }

    /// The `limit` calls a question is most likely about. Words of the question weigh by how rare they are
    /// across all notes (a name in 2 of 200 notes beats "Budget" in 150), and the title counts double. A
    /// question without such words ("what did I promise this week?") gets the newest calls.
    pub fn find(&mut self, question: &str, limit: usize, passages_per_note: usize) -> Vec<Found> {
        let entries = self.entries();
        let terms = terms(question);
        let texts: Vec<String> = entries.iter().map(|e| note::read(&e.path).unwrap_or_default()).collect();
        let lower: Vec<String> = texts.iter().map(|t| t.to_lowercase()).collect();

        let mut scored: Vec<(usize, f64)> = Vec::new();
        if !terms.is_empty() {
            let n = entries.len() as f64;
            let idf: Vec<f64> = terms.iter().map(|term| (1.0 + n / (1.0 + lower.iter().filter(|t| occurrences(t, term) > 0).count() as f64)).ln()).collect();
            for (i, entry) in entries.iter().enumerate() {
                let title = entry.title.to_lowercase();
                let score: f64 = terms
                    .iter()
                    .zip(&idf)
                    .map(|(term, idf)| idf * ((1.0 + occurrences(&lower[i], term) as f64).ln() + if occurrences(&title, term) > 0 { 2.0 } else { 0.0 }))
                    .sum();
                if score > 0.0 {
                    scored.push((i, score));
                }
            }
        }
        // Only a question without searchable words gets the newest calls; words that are in no note find nothing,
        // so an assistant is not handed unrelated calls as matches.
        if terms.is_empty() {
            scored = (0..entries.len().min(limit)).map(|i| (i, 0.0)).collect();
        } else {
            scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| entries[b.0].start.cmp(&entries[a.0].start)));
            scored.truncate(limit);
        }
        scored
            .into_iter()
            .map(|(i, score)| Found {
                entry: entries[i].clone(),
                score,
                summary: note::summary_text(&texts[i]).unwrap_or_default(),
                passages: passages(&texts[i], &terms, passages_per_note),
            })
            .collect()
    }
}

/// One call by itself, read from its note alone: opening a note waits for no other. None for a note of another tool.
pub fn entry(path: &Path, recordings: &Path) -> Option<Entry> {
    let mut entry = parse(path, &read_head(path).ok()?, recordings, &loose_audio(recordings))?;
    only_kept_audio(&mut entry);
    Some(entry)
}

/// Whether deleting the call also deletes audio (only what Noforgetti recorded, never a transcribed file). `all` are the
/// calls of the history.
pub fn deletes_audio(entry: &Entry, all: &[Entry], recordings: &Path) -> bool {
    trash_list(entry, all, recordings).len() > 1
}

/// Moves the note to the recycle bin, with the audio Noforgetti recorded itself. A file the user had
/// transcribed (a voice message, a Zoom recording in Downloads) belongs to them and stays where it is.
pub fn delete(entry: &Entry, all: &[Entry], recordings: &Path) -> Result<()> {
    note::bin().delete_all(trash_list(entry, all, recordings))
        // A program may still read from the folder, and then Windows does not move it. Its files go all the same.
        .or_else(|_| note::bin().delete_all(trash_files(entry, all, recordings)))
        .map_err(|e| anyhow!("{} ({e})", t("The call could not be moved to the bin.", "Das Gespräch ließ sich nicht in den Papierkorb verschieben.")))?;
    entry.parts.iter().flat_map(|part| &part.audio).for_each(|audio| crate::spoken::forget(audio));
    log::info!("Deleted a call from the history.");
    Ok(())
}

/// The note and the folder of its recording as a whole: with the sound go the title, who was invited and the words with
/// their times, and all of it comes back when it is restored from the bin.
fn trash_list(entry: &Entry, all: &[Entry], recordings: &Path) -> Vec<PathBuf> {
    let files = trash_files(entry, all, recordings);
    let whole = |file: &PathBuf| file.parent().filter(|dir| crate::retention::holds_only(dir, &files, recordings)).map(Path::to_path_buf);
    let mut items: Vec<PathBuf> = files.iter().map(|file| whole(file).unwrap_or_else(|| file.clone())).collect();
    items.dedup();
    items
}

fn trash_files(entry: &Entry, all: &[Entry], recordings: &Path) -> Vec<PathBuf> {
    // A copy of the note (OneDrive makes one on a conflict) names the same audio: it stays for the other one.
    let needed = |f: &Path| all.iter().filter(|e| e.parts.iter().flat_map(|p| &p.audio).any(|a| same_path(a, f))).any(|e| !same_path(&e.path, &entry.path) && e.path.is_file());
    let own = entry.parts.iter().flat_map(|p| &p.audio).filter(|f| inside(f, recordings) && !needed(f));
    std::iter::once(&entry.path).chain(own).filter(|f| f.is_file()).cloned().collect()
}

/// Kept audio is deleted after some days while the note stays.
fn only_kept_audio(entry: &mut Entry) {
    entry.parts.iter_mut().for_each(|part| part.audio.retain(|f| f.is_file()));
}

/// The audio files that lie in the recordings folder itself, where every call now has a folder of its own.
fn loose_audio(recordings: &Path) -> Vec<PathBuf> {
    let audio = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("m4a") || e.eq_ignore_ascii_case("wav"));
    fs::read_dir(recordings).into_iter().flatten().flatten().map(|item| item.path()).filter(audio).collect()
}

/// True when `file` lies in `dir`. A path with ".." in it never does: a note edited by hand must not
/// make Noforgetti delete a file elsewhere.
fn inside(file: &Path, dir: &Path) -> bool {
    if file.components().any(|c| c == Component::ParentDir) {
        return false;
    }
    match (std::path::absolute(file), std::path::absolute(dir)) {
        (Ok(file), Ok(dir)) => {
            let (file, dir) = (fold(&file), fold(&dir));
            file != dir && file.starts_with(&dir)
        }
        _ => false,
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    fold(a) == fold(b)
}

/// Windows and macOS do not tell upper from lower case in file names.
fn fold(path: &Path) -> PathBuf {
    if cfg!(any(windows, target_os = "macos")) { PathBuf::from(path.to_string_lossy().to_lowercase()) } else { path.to_path_buf() }
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(items) = fs::read_dir(dir) else { return };
    for item in items.flatten() {
        let path = item.path();
        // Skips ".trash" and similar folders of note apps.
        let hidden = item.file_name().to_string_lossy().starts_with('.');
        match item.file_type() {
            Ok(kind) if kind.is_dir() && !hidden => markdown_files(&path, out),
            Ok(kind) if kind.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) => out.push(path),
            _ => {}
        }
    }
}

/// The first 256 KB: enough for frontmatter, summary and every part's info line of any real note.
fn read_head(path: &Path) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(256 * 1024).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

static INFO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^> \[!info\] (?:Recorded|Aufgenommen) (\d{4}-\d{2}-\d{2} \d{2}:\d{2})[–-](\d{2}:\d{2})(?:[^`\r\n]*`([^`]+)`)?").unwrap()
});
static SPEAKER_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?Rm)^\*\*(?:\[[^\]]*\] )?([^:*]+):\*\*\s*(.+)$").unwrap());

/// Whether this line begins a recorded part, and is no box of the user's own.
pub(crate) fn begins_part(line: &str) -> bool {
    static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^> \[!info\] (?:Recorded|Aufgenommen) \d{4}-\d{2}-\d{2}").unwrap());
    PART.is_match(line)
}

/// "2026-12-14 10:00", the info line's and frontmatter's form.
fn parse_stamp(text: &str) -> Option<PrimitiveDateTime> {
    PrimitiveDateTime::parse(text, time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]")).ok()
}

/// The audio files a note names. One on a network share only counts below the note's or the recordings' own folder:
/// merely looking for a file signs in at its server, and a note can come from anyone.
pub fn listed_audio(path: &Path, text: &str, recordings: &Path) -> Vec<PathBuf> {
    let remote = |f: &Path| {
        let f = f.to_string_lossy().replace('/', "\\");
        cfg!(windows) && f.starts_with(r"\\") && !f.strip_prefix(r"\\?\").is_some_and(|rest| rest.as_bytes().get(1) == Some(&b':'))
    };
    let own = |f: &Path| inside(f, recordings) || path.parent().is_some_and(|dir| inside(f, dir));
    note::front_list(text, "audio").iter().map(|name| note::full_path(name)).filter(|f| !remote(f) || own(f)).collect()
}

/// Whether a note, in the layout of [`note::ours`], is one of the app's calls and not something else in the folder.
pub fn written_by_us(text: &str) -> bool {
    // Notes from earlier builds carry these sources too and stay in the history.
    note::front_value(text, "source").is_some_and(|source| matches!(source.as_str(), "noforgetti" | "meetingwave" | "meeting-scribe"))
}

/// The list item for one note, or none when Noforgetti did not write it.
fn parse(path: &Path, text: &str, recordings: &Path, loose: &[PathBuf]) -> Option<Entry> {
    let text = &*note::ours(path, text);
    if !written_by_us(text) {
        return None;
    }
    let title = note::front_value(text, "title").unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    let front_audio = listed_audio(path, text, recordings);
    // Recordings keep the name the call had when it was recorded, before a summary renamed it.
    let recorded_as = note::front_value(text, "recorded-as").unwrap_or_else(|| title.clone());

    let mut parts: Vec<Part> = Vec::new();
    let mut model = String::new();
    for info in INFO.captures_iter(text) {
        let Some(start) = parse_stamp(&info[1]) else { continue };
        let end = Time::parse(&info[2], time::macros::format_description!("[hour]:[minute]")).unwrap_or(start.time());
        let mut duration = end - start.time();
        if duration.is_negative() {
            duration += Duration::DAY; // past midnight
        }
        if model.is_empty() {
            model = info.get(3).map_or(String::new(), |m| m.as_str().to_string());
        }
        let mut audio = find_audio(loose, start, &recorded_as);
        if audio.is_empty() && parts.is_empty() {
            audio = front_audio.clone();
        }
        parts.push(Part { start, duration, audio });
    }
    if parts.is_empty() {
        // Not a layout we know; still list it from the frontmatter.
        let start = parse_stamp(&format!("{} {}", note::front_value(text, "date")?, note::front_value(text, "start")?))?;
        parts.push(Part { start, duration: Duration::ZERO, audio: front_audio });
    }

    Some(Entry {
        path: path.to_path_buf(),
        title,
        start: parts[0].start,
        duration: parts.iter().map(|p| p.duration).sum(),
        app: note::front_value(text, "app").filter(|a| !a.is_empty()),
        excerpt: excerpt(text),
        model,
        has_summary: note::has_summary(text),
        recovered: note::front_value(text, "recovered").as_deref() == Some("true"),
        project: crate::project::of(text),
        parts,
    })
}

/// Audio named the way the recorder names it: `yyyy-MM-dd_HHmmss_<title>_(system|mic).(wav|m4a)`.
fn find_audio(loose: &[PathBuf], start: PrimitiveDateTime, title: &str) -> Vec<PathBuf> {
    let prefix = format!("{}_{:02}{:02}", note::date(start.date()), start.hour(), start.minute());
    let infix = format!("_{}_", note::safe_file_name(title, 80)).to_lowercase();
    let mut found: Vec<PathBuf> = loose
        .iter()
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            name.starts_with(&prefix) && name.contains(&infix)
        })
        .cloned()
        .collect();
    found.sort();
    found
}

fn excerpt(text: &str) -> String {
    let mut s = String::new();
    for line in SPEAKER_LINE.captures_iter(note::from_transcript(text)) {
        if !s.is_empty() {
            s.push_str("  ");
        }
        s.push_str(&format!("{}: {}", line[1].trim(), line[2].trim()));
        if s.chars().count() > 260 {
            break;
        }
    }
    shorten(s, 260)
}

fn shorten(s: String, max: usize) -> String {
    if s.chars().count() <= max { s } else { s.chars().take(max - 3).collect::<String>().trim_end().to_string() + "…" }
}

/// What was said, speaker by speaker ("Mia: text" per line), for copying the transcript.
pub fn transcript_text(text: &str) -> String {
    SPEAKER_LINE.captures_iter(&note::whole_turns(note::from_transcript(text))).map(|c| format!("{}: {}\n", c[1].trim(), c[2].trim())).collect()
}

/// The words of a search; what stands in quotation marks is one.
fn wanted(query: &str) -> Vec<String> {
    let parts = query.split(['"', '„', '“', '”']).enumerate();
    let words = parts.flat_map(|(i, part)| if i % 2 == 1 { vec![part.trim()] } else { part.split_whitespace().collect() });
    words.filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Where any of the `terms` occurs, in order and without overlaps.
fn find_terms(haystack: &str, terms: &[String]) -> Vec<Range<usize>> {
    let mut marks: Vec<Range<usize>> = terms.iter().flat_map(|term| find_all(haystack, term)).collect();
    marks.sort_by_key(|m| (m.start, std::cmp::Reverse(m.end)));
    let mut end = 0;
    marks.retain(|m| m.start >= end && { end = m.end; true });
    marks
}

/// Lower case, and "ß" as "ss": people type either.
fn folded(c: char) -> impl Iterator<Item = char> {
    let (first, second) = if matches!(c, 'ß' | 'ẞ') { (Some('s'), Some('s')) } else { (None, None) };
    first.into_iter().chain(second).chain(c.to_lowercase().filter(move |_| first.is_none()))
}

/// Whether `needle`, which is `folded` already, occurs in `haystack`. Without building anything: a search goes through all
/// notes at every key.
fn contains(haystack: &str, needle: &str) -> bool {
    let Some(first) = needle.chars().next() else { return true };
    let begins = |c: char| if first.is_ascii() && c.is_ascii() { c.to_ascii_lowercase() == first } else { folded(c).next() == Some(first) };
    haystack.char_indices().filter(|(_, c)| begins(*c)).any(|(at, _)| {
        let mut here = haystack[at..].chars().flat_map(folded);
        needle.chars().all(|n| here.next() == Some(n))
    })
}

/// Where `needle` occurs in `haystack`, ignoring case, as byte ranges of `haystack` (for marking hits).
pub fn find_all(haystack: &str, needle: &str) -> Vec<Range<usize>> {
    let needle: String = needle.trim().chars().flat_map(folded).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    // Lowercasing can change the length of a character (İ, ẞ), so remember where each lowered byte came from.
    let mut lower = String::with_capacity(haystack.len());
    let mut origin = Vec::with_capacity(haystack.len() + 1);
    for (at, c) in haystack.char_indices() {
        for l in folded(c) {
            lower.push(l);
            origin.resize(lower.len(), at);
        }
    }
    origin.push(haystack.len());
    lower.match_indices(&needle).map(|(at, m)| origin[at]..origin[at + m.len()]).filter(|r| !r.is_empty()).collect()
}

/// What the app itself writes into the notes, and nobody said: found there, "summary" would bring up every call.
fn in_every_note(line: &str) -> bool {
    static OWN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:> \[!info\]|_KI-Zusammenfassung von |_AI summary by |#{2,3} (?:Summary|Zusammenfassung|Transcript|Transkript|My notes|Meine Notizen|Short summary|Kurzfassung|Decisions|Entscheidungen|Action items|Aufgaben|Open questions|Offene Fragen|Discussed|Besprochen)\s*$)",
        )
        .unwrap()
    });
    OWN.is_match(line)
}

/// The line of the note's text with the most of `terms`, the first of them, as plain text around the match. None unless
/// every term is in the title or the text.
fn passage(title: &str, text: &str, terms: &[String]) -> Option<String> {
    let mut missing: Vec<&String> = terms.iter().filter(|term| find_all(title, term).is_empty()).collect();
    let mut best: Option<(usize, String)> = None;
    let people = [note::front_list(text, "invited"), note::front_list(text, "speakers")].concat();
    let people = (!people.is_empty()).then(|| format!("{}: {}", t("People", "Beteiligte"), people.join(", ")));
    let project = crate::project::of(text).map(|name| format!("{}: {name}", t("Project", "Projekt")));
    for line in project.into_iter().chain(people).chain(note::body(text).lines().filter(|l| !in_every_note(l)).map(plain)) {
        let here = terms.iter().filter(|term| !find_all(&line, term).is_empty()).count();
        if here > 0 {
            missing.retain(|term| find_all(&line, term).is_empty());
        }
        if here > best.as_ref().map_or(0, |(most, _)| *most) {
            best = Some((here, line));
        }
        if missing.is_empty() && best.as_ref().is_some_and(|(most, _)| *most == terms.len()) {
            break;
        }
    }
    let (_, line) = best.filter(|_| missing.is_empty())?;
    let at = find_terms(&line, terms)[0].start;
    // Start a few words before the match: the row shows one line, and the match must be in it.
    let from = line[..at].char_indices().rev().nth(40).map_or(0, |(i, _)| i);
    let start = line[from..].find(' ').filter(|_| from > 0).map_or(from, |space| from + space + 1).min(at);
    Some(shorten(if start > 0 { format!("…{}", &line[start..]) } else { line }, 260))
}

/// A note line without Markdown: "**[00:00:01] Mia:** Hallo" is "Mia: Hallo".
fn plain(line: &str) -> String {
    static STAMP_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*\[\d{1,2}:\d{2}:\d{2}\] ").unwrap());
    STAMP_PREFIX.replace(line, "").replace("**", "").replace('`', "").trim_start_matches('#').trim().to_string()
}

// ---- Grouping and counts -----------------------------------------------------------------------------

/// The heading a call is listed under: "Heute", "Gestern", "Diese Woche", then the month ("Dezember 2026").
pub fn group_label(day: Date, today: Date) -> String {
    let days = (today - day).whole_days();
    let monday = today - Duration::days(today.weekday().number_days_from_monday().into());
    match days {
        ..=0 => t("Today", "Heute").into(),
        1 => t("Yesterday", "Gestern").into(),
        _ if day >= monday => t("This week", "Diese Woche").into(),
        _ => format!("{} {}", month_name(day.month()), day.year()),
    }
}

/// Runs of `items` (sorted newest first) under one heading, as the list shows them.
pub fn groups<T>(items: &[T], today: Date, day_of: impl Fn(&T) -> Date) -> Vec<(String, &[T])> {
    let mut groups: Vec<(String, &[T])> = Vec::new();
    let mut from = 0;
    for i in 1..=items.len() {
        let label = group_label(day_of(&items[from]), today);
        if i == items.len() || group_label(day_of(&items[i]), today) != label {
            groups.push((label, &items[from..i]));
            from = i;
        }
    }
    groups
}

fn month_name(month: Month) -> &'static str {
    const EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    let i = month as usize - 1;
    t(EN[i], DE[i])
}

/// The line under "Verlauf": "6 Gespräche", "1 Gespräch", or with a search "3 Treffer für „Budget“".
pub fn count_label(n: usize, query: &str) -> String {
    let query = query.trim();
    if query.is_empty() {
        return i18n::count(n as u64, "meeting", "meetings", "Gespräch", "Gespräche");
    }
    let hits = i18n::count(n as u64, "result", "results", "Treffer", "Treffer");
    t(&format!("{hits} for “{query}”"), &format!("{hits} für „{query}“")).to_string()
}

// ---- Search for questions --------------------------------------------------------------------------

/// The words of a question worth looking for: three letters or more, no filler.
fn terms(question: &str) -> Vec<String> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}][\p{L}\p{N}\-]*").unwrap());
    const STOP: &[&str] = &[
        "der", "die", "das", "den", "dem", "des", "ein", "eine", "einer", "einem", "einen", "und", "oder", "aber", "mit", "von", "vom", "zum", "zur",
        "für", "auf", "aus", "bei", "nach", "über", "unter", "was", "wer", "wie", "wann", "wo", "warum", "welche", "welcher", "welches", "ist", "sind",
        "war", "waren", "hat", "haben", "hatte", "wird", "werden", "wurde", "ich", "wir", "sie", "ihr", "mir", "mich", "uns", "nicht", "noch", "schon",
        "auch", "nur", "dass", "denn", "als", "wenn", "im", "in", "am", "an", "es", "zu", "so", "da", "gesagt", "meeting", "meetings", "call", "calls",
        "gespräch", "gespräche", "the", "and", "or", "but", "with", "from", "for", "about", "what", "who", "how", "when", "where", "why", "which", "is",
        "are", "was", "were", "has", "have", "had", "will", "did", "does", "do", "my", "our", "your", "their", "we", "they", "you", "not", "that",
        "this", "said", "say",
        // Words about time or asking: the notes' dates answer those, not their text.
        "habe", "hab", "hast", "letzte", "letzten", "letzter", "woche", "monat", "heute", "gestern", "morgen", "diese", "dieser", "diesem", "alle",
        "alles", "mal", "bitte", "gibt", "gab", "sagte", "soll", "sollen", "muss", "müssen", "kann", "können", "last", "week", "month", "today",
        "yesterday", "tomorrow", "all", "any", "should", "must", "can", "could", "would", "please", "there",
    ];
    let mut terms: Vec<String> = Vec::new();
    for (written, word) in WORD.find_iter(question).map(|m| (m.as_str(), m.as_str().to_lowercase())) {
        if (word.chars().count() >= 3 || is_abbreviation(written)) && !STOP.contains(&word.as_str()) && !terms.contains(&word) {
            terms.push(word);
        }
    }
    terms
}

/// "KI", "HR", "Q4": two letters that mean something, unlike "da" and "so".
pub(crate) fn is_abbreviation(word: &str) -> bool {
    word.chars().count() == 2 && word.chars().all(|c| c.is_uppercase() || c.is_ascii_digit())
}

/// How often `term` occurs in `text`, both in lower case. Two letters only as a word of their own: "ki" is in "Kiel", too.
pub(crate) fn occurrences(text: &str, term: &str) -> usize {
    if term.chars().count() > 2 {
        return text.matches(term).count();
    }
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    text.match_indices(term).filter(|(at, _)| edge(text[..*at].chars().next_back()) && edge(text[at + term.len()..].chars().next())).count()
}

/// Transcript lines with a term, each with the line before it, in the order they were said.
fn passages(text: &str, terms: &[String], max: usize) -> Vec<String> {
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("**[")).collect();
    if terms.is_empty() {
        return lines.iter().take(max).map(|l| l.to_string()).collect();
    }
    let mut picked = std::collections::BTreeSet::new();
    for (i, line) in lines.iter().enumerate() {
        if picked.len() >= max {
            break;
        }
        let lower = line.to_lowercase();
        if terms.iter().any(|t| occurrences(&lower, t) > 0) {
            picked.extend(i.saturating_sub(1)..=i);
        }
    }
    picked.into_iter().map(|i| lines[i].to_string()).collect()
}

/// The found calls as one text for a language model, numbered [1], [2] … so its answer can name them.
pub fn context(found: &[Found], max_length: usize) -> String {
    let share = max_length / found.len().max(1);
    let mut all = String::new();
    for (i, f) in found.iter().enumerate() {
        let mut part = format!("## [{}] {} ({} {})\n", i + 1, f.entry.title, note::date(f.entry.start.date()), note::hm(f.entry.start));
        if !f.summary.is_empty() {
            part += &format!("{}\n", f.summary);
        }
        if !f.passages.is_empty() {
            part += &format!("Excerpts:\n{}\n", f.passages.join("\n"));
        }
        if part.len() > share {
            let cut = (0..=share).rev().find(|&c| part.is_char_boundary(c)).unwrap_or(0);
            part = format!("{} …\n", &part[..cut]);
        }
        all += &part;
        all.push('\n');
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::Meeting;
    use crate::transcript::{Line, Speaker};
    use time::macros::{date, datetime};

    #[test]
    #[cfg(target_os = "macos")]
    fn a_note_in_a_folder_the_finder_named_is_found_by_either_spelling() {
        let dir = tempfile::tempdir().unwrap();
        let notes = dir.path().join("Bu\u{308}ro");
        std::fs::create_dir_all(notes.join("Meetings")).unwrap();
        std::fs::write(notes.join("Meetings/2026-12-28 1000 Test.md"), "---\ntype: meeting\ntitle: Test\ndate: 2026-12-28\nstart: 10:00\nend: 10:20\nduration: 20\nsource: noforgetti\n---\n# Test\n").unwrap();
        let mut history = History::new(&notes, dir.path());
        assert!(history.entry(&dir.path().join("B\u{fc}ro/Meetings/2026-12-28 1000 Test.md")).is_some());
        assert!(history.entry(&dir.path().join("B\u{fc}ro/Meetings/other.md")).is_none());
    }

    fn meeting(title: &str, start: PrimitiveDateTime) -> Meeting {
        Meeting { title: title.into(), app: Some("Zoom".into()), call_start: start, start, end: start + Duration::minutes(24), model: "Parakeet".into(), audio: vec![], recovered: false, pauses: vec![], remark: String::new() }
    }

    fn said(speaker: Speaker, text: &str) -> Line {
        Line { start: 1.0, end: 2.0, speaker, text: text.into() }
    }

    #[test]
    fn notes_brought_along_from_yogurt_are_listed_and_found() {
        let dir = tempfile::tempdir().unwrap();
        let note = "---\nyogurt-id: 7d1f\ndate: 2026-12-14T10:00\nend: 2026-12-14T10:45\nattendees:\n  - Mia Schulz\nfolders: []\n---\n# Budget 2027\nMonday, December 14 · Yogurt\nMia Schulz\n\n## Decisions\n\n- The **budget** stays.\n\n## Transcript\n\n**You** (0:04)\n\nGood morning.\n";
        fs::create_dir(dir.path().join(MEETINGS_FOLDER)).unwrap();
        fs::write(dir.path().join(MEETINGS_FOLDER).join("2026-12-14 1000 Budget 2027.md"), note).unwrap();
        let mut history = History::new(dir.path(), &dir.path().join("rec"));
        let [one] = &history.entries()[..] else { panic!("one note") };
        assert_eq!((one.title.as_str(), one.start, one.duration), ("Budget 2027", datetime!(2026-12-14 10:00), Duration::minutes(45)));
        assert!(one.has_summary);
        assert_eq!(history.search("budget stays").len(), 1);
    }

    #[test]
    fn lists_notes_newest_first_and_rereads_only_changed_ones() {
        let dir = tempfile::tempdir().unwrap();
        let first = note::write(dir.path(), &meeting("Weekly", datetime!(2026-12-14 10:00)), &[said(Speaker::Me, "Hallo zusammen.")]).unwrap();
        note::write(dir.path(), &Meeting { recovered: true, ..meeting("Budget", datetime!(2026-12-15 09:00)) }, &[]).unwrap();
        // A note of another tool in the same folder stays out.
        fs::write(dir.path().join("Meetings").join("other.md"), "---\nsource: other-tool\ndate: 2026-12-16\nstart: 10:00\n---\n").unwrap();

        let mut history = History::new(dir.path(), &dir.path().join("rec"));
        let entries = history.entries();
        assert_eq!(entries.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Budget", "Weekly"]);
        let weekly = &entries[1];
        assert_eq!((weekly.duration, weekly.app.as_deref(), weekly.model.as_str()), (Duration::minutes(24), Some("Zoom"), "Parakeet"));
        assert!(weekly.excerpt.ends_with(": Hallo zusammen.") && !weekly.has_summary && !weekly.recovered);
        assert!(entries[0].recovered);
        assert_eq!(History::new(dir.path(), &dir.path().join("rec")).newest(1), entries[..1]);

        note::update(&first, |t| note::apply_summary(t, "Gut.", "Qwen", datetime!(2026-12-14 11:00), None)).unwrap();
        assert!(history.entry(&first).unwrap().has_summary);
    }

    #[test]
    fn notes_from_the_former_names_stay_in_the_history() {
        for (source, listed) in [("noforgetti", true), ("meetingwave", true), ("meeting-scribe", true), ("some-other-tool", false)] {
            let text = format!("---\r\ntype: meeting\r\ntitle: \"Weekly\"\r\ndate: 2026-12-14\r\nstart: 10:00\r\nsource: {source}\r\n---\r\n\r\n# Weekly\r\n");
            assert_eq!(parse(Path::new("w.md"), &text, Path::new("rec"), &[]).is_some(), listed, "{source}");
        }
    }

    #[test]
    fn audio_is_found_by_the_name_the_call_had_when_it_was_recorded() {
        let rec = tempfile::tempdir().unwrap();
        fs::write(rec.path().join("2026-12-14_100012_Teams Meeting_system.m4a"), b"").unwrap();
        let text = "---\ntype: meeting\ntitle: \"Teams Meeting\"\ndate: 2026-12-14\nstart: 10:00\nsource: noforgetti\n---\n\n# Teams Meeting\n\n\
            > [!info] Aufgenommen 2026-12-14 10:00–10:30 (30m) · lokal transkribiert mit `Parakeet`\n\n**[00:00:01] Ich:** Hallo.\n\n---\n\n\
            ## 23:50 — Teams Meeting\n\n> [!info] Aufgenommen 2026-12-14 23:50–00:10 (20m)\n\n**[00:00:01] Ich:** Weiter.\n";
        let renamed = note::retitle(text, "Teams Meeting", "Server-Umzug");
        let entry = parse(Path::new("n.md"), &renamed, rec.path(), &loose_audio(rec.path())).unwrap();
        assert_eq!(entry.title, "Server-Umzug");
        assert_eq!(entry.parts[0].audio.len(), 1);
        assert_eq!(entry.parts[1].duration, Duration::minutes(20)); // past midnight
        assert_eq!(entry.duration, Duration::minutes(50));
        assert_eq!(transcript_text(&renamed), "Ich: Hallo.\nIch: Weiter.\n");
        // Bold words with a colon in the summary are nobody's words.
        let summary = "# T\n\n## Summary\n\n**Key points:** the budget\n\n_AI summary by x_\n\n## Transcript\n\n**[00:00:01] Mia:** Hello.\n\nAnd welcome.\n";
        assert_eq!((transcript_text(summary).as_str(), excerpt(summary).as_str()), ("Mia: Hello. And welcome.\n", "Mia: Hello."));
    }

    #[cfg(windows)]
    #[test]
    fn a_note_cannot_send_the_app_to_a_strangers_server() {
        let text = "---\naudio:\n  - '\\\\stranger\\share\\a.m4a'\n  - '//stranger/share/b.m4a'\n  - '\\\\?\\UNC\\stranger\\share\\c.m4a'\n  - '\\\\nas\\notes\\d.m4a'\n  - '\\\\?\\C:\\rec\\e.m4a'\n  - 'C:\\rec\\f.m4a'\n---\n";
        let names: Vec<_> = listed_audio(Path::new(r"\\nas\notes\call.md"), text, Path::new(r"C:\rec")).iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["d.m4a", "e.m4a", "f.m4a"]);
    }

    #[test]
    fn deleting_keeps_a_transcribed_file_and_takes_only_own_recordings() {
        let dir = tempfile::tempdir().unwrap();
        let rec = dir.path().join("recordings");
        fs::create_dir_all(&rec).unwrap();
        let (outside, own) = (dir.path().join("Voice message.opus"), rec.join("own.m4a"));
        fs::write(&outside, b"x").unwrap();
        fs::write(&own, b"x").unwrap();
        let sneaky = rec.join("..").join("Voice message.opus");
        let m = Meeting { audio: vec![outside.clone(), own.clone(), sneaky], app: None, ..meeting("Import", datetime!(2026-12-18 10:00)) };
        let path = note::write(dir.path(), &m, &[said(Speaker::Others, "Hello.")]).unwrap();

        let mut history = History::new(dir.path(), &rec);
        let one = entry(&path, &rec).unwrap();
        assert_eq!([one.clone()], history.entries()[..], "a note read by itself is the same");
        assert_eq!(trash_list(&one, &history.entries(), &rec), [path.clone(), own]);
        assert!(deletes_audio(&one, &history.entries(), &rec));

        // The folder of a call goes as a whole, unless something typed or another recording lies in it.
        let call = rec.join("1798");
        fs::create_dir_all(&call).unwrap();
        let (mic, system) = (call.join("mic.flac"), call.join("system.flac"));
        ["mic.flac", "system.flac", "words.json", "session.json"].iter().for_each(|f| fs::write(call.join(f), b"x").unwrap());
        let both = Entry { parts: vec![Part { audio: vec![mic.clone(), system.clone()], ..one.parts[0].clone() }], ..one.clone() };
        assert_eq!(trash_list(&both, &[], &rec), [path.clone(), call.clone()]);
        fs::write(call.join("notes.txt"), "typed").unwrap();
        assert_eq!(trash_list(&both, &[], &rec), [path.clone(), mic, system]);

        // A second note with the same audio keeps it.
        let copy = path.with_file_name("copy.md");
        fs::copy(&path, &copy).unwrap();
        assert_eq!(trash_list(&one, &history.entries(), &rec), [path]);
        assert!(!deletes_audio(&one, &history.entries(), &rec));
    }

    #[test]
    fn search_marks_matches_in_titles_and_finds_them_deep_in_the_transcript() {
        let dir = tempfile::tempdir().unwrap();
        // A long first turn, so the match lies beyond the excerpt, or at least beyond what a row shows of it.
        let mut lines = vec![said(Speaker::Me, &format!("{}Zahnarzt. {}", "Hallo. ".repeat(20), "Hallo. ".repeat(30)))];
        lines.push(Line { start: 300.0, end: 302.0, speaker: Speaker::Named("Mia".into()), text: "Die Frist für das BUDGET ist Freitag.".into() });
        note::write(dir.path(), &meeting("Weekly", datetime!(2026-12-14 10:00)), &lines).unwrap();
        note::write(dir.path(), &meeting("Budget 2027", datetime!(2026-12-15 10:00)), &[]).unwrap();
        let mut history = History::new(dir.path(), dir.path());

        let hits = history.search("budget");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title_marks, [0..6]);
        assert_eq!(hits[1].excerpt, "Mia: Die Frist für das BUDGET ist Freitag.");
        assert_eq!(&hits[1].excerpt[hits[1].excerpt_marks[0].clone()], "BUDGET");
        let dentist = &history.search("zahnarzt")[0];
        assert!(dentist.excerpt.starts_with('…') && dentist.excerpt_marks[0].start < 60, "{}", dentist.excerpt);
        assert_eq!(history.search("").len(), 2);
        assert!(history.search("Parakeet").is_empty()); // the info line is no content
        let summed = dir.path().join(MEETINGS_FOLDER).join("2026-12").join("2026-12-15 1000 Budget 2027.md");
        note::update(&summed, |t| note::apply_summary(t, "### Decisions\n- No decisions on the move.", "Qwen", datetime!(2026-12-15 11:00), None)).unwrap();
        assert!(["summary", "zusammenfassung", "qwen", "transcript", "transkript"].iter().all(|own| history.search(own).is_empty()));
        assert_eq!(history.search("decisions")[0].excerpt, "- No decisions on the move.");
        // Words may stand anywhere in the note, in quotation marks only side by side; "ß" is found as "ss".
        assert_eq!(history.search("freitag frist weekly").len(), 1);
        assert_eq!(history.search("„Frist für“").len(), 1);
        assert!(history.search("\"Frist Freitag\"").is_empty() && history.search("Frist Montag").is_empty());
        assert_eq!(find_all("Große Straße", "strasse"), [7..14]);
        assert_eq!(find_all("Strasse", "straße"), [0..7]);

        assert_eq!(find_all("Äpfel und äPFEL", "äpfel"), [0..6, 11..17]);
        assert_eq!(find_all("İstanbul", "stan"), [2..6]);
    }

    #[test]
    fn questions_find_the_notes_with_the_rare_words() {
        let dir = tempfile::tempdir().unwrap();
        note::write(dir.path(), &meeting("Weekly", datetime!(2026-12-14 10:00)), &[said(Speaker::Others, "Lindner braucht das Angebot.")]).unwrap();
        note::write(dir.path(), &meeting("Jour fixe", datetime!(2026-12-15 10:00)), &[said(Speaker::Others, "Nichts Neues.")]).unwrap();
        let mut history = History::new(dir.path(), dir.path());

        let found = history.find("Was hat Lindner gesagt?", 5, 12);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.title, "Weekly");
        assert_eq!(found[0].passages.len(), 1);
        // Nothing to look for: the newest calls.
        assert_eq!(history.find("Was war diese Woche?", 5, 12)[0].entry.title, "Jour fixe");
        assert!(context(&found, 4000).starts_with("## [1] Weekly (2026-12-14 10:00)\n"));
    }

    #[test]
    fn groups_today_yesterday_this_week_then_months_with_correct_plurals() {
        let german = crate::i18n::test_language(true);
        let today = date!(2026-12-18); // a Friday
        assert_eq!(group_label(today, today), "Heute");
        assert_eq!(group_label(date!(2026-12-17), today), "Gestern");
        assert_eq!(group_label(date!(2026-12-14), today), "Diese Woche"); // Monday
        assert_eq!(group_label(date!(2026-12-13), today), "Dezember 2026");
        assert_eq!(group_label(date!(2025-03-02), today), "März 2025");

        let days = [date!(2026-12-18), date!(2026-12-18), date!(2026-12-15), date!(2026-11-30)];
        let groups = groups(&days, today, |d| *d);
        assert_eq!(groups.iter().map(|(l, g)| (l.as_str(), g.len())).collect::<Vec<_>>(), [("Heute", 2), ("Diese Woche", 1), ("November 2026", 1)]);

        assert_eq!(count_label(1, ""), "1 Gespräch");
        assert_eq!(count_label(6, ""), "6 Gespräche");
        assert_eq!(count_label(3, " Budget "), "3 Treffer für „Budget“");
        drop(german);
        let _english = crate::i18n::test_language(false);
        assert_eq!(count_label(1, "Budget"), "1 result for “Budget”");
        assert_eq!(group_label(date!(2026-12-01), today), "December 2026");
    }
}
