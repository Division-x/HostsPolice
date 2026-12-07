//! Option values, statuses and event order are taken from the FX-02 run 2 sequences
//! (`experiments/FX-02/analysis/run2-sequences.txt`), build 26300.9974.

use super::*;
use std::collections::HashMap;

const RESOLVER: u32 = 1892;
const PID: u32 = 7;
const KEY: u64 = 1;
// Option sets as observed.
const GAI_FIRST: u64 = 0xa08200040026000; // gai AF_UNSPEC, first family, plain cache lookup
const GAI_COMPANION: u64 = 0xa08200040026038; // the resolver's hosts-only companion
const RESOLVE_DNSNAME: u64 = 0x8200000030008; // bypass cache (S2)
const DNSQUERY_STD: u64 = 0x8200000000000; // single family, no bypass

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
}

fn user(n: u8) -> Identity {
    Identity {
        sid: vec![1, 5, 0, 0, 0, 0, 0, 5, 21, n],
        session: 1,
    }
}

fn hosts() -> Hosts {
    Hosts::parse(
        "192.0.2.10 h.hostspd.test\n\
         192.0.2.30 c.hostspd.test\n2001:db8::30 c.hostspd.test\n",
    )
}

fn req(name: &str, qtype: u16) -> Event {
    req_by(PID, KEY, name, qtype, Some(user(1)))
}

fn req_by(pid: u32, start_key: u64, name: &str, qtype: u16, id: Option<Identity>) -> Event {
    Event::Request(Request {
        pid,
        start_key,
        name: name.into(),
        qtype,
        identity: id,
    })
}

fn lk(blob: u64, name: &str, qtype: u16, options: u64, status: u32, addrs: &str) -> Event {
    Event::CacheLookup(Lookup {
        header_pid: RESOLVER,
        client_pid: PID,
        blob,
        name: name.into(),
        qtype,
        options,
        status,
        addrs: parse_results(addrs),
    })
}

fn detector(build: Build) -> Detector {
    let mut d = Detector::new(build);
    d.set_resolver(Some(RESOLVER));
    d
}

/// Feeds events at 1 ms intervals from `t0`; returns everything detected, ticks included.
fn run(d: &mut Detector, t0: u64, events: Vec<Event>) -> Vec<Detection> {
    let h = hosts();
    let mut out = Vec::new();
    for (i, e) in events.into_iter().enumerate() {
        let now = t0 + i as u64;
        out.extend(d.feed(e, now, &h));
        out.extend(d.tick(now, &h));
    }
    out
}

fn classes(ds: &[Detection]) -> Vec<(Class, Vec<IpAddr>)> {
    ds.iter().map(|d| (d.class, d.addrs.clone())).collect()
}

fn gai_unspec_hosts_v4(blob: u64) -> Vec<Event> {
    vec![
        req("h.hostspd.test", 1),
        req("h.hostspd.test", 28),
        lk(blob, "h.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.10;"),
        lk(blob, "h.hostspd.test", 28, GAI_COMPANION, 9501, ""),
    ]
}

// --- Positive: the two signals -------------------------------------------------------------

#[test]
fn s2_bypass_hit_is_confirmed() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("h.hostspd.test", 1),
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert_eq!(
        classes(&ds),
        vec![(
            Class::Confirmed(Signal::S2BypassCache),
            vec![ip("192.0.2.10")]
        )]
    );
    assert_eq!(ds[0].identity, user(1));
    assert_eq!(ds[0].pid, PID);
}

#[test]
fn s1_companion_confirms_first_family_once() {
    let mut d = detector(Build::Validated);
    let ds = run(&mut d, 0, gai_unspec_hosts_v4(1));
    assert_eq!(
        classes(&ds),
        vec![(
            Class::Confirmed(Signal::S1Companion),
            vec![ip("192.0.2.10")]
        )]
    );
    assert!(
        d.tick(10_000, &hosts()).is_empty(),
        "not re-reported as Inferred"
    );
}

