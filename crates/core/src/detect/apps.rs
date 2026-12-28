//! The apps whose calls Noforgetti recognises. Every app is on unless its id is in
//! `config.recording.disabled_apps` (the switches under Settings → Recording, also a rule for the IT).

use crate::i18n::t;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, PartialEq, Eq)]
pub struct App {
    /// Stable id, stored in `disabled_apps` and named in the admin guide ("Teams", "3CX").
    pub id: &'static str,
    /// Full name for the settings ("Microsoft Teams").
    pub name: &'static str,
    /// Name in running text and on the card ("Gespräch erkannt · Teams").
    pub short: &'static str,
    /// The mark in front of a history row ("T", "Z", "M", "3CX").
    pub badge: &'static str,
    pub group: Group,
    /// Windows process names (exe without ".exe"), compared ignoring case. A Store app's package family name
    /// contains one of them ("MSTeams_8wekyb3d8bbwe"), which is how its microphone marker is traced back.
    pub windows: &'static [&'static str],
    /// macOS bundle ids. One also stands for everything under it: "us.zoom" for "us.zoom.xos".
    pub macos: &'static [&'static str],
    /// A browser window title that shows one of its calls (regex, ignoring case); `None` without a web version.
    pub browser_title: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Meetings,
    /// Phone systems and messengers: their window shows the app, not the call, so the title is "3CX call".
    Phone,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Meetings => t("Meeting apps", "Videokonferenzen"),
            Group::Phone => t("Phone and chat", "Telefonie und Chat"),
        }
    }
}

const fn meeting(id: &'static str, name: &'static str, short: &'static str, badge: &'static str, windows: &'static [&'static str], macos: &'static [&'static str], browser_title: Option<&'static str>) -> App {
    App { id, name, short, badge, group: Group::Meetings, windows, macos, browser_title }
}

const fn phone(id: &'static str, name: &'static str, short: &'static str, badge: &'static str, windows: &'static [&'static str], macos: &'static [&'static str], browser_title: Option<&'static str>) -> App {
    App { id, name, short, badge, group: Group::Phone, windows, macos, browser_title }
}

/// In the order of the settings page: meeting apps, then business phone systems, then messengers.
pub static APPS: &[App] = &[
    // Teams on a virtual desktop leaves sound and picture to a helper on the computer one sits at (the last three).
    meeting("Teams", "Microsoft Teams", "Teams", "T", &["ms-teams", "Teams", "Teams1", "MsTeamsVdi", "HdxTeams", "HdxRtcEngine"], &["com.microsoft.teams2", "com.microsoft.teams"], Some("Microsoft Teams")),
    meeting("GoogleMeet", "Google Meet", "Google Meet", "M", &[], &[], Some(r"^Meet\s*[-–—]|Google Meet")),
    meeting("Zoom", "Zoom", "Zoom", "Z", &["Zoom"], &["us.zoom"], Some(r"\bZoom\b")),
    meeting("Webex", "Webex", "Webex", "W", &["CiscoCollabHost", "webexmta", "atmgr"], &["Cisco-Systems.Spark", "com.cisco.webex", "com.cisco.webexmeetingsapp", "com.webex.meetingmanager"], Some(r"\bWebex\b")),
    meeting("GoTo", "GoTo", "GoTo", "G", &["GoTo"], &[], None),
    meeting("Jitsi", "Jitsi Meet", "Jitsi", "JM", &[], &[], Some(r"\bJitsi Meet\b")),
    // Only as the name at the end: "whereby" is also an English word.
    meeting("Whereby", "Whereby", "Whereby", "WB", &[], &[], Some(r"(^|\|\s*)Whereby$")),
    meeting("SkypeBusiness", "Skype for Business", "Skype for Business", "SB", &["lync"], &["com.microsoft.SkypeForBusiness"], None),
    // On the Mac nobody can see which page it is, only that a page is in a call.
    meeting("Browser", "Google Meet, Jitsi, Whereby …", "Browser", "B", &[], &[], None),
    phone("FaceTime", "FaceTime", "FaceTime", "FT", &[], &["com.apple.FaceTime", "com.apple.avconferenced"], None),
    phone("3CX", "3CX", "3CX", "3CX", &["3CXSoftphone", "3CXDMCC.3CX"], &[], Some(r"\b3CX\b")),
    phone("PhoneLink", "Phone Link", "Phone Link", "PL", &["PhoneExperienceHost", "Microsoft.YourPhone"], &[], None),
    phone("WhatsApp", "WhatsApp", "WhatsApp", "WA", &["WhatsApp.Root", "WhatsApp"], &["net.whatsapp.WhatsApp"], Some(r"\bWhatsApp\b")),
    phone("Slack", "Slack", "Slack", "S", &["slack"], &["com.tinyspeck.slackmacgap"], None),
    phone("RingCentral", "RingCentral", "RingCentral", "RC", &["RingCentral"], &["com.ringcentral.glip"], None),
    phone("Dialpad", "Dialpad", "Dialpad", "D", &["Dialpad"], &["com.electron.dialpad"], None),
    phone("Aircall", "Aircall", "Aircall", "A", &["AircallWorkspace"], &["io.aircall.phone"], None),
    phone("Swyx", "SwyxIt!", "SwyxIt!", "SW", &["SwyxIt!"], &[], None),
    phone("Cloudya", "NFON Cloudya", "Cloudya", "C", &["Cloudya"], &[], None),
    phone("Jabber", "Cisco Jabber", "Jabber", "J", &["CiscoJabber"], &["com.cisco.Jabber"], None),
    phone("Zoiper", "Zoiper", "Zoiper", "ZP", &["Zoiper5", "Zoiper"], &[], None),
    phone("MicroSIP", "MicroSIP", "MicroSIP", "MS", &["MicroSIP"], &[], None),
    phone("Linphone", "Linphone", "Linphone", "L", &["Linphone"], &["com.belledonnecommunications.linphone", "com.linphone.linphone"], None),
    phone("Signal", "Signal", "Signal", "SG", &["Signal"], &["org.whispersystems.signal-desktop"], None),
    phone("Telegram", "Telegram", "Telegram", "TG", &["Telegram"], &["ru.keepcoder.Telegram", "org.telegram.desktop", "com.tdesktop.Telegram"], None),
    phone("Discord", "Discord", "Discord", "DC", &["Discord"], &["com.hnc.Discord"], None),
];

