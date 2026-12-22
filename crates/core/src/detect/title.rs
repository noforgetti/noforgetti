//! The call's title, read from window captions: the meeting app's own window or the browser tab.

use super::apps::{App, Group};
use crate::i18n;
use regex::Regex;
use std::sync::LazyLock;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("title pattern")
}

// Edge adds the profile name ("- Persönlich - Microsoft Edge", sometimes with a zero-width space inside
// "Microsoft Edge"); other browsers only their own name.
static BROWSER_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)(\s+[-–—]\s+[^-–—]+)?\s+[-–—]\s+Microsoft\W*Edge\s*$|\s+[-–—]\s+(Google Chrome|Mozilla Firefox|Firefox|Brave|Opera|Vivaldi|Arc)\s*$")
});
static MORE_PAGES: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)\s+(and|und)\s+\d+\s+(more|weitere)\s+(pages?|Seiten?|tabs?)\s*$"));
static MEET_PREFIX: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)^Meet\s*[-–—]\s*"));
static UNREAD: LazyLock<Regex> = LazyLock::new(|| regex(r"^\(\d+\)\s*"));
// Shell tabs and join stages of the meeting apps, in English and German: never the meeting's name.
static BOILERPLATE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:Meeting join|Meeting|Meeting now|Join meeting|Pre-join|Calling|Microsoft Teams|Teams|Teams classic|Chat|Calendar|Activity|Calls|Files|Apps|Home|Communities|Notifications|Search|More|Zoom|Zoom Meeting|Zoom Workplace|Webex|Webex Meetings|Google Meet|Meet|Besprechung beitreten|Besprechung|Jetzt besprechen|An Besprechung teilnehmen|Anruf|Anrufe|Kalender|Aktivität|Dateien|Start|Benachrichtigungen|Suchen|Mehr|Teams \(klassisch\)|Meeting compact view|Sharing control bar|Pinned window|Microsoft Teams meeting|Webex Meeting|Cisco Webex Meetings|Cisco Webex|Personal Room|Persönlicher Raum|Waiting Room|Warteraum)$",
    )
});

// Google Meet's room code ("abc-defg-hij"): a name for the computer, not for a note.
static ROOM_CODE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)^[a-z]{3}-[a-z]{4}-[a-z]{3}$"));
// Teams names a call started from a chat after the person: "Meeting with Jonas Weber".
static MEETING_WITH: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)^(?:Meeting with|Call with|Besprechung mit|Anruf mit)\s+"));

// The sections of Teams' main window, the first part of its caption.
static SECTION: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)^(?:Chat|Activity|Calendar|Calls|Files|Apps|Home|Communities|Notifications|Search|More|Teams|Copilot|OneDrive|People|Aktivität|Kalender|Anrufe|Dateien|Start|Benachrichtigungen|Suchen|Mehr|Communitys|Personen)$")
});
static EMAIL: LazyLock<Regex> = LazyLock::new(|| regex(r"^[^\s@]+@[^\s@]+\.[^\s@]+$"));

/// A caption's parts without unread counts ("(3) Weekly sync") and without the signed-in account that Teams
/// puts before its name ("… | Contoso | mia@contoso.com | Microsoft Teams"): the organisation never names a call.
fn parts(caption: &str) -> Vec<String> {
    let mut parts: Vec<String> = caption.split('|').map(|part| UNREAD.replace(part.trim(), "").trim().to_string()).collect();
    if let Some(at) = parts.iter().position(|part| EMAIL.is_match(part)) {
        parts.drain(at.saturating_sub(1)..=at);
    }
    parts
}

/// Whether a caption is Teams' main window rather than the call's own: it starts with the section open there
/// ("Chat | Lunch crew | Contoso | mia@contoso.com | Microsoft Teams"). The chat it shows is not the call, and an
/// open group chat once named a call with one colleague.
pub fn is_main_window(caption: &str) -> bool {
    parts(caption).first().is_some_and(|first| SECTION.is_match(first))
}

/// The meeting name in a meeting app's caption, `None` when it shows none. Teams captions are pipe-separated,
/// most specific first, and gain a stage prefix while joining ("Meeting join | Weekly sync | Microsoft Teams"),
/// so the title is the first part that is not boilerplate, not simply the first part.
pub fn clean(caption: &str) -> Option<String> {
    let name = parts(caption).into_iter().find(|name| !name.is_empty() && !BOILERPLATE.is_match(name))?;
    Some(MEETING_WITH.replace(&name, "").into_owned())
}

/// A browser caption without the browser's name, Edge's profile and "and 2 more pages".
pub fn strip_browser_suffix(caption: &str) -> String {
    let page = BROWSER_SUFFIX.replace(caption, "");
    MORE_PAGES.replace(&page, "").trim().to_string()
}

/// "Weekly sync | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft Edge" becomes "Weekly sync";
/// Google Meet's "Meet - Weekly sync" too; a bare room code ("Meet - abc-defg-hij") names nothing. Teams in the browser
/// shows the open chat in the same place as the desktop app's main window, and that is not the call either.
pub fn clean_browser(caption: &str) -> Option<String> {
    let page = strip_browser_suffix(caption);
    if is_main_window(&page) {
        return None;
    }
    clean(MEET_PREFIX.replace(&page, "").trim()).filter(|name| !ROOM_CODE.is_match(name))
}

/// The title when no window names the call: "Teams meeting" / "Teams-Gespräch", "3CX call" / "3CX-Anruf".
pub fn stand_in(app: &App) -> String {
    let (en, de) = stand_in_texts(app);
    i18n::t(&en, &de).to_string()
}