#[test]
fn s1_needs_no_hosts_match() {
    // The signal is causal: a stale snapshot does not demote a Confirmed.
    let mut d = detector(Build::Validated);
    let h = Hosts::default();
    for (i, e) in gai_unspec_hosts_v4(1).into_iter().enumerate() {
        let ds = d.feed(e, i as u64, &h);
        if i == 3 {
            assert_eq!(ds[0].class, Class::Confirmed(Signal::S1Companion));
        }
    }
}

#[test]
fn aaaa_only_in_hosts_companion_is_s2() {
    // h6 gai-unspec: the first family misses, the companion (0x38 ⊇ bypass) returns hosts data.
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("h.hostspd.test", 1),
            req("h.hostspd.test", 28),
            lk(1, "h.hostspd.test", 1, GAI_FIRST, 9501, ""),
            lk(
                1,
                "h.hostspd.test",
                28,
                0xa09200040026038,
                0,
                "2001:db8::10;",
            ),
        ],
    );
    assert_eq!(
        classes(&ds),
        vec![(
            Class::Confirmed(Signal::S2BypassCache),
            vec![ip("2001:db8::10")]
        )]
    );
}

// --- Collisions (FX-04) --------------------------------------------------------------------

#[test]
fn collision_with_signal_is_confirmed_per_family() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("c.hostspd.test", 1),
            req("c.hostspd.test", 28),
            lk(1, "c.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.30;"),
            lk(1, "c.hostspd.test", 28, GAI_COMPANION, 0, "2001:db8::30;"),
        ],
    );
    assert_eq!(
        classes(&ds),
        vec![
            (
                Class::Confirmed(Signal::S1Companion),
                vec![ip("192.0.2.30")]
            ),
            (
                Class::Confirmed(Signal::S2BypassCache),
                vec![ip("2001:db8::30")]
            ),
        ]
    );
}

// Tripwire: a warm DNS-cache answer that collides with hosts is never Confirmed.
#[test]
fn single_family_collision_is_inferred_never_confirmed() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("c.hostspd.test", 1),
            lk(
                1,
                "c.hostspd.test",
                1,
                DNSQUERY_STD,
                0,
                "192.0.2.30;198.51.100.7;",
            ),
        ],
    );
    assert!(ds.is_empty(), "waits for a companion first");
    let ds = d.tick(1 + COMPANION_WAIT_MS, &hosts());
    assert_eq!(
        classes(&ds),
        vec![(Class::Inferred, vec![ip("192.0.2.30")])]
    );
}

#[test]
fn dual_family_from_dns_cache_is_at_most_inferred() {
    // First family answered from the DNS cache: the second family is a normal lookup, no 0x38.
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("c.hostspd.test", 1),
            req("c.hostspd.test", 28),
            lk(1, "c.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.30;"),
            lk(1, "c.hostspd.test", 28, GAI_FIRST, 0, "2001:db8::30;"),
        ],
    );
    assert!(ds.is_empty());
    let ds = d.tick(10_000, &hosts());
    assert!(ds.iter().all(|x| x.class == Class::Inferred));
    assert_eq!(ds.len(), 2);
}

#[test]
fn dns_answers_and_misses_produce_nothing() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("dns.hostspd.test", 1),
            lk(1, "dns.hostspd.test", 1, DNSQUERY_STD, 0, "198.51.100.1;"),
            req("h.hostspd.test", 1),
            lk(2, "h.hostspd.test", 1, BYPASS_CACHE, 9701, ""), // bypass miss
            req("h.hostspd.test", 28),
            lk(3, "h.hostspd.test", 28, BYPASS_CACHE, 0, ""), // status 0, no addresses
        ],
    );
    assert!(ds.is_empty());
    assert!(d.tick(10_000, &hosts()).is_empty());
}

// --- Degradation: build and loss -----------------------------------------------------------

#[test]
fn unvalidated_build_is_at_most_inferred() {
    let mut d = detector(Build::Unvalidated);
    let mut ds = run(&mut d, 0, gai_unspec_hosts_v4(1));
    ds.extend(run(
        &mut d,
        10,
        vec![
            req("h.hostspd.test", 1),
            lk(
                2,
                "h.hostspd.test",
                1,
                RESOLVE_DNSNAME,
                0,
                "192.0.2.10;198.51.100.9;",
            ),
        ],
    ));
    // S1 (at the companion) and S2 both demoted; the address outside hosts is Unknown.
    let inferred = (Class::Inferred, vec![ip("192.0.2.10")]);
    assert_eq!(classes(&ds), vec![inferred.clone(), inferred]);
    assert!(d.tick(10_000, &hosts()).is_empty());
}

