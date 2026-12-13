//! The hosts writer's Windows side (WRT-01, ADR-0023 rules 1, 2, 4 and 5; feature `writer`).
//! The sequence itself is in `hostspd-writer`, in safe code; this module gives it fixed system
//! paths, handle-based file checks, the replace, the security descriptor write-back, the backup
//! folder and the pipe to the parent.
//!
//! Nothing here takes a path from a caller outside this crate's fixed ones except the backup
//! folder's children, which are named only by [`hostspd_core::writer::backup_name`].
pub use crate::files::system_dir;
pub use crate::files::{Descriptor, Unprotected, sha256, verify_p256};
use crate::files::{File, Handle, check_folder, last, path_from, random_hex16, wide, wide_path};
use crate::pipe::{Conn, connect};
use crate::sys::Error;
use hostspd_core::writer::{backup_name, parse_backup_name};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_INVALID_OWNER, ERROR_PIPE_BUSY,
    ERROR_SHARING_VIOLATION, FILETIME, GENERIC_READ, GENERIC_WRITE, LUID,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, DACL_SECURITY_INFORMATION, GROUP_SECURITY_INFORMATION,
    LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    SE_PRIVILEGE_ENABLED, SE_RESTORE_NAME, SECURITY_ATTRIBUTES, SetKernelObjectSecurity,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, DELETE, FILE_ATTRIBUTE_READONLY, FILE_DISPOSITION_INFO,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FileDispositionInfo, OPEN_EXISTING,
    READ_CONTROL, ReplaceFileW, SetFileInformationByHandle, WRITE_DAC, WRITE_OWNER,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetProcessTimes, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Shell::{CSIDL_COMMON_APPDATA, SHGetFolderPathW};

/// The writer's first call: DLLs load only from System32 (ADR-0023 rule 1).
pub fn harden() -> Result<(), Error> {
    // SAFETY: no pointers; process-wide setting.
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
        return Err(last("SetDefaultDllDirectories"));
    }
    Ok(())
}

/// `FOLDERID_ProgramData` (`C:\ProgramData`), through `SHGetFolderPathW(CSIDL_COMMON_APPDATA)`,
/// the documented wrapper that needs no COM allocator.
pub fn program_data() -> Result<PathBuf, Error> {
    let mut buf = [0u16; 260];
    // SAFETY: `buf` is MAX_PATH u16s, as the call requires; no window, no token.
    let hr = unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_COMMON_APPDATA as i32,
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
    Ok(path_from(&buf))
}

/// `etc` and `hosts` (ADR-0023 rule 4 step 1).
pub fn hosts_paths() -> Result<(PathBuf, PathBuf), Error> {
    let etc = system_dir()?.join("drivers").join("etc");
    let hosts = etc.join("hosts");
    Ok((etc, hosts))
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().to_lowercase();
        s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s)
    };
    norm(a) == norm(b)
}

/// `true` if `Tcpip\Parameters\DataBasePath` is absent or names `etc` (ADR-0023 rule 4 step 1).
pub fn database_path_is_default(etc: &Path) -> Result<bool, Error> {
    let key = wide(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters");
    let value = wide("DataBasePath");
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: NUL-terminated key and value names; `buf` is writable for `len` bytes. An
    // expandable string is expanded by the call.
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    match code {
        0 => Ok(same_path(&path_from(&buf), etc)),
        ERROR_FILE_NOT_FOUND => Ok(true),
        code => Err(Error::Win32 {
            call: "RegGetValueW",
            code,
        }),
    }
}

/// The writer's parent process, checked to be older than the writer (ADR-0023 rule 2).
#[derive(Debug)]
pub struct Parent {
    pub pid: u32,
    _process: Handle,
}

fn created(process: windows_sys::Win32::Foundation::HANDLE) -> Result<u64, Error> {
    let z = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut c, mut e, mut k, mut u) = (z, z, z, z);
    // SAFETY: `process` has PROCESS_QUERY_LIMITED_INFORMATION; the FILETIMEs are writable.
    if unsafe { GetProcessTimes(process, &mut c, &mut e, &mut k, &mut u) } == 0 {
        return Err(last("GetProcessTimes"));
    }
    Ok((u64::from(c.dwHighDateTime) << 32) | u64::from(c.dwLowDateTime))
}

