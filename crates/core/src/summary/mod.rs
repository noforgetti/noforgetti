//! Summaries, "Fragen" (ask) and translation with the language model the user chose: the built-in model, Ollama, the
//! ChatGPT plan or an API key. One entry point, [`chat`], serves all three features, so each provider is set up in
//! one place. Nothing here switches the provider by itself: when the chosen one fails, the user gets the reason and
//! decides (a transcript must never go online because a local model broke).
//!
//! Every call runs on a worker thread and checks a cancel flag between streamed pieces.

pub mod api;
pub mod ask;
pub mod chatgpt;
pub mod evidence;
pub mod local;
mod note_text;
pub mod ollama;
pub mod secrets;
pub mod service;
mod steps;
pub mod templates;
mod titles;
pub mod translate;

use crate::config::Config;
use crate::http::Offline;
use crate::i18n::t;
use crate::paths;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

pub use titles::is_generic as is_generic_title;
pub use note_text::{NOTE_LOCK, extract_transcript, has_summary, has_transcript, put_summary, read_note, summary_section, summary_text, write_note};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The user pressed "Abbrechen". Not a failure: the UI shows nothing red for it.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(t("Cancelled.", "Abgebrochen."))
    }
}

impl std::error::Error for Cancelled {}

/// What a long job reports to the window: a status line ("Teil 2 von 3 …") and the text as it streams in.
pub struct Ctl<'a> {
    pub cancel: &'a AtomicBool,
    /// The last status line.
    doing: String,
    status: Box<dyn FnMut(&str) + 'a>,
    text: Box<dyn FnMut(&str) + 'a>,
}

impl<'a> Ctl<'a> {
    pub fn new(cancel: &'a AtomicBool) -> Self {
        Self { cancel, doing: String::new(), status: Box::new(|_| {}), text: Box::new(|_| {}) }
    }

    pub fn on_status(mut self, f: impl FnMut(&str) + 'a) -> Self {
        self.status = Box::new(f);
        self
    }

    /// Gets every piece of the answer as it arrives, for jobs whose answer is shown while it grows.
    pub fn on_text(mut self, f: impl FnMut(&str) + 'a) -> Self {
        self.text = Box::new(f);
        self
    }

    pub fn status(&mut self, s: &str) {
        self.doing = s.to_string();
        (self.status)(s);
    }

    pub fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) { Err(Cancelled.into()) } else { Ok(()) }
    }

    /// One request; with `stream` the pieces go to `on_text` as they arrive, else only the status line moves.
    pub(crate) fn chat(&mut self, config: &Config, system: &str, user: &str, stream: bool) -> Result<Answer> {
        let mut answer = self.talk(config, &[Message::system(system), Message::user(user)], ANSWER, stream)?;
        answer.text = said(&answer.text)?;
        Ok(answer)
    }

    /// The next answer in a conversation. More than one question only for a model on this computer: it remembers what it
    /// has read, while a provider would be sent, and paid for, the whole call again. The text is as the model wrote it, to
    /// go on from; [`said`] makes an answer of it. `most` is how many tokens it may take, on this computer: a small model that
    /// begins to repeat itself does not stop by itself, and wrote for eight minutes where a line was wanted.
    pub(crate) fn talk(&mut self, config: &Config, messages: &[Message], most: usize, stream: bool) -> Result<Answer> {
        self.check()?;
        let Ctl { cancel, doing, status, text } = self;
        chat(config, messages, most, cancel, &mut |stage| stage.show(doing, status), &mut |piece| {
            if stream {
                text(piece);
            }
        })
    }

    /// How the model would go on after `begun`, see [`local::next`]; `None` where only whole answers can be had.
    pub(crate) fn next(&mut self, config: &Config, messages: &[Message], begun: &str) -> Result<Option<Vec<(String, f32)>>> {
        self.check()?;
        if provider(config) != Provider::Local {
            return Ok(None);
        }
        let Ctl { cancel, doing, status, .. } = self;
        local::next(local::model(&config.summary.local_model), messages, begun, cancel, &mut |stage| stage.show(doing, status)).map(Some)
    }

    /// The rest of the line that `begun` ends with, see [`local::line`]. Only for a model that [`Ctl::next`] works with.
    pub(crate) fn line(&mut self, config: &Config, messages: &[Message], begun: &str) -> Result<String> {
        self.check()?;
        let Ctl { cancel, doing, status, .. } = self;
        local::line(local::model(&config.summary.local_model), messages, begun, cancel, &mut |stage| stage.show(doing, status))
    }
}

