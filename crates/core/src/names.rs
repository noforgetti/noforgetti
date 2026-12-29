//! Names in a note that Noforgetti guesses: the title of a call (from the app's window, or from its
//! summary when the window only named the app) and the names of numbered speakers, which a summary
//! model suggests and the user takes or dismisses.

use crate::i18n::t;
use crate::note::{frontmatter, newline};
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

// ---- Titles ---------------------------------------------------------------------------------------

/// The apps whose name alone is no title ("Zoom", "3CX-Anruf"). Same names as the call detection's list.
const APPS: &[&str] = &[
    "microsoft teams", "teams", "google meet", "meet", "zoom", "webex", "goto", "3cx", "phone link", "whatsapp", "slack", "ringcentral",
    "dialpad", "aircall", "swyxit!", "nfon cloudya", "cloudya", "cisco jabber", "jabber", "zoiper", "microsip", "linphone", "signal",
    "telegram", "discord", "online",
];
const SUFFIXES: &[&str] = &["", " meeting", "-meeting", " call", "-call", " anruf", "-anruf", " besprechung", "-besprechung", " gespräch", "-gespräch"];
const GENERIC: &[&str] = &[
    "call", "anruf", "meeting", "besprechung", "gespräch", "online meeting", "online-meeting", "teams meeting", "teams-besprechung",
    "microsoft teams meeting", "besprechung in microsoft teams", "untitled", "unbenannt",
];

/// True for titles that only name the app or say "call" ("Teams Meeting", "3CX-Anruf", "Zoom"): they say
/// nothing in the history, so a title from the summary may replace them. A real name is never replaced.
pub fn is_generic_title(title: &str) -> bool {
    let t = title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    t.is_empty() || GENERIC.contains(&t.as_str()) || APPS.iter().any(|app| SUFFIXES.iter().any(|s| t == format!("{app}{s}")))
}

/// The title when no window names the call: "Teams meeting"/"Teams-Gespräch", "3CX call"/"3CX-Anruf" for
/// phone and chat apps, "Call"/"Anruf" without an app. Pass "Online" for a call in a browser.
pub fn fallback_title(app: Option<&str>, phone: bool) -> String {
    match app {
        None => t("Call", "Anruf").into(),
        Some(app) if phone => t(&format!("{app} call"), &format!("{app}-Anruf")).into(),
        Some(app) => t(&format!("{app} meeting"), &format!("{app}-Gespräch")).into(),
    }
}

/// The call's name from a window caption of the app or browser, or none when the caption only names the
/// app or one of its pages. "Weekly sync | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft
/// Edge" gives "Weekly sync". Teams puts the most specific part first but adds a stage while joining
/// ("Meeting join | Weekly sync | Microsoft Teams"), so the title is the first part that is not boilerplate.
pub fn title_from_window(caption: &str) -> Option<String> {
    // Edge adds the profile name ("- Persönlich - Microsoft Edge"); other browsers only their own name.
    static BROWSER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(\s+[-–—]\s+[^-–—]+)?\s+[-–—]\s+Microsoft\W*Edge\s*$|\s+[-–—]\s+(Google Chrome|Mozilla Firefox|Firefox|Brave|Opera|Vivaldi|Arc|Safari)\s*$").unwrap()
    });
    static MORE_PAGES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+(and|und)\s+\d+\s+(more|weitere)\s+(pages?|seiten?|tabs?)\s*$").unwrap());
    static MEET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^Meet\s*[-–—]\s*").unwrap());
    static UNREAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\(\d+\)\s*").unwrap());
    static BOILERPLATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:Meeting join|Meeting|Meeting now|Join meeting|Pre-join|Calling|Microsoft Teams|Teams|Teams classic|Chat|Calendar|Activity|Calls|Files|Apps|Home|Communities|Notifications|Search|More|Zoom|Zoom Meeting|Zoom Workplace|Webex|Webex Meetings|Google Meet|Meet|Besprechung beitreten|Besprechung|Jetzt besprechen|An Besprechung teilnehmen|Anruf|Anrufe|Kalender|Aktivität|Dateien|Start|Benachrichtigungen|Suchen|Mehr|Teams \(klassisch\))$").unwrap()
    });

    let page = BROWSER.replace(caption, "");
    let page = MORE_PAGES.replace(page.trim(), "");
    let page = MEET.replace(page.trim(), "");
    page.split('|')
        .map(|part| UNREAD.replace(part.trim(), "").trim().to_string())
        .find(|name| !name.is_empty() && !BOILERPLATE.is_match(name))
}

