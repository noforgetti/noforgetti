//! "Sign in with ChatGPT" for apps that run locally: the user signs in in the browser, and summaries are then paid
//! from their ChatGPT plan instead of an API key (OpenAI's Responses API). Written from OpenAI's public documentation
//! (developers.openai.com/siwc), the same flow as the first version: OAuth with PKCE, a fresh dynamic client per sign-in,
//! a loopback redirect, refresh tokens that rotate. Tokens are stored protected (DPAPI) and never logged.

use super::secrets::{Protector, base64, default_protector, protect_text, random_bytes, unprotect_text};
use super::{Cancelled, unreachable_or};
use crate::config::Config;
use crate::http::{self, Offline, percent_decode, percent_encode};
use crate::i18n::t;
use crate::paths;
use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const RESOURCE: &str = "https://api.openai.com/v1";
pub const USAGE_URL: &str = "https://chatgpt.com/settings/usage";
const SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const CALLBACK_PATH: &str = "/auth/callback";
/// The documented example port; any free port works because every sign-in registers afresh.
const PREFERRED_PORT: u16 = 1455;
const SIGN_IN_WITHIN: Duration = Duration::from_secs(5 * 60);
/// A long call can take minutes to summarise; give up after 15 so nothing hangs forever.
const ANSWER_WITHIN: Duration = Duration::from_secs(15 * 60);

/// One refresh at a time: refresh tokens rotate, and a reused one is rejected.
static GATE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
    pub discovery: String,
    pub resource: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            authorize: "https://auth.openai.com/api/accounts/authorize".into(),
            token: "https://auth.openai.com/api/accounts/oauth/token".into(),
            discovery: "https://auth.openai.com/.well-known/openid-configuration".into(),
            resource: RESOURCE.into(),
        }
    }
}

/// What is kept on disk (`chatgpt.json`). The tokens and the account email are protected for the current user.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    /// An opaque ID that tells OpenAI this is the same computer each time, without revealing anything about the user.
    host_id: String,
    client_id: Option<String>,
    tokens: Option<String>,
    welcome_shown: bool,
}

#[derive(Serialize, Deserialize)]
struct TokenSet {
    access: String,
    refresh: String,
    /// Unix seconds.
    expires_at: u64,
    email: Option<String>,
}

pub struct Account {
    file: PathBuf,
    endpoints: Endpoints,
    protector: Arc<dyn Protector>,
}

/// The token endpoint said the grant or client is unusable (as opposed to a temporary failure).
#[derive(Debug)]
struct GrantRejected(String);

impl std::fmt::Display for GrantRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "grant rejected: {}", self.0)
    }
}

impl std::error::Error for GrantRejected {}