impl Parent {
    /// Finds this process's parent and opens it. A parent created after this process (a
    /// reused PID) is refused.
    pub fn get() -> Result<Self, Error> {
        // SAFETY: no preconditions.
        let me = unsafe { GetCurrentProcessId() };
        // SAFETY: a process snapshot; the handle is owned below.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap.is_null() || snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err(last("CreateToolhelp32Snapshot"));
        }
        let snap = Handle(snap);
        // SAFETY: plain-data structure, all-zero is valid; dwSize set as required.
        let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ppid = None;
        // SAFETY: valid snapshot; `e` is writable with dwSize set.
        let mut more = unsafe { Process32FirstW(snap.0, &mut e) } != 0;
        while more {
            if e.th32ProcessID == me {
                ppid = Some(e.th32ParentProcessID);
                break;
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snap.0, &mut e) } != 0;
        }
        let pid = ppid.ok_or(Error::Win32 {
            call: "Process32NextW (own process not found)",
            code: 0,
        })?;
        // SAFETY: plain open by PID; the handle is owned below.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if h.is_null() {
            return Err(last("OpenProcess (parent)"));
        }
        let process = Handle(h);
        // SAFETY: the pseudo-handle of this process.
        let own = created(unsafe { GetCurrentProcess() })?;
        if created(process.0)? >= own {
            return Err(Error::Win32 {
                call: "parent created after the writer (reused PID)",
                code: 0,
            });
        }
        Ok(Self {
            pid,
            _process: process,
        })
    }

    /// Opens `\\.\pipe\hostspd-writer-<parent PID>` (waiting at most `wait`) and accepts it
    /// only if the parent serves it (ADR-0023 rule 2). The pipe is opened at identification
    /// level, so the server cannot impersonate the writer.
    pub fn connect(&self, wait: Duration) -> Result<Conn, Error> {
        let name = format!("hostspd-writer-{}", self.pid);
        let start = Instant::now();
        let conn = loop {
            match connect(&name) {
                Ok(c) => break c,
                Err(Error::Win32 { code, .. })
                    if (code == ERROR_FILE_NOT_FOUND || code == ERROR_PIPE_BUSY)
                        && start.elapsed() < wait =>
                {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(e),
            }
        };
        let server = conn.server_pid()?;
        if server != self.pid {
            return Err(Error::Win32 {
                call: "pipe server is not the parent",
                code: server,
            });
        }
        Ok(conn)
    }
}

/// `hosts` opened for the sequence: `GENERIC_READ | READ_CONTROL`, sharing read and delete only,
/// so nobody else can write it while this handle is open (ADR-0023 rule 4 step 2).
#[derive(Debug)]
pub struct Locked(pub File);

/// Why a handle check failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Io(Error),
    ReparsePoint,
    Links(u32),
    Path(PathBuf),
}

impl From<Error> for Check {
    fn from(e: Error) -> Self {
        Self::Io(e)
    }
}

impl Check {
    /// The value for a result's `detail`: the Win32 error, the link count, or 0.
    pub fn detail(&self) -> u32 {
        match self {
            Self::Io(Error::Win32 { code, .. }) => *code,
            Self::Links(n) => *n,
            Self::Io(_) | Self::ReparsePoint | Self::Path(_) => 0,
        }
    }
}

/// Not a reparse point, exactly one link, final path `expected` (ADR-0023 rule 4 step 2).
pub fn check_file(f: &File, expected: &Path) -> Result<(), Check> {
    if f.is_reparse_point()? {
        return Err(Check::ReparsePoint);
    }
    match f.links()? {
        1 => {}
        n => return Err(Check::Links(n)),
    }
    let p = f.final_path()?;
    if !same_path(&p, expected) {
        return Err(Check::Path(p));
    }
    Ok(())
}

/// Opens `etc` by handle; it must not be a reparse point and its final path must be `etc`.
pub fn open_etc(etc: &Path) -> Result<File, Check> {
    let f = File::open(
        etc,
        FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ
            | FILE_SHARE_DELETE
            | windows_sys::Win32::Storage::FileSystem::FILE_SHARE_WRITE,
        OPEN_EXISTING,
        true,
    )?;
    if f.is_reparse_point()? {
        return Err(Check::ReparsePoint);
    }
    let p = f.final_path()?;
    if !same_path(&p, etc) {
        return Err(Check::Path(p));
    }
    Ok(f)
}

