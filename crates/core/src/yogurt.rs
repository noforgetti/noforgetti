//! Conversations somebody brings along from Yogurt. It can copy each one into a folder as Markdown, laid out differently
//! from our notes (`**Mia** (1:05)`, then a paragraph with what Mia said). Read here, such a file looks like a note of our
//! own, so showing, searching, exporting, asking and renaming work without knowing about it. The file itself stays as it is
//! until the user changes something in it.

use crate::note::{self, Meeting};
use crate::transcript::{Line, Speaker};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use time::PrimitiveDateTime;

/// A turn's own line: the voice and the time. The words follow after an empty line.
static TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\*\*(.+?)\*\* \((?:(\d+):)?(\d{1,2}):(\d{2})\)[ \t]*$").unwrap());
/// The heading of the transcript is in the language of the app; what follows it tells what it is.
static TRANSCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^## .+\n+(\*\*.+?\*\* \((?:\d+:)?\d{1,2}:\d{2}\)[ \t]*)$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^#{1,2} ").unwrap());
static ESCAPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([[:punct:]])").unwrap());

// "You", "Them" and "My notes" in the languages the app comes in.
const YOU: &str = "|You|أنت|আপনি|Vy|Dig|Du|Εσύ|Tú|Sinä|Ikaw|Vous|את/ה|आप|Te|Kamu|Tu|あなた|나|Anda|Jij|Ty|Você|Вы|คุณ|Sen|Ви|Bạn|你|";
const THEM: &str = "|Them|الآخرون|অন্যরা|Ostatní|Andre|Andere|Οι άλλοι|Los demás|Muut|Iba|Les autres|האחרים|बाकी लोग|Mások|Yang lain|Altri|相手|상대방|Anderen|Inni|Outros|Ceilalți|Собеседники|Andra|คนอื่น|Diğerleri|Співрозмовники|Người khác|对方|對方|";
const MY_NOTES: &str = "|My notes|ملاحظاتي|আমার নোট|Moje poznámky|Mine noter|Meine Notizen|Οι σημειώσεις μου|Mis notas|Omat muistiinpanot|Mga note ko|Mes notes|ההערות שלי|मेरे नोट्स|Saját jegyzetek|Catatan saya|Le mie note|マイノート|내 노트|Nota saya|Mine notater|Mijn notities|Moje notatki|Minhas notas|Notițele mele|Мои заметки|Mina anteckningar|โน้ตของฉัน|Notlarım|Мої нотатки|Ghi chú của tôi|我的笔记|我的筆記|";

fn one_of(words: &str, word: &str) -> bool {
    !word.contains('|') && words.contains(&format!("|{word}|"))
}

/// "2026-12-14T10:00" or "2026-12-14 10:00" from the frontmatter.
fn stamp(text: &str, key: &str) -> Option<PrimitiveDateTime> {
    let value = note::front_value(text, key)?.replacen('T', " ", 1);
    PrimitiveDateTime::parse(&value, time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]")).ok()
}

