//! Chats with an Ollama server (`POST /api/chat`, answers streamed as one JSON object per line). Normally it runs on
//! this computer, then nothing leaves it; the http layer never uses a proxy for 127.0.0.1.

use super::{Cancelled, Message, unreachable_or};
use crate::http;
use crate::i18n::t;
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};

/// Context window asked for (`num_ctx`); longer transcripts are summarised in parts.
pub const CONTEXT_TOKENS: usize = 32768;

/// Characters per part: about 3 per token for German, with room left for the instructions and the answer.
pub fn chunk_length(context_tokens: usize) -> usize {
    (context_tokens as f64 * 3.0 * 0.6) as usize
}

fn endpoint(url: &str) -> Result<String> {
    let url = url.trim().trim_end_matches('/');
    if url.starts_with("http://") || url.starts_with("https://") {
        return Ok(url.into());
    }
    bail!(t("\"{}\" is not a valid Ollama address (e.g. http://localhost:11434).", "„{}“ ist keine gültige Ollama-Adresse (z. B. http://localhost:11434).").replace("{}", url))
}

fn model_missing(model: &str) -> anyhow::Error {
    anyhow!(t("The Ollama model \"{m}\" is not installed. Run: ollama pull {m}", "Das Ollama-Modell „{m}“ ist nicht installiert. Ausführen: ollama pull {m}").replace("{m}", model))
}

fn not_running(endpoint: &str, e: anyhow::Error) -> anyhow::Error {
    unreachable_or(
        e,
        t("Ollama is not running at {}. Start Ollama (https://ollama.com) or check the address.", "Ollama läuft nicht unter {}. Starte Ollama (https://ollama.com) oder prüfe die Adresse.").replace("{}", endpoint),
    )
}

fn no_ollama(endpoint: &str) -> anyhow::Error {
    anyhow!(t("The server at {} does not look like Ollama.", "Der Server unter {} scheint kein Ollama zu sein.").replace("{}", endpoint))
}

/// The request body, as Ollama expects it.
pub(crate) fn chat_request(model: &str, context_tokens: usize, most: usize, messages: &[Message]) -> Value {
    json!({
        "model": model,
        "stream": true,
        "options": {"num_ctx": context_tokens, "num_predict": most, "temperature": 0.2},
        "messages": Message::json(messages),
    })
}

/// Whether a model of this name runs at ollama.com ("gpt-oss:120b-cloud", "glm-4.6:cloud") and not where Ollama runs.
pub fn is_cloud(model: &str) -> bool {
    let model = model.trim().to_ascii_lowercase();
    model.ends_with("-cloud") || model.ends_with(":cloud")
}

pub fn chat(url: &str, model: &str, context_tokens: usize, messages: &[Message], most: usize, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let endpoint = endpoint(url)?;
    if is_cloud(model) {
        // This app only talks to Ollama, but the text goes on from there.
        let offline = http::is_offline();
        http::journal::record("POST", "ollama.com", "/api/chat", if offline { "offline" } else { http::journal::THROUGH_OLLAMA });
        if offline {
            return Err(http::Offline.into());
        }
    }
    let response = http::post_json(&format!("{endpoint}/api/chat"), &[], &chat_request(model, context_tokens, most, messages)).map_err(|e| not_running(&endpoint, e))?;
    if !(200..300).contains(&response.status) {
        let status = response.status;
        let error = response.json::<Value>().ok().and_then(|v| v["error"].as_str().map(String::from));
        if status == 404 && error.is_some() {
            return Err(model_missing(model));
        }
        let detail = error.unwrap_or_else(|| format!("HTTP {status}"));
        bail!(t("Ollama reported an error ({}): {}", "Ollama meldet einen Fehler ({}): {}").replacen("{}", &status.to_string(), 1).replacen("{}", &detail, 1));
    }
    let mut text = String::new();
    let mut done = false;
    for line in BufReader::new(response).lines() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        let line = line.map_err(|e| anyhow!("{} ({e})", t("The connection to Ollama broke off", "Die Verbindung zu Ollama ist abgebrochen")))?;
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(&line).map_err(|_| no_ollama(&endpoint))?;
        if let Some(e) = v["error"].as_str() {
            bail!(t("Ollama reported an error ({}): {}", "Ollama meldet einen Fehler ({}): {}").replacen("{}", "200", 1).replacen("{}", e, 1));
        }
        if let Some(piece) = v["message"]["content"].as_str().filter(|p| !p.is_empty()) {
            text.push_str(piece);
            on_text(piece);
        }
        if v["done"].as_bool() == Some(true) {
            done = true;
            break;
        }
    }
    if !done {
        bail!(t("The answer from Ollama was cut off.", "Die Antwort von Ollama brach ab."));
    }
    Ok(text)
}