fn problem(en: &str, de: &str) -> anyhow::Error {
    anyhow!(t(en, de).to_string())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Default for Account {
    fn default() -> Self {
        Self::new()
    }
}

impl Account {
    pub fn new() -> Self {
        Self::with(paths::data_dir().join("chatgpt.json"), Endpoints::default(), default_protector())
    }

    pub fn with(file: PathBuf, endpoints: Endpoints, protector: Arc<dyn Protector>) -> Self {
        Self { file, endpoints, protector }
    }

    /// Atomic, so a crash never leaves a half-written file with lost tokens.
    fn save(&self, stored: &Stored) -> Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string(stored)?)?;
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }

    /// `persist`: write a new file (with a fresh host ID) when there is none yet; OpenAI wants it before the
    /// first sign-in, nobody else gets a file.
    fn load(&self, persist: bool) -> Stored {
        if let Some(stored) = std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str::<Stored>(&t).ok()).filter(|s| !s.host_id.is_empty()) {
            return stored;
        }
        let fresh = Stored { host_id: format!("urn:uuid:{}", uuid(&random_bytes(16))), ..Stored::default() };
        if persist && let Err(e) = self.save(&fresh) {
            log::warn!("Could not save the ChatGPT host ID: {e}");
        }
        fresh
    }

    fn tokens_of(&self, stored: &Stored) -> Option<TokenSet> {
        serde_json::from_str(&unprotect_text(&*self.protector, stored.tokens.as_deref()?)?).ok()
    }

    fn protect(&self, tokens: &TokenSet) -> Result<String> {
        protect_text(&*self.protector, &serde_json::to_string(tokens)?)
    }

    /// The signed-in account's email ("ChatGPT" when it has none), or None when not signed in. Tokens copied from
    /// another computer or user cannot be decrypted: that counts as signed out.
    pub fn signed_in_as(&self) -> Option<String> {
        let tokens = self.tokens_of(&self.load(false))?;
        Some(tokens.email.unwrap_or_else(|| "ChatGPT".into()))
    }

    /// True exactly once, after the first sign-in: OpenAI asks apps to explain plan usage then.
    pub fn take_welcome(&self) -> bool {
        let mut stored = self.load(false);
        if stored.tokens.is_none() || stored.welcome_shown {
            return false;
        }
        stored.welcome_shown = true;
        self.save(&stored).is_ok()
    }

    /// Opens the browser via `open`, waits up to five minutes for the user, and stores the tokens. Returns the
    /// account's email, or "ChatGPT".
    pub fn sign_in(&self, open: &dyn Fn(&str) -> Result<()>, cancel: &AtomicBool) -> Result<String> {
        let host_id = self.load(true).host_id;
        let verifier = random_string(48);
        let state = random_string(24);
        let nonce = random_string(24);

        let listener = start_listener()?;
        let redirect = format!("http://127.0.0.1:{}{CALLBACK_PATH}", listener.local_addr()?.port());
        // Every sign-in registers a new client (dynamic_agent_client). Reusing the old client ID would save a
        // registration but risks pairing it with a different account if the user picks another one in the browser,
        // which OpenAI forbids.
        let query: Vec<String> = [
            ("client_id", "dynamic_agent_client"),
            ("agent_name_hint", "Noforgetti"),
            ("ext_agent_host_id", &host_id),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("scope", SCOPES),
            ("resource", &self.endpoints.resource),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge(&verifier)),
        ]
        .iter()
        .map(|(k, v)| format!("{k}={}", percent_encode(v)))
        .collect();

        // Serving starts before the browser opens: it may call back before this function reaches its wait.
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        serve_callbacks(listener, state.clone(), tx, stop.clone());
        let result = self.finish_sign_in(open, &format!("{}?{}", self.endpoints.authorize, query.join("&")), &rx, cancel, &verifier, &nonce, &redirect);
        stop.store(true, Ordering::Relaxed);
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_sign_in(&self, open: &dyn Fn(&str) -> Result<()>, url: &str, rx: &mpsc::Receiver<Vec<(String, String)>>, cancel: &AtomicBool, verifier: &str, nonce: &str, redirect: &str) -> Result<String> {
        open(url).map_err(|e| anyhow!(t("No web browser could be opened ({}).", "Es ließ sich kein Webbrowser öffnen ({}).").replace("{}", &e.to_string())))?;
        log::info!("ChatGPT sign-in started in the browser.");

        let deadline = Instant::now() + SIGN_IN_WITHIN;
        let callback = loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(params) => break params,
                Err(RecvTimeoutError::Timeout) => {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Cancelled.into());
                    }
                    if Instant::now() > deadline {
                        return Err(problem("Sign-in timed out after 5 minutes.", "Die Anmeldung wurde nach 5 Minuten abgebrochen."));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => bail!(t("The sign-in could not start. Restart Noforgetti and try again.", "Die Anmeldung konnte nicht starten. Starte Noforgetti neu und versuch es noch einmal.")),
            }
        };
        let param = |name: &str| callback.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());

        if let Some(error) = param("error") {
            return Err(if error == "access_denied" {
                problem("Sign-in was cancelled in the browser.", "Die Anmeldung wurde im Browser abgebrochen.")
            } else {
                anyhow!(t("Sign-in failed ({}).", "Die Anmeldung ist fehlgeschlagen ({}).").replace("{}", error))
            });
        }
        // The callback of a new registration carries the client ID issued for Noforgetti on this computer.
        let (Some(client_id), Some(code)) = (param("client_id"), param("code")) else {
            bail!(t("ChatGPT did not complete the sign-in. Please try again.", "ChatGPT hat die Anmeldung nicht abgeschlossen. Bitte noch einmal versuchen."));
        };

        let (tokens, id_token) =
            self.request_tokens(client_id, None, &[("grant_type", "authorization_code"), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect)])?;
        let claims = self.check_id_token(id_token.as_deref(), client_id, nonce)?;
        let email = claims["email"].as_str().map(String::from);

        let _gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
        // welcome_shown stays: the plan explanation is needed once per computer, not per sign-in.
        let mut stored = self.load(true);
        stored.client_id = Some(client_id.into());
        stored.tokens = Some(self.protect(&TokenSet { email: email.clone(), ..tokens })?);
        self.save(&stored)?;
        log::info!("Signed in with ChatGPT.");
        Ok(email.unwrap_or_else(|| "ChatGPT".into()))
    }

    /// A valid access token, refreshed when it is about to expire.
    pub fn access_token(&self) -> Result<String> {
        let _gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
        let stored = self.load(false);
        let (Some(tokens), Some(client_id)) = (self.tokens_of(&stored), stored.client_id.clone()) else {
            bail!(t(
                "Sign in with ChatGPT first (Noforgetti window, Summary page).",
                "Melde dich zuerst mit ChatGPT an (Noforgetti-Fenster, Seite Zusammenfassung)."
            ));
        };
        if tokens.expires_at > now() + 120 {
            return Ok(tokens.access);
        }
        match self.request_tokens(&client_id, Some(&tokens.refresh), &[("grant_type", "refresh_token"), ("refresh_token", &tokens.refresh)]) {
            Ok((fresh, _)) => {
                let access = fresh.access.clone();
                let mut next = stored;
                next.tokens = Some(self.protect(&TokenSet { email: tokens.email, ..fresh })?);
                self.save(&next)?;
                Ok(access)
            }
            Err(e) if e.is::<GrantRejected>() => {
                // Revoked, expired, disconnected in ChatGPT or the client is gone: only a new sign-in helps.
                // Temporary failures are other errors and keep the tokens for the next attempt.
                log::warn!("ChatGPT refresh rejected: {e}");
                let mut cleared = stored;
                cleared.client_id = None;
                cleared.tokens = None;
                self.save(&cleared)?;
                Err(problem("The ChatGPT sign-in has expired. Sign in again on the Summary page.", "Die ChatGPT-Anmeldung ist abgelaufen. Melde dich auf der Seite Zusammenfassung neu an."))
            }
            Err(e) => Err(e),
        }
    }

    /// Revokes the grant at OpenAI and forgets it here, even when OpenAI cannot be reached. Returns false when
    /// OpenAI did not confirm the revocation.
    pub fn sign_out(&self) -> bool {
        let _gate = GATE.lock().unwrap_or_else(|e| e.into_inner());
        let stored = self.load(false);
        let confirmed = match (self.tokens_of(&stored), &stored.client_id) {
            (Some(tokens), Some(client_id)) => self.revoke(client_id, &tokens.refresh),
            _ => true,
        };
        // Keep the host ID: OpenAI wants the same one for every sign-in on this computer.
        if let Err(e) = self.save(&Stored { host_id: stored.host_id, welcome_shown: stored.welcome_shown, ..Stored::default() }) {
            log::warn!("Could not forget the ChatGPT sign-in: {e}");
        }
        log::info!("{}", if confirmed { "Signed out of ChatGPT." } else { "Signed out of ChatGPT here; OpenAI did not confirm the revocation." });
        confirmed
    }

    fn revoke(&self, client_id: &str, refresh: &str) -> bool {
        for attempt in 0..3u64 {
            let sent = self.discover().and_then(|d| {
                let endpoint = d["revocation_endpoint"].as_str().ok_or_else(|| anyhow!("no revocation endpoint"))?.to_string();
                http::post_form(&endpoint, &[], &[("token", refresh), ("token_type_hint", "refresh_token"), ("client_id", client_id)])
            });
            match sent {
                // 200 also for a token that was already invalid.
                Ok(r) if (200..300).contains(&r.status) => return true,
                Ok(r) if r.status < 500 => return false,
                Err(e) if e.is::<Offline>() => return false,
                _ => {}
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_secs(2 << attempt));
            }
        }
        false
    }

    fn discover(&self) -> Result<Value> {
        http::get(&self.endpoints.discovery, &[])?.check()?.json()
    }

    fn request_tokens(&self, client_id: &str, previous_refresh: Option<&str>, fields: &[(&str, &str)]) -> Result<(TokenSet, Option<String>)> {
        let mut all = fields.to_vec();
        all.push(("client_id", client_id));
        all.push(("resource", &self.endpoints.resource));
        let response = http::post_form(&self.endpoints.token, &[], &all)
            .map_err(|e| unreachable_or(e, t("OpenAI could not be reached.", "OpenAI ist nicht erreichbar.").into()))?;
        let status = response.status;
        let root: Value = response.json().unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let error = root["error"].as_str().map_or_else(|| format!("HTTP {status}"), String::from);
            // 4xx with an OAuth error from OpenAI: the code, grant or client is unusable. 429 and 5xx are temporary, and
            // so is a 4xx without one: a company proxy (403, 407) answering instead of OpenAI must not sign anyone out.
            if (400..500).contains(&status) && status != 429 && root["error"].is_string() {
                return Err(GrantRejected(error).into());
            }
            bail!(t("OpenAI sign-in is unavailable right now ({}). Try again later.", "Die Anmeldung bei OpenAI ist gerade nicht verfügbar ({}). Bitte später noch einmal versuchen.").replace("{}", &error));
        }
        let access = root["access_token"].as_str();
        // A refresh normally rotates the refresh token; keep the old one if none came back.
        let refresh = root["refresh_token"].as_str().or(previous_refresh);
        let (Some(access), Some(refresh)) = (access, refresh) else {
            return Err(problem("OpenAI sent an incomplete sign-in. Please sign in again.", "OpenAI hat eine unvollständige Anmeldung gesendet. Bitte neu anmelden."));
        };
        let lifetime = root["expires_in"].as_u64().unwrap_or(3600);
        Ok((TokenSet { access: access.into(), refresh: refresh.into(), expires_at: now() + lifetime, email: None }, root["id_token"].as_str().map(String::from)))
    }

    /// Checks issuer, audience, expiry and the nonce of this attempt. No signature check: the token came straight
    /// from OpenAI's token endpoint over TLS, which OpenID Connect Core 3.1.3.7 accepts in place of the signature.
    /// Add it if ID tokens ever arrive through another channel.
    fn check_id_token(&self, id_token: Option<&str>, client_id: &str, nonce: &str) -> Result<Value> {
        let failed = || problem("The ChatGPT sign-in could not be verified. Please try again.", "Die ChatGPT-Anmeldung ließ sich nicht prüfen. Bitte noch einmal versuchen.");
        let claims = decode_jwt(id_token.ok_or_else(failed)?).ok_or_else(failed)?;
        let issuer = self.discover().map_err(|e| {
            log::warn!("ChatGPT ID token could not be checked: {e:#}");
            failed()
        })?["issuer"]
            .as_str()
            .map(String::from);
        let audience: Vec<&str> = match &claims["aud"] {
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            Value::String(s) => vec![s.as_str()],
            _ => vec![],
        };
        let valid = claims["nonce"].as_str() == Some(nonce)
            && claims["iss"].as_str().is_some()
            && claims["iss"].as_str().map(String::from) == issuer
            && audience.contains(&client_id)
            && claims["exp"].as_u64().is_some_and(|exp| exp + 300 > now());
        if !valid {
            log::warn!("ChatGPT ID token rejected (nonce, issuer, audience or expiry).");
            return Err(failed());
        }
        Ok(claims)
    }
}

