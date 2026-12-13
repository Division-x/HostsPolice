//! Platform-independent detection core (CORE-01).
//!
//! Turns decoded `Microsoft-Windows-DNS-Client` events into per-user detections. No Windows API
//! is used here: the ETW crate (WIN-01) decodes events into [`Event`] and the service (SVC-01)
//! feeds them to a [`Detector`] and routes each [`Detection`] by its [`Identity`].
//!
//! The agent's presentation state (CORE-03) is in [`view`]; the agent–service protocol (IPC-01,
//! ADR-0020) is in [`ipc`]; the editor's lossless `hosts` model (CORE-04) is in [`hosts_doc`];
//! the agent–writer protocol and the writer's decisions (WRT-01, ADR-0023) are in [`writer`]; the
//! hosts editor's rows, checks, diff and outcomes (AGT-04) are in [`editor`]; the signed update's
//! manifest, key and rules (UPD-01, ADR-0032) are in [`update`].
//!
//! Rules implemented (Accepted ADRs, lab build 26300.9974):
//! - **ADR-0004, evidence model.** Per returned address, `Confirmed` needs:
//!   - a resolver signal for this request (S1 or S2);
//!   - a validated build;
//!   - a `QueryBlob` + `ClientPID` binding;
//!   - Dnscache provenance;
//!   - a verified requester;
//!   - no event loss while the request was open.
//!
//!   `Inferred` is a match with the `hosts` snapshot and a verified requester, without the
//!   signal or the validated build. Everything else is `Unknown` and produces no detection.
//! - **ADR-0006, attribution.** The requester's identity comes from its own 3006 (ETW extended
//!   data). A 3018 is bound to a live 3006 with `ClientPID` = 3006 header PID, the same name and
//!   the same type. Bindings are keyed by `(PID, Process Start Key)` and expire after
//!   [`BINDING_TTL_MS`]. No binding, or a missing or ambiguous identity, means the event is
//!   discarded and counted.
//! - **ADR-0016 rule 5, provenance.** 3018 is accepted only if its header PID is the Dnscache
//!   service PID that the caller got from the SCM.
//!
//! Degradation only: loss, an unvalidated build, a full table or a missing binding lowers the
//! class or discards the event. Nothing raises it.
#![forbid(unsafe_code)]

pub mod editor;
mod hosts;
pub mod hosts_doc;
pub mod ipc;
pub mod update;
pub mod view;
pub mod writer;

pub use hosts::Hosts;

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;

/// `DNS_QUERY_BYPASS_CACHE`: a 3018 with this option that returns addresses was answered from
/// `hosts` (signal S2, FX-02).
pub const BYPASS_CACHE: u64 = 0x8;
/// `NO_WIRE_QUERY | BYPASS_CACHE | NO_LOCAL_NAME`: the second-family lookup the resolver issues
/// itself when the first family came from `hosts` (signal S1, FX-02).
pub const HOSTS_ONLY_COMPANION: u64 = 0x38;
/// Life of a 3006 binding: about 200 times the longest 3006 → 3018 latency measured (5.4 ms,
/// FX-13). ADR-0006 rule 2.
pub const BINDING_TTL_MS: u64 = 1_000;
/// How long a plain cache hit waits for its S1 companion before it is classified without one.
/// FX-02 run 2: 321 companions, longest 0.048 ms after the first-family lookup.
pub const COMPANION_WAIT_MS: u64 = 250;
/// Most live 3006 bindings. When full, expired ones are pruned; if still full, the new 3006's
/// process loses all its bindings (its lookups are discarded, never bound to an older request).
/// ponytail: unmeasured placeholder caps; set them from the F-40 benchmarks.
pub const MAX_BINDINGS: usize = 16_384;
/// Most lookups waiting for a companion. When full, a new lookup is classified at once
/// without a companion (at most `Inferred`).
pub const MAX_PENDING: usize = 4_096;
/// Most addresses read from one `QueryResults` string.
pub const MAX_RESULTS: usize = 64;
const PRUNE_EVERY_MS: u64 = 100;

/// The requester's user and session, from the extended data of its own 3006.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Identity {
    /// Binary SID, as ETW delivers it.
    pub sid: Vec<u8>,
    /// Terminal Services session ID.
    pub session: u32,
}

/// Event 3006, written inside the requesting process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Header process ID (set by the ETW runtime).
    pub pid: u32,
    /// Process Start Key from the extended data; distinguishes a reused PID (FX-13).
    pub start_key: u64,
    pub name: String,
    pub qtype: u16,
    /// `None` if the SID or the session was missing from the extended data.
    pub identity: Option<Identity>,
}

