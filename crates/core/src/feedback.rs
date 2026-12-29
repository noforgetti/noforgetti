//! Feedback and crash reports to the project's Sentry (EU, Frankfurt), without the Sentry SDK: one envelope
//! per report over the app's own HTTP stack, so the system proxy and offline mode apply as everywhere else.
//! What goes along is fixed and shown before sending: version, system, architecture, speech model, app
//! language. Never recordings, transcripts, user or computer names. Ideas come here too, so nobody needs a
//! GitHub account; who wants a public vote opens the idea in GitHub Discussions instead.
//! Crash reports are sent only with the switch "Absturzberichte senden" (off by default), cleaned first.

use crate::config::Config;
use crate::i18n::t;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::sync::LazyLock;

/// A DSN is made to ship inside apps: it can only submit to the project, never read from it. The project
/// stores no IP addresses and has a rate limit. `NOFORGETTI_FEEDBACK_DSN` overrides it (tests).
const PROJECT_DSN: &str = "https://3e48cabccf844d0768cd05387337885b@o4512560368779264.ingest.de.sentry.io/4512606191747152";
pub const REPOSITORY: &str = "https://github.com/noforgetti/noforgetti";

pub struct Fact {
    pub key: &'static str,
    pub label: &'static str,
    pub value: String,
}

/// What goes along with every report: facts about this installation, nothing personal.
pub fn facts(config: &Config) -> Vec<Fact> {
    vec![
        Fact { key: "version", label: "Noforgetti", value: env!("CARGO_PKG_VERSION").into() },
        Fact { key: "os", label: t("System", "System"), value: system_name() },
        Fact { key: "arch", label: t("Architecture", "Architektur"), value: arch() },
        Fact { key: "engine", label: t("Speech model", "Sprachmodell"), value: config.transcription.model.clone() },
        Fact { key: "language", label: t("App language", "App-Sprache"), value: t("English", "Deutsch").into() },
    ]
}

fn arch() -> String {
    if crate::arch::emulated() {
        return t("ARM64 (running the x64 build)", "ARM64 (läuft als x64-Version)").into();
    }
    match std::env::consts::ARCH {
        "x86_64" => "x64".into(),
        "aarch64" => "ARM64".into(),
        other => other.into(),
    }
}

/// "Windows 11 (build 26100)"; "macOS" elsewhere.
pub fn system_name() -> String {
    #[cfg(windows)]
    {
        let build: Option<u32> = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|b| b.parse().ok());
        match build {
            Some(b) => format!("Windows {} (build {b})", if b >= 22000 { 11 } else { 10 }),
            None => "Windows".into(),
        }
    }
    #[cfg(target_os = "macos")]
    {
        crate::mac::version().map_or_else(|| "macOS".into(), |(version, build)| format!("macOS {version} (build {build})"))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::env::consts::OS.into()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Problem,
    Idea,
    Praise,
}

/// Sentry drops a longer message without a word; the whole of it goes along as a file.
const LONGEST: usize = 4000;

/// Sends a problem, an idea or praise as Sentry user feedback, optionally with the cleaned last 300 log lines.
pub fn send_feedback(kind: Kind, message: &str, facts: &[Fact], with_log: bool) -> Result<()> {
    let kind = match kind {
        Kind::Problem => "problem",
        Kind::Idea => "idea",
        Kind::Praise => "praise",
    };
    let message = message.trim();
    let event = json!({
        "contexts": { "feedback": { "message": message.chars().take(LONGEST).collect::<String>() } },
        "tags": tags(facts, kind),
    });
    let mut files = Vec::new();
    if with_log {
        files.push(("log.txt", scrub(&log_tail(300))));
    }
    if message.chars().count() > LONGEST {
        files.push(("message.txt", message.to_string()));
    }
    deliver("feedback", event, facts, &files)?;
    log::info!("feedback sent ({kind}{})", if with_log { ", with log excerpt" } else { "" });
    Ok(())
}

