//! DPAPI, bound to the current Windows user. The entropy is the first version's, so both read each other's blobs.

use super::Protector;
use anyhow::{Result, bail};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

const ENTROPY: &[u8] = b"Noforgetti.SecretStore.v1";

pub struct Dpapi;

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
}

/// Copies the result and frees the system's buffer.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe { LocalFree(out.pbData as _) };
    bytes
}

impl Protector for Dpapi {
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>> {
        unsafe {
            let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
            if CryptProtectData(&blob(data), std::ptr::null(), &blob(ENTROPY), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) == 0 {
                bail!("CryptProtectData failed");
            }
            Ok(take(out))
        }
    }

    fn unprotect(&self, data: &[u8]) -> Result<Vec<u8>> {
        unsafe {
            let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
            if CryptUnprotectData(&blob(data), std::ptr::null_mut(), &blob(ENTROPY), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) == 0 {
                bail!("CryptUnprotectData failed");
            }
            Ok(take(out))
        }
    }
}
