//! ADR-0028: one HTTPS GET through WinHTTP for the update notice. The system proxy, Schannel's
//! certificate validation, no redirects, no cookies, no authentication, bounded body.

use crate::sys::Error;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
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
        Ok((status, body))
    }
}
