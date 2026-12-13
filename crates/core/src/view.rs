//! Presentation model (CORE-03): what the per-session agent shows, as plain state.
//!
//! No I/O, no clock reads (every call takes `now_ms`), no persistence (ADR-0012). The agent
//! (AGT-01) feeds it its own user's detections and draws [`View::popup`] and [`View::history`].
//!
//! - **F-12 / F-13.** One popup is visible at a time; detections of a hostname already waiting
//!   or visible add to its count instead of queueing again.
//! - **F-14.** Dismissing removes the hostname; its next resolution queues it again.
//! - **F-15 / F-16 / F-19.** Per-hostname mutes for 5, 15, 30 or 60 minutes or the monitoring
//!   session, and a global mute. No permanent mute exists.
//! - **F-20 / R-08.** History keeps the last [`MAX_HISTORY`] detections, muted ones included.
//! - **F-21.** Every [`Reset`] clears all mutes.
//! - **F-01 / F-04.** Addresses (loopback and null included) and the class are carried as
//!   received. An aggregated popup shows its latest detection's class, never a stronger one.
//! - **F-03.** Each detection carries the [`Origin`] the agent gives it: the requesting PID, the
//!   process name if the agent could read it, and the local time of day, for display only.
use crate::Class;
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;

/// F-20.
pub const MAX_HISTORY: usize = 100;
/// Hostnames waiting for, or in, the popup. A full queue drops the new hostname and counts it.
pub const MAX_QUEUE: usize = 100;
/// Per-hostname mutes held at once. Beyond it a new mute is refused.
pub const MAX_MUTES: usize = 256;

/// F-15 mute lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteFor {
    Min5,
    Min15,
    Min30,
    Min60,
    /// Until the next [`Reset`].
    Session,
}

/// F-21: every event that ends the monitoring session for this user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    Logon,
    Logoff,
    Lock,
    Suspend,
    Hibernate,
    AgentRestart,
    ServiceRestart,
    Shutdown,
    Reboot,
}

/// Where and when a detection was seen, as the agent reports it (display only).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    /// Requesting process ID.
    pub pid: u32,
    /// Its image name, if the agent could read it for a PID of its own session (F-03).
    pub process: Option<String>,
    /// Local time of day, minutes since midnight (`0..1440`).
    pub minute: u16,
}

/// One hostname in the popup queue, aggregated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub name: String,
    /// Detections since it was queued, saturating.
    pub count: u32,
    /// Class, addresses and origin of the latest detection.
    pub class: Class,
    pub addrs: Vec<IpAddr>,
    pub origin: Origin,
    pub last_ms: u64,
}

/// One history row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub class: Class,
    pub addrs: Vec<IpAddr>,
    pub origin: Origin,
    pub at_ms: u64,
    /// It raised no popup: a per-hostname or global mute was on.
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    Ms(u64),
    Session,
}

/// The agent's in-memory state.
#[derive(Debug, Default)]
pub struct View {
    queue: VecDeque<Alert>,
    history: VecDeque<Entry>,
    mutes: HashMap<String, Until>,
    global: bool,
    queue_full: u64,
}

impl View {
    pub fn new() -> Self {
        Self::default()
    }

    /// One detection of this user, without an origin (tests and callers that have none).
    pub fn detect(&mut self, name: &str, class: Class, addrs: &[IpAddr], now_ms: u64) {
        self.detect_from(name, class, addrs, Origin::default(), now_ms);
    }

    /// One detection of this user. `Unknown` is not a detection and is ignored.
    pub fn detect_from(
        &mut self,
        name: &str,
        class: Class,
        addrs: &[IpAddr],
        origin: Origin,
        now_ms: u64,
    ) {
        if class == Class::Unknown {
            return;
        }
        let muted = self.global || self.is_muted(name, now_ms);
        if self.history.len() == MAX_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(Entry {
            name: name.into(),
            class,
            addrs: addrs.to_vec(),
            origin: origin.clone(),
            at_ms: now_ms,
            muted,
        });
        if muted {
            return;
        }
        if let Some(a) = self.queue.iter_mut().find(|a| a.name == name) {
            a.count = a.count.saturating_add(1);
            a.class = class;
            a.addrs = addrs.to_vec();
            a.origin = origin;
            a.last_ms = now_ms;
        } else if self.queue.len() < MAX_QUEUE {
            self.queue.push_back(Alert {
                name: name.into(),
                count: 1,
                class,
                addrs: addrs.to_vec(),
                origin,
                last_ms: now_ms,
            });
        } else {
            self.queue_full += 1;
        }
    }