/// A new idea in GitHub Discussions (category "Ideas"), filled in: its first line as the title, and all of it as the text if
/// there is more. False when it was too long for an address and only its beginning is in there.
pub fn idea_url(idea: &str) -> (String, bool) {
    const TITLE: usize = 200;
    const TEXT: usize = 1500;
    let (idea, start) = (idea.trim(), |text: &str, most: usize| text.chars().take(most).collect::<String>());
    let title = start(idea.lines().next().unwrap_or_default(), TITLE);
    let mut url = format!("{REPOSITORY}/discussions/new?category=ideas");
    if !title.is_empty() {
        url.push_str("&title=");
        url.push_str(&crate::http::percent_encode(&title));
    }
    if title != idea {
        url.push_str("&body=");
        url.push_str(&crate::http::percent_encode(&start(idea, TEXT)));
    }
    (url, idea.chars().count() <= TEXT)
}

// ---- Crash reports ------------------------------------------------------------------------------

/// A panic, already cleaned of names, titles and personal paths.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CrashReport {
    pub thread: String,
    pub message: String,
    pub location: String,
    pub stack: String,
    pub version: String,
    pub time: String,
}

fn pending_file() -> PathBuf {
    crate::paths::data_dir().join("error-report.json")
}

/// Keeps every panic (any thread) in one file, cleaned, then lets the previous hook run (it prints, and the
/// app's own hook logs). The next start sends it if the user agreed, otherwise deletes it.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let report = CrashReport {
            thread: std::thread::current().name().unwrap_or("unnamed").into(),
            message: scrub(&message),
            location: info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default(),
            stack: scrub_stack(&std::backtrace::Backtrace::force_capture().to_string()),
            version: env!("CARGO_PKG_VERSION").into(),
            time: crate::note::local_now().to_string(),
        };
        log::error!("panic in {}: {} at {}", report.thread, report.message, report.location);
        // A crash report is a nice-to-have: failing to keep one must never add a second error.
        if let Ok(json) = serde_json::to_vec(&report) {
            let _ = std::fs::write(pending_file(), json);
        }
        previous(info);
    }));
}

pub fn pending() -> Option<CrashReport> {
    serde_json::from_slice(&std::fs::read(pending_file()).ok()?).ok()
}

/// At start: sends a kept crash report when the switch is on (and offline mode off), otherwise drops it.
pub fn send_pending(config: &Config) {
    let Some(report) = pending() else { return };
    if config.privacy.crash_reports && !config.privacy.offline {
        if let Err(e) = send_crash(&report, &facts(config)) {
            log::warn!("crash report not sent, kept for the next start: {e:#}");
            return;
        }
        log::info!("crash report sent ({})", report.location);
    }
    let _ = std::fs::remove_file(pending_file());
}

fn send_crash(report: &CrashReport, facts: &[Fact]) -> Result<()> {
    let event = json!({
        "level": "fatal",
        "message": { "formatted": format!("{} at {}", report.message, report.location) },
        "contexts": { "error": { "thread": report.thread, "location": report.location, "stack": report.stack, "time": report.time } },
        "tags": tags(facts, "error"),
    });
    deliver("event", event, facts, &[("log.txt", scrub(&log_tail(300)))])
}

// ---- Sending -------------------------------------------------------------------------------------

fn tags(facts: &[Fact], kind: &str) -> serde_json::Value {
    let mut tags = serde_json::Map::new();
    tags.insert("kind".into(), kind.into());
    for f in facts {
        tags.insert(f.key.into(), f.value.clone().into());
    }
    tags.into()
}

struct Dsn {
    key: String,
    url: String,
    raw: String,
}

