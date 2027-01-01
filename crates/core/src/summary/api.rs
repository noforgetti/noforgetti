//! Providers reached with an API key: Anthropic's Messages API and everything that speaks the OpenAI chat-completions
//! API (OpenRouter, OpenAI, Gemini, Mistral, Groq, DeepSeek, xAI, or an own server such as LM Studio). Answers are
//! streamed. Keys come from [`secrets`](super::secrets) and never reach the log.

use super::secrets::Secrets;
use super::{Cancelled, unreachable_or};
use crate::config::Config;
use crate::http::{self, Response};
use crate::i18n::t;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Anthropic,
    OpenAi,
}

pub struct Provider {
    /// The value of `summary.api_provider`, and the name of the saved key.
    pub id: &'static str,
    name: &'static str,
    kind: Kind,
    /// Base address up to before `/chat/completions`; empty for "custom".
    pub endpoint: &'static str,
    pub key_url: &'static str,
    pub key_hint: &'static str,
    /// Used until the user picks a model; None when the provider has no stable alias.
    pub default_model: Option<&'static str>,
}

impl Provider {
    pub fn name(&self) -> &'static str {
        if self.id == "custom" { t("Own server (OpenAI-compatible)", "Eigener Server (OpenAI-kompatibel)") } else { self.name }
    }

    /// An own server may run without a key (LM Studio).
    pub fn key_optional(&self) -> bool {
        self.id == "custom"
    }
}

const fn p(
    id: &'static str,
    name: &'static str,
    kind: Kind,
    endpoint: &'static str,
    key_url: &'static str,
    key_hint: &'static str,
    default_model: Option<&'static str>,
) -> Provider {
    Provider { id, name, kind, endpoint, key_url, key_hint, default_model }
}

pub const PROVIDERS: [Provider; 9] = [
    p("anthropic", "Claude", Kind::Anthropic, "https://api.anthropic.com/v1", "https://console.anthropic.com/settings/keys", "sk-ant-…", Some("claude-opus-5-5")),
    p("openrouter", "OpenRouter", Kind::OpenAi, "https://openrouter.ai/api/v1", "https://openrouter.ai/settings/keys", "sk-or-…", Some("openrouter/auto")),
    p("openai", "OpenAI", Kind::OpenAi, "https://api.openai.com/v1", "https://platform.openai.com/api-keys", "sk-…", None),
    p("gemini", "Google Gemini", Kind::OpenAi, "https://generativelanguage.googleapis.com/v1beta/openai", "https://aistudio.google.com/apikey", "AIza…", None),
    p("mistral", "Mistral", Kind::OpenAi, "https://api.mistral.ai/v1", "https://console.mistral.ai/api-keys", "", Some("mistral-large-latest")),
    p("groq", "Groq", Kind::OpenAi, "https://api.groq.com/openai/v1", "https://console.groq.com/keys", "gsk_…", None),
    p("deepseek", "DeepSeek", Kind::OpenAi, "https://api.deepseek.com/v1", "https://platform.deepseek.com/api_keys", "sk-…", Some("deepseek-flash")),
    p("xai", "xAI (Grok)", Kind::OpenAi, "https://api.x.ai/v1", "https://console.x.ai", "xai-…", None),
    p("custom", "Custom", Kind::OpenAi, "", "", "", None),
];

pub fn find(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
}

pub fn model_for(config: &Config, provider: &Provider) -> String {
    let chosen = config.summary.api_model.trim();
    if chosen.is_empty() { provider.default_model.unwrap_or("").into() } else { chosen.into() }
}

/// Everything one request needs, resolved from the settings (or built directly in tests).
pub(crate) struct Conn {
    pub name: String,
    kind: Kind,
    pub base: String,
    pub key: Option<String>,
    pub model: String,
    extra: Vec<(&'static str, &'static str)>,
}

impl Conn {
    #[cfg(test)]
    pub(crate) fn openai(name: &str, base: &str, key: Option<&str>, model: &str) -> Self {
        Self { name: name.into(), kind: Kind::OpenAi, base: base.trim_end_matches('/').into(), key: key.map(Into::into), model: model.into(), extra: vec![] }
    }