/// Retries `f` while it fails with a sharing violation: up to 5 more times, 300 ms apart (FX-21).
fn retry_sharing<T>(mut f: impl FnMut() -> Result<T, Error>) -> Result<T, Error> {
    let mut tries = 0;
    loop {
        match f() {
            Err(Error::Win32 { code, .. }) if code == ERROR_SHARING_VIOLATION && tries < 5 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(300));
            }
            r => return r,
        }
    }
}

impl Locked {
    /// Opens and checks `hosts` (ADR-0023 rule 4 step 2).
    pub fn open(hosts: &Path) -> Result<Self, Check> {
        let f = retry_sharing(|| {
            File::open(
                hosts,
                GENERIC_READ | READ_CONTROL,
                FILE_SHARE_READ | FILE_SHARE_DELETE,
                OPEN_EXISTING,
                false,
            )
        })?;
        check_file(&f, hosts)?;
        Ok(Self(f))
    }

    /// `true` if `hosts` has the read-only attribute.
    pub fn read_only(&self) -> Result<bool, Error> {
        Ok(self.0.info()?.dwFileAttributes & FILE_ATTRIBUTE_READONLY != 0)
    }
}

/// Opens a file to read it, with [`check_file`], sharing read only.
pub fn open_checked(path: &Path) -> Result<File, Check> {
    let f = retry_sharing(|| {
        File::open(
            path,
            GENERIC_READ | READ_CONTROL,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            OPEN_EXISTING,
            false,
        )
    })?;
    check_file(&f, path)?;
    Ok(f)
}

/// Writes `content` to a new temporary file in `etc` (`hosts.hostspd-<16 hex>.tmp`,
/// `CREATE_NEW`, checked by handle, flushed) and returns its path (ADR-0023 rule 4 step 5).
pub fn write_temp(etc: &Path, content: &[u8]) -> Result<PathBuf, Check> {
    let path = etc.join(format!("hosts.hostspd-{}.tmp", random_hex16()?));
    let f = File::open(
        &path,
        GENERIC_WRITE | READ_CONTROL | DELETE,
        0,
        CREATE_NEW,
        false,
    )?;
    let written = check_file(&f, &path).and_then(|()| {
        f.write_all(content)?;
        f.flush()?;
        Ok(())
    });
    if let Err(e) = written {
        // A failed temporary file is removed through the handle that created it.
        let _ = delete_by_handle(&f);
        return Err(e);
    }
    Ok(path)
}

fn delete_by_handle(f: &File) -> Result<(), Error> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: valid handle opened with DELETE; `info` is the structure for this class.
    let ok = unsafe {
        SetFileInformationByHandle(
            f.0.0,
            FileDispositionInfo,
            (&raw const info).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(last("SetFileInformationByHandle (delete)"));
    }
    Ok(())
}

/// Deletes the file at `path` after checking it by handle (not a reparse point, one link).
pub fn delete_checked(path: &Path) -> Result<(), Check> {
    let f = File::open(
        path,
        DELETE | FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ | FILE_SHARE_DELETE,
        OPEN_EXISTING,
        false,
    )?;
    check_file(&f, path)?;
    delete_by_handle(&f)?;
    Ok(())
}

/// `ReplaceFileW(hosts, temp)`, no backup name, retrying sharing violations (ADR-0023 rule 4
/// step 6). On failure the caller deletes `temp`.
pub fn replace(hosts: &Path, temp: &Path) -> Result<(), Error> {
    let (h, t) = (wide_path(hosts), wide_path(temp));
    retry_sharing(|| {
        // SAFETY: both paths NUL-terminated; no backup name; reserved pointers null.
        let ok = unsafe { ReplaceFileW(h.as_ptr(), t.as_ptr(), null(), 0, null(), null()) };
        if ok == 0 {
            return Err(last("ReplaceFileW"));
        }
        Ok(())
    })
}

