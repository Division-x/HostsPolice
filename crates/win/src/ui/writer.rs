//! The agent's side of the hosts writer (WRT-01, ADR-0023 rules 1 and 2): the protected-path
//! check, the pipe the agent serves, `ShellExecuteExW` "runas" and the client checks. The editor
//! (AGT-04) calls [`Session::start`], sends one [`Request`] and reads the [`Reply`]s.
use crate::files::{File, Handle, check_protected, last, path_from, system_dir, wide, wide_path};
pub use crate::files::{Unprotected, sha256, verify_p256};
use crate::pipe::Conn;
use crate::sys::Error;
use hostspd_core::writer::{self as proto, HEADER, Reply, Request};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_CANCELLED, GENERIC_READ, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetExitCodeProcess, GetProcessId, PROCESS_NAME_WIN32,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    CSIDL_PROGRAM_FILES, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW, SHGetFolderPathW, ShellExecuteExW,
};

/// `ShellExecuteExW` flags for the writer's launch. `SEE_MASK_FLAG_NO_UI`: when the elevation
/// ends without an answer (the consent process ends, a policy refuses it), the shell must not
/// show its own error box over the editor; the editor reports the failure (AGT-05).
const LAUNCH_MASK: u32 = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;

/// How long the agent waits for the started writer to connect (ADR-0023 rule 2).
pub const CONNECT_WAIT: Duration = Duration::from_secs(30);

/// `<FOLDERID_ProgramFiles>\hostspd\hostspd-writer.exe` (ADR-0023 rule 1): not a setting.
pub fn writer_path() -> Result<PathBuf, Error> {
    let mut buf = [0u16; 260];
    // SAFETY: `buf` is MAX_PATH u16s, as the call requires; no window, no token.
    let hr = unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_PROGRAM_FILES as i32,
            null_mut(),
            0,
            buf.as_mut_ptr(),
        )
    };
    if hr != 0 {
        return Err(Error::Win32 {
            call: "SHGetFolderPathW",
            code: hr as u32,
        });
    }
    Ok(path_from(&buf).join("hostspd").join("hostspd-writer.exe"))
}

/// `<GetSystemDirectoryW>\drivers\etc\hosts`, the file the writer replaces (ADR-0023 rule 4).
pub fn hosts_path() -> Result<PathBuf, Error> {
    Ok(system_dir()?.join("drivers").join("etc").join("hosts"))
}

/// `hosts` as the signed-in user reads it, for the editor (AGT-04, OD-18): read-only, sharing
/// everything so no other program is held up. `Ok(None)` when it is over the writer's 4 MiB.
pub fn read_hosts() -> Result<Option<Vec<u8>>, Error> {
    let f = File::open(
        &hosts_path()?,
        GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        OPEN_EXISTING,
        false,
    )?;
    f.read_to_end(proto::MAX_CONTENT)
}

/// Why no writer session was started, or why it ended without an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The writer is not in a protected folder: the agent does not elevate (no override).
    NotProtected(Unprotected),
    /// The pipe name was already taken: treated as an attack; nothing was elevated.
    PipeTaken(Error),
    /// The user said No at the UAC prompt (1223): nothing happened.
    Cancelled,
    /// `ShellExecuteExW` failed otherwise.
    Launch(Error),
    /// The writer did not connect within [`CONNECT_WAIT`], or exited first (its exit code).
    NoClient(Option<u32>),
    /// The client was not the process started from the checked path: it was terminated.
    WrongClient { pid: u32, expected: u32 },
    /// A pipe or protocol error after the connection.
    Io(Error),
    /// The writer sent a frame that does not decode.
    Protocol(proto::Error),
}

/// One elevated writer and its checked connection. Dropping it closes the pipe; the process
/// handle stays open for the session's life, so its PID cannot be reused meanwhile.
#[derive(Debug)]
pub struct Session {
    conn: Conn,
    process: Handle,
}

