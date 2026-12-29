//! Updates: find a newer release, download it, prove it is ours, hand it over for installing.
//!
//! Each release publishes a small manifest (`latest.json`; betas `latest-beta.json`, found through the list
//! of GitHub releases). A download is only used when its SHA-256 matches the manifest and its ECDSA P-256
//! signature verifies against the public key compiled in (`docs/signing/noforgetti-update.pub.pem`), so a
//! forged manifest or a tampered file is never run. Replacing the running program is the desktop's job
//! (`install.rs`); this module only brings a verified file to disk.
//!
//! Stable versions look like `1.2.0`, betas like `1.3.0-beta.1`. The beta channel looks at both feeds and
//! takes the highest version that is newer than this one, so switching it off never downgrades: the next
//! stable release that is newer simply brings the user back.

use crate::download::{self, Progress};
use crate::i18n::t;
use crate::{http, paths};
use anyhow::{Result, bail, ensure};
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use serde_json::Value;
use std::cmp::Ordering;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const REPO: &str = "noforgetti/noforgetti";
const PUBLIC_KEY_PEM: &str = include_str!("../../../docs/signing/noforgetti-update.pub.pem");

/// A semantic version with pre-release, e.g. `1.3.0-beta.1`. Build metadata (`+abc`) is ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    pre: Vec<String>,
}

impl Version {
    /// Accepts a leading `v`, and `1.2` as `1.2.0`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, pre.split('.').map(str::to_string).collect()),
            None => (text, Vec::new()),
        };
        if pre.iter().any(|p: &String| p.is_empty()) {
            return None;
        }
        let mut numbers = [0u64; 3];
        let mut parts = core.split('.');
        for slot in &mut numbers {
            match parts.next() {
                Some(p) => *slot = p.parse().ok()?,
                None => break,
            }
        }
        if parts.next().is_some() {
            return None;
        }
        Some(Self { core: numbers, pre })
    }

    /// The version of this program.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("the package version is semver")
    }

    pub fn is_beta(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.core[0], self.core[1], self.core[2])?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre.join("."))?;
        }
        Ok(())
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
            // A release is newer than any of its pre-releases.
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                for (a, b) in self.pre.iter().zip(&other.pre) {
                    let order = match (a.parse::<u64>(), b.parse::<u64>()) {
                        (Ok(a), Ok(b)) => a.cmp(&b),
                        // Numbers come before words: beta.2 < beta.rc.
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        (Err(_), Err(_)) => a.cmp(b),
                    };
                    if order != Ordering::Equal {
                        return order;
                    }
                }
                self.pre.len().cmp(&other.pre.len())
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A published release that is newer than the running one.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: Version,
    pub url: String,
    pub sha256: String,
    /// Base64, IEEE P1363 (r||s), over the whole file followed by the version.
    pub signature: String,
    /// The changelog section; shown under "What's new?".
    pub notes: String,
}

/// Where the manifests live. The official feed is GitHub; tests point it at a local server.
#[derive(Clone, Debug)]
pub struct Feed {
    pub stable: String,
    /// Either a manifest or the list of releases (a JSON array), see `fetch_beta`.
    pub beta: String,
    /// Downloads are taken only from here: a manifest cannot send anyone elsewhere.
    pub allowed_prefix: String,
}

impl Feed {
    pub fn official() -> Self {
        Self {
            stable: format!("https://github.com/{REPO}/releases/latest/download/latest.json"),
            beta: format!("https://api.github.com/repos/{REPO}/releases?per_page=15"),
            allowed_prefix: format!("https://github.com/{REPO}/releases/download/"),
        }
    }

    /// The feed to use. Development builds read `NOFORGETTI_UPDATE_BASE` (a folder served over HTTP with
    /// `latest.json` and `latest-beta.json`), so the whole update can be tried without GitHub. A release
    /// build ignores it, and what is downloaded must verify against the compiled-in key anyway.
    pub fn from_env() -> Self {
        if cfg!(debug_assertions) {
            if let Some(base) = std::env::var("NOFORGETTI_UPDATE_BASE").ok().filter(|b| !b.is_empty()) {
                let base = base.trim_end_matches('/');
                return Self { stable: format!("{base}/latest.json"), beta: format!("{base}/latest-beta.json"), allowed_prefix: format!("{base}/") };
            }
        }
        Self::official()
    }
}

