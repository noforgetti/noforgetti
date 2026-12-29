//! Every connection Noforgetti opens to another computer, one line each in `logs/connections.log`: when, which
//! server, which path (never the query, where some APIs carry the key) and how it ended. Anyone can compare it with
//! their firewall; Settings → Privacy shows the latest. Requests to this computer (Ollama, the built-in model) stay
//! out, they never leave it.

use crate::i18n::t;
use crate::paths;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Past this size the file moves to `connections.1.log` (replacing the one before) and starts again: a year of
/// daily update checks is a few hundred kilobytes.
const MAX_BYTES: u64 = 512 * 1024;
static WRITING: Mutex<()> = Mutex::new(());
/// The outcome of a request that Ollama passes on to its own cloud: how it ended there, only Ollama knows.
pub const THROUGH_OLLAMA: &str = "Ollama";

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Local time, "2026-12-19 14:35:02".
    pub at: String,
    pub method: String,
    pub host: String,
    pub path: String,
    /// The HTTP status, "error" (no answer) or "offline" (blocked by offline mode before connecting).
    pub outcome: String,
}

impl Entry {
    /// What the connection was for, from its address.
    pub fn purpose(&self) -> &'static str {
        purpose(&self.host, &self.path)
    }

    /// How it ended, for people: "Done", "Passed on" (to a download server), "Error 404", "Failed", "Blocked (offline mode)".
    pub fn result(&self) -> String {
        match self.outcome.as_str() {
            "offline" => t("Blocked (offline mode)", "Blockiert (Offline-Modus)").into(),
            "error" => t("Failed", "Fehlgeschlagen").into(),
            THROUGH_OLLAMA => t("Passed on by Ollama", "Von Ollama weitergeleitet").into(),
            s if s.starts_with('2') => t("Done", "Erledigt").into(),
            s if s.starts_with('3') => t("Passed on", "Weitergeleitet").into(),
            s => format!("{} {s}", t("Error", "Fehler")),
        }
    }
}

pub fn file() -> PathBuf {
    paths::logs_dir().join("connections.log")
}

/// Notes one connection. Tests write nowhere: they would fill the real log with their fake servers.
pub(crate) fn record(method: &str, host: &str, path: &str, outcome: &str) {
    if cfg!(test) {
        return;
    }
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let at = now.format(time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]:[second]")).unwrap_or_default();
    let line = format!("{at}\t{method}\t{host}\t{}\t{outcome}\n", super::loggable(path));
    if let Err(e) = append(&file(), &line) {
        log::warn!("connection log not written: {e}");
    }
}