    fn headers(&self) -> Vec<(String, String)> {
        let mut h: Vec<(String, String)> = self.extra.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        match (self.kind, &self.key) {
            (Kind::Anthropic, Some(k)) => {
                h.push(("x-api-key".into(), k.clone()));
                h.push(("anthropic-version".into(), "2023-06-01".into()));
            }
            (Kind::OpenAi, Some(k)) => h.push(("Authorization".into(), format!("Bearer {k}"))),
            _ => {}
        }
        h
    }

    fn post(&self, path: &str, body: &Value, cancel: &AtomicBool) -> Result<Response> {
        let headers = self.headers();
        let borrowed: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        // Busy or stumbling for a moment (rate limit, overload): asked again twice before the user has to.
        for wait in [4, 15] {
            let response = http::post_json(&format!("{}{path}", self.base), &borrowed, body).map_err(|e| self.unreachable(e))?;
            if !matches!(response.status, 429 | 500 | 502 | 503 | 504 | 529) {
                return self.ok(response);
            }
            log::info!("{} is busy (HTTP {}); asking again in {wait} s", self.name, response.status);
            super::chatgpt::pause(retry_pause(wait), cancel)?;
        }
        let response = http::post_json(&format!("{}{path}", self.base), &borrowed, body).map_err(|e| self.unreachable(e))?;
        self.ok(response)
    }

    fn get(&self, path: &str) -> Result<Value> {
        let headers = self.headers();
        let borrowed: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let response = http::get(&format!("{}{path}", self.base), &borrowed).map_err(|e| self.unreachable(e))?;
        self.ok(response)?.json().map_err(|_| self.no_json())
    }

    fn unreachable(&self, e: anyhow::Error) -> anyhow::Error {
        let message = t("Could not reach {}. Check the internet connection.", "{} ist nicht erreichbar. Bitte die Internetverbindung prüfen.").replace("{}", &self.name);
        unreachable_or(e, message)
    }

    fn no_json(&self) -> anyhow::Error {
        anyhow!(
            t(
                "{} sent an answer Noforgetti does not understand. Is the address right?",
                "{} hat eine Antwort geschickt, mit der Noforgetti nichts anfangen kann. Stimmt die Adresse?"
            )
            .replace("{}", &self.name)
        )
    }

    /// The response if the status is 2xx, else the provider's own reason in plain words.
    fn ok(&self, response: Response) -> Result<Response> {
        if (200..300).contains(&response.status) {
            return Ok(response);
        }
        let status = response.status;
        let body = response.text().unwrap_or_default();
        Err(failure(&self.name, status, &body))
    }

    fn model_missing(&self) -> anyhow::Error {
        anyhow!(t("Choose a {} model in the settings first.", "Wähle zuerst in den Einstellungen ein Modell von {}.").replace("{}", &self.name))
    }
}