/// The public key that update signatures are checked against. Development builds may name another one in
/// `NOFORGETTI_UPDATE_PUBKEY_FILE` (a throwaway key for tests); release builds only ever use the real one.
pub fn public_key_pem() -> String {
    if cfg!(debug_assertions) {
        if let Some(file) = std::env::var_os("NOFORGETTI_UPDATE_PUBKEY_FILE").filter(|f| !f.is_empty()) {
            if let Ok(pem) = std::fs::read_to_string(file) {
                return pem;
            }
        }
    }
    PUBLIC_KEY_PEM.to_string()
}

/// The name of this build in a manifest's `platforms`.
pub fn platform() -> &'static str {
    // The computer's architecture: Windows on ARM running the x64 build moves to the native ARM64 build.
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", _) if crate::arch::arm64() => "win-arm64",
        ("windows", _) => "win-x64",
        ("macos", "aarch64") => "mac-arm64",
        ("macos", _) => "mac-x64",
        _ => "linux-x64",
    }
}

/// Looks for a release newer than `current`. `Ok(None)`: this is the newest (or no release exists yet).
/// Errors are what the user sees under "The check failed", so they say what went wrong, in words.
pub fn check(feed: &Feed, current: &Version, beta: bool, platform: &str) -> Result<Option<Update>> {
    let mut best: Option<Update> = None;
    let mut consider = |candidate: Option<Update>| {
        if let Some(c) = candidate.filter(|c| c.version > *current) {
            if best.as_ref().is_none_or(|b| c.version > b.version) {
                best = Some(c);
            }
        }
    };
    let response = http::get(&feed.stable, &[("Accept", "application/json")])?;
    // No release has been published yet.
    if response.status != 404 {
        let text = response.check()?.text()?;
        // The sign-in page of a hotel, or half a file: that says nothing about being up to date.
        let said = serde_json::from_str::<Value>(&text).ok().and_then(|v| Version::parse(v["version"].as_str()?));
        ensure!(said.is_some(), t("the answer could not be read", "die Antwort war nicht lesbar"));
        consider(parse_manifest(&text, platform, &feed.allowed_prefix));
    }
    if beta {
        // The beta feed is optional: when it fails, the stable result still counts.
        match fetch_beta(feed, platform) {
            Ok(update) => consider(update),
            Err(e) => log::warn!("beta feed not read: {e:#}"),
        }
    }
    match &best {
        Some(u) => log::info!("Update check: {} is available.", u.version),
        None => log::info!("Update check: {current} is the newest version."),
    }
    Ok(best)
}

fn fetch_beta(feed: &Feed, platform: &str) -> Result<Option<Update>> {
    let mut text = http::get(&feed.beta, &[("Accept", "application/json")])?.check()?.text()?;
    // The release list: the newest pre-release that carries a beta manifest names the manifest's address.
    if let Ok(Value::Array(releases)) = serde_json::from_str::<Value>(&text) {
        let manifest = releases
            .iter()
            .filter(|r| r["prerelease"].as_bool() == Some(true) && r["draft"].as_bool() != Some(true))
            .find_map(|r| {
                r["assets"].as_array()?.iter().find(|a| a["name"] == "latest-beta.json")?["browser_download_url"].as_str().map(str::to_string)
            });
        let Some(url) = manifest.filter(|u| u.starts_with(&feed.allowed_prefix)) else { return Ok(None) };
        text = http::get(&url, &[])?.check()?.text()?;
    }
    Ok(parse_manifest(&text, platform, &feed.allowed_prefix))
}

/// Reads a manifest: the entry for `platform` in `platforms`, or the top-level fields (the x64 build, for
/// copies that predate `platforms`). None when anything needed is missing or the address is not ours.
pub fn parse_manifest(json: &str, platform: &str, allowed_prefix: &str) -> Option<Update> {
    let root: Value = serde_json::from_str(json).ok()?;
    let version = Version::parse(root["version"].as_str()?)?;
    let entry = match root["platforms"].get(platform) {
        Some(e) if e.is_object() => e,
        _ if platform == "win-x64" => &root,
        _ => return None,
    };
    let url = entry["url"].as_str()?;
    let sha256 = entry["sha256"].as_str()?.to_ascii_lowercase();
    let signature = entry["signature"].as_str()?.trim();
    if sha256.len() != 64 || signature.is_empty() || !url.starts_with(allowed_prefix) {
        return None;
    }
    Some(Update { version, url: url.into(), sha256, signature: signature.into(), notes: root["notes"].as_str().unwrap_or_default().trim().into() })
}

