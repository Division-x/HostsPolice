//! Lab harness for WIN-01, not a product binary: `hostspd-win` + `hostspd-core` printing
//! detections in the line format of the PoC's `--console` mode, which FX-11 and FX-15 score:
//!
//! `<unix ms> <name> -> <addr>, ... | <class> | session <id> pid <pid>`
//!
//! `cargo build -p hostspd-win --example console --release`, then
//! `console.exe [--console] --for <secs>`. Counters go to stderr at the end. Like the product it
//! never resolves a name itself (R-04). Per-user routing is SVC-01's: this prints every
//! attributed detection with its session.
use std::process::ExitCode;

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("Windows only");
    ExitCode::FAILURE
}

#[cfg(windows)]
fn main() -> ExitCode {
    harness::run()
}

#[cfg(windows)]
mod harness {
    use hostspd_core::{Class, Detector, Hosts, Signal};
    use hostspd_win::{Config, Input, Session};
    use std::io::Write;
    use std::process::ExitCode;
    use std::time::{Duration, Instant, SystemTime};

    fn read_hosts(path: &str) -> (Hosts, Option<SystemTime>) {
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let text = std::fs::read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        (Hosts::parse(&text), mtime)
    }

    fn label(c: Class) -> Option<&'static str> {
        match c {
            Class::Confirmed(Signal::S2BypassCache) => Some("Confirmed (S2 bypass-cache hit)"),
            Class::Confirmed(Signal::S1Companion) => Some("Confirmed (S1 hosts-only companion)"),
            Class::Inferred => Some("Inferred (matches hosts, no resolver signal)"),
            Class::Unknown => None,
        }
    }

    fn unix_ms() -> u128 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default()
    }

    pub fn run() -> ExitCode {
        let args: Vec<String> = std::env::args().collect();
        let secs = args
            .iter()
            .position(|a| a == "--for")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(86_400);
        let mut session = match Session::start(&Config::default()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("hostspd-win console: {e}");
                return ExitCode::FAILURE;
            }
        };
        let build = hostspd_win::build();
        let mut detector = Detector::new(build);
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let path = format!(r"{root}\System32\drivers\etc\hosts");
        let (mut hosts, mut mtime) = read_hosts(&path);
        let start = Instant::now();
        let end = start + Duration::from_secs(secs);
        let mut next_hosts = start + Duration::from_secs(1);
        let mut out = std::io::stdout().lock();
        while Instant::now() < end {
            let now = start.elapsed().as_millis() as u64;
            let mut found = match session.next(Duration::from_millis(50)) {
                Some(Input::Event(e)) => detector.feed(e, now, &hosts),
                Some(Input::Resolver(pid)) => {
                    detector.set_resolver(pid);
                    Vec::new()
                }
                None if !session.is_running() => {
                    eprintln!("hostspd-win console: the session ended");
                    break;
                }
                None => Vec::new(),
            };
            found.extend(detector.tick(now, &hosts));
            for d in found {
                let Some(label) = label(d.class) else {
                    continue;
                };
                let addrs: Vec<String> = d.addrs.iter().map(ToString::to_string).collect();
                let _ = writeln!(
                    out,
                    "{} {} -> {} | {label} | session {} pid {}",
                    unix_ms(),
                    d.name,
                    addrs.join(", "),
                    d.identity.session,
                    d.pid
                );
                let _ = out.flush();
            }
            if Instant::now() >= next_hosts {
                next_hosts = Instant::now() + Duration::from_secs(1);
                let (h, m) = read_hosts(&path);
                if m != mtime {
                    hosts = h;
                    mtime = m;
                }
            }
        }
        eprintln!(
            "build {build:?}; session {:?}; detector {:?}",
            session.counters(),
            detector.counters()
        );
        ExitCode::SUCCESS
    }
}