/// Claude without a saved key uses `ANTHROPIC_API_KEY`, as the settings page says; the other providers need a saved one.
/// `lookup` is the environment, so a test can pass its own.
fn key_from_environment(provider: &Provider, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    (provider.id == "anthropic").then(|| lookup("ANTHROPIC_API_KEY")).flatten().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// Resolves provider, address, key and model from the settings; the errors are what the user must do next.
pub(crate) fn connection(config: &Config, provider: &Provider, secrets: &Secrets) -> Result<Conn> {
    let name = provider.name();
    let base = if provider.id == "custom" { config.summary.custom_endpoint.trim() } else { provider.endpoint }.trim_end_matches('/').to_string();
    if !(base.starts_with("http://") || base.starts_with("https://")) {
        bail!(t(
            "Enter the server's address first, e.g. http://localhost:1234/v1 for LM Studio.",
            "Trage zuerst die Adresse des Servers ein, z. B. http://localhost:1234/v1 für LM Studio."
        ));
    }
    let key = secrets.get(provider.id).map(|saved| saved.or_else(|| key_from_environment(provider, |name| std::env::var(name).ok()))).map_err(|_| {
        anyhow!(
            t(
                "The saved {} API key could not be decrypted (it only works for the user who saved it). Please enter it again.",
                "Der gespeicherte API-Schlüssel von {} ließ sich nicht entschlüsseln (er gilt nur für den Benutzer, der ihn gespeichert hat). Bitte gib ihn erneut ein."
            )
            .replace("{}", name)
        )
    })?;
    if key.is_none() && !provider.key_optional() {
        bail!(t("Enter your {} API key first.", "Trage zuerst deinen API-Schlüssel von {} ein.").replace("{}", name));
    }
    let extra = if provider.id == "openrouter" {
        // Attribution: OpenRouter shows the app's name to the user instead of an anonymous client.
        vec![("HTTP-Referer", "https://noforgetti.com"), ("X-OpenRouter-Title", "Noforgetti")]
    } else {
        vec![]
    };
    Ok(Conn { name: name.into(), kind: provider.kind, base, key, model: model_for(config, provider), extra })
}

/// Returns the answer and the model that gave it (what the provider says, which may be more exact than the alias).
pub fn chat(config: &Config, provider: &Provider, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<(String, String)> {
    let conn = connection(config, provider, &Secrets::new())?;
    chat_with(&conn, system, user, cancel, on_text)
}

pub(crate) fn chat_with(conn: &Conn, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<(String, String)> {
    if conn.model.is_empty() {
        return Err(conn.model_missing());
    }
    match conn.kind {
        Kind::OpenAi => {
            // Only model and messages: temperature or max_tokens are rejected by some reasoning models.
            let body = json!({"model": conn.model, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}], "stream": true});
            let streamed = read_chat_stream(conn.post("/chat/completions", &body, cancel)?, &conn.name, cancel, on_text)?;
            log::info!("{} answered with {}: finish {}, {} characters", conn.name, streamed.model.as_deref().unwrap_or(&conn.model), streamed.finish, streamed.text.chars().count());
            Ok((streamed.text, streamed.model.unwrap_or_else(|| conn.model.clone())))
        }
        Kind::Anthropic => anthropic_chat(conn, system, user, cancel, on_text),
    }
}

/// What a finished chat stream added up to.
pub(crate) struct Streamed {
    pub text: String,
    pub finish: String,
    pub model: Option<String>,
}

/// Reads an OpenAI-style answer: a `text/event-stream` of `choices[0].delta.content`, or, from servers that ignore
/// `stream`, one JSON document. A stream that stops without finishing is an error, so half a summary never reaches a note.
pub(crate) fn read_chat_stream(response: Response, name: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<Streamed> {
    let broke = |e: std::io::Error| {
        anyhow!(t("The connection to {} broke off ({}).", "Die Verbindung zu {} ist abgebrochen ({}).").replacen("{}", name, 1).replacen("{}", &e.to_string(), 1))
    };
    let not_understood = || {
        anyhow!(t("{} sent an answer Noforgetti does not understand.", "{} hat eine Antwort geschickt, mit der Noforgetti nichts anfangen kann.").replace("{}", name))
    };
    let mut out = Streamed { text: String::new(), finish: String::new(), model: None };

    if !response.header("Content-Type").is_some_and(|c| c.contains("event-stream")) {
        let v: Value = response.json().map_err(|_| not_understood())?;
        // LM Studio answers an address it does not know (without the "/v1") with an error and "200 OK".
        if v.get("error").is_some_and(|e| !e.is_null()) {
            bail!("{}", error_text(&v));
        }
        let choice = v["choices"].get(0).ok_or_else(not_understood)?;
        out.text = choice["message"]["content"].as_str().unwrap_or("").into();
        out.finish = choice["finish_reason"].as_str().unwrap_or("stop").into();
        out.model = v["model"].as_str().map(Into::into);
        if !out.text.is_empty() {
            on_text(&out.text);
        }
    } else {
        let mut done = false;
        for event in http::events(response) {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled.into());
            }
            let event = event.map_err(broke)?;
            if event.data.trim() == "[DONE]" {
                done = true;
                break;
            }
            let v: Value = serde_json::from_str(&event.data).map_err(|_| not_understood())?;
            if v.get("error").is_some_and(|e| !e.is_null()) {
                bail!("{}", error_text(&v));
            }
            if let Some(m) = v["model"].as_str() {
                out.model = Some(m.into());
            }
            let choice = &v["choices"][0];
            if let Some(piece) = choice["delta"]["content"].as_str().filter(|p| !p.is_empty()) {
                out.text.push_str(piece);
                on_text(piece);
            }
            if let Some(f) = choice["finish_reason"].as_str() {
                out.finish = f.into();
            }
        }
        if !done && out.finish.is_empty() {
            bail!(t("The answer from {} was cut off.", "Die Antwort von {} brach ab.").replace("{}", name));
        }
    }

    match out.finish.as_str() {
        "content_filter" => bail!(t("{} declined to answer. The note was not changed.", "{} hat die Anfrage abgelehnt. Die Notiz wurde nicht verändert.").replace("{}", name)),
        "length" => cut_off(&mut out.text),
        _ => {}
    }
    Ok(out)
}

