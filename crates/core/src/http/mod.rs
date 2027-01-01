//! The app's one way onto the network. Blocking calls for worker threads, never for the UI thread.
//!
//! Windows goes through WinHTTP: company networks hand out their proxy by PAC file or WPAD and often want the
//! Windows sign-in at the proxy, and reqwest knows neither. Other systems use reqwest
//! with rustls, the system trust store and the system proxy.
//!
//! Requests to this computer (Ollama, the built-in model's server) never go through a proxy, which cannot reach
//! 127.0.0.1, and they are allowed in offline mode: they never leave the computer.

use crate::i18n::t;
use anyhow::{Result, bail};
use std::io::{self, BufRead, BufReader, Read};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub mod journal;
#[cfg(not(windows))]
mod other;
#[cfg(windows)]
mod winhttp;
#[cfg(not(windows))]
use other as backend;
#[cfg(windows)]
use winhttp as backend;

const USER_AGENT: &str = concat!("Noforgetti/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest silence in a GET: a stalled download fails (and is retried) instead of hanging, and a cancel waits
/// at most this long.
const GET_IDLE: Duration = Duration::from_secs(60);
/// A language model may think for many minutes before its first byte (a long call on the built-in model).
const POST_IDLE: Duration = Duration::from_secs(30 * 60);

static OFFLINE: AtomicBool = AtomicBool::new(false);

/// The app mirrors `privacy.offline` here at start and whenever it changes.
pub fn set_offline(on: bool) {
    OFFLINE.store(on, Ordering::Relaxed);
}

pub fn is_offline() -> bool {
    OFFLINE.load(Ordering::Relaxed)
}

thread_local! {
    static MODELS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Lets `run` load models although offline mode is on, because somebody has just clicked on exactly that. It holds for
/// this thread, until `run` is done and for the servers the models lie on: whatever else the app does stays blocked.
pub fn fetching_models<T>(run: impl FnOnce() -> T) -> T {
    struct Before(bool);
    impl Drop for Before {
        fn drop(&mut self) {
            MODELS.set(self.0);
        }
    }
    let _before = Before(MODELS.replace(true));
    run()
}

/// Whether offline mode stops what this thread does.
fn blocked() -> bool {
    is_offline() && !MODELS.get()
}

/// Whether offline mode, perhaps switched on only now, stops what this thread is loading from `url`.
pub(crate) fn stops(url: &str) -> bool {
    blocked() && !Target::parse(url).is_ok_and(|t| t.loopback)
}

fn has_models(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    ["huggingface.co", "hf.co", "github.com", "githubusercontent.com"].iter().any(|domain| host == *domain || host.strip_suffix(domain).is_some_and(|sub| sub.ends_with('.')))
}

/// Returned instead of connecting while offline mode is on, so the UI can say why and offer the switch.
#[derive(Debug)]
pub struct Offline;

impl std::fmt::Display for Offline {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(t("Offline mode is on: Noforgetti opens no connections.", "Offline-Modus ist an: Noforgetti öffnet keine Verbindungen."))
    }
}

impl std::error::Error for Offline {}

pub struct Response {
    pub status: u16,
    headers: Vec<(String, String)>,
    body: Box<dyn Read + Send>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn content_length(&self) -> Option<u64> {
        self.header("Content-Length")?.parse().ok()
    }

    /// The response itself if the status is 2xx, else an error the user can read.
    pub fn check(self) -> Result<Self> {
        match self.status {
            200..=299 => Ok(self),
            407 => bail!(t(
                "The company proxy wants a sign-in that Noforgetti could not give (HTTP 407).",
                "Der Firmen-Proxy verlangt eine Anmeldung, die Noforgetti nicht geben konnte (HTTP 407)."
            )),
            s => bail!(t("The server answered with HTTP {}.", "Der Server antwortete mit HTTP {}.").replace("{}", &s.to_string())),
        }
    }

    pub fn bytes(mut self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        self.read_to_end(&mut out)?;
        Ok(out)
    }

    pub fn text(self) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.bytes()?).into_owned())
    }

    pub fn json<T: serde::de::DeserializeOwned>(self) -> Result<T> {
        Ok(serde_json::from_slice(&self.bytes()?)?)
    }
}

/// The body, as it arrives. Dropping the response mid-way closes the connection: that is how a caller cancels.
impl Read for Response {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.body.read(buf)
    }
}

