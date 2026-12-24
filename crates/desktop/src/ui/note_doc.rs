//! A note read for showing: summary, own notes, transcript turns and speaker shares. Pure text work, no UI, so
//! it is tested here. The layout is the one `core::note` writes (`**[00:01:02] Mia:** text`, one turn per line).

use noforgetti_core::note;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// Seconds from the start of the call (later parts of a call continue after the earlier ones).
    pub secs: f64,
    pub clock: String,
    /// The time as the note writes it ("00:01:02"), to find the line again.
    pub stamp: String,
    pub who: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Turn(Turn),
    /// "Aufnahme pausiert 14:10–14:14", between turns.
    Marker(String),
    /// "15:30 — Title": a later part of the call starts here.
    Part(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub summary: Option<String>,
    /// Who wrote the summary ("Qwen 3.5, auf diesem Rechner"), from the frontmatter.
    pub ai_model: Option<String>,
    pub my_notes: Option<String>,
    pub items: Vec<Item>,
    /// Speaker and share of the words, biggest first.
    /// Sections the user added in the text, heading and content.
    pub own: Vec<(String, String)>,
    pub shares: Vec<(String, f32)>,
    pub has_transcript: bool,
}

static TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*\[(\d{1,2}):(\d{2}):(\d{2})\] (.+?):\*\*\s*(.*)$").unwrap());
static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^_\((.+)\)_$").unwrap());
static MY_NOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^## (?:My notes|Meine Notizen)\s*$").unwrap());
static TRANSCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^## (?:Transcript|Transkript)\s*$").unwrap());

/// `part_starts`: seconds at which each recorded part begins (from the history), so a later part's times continue
/// where the earlier one stopped.
pub fn parse(text: &str, part_starts: &[f64]) -> Doc {
    let mut doc = Doc { summary: note::summary_text(text), ai_model: note::front_value(text, "ai-model"), ..Doc::default() };
    let mut section = Section::Other;
    let mut notes: Vec<&str> = Vec::new();
    let mut part = 0usize;
    let ours = noforgetti_core::summary::summary_section(text).unwrap_or_default();
    let body = note::body(text).replacen(ours, "", 1);
    for line in body.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            section = if MY_NOTES.is_match(line) {
                Section::MyNotes
            } else if TRANSCRIPT.is_match(line) {
                doc.has_transcript = true;
                Section::Transcript
            } else if section == Section::Transcript && is_part_heading(rest) {
                // "## 15:30 — Title": the next part of a call, inside the transcript.
                part += 1;
                doc.items.push(Item::Part(rest.to_string()));
                Section::Transcript
            } else {
                doc.own.push((rest.trim().to_string(), String::new()));
                Section::Own
            };
            continue;
        }
        match section {
            Section::MyNotes => notes.push(line),
            Section::Own => {
                if let Some((_, own)) = doc.own.last_mut() {
                    own.push_str(line);
                    own.push('\n');
                }
            }
            Section::Transcript => {
                if let Some(c) = TURN.captures(line) {
                    let n = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
                    let secs = n(1) * 3600.0 + n(2) * 60.0 + n(3) + part_starts.get(part).copied().unwrap_or(0.0);
                    let clock = if n(1) > 0.0 { format!("{}:{}:{}", &c[1], &c[2], &c[3]) } else { format!("{}:{}", &c[2], &c[3]) };
                    let stamp = format!("{:0>2}:{}:{}", &c[1], &c[2], &c[3]);
                    doc.items.push(Item::Turn(Turn { secs, clock, stamp, who: c[4].to_string(), text: c[5].to_string() }));
                } else if let Some(c) = MARKER.captures(line) {
                    doc.items.push(Item::Marker(c[1].to_string()));
                } else if !line.trim().is_empty() && line.trim() != "---" {
                    // Added by hand below a line: it belongs to what was said there.
                    match doc.items.last_mut() {
                        Some(Item::Turn(turn)) => turn.text = format!("{}\n{}", turn.text, line.trim()),
                        _ => doc.items.push(Item::Marker(line.trim().to_string())),
                    }
                }
            }
            // Written by hand under the title. The title and the line about the recording are shown elsewhere.
            Section::Other => {
                if !line.trim().is_empty() && !line.starts_with("# ") && !line.starts_with("> [!info]") && line.trim() != "---" {
                    if doc.own.is_empty() {
                        doc.own.push((String::new(), String::new()));
                    }
                    doc.own[0].1 += &format!("{line}\n");
                }
            }
        }
    }
    let mine = notes.join("\n");
    doc.my_notes = (!mine.trim().is_empty()).then(|| mine.trim().to_string());
    doc.shares = shares(&doc.items);
    doc
}

