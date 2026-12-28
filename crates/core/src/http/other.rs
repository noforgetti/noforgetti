//! Everything but Windows: reqwest (blocking) with rustls, the OS trust store (platform verifier, so a company's
//! TLS inspection is trusted) and the system proxy. It reads only a manually set proxy, no PAC and no Kerberos at
//! the proxy; macOS PAC through CFNetwork is the add-on if a user needs it.

use super::{CONNECT_TIMEOUT, Response, Target, USER_AGENT};
use anyhow::{Result, anyhow};
use reqwest::blocking::Client;
use std::sync::Mutex;
use std::time::Duration;

/// A client through the system proxy or one that never uses a proxy (this computer), for each patience one: only as a
/// setting of the client reqwest applies it to the wait for the headers and to each read of the body. Set on a request
/// it is a limit for the whole answer, and a large download would be cut off in the middle. Each keeps its connections
/// and a small runtime thread, so they live for the whole app; there is a handful of them.
fn client(direct: bool, idle: Duration) -> Result<Client> {
    static CLIENTS: Mutex<Vec<(bool, Duration, Client)>> = Mutex::new(Vec::new());
    let mut clients = CLIENTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((.., client)) = clients.iter().find(|(d, i, _)| (*d, *i) == (direct, idle)) {
        return Ok(client.clone());
    }
    let builder = Client::builder().user_agent(USER_AGENT).connect_timeout(CONNECT_TIMEOUT).timeout(idle).redirect(reqwest::redirect::Policy::none());
    let client = if direct { builder.no_proxy() } else { builder }.build()?;
    clients.push((direct, idle, client.clone()));
    Ok(client)
}

pub(super) fn send(method: &str, target: &Target, headers: &[(&str, &str)], body: &[u8], idle: Duration) -> Result<Response> {
    let method = reqwest::Method::from_bytes(method.as_bytes())?;
    let mut request = client(target.loopback, idle)?.request(method, target.url);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    if !body.is_empty() {
        request = request.body(body.to_vec());
    }
    // without_url: the full URL may carry a key in its query, and this text ends up in the log.
    let response = request.send().map_err(|e| anyhow!(e.without_url()))?;
    let status = response.status().as_u16();
    let headers = response.headers().iter().map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect();
    Ok(Response { status, headers, body: Box::new(response) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Answers one request with a piece every 100 ms, then says nothing more for a long time.
    fn slow(pieces: usize, promised: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {promised}\r\n\r\n").unwrap();
            for _ in 0..pieces {
                std::thread::sleep(Duration::from_millis(100));
                stream.write_all(b"x").unwrap();
            }
            std::thread::sleep(Duration::from_secs(20));
        });
        url
    }

    fn read(url: &str) -> std::io::Result<usize> {
        let mut answer = super::super::send("GET", url, &[], &[], Duration::from_millis(600)).unwrap();
        let mut all = Vec::new();
        answer.read_to_end(&mut all)
    }

    #[test]
    fn a_long_answer_is_not_cut_off_and_a_silent_one_is() {
        assert_eq!(read(&slow(20, 20)).unwrap(), 20, "two seconds in all, never silent for long");
        assert!(read(&slow(3, 20)).is_err(), "it went silent");
    }
}