fn dsn() -> Result<Dsn> {
    let raw = std::env::var("NOFORGETTI_FEEDBACK_DSN").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| PROJECT_DSN.into());
    let rest = raw.strip_prefix("https://").or_else(|| raw.strip_prefix("http://")).context("bad DSN")?;
    let scheme = if raw.starts_with("https://") { "https" } else { "http" };
    let (key, host_project) = rest.split_once('@').context("bad DSN")?;
    let (host, project) = host_project.rsplit_once('/').context("bad DSN")?;
    Ok(Dsn { key: key.into(), url: format!("{scheme}://{host}/api/{project}/envelope/"), raw })
}

/// One envelope: header, the item, and files with it. Sentry answers 200 with the event id, which is
/// the receipt (offline or blocked, the error goes back to the UI instead of a false "thank you").
fn deliver(item_type: &str, mut event: serde_json::Value, facts: &[Fact], files: &[(&str, String)]) -> Result<()> {
    let dsn = dsn()?;
    check_limit(item_type)?;
    let id = event_id();
    let version = facts.iter().find(|f| f.key == "version").map_or("unknown", |f| f.value.as_str());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let extra = json!({
        "event_id": id,
        "timestamp": now,
        "platform": "native",
        "release": format!("noforgetti@{version}"),
        "environment": "production",
        // A fixed local address: without one, Sentry takes the sender's IP and stores the town it belongs to.
        "user": { "id": "anonymous", "ip_address": "127.0.0.1" },
        "contexts": { "os": { "name": system_name() } },
    });
    merge(&mut event, extra);
    let mut body = Vec::new();
    let line = |body: &mut Vec<u8>, v: serde_json::Value| {
        body.extend_from_slice(v.to_string().as_bytes());
        body.push(b'\n');
    };
    line(&mut body, json!({ "event_id": id, "dsn": dsn.raw }));
    let item = event.to_string();
    line(&mut body, json!({ "type": item_type, "length": item.len() }));
    body.extend_from_slice(item.as_bytes());
    body.push(b'\n');
    for (name, text) in files.iter().filter(|(_, text)| !text.is_empty()) {
        line(&mut body, json!({ "type": "attachment", "length": text.len(), "filename": name, "content_type": "text/plain" }));
        body.extend_from_slice(text.as_bytes());
        body.push(b'\n');
    }
    let auth = format!("Sentry sentry_version=7, sentry_key={}, sentry_client=noforgetti/{version}", dsn.key);
    let response = crate::http::post(&dsn.url, &[("Content-Type", "application/x-sentry-envelope"), ("X-Sentry-Auth", &auth)], &body);
    match response {
        Ok(r) if (200..300).contains(&r.status) => {
            record_sent(item_type);
            Ok(())
        }
        Ok(r) => bail!(t("The report could not be sent (error {}). Please try again later.", "Der Bericht konnte nicht gesendet werden (Fehler {}). Versuch es später noch einmal.").replace("{}", &r.status.to_string())),
        Err(e) if e.is::<crate::http::Offline>() => Err(e),
        Err(_) => bail!(t(
            "No connection to the feedback service. Check the internet connection and try again.",
            "Keine Verbindung zum Feedback-Dienst. Prüfe die Internetverbindung und versuche es noch einmal."
        )),
    }
}

// ---- Limits --------------------------------------------------------------------------------------
// The DSN is public, so the server has its own limit; this one keeps a stuck button, a crash loop or a
// modified client from sending more than a person ever would. Kept in a small file next to the settings.

/// (item type, window in seconds, most reports in that window)
const LIMITS: [(&str, u64, usize); 2] = [("feedback", 3600, 3), ("event", 86400, 3)];