/// The file at `path` as a note of ours; `None` when it is not Yogurt's, or was changed here and is ours already.
pub fn as_note(path: &Path, text: &str) -> Option<String> {
    note::front_value(text, "yogurt-id")?;
    if note::front_value(text, "source").is_some() {
        return None;
    }
    let text = &text.replace("\r\n", "\n");
    let start = stamp(text, "date")?;
    let end = stamp(text, "end").filter(|end| *end >= start).unwrap_or(start);
    let people = note::front_list(text, "attendees");
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();

    let body = note::body(text).trim_start();
    let (title, mut rest) = match body.strip_prefix("# ") {
        Some(b) => b.split_once('\n').unwrap_or((b, "")),
        None => ("", body),
    };
    // Under the title: the date, then the people and links to the recording if there are any.
    for i in 0..3 {
        rest = rest.trim_start();
        let (paragraph, after) = rest.split_once("\n\n").unwrap_or((rest, ""));
        let head = if i == 0 {
            // Not a paragraph the user put there.
            !paragraph.starts_with('#') && (paragraph.contains(&start.year().to_string()) || paragraph.contains("yogurt.so"))
        } else {
            !people.is_empty() && paragraph.ends_with(&people.join(", ")) || ["me.", "them."].iter().any(|side| paragraph.contains(&format!("%20-%20{side}")))
        };
        if !head {
            break;
        }
        rest = after;
    }

    let (notes, said) = match TRANSCRIPT.captures(rest) {
        Some(c) => (&rest[..c.get(0)?.start()], &rest[c.get(1)?.start()..]),
        None => (rest, ""),
    };
    // Sections the user added below the transcript are nobody's words.
    let (said, added) = said.split_at(HEADING.find(said).map_or(said.len(), |m| m.start()));
    let own = notes.match_indices("## ").filter(|(at, _)| *at == 0 || notes[..*at].ends_with('\n')).find_map(|(at, _)| {
        let (heading, after) = notes[at + 3..].split_once('\n').unwrap_or((&notes[at + 3..], ""));
        one_of(MY_NOTES, heading.trim()).then_some((&notes[..at], after))
    });
    // Without own notes under a heading of their own: a text with headings is the written summary, one without was typed.
    let (summary, mine) = own.unwrap_or(if notes.lines().any(|l| l.starts_with('#')) { (notes, "") } else { ("", notes) });

    let mut lines: Vec<Line> = Vec::new();
    let turns: Vec<_> = TURN.captures_iter(said).collect();
    for (i, c) in turns.iter().enumerate() {
        let until = turns.get(i + 1).map_or(said.len(), |next| next.get(0).unwrap().start());
        let words = said[c.get(0)?.end()..until].split_whitespace().collect::<Vec<_>>().join(" ");
        let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        let at = n(2) * 3600.0 + n(3) * 60.0 + n(4);
        // A colon or an asterisk in a name would break the note's lines.
        let who = plain(&c[1]).replace([':', '*', '[', ']'], "");
        let speaker = match who.as_str() {
            who if one_of(YOU, who) => Speaker::Me,
            who if one_of(THEM, who) => Speaker::Others,
            _ => Speaker::Named(who),
        };
        lines.push(Line { start: at, end: at, speaker, text: plain(&words) });
    }

    let title = plain(title.trim());
    let meeting = Meeting {
        title: if title.is_empty() { stem.clone() } else { title },
        app: None,
        call_start: start,
        start,
        end,
        model: "Yogurt".into(),
        audio: ["me", "them"].iter().filter_map(|side| recording(path, &stem, side)).collect(),
        recovered: false,
        pauses: Vec::new(),
        remark: String::new(),
    };
    let mut out = note::new_note(&meeting, &lines);
    if lines.is_empty() {
        // Only notes were kept: no transcript, not one in which nobody spoke.
        out.truncate(out.rfind("\n## ").map_or(out.len(), |at| at + 1));
    }
    out = note::with_invited(&out, &people);
    out = note::apply_my_notes(&out, mine);
    if !summary.trim().is_empty() {
        // A "## " in it would end the section early.
        out = note::apply_summary(&out, &HEADING.replace_all(summary.trim(), "### "), "Yogurt", end, None);
    }
    if !added.trim().is_empty() {
        out = format!("{}\n\n{}\n", out.trim_end(), added.trim());
    }
    // What else stands in the frontmatter stays, the user's own lines and tags too.
    let (mut kept, mut keep) = (String::new(), false);
    for line in note::frontmatter(text).lines().filter(|l| *l != "---") {
        if let Some((key, _)) = line.split_once(':').filter(|_| !line.starts_with([' ', '\t', '-', '#'])) {
            keep = key != "attendees" && note::front_value(&out, key).is_none();
        }
        if keep {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    let tags: String = note::front_list(text, "tags").iter().filter(|tag| *tag != "meeting").map(|tag| format!("  - {}\n", note::yaml(tag))).collect();
    Some(out.replacen("\ntags:\n", &format!("\n{kept}tags:\n{tags}"), 1))
}

fn plain(text: &str) -> String {
    ESCAPED.replace_all(text, "$1").trim().to_string()
}

/// The recording copied along: "<note> - me.m4a" beside the note.
fn recording(note: &Path, stem: &str, side: &str) -> Option<PathBuf> {
    ["m4a", "ogg", "opus", "wav", "flac", "webm"].iter().map(|ext| note.with_file_name(format!("{stem} - {side}.{ext}"))).find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "---\nyogurt-id: m1\ndate: 2026-03-07T09:05\nend: 2026-03-07T10:20\nattendees:\n  - Ada Lovelace\n  - Lin\nattendee-emails: []\nfolders:\n  - Client work\nproject: Atlas\n---\n\n\
        # Roadmap \\[draft\\]\n\nMarch 7, 2026 at 9:05 AM · Recorded with [Yogurt](https://yogurt.so)\n\nWith: Ada Lovelace, Lin\n\n\
        ## Decisions\n\n- Ship it\n\n## My notes\n\ncall the bank\n\n## Transcript\n\n**You** (0:00)\n\nHello there.\n\n**Ada Lovelace** (1:05)\n\nHi\\! We ship 1\\. April.\n\n**Them** (1:02:03)\n\nBye.\n";

    #[test]
    fn a_yogurt_file_reads_like_a_note_of_ours() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("2026-03-07 0905 Roadmap.md");
        std::fs::write(&path, FILE.replace('\n', "\r\n")).unwrap();
        std::fs::write(dir.path().join("2026-03-07 0905 Roadmap - them.m4a"), b"").unwrap();
        let text = note::read(&path).unwrap();
        assert!(text.contains("title: \"Roadmap [draft]\"") && text.contains("# Roadmap [draft]\n"), "{text}");
        assert_eq!(note::summary_text(&text).as_deref(), Some("### Decisions\n\n- Ship it"));
        assert!(note::has_my_notes(&text) && text.contains("- call the bank"));
        for turn in ["**[00:00:00] Me:** Hello there.", "**[00:01:05] Ada Lovelace:** Hi! We ship 1. April.", "**[01:02:03] Participants:** Bye."] {
            assert!(text.contains(turn), "{turn} in {text}");
        }
        assert_eq!(note::front_list(&text, "invited"), ["Ada Lovelace", "Lin"]);
        assert_eq!(note::front_list(&text, "folders"), ["Client work"]);
        assert_eq!((note::front_value(&text, "yogurt-id").as_deref(), note::front_value(&text, "project").as_deref()), (Some("m1"), Some("Atlas")));
        assert_eq!(note::front_list(&text, "audio").len(), 1);
        assert!(!text.contains("Recorded with [Yogurt]") && !text.contains("With: Ada"));

        // Reading changes nothing in the file; changing something writes it as a note of ours, once.
        assert!(!note::update(&path, |t| t.to_string()).unwrap());
        assert!(std::fs::read_to_string(&path).unwrap().contains("**You** (0:00)"));
        assert!(note::update(&path, |t| note::rename_speaker(t, "Participants", "Lin")).unwrap());
        let changed = std::fs::read_to_string(&path).unwrap();
        assert!(changed.contains("**[01:02:03] Lin:** Bye.") && changed.contains("yogurt-id: m1"));
        assert_eq!(note::read(&path).unwrap(), changed);
    }

    #[test]
    fn what_the_user_added_to_a_yogurt_file_stays() {
        let file = FILE.replace("project: Atlas\n", "project: Atlas\ntags:\n  - work\n").replace("Lin\n\n## Decisions", "Lin\n\nRead this first.\n\n## Decisions")
            + "\n## To do\n\n- [ ] Call Lin\n- [x] Pay\n";
        let text = as_note(Path::new("x.md"), &file).unwrap();
        assert!(text.contains("**[01:02:03] Participants:** Bye.\n") && text.ends_with("\n\n## To do\n\n- [ ] Call Lin\n- [x] Pay\n"), "{text}");
        assert!(note::front_list(&text, "tags").contains(&"work".to_string()) && text.contains("Read this first."), "{text}");
        let above = FILE.replace("March 7, 2026", "Mine, above.\n\nMarch 7, 2026");
        assert!(as_note(Path::new("x.md"), &above).unwrap().contains("Mine, above."));
    }

    #[test]
    fn typed_notes_without_a_transcript_stay_the_users() {
        let file = "---\nyogurt-id: m2\ndate: 2026-03-07T09:05\nattendees: []\n---\n\n# Call\n\n7. März 2026 um 09:05\n\njust mine\n";
        let text = as_note(Path::new("x.md"), file).unwrap();
        assert!(note::has_my_notes(&text) && !note::has_summary(&text) && !text.contains("## Trans"), "{text}");
        assert_eq!(as_note(Path::new("x.md"), &text), None);
        assert_eq!(as_note(Path::new("x.md"), "---\ndate: 2026-03-07T09:05\n---\n# Another tool\n"), None);
    }
}