pub fn get(url: &str, headers: &[(&str, &str)]) -> Result<Response> {
    send("GET", url, headers, &[], GET_IDLE)
}

/// GETs an address whose path is itself the secret (a calendar's private link): whoever has it can read everything.
/// The logs name the computer it went to and `shown` instead of the path.
pub fn get_secret(url: &str, headers: &[(&str, &str)], shown: &str) -> Result<Response> {
    send_shown("GET", url, headers, &[], GET_IDLE, Some(shown))
}

/// POSTs `body` as JSON. Read the answer whole, or stream it with [`events`] (server-sent events, the LLM APIs)
/// or line by line (Ollama's NDJSON).
pub fn post_json(url: &str, headers: &[(&str, &str)], body: &impl serde::Serialize) -> Result<Response> {
    post_json_within(url, headers, body, POST_IDLE)
}

/// `post_json` for a server that answers sooner, or not at all.
pub fn post_json_within(url: &str, headers: &[(&str, &str)], body: &impl serde::Serialize, idle: Duration) -> Result<Response> {
    let body = serde_json::to_vec(body)?;
    let mut all = headers.to_vec();
    all.push(("Content-Type", "application/json"));
    send("POST", url, &all, &body, idle)
}

/// POSTs raw bytes with the caller's own Content-Type (Sentry envelopes).
pub fn post(url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<Response> {
    send("POST", url, headers, body, POST_IDLE)
}

/// POSTs `fields` as `application/x-www-form-urlencoded` (OAuth token endpoints).
pub fn post_form(url: &str, headers: &[(&str, &str)], fields: &[(&str, &str)]) -> Result<Response> {
    let body = fields.iter().map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v))).collect::<Vec<_>>().join("&");
    let mut all = headers.to_vec();
    all.push(("Content-Type", "application/x-www-form-urlencoded"));
    send("POST", url, &all, body.as_bytes(), GET_IDLE)
}

/// Escapes everything but the unreserved characters, as query values and form fields need.
pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The reverse, for the query of a redirect; `+` is a space in a query. Bad escapes stay as they are.
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() && bytes[i + 1].is_ascii_hexdigit() && bytes[i + 2].is_ascii_hexdigit() => {
                out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn send(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8], idle: Duration) -> Result<Response> {
    send_shown(method, url, headers, body, idle, None)
}

/// Follows redirects itself, so each server on the way stands in the connection log and offline mode holds for all of
/// them. Only a GET is sent on; another server gets none of the caller's headers but the ones about the file.
fn send_shown(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8], idle: Duration, shown: Option<&str>) -> Result<Response> {
    let (mut url, mut headers) = (url.to_string(), headers.to_vec());
    for _ in 0..10 {
        let response = send_once(method, &url, &headers, body, idle, shown)?;
        let Some(location) = response.header("Location").filter(|_| method == "GET" && matches!(response.status, 301 | 302 | 303 | 307 | 308)) else {
            return Ok(response);
        };
        let (from, next) = (Target::parse(&url)?, Target::parse(&url)?.follow(location));
        let to = Target::parse(&next)?;
        if (from.https && !to.https) || from.loopback != to.loopback {
            bail!("{} ({} → {})", t("The server sends on to an address that is not safe.", "Der Server leitet an eine Adresse weiter, die nicht sicher ist."), from.host, to.host);
        }
        if (from.host, from.port) != (to.host, to.port) {
            headers.retain(|(name, _)| ["Range", "If-Range", "Accept"].iter().any(|n| n.eq_ignore_ascii_case(name)));
        }
        url = next;
    }
    bail!(t("The server sends on in circles.", "Der Server leitet im Kreis weiter."))
}

fn send_once(method: &str, url: &str, headers: &[(&str, &str)], body: &[u8], idle: Duration, shown: Option<&str>) -> Result<Response> {
    let target = Target::parse(url)?;
    let path = shown.unwrap_or(&target.path);
    if target.loopback {
        // This computer: never in the connection log, and waiting for the built-in model's server polls until
        // it listens, so its failures are no news either.
        return backend::send(method, &target, headers, body, idle);
    }
    if blocked() || is_offline() && !has_models(target.host) {
        journal::record(method, target.host, path, "offline");
        return Err(Offline.into());
    }
    let sent = backend::send(method, &target, headers, body, idle);
    match &sent {
        Ok(response) => journal::record(method, target.host, path, &response.status.to_string()),
        Err(e) => {
            log::warn!("{method} {}{} failed: {e:#}", target.host, loggable(path));
            journal::record(method, target.host, path, "error");
        }
    }
    sent
}