/// What a model on this computer is at until the first word of its answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// It hung or ended, and is started and asked once more.
    StartsAgain,
    /// Which share of the question it has read, 1 at the end. Without a graphics chip a long call takes minutes.
    Reads(f32),
}

impl Stage {
    /// Says so in the status line, behind or instead of what it is `doing`.
    fn show(self, doing: &str, status: &mut dyn FnMut(&str)) {
        match self {
            _ if doing.is_empty() => {}
            Stage::StartsAgain => status(t("Starting the model again …", "Startet das Modell neu …")),
            Stage::Reads(share) if share < 1.0 => status(&format!("{doing} {:.0} %", share * 100.0)),
            Stage::Reads(_) => status(doing),
        }
    }
}

/// The longest answer to a question that may have any answer, in tokens: twice the longest summary.
pub(crate) const ANSWER: usize = 4096;

/// What a model answered, without anything around it. Half an hour of a call must not be missing from its summary without a
/// word, so nothing at all is an error.
pub(crate) fn said(answer: &str) -> Result<String> {
    let text = note_text::bare(answer);
    if text.is_empty() {
        bail!(t("The model gave an empty answer. Please try again.", "Das Modell hat nichts geantwortet. Versuch es bitte noch einmal."));
    }
    Ok(text)
}

/// One turn of a conversation with a model.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub role: &'static str,
    pub text: String,
}

impl Message {
    pub fn system(text: impl Into<String>) -> Self {
        Self { role: "system", text: text.into() }
    }

    pub fn user(text: impl Into<String>) -> Self {
        Self { role: "user", text: text.into() }
    }

    pub fn answer(text: impl Into<String>) -> Self {
        Self { role: "assistant", text: text.into() }
    }

    /// As every kind of server expects them.
    fn json(messages: &[Message]) -> serde_json::Value {
        messages.iter().map(|m| serde_json::json!({"role": m.role, "content": m.text})).collect()
    }
}

/// An answer and who gave it, as written into the note ("Claude (claude-opus-5-5)").
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub text: String,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Provider {
    NotSet,
    Local,
    ChatGpt,
    Api,
    Ollama,
}

pub fn provider(config: &Config) -> Provider {
    match config.summary.provider.to_ascii_lowercase().as_str() {
        "local" => Provider::Local,
        "chatgpt" => Provider::ChatGpt,
        "api" => Provider::Api,
        "ollama" => Provider::Ollama,
        _ => Provider::NotSet,
    }
}

/// Where a prompt ends up, for the line under every answer and for the background-consent rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    NotSet,
    /// This computer: the built-in model, Ollama or an own server on 127.0.0.1.
    Computer,
    /// Someone else's server; the text names who ("OpenAI", "Claude").
    Online(String),
}

pub fn destination(config: &Config) -> Destination {
    match provider(config) {
        Provider::NotSet => Destination::NotSet,
        Provider::Local => Destination::Computer,
        // The Ollama on this computer passes the text on for these.
        Provider::Ollama if ollama::is_cloud(&config.summary.ollama_model) => Destination::Online("ollama.com".into()),
        Provider::Ollama if is_loopback(&config.summary.ollama_url) => Destination::Computer,
        Provider::Ollama => Destination::Online(t("the server at the Ollama address", "dem Server unter der Ollama-Adresse").into()),
        Provider::ChatGpt => Destination::Online("OpenAI".into()),
        Provider::Api => match api::find(&config.summary.api_provider) {
            Some(p) if p.id == "custom" && is_loopback(&config.summary.custom_endpoint) => Destination::Computer,
            Some(p) => Destination::Online(p.name().into()),
            None => Destination::NotSet,
        },
    }
}