/// Checks the signature (base64 IEEE P1363, as the release script writes it) of `file` as `version` against a PEM key.
/// The version is part of what is signed, so an older genuine file cannot be passed off as a new one.
pub fn verify(file: &[u8], version: &Version, signature_base64: &str, key_pem: &str) -> bool {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let Ok(key) = key_pem.parse::<VerifyingKey>() else { return false };
    let Ok(raw) = STANDARD.decode(signature_base64.trim()) else { return false };
    let Ok(signature) = Signature::from_slice(&raw) else { return false };
    key.verify(&[file, version.to_string().as_bytes()].concat(), &signature).is_ok()
}

/// Where downloaded updates wait until they are installed.
pub fn updates_dir() -> PathBuf {
    paths::data_dir().join("updates")
}

/// Downloads the update into `dir` (normally `updates_dir()`), resuming where an earlier try stopped, and
/// returns the file once hash and signature are proven. A file that fails is deleted and the error says so.
pub fn download(update: &Update, dir: &Path, key_pem: &str, progress: impl FnMut(Progress), cancel: &AtomicBool) -> Result<PathBuf> {
    let name = format!("Noforgetti-{}.{}", update.version, if cfg!(windows) { "exe" } else { "zip" });
    let dest = dir.join(name);
    download::download(&update.url, &dest, Some(&update.sha256), None, progress, cancel)?;
    // Simplification: read whole (some 100 MB); stream the digest if memory ever matters.
    let genuine = std::fs::read(&dest).is_ok_and(|bytes| verify(&bytes, &update.version, &update.signature, key_pem));
    if !genuine {
        let _ = std::fs::remove_file(&dest);
        log::warn!("Update {} failed verification and was discarded.", update.version);
        bail!(t(
            "The downloaded update could not be verified as genuine and was discarded.",
            "Das geladene Update ließ sich nicht als echt bestätigen und wurde verworfen."
        ));
    }
    log::info!("Update {} downloaded; hash and signature verified.", update.version);
    Ok(dest)
}

/// Deletes updates left from earlier runs (installed, or no longer wanted) that nobody has written to for `idle`: a
/// `--update` on the command line may be downloading one while the app starts.
pub fn clean_downloads(idle: Duration) {
    clean(&updates_dir(), idle);
}