/// Browsers whose microphone use counts only together with a meeting window title (Windows process names,
/// then macOS bundle ids).
pub static BROWSERS: &[&str] = &[
    "msedge", "chrome", "firefox", "brave", "opera", "vivaldi", "arc",
    "com.microsoft.edgemac", "com.google.Chrome", "org.mozilla.firefox", "com.brave.Browser", "com.operasoftware.Opera",
    "com.vivaldi.Vivaldi", "company.thebrowser.Browser", "company.thebrowser.dia", "com.apple.Safari", "com.kagi.kagimacOS",
    "app.zen-browser.zen", "com.duckduckgo.macos.browser", "ai.perplexity.comet", "com.openai.atlas",
];

/// A call in a browser whose page nobody can see (macOS).
pub fn in_browser() -> &'static App {
    by_id("Browser").expect("in the catalogue")
}

/// The apps that exist on this system, for the settings and for lists people read.
pub fn here() -> impl Iterator<Item = &'static App> {
    APPS.iter().filter(|app| if cfg!(windows) { !app.windows.is_empty() || app.browser_title.is_some() } else { !app.macos.is_empty() || app.id == "Browser" })
}

/// Whether a bundle id is `id` or something under it.
fn is_under(id: &str, bundle: &str) -> bool {
    bundle.get(..id.len()).is_some_and(|start| start.eq_ignore_ascii_case(id)) && matches!(bundle.as_bytes().get(id.len()), None | Some(b'.'))
}

/// A macOS bundle id as the catalogue writes it: that of the browser for one of its helpers.
pub fn app_id(bundle: &str) -> String {
    BROWSERS.iter().filter(|b| b.contains('.')).find(|b| is_under(b, bundle)).map_or_else(|| bundle.to_string(), |b| b.to_string())
}

impl App {
    /// Whether a window of the app ever carries the call's name. Only Teams, Webex and Google Meet do. Zoom and GoTo show
    /// themselves ("Zoom Meeting 40-Minutes", "Zoom Workplace – Licensed account"), phone and chat apps the chat that
    /// happens to be open: taking either would give the note a wrong name, and "Zoom meeting" is better than that.
    pub fn names_calls(&self) -> bool {
        matches!(self.id, "Teams" | "Webex" | "GoogleMeet")
    }

    /// Whether people also record voice messages in it, which use the microphone as a call does.
    pub fn has_voice_messages(&self) -> bool {
        matches!(self.id, "WhatsApp" | "Slack" | "Signal" | "Telegram" | "Discord")
    }

    pub fn is_on(&self, disabled_apps: &[String]) -> bool {
        !disabled_apps.iter().any(|id| id.eq_ignore_ascii_case(self.id))
    }
}

pub fn by_id(id: &str) -> Option<&'static App> {
    APPS.iter().find(|app| app.id.eq_ignore_ascii_case(id))
}

/// The app a running process belongs to: a Windows process name ("ms-teams") or a macOS bundle id.
pub fn for_process(name: &str) -> Option<&'static App> {
    APPS.iter().find(|app| app.windows.iter().any(|p| p.eq_ignore_ascii_case(name)) || app.macos.iter().any(|id| is_under(id, name)))
}

/// The app a Windows package family name belongs to ("MSTeams_8wekyb3d8bbwe", "3CXDMCC.3CX_bhm4yemhnd70e").
pub fn for_package(family: &str) -> Option<&'static App> {
    let family = family.to_ascii_lowercase();
    APPS.iter().find(|app| app.windows.iter().any(|p| family.contains(&p.to_ascii_lowercase())))
}

pub fn is_browser(name: &str) -> bool {
    BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(name))
}

