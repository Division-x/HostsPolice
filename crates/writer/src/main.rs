//! `hostspd-writer`: the only elevated code in the product (ADR-0016 rule 4, ADR-0023). The agent
//! starts it through UAC for one save, restore or update (ADR-0032); it then exits.
//!
//! - **No input but the pipe.** No arguments, environment variables or configuration are read;
//!   every path comes from the system (`GetSystemDirectoryW`, `FOLDERID_ProgramData`). No window,
//!   no console output, no log: results travel only on the pipe (ADR-0012, invariant 6).
//! - **Channel** (rule 2): DLL search limited to System32 first; the parent must be older than
//!   this process; the pipe `hostspd-writer-<parent PID>` is accepted only if the parent serves
//!   it. Otherwise the writer exits without reading (exit code 2).
//! - **Operations** (rule 3, [`hostspd_core::writer`]): one `Save` or `Restore`, or
//!   `ListBackups` followed by at most one `Restore`; 5 minutes without a frame ends it. A bad
//!   frame is answered with `Rejected`.
//! - **Sequence** (rule 4): path and `DataBasePath` → `etc` and `hosts` opened by handle and
//!   checked → read and hash under that handle → backup, flushed → temporary file → `ReplaceFileW`
//!   → owner, group and DACL written back → verify → `ipconfig /flushdns` → 5 s watch window.
//!   Every failure before the replace leaves `hosts` untouched.
//! - **Backups** (rule 5): `<ProgramData>\hostspd\backups`, created protected or refused if a
//!   level someone else made fails the check; the newest 20 kept.
//! - **Update** (ADR-0032 §3): the package's SHA-256 → its manifest verified against the key
//!   compiled in ([`hostspd_core::update::PUBLIC_KEY`]) → version above this writer's own → the
//!   earlier packages deleted from `<ProgramData>\hostspd\update` (protected, checked like the
//!   backups) → the package written there → `msiexec /i <it> /qn /norestart` started, not
//!   waited for → `UpdateStarted` → exit, so this executable is not in use when msiexec
//!   replaces it.
//!
//! Exit codes: 0 after a result was sent, 2 channel refused, 3 hardening failed, 4 pipe error.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("hostspd-writer runs only on Windows, started by the agent");
    ExitCode::FAILURE
}

#[cfg(windows)]
fn main() -> ExitCode {
    ExitCode::from(run::main())
}

#[cfg(windows)]
mod run {
    use hostspd_core::update;
    use hostspd_core::writer::{
        self as proto, Backup, Code, HEADER, Hash, MAX_CONTENT, Reply, Request,
    };
    use hostspd_win::Error;
    use hostspd_win::pipe::Conn;
    use hostspd_win::writer::{self as w, FolderError};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// How long the writer waits for its parent's pipe (rule 2).
    const PIPE_WAIT: Duration = Duration::from_secs(10);
    /// How long the writer waits for a frame (rule 3, consequences).
    const FRAME_WAIT: Duration = Duration::from_secs(300);
    /// The watch window after a verified write (rule 4 step 10, T12).
    const WATCH: Duration = Duration::from_secs(5);

    type Outcome = (Code, u32);

    pub fn main() -> u8 {
        if w::harden().is_err() {
            return 3;
        }
        let Ok(parent) = w::Parent::get() else {
            return 2;
        };
        let Ok(conn) = parent.connect(PIPE_WAIT) else {
            return 2;
        };
        match serve(&Arc::new(conn)) {
            Ok(()) => 0,
            Err(_) => 4,
        }
    }

    fn detail(e: &Error) -> u32 {
        match e {
            Error::Win32 { code, .. } => *code,
            Error::Name | Error::Thread | Error::NotService => 0,
        }
    }

    fn serve(conn: &Arc<Conn>) -> Result<(), Error> {
        let outcome = match read_request(conn)? {
            Err(_) => (Code::Rejected, 0),
            Ok(Request::Save { expected, content }) => sequence(&expected, &content),
            Ok(Request::Restore { backup, expected }) => restore(backup, &expected),
            Ok(Request::InstallUpdate {
                version,
                signature,
                msi,
            }) => install(version, &signature, &msi),
            Ok(Request::ListBackups) => match list() {
                Err(o) => o,
                Ok(entries) => {
                    send(conn, &Reply::Backups(entries))?;
                    match read_request(conn) {
                        // The agent closed the pipe: the user picked nothing.
                        Err(_) => return Ok(()),
                        Ok(Ok(Request::Restore { backup, expected })) => restore(backup, &expected),
                        Ok(
                            Ok(
                                Request::Save { .. }
                                | Request::ListBackups
                                | Request::InstallUpdate { .. },
                            )
                            | Err(_),
                        ) => (Code::Rejected, 0),
                    }
                }
            },
        };
        send(
            conn,
            &Reply::Result {
                code: outcome.0,
                detail: outcome.1,
            },
        )
    }