#[test]
fn loss_while_request_open_discards_lookup() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("h.hostspd.test", 1),
            Event::Lost,
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert!(ds.is_empty());
    assert_eq!(d.counters().ambiguous, 1);
    assert_eq!(d.counters().lost, 1);
}

#[test]
fn loss_before_companion_demotes_s1_to_inferred() {
    let mut d = detector(Build::Validated);
    let mut events = gai_unspec_hosts_v4(1);
    events.insert(3, Event::Lost);
    let ds = run(&mut d, 0, events);
    assert!(ds.is_empty());
    let ds = d.tick(10_000, &hosts());
    assert_eq!(
        classes(&ds),
        vec![(Class::Inferred, vec![ip("192.0.2.10")])]
    );
}

#[test]
fn loss_before_the_request_does_not_matter() {
    let mut d = detector(Build::Validated);
    let mut events = vec![Event::Lost];
    events.extend(gai_unspec_hosts_v4(1));
    let ds = run(&mut d, 0, events);
    assert_eq!(ds[0].class, Class::Confirmed(Signal::S1Companion));
}

// --- Provenance (ADR-0016 rule 5, FX-15) ---------------------------------------------------

#[test]
fn forged_lookup_from_other_process_is_rejected() {
    let mut d = detector(Build::Validated);
    let forged = Event::CacheLookup(Lookup {
        header_pid: 4242,
        client_pid: PID,
        blob: 1,
        name: "h.hostspd.test".into(),
        qtype: 1,
        options: RESOLVE_DNSNAME,
        status: 0,
        addrs: vec![ip("192.0.2.10")],
    });
    let ds = run(&mut d, 0, vec![req("h.hostspd.test", 1), forged]);
    assert!(ds.is_empty());
    assert_eq!(d.counters().not_from_resolver, 1);
}

#[test]
fn no_resolver_pid_rejects_everything_and_restart_moves_it() {
    let mut d = Detector::new(Build::Validated);
    let s2 = || lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;");
    assert!(run(&mut d, 0, vec![req("h.hostspd.test", 1), s2()]).is_empty());
    d.set_resolver(Some(RESOLVER + 1)); // Dnscache restarted with a new PID (FX-14)
    assert!(run(&mut d, 10, vec![req("h.hostspd.test", 1), s2()]).is_empty());
    assert_eq!(d.counters().not_from_resolver, 2);
    d.set_resolver(Some(RESOLVER));
    assert_eq!(
        run(&mut d, 20, vec![req("h.hostspd.test", 1), s2()]).len(),
        1
    );
}

// --- Attribution (ADR-0006) ----------------------------------------------------------------

#[test]
fn lookup_without_request_is_unattributed() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![lk(
            1,
            "h.hostspd.test",
            1,
            RESOLVE_DNSNAME,
            0,
            "192.0.2.10;",
        )],
    );
    assert!(ds.is_empty());
    assert_eq!(d.counters().unattributed, 1);
}

#[test]
fn request_without_identity_is_unattributed() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req_by(PID, KEY, "h.hostspd.test", 1, None),
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert!(ds.is_empty());
    assert_eq!(d.counters().unattributed, 1);
}

#[test]
fn name_type_and_pid_must_match() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("h.hostspd.test", 28),
            req("other.hostspd.test", 1),
            req_by(PID + 1, KEY, "h.hostspd.test", 1, Some(user(1))),
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert!(ds.is_empty());
    assert_eq!(d.counters().unattributed, 1);
}

#[test]
fn name_case_does_not_break_binding() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req("H.HostSpd.Test", 1),
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert_eq!(ds.len(), 1);
}