/// The apps whose call a browser page title (without the browser's own suffix) may show, in catalogue order.
pub fn for_browser_title(page: &str) -> impl Iterator<Item = &'static App> + '_ {
    static PATTERNS: LazyLock<Vec<(&'static App, Regex)>> = LazyLock::new(|| {
        APPS.iter()
            .filter_map(|app| Some((app, Regex::new(&format!("(?i){}", app.browser_title?)).expect("app title pattern"))))
            .collect()
    });
    PATTERNS.iter().filter(move |(_, pattern)| pattern.is_match(page)).map(|(app, _)| *app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processes_are_traced_to_their_app_by_exact_name() {
        for (process, id) in [
            ("ms-teams", Some("Teams")),
            ("Teams", Some("Teams")),
            ("MsTeamsVdi", Some("Teams")),
            ("zoom", Some("Zoom")),
            ("CiscoCollabHost", Some("Webex")),
            ("atmgr", Some("Webex")),
            ("3CXSoftphone", Some("3CX")),
            ("PhoneExperienceHost", Some("PhoneLink")),
            ("WhatsApp.Root", Some("WhatsApp")),
            ("slack", Some("Slack")),
            ("SwyxIt!", Some("Swyx")),
            ("microsip", Some("MicroSIP")),
            ("us.zoom.xos", Some("Zoom")),
            ("us.zoom.CptHost", Some("Zoom")),
            ("us.zoomed", None),
            ("com.microsoft.teams2.modulehost", Some("Teams")),
            ("com.apple.avconferenced", Some("FaceTime")),
            ("ZoomIt", None),
            ("msedge", None),
            ("noforgetti", None),
        ] {
            assert_eq!(for_process(process).map(|a| a.id), id, "{process}");
        }
    }

    #[test]
    fn a_browser_answers_for_its_helpers() {
        assert_eq!(app_id("com.google.Chrome.helper"), "com.google.Chrome");
        assert_eq!(app_id("com.google.Chrome.canary"), "com.google.Chrome");
        assert_eq!(app_id("com.google.ChromeRemoteDesktop"), "com.google.ChromeRemoteDesktop");
        assert_eq!(app_id("us.zoom.xos"), "us.zoom.xos");
    }

    #[test]
    fn store_packages_are_traced_to_their_app() {
        for (family, id) in [
            ("MSTeams_8wekyb3d8bbwe", Some("Teams")),
            ("3CXDMCC.3CX_bhm4yemhnd70e", Some("3CX")),
            ("Microsoft.YourPhone_8wekyb3d8bbwe", Some("PhoneLink")),
            ("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", Some("WhatsApp")),
            ("91750D7E.Slack_8she8kybcnzg4", Some("Slack")),
            ("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", None),
            ("Microsoft.WindowsCamera_8wekyb3d8bbwe", None),
        ] {
            assert_eq!(for_package(family).map(|a| a.id), id, "{family}");
        }
    }

    #[test]
    fn browser_pages_count_only_with_a_meeting_title() {
        for (page, id) in [
            ("Weekly sync | Microsoft Teams", Some("Teams")),
            ("Meet - abc-defg-hij", Some("GoogleMeet")),
            ("Meet – Weekly sync", Some("GoogleMeet")),
            ("Zoom", Some("Zoom")),
            ("Webex", Some("Webex")),
            ("WhatsApp", Some("WhatsApp")),
            ("Projekt Alpha | Jitsi Meet", Some("Jitsi")),
            ("Mia's room | Whereby", Some("Whereby")),
            ("A process whereby teams decide - Wikipedia", None),
            ("Gmail - Inbox", None),
            ("Meeting notes for Monday - Google Docs", None),
            ("Zoomed photos", None),
        ] {
            assert_eq!(for_browser_title(page).next().map(|a| a.id), id, "{page}");
        }
    }

    #[test]
    fn every_app_has_its_own_id_and_badge_and_a_way_to_be_found() {
        let mut ids: Vec<_> = APPS.iter().map(|a| a.id.to_ascii_lowercase()).collect();
        let mut badges: Vec<_> = APPS.iter().map(|a| a.badge).collect();
        ids.sort();
        ids.dedup();
        badges.sort();
        badges.dedup();
        assert_eq!(ids.len(), APPS.len());
        assert_eq!(badges.len(), APPS.len());
        assert!(APPS.iter().all(|a| !a.windows.is_empty() || !a.macos.is_empty() || a.browser_title.is_some() || a.id == "Browser"));
        assert_eq!(APPS.iter().filter(|a| a.group == Group::Meetings).count(), 9);
        let here: Vec<_> = here().map(|a| a.id).collect();
        assert_eq!(here.contains(&"FaceTime"), !cfg!(windows));
        assert_eq!(here.contains(&"PhoneLink"), cfg!(windows));
        assert_eq!(by_id("teams").map(|a| a.name), Some("Microsoft Teams"));
    }

    #[test]
    fn switched_off_apps_are_off_whatever_the_case() {
        let off = vec!["whatsapp".to_string()];
        assert!(!by_id("WhatsApp").unwrap().is_on(&off));
        assert!(by_id("Teams").unwrap().is_on(&off));
    }
}