/// A model's answer as a title, or none when it is no title: empty, a sentence, a list, or generic.
pub fn title_from_answer(answer: &str) -> Option<String> {
    static PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:#+\s*|(?:title|titel)\s*:\s*)").unwrap());
    const WRAP: &[char] = &['"', '\'', '„', '“', '”', '«', '»', '*', '`'];
    let line = answer.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    // Quotes and a full stop in either order: „Budget 2027“. or „Budget 2027.“
    let line = PREFIX.replace(line, "");
    let line = line.trim().trim_matches(WRAP).trim_end_matches(['.', ':']).trim_matches(WRAP).trim();
    let title = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = title.split(' ').count();
    (!title.is_empty() && title.chars().count() <= 80 && words <= 10 && !is_generic_title(&title)).then_some(title)
}

// ---- Suggested speaker names ----------------------------------------------------------------------

const KEY: &str = "suggested-names";

static SPEAKER_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\*\*\[\d{1,2}:\d{2}:\d{2}\] (.+?):\*\*").unwrap());
// The labels speaker separation writes, in both languages.
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:Participant|Teilnehmer) \d+$").unwrap());
static STORED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)^suggested-names: "([^"\r\n]*)"\r?\n?"#).unwrap());

/// The numbered speakers ("Teilnehmer 2") in the order they first speak.
pub fn unnamed_speakers(text: &str) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for c in SPEAKER_LINE.captures_iter(text) {
        if NUMBERED.is_match(&c[1]) && !labels.iter().any(|l| l == &c[1]) {
            labels.push(c[1].to_string());
        }
    }
    labels
}

/// Label to name from a model's answer (a JSON object, possibly with words around it). Kept are only
/// labels that were asked about, names somebody really said in the call (anything else is the model's
/// guess), and names given to one label only (one name for two voices means it mixed them up).
pub fn parse_suggested_names(answer: &str, labels: &[String], transcript: &str) -> BTreeMap<String, String> {
    let (Some(from), Some(to)) = (answer.find('{'), answer.rfind('}')) else { return BTreeMap::new() };
    let Some(serde_json::Value::Object(object)) = answer.get(from..=to).and_then(|json| serde_json::from_str(json).ok()) else {
        return BTreeMap::new();
    };
    let found: BTreeMap<String, String> = object
        .into_iter()
        .filter(|(label, _)| labels.contains(label))
        .filter_map(|(label, value)| Some((label, person_name(value.as_str()?)?)))
        .filter(|(_, name)| said(transcript, name))
        .collect();
    found
        .iter()
        .filter(|(_, name)| found.values().filter(|other| other.to_lowercase() == name.to_lowercase()).count() == 1)
        .map(|(label, name)| (label.clone(), name.clone()))
        .collect()
}

/// Whether `name` occurs in `text` as a whole word, ignoring case.
fn said(text: &str, name: &str) -> bool {
    let pattern = Regex::new(&format!("(?i){}", regex::escape(name))).unwrap();
    pattern.find_iter(text).any(|m| {
        !text[..m.start()].chars().next_back().is_some_and(char::is_alphabetic) && !text[m.end()..].chars().next().is_some_and(char::is_alphabetic)
    })
}

/// The suggestions stored in the note, for speakers that still have their numbered label, or the plain
/// "Teilnehmer" of a call with one voice on the other side (named from the call's window).
pub fn suggested_names(text: &str) -> Vec<(String, String)> {
    let Some(stored) = STORED.captures(frontmatter(text)) else { return Vec::new() };
    let speaking: Vec<String> = SPEAKER_LINE.captures_iter(text).map(|c| c[1].to_string()).collect();
    let unnamed = |label: &str| NUMBERED.is_match(label) || OTHERS.contains(&label);
    stored[1]
        .split('|')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(label, name)| unnamed(label) && speaking.iter().any(|s| s == label) && person_name(name).is_some())
        // Somebody in the note is called that already: taking it would make two people one.
        .filter(|(_, name)| !speaking.iter().any(|s| s.to_lowercase() == name.to_lowercase()))
        .map(|(label, name)| (label.to_string(), name.to_string()))
        .collect()
}

