//! Lab driver for the hosts writer (WRT-01): plays the agent's side of ADR-0023 rule 2 through
//! `hostspd_win::ui::writer` and prints one line per answer. Test infrastructure, not product
//! code; the editor (AGT-04) is the real caller.
//!
//! ```text
//! writer-drive save <content file> [--wrong-hash]   one Save; expected = SHA-256 of hosts now
//! writer-drive list                                   ListBackups, then close
//! writer-drive restore-newest                         ListBackups, then Restore of the newest
//! writer-drive restore <id>                           one Restore
//! writer-drive update <msi> <sig> <X.Y.Z>             one InstallUpdate (ADR-0032)
//! writer-drive bad-version | oversize | wrong-kind    malformed first frame
//! writer-drive check <path>                           the protected-path check only
//! writer-drive pipe-taken                             a second instance of a pipe name fails
//! ```
//! `--writer <path>` (before the command) starts another writer path; the product path is
//! `<ProgramFiles>\hostspd\hostspd-writer.exe`.

#[cfg(not(windows))]
fn main() {
    eprintln!("writer-drive runs only on Windows");
}

#[cfg(windows)]
fn main() {
    std::process::exit(win::main());
}

#[cfg(windows)]
mod win {
    use hostspd_core::writer::{MAX_CONTENT, Reply, Request};
    use hostspd_win::ui::writer::{Failure, Session, sha256, writer_path};
    use std::path::PathBuf;
    use std::time::Duration;

    fn hosts_hash() -> Result<[u8; 32], String> {
        let root = std::env::var_os("SystemRoot").ok_or("no SystemRoot")?;
        let p = PathBuf::from(root).join(r"System32\drivers\etc\hosts");
        let b = std::fs::read(p).map_err(|e| e.to_string())?;
        sha256(&b).map_err(|e| e.to_string())
    }

    fn print_reply(r: &Reply) {
        match r {
            Reply::Result { code, detail } => println!("result={code:?} detail={detail}"),
            Reply::Backups(v) => {
                println!("backups={}", v.len());
                for b in v {
                    println!("backup id={} size={}", b.id, b.size);
                }
            }
        }
    }

    fn fail(f: &Failure) -> i32 {
        println!("failure={f:?}");
        0
    }

    pub fn main() -> i32 {
        let mut args: Vec<String> = std::env::args().skip(1).collect();
        let writer = match args.iter().position(|a| a == "--writer") {
            Some(i) if i + 1 < args.len() => {
                let p = PathBuf::from(args.remove(i + 1));
                args.remove(i);
                p
            }
            _ => match writer_path() {
                Ok(p) => p,
                Err(e) => {
                    println!("failure=writer_path {e}");
                    return 1;
                }
            },
        };
        let cmd = args.first().map(String::as_str).unwrap_or("");
        match cmd {
            "check" => {
                let p = PathBuf::from(args.get(1).map(String::as_str).unwrap_or(""));
                match hostspd_win::files::check_protected(&p) {
                    Ok(()) => println!("protected=true"),
                    Err(u) => println!("protected=false reason=[{u}]"),
                }
                return 0;
            }
            "pipe-taken" => {
                match hostspd_win::ui::writer::pipe_taken_check() {
                    Ok(refused) => println!("second_instance_refused={refused}"),
                    Err(e) => println!("failure={e}"),
                }
                return 0;
            }
            _ => {}
        }
        let expected = match hosts_hash() {
            Ok(h) => h,
            Err(e) => {
                println!("failure=hosts {e}");
                return 1;
            }
        };
        let s = match Session::start(&writer) {
            Ok(s) => s,
            Err(f) => return fail(&f),
        };
        println!("connected=true");
        let sent = match cmd {
            "save" => {
                let content = match args.get(1).map(std::fs::read) {
                    Some(Ok(c)) => c,
                    _ => {
                        println!("failure=content file");
                        return 1;
                    }
                };
                let expected = if args.iter().any(|a| a == "--wrong-hash") {
                    [0x5a; 32]
                } else {
                    expected
                };
                s.send(&Request::Save { expected, content })
            }
            "list" | "restore-newest" => {
                if let Err(f) = s.send(&Request::ListBackups) {
                    return fail(&f);
                }
                let r = match s.recv() {
                    Ok(r) => r,
                    Err(f) => return fail(&f),
                };
                print_reply(&r);
                match (cmd, r) {
                    ("restore-newest", Reply::Backups(v)) if !v.is_empty() => {
                        s.send(&Request::Restore {
                            backup: v[0].id,
                            expected,
                        })
                    }
                    _ => {
                        drop(s);
                        return 0;
                    }
                }
            }
            "restore" => {
                let id = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0);
                s.send(&Request::Restore {
                    backup: id,
                    expected,
                })
            }
            "update" => {
                let (msi, sig, version) = match (
                    args.get(1).map(std::fs::read),
                    args.get(2).map(std::fs::read),
                    args.get(3)
                        .and_then(|v| hostspd_core::update::parse_version(v)),
                ) {
                    (Some(Ok(m)), Some(Ok(s)), Some(v)) => (m, s, v),
                    _ => {
                        println!("failure=update arguments");
                        return 1;
                    }
                };
                let Ok(signature) = <[u8; 64]>::try_from(sig.as_slice()) else {
                    println!("failure=signature is not 64 bytes");
                    return 1;
                };
                s.send(&Request::InstallUpdate {
                    version,
                    signature,
                    msi,
                })
            }
            "bad-version" => s.send_raw(&[2, 0x81, 0, 0, 0, 0]),
            "wrong-kind" => s.send_raw(&[1, 0x02, 0, 0, 0, 0]),
            "oversize" => {
                let len = u32::try_from(32 + MAX_CONTENT + 1).unwrap_or(u32::MAX);
                let mut h = vec![1, 0x80];
                h.extend_from_slice(&len.to_le_bytes());
                s.send_raw(&h)
            }
            other => {
                println!("failure=unknown command {other}");
                return 1;
            }
        };
        if let Err(f) = sent {
            return fail(&f);
        }
        match s.recv() {
            Ok(r) => print_reply(&r),
            Err(f) => {
                fail(&f);
            }
        }
        println!("writer_exit={:?}", s.wait(Duration::from_secs(10)));
        0
    }
}