/// The URL without query and fragment, for the log: some APIs (Gemini) put the key into the query.
pub(crate) fn loggable(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// What the backends need from a URL. Own parser, because WinHTTP wants host, port and path apart and
/// both backends need to know whether the host is this computer.
struct Target<'a> {
    #[cfg_attr(windows, allow(dead_code))] // reqwest takes the whole URL, WinHTTP the parts
    url: &'a str,
    https: bool,
    host: &'a str,
    port: u16,
    /// Path and query, at least "/".
    path: String,
    loopback: bool,
}

impl<'a> Target<'a> {
    /// The address a `Location` header means, seen from here.
    fn follow(&self, location: &str) -> String {
        let scheme = if self.https { "https" } else { "http" };
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.to_string() };
        match location {
            l if l.starts_with("//") => format!("{scheme}:{l}"),
            l if l.starts_with('/') => format!("{scheme}://{host}:{}{l}", self.port),
            l if l.split(['/', '?']).next().is_some_and(|start| start.ends_with(':')) => l.to_string(),
            l => format!("{scheme}://{host}:{}{}/{l}", self.port, loggable(&self.path).rsplit_once('/').map_or("", |(dir, _)| dir)),
        }
    }

    fn parse(url: &'a str) -> Result<Self> {
        let invalid = || anyhow::anyhow!("{} {}", t("Not a web address:", "Keine Webadresse:"), loggable(url));
        let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
        let (https, rest) = if lower.starts_with("https://") {
            (true, &url[8..])
        } else if lower.starts_with("http://") {
            (false, &url[7..])
        } else {
            return Err(invalid());
        };
        let rest = rest.split('#').next().unwrap_or(rest);
        let (authority, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        // user:password@host would end up in logs and proxies; nothing in the app needs it.
        if authority.is_empty() || authority.contains('@') {
            return Err(invalid());
        }
        let (host, port) = match authority.strip_prefix('[') {
            Some(v6) => {
                let (host, after) = v6.split_once(']').ok_or_else(invalid)?;
                (host, after.strip_prefix(':'))
            }
            None => match authority.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            },
        };
        let port = match port {
            Some(p) => p.parse().map_err(|_| invalid())?,
            None if https => 443,
            None => 80,
        };
        let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
        let loopback = host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        Ok(Self { url, https, host, port, path, loopback })
    }
}

/// One server-sent event. `event` is empty when the server names none (OpenAI); several `data:` lines are joined
/// with a newline, as the spec says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Event {
    pub event: String,
    pub data: String,
}

/// Reads a `text/event-stream` body event by event. Check your cancel flag between events.
pub fn events<R: Read>(body: R) -> Events<R> {
    Events { lines: BufReader::new(body).lines() }
}

pub struct Events<R> {
    lines: io::Lines<BufReader<R>>,
}

impl<R: Read> Iterator for Events<R> {
    type Item = io::Result<Event>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut event = Event::default();
        let mut has_data = false;
        loop {
            let line = match self.lines.next() {
                Some(Ok(line)) => line,
                Some(Err(e)) => return Some(Err(e)),
                // A stream cut after its last data line still delivers that event.
                None => return has_data.then_some(Ok(event)),
            };
            let line = line.strip_suffix('\r').unwrap_or(&line);
            if line.is_empty() {
                if has_data {
                    return Some(Ok(event));
                }
                event.event.clear();
                continue;
            }
            if line.starts_with(':') {
                continue; // comment, often a keep-alive
            }
            let (field, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => event.event = value.to_string(),
                "data" => {
                    if has_data {
                        event.data.push('\n');
                    }
                    event.data.push_str(value);
                    has_data = true;
                }
                _ => {} // id, retry: not needed for one-shot LLM streams
            }
        }
    }
}

/// A tiny HTTP/1.1 server on 127.0.0.1 for tests, so nothing needs the internet.
#[cfg(test)]
pub(crate) mod test_server {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    pub struct Request {
        pub head: String,
        pub body: Vec<u8>,
    }