#[derive(PartialEq, Clone, Copy)]
enum Section {
    Other,
    Own,
    MyNotes,
    Transcript,
}

fn is_part_heading(rest: &str) -> bool {
    rest.len() > 5 && rest.as_bytes()[2] == b':' && rest[..2].bytes().all(|b| b.is_ascii_digit()) && rest[3..5].bytes().all(|b| b.is_ascii_digit())
}

/// Share of the words per speaker. Words, not time: a line has no end time in the note.
fn shares(items: &[Item]) -> Vec<(String, f32)> {
    let mut words: Vec<(String, usize)> = Vec::new();
    for item in items {
        if let Item::Turn(t) = item {
            let n = t.text.split_whitespace().count();
            match words.iter_mut().find(|(w, _)| *w == t.who) {
                Some(e) => e.1 += n,
                None => words.push((t.who.clone(), n)),
            }
        }
    }
    let total: usize = words.iter().map(|(_, n)| n).sum();
    if total == 0 {
        return Vec::new();
    }
    words.sort_by(|a, b| b.1.cmp(&a.1));
    words.into_iter().map(|(w, n)| (w, n as f32 / total as f32)).collect()
}

/// "05:12" or "00:05:12" (a source's time in Fragen) as seconds.
pub fn parse_clock(text: &str) -> Option<f64> {
    let parts: Vec<f64> = text.trim().split(':').map(|p| p.parse::<f64>()).collect::<Result<_, _>>().ok()?;
    match parts[..] {
        [m, s] => Some(m * 60.0 + s),
        [h, m, s] => Some(h * 3600.0 + m * 60.0 + s),
        _ => None,
    }
}

/// The index (in `items`) of the turn being said at `secs`: the last one that began before it.
pub fn turn_at(items: &[Item], secs: f64) -> Option<usize> {
    let mut found = None;
    for (i, item) in items.iter().enumerate() {
        if let Item::Turn(t) = item {
            if t.secs <= secs + 0.25 {
                found = Some(i);
            } else {
                break;
            }
        }
    }
    found
}

/// From when to when I speak: up to the next turn, but no longer than a few sentences take, as only starts are noted.
pub fn mine(items: &[Item]) -> Vec<(f64, f64)> {
    let turns: Vec<&Turn> = items.iter().filter_map(|i| if let Item::Turn(t) = i { Some(t) } else { None }).collect();
    let next = |i: usize| turns.get(i + 1).map_or(f64::MAX, |t| t.secs);
    // The time is noted in whole seconds, rounded down.
    (0..turns.len()).filter(|&i| noforgetti_core::transcript::is_me(&turns[i].who)).map(|i| (turns[i].secs, next(i).clamp(turns[i].secs + 2.0, turns[i].secs + 10.0))).collect()
}

/// Where `words` (in lower case) stand in `text`.
pub fn places(text: &str, words: &str) -> Vec<std::ops::Range<usize>> {
    if words.is_empty() {
        return Vec::new();
    }
    // A capital letter can be longer or shorter than its small one, so every small byte remembers its letter.
    let letters: Vec<(usize, usize)> = text.char_indices().flat_map(|(at, c)| std::iter::repeat_n((at, at + c.len_utf8()), c.to_lowercase().map(char::len_utf8).sum())).collect();
    let small: String = text.chars().flat_map(char::to_lowercase).collect();
    small.match_indices(words).map(|(at, found)| letters[at].0..letters[at + found.len() - 1].1).collect()
}

/// Where the word number `i` stands in `text`.
pub fn word(text: &str, i: usize) -> Option<std::ops::Range<usize>> {
    let word = text.split_whitespace().nth(i)?;
    let start = word.as_ptr() as usize - text.as_ptr() as usize;
    Some(start..start + word.len())
}

