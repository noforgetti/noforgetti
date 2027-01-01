//! WinHTTP: system and per-user proxy, PAC and WPAD (`WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY`, Windows 8.1+),
//! the Windows sign-in at the proxy, TLS through Schannel and the Windows certificate store (so a company's
//! TLS inspection is trusted like in the browser).
//!
//! Synchronous mode: a request handle is only ever used by the thread that reads the response, and Microsoft
//! forbids closing it while a call on it is pending, so cancelling means: stop reading, drop the response.

use super::{CONNECT_TIMEOUT, Response, Target, USER_AGENT};
use crate::i18n::t;
use anyhow::Result;
use std::ffi::c_void;
use std::io::{self, ErrorKind, Read};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::time::Duration;
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

// WinHTTP handles are not tied to a thread; sessions are shared, requests stay with one thread at a time.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

impl Handle {
    fn new(raw: *mut c_void) -> io::Result<Self> {
        if raw.is_null() { Err(last_error()) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// One session through the system proxy and one that never uses a proxy (this computer), shared by all threads.
fn session(direct: bool) -> io::Result<*mut c_void> {
    static AUTO: OnceLock<Handle> = OnceLock::new();
    static DIRECT: OnceLock<Handle> = OnceLock::new();
    let (cell, access) = if direct { (&DIRECT, WINHTTP_ACCESS_TYPE_NO_PROXY) } else { (&AUTO, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY) };
    let session = cell.get_or_init(|| Handle(unsafe { WinHttpOpen(wide(USER_AGENT).as_ptr(), access, null(), null(), 0) }));
    if session.0.is_null() { Err(io::Error::other("WinHttpOpen failed")) } else { Ok(session.0) }
}

pub(super) fn send(method: &str, target: &Target, headers: &[(&str, &str)], body: &[u8], idle: Duration) -> Result<Response> {
    let connect = Handle::new(unsafe { WinHttpConnect(session(target.loopback)?, wide(target.host).as_ptr(), target.port, 0) })?;
    let flags = if target.https { WINHTTP_FLAG_SECURE } else { 0 };
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(connect.0, wide(method).as_ptr(), wide(&target.path).as_ptr(), null(), null(), null(), flags)
    })?;
    let ms = |d: Duration| d.as_millis().min(i32::MAX as u128) as i32;
    // Name resolution keeps the system's own limit (0); the receive timeout is per read, so it bounds silence,
    // not the length of a download.
    // Redirects are followed one level up, each with its line in the connection log.
    let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
    if unsafe { WinHttpSetOption(request.0, WINHTTP_OPTION_REDIRECT_POLICY, (&raw const never).cast(), size_of::<u32>() as u32) } == 0 {
        return Err(last_error().into());
    }
    if target.loopback {
        // A server on this computer may close a kept connection in the very moment the next request goes out on it, and
        // WinHTTP does not repeat a POST by itself. A new one costs nothing here.
        let off = WINHTTP_DISABLE_KEEP_ALIVE;
        unsafe { WinHttpSetOption(request.0, WINHTTP_OPTION_DISABLE_FEATURE, (&raw const off).cast(), size_of::<u32>() as u32) };
    }
    unsafe { WinHttpSetTimeouts(request.0, 0, ms(CONNECT_TIMEOUT), ms(CONNECT_TIMEOUT), ms(idle)) };
    if !headers.is_empty() {
        // Added once to the handle: headers passed to WinHttpSendRequest would be added again on every resend.
        let lines: String = headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
        let lines = wide(&lines);
        if unsafe { WinHttpAddRequestHeaders(request.0, lines.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD) } == 0 {
            return Err(last_error().into());
        }
    }

    let (data, len) = if body.is_empty() { (null(), 0) } else { (body.as_ptr().cast(), body.len() as u32) };
    let mut signed_in = false;
    let mut resends = 0;
    let status = loop {
        let ok = unsafe { WinHttpSendRequest(request.0, null(), 0, data, len, len, 0) } != 0
            && unsafe { WinHttpReceiveResponse(request.0, null_mut()) } != 0;
        if !ok {
            let error = last_error();
            // Multi-step proxy sign-in (NTLM) asks for the same request again.
            if error.raw_os_error() == Some(ERROR_WINHTTP_RESEND_REQUEST as i32) && resends < 5 {
                resends += 1;
                continue;
            }
            return Err(error.into());
        }
        let status = status(&request)?;
        if status == 407 && !signed_in && sign_in_at_proxy(&request) {
            signed_in = true;
            continue;
        }
        break status;
    };
    let headers = response_headers(&request);
    Ok(Response { status, headers, body: Box::new(Body { request, _connect: connect }) })
}

/// The proxy wants a sign-in (407). Same as .NET's WinHttpHandler with default proxy credentials: allow the
/// Windows sign-in for this one request (auto-logon LOW; the default MEDIUM only trusts intranet hosts, and
/// whether a proxy counts as one is not documented) and give WinHTTP no user name, which means "the logged-on
/// user", for Negotiate (Kerberos) or NTLM. A proxy that only takes Basic needs a password the app does not have.
fn sign_in_at_proxy(request: &Handle) -> bool {
    let (mut supported, mut first, mut target) = (0, 0, 0);
    if unsafe { WinHttpQueryAuthSchemes(request.0, &mut supported, &mut first, &mut target) } == 0 {
        return false;
    }
    let scheme = if supported & WINHTTP_AUTH_SCHEME_NEGOTIATE != 0 {
        WINHTTP_AUTH_SCHEME_NEGOTIATE
    } else if supported & WINHTTP_AUTH_SCHEME_NTLM != 0 {
        WINHTTP_AUTH_SCHEME_NTLM
    } else {
        log::warn!("The proxy wants a sign-in other than Windows (schemes {supported:#x}).");
        return false;
    };
    log::info!("The proxy wants a sign-in; trying the Windows sign-in (scheme {scheme:#x}).");
    let low = WINHTTP_AUTOLOGON_SECURITY_LEVEL_LOW;
    unsafe {
        WinHttpSetOption(request.0, WINHTTP_OPTION_AUTOLOGON_POLICY, (&raw const low).cast(), size_of::<u32>() as u32) != 0
            && WinHttpSetCredentials(request.0, WINHTTP_AUTH_TARGET_PROXY, scheme, null(), null(), null_mut()) != 0
    }
}

fn status(request: &Handle) -> io::Result<u16> {
    let mut status = 0u32;
    let mut len = size_of::<u32>() as u32;
    let flags = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
    if unsafe { WinHttpQueryHeaders(request.0, flags, null(), (&raw mut status).cast(), &mut len, null_mut()) } == 0 {
        return Err(last_error());
    }
    Ok(status as u16)
}

/// The response's headers, names as the server wrote them.
fn response_headers(request: &Handle) -> Vec<(String, String)> {
    let mut len = 0u32;
    // The first call only asks for the size in bytes.
    unsafe { WinHttpQueryHeaders(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, null(), null_mut(), &mut len, null_mut()) };
    let mut buf = vec![0u16; len as usize / 2 + 1];
    if unsafe { WinHttpQueryHeaders(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, null(), buf.as_mut_ptr().cast(), &mut len, null_mut()) } == 0 {
        return Vec::new();
    }
    String::from_utf16_lossy(&buf[..len as usize / 2])
        .lines()
        .skip(1) // status line
        .filter_map(|line| line.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// Fields drop in order: the request handle closes before its connection.
struct Body {
    request: Handle,
    _connect: Handle,
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut read = 0u32;
        let mut len = buf.len().min(u32::MAX as usize) as u32;
        // WinHttpReadData waits until the buffer is full. An answer that is written word by word would then arrive in lumps
        // of 8 KB, a short one only when it is finished. So whoever reads in small pieces (`BufReader`) gets what is there.
        // Downloads read in large ones: asking first made them three times as slow.
        if len <= 8192 {
            let mut there = 0u32;
            if unsafe { WinHttpQueryDataAvailable(self.request.0, &mut there) } == 0 {
                return Err(last_error());
            }
            len = len.min(there);
            if len == 0 {
                return Ok(0);
            }
        }
        if unsafe { WinHttpReadData(self.request.0, buf.as_mut_ptr().cast(), len, &mut read) } == 0 {
            return Err(last_error());
        }
        Ok(read as usize)
    }
}

/// The last WinHTTP error as something a user can read. Windows has no message text for these codes in the
/// system table, so the common ones are written out here.
fn last_error() -> io::Error {
    let code = io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
    let (kind, text) = match code {
        ERROR_WINHTTP_TIMEOUT => (ErrorKind::TimedOut, t("The server did not answer in time.", "Der Server hat nicht rechtzeitig geantwortet.")),
        ERROR_WINHTTP_NAME_NOT_RESOLVED => (
            ErrorKind::NotFound,
            t("The server name was not found. Is the computer online?", "Der Servername wurde nicht gefunden. Ist der Rechner online?"),
        ),
        ERROR_WINHTTP_CANNOT_CONNECT => (ErrorKind::ConnectionRefused, t("No connection to the server.", "Keine Verbindung zum Server.")),
        ERROR_WINHTTP_CONNECTION_ERROR => (ErrorKind::ConnectionReset, t("The connection broke off.", "Die Verbindung ist abgebrochen.")),
        ERROR_WINHTTP_SECURE_FAILURE => (
            ErrorKind::Other,
            t(
                "No secure connection possible. In a company, the IT department can help.",
                "Keine sichere Verbindung möglich. In einer Firma hilft die IT.",
            ),
        ),
        ERROR_WINHTTP_RESEND_REQUEST => return io::Error::from_raw_os_error(code as i32),
        _ => (ErrorKind::Other, t("The connection failed. Check your network and try again.", "Die Verbindung hat nicht geklappt. Prüfe dein Netz und versuch es noch einmal.")),
    };
    io::Error::new(kind, format!("{text} (WinHTTP {code})"))
}
