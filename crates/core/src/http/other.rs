//! Everything but Windows: reqwest (blocking) with rustls, the OS trust store (platform verifier, so a company's
//! TLS inspection is trusted) and the system proxy. It reads only a manually set proxy, no PAC and no Kerberos at
//! the proxy; macOS PAC through CFNetwork is the add-on if a user needs it.

use super::{CONNECT_TIMEOUT, Response, Target, USER_AGENT};
use anyhow::{Result, anyhow};
use reqwest::blocking::Client;
use std::sync::OnceLock;
use std::time::Duration;

/// One client through the system proxy and one that never uses a proxy (this computer). Each keeps its
/// connections and a small runtime thread, so they live for the whole app.
fn client(direct: bool) -> Result<&'static Client> {
    static PROXIED: OnceLock<Result<Client, String>> = OnceLock::new();
    static DIRECT: OnceLock<Result<Client, String>> = OnceLock::new();
    let cell = if direct { &DIRECT } else { &PROXIED };
    let client = cell.get_or_init(|| {
        let builder = Client::builder().user_agent(USER_AGENT).connect_timeout(CONNECT_TIMEOUT).redirect(reqwest::redirect::Policy::none());
        let builder = if direct { builder.no_proxy() } else { builder };
        builder.build().map_err(|e| e.to_string())
    });
    client.as_ref().map_err(|e| anyhow!("{e}"))
}

pub(super) fn send(method: &str, target: &Target, headers: &[(&str, &str)], body: &[u8], idle: Duration) -> Result<Response> {
    let method = reqwest::Method::from_bytes(method.as_bytes())?;
    // Blocking reqwest applies the timeout to the wait for the headers and to each read of the body.
    let mut request = client(target.loopback)?.request(method, target.url).timeout(idle);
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
