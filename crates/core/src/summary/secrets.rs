//! API keys and sign-in tokens, bound to the OS user so a copied settings folder or backup does not leak them.
//! Windows uses DPAPI, macOS a key in the login keychain.

use crate::paths;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(windows)]
mod dpapi;
#[cfg(target_os = "macos")]
mod keychain;

pub trait Protector: Send + Sync {
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>>;
    /// Fails when the data was protected for another user or computer.
    fn unprotect(&self, data: &[u8]) -> Result<Vec<u8>>;
}

#[cfg(not(any(windows, target_os = "macos")))]
struct Unsupported;

#[cfg(not(any(windows, target_os = "macos")))]
impl Protector for Unsupported {
    fn protect(&self, _: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!(crate::i18n::t("Keys cannot be stored on this system yet.", "Schlüssel lassen sich auf diesem System noch nicht speichern."))
    }

    fn unprotect(&self, d: &[u8]) -> Result<Vec<u8>> {
        self.protect(d)
    }
}

pub fn default_protector() -> Arc<dyn Protector> {
    #[cfg(windows)]
    return Arc::new(dpapi::Dpapi);
    #[cfg(target_os = "macos")]
    return Arc::new(keychain::Keychain);
    #[cfg(not(any(windows, target_os = "macos")))]
    return Arc::new(Unsupported);
}

/// Before the app is removed: what was saved cannot be read any more.
pub fn forget_key() {
    #[cfg(target_os = "macos")]
    keychain::forget();
}

/// A saved value exists but this user cannot decrypt it (copied from another computer or user).
#[derive(Debug)]
pub struct Undecryptable;

impl std::fmt::Display for Undecryptable {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("saved secret cannot be decrypted")
    }
}

impl std::error::Error for Undecryptable {}

pub fn protect_text(protector: &dyn Protector, plain: &str) -> Result<String> {
    Ok(base64(&protector.protect(plain.as_bytes())?, false))
}

/// None when the value is empty, damaged or protected for someone else.
pub fn unprotect_text(protector: &dyn Protector, stored: &str) -> Option<String> {
    let bytes = unbase64(stored.trim())?;
    String::from_utf8(protector.unprotect(&bytes).ok()?).ok()
}

/// `secrets.json` in the data folder: name -> protected value. Never logged, never in `settings.json`.
pub struct Secrets {
    file: PathBuf,
    protector: Arc<dyn Protector>,
}

impl Secrets {
    pub fn new() -> Self {
        Self::with(paths::data_dir().join("secrets.json"), default_protector())
    }

    pub fn with(file: PathBuf, protector: Arc<dyn Protector>) -> Self {
        Self { file, protector }
    }

    fn read(&self) -> BTreeMap<String, String> {
        std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn has(&self, name: &str) -> bool {
        self.read().get(name).is_some_and(|v| !v.is_empty())
    }

    /// `Ok(None)`: nothing saved. `Err(Undecryptable)`: saved, but not readable by this user.
    pub fn get(&self, name: &str) -> Result<Option<String>, Undecryptable> {
        match self.read().get(name).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(stored) => unprotect_text(&*self.protector, stored).map(Some).ok_or(Undecryptable),
        }
    }

    /// An empty value removes the entry. A file that is there but cannot be read (held for a moment, damaged) is
    /// never written over: that would drop every other key with it.
    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        let mut all: BTreeMap<String, String> = match std::fs::read_to_string(&self.file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            read => read.ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| {
                anyhow::anyhow!(crate::i18n::t(
                    "The saved keys could not be read just now; nothing was changed. Please try again.",
                    "Die gespeicherten Schlüssel ließen sich gerade nicht lesen; nichts wurde geändert. Bitte noch einmal versuchen."
                ))
            })?,
        };
        if value.is_empty() {
            all.remove(name);
        } else {
            all.insert(name.to_string(), protect_text(&*self.protector, value)?);
        }
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&all)?).context("write secrets")?;
        std::fs::rename(&tmp, &self.file).context("replace secrets")?;
        Ok(())
    }
}

impl Default for Secrets {
    fn default() -> Self {
        Self::new()
    }
}

/// Random bytes from the operating system (the per-start key of the built-in model's server, OAuth state and PKCE).
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    #[cfg(windows)]
    unsafe {
        // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 2: no algorithm handle needed.
        let status = windows_sys::Win32::Security::Cryptography::BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), n as u32, 2);
        assert!(status >= 0, "BCryptGenRandom failed");
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut buf)).expect("/dev/urandom");
    }
    buf
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// Standard Base64 with padding, or the URL-safe form without (OAuth, JWT).
pub fn base64(data: &[u8], url: bool) -> String {
    let table: &[u8; 64] = if url {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(table[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
        if !url {
            out.extend(std::iter::repeat_n('=', 3 - chunk.len()));
        }
    }
    out
}

/// Accepts both alphabets, with or without padding.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// Reversible, for tests that must run on every system: XOR is no protection, which is the point of a fake.
    pub struct Fake;

    impl Protector for Fake {
        fn protect(&self, d: &[u8]) -> Result<Vec<u8>> {
            Ok(d.iter().map(|b| b ^ 0x5a).collect())
        }

        fn unprotect(&self, d: &[u8]) -> Result<Vec<u8>> {
            self.protect(d)
        }
    }

    pub fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("noforgetti-summary-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn base64_matches_the_rfc_and_reads_both_alphabets() {
        assert_eq!(base64(b"foobar", false), "Zm9vYmFy");
        assert_eq!(base64(b"fo", false), "Zm8=");
        assert_eq!(base64(&[0xfb, 0xff], false), "+/8=");
        assert_eq!(base64(&[0xfb, 0xff], true), "-_8");
        assert_eq!(unbase64("-_8").unwrap(), [0xfb, 0xff]);
        assert_eq!(unbase64("+/8=").unwrap(), [0xfb, 0xff]);
        assert!(unbase64("a*b").is_none());
    }

    #[test]
    fn secrets_round_trip_and_stay_out_of_the_file_in_plain_text() {
        let dir = temp_dir("secrets");
        let secrets = Secrets::with(dir.join("secrets.json"), Arc::new(Fake));
        assert_eq!(secrets.get("openai").unwrap(), None);
        secrets.set("openai", "sk-test-123").unwrap();
        assert_eq!(secrets.get("openai").unwrap().as_deref(), Some("sk-test-123"));
        assert!(!std::fs::read_to_string(dir.join("secrets.json")).unwrap().contains("sk-test"));
        secrets.set("openai", "").unwrap();
        assert!(!secrets.has("openai"));
    }

    #[test]
    fn a_value_from_another_user_is_reported_not_guessed() {
        struct Stranger;
        impl Protector for Stranger {
            fn protect(&self, d: &[u8]) -> Result<Vec<u8>> {
                Ok(d.to_vec())
            }
            fn unprotect(&self, _: &[u8]) -> Result<Vec<u8>> {
                anyhow::bail!("not yours")
            }
        }
        let dir = temp_dir("stranger");
        Secrets::with(dir.join("s.json"), Arc::new(Fake)).set("k", "v").unwrap();
        assert!(Secrets::with(dir.join("s.json"), Arc::new(Stranger)).get("k").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_round_trips_and_rejects_garbage() {
        let p = default_protector();
        let blob = p.protect(b"secret").unwrap();
        assert_ne!(blob, b"secret");
        assert_eq!(p.unprotect(&blob).unwrap(), b"secret");
        assert!(p.unprotect(b"garbage").is_err());
    }
}