fn stand_in_texts(app: &App) -> (String, String) {
    let (en, de) = if app.group == Group::Phone { ("call", "Anruf") } else { ("meeting", "Gespräch") };
    // German joins the words with hyphens throughout: "Google-Meet-Gespräch".
    (format!("{} {en}", app.short), format!("{}-{de}", app.short.replace(' ', "-")))
}

/// True for either language's stand-in, so tests do not depend on the language another test just set.
#[cfg(test)]
pub(crate) fn is_stand_in(app: &App, title: &str) -> bool {
    let (en, de) = stand_in_texts(app);
    title == en || title == de
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::apps::by_id;

    #[test]
    fn picks_the_first_part_that_is_not_boilerplate() {
        for (caption, title) in [
            ("Weekly sync | Microsoft Teams", Some("Weekly sync")),
            ("Meeting join | Weekly sync | Microsoft Teams", Some("Weekly sync")),
            ("Besprechung beitreten | Weekly Vertrieb | Microsoft Teams", Some("Weekly Vertrieb")),
            ("(3) Weekly sync | Microsoft Teams", Some("Weekly sync")),
            ("(3) Chat | Budget review | Microsoft Teams", Some("Budget review")),
            ("  Weekly sync  |Microsoft Teams", Some("Weekly sync")),
            ("(3) Chat | Microsoft Teams", None),
            ("Calendar | Microsoft Teams", None),
            ("Kalender | Microsoft Teams", None),
            ("Besprechung beitreten | Microsoft Teams", None),
            ("Aktivität | Microsoft Teams", None),
            ("Microsoft Teams", None),
            ("Zoom Workplace", None),
            ("Webex Meeting", None),
            ("Meeting with Jonas Weber | Microsoft Teams", Some("Jonas Weber")),
            ("Besprechung mit Mia Huber | Contoso | mia@contoso.com | Microsoft Teams", Some("Mia Huber")),
            (" | ", None),
            ("", None),
        ] {
            assert_eq!(clean(caption).as_deref(), title, "{caption}");
        }
    }

    #[test]
    fn tells_the_main_window_from_the_call() {
        for caption in [
            "Chat | Lunch crew | Contoso | mia@contoso.com | Microsoft Teams",
            "Kalender | Contoso | mia@contoso.com | Microsoft Teams",
            "(3) Chat | Budget review | Microsoft Teams",
            "Aktivität | Microsoft Teams",
        ] {
            assert!(is_main_window(caption), "{caption}");
        }
        for caption in ["Jonas Weber | Contoso | mia@contoso.com | Microsoft Teams", "Meeting join | Weekly sync | Microsoft Teams", "Weekly sync | Microsoft Teams", "Zoom Meeting"] {
            assert!(!is_main_window(caption), "{caption}");
        }
    }

    #[test]
    fn the_signed_in_account_never_names_the_call() {
        for (caption, title) in [
            ("Jonas Weber | Contoso | mia@contoso.com | Microsoft Teams", Some("Jonas Weber")),
            ("Meeting compact view | Weekly sync | Contoso | mia@contoso.com | Microsoft Teams", Some("Weekly sync")),
            ("Weekly sync | Contoso | mia@contoso.com | Microsoft Teams | Pinned window", Some("Weekly sync")),
            ("Contoso | mia@contoso.com | Microsoft Teams", None),
            ("Sharing control bar | Contoso | mia@contoso.com", None),
        ] {
            assert_eq!(clean(caption).as_deref(), title, "{caption}");
        }
    }

    #[test]
    fn browser_captions_lose_the_browser_and_keep_the_meeting() {
        for (caption, title) in [
            ("Weekly sync | Microsoft Teams - Google Chrome", Some("Weekly sync")),
            ("(2) Kundentermin Müller | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft\u{200b} Edge", Some("Kundentermin Müller")),
            ("Meet - abc-defg-hij - Google Chrome", None),
            ("Chat | Lunch crew | Microsoft Teams - Persönlich - Microsoft Edge", None),
            ("Jonas Weber | Microsoft Teams - Google Chrome", Some("Jonas Weber")),
            ("Meet – Projekt - Phase 2 - Google Chrome", Some("Projekt - Phase 2")),
            ("Weekly sync | Microsoft Teams and 3 more pages - Work - Microsoft Edge", Some("Weekly sync")),
            ("Zoom - Mozilla Firefox", None),
        ] {
            assert_eq!(clean_browser(caption).as_deref(), title, "{caption}");
        }
        assert_eq!(strip_browser_suffix("Meet – Weekly sync und 2 weitere Seiten - Persönlich - Microsoft\u{200b} Edge"), "Meet – Weekly sync");
    }

    #[test]
    fn every_app_has_a_readable_stand_in_title_without_meeting_in_german() {
        let texts = |id| stand_in_texts(by_id(id).unwrap());
        assert_eq!(texts("Teams"), ("Teams meeting".into(), "Teams-Gespräch".into()));
        assert_eq!(texts("GoogleMeet"), ("Google Meet meeting".into(), "Google-Meet-Gespräch".into()));
        assert_eq!(texts("3CX"), ("3CX call".into(), "3CX-Anruf".into()));
        assert_eq!(texts("PhoneLink"), ("Phone Link call".into(), "Phone-Link-Anruf".into()));
        assert!(crate::detect::apps::APPS.iter().all(|app| !stand_in_texts(app).1.contains("Meeting")));
    }
}