fn clean(dir: &Path, idle: Duration) {
    for item in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let written = item.metadata().and_then(|m| m.modified()).ok();
        if written.is_none_or(|at| at.elapsed().unwrap_or_default() >= idle) {
            let _ = std::fs::remove_file(item.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_under_way_is_not_cleaned_away() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("Noforgetti-9.0.0.zip.part");
        std::fs::write(&part, b"x").unwrap();
        clean(dir.path(), Duration::from_secs(600));
        assert!(part.exists());
        clean(dir.path(), Duration::ZERO);
        assert!(!part.exists());
    }
    use base64::{Engine, engine::general_purpose::STANDARD};
    use p256::ecdsa::SigningKey;
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn versions_compare_like_semver() {
        let order = ["1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0", "1.0.1", "1.2.0", "2.0.0-dev", "2.0.0"];
        for pair in order.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
        }
        assert_eq!(v("v1.2"), v("1.2.0"));
        assert_eq!(v("1.2.3+build5"), v("1.2.3"));
        assert_eq!(v("1.3.0-beta.1").to_string(), "1.3.0-beta.1");
        assert!(v("1.3.0-beta.1").is_beta() && !v("1.3.0").is_beta());
        for bad in ["", "x", "1.2.3.4", "1.2.-1", "1.0.0-"] {
            assert!(Version::parse(bad).is_none(), "{bad}");
        }
    }

    fn manifest(version: &str, prefix: &str) -> String {
        let entry = |arch: &str| format!(r#"{{"url":"{prefix}v{version}/Noforgetti-{version}-{arch}.exe","sha256":"{}","signature":"c2ln"}}"#, "ab".repeat(32));
        format!(r#"{{"version":"{version}","notes":" New things. ","platforms":{{"win-x64":{},"win-arm64":{}}}}}"#, entry("x64"), entry("arm64"))
    }

    #[test]
    fn manifest_picks_the_platform_and_refuses_foreign_addresses() {
        let prefix = "https://github.com/noforgetti/noforgetti/releases/download/";
        let u = parse_manifest(&manifest("1.2.0", prefix), "win-arm64", prefix).unwrap();
        assert_eq!(u.version, v("1.2.0"));
        assert!(u.url.ends_with("-arm64.exe") && u.notes == "New things.");
        assert!(parse_manifest(&manifest("1.2.0", "https://evil.example/"), "win-x64", prefix).is_none());
        assert!(parse_manifest(&manifest("1.2.0", prefix), "mac-arm64", prefix).is_none());
        // Old manifests only have the x64 fields at the top level.
        let old = format!(r#"{{"version":"1.0.0","url":"{prefix}a.exe","sha256":"{}","signature":"c2ln"}}"#, "cd".repeat(32));
        assert!(parse_manifest(&old, "win-x64", prefix).is_some());
        assert!(parse_manifest(&old, "win-arm64", prefix).is_none());
        assert!(parse_manifest("not json", "win-x64", prefix).is_none());
    }

    fn throwaway() -> (SigningKey, String) {
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        // The PEM of the public key: the fixed header of a P-256 SubjectPublicKeyInfo, then the point.
        let mut der = vec![0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00];
        der.extend_from_slice(key.verifying_key().to_sec1_point(false).as_bytes());
        let body = STANDARD.encode(der);
        let lines: Vec<&str> = body.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap()).collect();
        let pem = format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", lines.join("\n"));
        (key, pem)
    }

    fn sign(key: &SigningKey, data: &[u8]) -> String {
        use p256::ecdsa::signature::Signer;
        let signature: Signature = key.sign(data);
        STANDARD.encode(signature.to_bytes())
    }

    #[test]
    fn signatures_verify_only_for_the_right_file_version_and_key() {
        let (key, pem) = throwaway();
        let signature = sign(&key, b"the new exe1.2.0");
        let new = v("1.2.0");
        assert!(verify(b"the new exe", &new, &signature, &pem));
        assert!(!verify(b"the new exe!", &new, &signature, &pem), "changed file");
        assert!(!verify(b"the new exe", &v("1.3.0"), &signature, &pem), "an old file offered as a newer version");
        assert!(!verify(b"the new exe", &new, &signature, PUBLIC_KEY_PEM), "other key");
        assert!(!verify(b"the new exe", &new, "not base64!", &pem));
        assert!(!verify(b"the new exe", &new, "c2ln", &pem), "short signature");
    }

    #[test]
    fn the_embedded_key_is_valid() {
        assert!(PUBLIC_KEY_PEM.parse::<VerifyingKey>().is_ok());
    }

    /// A tiny HTTP server for the files `routes` makes up (it is told its own address, which manifests
    /// mention); it lives as long as the test process.
    fn serve(routes: impl FnOnce(&str) -> Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes = routes(&base);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buffer = [0u8; 4096];
                let n = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..n]).to_string();
                let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
                let reply = match routes.iter().find(|(p, _)| *p == path) {
                    Some((_, body)) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes(), body.clone()].concat(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = stream.write_all(&reply);
            }
        });
        base
    }

    fn feed(base: &str) -> Feed {
        Feed { stable: format!("{base}/latest.json"), beta: format!("{base}/latest-beta.json"), allowed_prefix: format!("{base}/") }
    }

    #[test]
    fn check_finds_newer_releases_and_the_beta_channel_adds_betas() {
        let base = serve(|base| {
            let prefix = format!("{base}/");
            vec![("/latest.json", manifest("1.2.0", &prefix).into_bytes()), ("/latest-beta.json", manifest("1.3.0-beta.1", &prefix).into_bytes())]
        });
        let feed = feed(&base);
        assert_eq!(check(&feed, &v("1.1.0"), false, "win-x64").unwrap().unwrap().version, v("1.2.0"));
        assert!(check(&feed, &v("1.2.0"), false, "win-x64").unwrap().is_none());
        assert_eq!(check(&feed, &v("1.2.0"), true, "win-x64").unwrap().unwrap().version, v("1.3.0-beta.1"));
        // Having left the beta channel, nobody is moved back: 1.3.0 is newer than every beta feed entry.
        assert!(check(&feed, &v("1.3.0"), true, "win-x64").unwrap().is_none());
        // The sign-in page of a hotel, or half a file, is no "up to date".
        for page in ["<html>Sign in</html>", "{\"version\":\"1.2", "{}"] {
            let base = serve(|_| vec![("/latest.json", page.as_bytes().to_vec())]);
            assert!(check(&super::tests::feed(&base), &v("1.1.0"), false, "win-x64").is_err(), "{page}");
        }
        // Beta off: only the stable feed counts.
        assert!(check(&feed, &v("1.2.0"), false, "win-x64").unwrap().is_none());
    }

    #[test]
    fn the_beta_feed_may_be_the_github_release_list() {
        let base = serve(|base| {
            let prefix = format!("{base}/");
            let list = format!(
                r#"[{{"prerelease":false,"assets":[]}},{{"prerelease":true,"draft":false,"assets":[{{"name":"latest-beta.json","browser_download_url":"{base}/beta/latest-beta.json"}}]}}]"#
            );
            vec![("/latest.json", manifest("1.2.0", &prefix).into_bytes()), ("/list.json", list.into_bytes()), ("/beta/latest-beta.json", manifest("1.4.0-beta.2", &prefix).into_bytes())]
        });
        let feed = Feed { beta: format!("{base}/list.json"), ..feed(&base) };
        assert_eq!(check(&feed, &v("1.2.0"), true, "win-x64").unwrap().unwrap().version, v("1.4.0-beta.2"));
    }

    #[test]
    fn no_release_yet_is_not_an_error_but_a_dead_server_is() {
        let base = serve(|_| vec![]);
        assert!(check(&feed(&base), &v("1.0.0"), false, "win-x64").unwrap().is_none());
        let dead = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = dead.local_addr().unwrap();
        drop(dead);
        assert!(check(&feed(&format!("http://{address}")), &v("1.0.0"), false, "win-x64").is_err());
    }

    #[test]
    fn download_verifies_hash_and_signature() {
        let (key, pem) = throwaway();
        let file = b"MZ pretend this is the new exe".to_vec();
        let good = Update {
            version: v("9.9.9"),
            url: String::new(),
            sha256: Sha256::digest(&file).iter().map(|b| format!("{b:02x}")).collect::<String>(),
            signature: sign(&key, &[&file[..], b"9.9.9"].concat()),
            notes: String::new(),
        };
        let dir = tempfile::tempdir().unwrap();
        let base = serve(|_| vec![("/good.exe", file.clone()), ("/forged.exe", b"something else".to_vec())]);
        let cancel = AtomicBool::new(false);

        let mut seen = Vec::new();
        let ok = Update { url: format!("{base}/good.exe"), ..good.clone() };
        let path = download(&ok, dir.path(), &pem, |p| seen.push(p.done), &cancel).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), file);
        assert!(path.starts_with(dir.path()));

        // Right hash announced, wrong signature (another key signed it): discarded.
        let (other, _) = (SigningKey::from_slice(&[9; 32]).unwrap(), ());
        let bad_signature = Update { url: format!("{base}/good.exe"), signature: sign(&other, &[&file[..], b"9.9.9"].concat()), ..good.clone() };
        let error = download(&bad_signature, dir.path(), &pem, |_| {}, &cancel).unwrap_err().to_string();
        assert!(error.contains("verified") || error.contains("bestätigen"), "{error}");
        assert!(!path.exists(), "a file that fails verification is deleted");

        // A forged file under the right name fails the hash first.
        let forged = Update { url: format!("{base}/forged.exe"), ..good };
        assert!(download(&forged, dir.path(), &pem, |_| {}, &cancel).is_err());
        assert!(!path.exists());
    }
}
