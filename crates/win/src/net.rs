//! ADR-0028: one HTTPS GET through WinHTTP for the update notice. The system proxy, Schannel's
//! certificate validation, no redirects, no cookies, no authentication, bounded body.
//! ADR-0032: [`download`], the same GET following at most three redirects, each one checked by
//! [`hostspd_core::update::redirect`] before it is requested.

use crate::sys::Error;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts,
};

/// Timeout for each phase (resolve, connect, send, receive), in milliseconds.
const TIMEOUT_MS: i32 = 10_000;

/// A WinHTTP handle, closed on drop.
struct H(*mut c_void);

impl Drop for H {
    fn drop(&mut self) {
        // SAFETY: a handle WinHTTP returned, closed once, here.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn fail(call: &'static str) -> Error {
    // SAFETY: no preconditions.
    let code = unsafe { GetLastError() };
    Error::Win32 { call, code }
}

fn handle(h: *mut c_void, call: &'static str) -> Result<H, Error> {
    if h.is_null() {
        Err(fail(call))
    } else {
        Ok(H(h))
    }
}

fn ok(r: i32, call: &'static str) -> Result<(), Error> {
    if r == 0 { Err(fail(call)) } else { Ok(()) }
}

fn set_u32(h: &H, option: u32, value: u32) -> Result<(), Error> {
    // SAFETY: `h` is live; the buffer is one `u32`, its size passed.
    ok(
        unsafe { WinHttpSetOption(h.0, option, (&raw const value).cast(), 4) },
        "WinHttpSetOption",
    )
}

/// `GET https://<host><path>` with `user_agent` and `accept`. Returns the status code and up to
/// `limit` bytes of body; a longer body is an error (nothing is returned from it).
pub fn https_get(
    host: &str,
    path: &str,
    user_agent: &str,
    accept: &str,
    limit: usize,
) -> Result<(u32, Vec<u8>), Error> {
    get(host, path, user_agent, accept, limit).map(|(status, _, body)| (status, body))
}

fn refused(call: &'static str, code: u32) -> Error {
    Error::Win32 { call, code }
}

/// ADR-0032 §2: `GET https://github.com<path>`, following at most
/// [`hostspd_core::update::MAX_REDIRECTS`] redirects that [`hostspd_core::update::redirect`]
/// accepts. The body of the final `200`, at most `limit` bytes.
pub fn download(path: &str, user_agent: &str, limit: usize) -> Result<Vec<u8>, Error> {
    use hostspd_core::update::{DOWNLOAD_HOST, MAX_REDIRECTS, redirect};
    let (mut host, mut path) = (DOWNLOAD_HOST.to_string(), path.to_string());
    for _ in 0..=MAX_REDIRECTS {
        let (status, location, body) =
            get(&host, &path, user_agent, "application/octet-stream", limit)?;
        match status {
            200 => return Ok(body),
            301 | 302 | 303 | 307 | 308 => {
                (host, path) = location
                    .as_deref()
                    .and_then(redirect)
                    .ok_or(refused("redirect (not allowed)", status))?;
            }
            s => return Err(refused("download (HTTP status)", s)),
        }
    }
    Err(refused("download (too many redirects)", 0))
}

/// One request: status, `Location` of a redirect (its body is not read), body of anything else.
fn get(
    host: &str,
    path: &str,
    user_agent: &str,
    accept: &str,
    limit: usize,
) -> Result<(u32, Option<String>, Vec<u8>), Error> {
    let (ua, host, path, verb) = (wide(user_agent), wide(host), wide(path), wide("GET"));
    let headers = wide(&format!("Accept: {accept}\r\n"));
    // SAFETY: every pointer is to a live NUL-terminated buffer, or null where WinHTTP allows it.
    // Each handle is owned by an `H` and closed in reverse order on return.
    unsafe {
        let s = handle(
            WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ),
            "WinHttpOpen",
        )?;
        ok(
            WinHttpSetTimeouts(s.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS),
            "WinHttpSetTimeouts",
        )?;
        let c = handle(
            WinHttpConnect(s.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0),
            "WinHttpConnect",
        )?;
        let r = handle(
            WinHttpOpenRequest(
                c.0,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ),
            "WinHttpOpenRequest",
        )?;
        set_u32(
            &r,
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;
        set_u32(
            &r,
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        ok(
            WinHttpSendRequest(r.0, headers.as_ptr(), u32::MAX, null(), 0, 0, 0),
            "WinHttpSendRequest",
        )?;
        ok(
            WinHttpReceiveResponse(r.0, null_mut()),
            "WinHttpReceiveResponse",
        )?;
        let mut status: u32 = 0;
        let mut len: u32 = 4;
        ok(
            WinHttpQueryHeaders(
                r.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut len,
                null_mut(),
            ),
            "WinHttpQueryHeaders",
        )?;
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let mut loc = vec![0u16; 8 * 1024];
            let mut len = (loc.len() * 2) as u32;
            ok(
                WinHttpQueryHeaders(
                    r.0,
                    WINHTTP_QUERY_LOCATION,
                    null(),
                    loc.as_mut_ptr().cast(),
                    &mut len,
                    null_mut(),
                ),
                "WinHttpQueryHeaders (Location)",
            )?;
            loc.truncate(len as usize / 2);
            return Ok((status, String::from_utf16(&loc).ok(), Vec::new()));
        }
        let mut body = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        loop {
            let mut n: u32 = 0;
            ok(
                WinHttpReadData(r.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n),
                "WinHttpReadData",
            )?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n as usize]);
            if body.len() > limit {
                return Err(Error::Win32 {
                    call: "WinHttpReadData (body over the limit)",
                    code: 0,
                });
            }
        }
        Ok((status, None, body))
    }
}