    /// F-12: the one visible popup.
    pub fn popup(&self) -> Option<&Alert> {
        self.queue.front()
    }

    /// F-14: close the visible popup; the next hostname, if any, becomes visible.
    pub fn dismiss(&mut self) {
        self.queue.pop_front();
    }

    /// F-15: mute `name` and drop it from the queue. False if [`MAX_MUTES`] are already held.
    pub fn mute(&mut self, name: &str, length: MuteFor, now_ms: u64) -> bool {
        self.mutes
            .retain(|_, u| *u == Until::Session || matches!(u, Until::Ms(t) if *t > now_ms));
        if self.mutes.len() >= MAX_MUTES && !self.mutes.contains_key(name) {
            return false;
        }
        let after = |min: u64| Until::Ms(now_ms.saturating_add(min * 60_000));
        let until = match length {
            MuteFor::Min5 => after(5),
            MuteFor::Min15 => after(15),
            MuteFor::Min30 => after(30),
            MuteFor::Min60 => after(60),
            MuteFor::Session => Until::Session,
        };
        self.mutes.insert(name.into(), until);
        self.queue.retain(|a| a.name != name);
        true
    }

    pub fn unmute(&mut self, name: &str) {
        self.mutes.remove(name);
    }

    pub fn is_muted(&self, name: &str, now_ms: u64) -> bool {
        match self.mutes.get(name) {
            Some(Until::Session) => true,
            Some(Until::Ms(t)) => now_ms < *t,
            None => false,
        }
    }

    /// F-16: while on, detections go to history only. Popups already queued stay.
    pub fn set_global_mute(&mut self, on: bool) {
        self.global = on;
    }

    pub fn global_mute(&self) -> bool {
        self.global
    }

    /// F-21: clear every mute, global included. Queue and history are kept.
    pub fn reset(&mut self, _why: Reset) {
        self.mutes.clear();
        self.global = false;
    }

    /// F-20: oldest first.
    pub fn history(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.history.iter()
    }