/// Event 3018 version 2, a resolver cache lookup, written by Dnscache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    /// Header process ID (set by the ETW runtime). Must be Dnscache's.
    pub header_pid: u32,
    /// `ClientPID` payload field: the requester.
    pub client_pid: u32,
    /// `QueryBlob` payload field. Reused across consecutive requests of a process (FX-11).
    pub blob: u64,
    pub name: String,
    pub qtype: u16,
    pub options: u64,
    pub status: u32,
    pub addrs: Vec<IpAddr>,
}

/// One decoded event, as WIN-01 hands it over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Request(Request),
    CacheLookup(Lookup),
    /// Events were lost, or an event of interest had an unknown version or could not be
    /// decoded. Every request open at this point can no longer be `Confirmed`.
    Lost,
}

/// A power or session transition, as the service receives it from the SCM (SVC-01, F-21).
/// Session transitions carry the Terminal Services session ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    Suspend,
    Resume,
    Lock(u32),
    Unlock(u32),
    Logon(u32),
    Logoff(u32),
}

/// The resolver signal behind a `Confirmed` (ADR-0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signal {
    /// S1: the resolver issued the hosts-only companion for the other family.
    S1Companion,
    /// S2: a bypass-cache lookup returned addresses.
    S2BypassCache,
}

/// Evidence class, ordered from weakest to strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Unknown,
    Inferred,
    Confirmed(Signal),
}

/// Whether the running Windows build passed the FX-02/FX-04/FX-11 protocol (ADR-0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    Validated,
    Unvalidated,
}

/// What is known about one returned address of an attributed, Dnscache-written lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evidence {
    pub signal: Option<Signal>,
    pub build: Build,
    /// Events were lost while the request was open.
    pub loss: bool,
    /// The `hosts` snapshot maps the name to this address.
    pub hosts_match: bool,
}

/// ADR-0004 for one address. Attribution and provenance are checked before this is called.
pub fn classify(e: Evidence) -> Class {
    if let Some(signal) = e.signal
        && e.build == Build::Validated
        && !e.loss
    {
        Class::Confirmed(signal)
    } else if e.hosts_match {
        Class::Inferred
    } else {
        Class::Unknown
    }
}

/// A `Confirmed` or `Inferred` resolution of one requester. Never `Unknown`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// Route only to the agent of this exact `(SID, session)` (ADR-0006 rule 5).
    pub identity: Identity,
    pub pid: u32,
    pub name: String,
    pub qtype: u16,
    pub class: Class,
    pub addrs: Vec<IpAddr>,
}

/// Events discarded or degraded, by reason. Counts only: no names, addresses or identities.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    /// 3018 whose header PID is not the Dnscache service (FX-15) or with no resolver PID set.
    pub not_from_resolver: u64,
    /// 3018 with no live 3006 binding, or one whose 3006 had no identity.
    pub unattributed: u64,
    /// 3018 matching live 3006s with different identities, or one opened before a loss.
    pub ambiguous: u64,
    /// 3006 not stored because the binding table was full.
    pub bindings_full: u64,
    /// Lookups classified without waiting for a companion because the pending table was full.
    pub pending_full: u64,
    /// `Event::Lost` received.
    pub lost: u64,
    /// Transitions received ([`Detector::transition`]).
    pub transitions: u64,
}

#[derive(Debug)]
struct Bound {
    name: String,
    qtype: u16,
    identity: Option<Identity>,
    deadline: u64,
    /// Loss generation when the request opened. Older than the current one: loss while open.
    generation: u64,
}

#[derive(Debug)]
struct Process {
    start_key: u64,
    /// In arrival order, so deadlines are non-decreasing.
    requests: VecDeque<Bound>,
}

#[derive(Debug)]
struct Pending {
    deadline: u64,
    generation: u64,
    identity: Identity,
    lookup: Lookup,
}

/// Request binding and classification state. Single-threaded; the service owns it.
#[derive(Debug)]
pub struct Detector {
    build: Build,
    resolver_pid: Option<u32>,
    processes: HashMap<u32, Process>,
    bound: usize,
    next_prune: u64,
    pending: HashMap<(u64, u32), Vec<Pending>>,
    /// `(deadline, key)` in insertion order; also bounds `pending`.
    expiry: VecDeque<(u64, (u64, u32))>,
    generation: u64,
    counters: Counters,
}

