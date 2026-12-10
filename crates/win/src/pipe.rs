//! The agent–service named pipe (SVC-02; ADR-0016 rule 3; configuration verified by FX-17,
//! C-43). With `sys` and `svc`, the only product code with `unsafe` (ADR-0011); every block
//! states its invariant.
//!
//! Server side ([`Server`]):
//! - Security descriptor `O:<service SID>D:P(A;;FA;;;<service SID>)(A;;0x12019b;;;IU)`:
//!   interactive users read and write, without `FILE_CREATE_PIPE_INSTANCE`, so nobody but the
//!   service creates an instance; the owner is the service SID, which the agent checks.
//! - The first instance has `FILE_FLAG_FIRST_PIPE_INSTANCE` (a name already taken fails the
//!   service), every instance `PIPE_REJECT_REMOTE_CLIENTS`.
//! - The next instance is created before a connected one is handed out, so the name never goes
//!   away while the server lives and nobody else can take it.
//! - [`Conn::client_identity`] reads `(SID, session)` from the client's token at identification
//!   level, never from a message.
//!
//! Client side ([`connect`], for the agent and the lab client): opens with
//! `SECURITY_IDENTIFICATION`, and [`Conn::owner`] gives the pipe owner to check before trusting.
//! [`connect_service`] does both and refuses a pipe whose owner is not the named service's SID
//! (FX-17's primary check against a squatter; the agent uses it).
use crate::sys::Error;
use hostspd_core::Identity;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, GetLastError,
    HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetLengthSid, GetTokenInformation, LookupAccountNameW, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_ATTRIBUTES, SID_AND_ATTRIBUTES,
    SID_NAME_USE, SecurityIdentification, TOKEN_GROUPS, TOKEN_INFORMATION_CLASS, TOKEN_QUERY,
    TOKEN_USER, TokenGroups, TokenImpersonationLevel, TokenSessionId, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::CancelIoEx;
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    ImpersonateNamedPipeClient, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, PeekNamedPipe,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken,
};

/// The product pipe, `\\.\pipe\hostspd-detector`: the service serves it, the agent connects.
pub const NAME: &str = "hostspd-detector";

/// Read, write, attributes, `READ_CONTROL`, `SYNCHRONIZE`; not `FILE_CREATE_PIPE_INSTANCE` (FX-17).
const CLIENT_MASK: &str = "0x12019b";
/// Pipe buffers. The service's queues are the real bound; these only smooth bursts.
const BUFFER: u32 = 16 * 1024;

fn last(call: &'static str) -> Error {
    // SAFETY: no preconditions.
    Error::Win32 {
        call,
        code: unsafe { GetLastError() },
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `\\.\pipe\<name>`.
fn path(name: &str) -> Vec<u16> {
    wide(&format!(r"\\.\pipe\{name}"))
}

/// An owned kernel handle, closed on drop.
#[derive(Debug)]
struct Handle(HANDLE);

// SAFETY: a kernel handle is a process-wide value; any thread may use or close it. Closing
// happens once, in `drop`, after every user is gone (`&self` borrows, or the owning `Arc`).
unsafe impl Send for Handle {}
// SAFETY: as above; the calls made through `&Handle` (ReadFile, WriteFile, PeekNamedPipe,
// CancelIoEx) are thread-safe on one handle.
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a valid handle owned by this value and closed only here.
        unsafe { CloseHandle(self.0) };
    }
}

/// Memory returned by a Win32 call that must be released with `LocalFree`.
#[derive(Debug)]
struct Local(*mut core::ffi::c_void);

// SAFETY: the block is only read after creation; LocalFree may be called from any thread.
unsafe impl Send for Local {}

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: allocated by the Win32 call that produced it, freed once here.
        unsafe { LocalFree(self.0) };
    }
}

/// The bytes of a SID.
fn sid_bytes(sid: PSID) -> Vec<u8> {
    // SAFETY: `sid` points to a valid SID (the callers got it from the system); its length
    // is GetLengthSid's and the bytes stay valid while the caller holds their source.
    unsafe {
        let len = GetLengthSid(sid) as usize;
        std::slice::from_raw_parts(sid.cast::<u8>(), len).to_vec()
    }
}