fn sent_file() -> PathBuf {
    crate::paths::data_dir().join("reports-sent.txt")
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Lines of "<type> <unix seconds>".
fn sent_times(item_type: &str) -> Vec<u64> {
    let text = std::fs::read_to_string(sent_file()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once(' ')).filter(|(t, _)| *t == item_type).filter_map(|(_, n)| n.parse().ok()).collect()
}

fn over_limit(times: &[u64], now: u64, window: u64, max: usize) -> bool {
    times.iter().filter(|&&t| t + window > now).count() >= max
}

fn check_limit(item_type: &str) -> Result<()> {
    let Some(&(_, window, max)) = LIMITS.iter().find(|l| l.0 == item_type) else { return Ok(()) };
    if over_limit(&sent_times(item_type), now_secs(), window, max) {
        if item_type == "event" {
            bail!("crash report limit reached for today");
        }
        bail!(t(
            "You have sent a few reports in the last hour already. Please try again later.",
            "Du hast in der letzten Stunde schon einige Berichte gesendet. Versuch es später noch einmal."
        ));
    }
    Ok(())
}

/// Remembers a delivered report; entries older than a day are dropped so the file stays tiny.
fn record_sent(item_type: &str) {
    let now = now_secs();
    let text = std::fs::read_to_string(sent_file()).unwrap_or_default();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| l.split_once(' ').and_then(|(_, n)| n.parse::<u64>().ok()).is_some_and(|n| n + 86400 > now))
        .map(String::from)
        .collect();
    lines.push(format!("{item_type} {now}"));
    let _ = std::fs::write(sent_file(), lines.join("\n"));
}

fn merge(a: &mut serde_json::Value, b: serde_json::Value) {
    match (a, b) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            for (k, v) in b {
                merge(a.entry(k).or_insert(serde_json::Value::Null), v);
            }
        }
        (a, b) => {
            if a.is_null() {
                *a = b;
            }
        }
    }
}

/// 32 hex digits; the std hasher's random keys are random enough for an id.
fn event_id() -> String {
    use std::hash::{BuildHasher, RandomState};
    let a = RandomState::new().hash_one(std::time::SystemTime::now());
    let b = RandomState::new().hash_one(std::process::id());
    format!("{a:016x}{b:016x}")
}

fn log_tail(lines: usize) -> String {
    let text = std::fs::read_to_string(crate::logging::file()).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

// ---- Cleaning ------------------------------------------------------------------------------------

// Rust itself quotes the text it stumbled over in backticks, several lines of it and cut off at some point. The app's own
// messages put file names in typographic quotes.
static QUOTED: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r#"'[^'\r\n]{1,300}'|"[^"\r\n]{1,300}"|`[^`]{1,600}(?:`|$)|[“„‚«»‘][^\r\n]{1,300}?[”“’»«]"#).unwrap());
// A path and everything behind it, up to the ": " in front of what went wrong: names have spaces, apostrophes and dots in
// them, and nothing tells where one ends. A line may lose a word too many that way, but never keeps a name. The colon after
// an extension counts first, for a name can have one, too. Of our own source files the name and the line stay.
static PATH: LazyLock<regex::Regex> = LazyLock::new(|| {
    const ROOT: &str = r"(%USERPROFILE%|~|\b[A-Za-z]:|\\|/(?:Volumes|Users|home|private|mnt|media|tmp|var|srv|opt|Library|Applications))[\\/]";
    regex::Regex::new(&format!(r"(?mR){ROOT}(?:[^\r\n]*?([\w-]+\.rs(?::\d+)*)\b|[^\r\n]*?(\.[A-Za-z][A-Za-z0-9]{{0,5}})(: |$)|[^\r\n]*?(: |$))")).unwrap()
});
static EMAIL: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"[\p{L}\p{N}._%+-]+@[\p{L}\p{N}.-]+\.\p{L}{2,}").unwrap());

/// Removes what could identify a person from a message or log: the profile folder, user and computer name,
/// email addresses, anything in quotes (Noforgetti logs titles that way) and file names in paths.
pub fn scrub(text: &str) -> String {
    let text = profile(text);
    let text = QUOTED.replace_all(&text, "'…'");
    names(&paths(&text))
}

/// Stack traces keep function names and source files (needed to fix the bug); only personal parts go.
pub fn scrub_stack(text: &str) -> String {
    names(&paths(&profile(text)))
}