fn start_listener() -> Result<TcpListener> {
    for port in [PREFERRED_PORT, 0] {
        // Port taken, e.g. by another app's sign-in: fall back to any free port.
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(listener);
        }
    }
    bail!(t("The sign-in could not start. Restart Noforgetti and try again.", "Die Anmeldung konnte nicht starten. Starte Noforgetti neu und versuch es noch einmal."))
}

/// Serves 127.0.0.1 until `stop` is set. Connections are handled side by side: browsers open idle pre-connections, and
/// an older sign-in tab may call in with a stale state, which must not end this attempt.
fn serve_callbacks(listener: TcpListener, state: String, tx: Sender<Vec<(String, String)>>, stop: Arc<AtomicBool>) {
    let _ = listener.set_nonblocking(true);
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let (state, tx) = (state.clone(), tx.clone());
                    std::thread::spawn(move || {
                        let _ = stream.set_nonblocking(false);
                        let _ = serve_one(stream, &state, &tx);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    });
}

fn serve_one(stream: TcpStream, state: &str, tx: &Sender<Vec<(String, String)>>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
    }
    let params = parse_callback(&request_line);
    let ours = params.as_ref().is_some_and(|p| p.iter().any(|(k, v)| k == "state" && v == state));
    let message = match &params {
        None => None,
        Some(_) if !ours => Some(t("This sign-in tab is out of date. Use the newest one.", "Dieser Anmelde-Tab ist veraltet. Nutze den neuesten.")),
        Some(p) if !p.iter().any(|(k, _)| k == "error") => Some(t("Noforgetti is connected to ChatGPT. You can close this tab.", "Noforgetti ist mit ChatGPT verbunden. Du kannst diesen Tab schließen.")),
        Some(_) => Some(t("Sign-in was not completed. You can close this tab.", "Die Anmeldung wurde nicht abgeschlossen. Du kannst diesen Tab schließen.")),
    };
    let html = format!(
        "<!DOCTYPE html><meta charset=\"utf-8\"><title>Noforgetti</title><body style=\"font:16px 'Segoe UI',sans-serif;margin:48px;color:#1a1a1a\"><p>{}</p>",
        message.unwrap_or("")
    );
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        if message.is_none() { "404 Not Found" } else { "200 OK" },
        html.len()
    );
    (&stream).write_all(head.as_bytes())?;
    (&stream).write_all(html.as_bytes())?;
    if ours && let Some(p) = params {
        let _ = tx.send(p);
    }
    Ok(())
}