/// The note with these suggestions stored in its frontmatter (`suggested-names: "Teilnehmer 1=Mia"`);
/// none removes the line. A note without frontmatter stays as it is.
pub fn store_suggested_names(text: &str, names: &[(String, String)]) -> String {
    let front = frontmatter(text);
    if front.is_empty() {
        return text.to_string();
    }
    let nl = newline(text);
    let mut block = STORED.replace(front, "").into_owned();
    if !names.is_empty() {
        let pairs: Vec<String> = names.iter().map(|(label, name)| format!("{label}={name}")).collect();
        let close = block.rfind("---").unwrap_or(block.len());
        block.insert_str(close, &format!("{KEY}: \"{}\"{nl}", pairs.join("|")));
    }
    block + &text[front.len()..]
}

/// The other side of a call when its voices were not told apart, in both languages.
const OTHERS: &[&str] = &["Participants", "Teilnehmer"];

/// The note with one more suggestion; a label that already has one keeps it.
pub fn add_suggested_name(text: &str, label: &str, name: &str) -> String {
    let mut all = suggested_names(text);
    if all.iter().any(|(l, _)| l == label) {
        return text.to_string();
    }
    all.push((label.to_string(), name.to_string()));
    store_suggested_names(text, &all)
}

/// The name of the person on the other side when the call's window is named after them, as a Teams or
/// WhatsApp call with one person is: "Mia Schulz" yes, "Weekly sync", "Teams-Gespräch" or "Projekt Nord" no.
/// Only a suggestion: the user takes or dismisses it.
pub fn caller_name(title: &str) -> Option<String> {
    const MEETING_WORDS: &[&str] = &[
        "weekly", "daily", "sync", "standup", "stand-up", "meeting", "call", "review", "planning", "planung", "besprechung", "termin",
        "jour", "fixe", "workshop", "kickoff", "kick-off", "update", "status", "runde", "abstimmung", "projekt", "project", "demo",
        "interview", "gespräch", "anruf", "telefonat", "konferenz", "conference", "webinar", "schulung", "training", "onboarding",
        "retro", "sprint", "board", "vorstand", "sitzung", "session", "check-in", "einführung", "angebot", "quote", "offer",
        "vorstellung", "präsentation", "presentation", "produkt", "product", "launch", "vortrag", "seminar", "vorlesung", "kurs", "course", "lecture",
        "event", "infos", "info", "feedback", "strategie", "strategy", "budget", "design", "release", "roadmap", "intro", "introduction", "kennenlernen",
        "übergabe", "handover", "abnahme", "quartal", "quarterly", "monthly", "townhall", "all-hands", "marketing", "kunden", "customer", "team",
    ];
    if is_generic_title(title) {
        return None;
    }
    // A call with a colleague can be named after the person and their company: "Mia Schulz - Contoso GmbH". Only a
    // company is cut off; "Live-Demo Dashboard - Pia Dorn" is a meeting named after its guest, not a caller.
    const LEGAL_FORMS: &[&str] = &["gmbh", "ag", "kg", "se", "ug", "gbr", "inc", "inc.", "ltd", "ltd.", "llc", "plc", "corp", "corp."];
    let person = match title.split_once(" - ") {
        Some((who, company)) if company.split_whitespace().any(|w| LEGAL_FORMS.contains(&w.to_lowercase().as_str())) => who,
        _ => title,
    };
    let name = person_name(person)?;
    let words: Vec<&str> = name.split(' ').collect();
    let looks_like_a_person = words.iter().all(|w| w.chars().next().is_some_and(char::is_uppercase))
        && !words.iter().any(|w| MEETING_WORDS.contains(&w.to_lowercase().as_str()));
    looks_like_a_person.then_some(name)
}