/// The installed models, for the model list on the settings page.
pub fn models(url: &str) -> Result<Vec<String>> {
    let endpoint = endpoint(url)?;
    let response = http::get(&format!("{endpoint}/api/tags"), &[]).map_err(|e| not_running(&endpoint, e))?;
    let v: Value = response.check().map_err(|_| no_ollama(&endpoint))?.json().map_err(|_| no_ollama(&endpoint))?;
    let mut names: Vec<String> = v["models"].as_array().ok_or_else(|| no_ollama(&endpoint))?.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect();
    names.sort_by_key(|n| n.to_ascii_lowercase());
    Ok(names)
}

/// None when Ollama answers and the model is installed ("ollama pull qwen2.5" installs "qwen2.5:latest").
pub fn test(url: &str, model: &str) -> Option<String> {
    let installed = match models(url) {
        Ok(m) => m,
        Err(e) => return Some(e.to_string()),
    };
    let wanted = if model.contains(':') { model.to_string() } else { format!("{model}:latest") };
    if !model.trim().is_empty() && installed.iter().any(|m| m.eq_ignore_ascii_case(&wanted)) { None } else { Some(model_missing(model).to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{respond, serve};
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_cloud_model_is_not_on_this_computer() {
        let mut c = crate::config::Config::default();
        c.summary.provider = "ollama".into();
        c.summary.ollama_model = "qwen3.5:4b".into();
        assert_eq!(super::super::destination(&c), super::super::Destination::Computer);
        for model in ["gpt-oss:120b-cloud", "GLM-4.6:cloud "] {
            c.summary.ollama_model = model.into();
            assert!(matches!(super::super::destination(&c), super::super::Destination::Online(_)), "{model}");
            assert!(!super::super::background_allowed(&c), "not without consent");
        }
    }

    #[test]
    fn request_and_ndjson_stream() {
        let seen = Arc::new(Mutex::new(None));
        let log = seen.clone();
        let url = serve(move |r| {
            *log.lock().unwrap() = Some((r.head.lines().next().unwrap().to_string(), serde_json::from_slice::<Value>(&r.body).unwrap()));
            let body = "{\"message\":{\"content\":\"Ein\"},\"done\":false}\n{\"message\":{\"content\":\"s\"},\"done\":false}\n{\"message\":{\"content\":\"\"},\"done\":true}\n";
            respond("200 OK", "Content-Type: application/x-ndjson\r\n", body.as_bytes())
        });
        let mut pieces = vec![];
        let text = chat(&format!("{url}/"), "qwen2.5:7b", 4096, &[Message::system("SYS"), Message::user("USER")], 500, &AtomicBool::new(false), &mut |p| pieces.push(p.to_string())).unwrap();
        assert_eq!((text.as_str(), pieces.len()), ("Eins", 2));
        let (line, body) = seen.lock().unwrap().take().unwrap();
        assert_eq!(line, "POST /api/chat HTTP/1.1");
        assert_eq!(body, chat_request("qwen2.5:7b", 4096, 500, &[Message::system("SYS"), Message::user("USER")]));
        assert_eq!(body["options"]["num_ctx"], 4096);
        assert_eq!(body["stream"], true);
    }

    #[test]
    fn missing_model_and_wrong_server_are_named() {
        let url = serve(|r| match r.head.split(' ').nth(1).unwrap() {
            "/api/chat" => respond("404 Not Found", "", br#"{"error":"model 'x' not found"}"#),
            _ => respond("200 OK", "", br#"{"models":[{"name":"qwen2.5:latest"},{"name":"llama3:8b"}]}"#),
        });
        let never = AtomicBool::new(false);
        let e = chat(&url, "x", 100, &[Message::user("u")], 500, &never, &mut |_| {}).unwrap_err().to_string();
        assert!(e.contains("ollama pull x"), "{e}");
        assert_eq!(models(&url).unwrap(), ["llama3:8b", "qwen2.5:latest"]);
        assert_eq!(test(&url, "qwen2.5"), None);
        assert!(test(&url, "gemma").unwrap().contains("ollama pull gemma"));
        assert!(chat("ftp://x", "m", 1, &[Message::user("u")], 9, &never, &mut |_| {}).unwrap_err().to_string().contains("valid Ollama address"));
        let other = serve(|_| respond("200 OK", "", b"<html>hi</html>"));
        assert!(models(&other).unwrap_err().to_string().contains("does not look like Ollama"));
    }

    #[test]
    fn parts_for_this_computer_are_about_three_fifths_of_the_context() {
        assert_eq!(chunk_length(32768), 58982);
    }
}