    impl Request {
        pub fn header(&self, name: &str) -> Option<&str> {
            self.head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim())
        }
    }

    /// Serves until the test process ends; `answer` returns the raw response, which is written and the
    /// connection closed (a short answer simulates a connection that breaks off).
    pub fn serve(answer: impl Fn(&Request) -> Vec<u8> + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(&stream);
                let mut head = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    head.push_str(&line);
                }
                let mut request = Request { head, body: Vec::new() };
                let len = request.header("Content-Length").and_then(|l| l.parse().ok()).unwrap_or(0);
                request.body.resize(len, 0);
                let _ = reader.read_exact(&mut request.body);
                let _ = (&stream).write_all(&answer(&request));
            }
        });
        url
    }

    pub fn respond(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
        let head = format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        [head.as_bytes(), body].concat()
    }

    /// A file with Range support, as GitHub and Hugging Face serve one.
    pub fn file(request: &Request, body: &[u8]) -> Vec<u8> {
        let len = body.len();
        let start = request.header("Range").and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok());
        match start {
            Some(s) if s >= len => respond("416 Range Not Satisfiable", &format!("Content-Range: bytes */{len}\r\n"), b""),
            Some(s) => respond("206 Partial Content", &format!("Content-Range: bytes {s}-{}/{len}\r\n", len - 1), &body[s..]),
            None => respond("200 OK", "", body),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_server::{respond, serve};
    use super::*;

    #[test]
    fn parses_what_the_app_calls() {
        let t = Target::parse("https://huggingface.co/a/resolve/b/model.onnx").unwrap();
        assert!(t.https && !t.loopback);
        assert_eq!((t.host, t.port, t.path.as_str()), ("huggingface.co", 443, "/a/resolve/b/model.onnx"));

        let t = Target::parse("http://127.0.0.1:8080/v1/chat?stream=1#x").unwrap();
        assert!(!t.https && t.loopback);
        assert_eq!((t.host, t.port, t.path.as_str()), ("127.0.0.1", 8080, "/v1/chat?stream=1"));

        let t = Target::parse("HTTP://LocalHost:11434").unwrap();
        assert!(t.loopback);
        assert_eq!((t.port, t.path.as_str()), (11434, "/"));

        let t = Target::parse("http://[::1]:9/x").unwrap();
        assert_eq!((t.host, t.port, t.loopback), ("::1", 9, true));

        let t = Target::parse("https://license.noforgetti.com?id=1").unwrap();
        assert_eq!(t.path, "/?id=1");

        for bad in ["ftp://x", "https://", "https://user:pw@host/", "http://host:99999/", "localhost:80"] {
            assert!(Target::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(loggable("https://g.googleapis.com/v1/m?key=SECRET"), "https://g.googleapis.com/v1/m");
    }

    #[test]
    fn redirects_are_followed_here_and_keep_secrets_at_home() {
        let far = serve(|r| respond("200 OK", "", format!("{}|{}|{}", r.head.lines().next().unwrap(), r.header("Range").unwrap_or("-"), r.header("X-Key").unwrap_or("-")).as_bytes()));
        let there = far.clone();
        let near = serve(move |r| match r.head.split(' ').nth(1).unwrap() {
            "/a/start" => respond("302 Found", "Location: next?x=1\r\n", b""),
            "/a/next?x=1" => respond("301 Moved Permanently", &format!("Location: {there}/file\r\n"), r.header("X-Key").unwrap_or("-").as_bytes()),
            "/out" => respond("302 Found", "Location: https://example.invalid/\r\n", b""),
            _ => respond("307 Temporary Redirect", "Location: /loop\r\n", b""),
        });
        let headers = [("Range", "bytes=5-"), ("X-Key", "secret")];
        assert_eq!(get(&format!("{near}/a/start"), &headers).unwrap().text().unwrap(), "GET /file HTTP/1.1|bytes=5-|-");
        assert!(get(&format!("{near}/out"), &[]).is_err(), "from this computer to the internet");
        assert!(get(&format!("{near}/loop"), &[]).is_err());
        // What was posted goes to nobody else.
        assert_eq!(post(&format!("{near}/loop"), &[], b"text").unwrap().status, 307);

        let at = Target::parse("https://a.example/dir/file?q=1").unwrap();
        assert_eq!(at.follow("//b.example/x"), "https://b.example/x");
        assert_eq!(at.follow("/x?u=http://c/"), "https://a.example:443/x?u=http://c/");
        assert_eq!(at.follow("x?u=http://c/"), "https://a.example:443/dir/x?u=http://c/");
        assert_eq!(at.follow("HTTP://b.example/"), "HTTP://b.example/");
    }

    #[test]
    fn reads_server_sent_events() {
        let stream = "event: message_start\r\ndata: {\"a\":1}\r\n\r\n: ping\n\ndata: one\ndata:two\n\ndata: [DONE]";
        let got: Vec<Event> = events(stream.as_bytes()).map(Result::unwrap).collect();
        assert_eq!(
            got,
            [
                Event { event: "message_start".into(), data: "{\"a\":1}".into() },
                Event { event: "".into(), data: "one\ntwo".into() },
                Event { event: "".into(), data: "[DONE]".into() },
            ]
        );
    }

    #[test]
    fn offline_mode_blocks_the_internet_but_not_this_computer() {
        let local = serve(|_| respond("200 OK", "", b"hi"));
        set_offline(true);
        let remote = get("https://example.invalid/", &[]);
        let here = get(&local, &[]);
        set_offline(false);
        assert!(remote.err().is_some_and(|e| e.is::<Offline>()));
        assert_eq!(here.unwrap().text().unwrap(), "hi");
    }

    #[test]
    fn a_click_on_a_model_opens_only_the_way_to_the_models() {
        for (host, yes) in [("huggingface.co", true), ("us.aws.cdn.hf.co", true), ("release-assets.githubusercontent.com", true), ("GitHub.com", true),
            ("evilhuggingface.co", false), ("api.openai.com", false), ("license.noforgetti.com", false)] {
            assert_eq!(has_models(host), yes, "{host}");
        }
        set_offline(true);
        let (elsewhere, open, beside) = fetching_models(|| (get("https://example.invalid/", &[]), !blocked(), std::thread::spawn(blocked).join().unwrap()));
        let after = blocked();
        set_offline(false);
        assert!(elsewhere.err().is_some_and(|e| e.is::<Offline>()), "only the models' servers");
        assert!(open && beside && after, "only this thread, and only until it is done");
    }

    #[test]
    fn sends_headers_and_json_and_streams_the_answer() {
        let url = serve(|r| {
            let agent = r.header("User-Agent").unwrap_or_default().to_string();
            let echo = format!("data: {}\n\ndata: {}|{}|{}\n\n", agent, r.header("X-Key").unwrap_or_default(),
                r.header("Content-Type").unwrap_or_default(), String::from_utf8_lossy(&r.body));
            respond("200 OK", "Content-Type: text/event-stream\r\nX-Answer: yes\r\n", echo.as_bytes())
        });
        let response = post_json(&format!("{url}/v1/messages"), &[("X-Key", "k1")], &serde_json::json!({"q": "Wie war das Gespräch?"})).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.header("x-answer"), Some("yes"));
        let got: Vec<String> = events(response).map(|e| e.unwrap().data).collect();
        assert_eq!(got[0], USER_AGENT);
        assert_eq!(got[1], "k1|application/json|{\"q\":\"Wie war das Gespräch?\"}");
    }

    #[test]
    fn an_answer_arrives_while_it_is_written() {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (read, wait) = std::sync::mpsc::channel::<()>();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]).unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\ndata: one\n\n").unwrap();
            // The rest comes only once the first word has been read.
            let in_time = wait.recv_timeout(Duration::from_secs(5)).is_ok();
            stream.write_all(b"data: two\n\n").unwrap();
            in_time
        });
        let mut answer = events(get(&url, &[]).unwrap());
        assert_eq!(answer.next().unwrap().unwrap().data, "one");
        let _ = read.send(());
        assert_eq!(answer.next().unwrap().unwrap().data, "two");
        assert!(answer.next().is_none());
        assert!(server.join().unwrap(), "the first word came only with the last one");
    }

    #[test]
    fn percent_coding_round_trips() {
        let text = "a b&c=ü/~-_.";
        let encoded = percent_encode(text);
        assert_eq!(encoded, "a%20b%26c%3D%C3%BC%2F~-_.");
        assert_eq!(percent_decode(&encoded), text);
        assert_eq!(percent_decode("x+y%zz%4"), "x y%zz%4");
    }

    #[test]
    fn check_turns_errors_into_text() {
        let url = serve(|r| if r.head.starts_with("GET /missing") { respond("404 Not Found", "", b"") } else { respond("407 Proxy Authentication Required", "", b"") });
        let e = get(&format!("{url}/missing"), &[]).unwrap().check().err().unwrap();
        assert!(e.to_string().contains("404"), "{e}");
        let e = get(&url, &[]).unwrap().check().err().unwrap();
        assert!(e.to_string().contains("407"), "{e}");
    }
}