fn is_loopback(url: &str) -> bool {
    let rest = url.trim().split_once("://").map_or("", |(_, r)| r);
    let authority = rest.split(['/', '?']).next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Whether "Jedes Gespräch zusammenfassen" may run without the user pressing a button. Online providers only with the
/// one-time consent (`summary.background_consent`), so a transcript never leaves the computer unannounced.
pub fn background_allowed(config: &Config) -> bool {
    match destination(config) {
        Destination::Computer => true,
        Destination::Online(_) => config.summary.background_consent && !config.privacy.offline,
        Destination::NotSet => false,
    }
}

fn waiting_file() -> PathBuf {
    paths::data_dir().join("summaries-waiting.json")
}

/// Notes, with their titles, that get their summary once the built-in model is there.
pub fn waiting() -> Vec<(PathBuf, String)> {
    std::fs::read(waiting_file()).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
}

/// The list is changed from the window and from the queue.
static WAITING: Mutex<()> = Mutex::new(());

fn change_waiting(change: impl FnOnce(&mut Vec<(PathBuf, String)>)) {
    let _one_at_a_time = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut notes = waiting();
    change(&mut notes);
    keep_waiting(&notes);
}

/// `note` is to get a summary, after a restart of the app too.
pub fn wait(note: &Path, title: &str) {
    change_waiting(|notes| {
        if notes.iter().all(|(n, _)| n != note) {
            notes.push((note.to_path_buf(), title.to_string()));
        }
    });
}

/// A note that waits for its summary has another file name now.
pub fn moved(from: &Path, to: &Path) {
    if waiting().iter().any(|(n, _)| n == from) {
        change_waiting(|notes| notes.iter_mut().filter(|(n, _)| n == from).for_each(|(n, _)| *n = to.to_path_buf()));
    }
}

/// `note` was summarised, or is not going to be.
pub fn waits_no_more(note: &Path) {
    change_waiting(|notes| notes.retain(|(n, _)| n != note));
}

pub fn keep_waiting(notes: &[(PathBuf, String)]) {
    if notes.is_empty() {
        let _ = std::fs::remove_file(waiting_file());
    } else if let Err(e) = std::fs::write(waiting_file(), serde_json::to_vec(notes).unwrap_or_default()) {
        log::warn!("the notes that wait for a summary were not kept: {e}");
    }
}

/// The built-in model is chosen but not (or not yet) on the disk, so nobody can write a summary.
pub fn model_missing(config: &Config) -> bool {
    provider(config) == Provider::Local && !local::is_installed(local::model(&config.summary.local_model))
}

/// Who answers, for progress lines. The ChatGPT plan is named as such, as OpenAI asks apps to.
pub fn name(config: &Config) -> String {
    match provider(config) {
        Provider::Local => local::model(&config.summary.local_model).name.into(),
        Provider::ChatGpt => t("ChatGPT (using your ChatGPT plan)", "ChatGPT (über dein ChatGPT-Abo)").into(),
        Provider::Api => api::find(&config.summary.api_provider).map_or_else(String::new, |p| p.name().into()),
        Provider::Ollama => config.summary.ollama_model.clone(),
        Provider::NotSet => String::new(),
    }
}

/// Characters that fit into one request on this computer, whose context is small; None for the cloud providers.
pub fn chunk_length(config: &Config) -> Option<usize> {
    match provider(config) {
        Provider::Local => Some(ollama::chunk_length(local::CONTEXT_TOKENS)),
        Provider::Ollama => Some(ollama::chunk_length(ollama::CONTEXT_TOKENS)),
        _ => None,
    }
}

/// The error a job gives when no model has been chosen yet; the window offers "Einrichten".
pub fn not_set_up() -> anyhow::Error {
    anyhow::anyhow!(t(
        "No AI model is set up yet. Choose one on the Summary page in the settings.",
        "Es ist noch kein KI-Modell eingerichtet. Wähle eins in den Einstellungen auf der Seite Zusammenfassung."
    ))
}

/// One answer of the chosen model. `on_text` gets the answer piece by piece while it streams in, and `on_stage` what a
/// model on this computer does before.
/// Fails with [`Offline`] before any work when offline mode is on and the provider is not on this computer,
/// and with [`Cancelled`] when `cancel` is set.
fn chat(config: &Config, messages: &[Message], most: usize, cancel: &AtomicBool, on_stage: &mut dyn FnMut(Stage), on_text: &mut dyn FnMut(&str)) -> Result<Answer> {
    if matches!(destination(config), Destination::Online(_)) && config.privacy.offline {
        return Err(Offline.into());
    }
    let s = &config.summary;
    // `Ctl::talk`: nobody else is asked twice in one conversation.
    let (system, user) = (messages[0].text.as_str(), messages.last().map_or("", |m| m.text.as_str()));
    match provider(config) {
        Provider::NotSet => Err(not_set_up()),
        Provider::Local => {
            let model = local::model(&s.local_model);
            let text = local::chat(model, messages, most, cancel, on_stage, on_text)?;
            Ok(Answer { text, source: t("{} on this computer", "{} auf diesem Rechner").replace("{}", model.name) })
        }
        Provider::Ollama => {
            let text = ollama::chat(&s.ollama_url, &s.ollama_model, ollama::CONTEXT_TOKENS, messages, most, cancel, on_text)?;
            Ok(Answer { text, source: format!("Ollama ({})", s.ollama_model) })
        }
        Provider::ChatGpt => {
            let (text, model) = chatgpt::chat(config, system, user, cancel, on_text)?;
            Ok(Answer { text, source: format!("ChatGPT ({model})") })
        }
        Provider::Api => {
            let Some(p) = api::find(&s.api_provider) else { bail!("unknown provider {}", s.api_provider) };
            let (text, model) = api::chat(config, p, system, user, cancel, on_text)?;
            Ok(Answer { text, source: format!("{} ({model})", p.name()) })
        }
    }
}

/// `None` when the provider answers and the model exists, else a short reason in plain words ("Verbindung testen").
/// An online provider is not tested in offline mode.
pub fn test_connection(config: &Config, cancel: &AtomicBool) -> Option<String> {
    if matches!(destination(config), Destination::Online(_)) && config.privacy.offline {
        return Some(Offline.to_string());
    }
    let s = &config.summary;
    match provider(config) {
        Provider::NotSet => Some(not_set_up().to_string()),
        Provider::Local => local::test(local::model(&s.local_model), cancel),
        Provider::Ollama => ollama::test(&s.ollama_url, &s.ollama_model),
        Provider::ChatGpt => chatgpt::test(config),
        Provider::Api => match api::find(&s.api_provider) {
            Some(p) => api::test(config, p),
            None => Some(not_set_up().to_string()),
        },
    }
}

/// A failed request is shown as its reason; offline mode and cancelling keep their own types for the UI.
pub(crate) fn unreachable_or(e: anyhow::Error, message: String) -> anyhow::Error {
    if e.is::<Offline>() || e.is::<Cancelled>() { e } else { anyhow::anyhow!(message) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(provider: &str) -> Config {
        let mut c = Config::default();
        c.summary.provider = provider.into();
        c
    }

    #[test]
    fn where_the_text_goes() {
        assert_eq!(destination(&config("")), Destination::NotSet);
        assert_eq!(destination(&config("local")), Destination::Computer);
        assert_eq!(destination(&config("ollama")), Destination::Computer);
        assert_eq!(destination(&config("chatgpt")), Destination::Online("OpenAI".into()));
        let mut c = config("ollama");
        c.summary.ollama_url = "http://192.168.1.5:11434".into();
        assert!(matches!(destination(&c), Destination::Online(_)));
        let mut c = config("api");
        c.summary.api_provider = "custom".into();
        c.summary.custom_endpoint = "http://localhost:1234/v1".into();
        assert_eq!(destination(&c), Destination::Computer);
        c.summary.custom_endpoint = "https://llm.example.com/v1".into();
        assert!(matches!(destination(&c), Destination::Online(_)));
        c.summary.api_provider = "openai".into();
        assert_eq!(destination(&c), Destination::Online("OpenAI".into()));
    }

    #[test]
    fn the_status_line_says_what_the_model_is_at() {
        let said = |doing: &str, stages: &[Stage]| {
            let mut lines = Vec::new();
            stages.iter().for_each(|stage| stage.show(doing, &mut |line| lines.push(line.to_string())));
            lines
        };
        let stages = [Stage::Reads(0.374), Stage::StartsAgain, Stage::Reads(0.0), Stage::Reads(1.0)];
        assert_eq!(said("Reading …", &stages), ["Reading … 37 %", t("Starting the model again …", "Startet das Modell neu …"), "Reading … 0 %", "Reading …"]);
        assert!(said("", &stages).is_empty(), "a job without a status line gets none");
    }

    #[test]
    fn online_providers_summarise_in_the_background_only_with_consent() {
        let mut c = config("chatgpt");
        assert!(!background_allowed(&c));
        c.summary.background_consent = true;
        assert!(background_allowed(&c));
        c.privacy.offline = true;
        assert!(!background_allowed(&c));
        assert!(background_allowed(&config("local")));
        assert!(!background_allowed(&config("")));
    }

    #[test]
    fn offline_mode_refuses_online_providers_before_any_work() {
        let mut c = config("chatgpt");
        c.privacy.offline = true;
        let never = AtomicBool::new(false);
        let e = chat(&c, &[Message::system("s"), Message::user("u")], 9, &never, &mut |_| {}, &mut |_| {}).unwrap_err();
        assert!(e.is::<Offline>(), "{e:#}");
        assert!(test_connection(&c, &never).unwrap().contains("Offline"));
        c.summary.provider = "api".into();
        assert!(chat(&c, &[Message::system("s"), Message::user("u")], 9, &never, &mut |_| {}, &mut |_| {}).unwrap_err().is::<Offline>());
    }

    #[test]
    fn nothing_is_chosen_nothing_is_sent() {
        let never = AtomicBool::new(false);
        let e = chat(&config(""), &[Message::user("u")], 9, &never, &mut |_| {}, &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("AI model"), "{e}");
    }
}