/// `S-1-...` of a binary SID; `None` if it is not one.
pub fn sid_string(sid: &[u8]) -> Option<String> {
    // The shortest SID is 8 bytes; ConvertSidToStringSidW reads the declared count.
    let count = usize::from(*sid.get(1)?);
    if sid.len() != 8 + 4 * count {
        return None;
    }
    let mut out = null_mut();
    // SAFETY: `sid` is a well-formed SID of exactly its declared length (checked above);
    // `out` receives a LocalAlloc'd string that is freed below.
    if unsafe { ConvertSidToStringSidW(sid.as_ptr().cast_mut().cast(), &mut out) } == 0 {
        return None;
    }
    let _free = Local(out.cast());
    // SAFETY: `out` is a NUL-terminated UTF-16 string from the call above.
    let len = (0..).take_while(|&i| unsafe { *out.add(i) } != 0).count();
    // SAFETY: `len` u16s up to the terminator are valid.
    String::from_utf16(unsafe { std::slice::from_raw_parts(out, len) }).ok()
}

/// One token information class, in a buffer aligned for its structures.
fn token_info(token: &Handle, class: TOKEN_INFORMATION_CLASS) -> Result<Vec<u64>, Error> {
    let mut len = 0u32;
    // SAFETY: size query: no buffer, `len` receives the size needed.
    unsafe { GetTokenInformation(token.0, class, null_mut(), 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
    let size = u32::try_from(buf.len() * 8).unwrap_or(u32::MAX);
    // SAFETY: `buf` is writable for `size` bytes and 8-byte aligned, enough for every token
    // structure.
    if unsafe { GetTokenInformation(token.0, class, buf.as_mut_ptr().cast(), size, &mut len) } == 0
    {
        return Err(last("GetTokenInformation"));
    }
    Ok(buf)
}

/// The SID of the service this process runs as (`NT SERVICE\<name>`, `S-1-5-80-…`), from its
/// own token; requires `SERVICE_SID_TYPE_UNRESTRICTED` (ADR-0016 rule 1).
pub fn own_service_sid() -> Result<String, Error> {
    let mut h = null_mut();
    // SAFETY: the pseudo-handle of this process; `h` receives a token handle, owned below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h) } == 0 {
        return Err(last("OpenProcessToken"));
    }
    let token = Handle(h);
    let buf = token_info(&token, TokenGroups)?;
    let groups = buf.as_ptr().cast::<TOKEN_GROUPS>();
    // SAFETY: the system wrote a TOKEN_GROUPS with `GroupCount` entries into `buf`, which
    // outlives these reads; the SIDs point into `buf`.
    let sids: Vec<String> = unsafe {
        let count = (*groups).GroupCount as usize;
        let first = (&raw const (*groups).Groups).cast::<SID_AND_ATTRIBUTES>();
        std::slice::from_raw_parts(first, count)
            .iter()
            .filter_map(|g| sid_string(&sid_bytes(g.Sid)))
            .collect()
    };
    // S-1-5-80-0 is "all services"; a service's own SID has five more sub-authorities.
    sids.into_iter()
        .find(|s| s.starts_with("S-1-5-80-") && s != "S-1-5-80-0")
        .ok_or(Error::Win32 {
            call: "own_service_sid (no service SID in the token)",
            code: 0,
        })
}

/// The listening side of the pipe: always one instance waiting for a client.
#[derive(Debug)]
pub struct Server {
    name: Vec<u16>,
    sd: Local,
    listening: Handle,
}

impl Server {
    /// Creates the pipe `\\.\pipe\<name>`, owned by this service's SID. Fails if the name
    /// exists already (a squatter, or another instance of the service).
    pub fn create(name: &str) -> Result<Self, Error> {
        let svc = own_service_sid()?;
        let sddl = wide(&format!("O:{svc}D:P(A;;FA;;;{svc})(A;;{CLIENT_MASK};;;IU)"));
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: `sddl` is NUL-terminated; `sd` receives a LocalAlloc'd descriptor owned by
        // the `Local` below.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(last("ConvertStringSecurityDescriptorToSecurityDescriptorW"));
        }
        let sd = Local(sd);
        let name = path(name);
        let listening = instance(&name, &sd, true)?;
        Ok(Self {
            name,
            sd,
            listening,
        })
    }

    /// Waits for the next client and returns its connection. The next instance is created
    /// first, so the name is never free; failing that is an error and the caller should stop.
    pub fn accept(&mut self) -> Result<Conn, Error> {
        // SAFETY: `listening` is a valid pipe instance; synchronous call, no OVERLAPPED.
        if unsafe { ConnectNamedPipe(self.listening.0, null_mut()) } == 0 {
            // SAFETY: no preconditions.
            match unsafe { GetLastError() } {
                // Connected between create and connect, or already gone: the connection's
                // first read or peek tells.
                ERROR_PIPE_CONNECTED | ERROR_NO_DATA => {}
                code => {
                    return Err(Error::Win32 {
                        call: "ConnectNamedPipe",
                        code,
                    });
                }
            }
        }
        let next = instance(&self.name, &self.sd, false)?;
        Ok(Conn(std::mem::replace(&mut self.listening, next)))
    }
}