fn append(file: &Path, line: &str) -> std::io::Result<()> {
    let _one_at_a_time = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if std::fs::metadata(file).is_ok_and(|m| m.len() > MAX_BYTES) {
        std::fs::rename(file, file.with_extension("1.log"))?;
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(file)?.write_all(line.as_bytes())
}

/// The last `n` connections, newest first.
pub fn recent(n: usize) -> Vec<Entry> {
    read(&file(), n)
}

fn read(file: &Path, n: usize) -> Vec<Entry> {
    let Ok(mut f) = std::fs::File::open(file) else { return Vec::new() };
    // Only the end: the settings page reads this whenever it draws, and a line is well under 400 bytes.
    let from = f.metadata().map(|m| m.len()).unwrap_or(0).saturating_sub(n as u64 * 400);
    let mut bytes = Vec::new();
    if f.seek(SeekFrom::Start(from)).and_then(|_| f.read_to_end(&mut bytes)).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let whole = if from == 0 { &text[..] } else { text.split_once('\n').map_or("", |(_, rest)| rest) };
    whole
        .lines()
        .rev()
        .filter_map(|line| {
            let mut f = line.split('\t');
            Some(Entry { at: f.next()?.into(), method: f.next()?.into(), host: f.next()?.into(), path: f.next()?.into(), outcome: f.next()?.into() })
        })
        .take(n)
        .collect()
}

/// The reason behind each address the app knows; anything else is an address the user entered themselves
/// (an own summary server, a feedback test).
pub fn purpose(host: &str, path: &str) -> &'static str {
    let host = host.to_ascii_lowercase();
    let on = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if path == crate::calendar::SHOWN {
        t("Look at your calendar", "In deinen Kalender sehen")
    } else if on("huggingface.co") || on("hf.co") {
        t("Download a speech or AI model", "Sprach- oder KI-Modell laden")
    } else if host == "github.com" && path.contains("/llama.cpp/") {
        t("Download the runtime of the AI model", "Laufzeit des KI-Modells laden")
    } else if host == "github.com" && path.contains("/sherpa-onnx/") {
        t("Download a speech model", "Sprachmodell laden")
    } else if host == "api.github.com" || (host == "github.com" && path.ends_with("latest.json")) {
        t("Check for updates", "Nach Updates suchen")
    } else if host == "github.com" {
        t("Download the update", "Update laden")
    } else if on("noforgetti.com") {
        t("Renew the licence", "Lizenz verlängern")
    } else if on("sentry.io") {
        t("Feedback or crash report", "Feedback oder Absturzbericht")
    } else if host == "auth.openai.com" {
        t("ChatGPT sign-in", "ChatGPT-Anmeldung")
    } else if host == "chatgpt.com" || host == "api.openai.com" {
        t("Summary through OpenAI", "Zusammenfassung über OpenAI")
    } else if ["api.anthropic.com", "openrouter.ai", "generativelanguage.googleapis.com", "api.mistral.ai", "api.groq.com", "api.deepseek.com", "api.x.ai"]
        .contains(&host.as_str())
    {
        t("Summary through the chosen provider", "Zusammenfassung über den gewählten Anbieter")
    } else if host == "ollama.com" {
        t("Summary in Ollama's cloud", "Zusammenfassung in der Cloud von Ollama")
    } else {
        t("An address you entered", "Eine Adresse, die du eingetragen hast")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_written_read_back_newest_first_and_rotated() {
        let dir = std::env::temp_dir().join(format!("nf-journal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("logs").join("connections.log");
        append(&log, "2026-12-19 10:00:00\tGET\thuggingface.co\t/model.onnx\t200\n").unwrap();
        append(&log, "2026-12-19 10:01:00\tPOST\tapi.openai.com\t/v1/responses\terror\n").unwrap();
        append(&log, "broken line\n").unwrap();
        let entries = read(&log, 5);
        assert_eq!(entries.len(), 2);
        assert_eq!((entries[0].host.as_str(), entries[0].result()), ("api.openai.com", "Failed".to_string()));
        assert_eq!((entries[1].purpose(), entries[1].result()), ("Download a speech or AI model", "Done".to_string()));
        assert_eq!(read(&log, 1).len(), 1);
        append(&log, &format!("2026-12-19 10:01:30\tPOST\tollama.com\t/api/chat\t{THROUGH_OLLAMA}\n")).unwrap();
        assert_eq!(read(&log, 1)[0].result(), "Passed on by Ollama");

        std::fs::write(&log, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&log, "2026-12-19 10:02:00\tGET\tgithub.com\t/x/latest.json\t404\n").unwrap();
        assert!(dir.join("logs").join("connections.1.log").exists());
        assert_eq!(read(&log, 5)[0].result(), "Error 404");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_known_address_has_its_reason() {
        let cases = [
            ("huggingface.co", "/csukuangfj/x/resolve/abc/model.onnx", "Download a speech or AI model"),
            ("github.com", "/ggml-org/llama.cpp/releases/download/b1/llama.zip", "Download the runtime of the AI model"),
            ("github.com", "/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/voices.tar.bz2", "Download a speech model"),
            ("github.com", "/noforgetti/noforgetti/releases/latest/download/latest.json", "Check for updates"),
            ("api.github.com", "/repos/noforgetti/noforgetti/releases", "Check for updates"),
            ("github.com", "/noforgetti/noforgetti/releases/download/v1.0.1/Noforgetti-1.0.1-x64.exe", "Download the update"),
            ("license.noforgetti.com", "/license/latest", "Renew the licence"),
            ("o1.ingest.de.sentry.io", "/api/1/envelope/", "Feedback or crash report"),
            ("auth.openai.com", "/oauth/token", "ChatGPT sign-in"),
            ("chatgpt.com", "/backend-api/codex/responses", "Summary through OpenAI"),
            ("api.anthropic.com", "/v1/messages", "Summary through the chosen provider"),
            ("ollama.com", "/api/chat", "Summary in Ollama's cloud"),
            ("llm.firma.local", "/v1/chat/completions", "An address you entered"),
            ("evilhuggingface.co", "/", "An address you entered"),
        ];
        for (host, path, reason) in cases {
            assert_eq!(purpose(host, path), reason, "{host}{path}");
        }
    }
}
