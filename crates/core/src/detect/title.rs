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
        r"(?i)^(?:Meeting join|Meeting|Meeting now|Join meeting|Pre-join|Calling|Microsoft Teams|Teams|Teams classic|Chat|Calendar|Activity|Calls|Files|Apps|Home|Communities|Notifications|Search|More|Zoom|Zoom Meeting|Zoom Workplace|Webex|Webex Meetings|Google Meet|Meet|Besprechung beitreten|Besprechung|Jetzt besprechen|An Besprechung teilnehmen|Anruf|Anrufe|Kalender|Aktivität|Dateien|Start|Benachrichtigungen|Suchen|Mehr|Teams \(klassisch\))$",
    )
});

/// The meeting name in a meeting app's caption, `None` when it shows none. Teams captions are pipe-separated,
/// most specific first, and gain a stage prefix while joining ("Meeting join | Weekly sync | Microsoft Teams"),
/// so the title is the first part that is not boilerplate, not simply the first part.
pub fn clean(caption: &str) -> Option<String> {
    caption
        .split('|')
        .map(|part| UNREAD.replace(part.trim(), "").trim().to_string()) // "(3) Weekly sync": unread count
        .find(|name| !name.is_empty() && !BOILERPLATE.is_match(name))
}

/// A browser caption without the browser's name, Edge's profile and "and 2 more pages".
pub fn strip_browser_suffix(caption: &str) -> String {
    let page = BROWSER_SUFFIX.replace(caption, "");
    MORE_PAGES.replace(&page, "").trim().to_string()
}

/// "Weekly sync | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft Edge" becomes "Weekly sync";
/// Google Meet's "Meet - abc-defg-hij" becomes "abc-defg-hij".
pub fn clean_browser(caption: &str) -> Option<String> {
    let page = strip_browser_suffix(caption);
    clean(MEET_PREFIX.replace(&page, "").trim())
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
            (" | ", None),
            ("", None),
        ] {
            assert_eq!(clean(caption).as_deref(), title, "{caption}");
        }
    }

    #[test]
    fn browser_captions_lose_the_browser_and_keep_the_meeting() {
        for (caption, title) in [
            ("Weekly sync | Microsoft Teams - Google Chrome", Some("Weekly sync")),
            ("(2) Kundentermin Müller | Microsoft Teams und 2 weitere Seiten - Persönlich - Microsoft\u{200b} Edge", Some("Kundentermin Müller")),
            ("Meet - abc-defg-hij - Google Chrome", Some("abc-defg-hij")),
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
