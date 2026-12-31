//! What a conversation belongs to: a client, a project, a topic. It is one line in the note itself (`project: "Lindner"`),
//! which other programs such as Obsidian show and filter by, too. There is no list of projects besides: one that no note
//! names any more is gone.

use crate::history::Entry;
use crate::note;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The line, also as a list the way other programs write one.
static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^project:[^\r\n]*(?:\r?\n[ \t]+- [^\r\n]*)*\r?\n").unwrap());

/// A name as it goes into a note; None when there is nothing in it.
pub fn clean(name: &str) -> Option<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(['"', '\'', '[', ']']).trim();
    (!name.is_empty()).then(|| name.chars().take(60).collect::<String>().trim_end().to_string())
}

/// The project of a note. Another program may have made a link of it ("[[Lindner]]") or a list, whose first item counts.
pub fn of(text: &str) -> Option<String> {
    note::front_list(text, "project").into_iter().next().or_else(|| note::front_value(text, "project")).and_then(|v| clean(&v))
}

/// The note with this project, or without one. A note without a head of its own stays as it is.
pub fn with(text: &str, name: Option<&str>) -> String {
    let (front, nl) = (note::frontmatter(text), note::newline(text));
    if front.is_empty() {
        return text.to_string();
    }
    let bare = LINE.replace(front, "").into_owned();
    let line = name.and_then(clean).map(|name| format!("project: {}{nl}", note::yaml(&name))).unwrap_or_default();
    // Before the tags, where the note's other facts end; else as the last line of the head.
    let at = bare.find(&format!("{nl}tags:")).map(|at| at + nl.len()).or_else(|| bare.trim_end().rfind("---")).unwrap_or(bare.len());
    format!("{}{line}{}{}", &bare[..at], &bare[at..], &text[front.len()..])
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The projects of these calls, each with how many it has, the one used last first.
pub fn all(entries: &[Entry]) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    for name in entries.iter().filter_map(|e| e.project.as_ref()) {
        match found.iter_mut().find(|(known, _)| same(known, name)) {
            Some((_, count)) => *count += 1,
            None => found.push((name.clone(), 1)),
        }
    }
    found
}

/// Whether the call belongs to `project`, however it is written.
pub fn belongs(entry: &Entry, project: &str) -> bool {
    entry.project.as_ref().is_some_and(|p| same(p, project))
}

/// What was typed, spelled as the project is spelled already: "lindner" does not become a second one.
pub fn spelled(typed: &str, known: &[(String, usize)]) -> Option<String> {
    let name = clean(typed)?;
    Some(known.iter().find(|(k, _)| same(k, &name)).map_or(name, |(k, _)| k.clone()))
}

/// The project of a new call: that of the last one with the same title ("Weekly Lindner"). None when it has one, or when
/// the title only names the app.
pub fn guess(entries: &[Entry], note: &Path, app_names: &[&str]) -> Option<String> {
    let new = entries.iter().find(|e| e.path == note).filter(|e| e.project.is_none())?;
    if crate::summary::is_generic_title(&new.title, app_names) {
        return None;
    }
    entries.iter().filter(|e| e.path != note && e.start <= new.start).find(|e| same(e.title.trim(), new.title.trim()))?.project.clone()
}