#[test]
fn reused_pid_with_new_start_key_inherits_nothing() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req_by(PID, 1, "h.hostspd.test", 1, Some(user(1))),
            req_by(PID, 2, "unrelated.hostspd.test", 1, Some(user(2))),
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert!(ds.is_empty());
    assert_eq!(d.counters().unattributed, 1);
}

#[test]
fn expired_binding_is_not_used() {
    let mut d = detector(Build::Validated);
    let h = hosts();
    d.feed(req("h.hostspd.test", 1), 0, &h);
    let late = lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;");
    assert!(d.feed(late.clone(), BINDING_TTL_MS, &h).is_empty());
    assert_eq!(d.counters().unattributed, 1);
    d.feed(req("h.hostspd.test", 1), BINDING_TTL_MS, &h);
    assert_eq!(d.feed(late, BINDING_TTL_MS + 1, &h).len(), 1);
}

#[test]
fn different_identities_for_one_request_are_ambiguous() {
    let mut d = detector(Build::Validated);
    let ds = run(
        &mut d,
        0,
        vec![
            req_by(PID, KEY, "h.hostspd.test", 1, Some(user(1))),
            req_by(PID, KEY, "h.hostspd.test", 1, Some(user(2))),
            lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;"),
        ],
    );
    assert!(ds.is_empty());
    assert_eq!(d.counters().ambiguous, 1);
}

#[test]
fn companion_of_another_request_does_not_confirm() {
    let mut d = detector(Build::Validated);
    let mut events = gai_unspec_hosts_v4(1);
    events[3] = lk(2, "h.hostspd.test", 28, GAI_COMPANION, 9501, ""); // other blob
    assert!(run(&mut d, 0, events).is_empty());

    // Same blob, another requester whose 3006 named a different user.
    let mut d = detector(Build::Validated);
    let mut events = gai_unspec_hosts_v4(1);
    events[1] = req_by(PID + 1, KEY, "h.hostspd.test", 28, Some(user(2)));
    events[3] = Event::CacheLookup(Lookup {
        client_pid: PID + 1,
        header_pid: RESOLVER,
        blob: 1,
        name: "h.hostspd.test".into(),
        qtype: 28,
        options: GAI_COMPANION,
        status: 9501,
        addrs: Vec::new(),
    });
    assert!(run(&mut d, 0, events).is_empty());
    let ds = d.tick(10_000, &hosts());
    assert_eq!(
        classes(&ds),
        vec![(Class::Inferred, vec![ip("192.0.2.10")])]
    );
}

// --- Regressions carried over from the PoC -------------------------------------------------

// FX-11: a reused QueryBlob must not let the earlier request's expiry evict the newer lookup.
#[test]
fn reused_blob_does_not_expire_newer_lookup() {
    let mut d = detector(Build::Validated);
    let h = hosts();
    for e in gai_unspec_hosts_v4(1) {
        d.feed(e, 0, &h);
    }
    d.feed(req("h.hostspd.test", 1), 240, &h);
    d.feed(req("h.hostspd.test", 28), 240, &h);
    assert!(
        d.feed(
            lk(1, "h.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.10;"),
            240,
            &h
        )
        .is_empty()
    );
    assert!(d.tick(COMPANION_WAIT_MS + 1, &h).is_empty());
    let ds = d.feed(
        lk(1, "h.hostspd.test", 28, GAI_COMPANION, 9501, ""),
        COMPANION_WAIT_MS + 2,
        &h,
    );
    assert_eq!(ds[0].class, Class::Confirmed(Signal::S1Companion));
}

// FX-08: heavy interleaving neither loses nor cross-confirms requests, and everything drains.
#[test]
fn interleaved_requests_stay_separate() {
    let mut d = detector(Build::Validated);
    let h = hosts();
    let (mut confirmed, mut now) = (0, 0);
    for blob in 0..3_000u64 {
        now += 1;
        d.feed(req("h.hostspd.test", 1), now, &h);
        d.feed(req("h.hostspd.test", 28), now, &h);
        confirmed += d
            .feed(
                lk(blob, "h.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.10"),
                now,
                &h,
            )
            .len();
        if blob % 2 == 0 {
            confirmed += d
                .feed(
                    lk(blob, "h.hostspd.test", 28, GAI_COMPANION, 9501, ""),
                    now,
                    &h,
                )
                .len();
        }
    }
    assert_eq!(confirmed, 1_500);
    let inferred = d.tick(u64::MAX, &h);
    assert_eq!(inferred.len(), 1_500);
    assert!(inferred.iter().all(|x| x.class == Class::Inferred));
    assert!(d.pending.is_empty() && d.expiry.is_empty());
}