fn profile(text: &str) -> String {
    match dirs::home_dir().map(|h| h.to_string_lossy().to_string()).filter(|h| h.len() > 3) {
        Some(home) => replace_ci(text, &home, "%USERPROFILE%"),
        None => text.to_string(),
    }
}

fn paths(text: &str) -> String {
    PATH.replace_all(text, |c: &regex::Captures| {
        let part = |i: usize| c.get(i).map_or("", |m| m.as_str());
        match (part(2), part(3)) {
            ("", "") => format!("{}/…{}", part(1), part(5)),
            ("", extension) => format!("{}/…/…{extension}{}", part(1), part(4)),
            (source, _) => format!("{}/…/{source}", part(1)),
        }
    })
    .into_owned()
}

fn names(text: &str) -> String {
    let mut text = text.to_string();
    for (name, placeholder) in [(whoami("USERNAME", "USER"), "<user>"), (computer(), "<pc>")] {
        if let Some(name) = name.filter(|n| n.len() > 2) {
            text = replace_ci(&text, &name, placeholder);
        }
    }
    EMAIL.replace_all(&text, "<email>").into_owned()
}

fn whoami(windows: &str, unix: &str) -> Option<String> {
    std::env::var(windows).or_else(|_| std::env::var(unix)).ok()
}

/// What the computer is called: "Mias-MacBook-Pro" carries a name.
fn computer() -> Option<String> {
    #[cfg(unix)]
    {
        let mut name = [0u8; 256];
        // SAFETY: the buffer is as long as said, and its last byte stays zero.
        if unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len() - 1) } == 0 {
            let name = std::ffi::CStr::from_bytes_until_nul(&name).ok()?.to_string_lossy();
            return Some(name.split('.').next().unwrap_or_default().to_string());
        }
    }
    whoami("COMPUTERNAME", "HOSTNAME")
}