/// Stands at the end of an answer that was not finished.
pub(super) const CUT_OFF: &str = "_(…)_";

/// Marks an answer that was longer than it may be. One that is over before its first word (the model thought too long) stays
/// empty, or the mark alone would replace a good summary.
pub(super) fn cut_off(text: &mut String) {
    *text = super::note_text::bare(text);
    if !text.is_empty() {
        *text += &format!("\n\n{CUT_OFF}");
    }
}

fn anthropic_chat(conn: &Conn, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<(String, String)> {
    // Whether and how long it thinks first is left to the model: the newer ones do not let it be switched off, the older ones
    // do not know the setting. Its thoughts count towards the limit, so there is room for them.
    let body = json!({"model": conn.model, "max_tokens": 16000, "system": system, "messages": [{"role": "user", "content": user}], "stream": true});
    let response = conn.post("/messages", &body, cancel)?;
    let (mut text, mut model, mut stop, mut finished) = (String::new(), conn.model.clone(), String::new(), false);
    for event in http::events(response) {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        let event = event.map_err(|e| anyhow!("{} ({e})", t("The connection to Claude broke off", "Die Verbindung zu Claude ist abgebrochen")))?;
        let Ok(v) = serde_json::from_str::<Value>(&event.data) else { continue };
        match v["type"].as_str().unwrap_or(&event.event) {
            "message_start" => {
                if let Some(m) = v["message"]["model"].as_str() {
                    model = m.into();
                }
            }
            "content_block_delta" => {
                if let Some(piece) = v["delta"]["text"].as_str().filter(|_| v["delta"]["type"] == "text_delta") {
                    text.push_str(piece);
                    on_text(piece);
                }
            }
            "message_delta" => {
                if let Some(s) = v["delta"]["stop_reason"].as_str() {
                    stop = s.into();
                }
            }
            "message_stop" => {
                finished = true;
                break;
            }
            "error" => bail!("{}", error_text(&v)),
            _ => {} // ping, content_block_start/stop
        }
    }
    log::info!("Claude answered with {model}: stop {stop}, {} characters", text.chars().count());
    if !finished {
        bail!(t("The answer from Claude was cut off.", "Die Antwort von Claude brach ab."));
    }
    match stop.as_str() {
        "refusal" => bail!(t("Claude declined to answer. The note was not changed.", "Claude hat die Anfrage abgelehnt. Die Notiz wurde nicht verändert.")),
        "max_tokens" => cut_off(&mut text),
        _ => {}
    }
    Ok((text, model))
}

/// Checks the key (and that the model exists) without sending a transcript or spending tokens. None means all is well.
pub fn test(config: &Config, provider: &Provider) -> Option<String> {
    match connection(config, provider, &Secrets::new()).and_then(|c| test_with(&c)) {
        Ok(()) => None,
        Err(e) => Some(e.to_string()),
    }
}

fn test_with(conn: &Conn) -> Result<()> {
    if conn.kind == Kind::Anthropic {
        if conn.model.is_empty() {
            return Err(conn.model_missing());
        }
        return conn.get(&format!("/models/{}", http::percent_encode(&conn.model))).map(|_| ());
    }
    // OpenRouter lists its models without a key, so the key is checked on its own.
    if conn.name == "OpenRouter" {
        conn.get("/key")?;
    }
    if conn.model.is_empty() {
        bail!(t("The key works. Now choose a model.", "Der Schlüssel funktioniert. Wähle jetzt ein Modell."));
    }
    let models = list_with(conn)?;
    if models.is_empty() || models.contains(&conn.model) || conn.model == "openrouter/auto" {
        Ok(())
    } else {
        bail!(t("{} does not offer the model \"{}\".", "{} bietet das Modell „{}“ nicht an.").replacen("{}", &conn.name, 1).replacen("{}", &conn.model, 1))
    }
}

/// The chat models the key may use, sorted; embeddings, speech and the like are left out.
pub fn list_models(config: &Config, provider: &Provider) -> Result<Vec<String>> {
    list_with(&connection(config, provider, &Secrets::new())?)
}

fn list_with(conn: &Conn) -> Result<Vec<String>> {
    let path = if conn.kind == Kind::Anthropic { "/models?limit=1000" } else { "/models" };
    let v = conn.get(path)?;
    if v.get("error").is_some_and(|e| !e.is_null()) {
        bail!("{}: {}", conn.no_json(), error_text(&v));
    }
    if !v["data"].is_array() {
        return Err(conn.no_json());
    }
    const NOT_CHAT: [&str; 18] =
        ["embed", "tts", "whisper", "transcri", "dall-e", "imagen", "image", "moderation", "audio", "realtime", "search", "davinci", "babbage", "aqa", "veo", "sora", "guard", "rerank"];
    let mut ids: Vec<String> = v["data"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| m["id"].as_str()).map(|id| id.strip_prefix("models/").unwrap_or(id).to_string()).collect())
        .unwrap_or_default();
    ids.retain(|id| !id.is_empty() && !NOT_CHAT.iter().any(|w| id.to_ascii_lowercase().contains(w)));
    ids.sort_by_key(|id| id.to_ascii_lowercase());
    ids.dedup();
    Ok(ids)
}

