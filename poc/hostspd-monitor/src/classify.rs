//! Pure classification logic (no Windows calls), testable on any OS.
//!
//! Signals established by FX-02 on build 26300.9974 (see `experiments/FX-02/README.md`):
//! - **S2 bypass-cache hit**: a resolver cache lookup (event 3018) issued with
//!   `DNS_QUERY_BYPASS_CACHE` (0x8) that returns status 0 with addresses. The DNS cache is
//!   skipped on that path; only hosts-file records can satisfy it.
//! - **S1 hosts-only companion**: for a dual-family request (e.g. `getaddrinfo(AF_UNSPEC)`),
//!   when the first family was answered from hosts the resolver itself issues the second
//!   family lookup with `NO_WIRE_QUERY | BYPASS_CACHE | NO_LOCAL_NAME` (0x38), in the same
//!   `QueryBlob`. That marks the first answer as hosts-sourced.
//! - Anything else answered from the cache without a wire query is indistinguishable from a
//!   warm DNS-cache hit. If name and address match the current hosts snapshot it is reported
//!   as `Inferred` (ADR-0004), never as `Confirmed`.
#![cfg_attr(not(windows), allow(dead_code))] // only the Windows binary drives it

use std::collections::HashMap;
use std::net::IpAddr;

pub const BYPASS_CACHE: u64 = 0x8;
pub const HOSTS_ONLY_COMPANION: u64 = 0x38;
/// How long a plain cache hit waits for an S1 companion in the same request.
/// ponytail: fixed window; FX-05 should measure the real companion delay distribution.
pub const PENDING_MS: u64 = 250;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    pub blob: u64,
    pub pid: u32,
    pub name: String,
    pub qtype: u32,
    pub options: u64,
    pub status: u32,
    pub addrs: Vec<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Event 3018 (cache lookup returned), version 2.
    CacheLookup(Lookup),
    /// Events 3019/3020: the request went to the network.
    Wire { blob: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    ConfirmedBypassCache,
    ConfirmedCompanion,
    Inferred,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::ConfirmedBypassCache => "Confirmed (S2 bypass-cache hit)",
            Class::ConfirmedCompanion => "Confirmed (S1 hosts-only companion)",
            Class::Inferred => "Inferred (matches hosts, no resolver signal)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub name: String,
    pub addrs: Vec<IpAddr>,
    pub pid: u32,
    pub class: Class,
}

#[derive(Debug)]
struct Pending {
    lookup: Lookup,
    deadline_ms: u64,
}

#[derive(Debug, Default)]
pub struct Classifier {
    pending: Vec<Pending>,
}

pub type Hosts = HashMap<String, Vec<IpAddr>>;

impl Classifier {
    pub fn feed(&mut self, input: Input, now_ms: u64) -> Vec<Detection> {
        match input {
            Input::Wire { blob } => {
                self.pending.retain(|p| p.lookup.blob != blob);
                Vec::new()
            }
            Input::CacheLookup(l) => {
                let mut out = Vec::new();
                if l.options & HOSTS_ONLY_COMPANION == HOSTS_ONLY_COMPANION {
                    let (hit, keep) =
                        std::mem::take(&mut self.pending)
                            .into_iter()
                            .partition(|p| {
                                p.lookup.blob == l.blob
                                    && p.lookup.pid == l.pid
                                    && p.lookup.name == l.name
                            });
                    self.pending = keep;
                    out.extend(
                        hit.into_iter()
                            .map(|p: Pending| detection(p.lookup, Class::ConfirmedCompanion)),
                    );
                }
                if l.status == 0 && !l.addrs.is_empty() {
                    if l.options & BYPASS_CACHE != 0 {
                        out.push(detection(l, Class::ConfirmedBypassCache));
                    } else {
                        self.pending.push(Pending {
                            lookup: l,
                            deadline_ms: now_ms + PENDING_MS,
                        });
                    }
                }
                out
            }
        }
    }

    /// Expire plain cache hits: `Inferred` if they match the hosts snapshot, dropped otherwise.
    pub fn tick(&mut self, now_ms: u64, hosts: &Hosts) -> Vec<Detection> {
        let (due, keep): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|p| p.deadline_ms <= now_ms);
        self.pending = keep;
        due.into_iter()
            .filter_map(|p| {
                let known = hosts.get(&p.lookup.name)?;
                let addrs: Vec<IpAddr> = p
                    .lookup
                    .addrs
                    .iter()
                    .copied()
                    .filter(|a| known.contains(a))
                    .collect();
                (!addrs.is_empty()).then(|| Detection {
                    addrs,
                    ..detection(p.lookup, Class::Inferred)
                })
            })
            .collect()
    }
}

