//! FX-17 harness: named-pipe security between agent and service (ADR-0016 rule 3).
//! Throwaway lab code, not product code. Subcommands:
//!
//! ```text
//! serve   <cfg>                                    pipe server in a console (also the squatter)
//! service <cfg>                                    the same server under the SCM (hostspd-fx17)
//! client  <pipe> <out> <service> <ident|anon> <verify|noverify> <claim> <hold_s>
//! scm     <service> <out>                          log whether this token can read the service PID
//! spawn   <cred> <session> <wait_s> <cmdline>      run as SYSTEM: start cmdline as a user
//!                                                  (LogonUser interactive) in a session
//! ```
//!
//! Logs never hold a SID: SIDs are mapped to the labels of the events file, `SVC`, `SYSTEM`,
//! `ANONYMOUS` or `SID-OTHER`.

#[cfg(not(windows))]
fn main() {
    eprintln!("fx17-harness runs on Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = imp::run(&args);
    std::process::exit(code);
}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::io::Write;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ,
        GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        GetSecurityInfo, SE_KERNEL_OBJECT,
    };
    use windows_sys::Win32::Security::{
        DuplicateTokenEx, GetTokenInformation, LOGON32_LOGON_INTERACTIVE, LOGON32_PROVIDER_DEFAULT,
        LogonUserW, LookupAccountNameW, LookupAccountSidW, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_ATTRIBUTES, SID_NAME_USE,
        SecurityImpersonation, SetTokenInformation, TOKEN_QUERY, TOKEN_USER,
        TokenImpersonationLevel, TokenPrimary, TokenSessionId, TokenUser,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
        GetNamedPipeClientSessionId, GetNamedPipeServerProcessId, ImpersonateNamedPipeClient,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        PIPE_WAIT, WaitNamedPipeW,
    };
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx,
        RegisterServiceCtrlHandlerExW, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO,
        SERVICE_ACCEPT_STOP, SERVICE_CONTROL_STOP, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
        SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOPPED, SERVICE_TABLE_ENTRYW,
        SERVICE_WIN32_OWN_PROCESS, SetServiceStatus, StartServiceCtrlDispatcherW,
    };
    use windows_sys::Win32::System::Threading::{
        CreateProcessAsUserW, DETACHED_PROCESS, GetCurrentProcess, GetCurrentThread,
        GetExitCodeProcess, OpenProcessToken, OpenThreadToken, PROCESS_INFORMATION, STARTUPINFOW,
        WaitForSingleObject,
    };

    const MAXIMUM_ALLOWED: u32 = 0x0200_0000;
    const MAX_REQUEST: usize = 512;
    const SERVICE_NAME: &str = "hostspd-fx17";

    pub fn run(args: &[String]) -> i32 {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        match a.get(1..).unwrap_or_default() {
            ["serve", cfg] => match Config::load(cfg) {
                Ok(c) => serve(&c).err().map_or(0, |e| e as i32),
                Err(e) => {
                    eprintln!("config: {e}");
                    2
                }
            },
            ["service", _] => service_dispatch(),
            ["client", pipe, out, svc, sqos, verify, claim, hold] => {
                client(
                    pipe,
                    out,
                    svc,
                    sqos,
                    verify,
                    claim,
                    hold.parse().unwrap_or(0),
                );
                0
            }
            ["scm", svc, out] => {
                Log::open(out).line(&format!(
                    "scm {} service_pid={:?}",
                    own_identity(),
                    service_pid(svc)
                ));
                0
            }
            ["spawn", cred, session, wait, cmd] => spawn(
                cred,
                session.parse().unwrap_or(u32::MAX),
                wait.parse().unwrap_or(0),
                cmd,
            ),
            _ => {
                eprintln!("usage: see the module documentation");
                2
            }
        }
    }

    // ---------- helpers ----------

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn last_err() -> u32 {
        // SAFETY: GetLastError has no preconditions.
        unsafe { GetLastError() }
    }

    struct Log(Option<std::fs::File>);
    impl Log {
        fn open(path: &str) -> Log {
            Log(std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok())
        }
        fn line(&mut self, s: &str) {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let pid = std::process::id();
            match &mut self.0 {
                Some(f) => {
                    let _ = writeln!(f, "{ms} pid={pid} {s}");
                }
                None => println!("{ms} pid={pid} {s}"),
            }
        }
    }

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: we own this handle and close it once.
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    fn sid_string(sid: PSID) -> Option<String> {
        let mut s = null_mut();
        // SAFETY: sid points to a valid SID; on success s is a LocalAlloc'd NUL-terminated
        // string that we free below.
        if unsafe { ConvertSidToStringSidW(sid, &mut s) } == 0 {
            return None;
        }
        // SAFETY: s is NUL-terminated (API contract).
        let len = (0..).take_while(|&i| unsafe { *s.add(i) } != 0).count();
        // SAFETY: s has len valid u16 before the NUL.
        let out = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(s, len) });
        // SAFETY: s came from LocalAlloc inside the API.
        unsafe { LocalFree(s.cast()) };
        Some(out)
    }

    fn lookup_sid(account: &str) -> Option<String> {
        let name = wide(account);
        let mut sid = [0u8; 128];
        let mut cb = sid.len() as u32;
        let mut dom = [0u16; 256];
        let mut cch = dom.len() as u32;
        let mut use_: SID_NAME_USE = 0;
        // SAFETY: all buffers are valid for the sizes passed.
        let ok = unsafe {
            LookupAccountNameW(
                null(),
                name.as_ptr(),
                sid.as_mut_ptr().cast(),
                &mut cb,
                dom.as_mut_ptr(),
                &mut cch,
                &mut use_,
            )
        };
        if ok == 0 {
            return None;
        }
        sid_string(sid.as_mut_ptr().cast())
    }

    /// Token user SID string, session ID and impersonation level (-1 if not an impersonation
    /// token).
    fn token_identity(tok: HANDLE) -> Result<(String, u32, i32), u32> {
        let mut buf = [0u64; 128];
        let mut ret = 0u32;
        // SAFETY: buf is valid and 8-byte aligned for 1024 bytes.
        if unsafe { GetTokenInformation(tok, TokenUser, buf.as_mut_ptr().cast(), 1024, &mut ret) }
            == 0
        {
            return Err(last_err());
        }
        // SAFETY: on success buf starts with a TOKEN_USER whose Sid points into buf.
        let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        let sid = sid_string(sid).ok_or_else(last_err)?;
        let mut session = 0u32;
        // SAFETY: session is a valid u32 out-buffer.
        if unsafe {
            GetTokenInformation(tok, TokenSessionId, (&raw mut session).cast(), 4, &mut ret)
        } == 0
        {
            return Err(last_err());
        }
        let mut level = -1i32;
        // SAFETY: level is a valid i32 out-buffer; failure (primary token) leaves -1.
        unsafe {
            GetTokenInformation(
                tok,
                TokenImpersonationLevel,
                (&raw mut level).cast(),
                4,
                &mut ret,
            )
        };
        Ok((sid, session, level))
    }

    fn pipe_owner(h: HANDLE) -> Result<String, u32> {
        let mut owner: PSID = null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: h is an open pipe handle; owner points into sd, freed after the copy.
        let rc = unsafe {
            GetSecurityInfo(
                h,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                null_mut(),
                null_mut(),
                &mut sd,
            )
        };
        if rc != 0 {
            return Err(rc);
        }
        let s = sid_string(owner).ok_or_else(last_err);
        // SAFETY: sd was allocated by GetSecurityInfo.
        unsafe { LocalFree(sd.cast()) };
        s
    }

    fn service_pid(name: &str) -> Result<u32, String> {
        // SAFETY: SCM calls with valid wide strings; handles closed before return.
        unsafe {
            let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
            if scm.is_null() {
                return Err(format!("OpenSCManager:{}", last_err()));
            }
            let svc = OpenServiceW(scm, wide(name).as_ptr(), SERVICE_QUERY_STATUS);
            if svc.is_null() {
                let e = last_err();
                CloseServiceHandle(scm);
                return Err(format!("OpenService:{e}"));
            }
            let mut st: SERVICE_STATUS_PROCESS = std::mem::zeroed();
            let mut need = 0u32;
            let ok = QueryServiceStatusEx(
                svc,
                SC_STATUS_PROCESS_INFO,
                (&raw mut st).cast(),
                size_of::<SERVICE_STATUS_PROCESS>() as u32,
                &mut need,
            );
            let e = last_err();
            CloseServiceHandle(svc);
            CloseServiceHandle(scm);
            if ok == 0 {
                Err(format!("QueryServiceStatusEx:{e}"))
            } else {
                Ok(st.dwProcessId)
            }
        }
    }

    // ---------- server ----------

    struct Config {
        pipe: String,
        sddl: String,
        reject_remote: bool,
        first: bool,
        fake: bool,
        log: String,
        /// (sid, session) -> markers, and sid -> label.
        routes: HashMap<(String, u32), Vec<String>>,
        labels: HashMap<String, String>,
    }

    impl Config {
        fn load(path: &str) -> Result<Config, String> {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            let kv: HashMap<&str, &str> = text
                .lines()
                .filter_map(|l| l.trim().split_once('='))
                .collect();
            let get = |k: &str| {
                kv.get(k)
                    .map(|v| v.trim().to_string())
                    .ok_or(format!("missing {k}"))
            };
            let mut c = Config {
                pipe: get("pipe")?,
                sddl: get("sddl")?,
                reject_remote: get("reject_remote")? == "1",
                first: get("first")? == "1",
                fake: get("fake")? == "1",
                log: get("log")?,
                routes: HashMap::new(),
                labels: HashMap::new(),
            };
            if let Ok(ev) = get("events") {
                // label|sid|session|marker
                let text = std::fs::read_to_string(ev).map_err(|e| e.to_string())?;
                for l in text.lines() {
                    let f: Vec<&str> = l.trim().split('|').collect();
                    if let [label, sid, session, marker] = f[..] {
                        let s: u32 = session.parse().map_err(|_| format!("bad session in {l}"))?;
                        c.labels.insert(sid.to_string(), label.to_string());
                        c.routes
                            .entry((sid.to_string(), s))
                            .or_default()
                            .push(marker.to_string());
                    }
                }
            }
            Ok(c)
        }

        fn label(&self, sid: &str, svc: Option<&str>) -> String {
            if Some(sid) == svc {
                return "SVC".into();
            }
            match sid {
                "S-1-5-18" => "SYSTEM".into(),
                "S-1-5-19" => "LOCALSERVICE".into(),
                "S-1-5-7" => "ANONYMOUS".into(),
                "S-1-5-32-544" => "ADMINISTRATORS".into(),
                _ => self
                    .labels
                    .get(sid)
                    .cloned()
                    .unwrap_or_else(|| "SID-OTHER".into()),
            }
        }
    }

    fn serve(c: &Config) -> Result<(), u32> {
        let mut log = Log::open(&c.log);
        let svc_sid = lookup_sid(&format!("NT SERVICE\\{SERVICE_NAME}"));
        let me = {
            let mut t: HANDLE = null_mut();
            // SAFETY: current process pseudo-handle; t is closed by Handle.
            unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) };
            let t = Handle(t);
            token_identity(t.0).map(|(s, sess, _)| (c.label(&s, svc_sid.as_deref()), sess))
        };
        log.line(&format!(
            "server start self={me:?} first={} reject_remote={} fake={} svc_sid_known={}",
            c.first,
            c.reject_remote,
            c.fake,
            svc_sid.is_some()
        ));
        let sddl = match (&svc_sid, c.sddl.contains("{SVC}")) {
            (Some(s), true) => c.sddl.replace("{SVC}", s),
            (None, true) => {
                log.line("sddl needs {SVC} but the service SID is unknown");
                return Err(1332);
            }
            (_, false) => c.sddl.clone(),
        };
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: valid wide string; sd is LocalAlloc'd and lives for the whole process.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide(&sddl).as_ptr(),
                1,
                &mut sd,
                null_mut(),
            )
        } == 0
        {
            let e = last_err();
            log.line(&format!("sddl parse err={e}"));
            return Err(e);
        }
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        let open = PIPE_ACCESS_DUPLEX
            | if c.first {
                FILE_FLAG_FIRST_PIPE_INSTANCE
            } else {
                0
            };
        let mode = PIPE_TYPE_BYTE
            | PIPE_READMODE_BYTE
            | PIPE_WAIT
            | if c.reject_remote {
                PIPE_REJECT_REMOTE_CLIENTS
            } else {
                0
            };
        // SAFETY: valid name and security attributes.
        let h = unsafe {
            CreateNamedPipeW(
                wide(&c.pipe).as_ptr(),
                open,
                mode,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                &sa,
            )
        };
        if h == INVALID_HANDLE_VALUE {
            let e = last_err();
            log.line(&format!("create err={e}"));
            return Err(e);
        }
        let h = Handle(h);
        let owner = pipe_owner(h.0).map(|s| c.label(&s, svc_sid.as_deref()));
        log.line(&format!("create ok owner={owner:?}"));
        loop {
            // SAFETY: h is our pipe handle; synchronous (no OVERLAPPED).
            let ok = unsafe { ConnectNamedPipe(h.0, null_mut()) };
            let e = last_err();
            if ok == 0 && e != ERROR_PIPE_CONNECTED {
                log.line(&format!("connect err={e}"));
                if e != ERROR_NO_DATA {
                    std::thread::sleep(Duration::from_millis(200));
                }
            } else {
                handle_client(c, h.0, svc_sid.as_deref(), &mut log);
                // SAFETY: h is our pipe handle.
                unsafe { FlushFileBuffers(h.0) };
            }
            // SAFETY: h is our pipe handle.
            unsafe { DisconnectNamedPipe(h.0) };
        }
    }

    fn handle_client(c: &Config, h: HANDLE, svc: Option<&str>, log: &mut Log) {
        let mut pid = 0u32;
        let mut ksess = u32::MAX;
        // SAFETY: h is a connected server end; out-params are valid.
        unsafe {
            GetNamedPipeClientProcessId(h, &mut pid);
            GetNamedPipeClientSessionId(h, &mut ksess);
        }
        let mut buf = [0u8; MAX_REQUEST];
        let mut n = 0u32;
        // SAFETY: buf is valid for MAX_REQUEST bytes; one bounded read.
        let read_ok =
            unsafe { ReadFile(h, buf.as_mut_ptr(), MAX_REQUEST as u32, &mut n, null_mut()) };
        let claim: String = String::from_utf8_lossy(&buf[..n as usize])
            .trim()
            .chars()
            .take(64)
            .flat_map(char::escape_default)
            .collect();
        // Identity from the client's token, never from the message.
        // SAFETY: h is a connected pipe that has been read from.
        let identity = if unsafe { ImpersonateNamedPipeClient(h) } == 0 {
            Err(("impersonate", last_err()))
        } else {
            let mut t: HANDLE = null_mut();
            // SAFETY: we are impersonating; OpenAsSelf so the check uses the service token.
            let r = if unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut t) } == 0 {
                Err(("open-thread-token", last_err()))
            } else {
                let t = Handle(t);
                token_identity(t.0).map_err(|e| ("token-info", e))
            };
            // SAFETY: undo the impersonation; failing to revert is fatal.
            if unsafe { RevertToSelf() } == 0 {
                log.line("RevertToSelf failed: exiting");
                std::process::exit(3);
            }
            r
        };
        let (reply, who) = match &identity {
            Err((step, e)) => (
                "ERR identity\n".to_string(),
                format!("identity_err={step}:{e}"),
            ),
            Ok((sid, sess, level)) => {
                let markers: Vec<String> = if c.fake {
                    vec!["FAKE-1".into(), "FAKE-2".into()]
                } else {
                    c.routes
                        .get(&(sid.clone(), *sess))
                        .cloned()
                        .unwrap_or_default()
                };
                let mut r: String = markers.iter().map(|m| format!("EVT {m}\n")).collect();
                r.push_str(&format!("END {}\n", markers.len()));
                (
                    r,
                    format!(
                        "token_user={} token_session={sess} imp_level={level} sent={markers:?}",
                        c.label(sid, svc)
                    ),
                )
            }
        };
        let mut w = 0u32;
        // SAFETY: reply bytes are valid for their length.
        let wrote = unsafe { WriteFile(h, reply.as_ptr(), reply.len() as u32, &mut w, null_mut()) };
        log.line(&format!(
            "conn client_pid={pid} kernel_session={ksess} read_ok={read_ok} claim=\"{claim}\" {who} write_ok={wrote}"
        ));
    }

    // ---------- service ----------

    static STATUS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

    fn set_status(state: u32, exit: u32) {
        let st = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: state,
            dwControlsAccepted: if state == SERVICE_RUNNING {
                SERVICE_ACCEPT_STOP
            } else {
                0
            },
            dwWin32ExitCode: exit,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 0,
        };
        // SAFETY: the handle came from RegisterServiceCtrlHandlerExW; st is valid.
        unsafe { SetServiceStatus(STATUS.load(Ordering::SeqCst), &st) };
    }

    unsafe extern "system" fn handler(ctl: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
        if ctl == SERVICE_CONTROL_STOP {
            set_status(SERVICE_STOPPED, 0);
            // ponytail: the server thread is blocked in ConnectNamedPipe; exiting is the stop.
            std::process::exit(0);
        }
        0
    }

    unsafe extern "system" fn service_main(_: u32, _: *mut windows_sys::core::PWSTR) {
        let name = wide(SERVICE_NAME);
        // SAFETY: valid name and a 'static handler.
        let h = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), null()) };
        STATUS.store(h, Ordering::SeqCst);
        set_status(SERVICE_RUNNING, 0);
        let cfg = std::env::args().nth(2).unwrap_or_default();
        let code = match Config::load(&cfg) {
            Ok(c) => serve(&c).err().unwrap_or(0),
            Err(_) => 13,
        };
        set_status(SERVICE_STOPPED, code);
    }

    fn service_dispatch() -> i32 {
        let mut name = wide(SERVICE_NAME);
        let table = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: name.as_mut_ptr(),
                lpServiceProc: Some(service_main),
            },
            SERVICE_TABLE_ENTRYW {
                lpServiceName: null_mut(),
                lpServiceProc: None,
            },
        ];
        // SAFETY: table is NUL-terminated and outlives the call (it blocks until stop).
        if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
            return last_err() as i32;
        }
        0
    }

    // ---------- client ----------

    fn own_identity() -> String {
        let mut t: HANDLE = null_mut();
        // SAFETY: current process pseudo-handle.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) };
        let t = Handle(t);
        let Ok((sid, sess, _)) = token_identity(t.0) else {
            return "unknown".into();
        };
        let name = account_name(&sid);
        let name = if name.starts_with("hostspd-") || name == "SYSTEM" {
            name
        } else {
            "other".into()
        };
        let (mut elevated, mut ret) = (0u32, 0u32);
        // SAFETY: elevated is a valid u32 out-buffer (TOKEN_ELEVATION is one DWORD).
        unsafe {
            GetTokenInformation(
                t.0,
                windows_sys::Win32::Security::TokenElevation,
                (&raw mut elevated).cast(),
                4,
                &mut ret,
            )
        };
        format!("user={name} session={sess} elevated={elevated}")
    }

    fn account_name(sid_str: &str) -> String {
        let mut sid: PSID = null_mut();
        // SAFETY: valid wide string; sid is LocalAlloc'd and freed below.
        if unsafe {
            windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW(
                wide(sid_str).as_ptr(),
                &mut sid,
            )
        } == 0
        {
            return "unknown".into();
        }
        let mut name = [0u16; 256];
        let mut cn = name.len() as u32;
        let mut dom = [0u16; 256];
        let mut cd = dom.len() as u32;
        let mut use_: SID_NAME_USE = 0;
        // SAFETY: buffers valid for the sizes given.
        let ok = unsafe {
            LookupAccountSidW(
                null(),
                sid,
                name.as_mut_ptr(),
                &mut cn,
                dom.as_mut_ptr(),
                &mut cd,
                &mut use_,
            )
        };
        // SAFETY: sid came from ConvertStringSidToSidW.
        unsafe { LocalFree(sid.cast()) };
        if ok == 0 {
            return "unknown".into();
        }
        String::from_utf16_lossy(&name[..cn as usize])
    }

    #[allow(clippy::too_many_arguments)]
    fn client(pipe: &str, out: &str, svc: &str, sqos: &str, verify: &str, claim: &str, hold: u64) {
        let mut log = Log::open(out);
        log.line(&format!(
            "client start {} pipe={pipe} sqos={sqos} verify={verify} claim={claim}",
            own_identity()
        ));
        let level = match sqos {
            "anon" => 0,          // SECURITY_ANONYMOUS
            "imp" => 0x0002_0000, // SECURITY_IMPERSONATION
            _ => SECURITY_IDENTIFICATION,
        };
        let wpipe = wide(pipe);
        let mut h = INVALID_HANDLE_VALUE;
        for _ in 0..10 {
            // SAFETY: valid name; SQOS limits what the server can do with our identity.
            h = unsafe {
                CreateFileW(
                    wpipe.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    null(),
                    OPEN_EXISTING,
                    SECURITY_SQOS_PRESENT | level,
                    null_mut(),
                )
            };
            if h != INVALID_HANDLE_VALUE || last_err() != ERROR_PIPE_BUSY {
                break;
            }
            // SAFETY: valid name.
            unsafe { WaitNamedPipeW(wpipe.as_ptr(), 2000) };
        }
        if h == INVALID_HANDLE_VALUE {
            log.line(&format!("open err={}", last_err()));
            return;
        }
        let h = Handle(h);
        let mut spid = 0u32;
        // SAFETY: h is a connected client end.
        let spid_ok = unsafe { GetNamedPipeServerProcessId(h.0, &mut spid) } != 0;
        let expected_pid = service_pid(svc);
        let pid_match = spid_ok && expected_pid.as_ref() == Ok(&spid) && spid != 0;
        let svc_sid = lookup_sid(&format!("NT SERVICE\\{svc}"));
        let owner = pipe_owner(h.0);
        let owner_match = matches!((&owner, &svc_sid), (Ok(o), Some(s)) if o == s);
        let owner_desc = match &owner {
            Ok(_) if owner_match => "service".to_string(),
            Ok(_) => "not-service".to_string(),
            Err(e) => format!("err={e}"),
        };
        let trusted = pid_match || owner_match;
        log.line(&format!(
            "open ok server_pid={spid} expected_pid={expected_pid:?} pid_match={pid_match} owner={owner_desc} trusted={trusted}"
        ));
        if verify == "verify" && !trusted {
            log.line("refused: server end is not the service (squatter detected)");
            return;
        }
        std::thread::sleep(Duration::from_secs(hold));
        let req = format!("CLAIM {claim}\n");
        let mut w = 0u32;
        // SAFETY: request bytes valid for their length.
        if unsafe { WriteFile(h.0, req.as_ptr(), req.len() as u32, &mut w, null_mut()) } == 0 {
            log.line(&format!("write err={}", last_err()));
            return;
        }
        let mut got = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let mut n = 0u32;
            // SAFETY: buf valid for its length.
            let ok =
                unsafe { ReadFile(h.0, buf.as_mut_ptr(), buf.len() as u32, &mut n, null_mut()) };
            if ok == 0 || n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n as usize]);
            if got.len() > 65536 || String::from_utf8_lossy(&got).contains("END ") {
                break;
            }
        }
        for l in String::from_utf8_lossy(&got).lines() {
            log.line(&format!("recv {l}"));
        }
        log.line("client done");
    }

    // ---------- spawn (run as SYSTEM) ----------

    fn enable_privilege(name: &str) -> Result<(), u32> {
        use windows_sys::Win32::Security::{
            AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW,
            SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
        };
        let mut t: HANDLE = null_mut();
        // SAFETY: current process pseudo-handle; t closed by Handle.
        if unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut t,
            )
        } == 0
        {
            return Err(last_err());
        }
        let t = Handle(t);
        let mut tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: windows_sys::Win32::Foundation::LUID {
                    LowPart: 0,
                    HighPart: 0,
                },
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: valid name and LUID out-param.
        if unsafe { LookupPrivilegeValueW(null(), wide(name).as_ptr(), &mut tp.Privileges[0].Luid) }
            == 0
        {
            return Err(last_err());
        }
        // SAFETY: tp is a valid one-entry TOKEN_PRIVILEGES.
        let ok = unsafe { AdjustTokenPrivileges(t.0, 0, &tp, 0, null_mut(), null_mut()) };
        let e = last_err();
        // ERROR_NOT_ALL_ASSIGNED (1300) means the token does not hold it.
        if ok == 0 || e == 1300 { Err(e) } else { Ok(()) }
    }

    fn spawn(cred: &str, session: u32, wait_s: u32, cmd: &str) -> i32 {
        let Ok(text) = std::fs::read_to_string(cred) else {
            eprintln!("spawn: cannot read credentials");
            return 2;
        };
        let mut lines = text.lines();
        let (Some(user), Some(pw)) = (lines.next(), lines.next()) else {
            eprintln!("spawn: bad credentials file");
            return 2;
        };
        let (wu, wd, wp) = (
            wide(user.trim()),
            wide("."),
            wide(pw.trim_end_matches(['\r', '\n'])),
        );
        for p in [
            "SeTcbPrivilege",
            "SeAssignPrimaryTokenPrivilege",
            "SeIncreaseQuotaPrivilege",
        ] {
            if let Err(e) = enable_privilege(p) {
                eprintln!("spawn: enable {p} err={e}");
            }
        }
        let mut tok: HANDLE = null_mut();
        // SAFETY: valid wide strings; tok closed by Handle.
        if unsafe {
            LogonUserW(
                wu.as_ptr(),
                wd.as_ptr(),
                wp.as_ptr(),
                LOGON32_LOGON_INTERACTIVE,
                LOGON32_PROVIDER_DEFAULT,
                &mut tok,
            )
        } == 0
        {
            let e = last_err();
            eprintln!("spawn: LogonUser err={e}");
            return e as i32;
        }
        let tok = Handle(tok);
        let mut prim: HANDLE = null_mut();
        // SAFETY: tok is a valid token.
        if unsafe {
            DuplicateTokenEx(
                tok.0,
                MAXIMUM_ALLOWED,
                null(),
                SecurityImpersonation,
                TokenPrimary,
                &mut prim,
            )
        } == 0
        {
            let e = last_err();
            eprintln!("spawn: DuplicateTokenEx err={e}");
            return e as i32;
        }
        let prim = Handle(prim);
        // SAFETY: session is a valid u32; needs SeTcbPrivilege (SYSTEM).
        if unsafe { SetTokenInformation(prim.0, TokenSessionId, (&raw const session).cast(), 4) }
            == 0
        {
            let e = last_err();
            eprintln!("spawn: SetTokenInformation(session) err={e}");
            return e as i32;
        }
        let mut cmdline = wide(cmd);
        // SAFETY: zeroed STARTUPINFOW with cb set is valid.
        let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = size_of::<STARTUPINFOW>() as u32;
        // SAFETY: zeroed PROCESS_INFORMATION is a valid out-param.
        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: prim is a primary token; cmdline is mutable and NUL-terminated.
        if unsafe {
            CreateProcessAsUserW(
                prim.0,
                null(),
                cmdline.as_mut_ptr(),
                null(),
                null(),
                0,
                DETACHED_PROCESS,
                null(),
                null(),
                &si,
                &mut pi,
            )
        } == 0
        {
            let e = last_err();
            eprintln!("spawn: CreateProcessAsUser err={e}");
            return e as i32;
        }
        let (proc_, _thread) = (Handle(pi.hProcess), Handle(pi.hThread));
        let mut exit = 259u32;
        if wait_s > 0 {
            // SAFETY: valid process handle.
            unsafe {
                WaitForSingleObject(proc_.0, wait_s.saturating_mul(1000));
                GetExitCodeProcess(proc_.0, &mut exit);
            }
        }
        println!(
            "spawn user={} session={session} pid={} exit={exit}",
            user.trim(),
            pi.dwProcessId
        );
        0
    }
}