fn create_pipe(name: &str) -> Result<Conn, Error> {
    let sddl = wide("D:P(A;;GA;;;SY)(A;;GA;;;BA)");
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: NUL-terminated SDDL; `sd` receives a LocalAlloc'd descriptor freed below.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            null_mut(),
        )
    } == 0
    {
        return Err(last("ConvertStringSecurityDescriptorToSecurityDescriptorW"));
    }
    let _free = crate::files::Local(sd);
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let path = wide(&format!(r"\\.\pipe\{name}"));
    // SAFETY: NUL-terminated name; `sa` and its descriptor live for the call. One instance,
    // first instance only, local clients only.
    let h = unsafe {
        CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64 * 1024,
            64 * 1024,
            0,
            &sa,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(last("CreateNamedPipeW"));
    }
    Ok(Conn::from_raw(h))
}

/// The pipe name of this agent: `hostspd-writer-<agent PID>`.
pub fn pipe_name() -> String {
    // SAFETY: no preconditions.
    format!("hostspd-writer-{}", unsafe { GetCurrentProcessId() })
}

fn image(process: &Handle) -> Result<PathBuf, Error> {
    let mut buf = vec![0u16; 1024];
    let mut n = buf.len() as u32;
    // SAFETY: valid process handle with query rights; `buf` is writable for `n` u16s.
    if unsafe {
        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n)
    } == 0
    {
        return Err(last("QueryFullProcessImageNameW"));
    }
    buf.truncate(n as usize);
    buf.push(0);
    Ok(path_from(&buf))
}

fn exit_code(process: &Handle) -> Option<u32> {
    let mut code = 0u32;
    // SAFETY: valid process handle; `code` is writable.
    let ok = unsafe { GetExitCodeProcess(process.0, &mut code) } != 0;
    (ok && code != 259).then_some(code) // 259: STILL_ACTIVE
}

impl Session {
    /// Runs the checks of ADR-0023 rules 1 and 2 and starts the writer at `writer` (the product
    /// passes [`writer_path`]): protected-path check, pipe creation, `runas`, client checks.
    pub fn start(writer: &Path) -> Result<Self, Failure> {
        check_protected(writer).map_err(Failure::NotProtected)?;
        let pipe = Arc::new(create_pipe(&pipe_name()).map_err(Failure::PipeTaken)?);

        let verb = wide("runas");
        let file = wide_path(writer);
        // SAFETY: plain-data structure, all-zero is valid; the fields set below are the ones
        // the call reads.
        let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = LAUNCH_MASK;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = null();
        sei.nShow = 0; // SW_HIDE
        // SAFETY: `sei` is initialised with NUL-terminated strings that outlive the call; the
        // returned process handle is owned below.
        if unsafe { ShellExecuteExW(&mut sei) } == 0 {
            let e = last("ShellExecuteExW");
            return Err(
                if matches!(
                    e,
                    Error::Win32 {
                        code: ERROR_CANCELLED,
                        ..
                    }
                ) {
                    Failure::Cancelled
                } else {
                    Failure::Launch(e)
                },
            );
        }
        if sei.hProcess.is_null() {
            return Err(Failure::Launch(Error::Win32 {
                call: "ShellExecuteExW (no process handle)",
                code: 0,
            }));
        }
        let process = Handle(sei.hProcess);
        // SAFETY: valid process handle.
        let expected = unsafe { GetProcessId(process.0) };

        // Watchdog: if the writer exits or CONNECT_WAIT passes before it connects, cancel the
        // blocking connect. It is joined before any other I/O on the pipe.
        let connected = Arc::new(AtomicBool::new(false));
        let dog = {
            let (conn, connected) = (Arc::clone(&pipe), Arc::clone(&connected));
            let raw = process.0 as usize;
            std::thread::spawn(move || {
                let start = Instant::now();
                while !connected.load(Ordering::SeqCst) {
                    // SAFETY: the process handle outlives this thread: `start` joins it before
                    // returning, and `process` is dropped only after that.
                    let w = unsafe { WaitForSingleObject(raw as _, 100) };
                    if w != WAIT_TIMEOUT || start.elapsed() >= CONNECT_WAIT {
                        conn.cancel();
                        return;
                    }
                }
            })
        };
        // SAFETY: valid pipe instance; synchronous connect, ended by the watchdog's cancel.
        let ok = unsafe { ConnectNamedPipe(pipe.raw(), null_mut()) } != 0;
        let err = (!ok).then(|| last("ConnectNamedPipe"));
        connected.store(true, Ordering::SeqCst);
        let _ = dog.join();
        // ERROR_PIPE_CONNECTED (535): the client connected between create and connect.
        if err.is_some_and(|e| !matches!(e, Error::Win32 { code: 535, .. })) {
            let early = exit_code(&process);
            // SAFETY: valid process handle; it may already have exited.
            unsafe { TerminateProcess(process.0, 1) };
            return Err(Failure::NoClient(early));
        }
        let terminate = |f: Failure| {
            // SAFETY: valid process handle.
            unsafe { TerminateProcess(process.0, 1) };
            Err(f)
        };
        let client = match pipe.client_pid() {
            Ok(p) => p,
            Err(e) => return terminate(Failure::Io(e)),
        };
        if client != expected {
            return terminate(Failure::WrongClient {
                pid: client,
                expected,
            });
        }
        match image(&process) {
            Ok(p) if p.as_os_str().eq_ignore_ascii_case(writer.as_os_str()) => {}
            Ok(_) | Err(_) => {
                return terminate(Failure::WrongClient {
                    pid: client,
                    expected,
                });
            }
        }
        let conn = match Arc::try_unwrap(pipe) {
            Ok(c) => c,
            Err(_) => return terminate(Failure::Io(Error::Thread)),
        };
        Ok(Self { conn, process })
    }

