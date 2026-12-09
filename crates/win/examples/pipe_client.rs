//! Lab client for SVC-02, not a product binary (the agent is AGT-01): connects to the service
//! pipe as the agent would, sends `Hello`, and prints what it receives, one line each:
//!
//! ```text
//! owner <S-1-...>            the pipe owner (should be the service SID)
//! hello <instance>
//! resolution <name> <class> <addr>,...
//! events-lost | hosts-changed | dropped <n>
//! end <timeout|closed|error ...>
//! ```
//!
//! `pipe_client <seconds> [--resolve <name> <count>]`. Exits 0 if it ran for `<seconds>` without
//! a protocol error, 2 if it could not connect, 3 on a protocol error or a closed pipe. It prints
//! the names it receives: its output belongs to the lab, never to a public summary.
//!
//! `--resolve` is the lab stimulus (SVC-02's two-session run): 3 s after the Hello it resolves
//! `<name>` `<count>` times, every 500 ms, as this process's user and session. It exists because
//! a test account's process in session 0 cannot start PowerShell (no desktop access,
//! 0xC0000142). The product agent never resolves anything (R-04).
use std::process::ExitCode;

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("Windows only");
    ExitCode::FAILURE
}

#[cfg(windows)]
fn main() -> ExitCode {
    client::run()
}

#[cfg(windows)]
mod client {
    use hostspd_core::ipc::{ClientMsg, Error, ServerMsg};
    use hostspd_core::{Class, Signal};
    use hostspd_win::pipe;
    use std::process::ExitCode;
    use std::time::{Duration, Instant};

    fn class(c: Class) -> &'static str {
        match c {
            Class::Confirmed(Signal::S1Companion) => "confirmed-s1",
            Class::Confirmed(Signal::S2BypassCache) => "confirmed-s2",
            Class::Inferred => "inferred",
            Class::Unknown => "unknown",
        }
    }

    fn line(m: &ServerMsg) -> String {
        match m {
            ServerMsg::Hello { instance } => format!("hello {instance}"),
            ServerMsg::Resolution(r) => {
                let addrs: Vec<String> = r.addrs.iter().map(ToString::to_string).collect();
                format!(
                    "resolution {} {} {}",
                    r.name,
                    class(r.class),
                    addrs.join(",")
                )
            }
            ServerMsg::EventsLost => "events-lost".into(),
            ServerMsg::Dropped { count } => format!("dropped {count}"),
            ServerMsg::HostsChanged => "hosts-changed".into(),
        }
    }

    pub fn run() -> ExitCode {
        let args: Vec<String> = std::env::args().collect();
        let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
        let stimulus = match args.get(2..) {
            Some([flag, name, count]) if flag == "--resolve" => {
                Some((name.clone(), count.parse::<u32>().unwrap_or(0)))
            }
            _ => None,
        };
        let conn = match pipe::connect(pipe::NAME) {
            Ok(c) => c,
            Err(e) => {
                println!("end error connect {e}");
                return ExitCode::from(2);
            }
        };
        match conn.owner() {
            Ok(o) => println!(
                "owner {}",
                pipe::sid_string(&o).unwrap_or_else(|| "?".into())
            ),
            Err(e) => println!("owner ? {e}"),
        }
        let mut hello = Vec::new();
        if ClientMsg::Hello.encode(&mut hello).is_err() || conn.write_all(&hello).is_err() {
            println!("end error hello");
            return ExitCode::from(3);
        }
        if let Some((name, count)) = stimulus {
            std::thread::spawn(move || {
                use std::net::ToSocketAddrs;
                std::thread::sleep(Duration::from_secs(3));
                for _ in 0..count {
                    let _ = (name.as_str(), 0).to_socket_addrs();
                    std::thread::sleep(Duration::from_millis(500));
                }
            });
        }
        let deadline = Instant::now() + Duration::from_secs(secs);
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        while Instant::now() < deadline {
            match conn.available() {
                Ok(0) => {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
                Ok(_) => {}
                Err(_) => {
                    println!("end closed");
                    return ExitCode::from(3);
                }
            }
            match conn.read(&mut chunk) {
                Ok(n) if n > 0 => buf.extend_from_slice(chunk.get(..n).unwrap_or_default()),
                Ok(_) | Err(_) => {
                    println!("end closed");
                    return ExitCode::from(3);
                }
            }
            loop {
                match ServerMsg::decode(&buf) {
                    Ok((m, used)) => {
                        println!("{}", line(&m));
                        buf.drain(..used);
                    }
                    Err(Error::Truncated) => break,
                    Err(e) => {
                        println!("end error protocol {e:?}");
                        return ExitCode::from(3);
                    }
                }
            }
        }
        println!("end timeout");
        ExitCode::SUCCESS
    }
}
