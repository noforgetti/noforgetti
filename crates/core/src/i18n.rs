//! German and English. Every user-facing text is written as `t("English", "Deutsch")` right where it is used,
//! so a missing translation is impossible and the two versions stay next to each other.

use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(test))]
static GERMAN: AtomicBool = AtomicBool::new(false);

// Tests run in parallel threads; a test that switches the language must not switch it under the others.
#[cfg(test)]
thread_local! {
    static GERMAN: AtomicBool = const { AtomicBool::new(false) };
}

#[cfg(not(test))]
fn store(german: bool) {
    GERMAN.store(german, Ordering::Relaxed);
}

#[cfg(test)]
fn store(german: bool) {
    GERMAN.with(|g| g.store(german, Ordering::Relaxed));
}

/// "auto" follows the system language (German for any `de-*` locale, English otherwise).
pub fn set_language(setting: &str) {
    let german = match setting {
        "de" => true,
        "en" => false,
        _ => system_is_german(),
    };
    store(german);
}

/// The languages the user set up in the system, the preferred one first, as two-letter codes ("de", "ja").
pub fn system_languages() -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for locale in sys_locale::get_locales() {
        let code = locale.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
        // Norwegian comes as Bokmål or Nynorsk; the speech models know it as "no".
        let code = if code == "nb" || code == "nn" { "no".to_string() } else { code };
        if !code.is_empty() && !codes.contains(&code) {
            codes.push(code);
        }
    }
    codes
}

pub fn system_is_german() -> bool {
    sys_locale::get_locale().is_some_and(|l| l.to_ascii_lowercase().starts_with("de"))
}

#[cfg(not(test))]
pub fn german() -> bool {
    GERMAN.load(Ordering::Relaxed)
}

#[cfg(test)]
pub fn german() -> bool {
    GERMAN.with(|g| g.load(Ordering::Relaxed))
}

/// The text in the current language.
pub fn t<'a>(en: &'a str, de: &'a str) -> &'a str {
    if german() { de } else { en }
}

/// Singular or plural with the number in front: `count(1, "call", "calls", "Gespräch", "Gespräche")` gives "1 call".
pub fn count(n: u64, one_en: &str, many_en: &str, one_de: &str, many_de: &str) -> String {
    let word = if n == 1 { t(one_en, one_de) } else { t(many_en, many_de) };
    format!("{} {word}", number(n))
}

/// 1600 -> "1.600" in German, "1,600" in English.
pub fn number(n: u64) -> String {
    let digits = n.to_string();
    let sep = if german() { '.' } else { ',' };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// A length like "24 min", "1 h", "1 h 12 min". Rounds to whole minutes first, so 1:59:40 is "2 h", never
/// "1 h 60 min"; under a minute it says "< 1 min".
pub fn duration(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "< 1 min".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// A running clock like "3:07" or "1:02:05".
pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Bytes as "670 MB" or "2,6 GB" (German decimal comma).
pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    let text = if mb < 1000.0 { format!("{} MB", mb.round() as u64) } else { format!("{:.1} GB", mb / 1000.0) };
    if german() { text.replace('.', ",") } else { text }
}

/// For tests that check texts: sets this test thread's language (each test thread has its own).
#[cfg(test)]
pub(crate) fn test_language(german: bool) -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    store(german);
    guard
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_never_show_sixty_minutes_or_zero_minutes() {
        assert_eq!(duration(24.0 * 60.0), "24 min");
        assert_eq!(duration(3600.0), "1 h");
        assert_eq!(duration(3600.0 + 12.0 * 60.0), "1 h 12 min");
        assert_eq!(duration(2.0 * 3600.0 - 20.0), "2 h");
        assert_eq!(duration(20.0), "< 1 min");
        assert_eq!(clock(187), "3:07");
        assert_eq!(clock(3725), "1:02:05");
    }

    #[test]
    fn counts_and_numbers_follow_the_language() {
        let lock = test_language(true);
        assert_eq!(count(1, "call", "calls", "Gespräch", "Gespräche"), "1 Gespräch");
        assert_eq!(count(6, "call", "calls", "Gespräch", "Gespräche"), "6 Gespräche");
        assert_eq!(number(1600), "1.600");
        assert_eq!(size(2_600_000_000), "2,6 GB");
        drop(lock);
        let _lock = test_language(false);
        assert_eq!(count(1, "call", "calls", "Gespräch", "Gespräche"), "1 call");
        assert_eq!(number(1600), "1,600");
        assert_eq!(size(670_000_000), "670 MB");
    }
}