// --- Bounds --------------------------------------------------------------------------------

#[test]
fn full_pending_table_classifies_without_waiting() {
    let mut d = detector(Build::Validated);
    let h = hosts();
    d.feed(req("h.hostspd.test", 1), 0, &h);
    for blob in 0..MAX_PENDING as u64 {
        d.feed(
            lk(blob, "h.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.10"),
            0,
            &h,
        );
    }
    let ds = d.feed(
        lk(u64::MAX, "h.hostspd.test", 1, GAI_FIRST, 0, "192.0.2.10"),
        0,
        &h,
    );
    assert_eq!(
        classes(&ds),
        vec![(Class::Inferred, vec![ip("192.0.2.10")])]
    );
    assert_eq!(d.counters().pending_full, 1);
    assert_eq!(d.expiry.len(), MAX_PENDING);
}

#[test]
fn full_binding_table_drops_the_process_then_recovers() {
    let mut d = detector(Build::Validated);
    let h = hosts();
    for pid in 0..MAX_BINDINGS as u32 {
        d.feed(
            req_by(10_000 + pid, KEY, "x.hostspd.test", 1, Some(user(9))),
            0,
            &h,
        );
    }
    d.feed(req("h.hostspd.test", 1), 0, &h);
    assert_eq!(d.counters().bindings_full, 1);
    let s2 = || lk(1, "h.hostspd.test", 1, RESOLVE_DNSNAME, 0, "192.0.2.10;");
    assert!(d.feed(s2(), 1, &h).is_empty());
    assert_eq!(d.counters().unattributed, 1);
    // Once the old bindings expire, pruning makes room again.
    d.feed(req("h.hostspd.test", 1), BINDING_TTL_MS, &h);
    assert_eq!(d.feed(s2(), BINDING_TTL_MS + 1, &h).len(), 1);
    assert_eq!(d.bound, 1);
}

#[test]
fn parse_results_reads_addresses_only() {
    assert_eq!(
        parse_results("2001:db8::30;192.0.2.1;type: 5 a.hostspd.test;;garbage"),
        vec![ip("2001:db8::30"), ip("192.0.2.1")]
    );
    let many = "192.0.2.1;".repeat(MAX_RESULTS + 5);
    assert_eq!(parse_results(&many).len(), MAX_RESULTS);
}

// --- Properties ----------------------------------------------------------------------------

fn all_evidence() -> Vec<Evidence> {
    let mut v = Vec::new();
    for signal in [None, Some(Signal::S1Companion), Some(Signal::S2BypassCache)] {
        for build in [Build::Validated, Build::Unvalidated] {
            for loss in [false, true] {
                for hosts_match in [false, true] {
                    v.push(Evidence {
                        signal,
                        build,
                        loss,
                        hosts_match,
                    });
                }
            }
        }
    }
    v
}

/// Each way one piece of evidence can get worse.
fn degradations(e: Evidence) -> Vec<Evidence> {
    vec![
        Evidence { signal: None, ..e },
        Evidence {
            build: Build::Unvalidated,
            ..e
        },
        Evidence { loss: true, ..e },
        Evidence {
            hosts_match: false,
            ..e
        },
    ]
}

// Exhaustive over the whole evidence space (24 cases), so no sampling is needed.
#[test]
fn classify_only_degrades() {
    for e in all_evidence() {
        let class = classify(e);
        for worse in degradations(e) {
            assert!(classify(worse) <= class, "{e:?} -> {worse:?}");
        }
        let confirmed = matches!(class, Class::Confirmed(_));
        assert_eq!(
            confirmed,
            e.signal.is_some() && e.build == Build::Validated && !e.loss,
            "{e:?}"
        );
    }
}