/// Enables or disables one privilege in this process's token.
fn set_privilege(name: windows_sys::core::PCWSTR, enable: bool) -> Result<(), Error> {
    let mut t = null_mut();
    // SAFETY: own process pseudo-handle; `t` receives a token handle, owned below.
    if unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut t,
        )
    } == 0
    {
        return Err(last("OpenProcessToken"));
    }
    let token = Handle(t);
    let mut luid = LUID {
        LowPart: 0,
        HighPart: 0,
    };
    // SAFETY: `name` is a NUL-terminated privilege name constant; `luid` is writable.
    if unsafe { LookupPrivilegeValueW(null(), name, &mut luid) } == 0 {
        return Err(last("LookupPrivilegeValueW"));
    }
    let tp = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: if enable { SE_PRIVILEGE_ENABLED } else { 0 },
        }],
    };
    // SAFETY: valid token with TOKEN_ADJUST_PRIVILEGES; `tp` holds one entry; no previous state.
    let ok = unsafe { AdjustTokenPrivileges(token.0, 0, &tp, 0, null_mut(), null_mut()) };
    // AdjustTokenPrivileges succeeds without assigning a privilege the token lacks: that is
    // ERROR_NOT_ALL_ASSIGNED (1300) in GetLastError.
    let err = last("AdjustTokenPrivileges");
    match (ok, &err) {
        (0, _) => Err(err),
        (_, Error::Win32 { code: 1300, .. }) => Err(err),
        _ => Ok(()),
    }
}

/// How the owner was written back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerWrite {
    /// The elevated token could set it as it is.
    Plain,
    /// It needed `SeRestorePrivilege`, enabled for that call only.
    WithRestorePrivilege,
}

/// Writes `sd`'s owner, group and DACL to `path`, opened by handle and checked again (ADR-0023
/// rule 4 step 7). The descriptor is written as it was read, with `SetKernelObjectSecurity`:
/// `SetSecurityInfo` recomputes inheritance and adds `SE_DACL_AUTO_INHERITED` (`AI`), so the
/// file would not end exactly as before (WRT-01 on the lab; FX-21's `replace+sd` also wrote the
/// descriptor as given; ADR-0024). If the owner needs `SeRestorePrivilege`, it is enabled for the call only.
pub fn restore_security(path: &Path, sd: &Descriptor) -> Result<OwnerWrite, Check> {
    let f = retry_sharing(|| {
        File::open(
            path,
            WRITE_OWNER | WRITE_DAC | READ_CONTROL | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            OPEN_EXISTING,
            false,
        )
    })?;
    check_file(&f, path)?;
    let what = OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let set = || {
        // SAFETY: valid handle with WRITE_OWNER | WRITE_DAC; `sd.sd` is the valid self-relative
        // descriptor `sd` keeps alive.
        if unsafe { SetKernelObjectSecurity(f.0.0, what, sd.sd.0) } == 0 {
            match last("SetKernelObjectSecurity") {
                Error::Win32 { code, .. } => code,
                Error::Name | Error::Thread | Error::NotService => u32::MAX,
            }
        } else {
            0
        }
    };
    match set() {
        0 => return Ok(OwnerWrite::Plain),
        ERROR_INVALID_OWNER => {}
        code => {
            return Err(Check::Io(Error::Win32 {
                call: "SetKernelObjectSecurity",
                code,
            }));
        }
    }
    set_privilege(SE_RESTORE_NAME, true)?;
    let code = set();
    let off = set_privilege(SE_RESTORE_NAME, false);
    match (code, off) {
        (0, Ok(())) => Ok(OwnerWrite::WithRestorePrivilege),
        (0, Err(e)) => Err(Check::Io(e)),
        (code, _) => Err(Check::Io(Error::Win32 {
            call: "SetKernelObjectSecurity (SeRestorePrivilege)",
            code,
        })),
    }
}

/// `%SystemRoot%\System32\ipconfig.exe /flushdns`: no `PATH` search, no shell, no window
/// (ADR-0023 rule 4 step 9, FX-23). The exit code; `Err` if it could not start.
pub fn flush_dns() -> Result<u32, Error> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = system_dir()?.join("ipconfig.exe");
    let status = std::process::Command::new(exe)
        .arg("/flushdns")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| Error::Win32 {
            call: "ipconfig /flushdns (start)",
            code: e.raw_os_error().map_or(0, |c| c as u32),
        })?;
    Ok(status.code().map_or(u32::MAX, |c| c as u32))
}

/// The backup folder, `<ProgramData>\hostspd\backups` (ADR-0023 rule 5).
#[derive(Debug)]
pub struct Backups(PathBuf);

/// Why the backup folder cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderError {
    /// A level exists and fails the check: never deleted, re-owned or re-ACLed.
    Unsafe(Unprotected),
    Io(Error),
}