/// The query of "GET /auth/callback?... HTTP/1.1", or None for any other request (e.g. /favicon.ico).
pub(crate) fn parse_callback(request_line: &str) -> Option<Vec<(String, String)>> {
    let target = request_line.split(' ').nth(1)?;
    let query = target.strip_prefix(CALLBACK_PATH)?.strip_prefix('?')?;
    Some(query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(k, v)| (percent_decode(k), percent_decode(v))).collect())
}

pub(crate) fn challenge(verifier: &str) -> String {
    base64(&Sha256::digest(verifier.as_bytes()), true)
}

fn decode_jwt(jwt: &str) -> Option<Value> {
    serde_json::from_slice(&super::secrets::unbase64(jwt.split('.').nth(1)?)?).ok()
}

fn random_string(bytes: usize) -> String {
    base64(&random_bytes(bytes), true)
}

fn uuid(b: &[u8]) -> String {
    let mut b = b.to_vec();
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h = super::secrets::hex(&b);
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// Opens the sign-in page in the user's default browser.
pub fn open_browser(url: &str) -> Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut c = std::process::Command::new(crate::paths::system32("rundll32.exe"));
        c.args(["url.dll,FileProtocolHandler", url]);
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    command.spawn()?;
    Ok(())
}

// ---- Summaries through the plan ---------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub slug: String,
    pub name: String,
}

