//! WIN-01 lab tests: a real session on a Windows desktop (ADR-0017 rule 2). Run by the lab
//! battery with `cargo test --workspace --release --locked -- --ignored`; they need an elevated
//! administrator or a member of Performance Log Users (FX-07).
//!
//! Stimuli are `localhost` and this machine's own name: Dnscache answers both locally, so the
//! tests send nothing to the network and change no setting. Assertion messages carry counts
//! only, never names.
#![cfg(windows)]

use hostspd_core::Event;
use hostspd_win::{Config, Input, Session};
use std::net::ToSocketAddrs;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

fn config(name: &str) -> Config {
    Config {
        name: format!("hostspd-win01-{name}"),
        ..Config::default()
    }
}

/// Resolves local names in `threads` threads until `stop` is set.
fn load(threads: usize, stop: &Arc<AtomicBool>) -> Vec<JoinHandle<()>> {
    let names = [
        "localhost".to_owned(),
        std::env::var("COMPUTERNAME").unwrap_or_default(),
    ];
    (0..threads)
        .map(|_| {
            let stop = Arc::clone(stop);
            let names = names.clone();
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    for n in names.iter().filter(|n| !n.is_empty()) {
                        let _ = (n.as_str(), 0).to_socket_addrs();
                    }
                }
            })
        })
        .collect()
}

fn session_exists(name: &str) -> bool {
    Command::new("logman")
        .args(["query", name, "-ets"])
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
#[ignore = "needs:windows-lab"]
fn own_lookups_decode_with_identity_and_dnscache_provenance() {
    let mut s = Session::start(&config("decode")).unwrap();
    let resolver = match s.next(Duration::from_secs(1)) {
        Some(Input::Resolver(Some(pid))) => pid,
        other => panic!("first input must be the Dnscache PID, got {other:?}"),
    };
    std::thread::sleep(Duration::from_millis(500));
    let me = std::process::id();
    let stop = Arc::new(AtomicBool::new(false));
    let threads = load(1, &stop);
    let (mut requests, mut identified, mut lookups, mut from_dnscache) = (0, 0, 0, 0);
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        match s.next(Duration::from_millis(100)) {
            Some(Input::Event(Event::Request(r))) if r.pid == me => {
                requests += 1;
                if r.identity.is_some() && r.start_key != 0 {
                    identified += 1;
                }
            }
            Some(Input::Event(Event::CacheLookup(l))) if l.client_pid == me => {
                lookups += 1;
                if l.header_pid == resolver && l.qtype != 0 {
                    from_dnscache += 1;
                }
            }
            _ => {}
        }
    }
    stop.store(true, Ordering::Relaxed);
    threads.into_iter().for_each(|t| t.join().unwrap());
    let c = s.counters();
    assert!(requests > 0, "no 3006 from this process");
    assert_eq!(identified, requests, "3006 without SID/session/start key");
    assert!(lookups > 0, "no 3018 for this process");
    assert_eq!(from_dnscache, lookups, "3018 not from the Dnscache PID");
    assert_eq!(
        (
            c.unknown_version,
            c.undecodable,
            c.no_start_key,
            c.not_network_service
        ),
        (0, 0, 0, 0),
        "{c:?}"
    );
}

/// ADR-0018 validation: a real loss in the session reaches the consumer as `Event::Lost`.
#[test]
#[ignore = "needs:windows-lab"]
fn forced_loss_reaches_the_consumer_as_lost() {
    let mut cfg = config("loss");
    cfg.buffer_kb = 4;
    cfg.min_buffers = 2;
    cfg.max_buffers = 2;
    cfg.callback_spin = Duration::from_micros(1000);
    let mut s = Session::start(&cfg).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let threads = load(4, &stop);
    let mut lost = 0;
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        if let Some(Input::Event(Event::Lost)) = s.next(Duration::from_millis(100)) {
            lost += 1;
        }
    }
    stop.store(true, Ordering::Relaxed);
    threads.into_iter().for_each(|t| t.join().unwrap());
    let c = s.counters();
    assert!(lost > 0, "no Event::Lost under forced loss: {c:?}");
    assert!(c.lost_records + c.kernel_loss > 0, "{c:?}");
}

/// No forced loss: a normal session under the same load reports none.
#[test]
#[ignore = "needs:windows-lab"]
fn no_loss_without_pressure() {
    let mut s = Session::start(&config("noloss")).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let threads = load(4, &stop);
    let mut lost = 0;
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if let Some(Input::Event(Event::Lost)) = s.next(Duration::from_millis(100)) {
            lost += 1;
        }
    }
    stop.store(true, Ordering::Relaxed);
    threads.into_iter().for_each(|t| t.join().unwrap());
    let c = s.counters();
    assert_eq!(lost, 0, "{c:?}");
    assert!(c.queued > 0, "{c:?}");
}

#[test]
#[ignore = "needs:windows-lab"]
fn dropping_the_session_stops_it() {
    let s = Session::start(&config("drop")).unwrap();
    assert!(s.is_running());
    assert!(session_exists("hostspd-win01-drop"));
    drop(s);
    assert!(!session_exists("hostspd-win01-drop"));
}

#[test]
#[ignore = "needs:windows-lab"]
fn names_outside_hostspd_are_refused() {
    let cfg = Config {
        name: "EventLog-System".into(),
        ..Config::default()
    };
    assert_eq!(Session::start(&cfg).err(), Some(hostspd_win::Error::Name));
}

#[test]
#[ignore = "needs:windows-lab"]
fn build_and_dnscache_are_readable() {
    let (build, _ubr) = hostspd_win::windows_build().unwrap();
    assert!(build >= 26300);
    assert!(hostspd_win::dnscache_pid().is_some());
}