impl Detector {
    /// A detector for this build. No lookup is accepted until [`Detector::set_resolver`].
    pub fn new(build: Build) -> Self {
        Self {
            build,
            resolver_pid: None,
            processes: HashMap::new(),
            bound: 0,
            next_prune: 0,
            pending: HashMap::new(),
            expiry: VecDeque::new(),
            generation: 0,
            counters: Counters::default(),
        }
    }

    /// The Dnscache service PID, from the SCM, never from an event. Changes when Dnscache
    /// restarts (FX-14). `None` rejects every lookup.
    pub fn set_resolver(&mut self, pid: Option<u32>) {
        self.resolver_pid = pid;
    }

    pub fn counters(&self) -> Counters {
        self.counters
    }

    /// Hands over a power or session transition. Bindings and classification do not change:
    /// the session survives every FX-14 transition, and time-based logic runs on the caller's
    /// monotonic clock. ponytail: counted only; F-21 mute reset belongs to the agent (Phase 2).
    pub fn transition(&mut self, _t: Transition) {
        self.counters.transitions += 1;
    }

    /// Feeds one event. `now_ms` is a monotonic clock. Returns S1/S2 detections at once;
    /// lookups without a signal come out of [`Detector::tick`] after [`COMPANION_WAIT_MS`].
    pub fn feed(&mut self, event: Event, now_ms: u64, hosts: &Hosts) -> Vec<Detection> {
        match event {
            Event::Request(r) => {
                self.bind(r, now_ms);
                Vec::new()
            }
            Event::CacheLookup(l) => self.lookup(l, now_ms, hosts),
            Event::Lost => {
                self.generation += 1;
                self.counters.lost += 1;
                Vec::new()
            }
        }
    }

    /// Classifies lookups whose companion wait ran out: `Inferred` if `hosts` maps them,
    /// otherwise nothing.
    pub fn tick(&mut self, now_ms: u64, hosts: &Hosts) -> Vec<Detection> {
        let mut out = Vec::new();
        while let Some(&(deadline, key)) = self.expiry.front() {
            if deadline > now_ms {
                break;
            }
            self.expiry.pop_front();
            // A reused blob holds newer lookups too (FX-11): take only those that are due.
            let Some(list) = self.pending.get_mut(&key) else {
                continue;
            };
            let (due, keep): (Vec<_>, Vec<_>) = std::mem::take(list)
                .into_iter()
                .partition(|p| p.deadline <= now_ms);
            if keep.is_empty() {
                self.pending.remove(&key);
            } else {
                *list = keep;
            }
            for p in due {
                let loss = p.generation != self.generation;
                out.extend(self.detections(p.lookup, p.identity, None, loss, hosts));
            }
        }
        out
    }

    fn bind(&mut self, r: Request, now: u64) {
        // A new start key for a known PID is a new process: it inherits nothing.
        if self
            .processes
            .get(&r.pid)
            .is_some_and(|p| p.start_key != r.start_key)
        {
            self.forget(r.pid);
        }
        if self.bound >= MAX_BINDINGS && now >= self.next_prune {
            self.prune(now);
        }
        if self.bound >= MAX_BINDINGS {
            self.forget(r.pid);
            self.counters.bindings_full += 1;
            return;
        }
        let process = self.processes.entry(r.pid).or_insert_with(|| Process {
            start_key: r.start_key,
            requests: VecDeque::new(),
        });
        while process.requests.front().is_some_and(|b| b.deadline <= now) {
            process.requests.pop_front();
            self.bound -= 1;
        }
        process.requests.push_back(Bound {
            name: r.name,
            qtype: r.qtype,
            identity: r.identity,
            deadline: now.saturating_add(BINDING_TTL_MS),
            generation: self.generation,
        });
        self.bound += 1;
    }

    fn forget(&mut self, pid: u32) {
        if let Some(p) = self.processes.remove(&pid) {
            self.bound -= p.requests.len();
        }
    }

    fn prune(&mut self, now: u64) {
        self.processes.retain(|_, p| {
            p.requests.retain(|b| b.deadline > now);
            !p.requests.is_empty()
        });
        self.bound = self.processes.values().map(|p| p.requests.len()).sum();
        self.next_prune = now.saturating_add(PRUNE_EVERY_MS);
    }

