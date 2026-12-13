//! `hostspd-service`: the detector service (SVC-01, ADR-0016). Started by the SCM as
//! `NT AUTHORITY\LocalService` with an unrestricted service SID and only
//! `SeChangeNotifyPrivilege`. It owns the real-time DNS-Client session ([`hostspd_win`]) and the
//! detector ([`hostspd_core`]), and hands power and session transitions to the detector.
//!
//! - One session for the service's life: no restart or re-enable on any FX-14 transition. A
//!   Dnscache restart only changes the resolver PID, which the session reports.
//! - Time-based logic runs on this process's monotonic clock at delivery, never on ETW
//!   timestamps (FX-14: 8.5 s off after one hibernation).
//! - A stop or shutdown stops the session and reports `SERVICE_STOPPED`. A session that ends on
//!   its own exits with code 2, so the SCM records a failure and its recovery actions apply.
//! - Output (SVC-02): the agent pipe of ADR-0016 rule 3 ([`hostspd_win::pipe`]), protocol
//!   ADR-0020. Each detection goes only to the agent connected for its `(SID, session)`; with
//!   none it is dropped and counted ([`route`]). Lost events and `hosts` changes are announced
//!   to every agent, without content. The pipe runs on its own threads and never blocks the ETW
//!   loop. If the pipe cannot be created (name taken) or stops accepting, the service exits with
//!   code 3, so the SCM records it and its recovery actions apply.
//! - A `lab-sink` build also writes detections to the file named by `--sink` ([`sink`]).
//! - Nothing here resolves a name, opens a user process or writes `hosts` (R-04, R-05).
// Off Windows only the tests use these; the service itself is Windows-only.
#![cfg_attr(not(windows), allow(dead_code))]

mod route;
mod sink;

use std::process::ExitCode;

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("hostspd-service runs only on Windows, under the SCM");
    ExitCode::FAILURE
}

#[cfg(windows)]
fn main() -> ExitCode {
    match hostspd_win::service::dispatch(service::run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hostspd-service: start it as a service ({e})");
            ExitCode::FAILURE
        }
    }
}

/// The power or session control as the detector's [`Transition`], if it is one.
fn transition(c: hostspd_win::control::Control) -> Option<hostspd_core::Transition> {
    use hostspd_core::Transition as T;
    use hostspd_win::control::{Control, Power, SessionChange as S};
    match c {
        Control::Power(Power::Suspend) => Some(T::Suspend),
        // One resume brings ResumeAutomatic and, if a user started it, ResumeSuspend: count one.
        Control::Power(Power::ResumeAutomatic) => Some(T::Resume),
        Control::Session(S::Lock, Some(id)) => Some(T::Lock(id)),
        Control::Session(S::Unlock, Some(id)) => Some(T::Unlock(id)),
        Control::Session(S::Logon, Some(id)) => Some(T::Logon(id)),
        Control::Session(S::Logoff, Some(id)) => Some(T::Logoff(id)),
        Control::Power(Power::ResumeSuspend | Power::PowerStatus | Power::Other(_))
        | Control::Session(
            S::Lock
            | S::Unlock
            | S::Logon
            | S::Logoff
            | S::ConsoleConnect
            | S::ConsoleDisconnect
            | S::RemoteConnect
            | S::RemoteDisconnect
            | S::Other(_),
            _,
        )
        | Control::Stop
        | Control::Shutdown
        | Control::Interrogate => None,
    }
}

#[cfg(windows)]
mod service {
    use crate::route::{Link, Notice, Router};
    use crate::sink::Sink;
    use hostspd_core::{Detector, Event, Hosts, Identity};
    use hostspd_win::pipe::{self, Conn};
    use hostspd_win::service::Service;
    use hostspd_win::{Config, Error, Input, Session};
    use std::sync::Arc;
    use std::thread::{Builder, JoinHandle};
    use std::time::{Duration, Instant, SystemTime};

    /// Exit codes the SCM records (`dwServiceSpecificExitCode`).
    const EXIT_SESSION_START: u32 = 1;
    const EXIT_SESSION_ENDED: u32 = 2;
    const EXIT_PIPE: u32 = 3;

    /// The Windows pipe as the router's [`Link`].
    struct Pipe(Conn);

    impl Link for Pipe {
        fn available(&self) -> Option<usize> {
            self.0.available().ok()
        }
        fn read(&self, buf: &mut [u8]) -> Option<usize> {
            self.0.read(buf).ok()
        }
        fn write_all(&self, buf: &[u8]) -> Option<()> {
            self.0.write_all(buf).ok()
        }
        fn identity(&self) -> Option<Identity> {
            self.0.client_identity().ok()
        }
        fn cancel(&self) {
            self.0.cancel();
        }
    }

    /// Accepts agents until the pipe fails; one thread per admitted connection. Returns the
    /// error that stopped it. Threads still running end with the process.
    fn accept(mut server: pipe::Server, router: Arc<Router>, instance: u64) -> Error {
        loop {
            let conn = match server.accept() {
                Ok(c) => c,
                Err(e) => return e,
            };
            // No slot: `conn` is dropped here, which closes it (counted as refused).
            let Some(slot) = router.slot() else { continue };
            let r = Arc::clone(&router);
            let link: Arc<dyn Link> = Arc::new(Pipe(conn));
            // A failed spawn drops the closure, its connection and its slot.
            let _ = Builder::new().name("agent".into()).spawn(move || {
                r.serve(link, instance);
                drop(slot);
            });
        }
    }