/// The turns (as indices in `items`) that contain `words`, which are lower case already.
pub fn turns_with(items: &[Item], words: &str) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Turn(t) if t.text.to_lowercase().contains(words))).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ntitle: \"1:1 mit Mia\"\nai-model: \"Qwen 3.5, auf diesem Rechner\"\n---\n\n# 1:1 mit Mia\n\n## Zusammenfassung\n\nMia braucht die Zahlen.\n\n_KI-Zusammenfassung von Qwen am 2026-12-18 10:00. Bitte vor dem Weitergeben prüfen._\n\n## Meine Notizen\n\n- Preis\n\n## Transkript\n\n**[00:00:05] Mia:** Hallo zusammen.\n\n**[00:01:10] Ich:** Hallo Mia, schön dich zu hören heute.\n\n_(Aufnahme pausiert 14:10–14:14)_\n\n---\n\n## 15:30 — 1:1 mit Mia\n\n**[00:00:02] Mia:** Weiter.\n";

    #[test]
    fn reads_summary_notes_turns_and_continues_later_parts() {
        let doc = parse(NOTE, &[0.0, 3600.0]);
        assert_eq!(doc.summary.as_deref(), Some("Mia braucht die Zahlen."));
        assert_eq!(doc.ai_model.as_deref(), Some("Qwen 3.5, auf diesem Rechner"));
        assert_eq!(doc.my_notes.as_deref(), Some("- Preis"));
        let turns: Vec<_> = doc.items.iter().filter_map(|i| if let Item::Turn(t) = i { Some(t) } else { None }).collect();
        assert_eq!(turns.len(), 3);
        assert_eq!((turns[1].secs, turns[1].clock.as_str(), turns[1].who.as_str()), (70.0, "01:10", "Ich"));
        assert_eq!(turns[2].secs, 3602.0); // second part starts an hour in
        assert!(doc.items.iter().any(|i| matches!(i, Item::Marker(m) if m.contains("14:10"))));
        assert!(doc.items.iter().any(|i| matches!(i, Item::Part(p) if p.starts_with("15:30"))));
        assert_eq!(doc.shares[0].0, "Ich"); // 7 words against 4
        assert!(doc.own.is_empty());
    }

    #[test]
    fn what_the_user_wrote_into_the_text_is_shown_too() {
        let note = NOTE.replace("## Meine Notizen", "## Offene Punkte\n\n- Vertrag\n\n## Meine Notizen") + "\n## Zusammenfassung\n\nVon Hand.\n";
        let doc = parse(&note, &[0.0, 3600.0]);
        let own: Vec<(&str, &str)> = doc.own.iter().map(|(heading, text)| (heading.as_str(), text.trim())).collect();
        assert_eq!(own, [("Offene Punkte", "- Vertrag"), ("Zusammenfassung", "Von Hand.")]);
        assert_eq!((doc.summary.as_deref(), doc.my_notes.as_deref()), (Some("Mia braucht die Zahlen."), Some("- Preis")));

        // Under the title, and between two lines of the transcript.
        let note = NOTE.replace("# 1:1 mit Mia\n\n## Zus", "# 1:1 mit Mia\n\nNicht weitergeben.\n\n## Zus").replace("Hallo zusammen.\n", "Hallo zusammen.\n(lacht)\n");
        let doc = parse(&note, &[0.0, 3600.0]);
        assert_eq!(doc.own, [(String::new(), "Nicht weitergeben.\n".to_string())]);
        assert!(doc.items.iter().any(|i| matches!(i, Item::Turn(t) if t.text == "Hallo zusammen.\n(lacht)")));
    }

    #[test]
    fn finds_the_turn_for_a_time_and_reads_clocks() {
        let doc = parse(NOTE, &[0.0, 3600.0]);
        assert!(turn_at(&doc.items, 1.0).is_none());
        let at = |s| match &doc.items[turn_at(&doc.items, s).unwrap()] {
            Item::Turn(t) => t.who.clone(),
            _ => unreachable!(),
        };
        assert_eq!(at(6.0), "Mia");
        assert_eq!(at(100.0), "Ich");
        assert_eq!(mine(&doc.items), [(70.0, 80.0)]); // the next turn is an hour away
        assert_eq!(parse_clock("05:12"), Some(312.0));
        assert_eq!(parse_clock("01:00:01"), Some(3601.0));
        assert_eq!(parse_clock("x"), None);
    }
}