fn instance(name: &[u16], sd: &Local, first: bool) -> Result<Handle, Error> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: 0,
    };
    let open = PIPE_ACCESS_DUPLEX
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: `name` is NUL-terminated; `sa` and the descriptor it points to live for the call.
    let h = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            open,
            mode,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            &sa,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(last("CreateNamedPipeW"));
    }
    Ok(Handle(h))
}

/// Opens `\\.\pipe\<name>` as a client, offering identification-level impersonation only.
/// Check [`Conn::owner`] before trusting what the server sends (ADR-0016 rule 3, FX-17).
pub fn connect(name: &str) -> Result<Conn, Error> {
    let name = path(name);
    // SAFETY: `name` is NUL-terminated; no security attributes or template.
    let h = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            null(),
            OPEN_EXISTING,
            SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(last("CreateFileW"));
    }
    Ok(Conn(Handle(h)))
}

/// The SID of the service `name` (`NT SERVICE\<name>`), as the system resolves it.
pub fn service_sid(name: &str) -> Result<Vec<u8>, Error> {
    let account = wide(&format!(r"NT SERVICE\{name}"));
    let mut sid = [0u8; 68]; // SECURITY_MAX_SID_SIZE
    let mut sid_len = sid.len() as u32;
    let mut domain = [0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut use_: SID_NAME_USE = 0;
    // SAFETY: NUL-terminated account name; `sid` and `domain` are writable for the lengths
    // passed, which the call updates.
    let ok = unsafe {
        LookupAccountNameW(
            null(),
            account.as_ptr(),
            sid.as_mut_ptr().cast(),
            &mut sid_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut use_,
        )
    };
    if ok == 0 {
        return Err(last("LookupAccountNameW"));
    }
    // On success the call does not shrink `sid_len`: the SID's own length is the truth (AGT-01
    // found the agent comparing 68 bytes against the pipe owner's 32 on the lab).
    Ok(sid_bytes(sid.as_mut_ptr().cast()))
}

/// [`connect`], then trust the pipe only if its owner is the SID of `service` (ADR-0016 rule
/// 3, FX-17). A squatter's pipe gives [`Error::NotService`] and nothing is sent to it.
pub fn connect_service(name: &str, service: &str) -> Result<Conn, Error> {
    let expected = service_sid(service)?;
    let conn = connect(name)?;
    if conn.owner()? != expected {
        return Err(Error::NotService);
    }
    Ok(conn)
}

/// One end of a connected pipe instance. Shareable between threads: [`Conn::cancel`] from
/// another thread ends a blocked read or write.
#[derive(Debug)]
pub struct Conn(Handle);

impl Conn {
    /// Takes ownership of a pipe handle (the writer's pipe, WRT-01).
    #[cfg(feature = "ui")]
    pub(crate) fn from_raw(h: HANDLE) -> Self {
        Self(Handle(h))
    }

    /// The raw handle, for calls on the pipe this connection owns.
    #[cfg(feature = "ui")]
    pub(crate) fn raw(&self) -> HANDLE {
        self.0.0
    }

    /// Client side: the PID of the process serving the pipe (ADR-0023 rule 2).
    pub fn server_pid(&self) -> Result<u32, Error> {
        let mut pid = 0u32;
        // SAFETY: valid pipe handle; `pid` is writable.
        if unsafe { GetNamedPipeServerProcessId(self.0.0, &mut pid) } == 0 {
            return Err(last("GetNamedPipeServerProcessId"));
        }
        Ok(pid)
    }

    /// Server side: the PID of the connected client (ADR-0023 rule 2).
    pub fn client_pid(&self) -> Result<u32, Error> {
        let mut pid = 0u32;
        // SAFETY: valid pipe handle; `pid` is writable.
        if unsafe { GetNamedPipeClientProcessId(self.0.0, &mut pid) } == 0 {
            return Err(last("GetNamedPipeClientProcessId"));
        }
        Ok(pid)
    }

    /// Reads exactly `buf.len()` bytes; end of stream first is an error.
    pub fn read_exact(&self, buf: &mut [u8]) -> Result<(), Error> {
        let mut at = 0;
        while let Some(rest) = buf.get_mut(at..).filter(|r| !r.is_empty()) {
            match self.read(rest)? {
                0 => {
                    return Err(Error::Win32 {
                        call: "ReadFile (end of stream)",
                        code: 0,
                    });
                }
                n => at += n,
            }
        }
        Ok(())
    }

    /// Bytes waiting to be read, without blocking. An error means the other end is gone.
    pub fn available(&self) -> Result<usize, Error> {
        let mut n = 0u32;
        // SAFETY: valid pipe handle; no buffer is read, only the count.
        if unsafe { PeekNamedPipe(self.0.0, null_mut(), 0, null_mut(), &mut n, null_mut()) } == 0 {
            return Err(last("PeekNamedPipe"));
        }
        Ok(n as usize)
    }

    /// Reads at most `buf.len()` bytes; blocks until some arrive. 0 means end of stream.
    pub fn read(&self, buf: &mut [u8]) -> Result<usize, Error> {
        let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        let mut n = 0u32;
        // SAFETY: `buf` is writable for `len` bytes; synchronous call, no OVERLAPPED.
        if unsafe { ReadFile(self.0.0, buf.as_mut_ptr(), len, &mut n, null_mut()) } == 0 {
            return Err(last("ReadFile"));
        }
        Ok(n as usize)
    }

    /// Writes all of `buf`; blocks while the pipe buffer is full.
    pub fn write_all(&self, mut buf: &[u8]) -> Result<(), Error> {
        while !buf.is_empty() {
            let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            let mut n = 0u32;
            // SAFETY: `buf` is readable for `len` bytes; synchronous call, no OVERLAPPED.
            if unsafe { WriteFile(self.0.0, buf.as_ptr(), len, &mut n, null_mut()) } == 0 {
                return Err(last("WriteFile"));
            }
            buf = buf.get(n as usize..).unwrap_or_default();
        }
        Ok(())
    }

    /// Cancels a read or write blocked on this connection in any thread.
    pub fn cancel(&self) {
        // SAFETY: valid handle; a NULL OVERLAPPED cancels every pending request on it,
        // synchronous ones included. Nothing pending is not an error worth reporting.
        unsafe { CancelIoEx(self.0.0, null()) };
    }

    /// Server side: the client's `(SID, session)` from its token. The client must have sent
    /// data first (Windows impersonates only after a read). Fails for an anonymous client.
    pub fn client_identity(&self) -> Result<Identity, Error> {
        // SAFETY: valid server-side pipe handle; the impersonation is ended below before any
        // other work, on every path.
        if unsafe { ImpersonateNamedPipeClient(self.0.0) } == 0 {
            return Err(last("ImpersonateNamedPipeClient"));
        }
        let mut h = null_mut();
        // SAFETY: this thread's pseudo-handle; `OpenAsSelf` makes the access check use the
        // service's own token. `h` receives a token handle, owned below.
        let opened = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut h) } != 0;
        let open_err = (!opened).then(|| last("OpenThreadToken"));
        let token = opened.then_some(Handle(h));
        // SAFETY: no preconditions. If it fails this thread still holds an identification
        // token, which cannot open anything as the client; the error ends the connection.
        if unsafe { RevertToSelf() } == 0 {
            return Err(last("RevertToSelf"));
        }
        let Some(token) = token else {
            return Err(open_err.unwrap_or(Error::Win32 {
                call: "OpenThreadToken",
                code: 0,
            }));
        };
        // Both values are 32-bit, at the start of their (little-endian) buffers.
        let level = token_info(&token, TokenImpersonationLevel)?;
        if (level.first().map_or(0, |&v| v as u32) as i32) < SecurityIdentification {
            return Err(Error::Win32 {
                call: "TokenImpersonationLevel (below identification)",
                code: 0,
            });
        }
        let user = token_info(&token, TokenUser)?;
        // SAFETY: the system wrote a TOKEN_USER into `user`; its SID points into `user`,
        // which outlives the copy.
        let sid = unsafe { sid_bytes((*user.as_ptr().cast::<TOKEN_USER>()).User.Sid) };
        let session = token_info(&token, TokenSessionId)?;
        Ok(Identity {
            sid,
            session: session.first().map_or(0, |&v| v as u32),
        })
    }

    /// Client side: the binary SID of the pipe's owner (the first creator of the name).
    pub fn owner(&self) -> Result<Vec<u8>, Error> {
        let mut owner: PSID = null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: valid handle; `owner` points into `sd`, a LocalAlloc'd descriptor freed below
        // after the copy.
        let code = unsafe {
            GetSecurityInfo(
                self.0.0,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                null_mut(),
                null_mut(),
                &mut sd,
            )
        };
        if code != 0 {
            return Err(Error::Win32 {
                call: "GetSecurityInfo",
                code,
            });
        }
        let _free = Local(sd);
        Ok(sid_bytes(owner))
    }
}