    /// The history window's "Clear" (F-20). Queue and mutes are kept.
    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    /// Hostnames dropped because the queue was full.
    pub fn queue_full(&self) -> u64 {
        self.queue_full
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Signal;

    const C: Class = Class::Confirmed(Signal::S1Companion);
    const MIN: u64 = 60_000;

    fn a(s: &str) -> Vec<IpAddr> {
        vec![s.parse().unwrap()]
    }

    #[test]
    fn one_popup_aggregated_by_hostname() {
        let mut v = View::new();
        v.detect("a.test", C, &a("10.0.0.1"), 1);
        v.detect("b.test", C, &a("10.0.0.2"), 2);
        v.detect("a.test", C, &a("10.0.0.1"), 3);
        let p = v.popup().unwrap();
        assert_eq!((p.name.as_str(), p.count, p.last_ms), ("a.test", 2, 3));
        v.dismiss();
        assert_eq!(v.popup().unwrap().name, "b.test");
        v.dismiss();
        assert!(v.popup().is_none());
    }

    #[test]
    fn dismissed_hostname_reappears_on_next_resolution() {
        let mut v = View::new();
        v.detect("a.test", C, &a("10.0.0.1"), 1);
        v.dismiss();
        assert!(v.popup().is_none());
        v.detect("a.test", C, &a("10.0.0.1"), 2);
        assert_eq!(v.popup().unwrap().count, 1);
    }

    #[test]
    fn timed_mutes_expire() {
        for (len, min) in [
            (MuteFor::Min5, 5),
            (MuteFor::Min15, 15),
            (MuteFor::Min30, 30),
            (MuteFor::Min60, 60),
        ] {
            let mut v = View::new();
            v.detect("a.test", C, &a("10.0.0.1"), 0);
            assert!(v.mute("a.test", len, 0));
            assert!(v.popup().is_none(), "muting drops the queued popup");
            v.detect("a.test", C, &a("10.0.0.1"), min * MIN - 1);
            assert!(v.popup().is_none(), "{len:?} still on");
            v.detect("a.test", C, &a("10.0.0.1"), min * MIN);
            assert!(v.popup().is_some(), "{len:?} over");
        }
    }

    #[test]
    fn session_mute_lasts_until_reset_and_mutes_one_hostname() {
        let mut v = View::new();
        v.mute("a.test", MuteFor::Session, 0);
        v.detect("a.test", C, &a("10.0.0.1"), u64::MAX);
        v.detect("b.test", C, &a("10.0.0.2"), u64::MAX);
        assert_eq!(v.popup().unwrap().name, "b.test");
        v.unmute("a.test");
        assert!(!v.is_muted("a.test", 0));
    }

    #[test]
    fn global_mute_keeps_history() {
        let mut v = View::new();
        v.set_global_mute(true);
        v.detect("a.test", C, &a("10.0.0.1"), 1);
        assert!(v.popup().is_none());
        assert!(v.history().next().unwrap().muted);
        v.set_global_mute(false);
        v.detect("a.test", C, &a("10.0.0.1"), 2);
        assert!(v.popup().is_some());
    }

    #[test]
    fn mutes_are_bounded() {
        let mut v = View::new();
        for i in 0..MAX_MUTES {
            assert!(v.mute(&format!("h{i}.test"), MuteFor::Session, 0));
        }
        assert!(!v.mute("one-more.test", MuteFor::Session, 0));
        assert!(
            v.mute("h0.test", MuteFor::Min5, 0),
            "an existing mute can change"
        );
    }

    #[test]
    fn expired_mutes_free_their_slot() {
        let mut v = View::new();
        for i in 0..MAX_MUTES {
            v.mute(&format!("h{i}.test"), MuteFor::Min5, 0);
        }
        assert!(v.mute("one-more.test", MuteFor::Min5, 5 * MIN));
    }

    #[test]
    fn history_keeps_last_100() {
        let mut v = View::new();
        for i in 0..250u64 {
            v.detect(&format!("h{i}.test"), C, &a("10.0.0.1"), i);
        }
        let h: Vec<_> = v.history().map(|e| e.at_ms).collect();
        assert_eq!(h, (150..250).collect::<Vec<_>>());
    }

    #[test]
    fn queue_is_bounded() {
        let mut v = View::new();
        for i in 0..MAX_QUEUE + 3 {
            v.detect(&format!("h{i}.test"), C, &a("10.0.0.1"), 0);
        }
        assert_eq!(v.queue_full(), 3);
        assert_eq!(v.history().count(), MAX_HISTORY);
    }

    fn reset_clears_mutes(r: Reset) {
        let mut v = View::new();
        v.mute("a.test", MuteFor::Session, 0);
        v.mute("b.test", MuteFor::Min60, 0);
        v.set_global_mute(true);
        v.reset(r);
        assert!(
            !v.global_mute() && !v.is_muted("a.test", 1) && !v.is_muted("b.test", 1),
            "{r:?}"
        );
        v.detect("a.test", C, &a("10.0.0.1"), 1);
        assert!(v.popup().is_some(), "{r:?}");
    }

    #[test]
    fn reset_logon() {
        reset_clears_mutes(Reset::Logon);
    }
    #[test]
    fn reset_logoff() {
        reset_clears_mutes(Reset::Logoff);
    }
    #[test]
    fn reset_lock() {
        reset_clears_mutes(Reset::Lock);
    }
    #[test]
    fn reset_suspend() {
        reset_clears_mutes(Reset::Suspend);
    }
    #[test]
    fn reset_hibernate() {
        reset_clears_mutes(Reset::Hibernate);
    }
    #[test]
    fn reset_agent_restart() {
        reset_clears_mutes(Reset::AgentRestart);
        // A restarted agent is a new View: nothing carries over.
        let v = View::new();
        assert!(!v.global_mute() && !v.is_muted("a.test", 0));
    }
    #[test]
    fn reset_service_restart() {
        reset_clears_mutes(Reset::ServiceRestart);
    }
    #[test]
    fn reset_shutdown() {
        reset_clears_mutes(Reset::Shutdown);
    }
    #[test]
    fn reset_reboot() {
        reset_clears_mutes(Reset::Reboot);
    }

    #[test]
    fn loopback_and_null_addresses_reach_the_view() {
        let mut v = View::new();
        let addrs: Vec<IpAddr> = ["127.0.0.1", "127.8.9.10", "::1", "0.0.0.0", "::"]
            .iter()
            .map(|s| s.parse().unwrap())
            .collect();
        v.detect("blocked.test", Class::Inferred, &addrs, 1);
        assert_eq!(v.popup().unwrap().addrs, addrs);
        assert_eq!(v.history().next().unwrap().addrs, addrs);
    }

    #[test]
    fn inferred_is_never_shown_as_confirmed() {
        let mut v = View::new();
        v.detect("a.test", C, &a("10.0.0.1"), 1);
        v.detect("a.test", Class::Inferred, &a("10.0.0.1"), 2);
        assert_eq!(
            v.popup().unwrap().class,
            Class::Inferred,
            "aggregation must not keep the stronger class"
        );
        assert_eq!(v.history().last().unwrap().class, Class::Inferred);
    }

    #[test]
    fn origin_follows_the_latest_detection() {
        let mut v = View::new();
        let o = |pid, p: Option<&str>, minute| Origin {
            pid,
            process: p.map(Into::into),
            minute,
        };
        v.detect_from("a.test", C, &a("10.0.0.1"), o(7, Some("x.exe"), 60), 1);
        v.detect_from("a.test", C, &a("10.0.0.1"), o(9, None, 61), 2);
        assert_eq!(v.popup().unwrap().origin, o(9, None, 61));
        let h: Vec<_> = v.history().map(|e| e.origin.pid).collect();
        assert_eq!(h, [7, 9]);
    }

    #[test]
    fn clear_history_keeps_queue_and_mutes() {
        let mut v = View::new();
        v.detect("a.test", C, &a("10.0.0.1"), 1);
        v.mute("b.test", MuteFor::Session, 1);
        v.clear_history();
        assert!(v.history().next().is_none());
        assert!(v.popup().is_some() && v.is_muted("b.test", 2));
    }

    #[test]
    fn unknown_is_not_shown() {
        let mut v = View::new();
        v.detect("a.test", Class::Unknown, &a("10.0.0.1"), 1);
        assert!(v.popup().is_none() && v.history().next().is_none());
    }

    /// Fixed-seed random operations (no `proptest`: ADR-0010 review not done). Invariants:
    /// history bounded, a muted hostname never in the queue, the popup's class is the class of
    /// its hostname's latest unmuted detection.
    #[test]
    fn random_operations_keep_invariants() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let classes = [
            Class::Inferred,
            C,
            Class::Confirmed(Signal::S2BypassCache),
            Class::Unknown,
        ];
        let lens = [
            MuteFor::Min5,
            MuteFor::Min15,
            MuteFor::Min30,
            MuteFor::Min60,
            MuteFor::Session,
        ];
        let mut v = View::new();
        let mut last: HashMap<String, Class> = HashMap::new();
        let mut now = 0;
        for _ in 0..20_000 {
            now += next(30 * MIN);
            let name = format!("h{}.test", next(8));
            match next(10) {
                0 => v.dismiss(),
                1 => {
                    v.mute(&name, lens[next(5) as usize], now);
                }
                2 => v.set_global_mute(next(2) == 0),
                3 => v.reset(Reset::Lock),
                _ => {
                    let c = classes[next(4) as usize];
                    let shown = !v.global_mute() && !v.is_muted(&name, now);
                    v.detect(&name, c, &a("127.0.0.1"), now);
                    if c != Class::Unknown && shown {
                        last.insert(name, c);
                    }
                }
            }
            assert!(v.history().count() <= MAX_HISTORY);
            for q in &v.queue {
                assert!(!v.is_muted(&q.name, now), "muted {} queued", q.name);
            }
            if let Some(p) = v.popup() {
                assert_eq!(Some(&p.class), last.get(&p.name));
            }
        }
    }
}