fn detection(l: Lookup, class: Class) -> Detection {
    Detection {
        name: l.name,
        addrs: l.addrs,
        pid: l.pid,
        class,
    }
}

/// `QueryResults` text as logged by the provider, e.g. `"192.0.2.10;"` or `"2001:db8::30;"`.
pub fn parse_results(text: &str) -> Vec<IpAddr> {
    text.split(';')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

pub fn parse_hosts(text: &str) -> Hosts {
    let mut map: Hosts = HashMap::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let mut it = line.split_whitespace();
        let Some(Ok(ip)) = it.next().map(str::parse::<IpAddr>) else {
            continue;
        };
        for name in it {
            map.entry(name.to_ascii_lowercase()).or_default().push(ip);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lk(blob: u64, qtype: u32, options: u64, status: u32, addrs: &str) -> Input {
        Input::CacheLookup(Lookup {
            blob,
            pid: 7,
            name: "x.hostspd.test".into(),
            qtype,
            options,
            status,
            addrs: parse_results(addrs),
        })
    }

    fn hosts() -> Hosts {
        parse_hosts("# c\n192.0.2.10 x.hostspd.test other.hostspd.test # tail\n\nbad line\n")
    }

    // Sequences below are copied from FX-02 run captures (options/status as observed).
    #[test]
    fn s1_companion_confirms_first_family() {
        let mut c = Classifier::default();
        assert!(
            c.feed(lk(1, 1, 0xa08200040026000, 0, "192.0.2.10;"), 0)
                .is_empty()
        );
        let d = c.feed(lk(1, 28, 0xa08200040026038, 9501, ""), 1);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].class, Class::ConfirmedCompanion);
        assert!(
            c.tick(10_000, &hosts()).is_empty(),
            "consumed, not re-reported as Inferred"
        );
    }

    #[test]
    fn s2_bypass_hit_is_confirmed() {
        let mut c = Classifier::default();
        let d = c.feed(lk(2, 1, 0x8200000030008, 0, "192.0.2.10;"), 0);
        assert_eq!(d[0].class, Class::ConfirmedBypassCache);
    }

    // Negative (tripwire): a warm DNS-cache hit with an address that collides with hosts must
    // never become Confirmed; at most Inferred.
    #[test]
    fn warm_dns_cache_collision_is_never_confirmed() {
        let mut c = Classifier::default();
        assert!(
            c.feed(lk(3, 1, 0xa08200040026000, 0, "192.0.2.10;"), 0)
                .is_empty()
        );
        assert!(c.feed(lk(3, 28, 0xa08200040026000, 9701, ""), 1).is_empty());
        let d = c.tick(PENDING_MS, &hosts());
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].class, Class::Inferred);
    }

    #[test]
    fn dns_answers_are_dropped() {
        let mut c = Classifier::default();
        // cold: cache miss then wire
        assert!(c.feed(lk(4, 1, 0x8200000000008, 9701, ""), 0).is_empty());
        assert!(c.feed(Input::Wire { blob: 4 }, 1).is_empty());
        // warm, not in hosts
        assert!(c.feed(lk(5, 1, 0, 0, "198.51.100.1;"), 0).is_empty());
        assert!(c.tick(PENDING_MS, &hosts()).is_empty());
        // bypass with cache miss is not a hit
        assert!(c.feed(lk(6, 1, 0x8, 9701, ""), 0).is_empty());
    }

    #[test]
    fn companion_from_other_request_does_not_confirm() {
        let mut c = Classifier::default();
        c.feed(lk(8, 1, 0, 0, "192.0.2.10;"), 0);
        assert!(c.feed(lk(9, 28, 0x38, 9501, ""), 1).is_empty());
    }

    #[test]
    fn hosts_parser() {
        let h = hosts();
        assert_eq!(
            h.get("other.hostspd.test"),
            Some(&vec!["192.0.2.10".parse().unwrap_or(IpAddr::from([0; 4]))])
        );
        assert_eq!(h.len(), 2);
        assert_eq!(
            parse_results("2001:db8::30;192.0.2.1;type: 5 a.b;"),
            vec![
                "2001:db8::30".parse().unwrap_or(IpAddr::from([0; 4])),
                IpAddr::from([192, 0, 2, 1])
            ]
        );
    }
}