fn replace_ci(text: &str, what: &str, with: &str) -> String {
    let pattern = regex::Regex::new(&format!("(?i){}", regex::escape(what))).unwrap();
    pattern.replace_all(text, regex::NoExpand(with)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_removes_personal_parts() {
        let home = dirs::home_dir().unwrap().to_string_lossy().to_string();
        let text = format!("saved '{home}\\Documents\\Noforgetti\\Gespräch mit Mia.md' for mia@example.com at C:\\Kunden\\Müller\\Angebot 2026.docx, done");
        let out = scrub(&text);
        assert!(!out.contains("Mia"), "{out}");
        assert!(!out.contains("Müller"), "{out}");
        assert!(out.contains("<email>"), "{out}");
        assert!(out.contains("at C:/…"), "{out}");
        let out = scrub(r"open \\nas\Kunden\Gespräch mit Mia.md failed");
        assert!(!out.contains("Mia") && !out.contains("nas") && out.starts_with("open "), "{out}");
        let out = scrub("create /Volumes/Kanzlei-NAS/Meetings/2026-12-28 1400 Mia Schulz.md: No such file");
        assert!(!out.contains("Mia") && !out.contains("Kanzlei") && out.ends_with(".md: No such file"), "{out}");
        for name in ["Release 2.0 Mia Schulz.md", "v1.5 Mia Schulz.docx", "Nr. 12 Mia Schulz.wav"] {
            let out = scrub(&format!("write /Volumes/Daten/notes/2026-12-28 1400 {name}: denied"));
            assert!(!out.contains("Schulz") && out.ends_with(": denied"), "{out}");
        }
        // Names have apostrophes, dots, commas and spaces in them, and so have folders.
        for path in [
            "/Volumes/Daten/2026-12-28 1400 Mia Schulz's Zoom Meeting.md",
            "/Volumes/Daten/2026-12-28 1400 Kündigung O'Brien Schulz.md",
            "/Volumes/Daten/2026-12-28 1400 Angebot acme.de Frau Schulz.md",
            "/Volumes/Daten/2026-12-28 1400 Dr.Mia Schulz, Teil 2.md",
            "/Volumes/Daten/Ben : Mia Schulz.m4a",
            "/Volumes/Kanzlei Schulz & Partner/Protokolle",
            r"\\nas\Mandanten\Fall Schulz\Notizen",
            r"D:\Praxis Dr Schulz\Notizen",
            "/tmp/Mia Schulz.wav",
        ] {
            let out = scrub(&format!("create {path}: Permission denied (os error 13)"));
            assert!(!out.contains("Schulz") && !out.contains("Mia") && out.ends_with(": Permission denied (os error 13)"), "{out}");
            for end in ["\n", "\r\n"] {
                let out = scrub(&format!("wrote {path}{end}next line"));
                assert!(!out.contains("Schulz") && out.ends_with(&format!("{end}next line")), "{out}");
            }
        }
        for said in ["„Mia Schulz.m4a“ ist leer.", "“Mia Schulz.m4a” is empty.", "mail jörg.schulz@firma.de, info@schulz-müller.de"] {
            let out = scrub(said).to_lowercase();
            assert!(!out.contains("schulz") && !out.contains("jörg"), "{out}");
        }
        let out = scrub("byte index 7 is not a char boundary; it is inside 'ü' (bytes 6..8) of `Herr Müller\nkündigt morgen`");
        assert!(!out.contains("Herr") && !out.contains("morgen"), "{out}");
        let stack = scrub_stack(&format!("at {home}\\dev\\crates\\core\\src\\note.rs:12"));
        assert!(stack.contains("note.rs:12") && !stack.contains(&home), "{stack}");
        let stack = scrub_stack("  12: noforgetti::note::write\n      at /Volumes/mia/dev/crates/core/src/note.rs:12:5\n  13: next");
        assert!(stack.contains("note.rs:12:5\n  13: next") && !stack.contains("mia"), "{stack}");
    }

    #[test]
    fn dsn_gives_the_envelope_url() {
        let d = dsn().unwrap();
        assert_eq!(d.url, "https://o4512560368779264.ingest.de.sentry.io/api/4512606191747152/envelope/");
        assert_eq!(d.key.len(), 32);
        assert_eq!(event_id().len(), 32);
    }

    /// Sends one real praise to the project (run by hand: `cargo test -p noforgetti-core live_feedback -- --ignored`).
    #[test]
    #[ignore]
    fn live_feedback() {
        let config = Config::default();
        send_feedback(Kind::Praise, "Test, bitte ignorieren.", &facts(&config), true).unwrap();
        let report = CrashReport { thread: "test".into(), message: "test crash, please ignore".into(), location: "feedback.rs:1".into(), stack: String::new(), version: env!("CARGO_PKG_VERSION").into(), time: String::new() };
        send_crash(&report, &facts(&config)).unwrap();
    }

    #[test]
    fn report_limits_count_inside_the_window_only() {
        let now = 100_000;
        assert!(!over_limit(&[now - 10, now - 20], now, 3600, 3));
        assert!(over_limit(&[now - 10, now - 20, now - 30], now, 3600, 3));
        assert!(!over_limit(&[now - 10, now - 20, now - 4000], now, 3600, 3)); // the old one no longer counts
        assert!(!over_limit(&[], now, 3600, 3));
    }

    #[test]
    fn an_idea_goes_to_github_whole() {
        let base = format!("{REPOSITORY}/discussions/new?category=ideas");
        assert_eq!(idea_url(" Export nach Notion "), (format!("{base}&title=Export%20nach%20Notion"), true));
        assert_eq!(idea_url(""), (base.clone(), true));
        assert_eq!(idea_url("Export\nund zwar so"), (format!("{base}&title=Export&body=Export%0Aund%20zwar%20so"), true));
        let (url, whole) = idea_url(&"ü".repeat(5000));
        assert!(!whole && url.len() < 12_000, "{}", url.len());
    }
}