/// Gives every one of these notes the project `name`, or takes it from them. Returns how many could not be changed.
pub fn change(notes: &[PathBuf], name: Option<&str>) -> usize {
    let failed = |path: &&PathBuf| note::update(path, |text| with(text, name)).inspect_err(|e| log::warn!("the project was not written into a note: {e:#}")).is_err();
    notes.iter().filter(failed).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const NOTE: &str = "---\ntype: meeting\ntitle: \"Weekly\"\nsource: noforgetti\ntags:\n  - meeting\n---\n\n# Weekly\n\nproject: no head\n";

    #[test]
    fn a_project_is_one_line_in_the_head_of_the_note() {
        assert_eq!(of(NOTE), None);
        let once = with(NOTE, Some("  Praxis   \"Lindner\" "));
        assert!(once.contains("source: noforgetti\nproject: \"Praxis \\\"Lindner\"\ntags:\n"), "{once}");
        let named = with(&once, Some("Lindner"));
        assert_eq!((of(&named).as_deref(), named.matches("\nproject: ").count()), (Some("Lindner"), 2), "one in the head, one line of the user's below");
        assert_eq!(with(&named, None), NOTE, "taken away it leaves no trace");
        assert_eq!(with(&named, Some(" ")), NOTE);
        assert_eq!(with("# No head\n", Some("X")), "# No head\n");
        let windows = NOTE.replace('\n', "\r\n");
        assert_eq!(with(&with(&windows, Some("Lindner")), None), windows);
        let bare = "---\ntitle: a\n---\ntext\n";
        assert_eq!(with(bare, Some("L")), "---\ntitle: a\nproject: \"L\"\n---\ntext\n");
    }

    #[test]
    fn what_other_programs_make_of_it_is_read() {
        let front = |line: &str| of(&format!("---\ntitle: a\n{line}\ntags: [x]\n---\n"));
        assert_eq!(front("project: Lindner").as_deref(), Some("Lindner"));
        assert_eq!(front("project: \"[[Lindner]]\"").as_deref(), Some("Lindner"));
        assert_eq!(front("project:\n  - Lindner\n  - Behrend").as_deref(), Some("Lindner"));
        assert_eq!(front("project: [Lindner, Behrend]").as_deref(), Some("Lindner"));
        assert_eq!(front("project:"), None);
        assert_eq!(front("project: []"), None);
        let firm = "Müller, Meier & Co. KG";
        assert_eq!(of(&with(NOTE, Some(firm))).as_deref(), Some(firm), "a comma belongs to the name");
        let list = "---\ntitle: a\nproject:\n  - Lindner\n  - Behrend\ntags: [x]\n---\n";
        assert_eq!(with(list, Some("Neu")), "---\ntitle: a\nproject: \"Neu\"\ntags: [x]\n---\n");
    }

    fn entry(name: &str, title: &str, day: u8, project: Option<&str>) -> Entry {
        let start = datetime!(2026-12-01 10:00).replace_day(day).unwrap();
        Entry { path: name.into(), title: title.into(), start, duration: time::Duration::HOUR, app: None, parts: vec![], excerpt: String::new(), model: String::new(), has_summary: false, recovered: false, project: project.map(str::to_string) }
    }

    #[test]
    fn a_call_joins_the_last_one_with_its_title() {
        // Newest first, as the history has them.
        let entries = [
            entry("new", "weekly Lindner", 9, None),
            entry("teams", "Teams meeting", 8, None),
            entry("c", "Weekly Lindner", 7, Some("Lindner")),
            entry("b", "Weekly Lindner", 6, Some("Old name")),
            entry("a", "Teams meeting", 5, Some("Behrend")),
        ];
        assert_eq!(guess(&entries, Path::new("new"), &["Teams"]).as_deref(), Some("Lindner"));
        assert_eq!(guess(&entries, Path::new("teams"), &["Teams"]), None, "every call is called that");
        assert_eq!(guess(&entries, Path::new("c"), &["Teams"]), None, "it has one");
        assert_eq!(guess(&entries, Path::new("gone"), &[]), None);
        let left = [entry("new", "Weekly", 9, None), entry("b", "Weekly", 8, None), entry("a", "Weekly", 7, Some("X"))];
        assert_eq!(guess(&left, Path::new("new"), &[]), None, "the last one was taken out on purpose");

        assert_eq!(all(&entries), [("Lindner".to_string(), 1), ("Old name".to_string(), 1), ("Behrend".to_string(), 1)]);
        assert_eq!(spelled(" lindner", &all(&entries)).as_deref(), Some("Lindner"));
        assert!(belongs(&entries[2], "LINDNER") && !belongs(&entries[0], "Lindner"));
    }
}