/// xorshift64: a fixed-seed generator, so every run is the same.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<T: Clone>(&mut self, xs: &[T]) -> T {
        xs[(self.next() % xs.len() as u64) as usize].clone()
    }
}

/// A random stream over a small alphabet, so requests, blobs and names collide often. Half
/// the steps are a whole dual-family request (two 3006, first lookup, companion) with random
/// fields, the rest single random events. Stays far below the table caps, where degradation
/// is exact.
fn random_stream(seed: u64, len: usize) -> Vec<(u64, Event)> {
    let mut r = Rng(seed);
    let names = ["h.hostspd.test", "c.hostspd.test", "dns.hostspd.test"];
    let addrs = [
        "192.0.2.10;",
        "192.0.2.30;2001:db8::30;",
        "198.51.100.1;",
        "",
    ];
    let options = [0, GAI_FIRST, GAI_COMPANION, RESOLVE_DNSNAME, DNSQUERY_STD];
    let mut now = 0;
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        now += r.next() % 40;
        let pid = r.pick(&[7u32, 8, 9]);
        // Mostly one user per process; sometimes another user or none (ambiguity, gaps).
        let identity = r.pick(&[
            Some(user(pid as u8)),
            Some(user(pid as u8)),
            Some(user(1)),
            None,
        ]);
        let name: String = r.pick(&names).into();
        let request = |qtype, start_key, identity: &Option<Identity>| {
            Event::Request(Request {
                pid,
                start_key,
                name: name.clone(),
                qtype,
                identity: identity.clone(),
            })
        };
        let lookup = |r: &mut Rng, qtype, options| {
            Event::CacheLookup(Lookup {
                header_pid: r.pick(&[RESOLVER, RESOLVER, RESOLVER, 4242]),
                client_pid: pid,
                blob: r.pick(&[1u64, 2, 3]),
                name: name.clone(),
                qtype,
                options,
                status: r.pick(&[0u32, 0, 9501]),
                addrs: parse_results(r.pick(&addrs)),
            })
        };
        let start_key = r.pick(&[1u64, 1, 1, 2]);
        if r.next().is_multiple_of(2) {
            let blob = r.pick(&[1u64, 2, 3]);
            let first = r.pick(&[GAI_FIRST, GAI_FIRST, DNSQUERY_STD, RESOLVE_DNSNAME]);
            let second = r.pick(&[GAI_COMPANION, GAI_COMPANION, GAI_FIRST]);
            let with_blob = |e: Event| match e {
                Event::CacheLookup(l) => Event::CacheLookup(Lookup { blob, ..l }),
                other @ (Event::Request(_) | Event::Lost) => other,
            };
            out.push((now, request(1, start_key, &identity)));
            out.push((now, request(28, start_key, &identity)));
            let l = with_blob(lookup(&mut r, 1, first));
            out.push((now + 1, l));
            let l = with_blob(lookup(&mut r, 28, second));
            out.push((now + 1, l));
        } else if r.next().is_multiple_of(2) {
            out.push((now, request(r.pick(&[1u16, 28]), start_key, &identity)));
        } else {
            let (qtype, options) = (r.pick(&[1u16, 28]), r.pick(&options));
            let l = lookup(&mut r, qtype, options);
            out.push((now, l));
        }
    }
    out
}

fn replay(build: Build, stream: &[(u64, Event)]) -> Vec<Detection> {
    let mut d = detector(build);
    let h = hosts();
    let mut out = Vec::new();
    for (now, e) in stream {
        out.extend(d.feed(e.clone(), *now, &h));
        out.extend(d.tick(*now, &h));
    }
    out.extend(d.tick(u64::MAX, &h));
    out
}

type Key = (u32, String, u16, IpAddr, Identity);

fn best(ds: &[Detection]) -> HashMap<Key, Class> {
    let mut m = HashMap::new();
    for d in ds {
        for a in &d.addrs {
            let k = (d.pid, d.name.clone(), d.qtype, *a, d.identity.clone());
            let c = m.entry(k).or_insert(d.class);
            *c = (*c).max(d.class);
        }
    }
    m
}