    /// The requester's identity, or `None` (counted) if the lookup cannot be attributed.
    fn attribute(&mut self, l: &Lookup, now: u64) -> Option<Identity> {
        let mut found: Option<&Option<Identity>> = None;
        let mut ambiguous = false;
        let live = self
            .processes
            .get(&l.client_pid)
            .into_iter()
            .flat_map(|p| &p.requests)
            .filter(|b| {
                b.deadline > now && b.qtype == l.qtype && b.name.eq_ignore_ascii_case(&l.name)
            });
        for b in live {
            // A request opened before a loss may have lost its own 3006, or the events that
            // would have made it ambiguous: never bind across a loss.
            ambiguous |= b.generation != self.generation;
            match found {
                None => found = Some(&b.identity),
                Some(identity) => ambiguous |= *identity != b.identity,
            }
        }
        match found {
            None | Some(None) => {
                self.counters.unattributed += 1;
                None
            }
            Some(_) if ambiguous => {
                self.counters.ambiguous += 1;
                None
            }
            Some(Some(identity)) => Some(identity.clone()),
        }
    }

    fn lookup(&mut self, l: Lookup, now: u64, hosts: &Hosts) -> Vec<Detection> {
        if self.resolver_pid != Some(l.header_pid) {
            self.counters.not_from_resolver += 1;
            return Vec::new();
        }
        let Some(identity) = self.attribute(&l, now) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if l.options & HOSTS_ONLY_COMPANION == HOSTS_ONLY_COMPANION {
            out.extend(self.companion(&l, &identity, hosts));
        }
        if l.status != 0 || l.addrs.is_empty() {
            return out;
        }
        // `attribute` rejects requests opened before a loss, so none happened yet.
        if l.options & BYPASS_CACHE != 0 {
            out.extend(self.detections(l, identity, Some(Signal::S2BypassCache), false, hosts));
        } else if self.expiry.len() >= MAX_PENDING {
            self.counters.pending_full += 1;
            out.extend(self.detections(l, identity, None, false, hosts));
        } else {
            let deadline = now.saturating_add(COMPANION_WAIT_MS);
            let key = (l.blob, l.client_pid);
            self.expiry.push_back((deadline, key));
            self.pending.entry(key).or_default().push(Pending {
                deadline,
                generation: self.generation,
                identity,
                lookup: l,
            });
        }
        out
    }

    /// S1: confirms the waiting first-family lookups of the same request (blob, requester,
    /// name, identity). A companion of another request never confirms anything.
    fn companion(&mut self, l: &Lookup, identity: &Identity, hosts: &Hosts) -> Vec<Detection> {
        let key = (l.blob, l.client_pid);
        let Some(list) = self.pending.get_mut(&key) else {
            return Vec::new();
        };
        let (hit, keep): (Vec<_>, Vec<_>) = std::mem::take(list)
            .into_iter()
            .partition(|p| p.identity == *identity && p.lookup.name.eq_ignore_ascii_case(&l.name));
        if keep.is_empty() {
            self.pending.remove(&key);
        } else {
            *list = keep;
        }
        let mut out = Vec::new();
        for p in hit {
            let loss = p.generation != self.generation;
            out.extend(self.detections(
                p.lookup,
                p.identity,
                Some(Signal::S1Companion),
                loss,
                hosts,
            ));
        }
        out
    }

    /// One detection per non-`Unknown` class among the lookup's addresses.
    fn detections(
        &self,
        l: Lookup,
        identity: Identity,
        signal: Option<Signal>,
        loss: bool,
        hosts: &Hosts,
    ) -> Vec<Detection> {
        let mut out: Vec<Detection> = Vec::new();
        for addr in l.addrs {
            let class = classify(Evidence {
                signal,
                build: self.build,
                loss,
                hosts_match: hosts.maps(&l.name, addr),
            });
            if class == Class::Unknown {
                continue;
            }
            match out.iter_mut().find(|d| d.class == class) {
                Some(d) => d.addrs.push(addr),
                None => out.push(Detection {
                    identity: identity.clone(),
                    pid: l.client_pid,
                    name: l.name.clone(),
                    qtype: l.qtype,
                    class,
                    addrs: vec![addr],
                }),
            }
        }
        out
    }
}

/// Addresses in a `QueryResults` string as the provider writes it, e.g. `"192.0.2.10;"` or
/// `"2001:db8::30;type: 5 a.example;"`. Non-address items are skipped; at most
/// [`MAX_RESULTS`] are kept.
pub fn parse_results(text: &str) -> Vec<IpAddr> {
    text.split(';')
        .filter_map(|s| s.trim().parse().ok())
        .take(MAX_RESULTS)
        .collect()
}

#[cfg(test)]
mod tests;
