//! macOS: one random key in the login keychain, which only this app gets without a question, and everything secret is
//! encrypted with it. One entry instead of one per value: a sign-in is renewed all the time.

use super::{Protector, random_bytes};
use anyhow::{Context, Result, anyhow, ensure};
use chacha20poly1305::aead::Aead;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use security_framework::passwords::{get_generic_password, set_generic_password};
use std::sync::Mutex;

const ACCOUNT: &str = "Noforgetti";
const NONCE: usize = 24;
/// "The item could not be found in the keychain."
const NOT_FOUND: i32 = -25300;

pub struct Keychain;

/// An app with a data folder of its own (a test) has a key of its own, too.
fn service() -> String {
    match std::env::var("NOFORGETTI_DATA_DIR") {
        Ok(dir) if !dir.is_empty() => format!("Noforgetti Safe Storage ({dir})"),
        _ => "Noforgetti Safe Storage".into(),
    }
}

/// The key, made at the first use. The keychain is asked once per start.
fn key(make: bool) -> Result<[u8; 32]> {
    static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);
    let mut known = KEY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(key) = *known {
        return Ok(key);
    }
    let service = service();
    let bytes = match get_generic_password(&service, ACCOUNT) {
        Ok(bytes) => bytes,
        Err(e) if e.code() == NOT_FOUND && make => {
            let fresh = random_bytes(32);
            set_generic_password(&service, ACCOUNT, &fresh).context("keychain")?;
            fresh
        }
        Err(e) => return Err(e).context("keychain"),
    };
    let key = <[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| anyhow!("the key in the keychain is not ours"))?;
    *known = Some(key);
    Ok(key)
}

pub fn forget() {
    let _ = security_framework::passwords::delete_generic_password(&service(), ACCOUNT);
}

fn seal(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>> {
    let nonce = random_bytes(NONCE);
    let sealed = XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&nonce), data).map_err(|_| anyhow!("not encrypted"))?;
    Ok([nonce, sealed].concat())
}

fn open(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>> {
    ensure!(data.len() > NONCE, "too short");
    let (nonce, sealed) = data.split_at(NONCE);
    XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(nonce), sealed).map_err(|_| anyhow!("encrypted with another key"))
}

impl Protector for Keychain {
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>> {
        seal(&key(true)?, data)
    }

    fn unprotect(&self, data: &[u8]) -> Result<Vec<u8>> {
        open(&key(false)?, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sealed_opens_with_the_same_key_only() {
        let sealed = seal(&[1; 32], b"sk-test").unwrap();
        assert!(!sealed.windows(7).any(|w| w == b"sk-test"));
        assert_ne!(sealed, seal(&[1; 32], b"sk-test").unwrap(), "never twice the same");
        assert_eq!(open(&[1; 32], &sealed).unwrap(), b"sk-test");
        assert!(open(&[2; 32], &sealed).is_err());
        assert!(open(&[1; 32], b"garbage").is_err());
    }

    #[test]
    #[ignore = "writes to the login keychain"]
    fn the_keychain_keeps_the_key() {
        let sealed = Keychain.protect(b"secret").unwrap();
        assert_eq!(Keychain.unprotect(&sealed).unwrap(), b"secret");
        security_framework::passwords::delete_generic_password(&service(), ACCOUNT).unwrap();
    }
}