/// Every detection of the degraded run exists in the base run with at least its class.
fn assert_never_upgrades(base: &[Detection], degraded: &[Detection]) {
    let base = best(base);
    for (k, c) in best(degraded) {
        let b = base.get(&k).copied().unwrap_or(Class::Unknown);
        assert!(c <= b, "{k:?}: {c:?} degraded vs {b:?} base");
    }
}

#[test]
fn unvalidated_build_never_upgrades_and_never_confirms() {
    for seed in 1..=20u64 {
        let s = random_stream(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15), 2_000);
        let base = replay(Build::Validated, &s);
        let degraded = replay(Build::Unvalidated, &s);
        // Not vacuous: the stream reaches both signals and the snapshot.
        assert!(
            base.iter()
                .any(|d| d.class == Class::Confirmed(Signal::S1Companion))
        );
        assert!(
            base.iter()
                .any(|d| d.class == Class::Confirmed(Signal::S2BypassCache))
        );
        assert!(base.iter().any(|d| d.class == Class::Inferred));
        assert!(!degraded.is_empty());
        assert!(degraded.iter().all(|d| d.class == Class::Inferred));
        assert_never_upgrades(&base, &degraded);
    }
}

#[test]
fn inserting_losses_never_upgrades() {
    for seed in 1..=20u64 {
        let s = random_stream(seed.wrapping_mul(0x2545_f491_4f6c_dd1d), 2_000);
        let mut r = Rng(seed);
        let mut lossy = Vec::new();
        for (now, e) in &s {
            if r.next().is_multiple_of(10) {
                lossy.push((*now, Event::Lost));
            }
            lossy.push((*now, e.clone()));
        }
        assert_never_upgrades(
            &replay(Build::Validated, &s),
            &replay(Build::Validated, &lossy),
        );
    }
}

#[test]
fn every_detection_is_attributed_to_a_matching_request() {
    for seed in 1..=20u64 {
        let s = random_stream(seed.wrapping_mul(0x1000_0000_01b3), 2_000);
        for d in replay(Build::Validated, &s) {
            assert_ne!(d.class, Class::Unknown);
            assert!(!d.addrs.is_empty());
            let opened = s.iter().any(|(_, e)| {
                matches!(e, Event::Request(r) if r.pid == d.pid && r.name == d.name
                    && r.qtype == d.qtype && r.identity.as_ref() == Some(&d.identity))
            });
            assert!(opened, "{d:?}");
        }
    }
}

#[test]
fn foreign_lookups_never_detect() {
    let s: Vec<_> = random_stream(7, 5_000)
        .into_iter()
        .map(|(now, e)| match e {
            Event::CacheLookup(l) => (
                now,
                Event::CacheLookup(Lookup {
                    header_pid: 4242,
                    ..l
                }),
            ),
            other @ (Event::Request(_) | Event::Lost) => (now, other),
        })
        .collect();
    assert!(replay(Build::Validated, &s).is_empty());
}

/// SVC-01: transitions are counted and change neither bindings nor classification, so a
/// request across a lock still confirms and a forged lookup still does not.
#[test]
fn transitions_are_counted_and_change_nothing() {
    let mut d = detector(Build::Validated);
    let h = hosts();
    let mut events = gai_unspec_hosts_v4(7).into_iter();
    let mut out = Vec::new();
    for e in events.by_ref().take(2) {
        out.extend(d.feed(e, 0, &h));
    }
    for t in [
        Transition::Lock(1),
        Transition::Unlock(1),
        Transition::Suspend,
        Transition::Resume,
        Transition::Logon(2),
        Transition::Logoff(2),
    ] {
        d.transition(t);
    }
    for e in events {
        out.extend(d.feed(e, 1, &h));
    }
    assert_eq!(
        classes(&out),
        vec![(
            Class::Confirmed(Signal::S1Companion),
            vec![ip("192.0.2.10")]
        )]
    );
    let c = d.counters();
    assert_eq!(
        (c.transitions, c.unattributed, c.ambiguous, c.lost),
        (6, 0, 0, 0)
    );
}