/// A person's name as calendars and call windows write it, the way a note does: "Müller, Anna (Vertrieb)" is Anna Müller
/// (Vertrieb), and what would break the note's lines is gone.
pub fn tidy_name(raw: &str) -> String {
    let plain: String = raw.replace('[', "(").replace(']', ")").chars().map(|c| if c.is_control() || matches!(c, ':' | '*' | '#' | '|' | '"') { ' ' } else { c }).collect();
    let name = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((last, first)) = name.split_once(", ") else { return name };
    const TITLES: &[&str] = &["dr", "prof", "dipl", "ing", "mag", "mr", "mrs", "ms", "herr", "frau"];
    const PARTICLES: &[&str] = &["von", "van", "vom", "zu", "zum", "zur", "der", "den", "dem", "de", "del", "della", "di", "da", "das", "do", "dos", "du", "la", "le", "el", "al", "bin", "ben", "ten", "ter", "af", "av", "st", "san", "mc", "o"];
    let is = |list: &[&str], word: &str| word.split(['.', '-']).filter(|w| !w.is_empty()).all(|w| list.contains(&w.to_lowercase().as_str()));
    let words: Vec<&str> = last.split(' ').collect();
    let (titles, last) = words.split_at(words.iter().take_while(|w| is(TITLES, w)).count());
    // "von der Heide, Anna" and "De Luca, Marco" too, but "Anna Müller, Contoso GmbH" is a name and a company.
    if last.iter().filter(|w| !is(PARTICLES, w)).count() > 1 && !last[0].starts_with(char::is_lowercase) || last.is_empty() {
        return words.join(" ");
    }
    let (first, more) = first.split_at(first.find(['(', ',']).unwrap_or(first.len()));
    [&titles.join(" "), first.trim(), &last.join(" "), more.trim_start_matches(',').trim()].iter().filter(|part| !part.is_empty()).map(|part| part.to_string()).collect::<Vec<_>>().join(" ")
}

/// The note without the suggestion for `label` (taken or dismissed).
pub fn drop_suggested_name(text: &str, label: &str) -> String {
    let rest: Vec<(String, String)> = suggested_names(text).into_iter().filter(|(l, _)| l != label).collect();
    store_suggested_names(text, &rest)
}