    /// Sends one request.
    pub fn send(&self, r: &Request) -> Result<(), Failure> {
        let mut out = Vec::new();
        r.encode(&mut out).map_err(Failure::Protocol)?;
        self.conn.write_all(&out).map_err(Failure::Io)
    }

    /// Reads one reply (blocks until the writer sends one or exits).
    pub fn recv(&self) -> Result<Reply, Failure> {
        let mut h = [0u8; HEADER];
        self.conn.read_exact(&mut h).map_err(Failure::Io)?;
        let (kind, len) = proto::header(&h, false).map_err(Failure::Protocol)?;
        let mut body = vec![0u8; len];
        self.conn.read_exact(&mut body).map_err(Failure::Io)?;
        Reply::decode_body(kind, &body).map_err(Failure::Protocol)
    }

    /// Sends raw bytes (lab tests of the writer's protocol checks only).
    pub fn send_raw(&self, bytes: &[u8]) -> Result<(), Failure> {
        self.conn.write_all(bytes).map_err(Failure::Io)
    }

    /// Waits up to `wait` for the writer to exit; its exit code, or `None` if still running.
    pub fn wait(&self, wait: Duration) -> Option<u32> {
        let ms = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: valid process handle.
        unsafe { WaitForSingleObject(self.process.0, ms) };
        exit_code(&self.process)
    }
}

/// Checks that the pipe name is free and serves it, then gives it up: lab check that a second
/// creation of the same name fails (`FILE_FLAG_FIRST_PIPE_INSTANCE`).
pub fn pipe_taken_check() -> Result<bool, Error> {
    let name = format!("{}-probe", pipe_name());
    let first = create_pipe(&name)?;
    let second = create_pipe(&name);
    drop(first);
    Ok(second.is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AGT-05 regression: the shell shows no error box of its own for a failed elevation.
    #[test]
    fn launch_shows_no_shell_error_ui() {
        assert_ne!(LAUNCH_MASK & SEE_MASK_FLAG_NO_UI, 0);
        assert_ne!(LAUNCH_MASK & SEE_MASK_NOCLOSEPROCESS, 0);
        assert_ne!(LAUNCH_MASK & SEE_MASK_NOASYNC, 0);
    }
}