impl Backups {
    /// Creates the missing levels with `D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)`; every level that
    /// already exists must pass [`check_folder`].
    pub fn open() -> Result<Self, FolderError> {
        protected_folder("backups").map(Self)
    }

    /// The folder's path.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Identifiers of the files named exactly like a backup.
    pub fn ids(&self) -> Result<Vec<u64>, Error> {
        let rd = std::fs::read_dir(&self.0).map_err(|e| Error::Win32 {
            call: "read_dir (backups)",
            code: e.raw_os_error().map_or(0, |c| c as u32),
        })?;
        Ok(rd
            .filter_map(Result::ok)
            .filter_map(|e| parse_backup_name(e.file_name().to_str()?))
            .collect())
    }

    /// The path of backup `id`.
    pub fn file(&self, id: u64) -> PathBuf {
        self.0.join(backup_name(id))
    }

    /// Writes `bytes` as backup `id` (`CREATE_NEW`) and flushes it.
    pub fn write(&self, id: u64, bytes: &[u8]) -> Result<(), Check> {
        let path = self.file(id);
        let f = File::open(&path, GENERIC_WRITE | READ_CONTROL, 0, CREATE_NEW, false)?;
        check_file(&f, &path)?;
        f.write_all(bytes)?;
        f.flush()?;
        Ok(())
    }
}

/// `<ProgramData>\hostspd\<leaf>`: missing levels created with the protected DACL, every
/// level checked ([`Backups::open`]).
fn protected_folder(leaf: &str) -> Result<PathBuf, FolderError> {
    let mut path = program_data().map_err(FolderError::Io)?;
    for level in ["hostspd", leaf] {
        path = path.join(level);
        create_protected(&path).map_err(FolderError::Io)?;
        check_folder(&path).map_err(FolderError::Unsafe)?;
    }
    Ok(path)
}

/// The update folder, `<ProgramData>\hostspd\update` (ADR-0032 §3): protected and checked like
/// the backup folder.
#[derive(Debug)]
pub struct UpdateFolder(PathBuf);

impl UpdateFolder {
    pub fn open() -> Result<Self, FolderError> {
        protected_folder("update").map(Self)
    }

    /// Deletes the earlier packages: every file in the folder, each checked by handle.
    pub fn clear(&self) -> Result<(), Check> {
        let rd = std::fs::read_dir(&self.0).map_err(|e| Error::Win32 {
            call: "read_dir (update)",
            code: e.raw_os_error().map_or(0, |c| c as u32),
        })?;
        for e in rd.filter_map(Result::ok) {
            delete_checked(&e.path())?;
        }
        Ok(())
    }

    /// Writes `bytes` as `name` (`CREATE_NEW`, checked by handle, flushed) and closes it, so
    /// msiexec can read it. Returns its path.
    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, Check> {
        let path = self.0.join(name);
        let f = File::open(&path, GENERIC_WRITE | READ_CONTROL, 0, CREATE_NEW, false)?;
        check_file(&f, &path)?;
        f.write_all(bytes)?;
        f.flush()?;
        Ok(path)
    }
}

/// `%SystemRoot%\System32\msiexec.exe /i "<package>" /qn /norestart`, not waited for (ADR-0032
/// §3): no `PATH` search, no shell, no window, fixed arguments.
pub fn start_msiexec(package: &Path) -> Result<(), Error> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(system_dir()?.join("msiexec.exe"))
        .arg("/i")
        .arg(package)
        .args(["/qn", "/norestart"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| Error::Win32 {
            call: "msiexec (start)",
            code: e.raw_os_error().map_or(0, |c| c as u32),
        })
}

/// Creates `path` with the protected DACL unless it exists. An existing level is left as it is.
fn create_protected(path: &Path) -> Result<(), Error> {
    let sddl = wide("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)");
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
    let p = wide_path(path);
    // SAFETY: NUL-terminated path; `sa` and its descriptor live for the call.
    if unsafe { CreateDirectoryW(p.as_ptr(), &sa) } == 0 {
        let e = last("CreateDirectoryW");
        if !matches!(
            e,
            Error::Win32 {
                code: ERROR_ALREADY_EXISTS,
                ..
            }
        ) {
            return Err(e);
        }
    }
    Ok(())
}