    fn read_hosts(path: &str) -> (Hosts, Option<SystemTime>) {
        let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let text = std::fs::read(path)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        (Hosts::parse(&text), mtime)
    }

    pub fn run(svc: &Service) -> u32 {
        let mut sink = Sink::open();
        let mut session = match Session::start(&Config::default()) {
            Ok(s) => s,
            Err(e) => {
                sink.note(&format!("session start failed: {e}"));
                return EXIT_SESSION_START;
            }
        };
        let server = match pipe::Server::create(pipe::NAME) {
            Ok(s) => s,
            Err(e) => {
                sink.note(&format!("pipe create failed: {e}"));
                return EXIT_PIPE;
            }
        };
        let router = Arc::new(Router::default());
        let instance = crate::route::new_instance();
        let acceptor: JoinHandle<Error> = match Builder::new().name("pipe".into()).spawn({
            let r = Arc::clone(&router);
            move || accept(server, r, instance)
        }) {
            Ok(h) => h,
            Err(_) => {
                sink.note("pipe thread failed to start");
                return EXIT_PIPE;
            }
        };
        svc.running();
        let build = hostspd_win::build();
        sink.note(&format!("running; build {build:?}"));
        let mut detector = Detector::new(build);
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let path = format!(r"{root}\System32\drivers\etc\hosts");
        let (mut hosts, mut mtime) = read_hosts(&path);
        let start = Instant::now();
        let mut next_hosts = start + Duration::from_secs(1);
        let mut next_counters = start + Duration::from_secs(10);
        let mut resolver_changes: u64 = 0;
        let mut exit = 0;
        while !svc.stopping() {
            let now = start.elapsed().as_millis() as u64;
            let mut found = match session.next(Duration::from_millis(50)) {
                Some(Input::Event(e)) => {
                    if e == Event::Lost {
                        router.broadcast(Notice::EventsLost);
                    }
                    detector.feed(e, now, &hosts)
                }
                Some(Input::Resolver(pid)) => {
                    resolver_changes += 1;
                    sink.note(&format!("resolver {pid:?}"));
                    detector.set_resolver(pid);
                    Vec::new()
                }
                None if !session.is_running() => {
                    sink.note("session ended");
                    exit = EXIT_SESSION_ENDED;
                    break;
                }
                None => Vec::new(),
            };
            while let Some(c) = svc.next(Duration::ZERO) {
                sink.note(&format!("control {c:?}"));
                if let Some(t) = crate::transition(c) {
                    detector.transition(t);
                }
            }
            found.extend(detector.tick(now, &hosts));
            for d in &found {
                sink.detection(d);
                router.route(d);
            }
            if acceptor.is_finished() {
                match acceptor.join() {
                    Ok(e) => sink.note(&format!("pipe stopped: {e}")),
                    Err(_) => sink.note("pipe thread ended"),
                }
                exit = EXIT_PIPE;
                break;
            }
            if Instant::now() >= next_counters {
                next_counters = Instant::now() + Duration::from_secs(10);
                sink.note(&format!(
                    "counters {:?} {:?} {:?} resolver_changes {resolver_changes} controls_dropped {}",
                    session.counters(),
                    detector.counters(),
                    router.counters(),
                    svc.dropped()
                ));
            }
            if Instant::now() >= next_hosts {
                next_hosts = Instant::now() + Duration::from_secs(1);
                let (h, m) = read_hosts(&path);
                if m != mtime {
                    hosts = h;
                    mtime = m;
                    router.broadcast(Notice::HostsChanged);
                }
            }
        }
        let (sc, dc) = (session.counters(), detector.counters());
        drop(session);
        sink.note(&format!(
            "stopped; counters {sc:?} {dc:?} {:?} resolver_changes {resolver_changes} controls_dropped {}",
            router.counters(),
            svc.dropped()
        ));
        exit
    }
}

#[cfg(test)]
mod tests {
    use super::transition;
    use hostspd_core::Transition as T;
    use hostspd_win::control::{Control, Power, SessionChange as S};

    #[test]
    fn controls_become_transitions() {
        let cases = [
            (Control::Power(Power::Suspend), Some(T::Suspend)),
            (Control::Power(Power::ResumeAutomatic), Some(T::Resume)),
            (Control::Power(Power::ResumeSuspend), None),
            (Control::Power(Power::PowerStatus), None),
            (Control::Session(S::Lock, Some(2)), Some(T::Lock(2))),
            (Control::Session(S::Unlock, Some(2)), Some(T::Unlock(2))),
            (Control::Session(S::Logon, Some(3)), Some(T::Logon(3))),
            (Control::Session(S::Logoff, Some(3)), Some(T::Logoff(3))),
            // No session ID: not handed over (it could not be attributed to a session).
            (Control::Session(S::Lock, None), None),
            (Control::Session(S::ConsoleConnect, Some(1)), None),
            (Control::Stop, None),
        ];
        for (c, t) in cases {
            assert_eq!(transition(c), t, "{c:?}");
        }
    }
}