    fn send(conn: &Conn, r: &Reply) -> Result<(), Error> {
        let mut out = Vec::new();
        r.encode(&mut out).map_err(|_| Error::Win32 {
            call: "encode reply",
            code: 0,
        })?;
        conn.write_all(&out)
    }

    /// One request, or the protocol error that rejects it. A pipe error, or no frame within
    /// [`FRAME_WAIT`], is the outer error.
    fn read_request(conn: &Arc<Conn>) -> Result<Result<Request, proto::Error>, Error> {
        let (tx, rx) = channel::<()>();
        let dog = {
            let c = Arc::clone(conn);
            std::thread::spawn(move || {
                if rx.recv_timeout(FRAME_WAIT) == Err(RecvTimeoutError::Timeout) {
                    c.cancel();
                }
            })
        };
        let r = (|| {
            let mut h = [0u8; HEADER];
            conn.read_exact(&mut h)?;
            let (kind, len) = match proto::header(&h, true) {
                Ok(x) => x,
                Err(e) => return Ok(Err(e)),
            };
            let mut body = vec![0u8; len];
            conn.read_exact(&mut body)?;
            Ok(Request::decode_body(kind, &body))
        })();
        drop(tx);
        let _ = dog.join();
        r
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }

    fn open_backups() -> Result<w::Backups, Outcome> {
        w::Backups::open().map_err(|e| match e {
            FolderError::Unsafe(_) => (Code::Unsafe, 0),
            FolderError::Io(e) => (Code::BackupFailed, detail(&e)),
        })
    }

    fn read_backup(b: &w::Backups, id: u64) -> Result<Vec<u8>, Outcome> {
        let f = w::open_checked(&b.file(id)).map_err(|c| (Code::Unsafe, c.detail()))?;
        match f.read_to_end(MAX_CONTENT) {
            Ok(Some(bytes)) => Ok(bytes),
            Ok(None) => Err((Code::Rejected, 0)),
            Err(e) => Err((Code::Unsafe, detail(&e))),
        }
    }

    /// The newest 20 backups that pass the handle checks.
    fn list() -> Result<Vec<Backup>, Outcome> {
        let b = open_backups()?;
        let ids = b.ids().map_err(|e| (Code::BackupFailed, detail(&e)))?;
        Ok(proto::listed(&ids)
            .into_iter()
            .filter_map(|id| {
                let bytes = read_backup(&b, id).ok()?;
                Some(Backup {
                    id,
                    size: u32::try_from(bytes.len()).ok()?,
                    sha256: w::sha256(&bytes).ok()?,
                })
            })
            .collect())
    }

    fn restore(id: u64, expected: &Hash) -> Outcome {
        let content = match open_backups().and_then(|b| {
            let ids = b.ids().map_err(|e| (Code::BackupFailed, detail(&e)))?;
            if !proto::listed(&ids).contains(&id) {
                return Err((Code::Rejected, 0));
            }
            read_backup(&b, id)
        }) {
            Ok(c) => c,
            Err(o) => return o,
        };
        sequence(expected, &content)
    }

    /// ADR-0032 §3: signature, version, protected folder, msiexec. Nothing is written before the
    /// first two checks pass.
    fn install(version: update::Version, signature: &[u8; update::SIG_LEN], msi: &[u8]) -> Outcome {
        if msi.len() > update::MAX_MSI {
            return (Code::Rejected, 0);
        }
        let manifest = match w::sha256(msi) {
            Ok(h) => update::manifest(version, &h),
            Err(e) => return (Code::BadSignature, detail(&e)),
        };
        match w::verify_p256(&update::PUBLIC_KEY, &manifest, signature) {
            Ok(true) => {}
            Ok(false) => return (Code::BadSignature, 0),
            Err(e) => return (Code::BadSignature, detail(&e)),
        }
        if !update::is_newer(version, env!("CARGO_PKG_VERSION")) {
            return (Code::Rejected, 0);
        }
        let folder = match w::UpdateFolder::open() {
            Ok(f) => f,
            Err(FolderError::Unsafe(_)) => return (Code::Unsafe, 0),
            Err(FolderError::Io(e)) => return (Code::WriteFailed, detail(&e)),
        };
        if let Err(c) = folder.clear() {
            return (Code::Unsafe, c.detail());
        }
        let package = match folder.write(&update::msi_name(version), msi) {
            Ok(p) => p,
            Err(c) => return (Code::WriteFailed, c.detail()),
        };
        match w::start_msiexec(&package) {
            Ok(()) => (Code::UpdateStarted, 0),
            Err(e) => (Code::StartFailed, detail(&e)),
        }
    }

