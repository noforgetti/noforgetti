//! Titles that only name the app ("Teams Meeting", "3CX call", a window that just says "Zoom") say nothing in the
//! history. Once a summary knows what the call was about, a short title from it replaces them; a real name from the
//! calendar or the app is never touched.

/// Written with spaces, never with hyphens.
const WORDS: [&str; 13] = [
    "call", "anruf", "meeting", "besprechung", "conversation", "gespräch", "online meeting", "online gespräch", "teams meeting", "microsoft teams meeting", "besprechung in microsoft teams", "untitled", "unbenannt",
];
const SUFFIXES: [&str; 7] = ["", " meeting", " call", " anruf", " besprechung", " conversation", " gespräch"];

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `app_names` are the names of the recognised apps (Teams, Zoom, 3CX …), so "Zoom call" counts as generic. So does
/// "Gespräch 14:30", as a recording by hand is called until somebody knows better.
pub fn is_generic(title: &str, app_names: &[&str]) -> bool {
    let plain = |text: &str| squash(&text.to_lowercase().replace('-', " "));
    let mut t = plain(title);
    if let Some((rest, clock)) = t.rsplit_once(' ')
        && clock.len() == 5
        && clock.bytes().enumerate().all(|(i, b)| if i == 2 { b == b':' } else { b.is_ascii_digit() })
    {
        t = rest.to_string();
    }
    t.is_empty() || WORDS.contains(&t.as_str()) || app_names.iter().any(|name| SUFFIXES.iter().any(|s| t == format!("{}{s}", plain(name))))
}

/// The model's answer as a title, or None when it is not one (empty, a sentence, a list).
pub fn clean(answer: &str, app_names: &[&str]) -> Option<String> {
    const WRAP: [char; 9] = ['"', '\'', '„', '“', '”', '«', '»', '*', '`'];
    let mut line = answer.lines().map(str::trim).find(|l| !l.is_empty())?.to_string();
    // "# Title", "Title: Budget" and the like.
    let lower = line.to_lowercase();
    if let Some(rest) = ["title:", "titel:"].iter().find_map(|p| lower.starts_with(p).then(|| line[p.len()..].to_string())) {
        line = rest;
    } else if line.starts_with('#') {
        line = line.trim_start_matches('#').to_string();
    }
    // Quotes and a full stop in either order: „Budget 2027“. or „Budget 2027.“
    let line = squash(line.trim().trim_matches(WRAP).trim_end_matches(['.', ':']).trim_matches(WRAP).trim());
    (!(line.is_empty() || line.chars().count() > 80 || line.split(' ').count() > 10 || is_generic(&line, app_names))).then_some(line)
}

fn yaml(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The note with its heading and frontmatter title set to `title`. The old title stays as `recorded-as`: the
/// recordings on disk are named after it and found by it. Unchanged when the heading is no longer `old` (renamed by
/// hand meanwhile).
pub fn rename(note: &str, old: &str, title: &str) -> String {
    let flen = super::note_text::frontmatter_len(note);
    let mut out = String::with_capacity(note.len() + title.len());
    let (mut heading_done, mut renamed) = (false, false);
    // The heading first: if it is not `old` any more, nothing changes at all.
    let heading_ok = note[flen..].lines().find_map(|l| l.strip_prefix("# ")).is_some_and(|h| h.trim() == old);
    if !heading_ok {
        return note.to_string();
    }
    let nl = if note.contains("\r\n") { "\r\n" } else { "\n" };
    let has_recorded_as = note[..flen].lines().any(|l| l.starts_with("recorded-as: "));
    let mut offset = 0;
    for raw in note.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let eol = &raw[line.len()..];
        if offset < flen && line.starts_with("title: ") && !renamed {
            out.push_str(&format!("title: {}", yaml(title)));
            if !has_recorded_as {
                out.push_str(&format!("{nl}recorded-as: {}", yaml(old)));
            }
            renamed = true;
        } else if offset >= flen && !heading_done && line.starts_with("# ") {
            out.push_str(&format!("# {title}"));
            heading_done = true;
        } else {
            out.push_str(line);
        }
        out.push_str(eol);
        offset += raw.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_that_only_name_the_app_are_generic() {
        let apps = ["Microsoft Teams", "Teams", "3CX", "Zoom"];
        for t in ["Teams Meeting", "  zoom   call ", "3CX-Anruf", "Besprechung", "", "Untitled", "Microsoft Teams"] {
            assert!(is_generic(t, &apps), "{t:?}");
        }
        for t in ["Budget 2027", "Zoom Roadmap", "Meeting mit Mia", "Gespräch mit Mia 14:30", "Standup 09:15"] {
            assert!(!is_generic(t, &apps), "{t:?}");
        }
        // As the app itself names a call without a name, in both languages.
        let apps: Vec<&str> = crate::detect::APPS.iter().flat_map(|a| [a.name, a.short]).collect();
        for german in [false, true] {
            let _language = crate::i18n::test_language(german);
            for app in crate::detect::APPS {
                let title = crate::detect::title::stand_in(app);
                assert!(is_generic(&title, &apps), "{title:?}");
            }
            assert!(is_generic(&format!("{} 14:30", crate::i18n::t("Conversation", "Gespräch")), &apps));
        }
    }

    #[test]
    fn a_model_answer_becomes_a_title_or_nothing() {
        assert_eq!(clean("  \n„Budget 2027.“\nWeil ...", &[]).as_deref(), Some("Budget 2027"));
        assert_eq!(clean("# Preisgespräch Müller", &[]).as_deref(), Some("Preisgespräch Müller"));
        assert_eq!(clean("Titel: **Roadmap Q3**", &[]).as_deref(), Some("Roadmap Q3"));
        assert_eq!(clean("Meeting", &[]), None);
        assert_eq!(clean("Das war ein langes Gespräch über viele verschiedene Themen aus der ganzen Woche", &[]), None);
        assert_eq!(clean("", &[]), None);
    }

    #[test]
    fn renaming_keeps_the_old_name_for_the_recordings_and_respects_manual_renames() {
        let note = "---\ntitle: \"Teams Meeting\"\nsource: noforgetti\n---\n# Teams Meeting\n\ntext\n";
        let out = rename(note, "Teams Meeting", "Budget 2027");
        assert_eq!(out, "---\ntitle: \"Budget 2027\"\nrecorded-as: \"Teams Meeting\"\nsource: noforgetti\n---\n# Budget 2027\n\ntext\n");
        assert_eq!(rename(&out, "Budget 2027", "Neu"), out.replace("Budget 2027", "Neu"), "recorded-as keeps the first name");
        // The user renamed it meanwhile: leave it.
        assert_eq!(rename(note, "Something else", "Budget"), note);
        // No frontmatter: only the heading.
        assert_eq!(rename("# A\n\nx\n", "A", "B"), "# B\n\nx\n");
    }
}