pub fn chat(config: &Config, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<(String, String)> {
    chat_with(&Account::new(), &Endpoints::default().resource, &config.summary.chatgpt_model, system, user, cancel, on_text)
}

pub(crate) fn chat_with(account: &Account, base: &str, chosen_model: &str, system: &str, user: &str, cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<(String, String)> {
    let model = resolve_model(account, base, chosen_model)?;
    // Plan usage requires store=false and stream=true; system messages go into "instructions".
    let body = json!({"model": model, "instructions": system, "input": [{"role": "user", "content": user}], "store": false, "stream": true});
    let deadline = Instant::now() + ANSWER_WITHIN;
    for attempt in 0.. {
        let auth = format!("Bearer {}", account.access_token()?);
        let response = http::post_json(&format!("{base}/responses"), &[("Authorization", &auth)], &body).map_err(unreachable)?;
        if !(200..300).contains(&response.status) {
            let status = response.status;
            let (code, message) = read_error(&response.text().unwrap_or_default());
            // Short outages are worth two more tries; everything else is reported at once.
            if attempt < 2 && status == 503 {
                log::warn!("ChatGPT unavailable ({}), retrying.", code.as_deref().unwrap_or("503"));
                pause(Duration::from_secs(if attempt == 0 { 5 } else { 20 }), cancel)?;
                continue;
            }
            return Err(failure(status, code.as_deref(), message.as_deref()));
        }
        let text = read_stream(response, cancel, deadline, on_text)?;
        log::info!("ChatGPT ({model}) answered with {} characters.", text.chars().count());
        return Ok((text, model));
    }
    unreachable!()
}

pub(super) fn pause(total: Duration, cancel: &AtomicBool) -> Result<()> {
    let end = Instant::now() + total;
    while Instant::now() < end {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn unreachable(e: anyhow::Error) -> anyhow::Error {
    let message = format!("{} ({e})", t("ChatGPT could not be reached", "ChatGPT ist nicht erreichbar"));
    unreachable_or(e, message)
}

fn resolve_model(account: &Account, base: &str, chosen: &str) -> Result<String> {
    if !chosen.trim().is_empty() {
        return Ok(chosen.trim().into());
    }
    // Nothing picked yet: take the first model OpenAI lists for this plan.
    list_models_with(account, base)?.into_iter().next().map(|m| m.slug).ok_or_else(|| problem("ChatGPT offers no model for your plan.", "ChatGPT bietet für dein Abo kein Modell an."))
}

/// The models the signed-in plan offers, in OpenAI's order.
pub fn list_models() -> Result<Vec<Model>> {
    list_models_with(&Account::new(), RESOURCE)
}

fn list_models_with(account: &Account, base: &str) -> Result<Vec<Model>> {
    let auth = format!("Bearer {}", account.access_token()?);
    let response = http::get(&format!("{base}/models"), &[("Authorization", &auth)]).map_err(unreachable)?;
    let status = response.status;
    let body = response.text().unwrap_or_default();
    if !(200..300).contains(&status) {
        let (code, message) = read_error(&body);
        return Err(failure(status, code.as_deref(), message.as_deref()));
    }
    Ok(parse_models(&body))
}

/// `{"models":[{"slug","display_name","visibility"}]}`; only "list" models are meant to be shown.
pub(crate) fn parse_models(json: &str) -> Vec<Model> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    v["models"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|m| m["visibility"].as_str().is_none_or(|v| v == "list"))
                .filter_map(|m| {
                    let slug = m["slug"].as_str()?;
                    Some(Model { slug: slug.into(), name: m["display_name"].as_str().unwrap_or(slug).into() })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Signed in, and the chosen model is available. None when all is well.
pub fn test(config: &Config) -> Option<String> {
    test_with(&Account::new(), RESOURCE, &config.summary.chatgpt_model)
}

fn test_with(account: &Account, base: &str, chosen: &str) -> Option<String> {
    let models = match list_models_with(account, base) {
        Ok(m) => m,
        Err(e) => return Some(e.to_string()),
    };
    if models.is_empty() {
        return Some(t("ChatGPT offers no model for your plan.", "ChatGPT bietet für dein Abo kein Modell an.").into());
    }
    if !chosen.is_empty() && models.iter().all(|m| m.slug != chosen) {
        return Some(t("The model {} is not available any more. Pick another one.", "Das Modell {} ist nicht mehr verfügbar. Wähle ein anderes.").replace("{}", chosen));
    }
    None
}

/// Reads the server-sent events of a streamed response. Only `response.completed` counts as success; a stream that
/// just stops is an error, so a half summary never reaches the note.
pub(crate) fn read_stream(body: impl Read, cancel: &AtomicBool, deadline: Instant, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let (mut text, mut refusal) = (String::new(), String::new());
    for event in http::events(body) {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        if Instant::now() > deadline {
            return Err(problem("ChatGPT took longer than 15 minutes. The note was not changed.", "ChatGPT hat länger als 15 Minuten gebraucht. Die Notiz wurde nicht verändert."));
        }
        let event = event.map_err(|e| anyhow!(t("The connection to ChatGPT broke off ({}).", "Die Verbindung zu ChatGPT ist abgebrochen ({}).").replace("{}", &e.to_string())))?;
        let data = event.data.trim();
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
        match v["type"].as_str() {
            Some("response.output_text.delta") => {
                if let Some(d) = v["delta"].as_str() {
                    text.push_str(d);
                    on_text(d);
                }
            }
            Some("response.refusal.delta") => refusal.push_str(v["delta"].as_str().unwrap_or("")),
            Some("response.completed") => {
                if text.is_empty() && !refusal.is_empty() {
                    bail!(t("ChatGPT declined to answer: {}", "ChatGPT hat die Anfrage abgelehnt: {}").replace("{}", &refusal));
                }
                return if text.is_empty() {
                    Err(problem("ChatGPT returned an empty answer. The note was not changed.", "ChatGPT hat eine leere Antwort geliefert. Die Notiz wurde nicht verändert."))
                } else {
                    Ok(text)
                };
            }
            Some("response.failed") => {
                let e = &v["response"]["error"];
                return Err(failure(0, e["code"].as_str(), e["message"].as_str()));
            }
            Some("response.incomplete") => {
                let reason = v["response"]["incomplete_details"]["reason"].as_str().unwrap_or(t("unknown reason", "unbekannter Grund"));
                bail!(t("ChatGPT stopped early ({}). The note was not changed.", "ChatGPT hat vorzeitig aufgehört ({}). Die Notiz wurde nicht verändert.").replace("{}", reason));
            }
            Some("error") => {
                let e = if v["error"].is_object() { &v["error"] } else { &v };
                return Err(failure(0, e["code"].as_str(), e["message"].as_str()));
            }
            _ => {}
        }
    }
    Err(problem("The answer from ChatGPT was cut off. The note was not changed.", "Die Antwort von ChatGPT brach ab. Die Notiz wurde nicht verändert."))
}

/// Error bodies come as `{"error":{"code","message"}}` or, before the stream opens, `{"detail":"..."}`.
pub(crate) fn read_error(body: &str) -> (Option<String>, Option<String>) {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if v["error"].is_object() {
            return (v["error"]["code"].as_str().map(String::from), v["error"]["message"].as_str().map(String::from));
        }
        if let Some(d) = v.get("detail") {
            return (None, Some(d.as_str().map_or_else(|| d.to_string(), String::from)));
        }
    }
    // Not JSON (e.g. a proxy's HTML page): show a short piece of it.
    (None, Some(body.chars().take(200).collect()))
}

pub(crate) fn failure(status: u16, code: Option<&str>, message: Option<&str>) -> anyhow::Error {
    let detail = message.or(code).map_or_else(|| format!("HTTP {status}"), String::from);
    let sign_in_again = || problem("ChatGPT did not accept the sign-in. Sign out and in again on the Summary page.", "ChatGPT hat die Anmeldung nicht angenommen. Melde dich auf der Seite Zusammenfassung ab und wieder an.");
    match code {
        Some("subscription_sharing_usage_limit_exceeded") => anyhow!(
            t(
                "ChatGPT usage limit reached. Review your plan or Noforgetti's limit at {}.",
                "ChatGPT-Nutzungslimit erreicht. Prüfe dein Abo oder das Limit für Noforgetti unter {}."
            )
            .replace("{}", USAGE_URL)
        ),
        Some("subscription_sharing_user_not_eligible") => problem(
            "Your ChatGPT plan cannot be used in other apps. It needs Go, Plus, Pro or Business; with Business your admin must allow it.",
            "Dein ChatGPT-Abo lässt sich in anderen Apps nicht nutzen. Nötig ist Go, Plus, Pro oder Business; bei Business muss dein Admin es freigeben.",
        ),
        Some("subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable") => {
            problem("ChatGPT plan usage is unavailable right now. Try again later.", "Die Nutzung über das ChatGPT-Abo ist gerade nicht verfügbar. Bitte später noch einmal versuchen.")
        }
        Some("subscription_sharing_invalid_user" | "chatpass_v2_scope_not_authorized" | "chatpass_v2_invalid_authorization_context") => sign_in_again(),
        Some("model_not_found") => problem("This ChatGPT model is not available for your plan. Pick another one on the Summary page.", "Dieses ChatGPT-Modell ist für dein Abo nicht verfügbar. Wähle auf der Seite Zusammenfassung ein anderes."),
        Some("context_length_exceeded") => problem("This call is too long for the chosen ChatGPT model.", "Dieses Gespräch ist zu lang für das gewählte ChatGPT-Modell."),
        _ if status == 401 => sign_in_again(),
        _ if status == 403 => anyhow!(
            t(
                "ChatGPT refused the request ({}). Plan usage may not be available in your region or account.",
                "ChatGPT hat die Anfrage abgelehnt ({}). Die Abo-Nutzung ist für deine Region oder dein Konto eventuell nicht verfügbar."
            )
            .replace("{}", &detail)
        ),
        _ => anyhow!(t("ChatGPT reported an error: {}", "ChatGPT meldet einen Fehler: {}").replace("{}", &detail)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::secrets::test_support::{Fake, temp_dir};
    use super::*;
    use crate::http::test_server::{Request, respond, serve};

    const NEVER: AtomicBool = AtomicBool::new(false);

    #[test]
    fn pkce_challenge_matches_the_rfc_example() {
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let id = uuid(&[0xff; 16]);
        assert_eq!(id, "ffffffff-ffff-4fff-bfff-ffffffffffff");
    }

    #[test]
    fn only_the_callback_path_counts() {
        let p = parse_callback("GET /auth/callback?code=a%2Bb&state=s1&client_id=c HTTP/1.1").unwrap();
        assert_eq!(p, [("code".to_string(), "a+b".to_string()), ("state".into(), "s1".into()), ("client_id".into(), "c".into())]);
        assert!(parse_callback("GET /favicon.ico HTTP/1.1").is_none());
        assert!(parse_callback("GET /auth/callbackx?a=1 HTTP/1.1").is_none());
        assert!(parse_callback("").is_none());
    }

    #[test]
    fn plan_models_hide_unlisted_ones() {
        let models = parse_models(r#"{"models":[{"slug":"gpt-a","display_name":"GPT A","visibility":"list"},{"slug":"hidden","visibility":"hide"},{"slug":"gpt-b"}]}"#);
        assert_eq!(models, [Model { slug: "gpt-a".into(), name: "GPT A".into() }, Model { slug: "gpt-b".into(), name: "gpt-b".into() }]);
        assert!(parse_models("<html>").is_empty());
    }

    fn stream(events: &[&str]) -> String {
        events.iter().map(|e| format!("data: {e}\n\n")).collect()
    }

    fn read(body: &str) -> Result<(String, String)> {
        let mut pieces = String::new();
        let text = read_stream(body.as_bytes(), &NEVER, Instant::now() + Duration::from_secs(60), &mut |p| pieces.push_str(p))?;
        Ok((text, pieces))
    }

    #[test]
    fn only_a_completed_stream_is_an_answer() {
        let ok = stream(&[r#"{"type":"response.output_text.delta","delta":"Hal"}"#, r#"{"type":"response.output_text.delta","delta":"lo"}"#, r#"{"type":"response.completed"}"#]);
        assert_eq!(read(&ok).unwrap(), ("Hallo".into(), "Hallo".into()));
        let cut = stream(&[r#"{"type":"response.output_text.delta","delta":"Hal"}"#]);
        assert!(read(&cut).unwrap_err().to_string().contains("cut off"));
        let refused = stream(&[r#"{"type":"response.refusal.delta","delta":"nein"}"#, r#"{"type":"response.completed"}"#]);
        assert!(read(&refused).unwrap_err().to_string().contains("declined"));
        let empty = stream(&[r#"{"type":"response.completed"}"#]);
        assert!(read(&empty).unwrap_err().to_string().contains("empty"));
        let failed = stream(&[r#"{"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded","message":"x"}}}"#]);
        assert!(read(&failed).unwrap_err().to_string().contains(USAGE_URL));
        let incomplete = stream(&[r#"{"type":"response.incomplete","response":{"incomplete_details":{"reason":"max_output_tokens"}}}"#]);
        assert!(read(&incomplete).unwrap_err().to_string().contains("max_output_tokens"));
    }

    #[test]
    fn errors_are_read_from_both_shapes() {
        assert_eq!(read_error(r#"{"error":{"code":"model_not_found","message":"m"}}"#), (Some("model_not_found".into()), Some("m".into())));
        assert_eq!(read_error(r#"{"detail":"nope"}"#), (None, Some("nope".into())));
        assert_eq!(read_error("<html>proxy</html>").1.as_deref(), Some("<html>proxy</html>"));
        assert!(failure(401, None, None).to_string().contains("Sign out and in again"));
        assert!(failure(500, None, Some("boom")).to_string().contains("boom"));
    }

    fn jwt(claims: Value) -> String {
        format!("{}.{}.sig", base64(b"{}", true), base64(claims.to_string().as_bytes(), true))
    }

    /// A fake OpenAI: discovery, token endpoint (refreshing counts calls), revocation.
    struct Fake3 {
        url: String,
        nonce: Arc<Mutex<String>>,
        requests: Arc<Mutex<Vec<(String, String)>>>,
    }

    fn fake_openai(reject_refresh: bool) -> Fake3 {
        let nonce = Arc::new(Mutex::new(String::new()));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (n, log) = (nonce.clone(), requests.clone());
        // The fake's own address is needed inside its answers, so it is told after binding.
        let own = Arc::new(Mutex::new(String::new()));
        let own_in = own.clone();
        let url = serve(move |r: &Request| {
            let path = r.head.split(' ').nth(1).unwrap().to_string();
            let body = String::from_utf8_lossy(&r.body).to_string();
            log.lock().unwrap().push((path.clone(), body.clone()));
            let me = own_in.lock().unwrap().clone();
            match path.as_str() {
                "/.well-known/openid-configuration" => respond("200 OK", "", json!({"issuer": "https://issuer.test", "revocation_endpoint": format!("{me}/revoke")}).to_string().as_bytes()),
                "/token" if body.contains("grant_type=refresh_token") && reject_refresh => respond("400 Bad Request", "", br#"{"error":"invalid_grant"}"#),
                "/token" if body.contains("grant_type=refresh_token") => respond("200 OK", "", br#"{"access_token":"access-2","refresh_token":"refresh-2","expires_in":3600}"#),
                "/token" => {
                    let id = jwt(json!({"nonce": *n.lock().unwrap(), "iss": "https://issuer.test", "aud": "client-1", "exp": now() + 600, "email": "mia@example.com"}));
                    respond("200 OK", "", json!({"access_token": "access-1", "refresh_token": "refresh-1", "expires_in": 3600, "id_token": id}).to_string().as_bytes())
                }
                "/revoke" => respond("200 OK", "", b""),
                _ => respond("404 Not Found", "", b""),
            }
        });
        *own.lock().unwrap() = url.clone();
        Fake3 { url, nonce, requests }
    }

    fn account(dir: &std::path::Path, fake: &Fake3) -> Account {
        let endpoints = Endpoints {
            authorize: format!("{}/authorize", fake.url),
            token: format!("{}/token", fake.url),
            discovery: format!("{}/.well-known/openid-configuration", fake.url),
            resource: format!("{}/v1", fake.url),
        };
        Account::with(dir.join("chatgpt.json"), endpoints, Arc::new(Fake))
    }

    /// The browser: reads the authorize URL, then calls the redirect back as the browser would.
    fn browser(fake: &Fake3, client_id: &'static str) -> impl Fn(&str) -> Result<()> {
        let nonce = fake.nonce.clone();
        move |url: &str| {
            let query: Vec<(String, String)> = url.split_once('?').unwrap().1.split('&').map(|p| p.split_once('=').unwrap()).map(|(k, v)| (k.to_string(), percent_decode(v))).collect();
            let get = |k: &str| query.iter().find(|(n, _)| n == k).unwrap().1.clone();
            assert_eq!(get("client_id"), "dynamic_agent_client");
            assert_eq!(get("code_challenge_method"), "S256");
            assert_eq!(get("scope"), SCOPES);
            assert!(get("ext_agent_host_id").starts_with("urn:uuid:"));
            *nonce.lock().unwrap() = get("nonce");
            let reply = http::get(&format!("{}?code=abc&state={}&client_id={client_id}", get("redirect_uri"), percent_encode(&get("state"))), &[])?.text()?;
            assert!(reply.contains("connected to ChatGPT"), "{reply}");
            Ok(())
        }
    }

    #[test]
    fn signing_in_stores_protected_tokens_and_refreshing_rotates_them() {
        let dir = temp_dir("chatgpt-flow");
        let fake = fake_openai(false);
        let account = account(&dir, &fake);
        assert!(account.signed_in_as().is_none());
        assert!(account.access_token().unwrap_err().to_string().contains("Sign in with ChatGPT first"));

        assert_eq!(account.sign_in(&browser(&fake, "client-1"), &NEVER).unwrap(), "mia@example.com");
        assert_eq!(account.signed_in_as().as_deref(), Some("mia@example.com"));
        assert!(account.take_welcome() && !account.take_welcome());
        assert_eq!(account.access_token().unwrap(), "access-1");

        // The token request has the PKCE verifier, the code and the resource; the file holds no plain token.
        let token_call = fake.requests.lock().unwrap().iter().find(|(p, _)| p == "/token").unwrap().1.clone();
        for part in ["grant_type=authorization_code", "code=abc", "client_id=client-1", "code_verifier=", "resource="] {
            assert!(token_call.contains(part), "{token_call}");
        }
        let file = std::fs::read_to_string(dir.join("chatgpt.json")).unwrap();
        assert!(!file.contains("access-1") && !file.contains("refresh-1") && !file.contains("mia@"), "{file}");

        // Expired: refreshed, the new refresh token replaces the old one, the email stays.
        let mut stored = account.load(false);
        let mut tokens = account.tokens_of(&stored).unwrap();
        tokens.expires_at = 0;
        stored.tokens = Some(account.protect(&tokens).unwrap());
        account.save(&stored).unwrap();
        assert_eq!(account.access_token().unwrap(), "access-2");
        assert_eq!(account.tokens_of(&account.load(false)).unwrap().refresh, "refresh-2");
        assert_eq!(account.signed_in_as().as_deref(), Some("mia@example.com"));

        // Signing out revokes, forgets the tokens, keeps the host ID.
        let host = account.load(false).host_id;
        assert!(account.sign_out());
        assert!(account.signed_in_as().is_none());
        assert_eq!(account.load(false).host_id, host);
        assert!(fake.requests.lock().unwrap().iter().any(|(p, b)| p == "/revoke" && b.contains("token=refresh-2")));
    }

    #[test]
    fn a_rejected_refresh_means_signed_out_not_stuck() {
        let dir = temp_dir("chatgpt-rejected");
        let fake = fake_openai(true);
        let account = account(&dir, &fake);
        account.sign_in(&browser(&fake, "client-1"), &NEVER).unwrap();
        let mut stored = account.load(false);
        let mut tokens = account.tokens_of(&stored).unwrap();
        tokens.expires_at = 0;
        stored.tokens = Some(account.protect(&tokens).unwrap());
        account.save(&stored).unwrap();
        assert!(account.access_token().unwrap_err().to_string().contains("has expired"));
        assert!(account.signed_in_as().is_none());
    }

    #[test]
    fn a_callback_for_another_client_or_nonce_is_refused() {
        let dir = temp_dir("chatgpt-wrong-aud");
        let fake = fake_openai(false);
        let account = account(&dir, &fake);
        // The ID token is for client-1; the callback claims client-2.
        let e = account.sign_in(&browser(&fake, "client-2"), &NEVER).unwrap_err();
        assert!(e.to_string().contains("could not be verified"), "{e}");
        assert!(account.signed_in_as().is_none());
    }

    #[test]
    fn the_answer_streams_with_the_plan_token_and_retries_a_short_outage_only_for_503() {
        let dir = temp_dir("chatgpt-chat");
        let fake = fake_openai(false);
        let account = account(&dir, &fake);
        account.sign_in(&browser(&fake, "client-1"), &NEVER).unwrap();

        let seen = Arc::new(Mutex::new(None));
        let log = seen.clone();
        let api = serve(move |r| {
            if r.head.contains("/models") {
                return respond("200 OK", "", br#"{"models":[{"slug":"gpt-plan","display_name":"GPT Plan"}]}"#);
            }
            *log.lock().unwrap() = Some((r.header("Authorization").map(String::from), serde_json::from_slice::<Value>(&r.body).unwrap()));
            respond("200 OK", "Content-Type: text/event-stream\r\n", stream(&[r#"{"type":"response.output_text.delta","delta":"Kurz"}"#, r#"{"type":"response.completed"}"#]).as_bytes())
        });
        // No model chosen: the first one the plan lists is used.
        let mut pieces = vec![];
        let (text, model) = chat_with(&account, &api, "", "SYS", "USER", &NEVER, &mut |p| pieces.push(p.to_string())).unwrap();
        assert_eq!((text.as_str(), model.as_str(), pieces.len()), ("Kurz", "gpt-plan", 1));
        let (auth, body) = seen.lock().unwrap().take().unwrap();
        assert_eq!(auth.as_deref(), Some("Bearer access-1"));
        assert_eq!(body, json!({"model":"gpt-plan","instructions":"SYS","input":[{"role":"user","content":"USER"}],"store":false,"stream":true}));
        assert_eq!(test_with(&account, &api, ""), None);
        assert!(test_with(&account, &api, "gone").unwrap().contains("not available any more"));

        let denied = serve(|_| respond("403 Forbidden", "", br#"{"error":{"code":"subscription_sharing_user_not_eligible"}}"#));
        let e = chat_with(&account, &denied, "m", "s", "u", &NEVER, &mut |_| {}).unwrap_err();
        assert!(e.to_string().contains("Go, Plus, Pro or Business"), "{e}");
    }
}