/// A first name or a full name: letters, at most three words, capitalised, and none of the words a
/// model writes when it has no name or names a company or role instead ("Firma Lindner", "IT").
fn person_name(value: &str) -> Option<String> {
    static SHAPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{L}[\p{L}\p{M}'’.\-]*(?: \p{L}[\p{L}\p{M}'’.\-]*){0,2}$").unwrap());
    const NOT_NAMES: &[&str] = &[
        "unknown", "unbekannt", "none", "null", "keiner", "niemand", "nobody", "me", "ich", "you", "du", "speaker", "sprecher", "participant",
        "participants", "teilnehmer", "teilnehmerin", "host", "moderator", "hallo", "hello", "hi", "hey", "servus", "moin", "danke", "thanks",
        "ja", "nein", "yes", "no", "okay", "ok", "alle", "everyone",
    ];
    const NOT_PEOPLE: &[&str] = &[
        "firma", "company", "team", "abteilung", "department", "gmbh", "ag", "kg", "inc", "ltd", "llc", "kunde", "kundin", "customer",
        "client", "vertrieb", "sales", "support", "service", "marketing", "einkauf", "buchhaltung", "accounting", "lager", "office", "büro",
        "chef", "chefin", "boss", "manager", "leitung", "geschäftsführung", "kollege", "kollegin", "colleague", "admin", "technik",
    ];
    let name = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_end_matches('.');
    let ok = (2..=40).contains(&name.chars().count())
        && SHAPE.is_match(name)
        && !NOT_NAMES.contains(&name.to_lowercase().as_str())
        && !NUMBERED.is_match(name)
        && name.chars().next().is_some_and(char::is_uppercase)
        && !name.split(' ').any(|w| NOT_PEOPLE.contains(&w.to_lowercase().as_str()) || (w.chars().count() > 1 && !w.chars().any(char::is_lowercase)));
    ok.then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_named_after_a_person_suggests_the_other_side() {
        for person in ["Mia Schulz", "Jonas", "Dr. Eva Brandt", "Ana-Lena Kühn"] {
            assert_eq!(caller_name(person).as_deref(), Some(person), "{person}");
        }
        assert_eq!(caller_name("Mia Schulz - Contoso GmbH").as_deref(), Some("Mia Schulz"));
        assert_eq!(caller_name("Projekt - Phase 2"), None);
        assert_eq!(caller_name("Live-Demo Dashboard - Pia Dorn"), None);
        for not_a_person in ["Weekly sync", "Weekly Sync", "Teams-Gespräch", "Projekt Nord", "Jour Fixe", "Zoom Meeting", "Angebot Praxis Lindner", "Vertrieb", "1:1 mit Mia", "IT", ""] {
            assert_eq!(caller_name(not_a_person), None, "{not_a_person}");
        }
        for (raw, name) in [("Müller, Anna", "Anna Müller"), ("Müller, Anna (Vertrieb)", "Anna Müller (Vertrieb)"), ("von der Heide, Eva", "Eva von der Heide"), ("Anna Müller, Contoso GmbH", "Anna Müller"), ("Dr. Schmidt, Eva", "Dr. Eva Schmidt"), ("Prof. Dr.-Ing. Schmidt, Eva (TU)", "Prof. Dr.-Ing. Eva Schmidt (TU)"), ("De Luca, Marco", "Marco De Luca"), ("Van den Berg, Lena", "Lena Van den Berg"), ("Dr. Anna Müller, Contoso", "Dr. Anna Müller"), ("Dr., Eva", "Dr."), ("Anna \"Anni\" Müller", "Anna Anni Müller"), ("Mia [Extern]: *", "Mia (Extern)")] {
            assert_eq!(tidy_name(raw), name);
        }
        let note = "---\ntitle: \"Mia Schulz\"\nsource: noforgetti\n---\n# Mia Schulz\n\n**[00:00:01] Ich:** Hallo.\n**[00:00:02] Teilnehmer:** Hallo zurück.\n";
        let with = add_suggested_name(note, "Teilnehmer", "Mia Schulz");
        assert_eq!(suggested_names(&with), [("Teilnehmer".to_string(), "Mia Schulz".to_string())]);
        assert_eq!(add_suggested_name(&with, "Teilnehmer", "Eva"), with, "a label keeps its first suggestion");
        assert_eq!(drop_suggested_name(&with, "Teilnehmer"), note);
        assert!(suggested_names(&with.replace("] Ich:", "] Mia Schulz:")).is_empty(), "she is in the note already");
    }

    #[test]
    fn only_titles_that_name_the_app_are_generic() {
        for generic in ["Teams Meeting", "3CX-Anruf", "3CX call", "3CX", "Zoom-Meeting", "Microsoft Teams", "Online-Meeting", "Anruf", "Teams-Gespräch", ""] {
            assert!(is_generic_title(generic), "{generic}");
        }
        for real in ["Ticket Update", "Weekly Infrastruktur", "1:1 mit Mia"] {
            assert!(!is_generic_title(real), "{real}");
        }
        let _german = crate::i18n::test_language(true);
        assert_eq!(fallback_title(Some("Zoom"), false), "Zoom-Gespräch");
        assert_eq!(fallback_title(Some("3CX"), true), "3CX-Anruf");
        assert!(is_generic_title(&fallback_title(Some("Online"), false)));
    }

    #[test]
    fn titles_come_from_window_captions_without_the_boilerplate() {
        assert_eq!(title_from_window("Weekly sync | Microsoft Teams").as_deref(), Some("Weekly sync"));
        assert_eq!(title_from_window("Meeting join | (3) Weekly sync | Microsoft Teams").as_deref(), Some("Weekly sync"));
        assert_eq!(
            title_from_window("Weekly sync | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft​ Edge").as_deref(),
            Some("Weekly sync")
        );
        assert_eq!(title_from_window("Meet – Planung Q3 - Google Chrome").as_deref(), Some("Planung Q3"));
        assert_eq!(title_from_window("Zoom Meeting"), None);
        assert_eq!(title_from_window("Chat | Microsoft Teams"), None);
    }

    #[test]
    fn a_models_answer_becomes_a_title_only_when_it_is_one() {
        assert_eq!(title_from_answer("Titel: „Netzlaufwerke Kunde Lindner“.").as_deref(), Some("Netzlaufwerke Kunde Lindner"));
        assert_eq!(title_from_answer("# Server-Umzug ins neue Rechenzentrum\n\nMehr dazu …").as_deref(), Some("Server-Umzug ins neue Rechenzentrum"));
        assert_eq!(title_from_answer("**Budget 2027**").as_deref(), Some("Budget 2027"));
        assert_eq!(title_from_answer("In diesem Meeting ging es um sehr viele verschiedene Themen, vor allem aber um den Umzug."), None);
        assert_eq!(title_from_answer("Teams Meeting"), None);
        assert_eq!(title_from_answer(""), None);
    }

    const NOTE: &str = "---\ntype: meeting\ntitle: \"Weekly\"\nsource: noforgetti\n---\n\n# Weekly\n\n## Transkript\n\n\
        **[00:00:01] Teilnehmer 1:** Hallo zusammen, hier ist Mia aus dem Vertrieb.\n\n\
        **[00:00:04] Ich:** Hallo Mia. Jonas, bist du auch da?\n\n\
        **[00:00:06] Teilnehmer 2:** Ja, bin da.\n\n\
        **[00:00:09] Teilnehmer 1:** Dann fangen wir an.\n";

    fn both() -> Vec<String> {
        vec!["Teilnehmer 1".into(), "Teilnehmer 2".into()]
    }

    #[test]
    fn names_are_suggested_only_when_somebody_said_them() {
        assert_eq!(unnamed_speakers(NOTE), both());
        let names = parse_suggested_names("Klar: {\"Teilnehmer 1\": \"Mia\", \"Teilnehmer 2\": \"Jonas\"}", &both(), NOTE);
        assert_eq!(names["Teilnehmer 1"], "Mia");
        assert_eq!(names["Teilnehmer 2"], "Jonas");

        for doubtful in [
            "{\"Teilnehmer 1\": \"Sabine\"}",                       // never said: a guess
            "{\"Teilnehmer 3\": \"Mia\"}",                          // no such speaker
            "{\"Teilnehmer 1\": \"Mia\", \"Teilnehmer 2\": \"Mia\"}", // one name for two voices
            "{\"Teilnehmer 1\": \"unbekannt\"}",
            "{\"Teilnehmer 1\": \"Mia aus dem Vertrieb hier\"}",     // a sentence
            "{\"Teilnehmer 1\": \"Vertrieb\"}",                     // a department
            "Ich bin mir nicht sicher.",
            "{\"Teilnehmer 1\": ",
        ] {
            assert!(parse_suggested_names(doubtful, &both(), NOTE).is_empty(), "{doubtful}");
        }
        let with_it = format!("{NOTE}**[00:00:12] Teilnehmer 1:** für die IT dabei.\n");
        assert!(parse_suggested_names("{\"Teilnehmer 1\": \"IT\"}", &both(), &with_it).is_empty());
    }

    #[test]
    fn suggestions_wait_in_the_note_until_taken_or_dismissed() {
        let pairs = [("Teilnehmer 1".to_string(), "Mia".to_string()), ("Teilnehmer 2".to_string(), "Jonas".to_string())];
        let stored = store_suggested_names(NOTE, &pairs);
        assert!(stored.contains("source: noforgetti\nsuggested-names: \"Teilnehmer 1=Mia|Teilnehmer 2=Jonas\"\n---\n"));
        assert_eq!(suggested_names(&stored), pairs);
        assert_eq!(store_suggested_names(&stored, &[]), NOTE);

        let dismissed = drop_suggested_name(&stored, "Teilnehmer 1");
        assert_eq!(suggested_names(&dismissed), pairs[1..]);
        assert_eq!(drop_suggested_name(&dismissed, "Teilnehmer 2"), NOTE);

        // Renaming the speaker settles the suggestion too.
        let renamed = crate::note::rename_speaker(&stored, "Teilnehmer 1", "Mia Berger");
        assert_eq!(suggested_names(&renamed), pairs[1..]);
        assert!(renamed.contains("**[00:00:01] Mia Berger:**"));

        let crlf = NOTE.replace('\n', "\r\n");
        let stored = store_suggested_names(&crlf, &pairs[1..]);
        assert!(stored.contains("source: noforgetti\r\nsuggested-names: \"Teilnehmer 2=Jonas\"\r\n---\r\n"));
        assert_eq!(drop_suggested_name(&stored, "Teilnehmer 2"), crlf);

        let plain = &NOTE[NOTE.find("# Weekly").unwrap()..];
        assert_eq!(store_suggested_names(plain, &pairs), plain);
    }
}