fn retry_pause(seconds: u64) -> std::time::Duration {
    // The tests answer at once.
    if cfg!(test) { std::time::Duration::from_millis(5) } else { std::time::Duration::from_secs(seconds) }
}

/// The provider's own error text (`{"error":{"message":…}}`, also inside an array for Gemini), shortened.
fn error_text(v: &Value) -> String {
    let root = if v.is_array() { &v[0] } else { v };
    let e = &root["error"];
    shorten(e["message"].as_str().or(e.as_str()).unwrap_or(""))
}

fn shorten(text: &str) -> String {
    let flat = text.replace(['\r', '\n'], " ");
    let flat = flat.trim();
    if flat.chars().count() <= 200 { flat.into() } else { format!("{}…", flat.chars().take(200).collect::<String>()) }
}

/// Status and body of a refused request as one sentence for the user. Logs the status only: bodies can echo input.
fn failure(name: &str, status: u16, body: &str) -> anyhow::Error {
    log::warn!("{name} request failed: HTTP {status}");
    let detail = serde_json::from_str::<Value>(body).map(|v| error_text(&v)).ok().filter(|d| !d.is_empty()).unwrap_or_else(|| shorten(body));
    let sub = |en: &str, de: &str| t(en, de).replacen("{}", name, 1).replace("{detail}", &detail);
    anyhow!(match status {
        401 => sub("{} rejected the API key. Check it in the settings.", "{} hat den API-Schlüssel abgelehnt. Bitte in den Einstellungen prüfen."),
        402 => sub("The {} account has no credit left.", "Das Konto bei {} hat kein Guthaben mehr."),
        403 => sub("{} refused the request: {detail}", "{} hat die Anfrage verweigert: {detail}"),
        404 => sub("{} does not know this model or address: {detail}", "{} kennt dieses Modell oder diese Adresse nicht: {detail}"),
        429 => sub("{}'s rate limit was reached. Please try again in a few minutes.", "Das Anfragelimit von {} ist erreicht. Bitte in ein paar Minuten erneut versuchen."),
        500.. => sub("{} is not available right now. Please try again later.", "{} ist gerade nicht erreichbar. Bitte später erneut versuchen."),
        _ => sub("{} rejected the request: {detail}", "{} hat die Anfrage abgelehnt: {detail}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{respond, serve};
    use std::sync::{Arc, Mutex};

    const SSE: &str = "Content-Type: text/event-stream\r\n";
    const NEVER: AtomicBool = AtomicBool::new(false);

    fn claude(base: String) -> Conn {
        Conn { name: "Claude".into(), kind: Kind::Anthropic, base, key: Some("sk-ant-test".into()), model: "claude-opus-5-5".into(), extra: vec![] }
    }

    #[test]
    fn openai_request_has_the_expected_shape_and_the_answer_streams() {
        let seen = Arc::new(Mutex::new(None));
        let log = seen.clone();
        let url = serve(move |r| {
            *log.lock().unwrap() = Some((r.head.lines().next().unwrap().to_string(), r.header("Authorization").map(String::from), serde_json::from_slice::<Value>(&r.body).unwrap()));
            let body = "data: {\"model\":\"gpt-x-2026\",\"choices\":[{\"delta\":{\"content\":\"Hal\"}}]}\n\n\
                        data: {\"choices\":[{\"delta\":{\"content\":\"lo\"},\"finish_reason\":null}]}\n\n\
                        data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
            respond("200 OK", SSE, body.as_bytes())
        });
        let conn = Conn::openai("OpenAI", &format!("{url}/v1/"), Some("sk-test"), "gpt-x");
        let mut pieces = vec![];
        let (text, model) = chat_with(&conn, "SYS", "USER", &NEVER, &mut |p| pieces.push(p.to_string())).unwrap();
        assert_eq!((text.as_str(), model.as_str()), ("Hallo", "gpt-x-2026"));
        assert_eq!(pieces, ["Hal", "lo"]);
        let (line, auth, body) = seen.lock().unwrap().take().unwrap();
        assert_eq!(line, "POST /v1/chat/completions HTTP/1.1");
        assert_eq!(auth.as_deref(), Some("Bearer sk-test"));
        assert_eq!(body, json!({"model":"gpt-x","messages":[{"role":"system","content":"SYS"},{"role":"user","content":"USER"}],"stream":true}));
    }

    #[test]
    fn a_server_that_ignores_stream_still_works_and_length_is_marked() {
        let url = serve(|_| respond("200 OK", "Content-Type: application/json\r\n", br#"{"choices":[{"message":{"content":"Teil"},"finish_reason":"length"}]}"#));
        let conn = Conn::openai("Own", &url, None, "m");
        let (text, _) = chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).unwrap();
        assert_eq!(text, "Teil\n\n_(…)_");
    }

    #[test]
    fn an_answer_that_ended_before_its_first_word_is_empty() {
        // A model that thinks used up the whole answer: the mark alone would replace a good summary.
        for said in ["", "<think>The user wants a summary. First", "  "] {
            let body = json!({"choices": [{"message": {"content": said}, "finish_reason": "length"}]}).to_string();
            let url = serve(move |_| respond("200 OK", "Content-Type: application/json\r\n", body.as_bytes()));
            let (text, _) = chat_with(&Conn::openai("X", &url, None, "m"), "", "", &NEVER, &mut |_| {}).unwrap();
            assert_eq!(text, "", "{said:?}");
        }
    }

    #[test]
    fn an_address_without_its_end_is_told_and_not_taken_for_silence() {
        let url = serve(|_| respond("200 OK", "Content-Type: application/json\r\n", br#"{"error":"Unexpected endpoint or method. (POST /chat/completions)"}"#));
        let conn = Conn::openai("My server", &url, None, "m");
        assert!(chat_with(&conn, "", "", &NEVER, &mut |_| {}).unwrap_err().to_string().contains("Unexpected endpoint"));
        assert!(test_with(&conn).unwrap_err().to_string().contains("Unexpected endpoint"));
        // Some send "error": null along with a good answer.
        let url = serve(|_| respond("200 OK", "Content-Type: application/json\r\n", br#"{"error":null,"choices":[{"message":{"content":"Da"},"finish_reason":"stop"}]}"#));
        assert_eq!(chat_with(&Conn::openai("X", &url, None, "m"), "", "", &NEVER, &mut |_| {}).unwrap().0, "Da");
    }

    #[test]
    fn a_cut_stream_is_an_error_not_half_a_summary() {
        let url = serve(|_| respond("200 OK", SSE, b"data: {\"choices\":[{\"delta\":{\"content\":\"Ha\"}}]}\n\n"));
        let conn = Conn::openai("OpenAI", &url, Some("k"), "m");
        let e = chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("cut off"), "{e}");
    }

    #[test]
    fn a_busy_service_is_asked_again_and_a_wrong_key_is_not() {
        let asked = Arc::new(Mutex::new(0));
        let count = asked.clone();
        let url = serve(move |_| {
            let mut n = count.lock().unwrap();
            *n += 1;
            match *n {
                1 => respond("429 Too Many Requests", "", b"{}"),
                2 => respond("503 Service Unavailable", "", b"{}"),
                3 => respond("200 OK", "Content-Type: application/json\r\n", br#"{"choices":[{"message":{"content":"Da"},"finish_reason":"stop"}]}"#),
                4 => respond("401 Unauthorized", "", b"{}"),
                _ => respond("429 Too Many Requests", "", b"{}"),
            }
        });
        let conn = Conn::openai("OpenAI", &url, Some("k"), "m");
        assert_eq!(chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).unwrap().0, "Da");
        assert!(chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).is_err());
        assert_eq!(*asked.lock().unwrap(), 4, "a refused key is final");
        assert!(chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).is_err());
        assert_eq!(*asked.lock().unwrap(), 7, "three tries, then the user hears about it");
    }

    #[test]
    fn cancelling_stops_reading() {
        let url = serve(|_| respond("200 OK", SSE, b"data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\n\n"));
        let conn = Conn::openai("OpenAI", &url, Some("k"), "m");
        let cancel = AtomicBool::new(true);
        assert!(chat_with(&conn, "s", "u", &cancel, &mut |_| {}).unwrap_err().is::<Cancelled>());
    }

    #[test]
    fn errors_say_what_to_do_and_do_not_leak_the_key() {
        let url = serve(|r| match r.head.split(' ').nth(1).unwrap() {
            "/v1/chat/completions" => respond("401 Unauthorized", "", br#"{"error":{"message":"bad key"}}"#),
            _ => respond("404 Not Found", "", br#"[{"error":{"message":"no such model\nat all"}}]"#),
        });
        let conn = Conn::openai("OpenAI", &format!("{url}/v1"), Some("sk-secret"), "m");
        let e = chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).unwrap_err().to_string();
        assert!(e.contains("rejected the API key") && !e.contains("sk-secret"), "{e}");
        let conn = Conn::openai("Gemini", &format!("{url}/other"), Some("k"), "m");
        let e = chat_with(&conn, "s", "u", &NEVER, &mut |_| {}).unwrap_err().to_string();
        assert!(e.contains("no such model at all"), "{e}");
    }

    #[test]
    fn model_list_drops_non_chat_models_and_test_checks_the_choice() {
        let url = serve(|_| respond("200 OK", "", br#"{"data":[{"id":"models/gemini-pro"},{"id":"text-embedding-3"},{"id":"Alpha"},{"id":"whisper-1"}]}"#));
        let mut conn = Conn::openai("Google Gemini", &url, Some("k"), "gemini-pro");
        assert_eq!(list_with(&conn).unwrap(), ["Alpha", "gemini-pro"]);
        assert!(test_with(&conn).is_ok());
        conn.model = "nope".into();
        assert!(test_with(&conn).unwrap_err().to_string().contains("does not offer"));
        conn.model = String::new();
        assert!(test_with(&conn).unwrap_err().to_string().contains("choose a model"));
    }

    #[test]
    fn anthropic_request_and_stream() {
        let seen = Arc::new(Mutex::new(None));
        let log = seen.clone();
        let url = serve(move |r| {
            *log.lock().unwrap() = Some((
                r.head.lines().next().unwrap().to_string(),
                r.header("x-api-key").map(String::from),
                r.header("anthropic-version").map(String::from),
                serde_json::from_slice::<Value>(&r.body).unwrap(),
            ));
            let body = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"model\":\"claude-real\"}}\n\n\
                        event: ping\ndata: {\"type\":\"ping\"}\n\n\
                        event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Kurz\"}}\n\n\
                        event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"fassung\"}}\n\n\
                        event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\n\
                        event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
            respond("200 OK", SSE, body.as_bytes())
        });
        let (text, model) = chat_with(&claude(format!("{url}/v1")), "SYS", "USER", &NEVER, &mut |_| {}).unwrap();
        assert_eq!((text.as_str(), model.as_str()), ("Kurzfassung", "claude-real"));
        let (line, key, version, body) = seen.lock().unwrap().take().unwrap();
        assert_eq!(line, "POST /v1/messages HTTP/1.1");
        assert_eq!((key.as_deref(), version.as_deref()), (Some("sk-ant-test"), Some("2023-06-01")));
        assert_eq!(body, json!({"model":"claude-opus-5-5","max_tokens":16000,"system":"SYS","messages":[{"role":"user","content":"USER"}],"stream":true}));
    }

    #[test]
    fn anthropic_refusal_and_stream_errors_are_reported() {
        let url = serve(|_| respond("200 OK", SSE, b"data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n"));
        assert!(chat_with(&claude(url), "s", "u", &NEVER, &mut |_| {}).unwrap_err().to_string().contains("declined"));
        let url = serve(|_| respond("200 OK", SSE, b"data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n"));
        assert!(chat_with(&claude(url), "s", "u", &NEVER, &mut |_| {}).unwrap_err().to_string().contains("Overloaded"));
    }

    #[test]
    fn claude_falls_back_to_the_environment_and_nobody_else_does() {
        let env = |name: &str| (name == "ANTHROPIC_API_KEY").then(|| " sk-ant-env ".to_string());
        assert_eq!(key_from_environment(find("anthropic").unwrap(), env).as_deref(), Some("sk-ant-env"));
        assert_eq!(key_from_environment(find("openai").unwrap(), env), None);
        assert_eq!(key_from_environment(find("anthropic").unwrap(), |_| Some("  ".into())), None);
    }

    #[test]
    fn keys_come_from_the_store_and_a_missing_one_says_so() {
        use super::super::secrets::test_support::{Fake, temp_dir};
        let dir = temp_dir("api-keys");
        let secrets = Secrets::with(dir.join("s.json"), Arc::new(Fake));
        let mut config = Config::default();
        let openai = find("openai").unwrap();
        assert!(connection(&config, openai, &secrets).err().unwrap().to_string().contains("API key"));
        secrets.set("openai", "sk-1").unwrap();
        let conn = connection(&config, openai, &secrets).unwrap();
        assert_eq!((conn.key.as_deref(), conn.base.as_str(), conn.model.as_str()), (Some("sk-1"), "https://api.openai.com/v1", ""));
        // The own server needs an address, not a key.
        let custom = find("CUSTOM").unwrap();
        assert!(connection(&config, custom, &secrets).err().unwrap().to_string().contains("address"));
        config.summary.custom_endpoint = "http://localhost:1234/v1/".into();
        assert_eq!(connection(&config, custom, &secrets).unwrap().base, "http://localhost:1234/v1");
        // Defaults and OpenRouter's attribution headers.
        config.summary.api_model = " ".into();
        assert_eq!(model_for(&config, find("mistral").unwrap()), "mistral-large-latest");
        secrets.set("openrouter", "k").unwrap();
        assert_eq!(connection(&config, find("openrouter").unwrap(), &secrets).unwrap().extra.len(), 2);
    }
}