    fn hash_of(path: &Path) -> Option<Hash> {
        let f = w::open_checked(path).ok()?;
        w::sha256(&f.read_to_end(MAX_CONTENT).ok()??).ok()
    }

    /// The outcome whose code wins (ADR-0023 rule 3's order).
    fn first(a: Outcome, b: Outcome) -> Outcome {
        if b.0.first(a.0) == a.0 { a } else { b }
    }

    /// ADR-0023 rule 4, steps 1 to 10.
    fn sequence(expected: &Hash, content: &[u8]) -> Outcome {
        if content.len() > MAX_CONTENT {
            return (Code::Rejected, 0);
        }
        // 1. Path.
        let Ok((etc, hosts)) = w::hosts_paths() else {
            return (Code::Unsafe, 0);
        };
        match w::database_path_is_default(&etc) {
            Ok(true) => {}
            Ok(false) => return (Code::Unsafe, 0),
            Err(e) => return (Code::Unsafe, detail(&e)),
        }
        // 2. Open by handle.
        let _etc = match w::open_etc(&etc) {
            Ok(f) => f,
            Err(c) => return (Code::Unsafe, c.detail()),
        };
        let locked = match w::Locked::open(&hosts) {
            Ok(l) => l,
            Err(c) => return (Code::Unsafe, c.detail()),
        };
        // 3. Read and hash under the same handle.
        let current = match locked.0.read_to_end(MAX_CONTENT) {
            Ok(Some(b)) => b,
            Ok(None) => return (Code::Rejected, 0),
            Err(e) => return (Code::Unsafe, detail(&e)),
        };
        let sd = match locked.0.security() {
            Ok(sd) => sd,
            Err(e) => return (Code::Unsafe, detail(&e)),
        };
        match locked.read_only() {
            Ok(false) => {}
            Ok(true) => return (Code::ReadOnly, 0),
            Err(e) => return (Code::Unsafe, detail(&e)),
        }
        match w::sha256(&current) {
            Ok(h) if &h == expected => {}
            Ok(_) => return (Code::Conflict, 0),
            Err(e) => return (Code::Unsafe, detail(&e)),
        }
        // 4. Backup, flushed, then retention (its failures do not stop the save).
        let backups = match open_backups() {
            Ok(b) => b,
            Err(o) => return o,
        };
        let mut ids = backups.ids().unwrap_or_default();
        let id = proto::next_backup_id(now_ms(), &ids);
        if let Err(c) = backups.write(id, &current) {
            return (Code::BackupFailed, c.detail());
        }
        ids.push(id);
        for old in proto::expired(&ids) {
            let _ = w::delete_checked(&backups.file(old));
        }
        // 5. Temporary file. 6. Replace, with the step-2 handle still open.
        let Ok(want) = w::sha256(content) else {
            return (Code::WriteFailed, 0);
        };
        let temp = match w::write_temp(&etc, content) {
            Ok(p) => p,
            Err(c) => return (Code::WriteFailed, c.detail()),
        };
        if let Err(e) = w::replace(&hosts, &temp) {
            let _ = w::delete_checked(&temp);
            return (Code::WriteFailed, detail(&e));
        }
        drop(locked);
        // 7. Descriptor.
        let mut out = (Code::Saved, 0);
        if let Err(c) = w::restore_security(&hosts, &sd) {
            out = (Code::SecurityNotRestored, c.detail());
        }
        // 8. Verify.
        if hash_of(&hosts) != Some(want) {
            return first(out, (Code::VerifyFailed, 0));
        }
        // 9. Flush, only after a verified write and when nothing failed before.
        if out.0 == Code::Saved {
            match w::flush_dns() {
                Ok(0) => {}
                Ok(c) => out = (Code::FlushFailed, c),
                Err(e) => out = (Code::FlushFailed, detail(&e)),
            }
        }
        // 10. Watch window (T12).
        std::thread::sleep(WATCH);
        if hash_of(&hosts) != Some(want) {
            out = first(out, (Code::ChangedAfterSave, 0));
        }
        out
    }
}
