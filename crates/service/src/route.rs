//! Per-session routing (SVC-02; ADR-0016 rule 3; ADR-0020): which agent connection gets what.
//!
//! - **Key.** A connection is registered under the `(SID, session)` its [`Link::identity`] gives:
//!   the client's token, read after its `Hello` (FX-17). No message names an identity.
//! - **Route.** A detection goes only to the connection of its exact key. With no connection it
//!   is dropped and counted (`no_agent`), never kept for a later client.
//! - **Bounded.** Each connection has a queue of [`QUEUE`] frames. [`Router::route`] never
//!   blocks the ETW loop: a full queue drops the frame, counts it, and the connection reports
//!   `Dropped { count }` to its agent.
//! - **One connection per key.** A new connection of the same key replaces the old one (an agent
//!   restart), whose pending write is cancelled. At most [`MAX_LINKS`] connections exist at once.
//! - **Notices.** `EventsLost` and `HostsChanged` go to every connection, without content
//!   (F-02, ADR-0012). A flag per connection coalesces repeats, so a full queue never loses them.
//!
//! Platform-independent: the Windows pipe is one [`Link`]; the tests use another.
use hostspd_core::ipc::{ClientMsg, HEADER, ServerMsg};
use hostspd_core::{Detection, Identity};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Frames queued per connection. A resolution frame is at most 1,356 bytes (ADR-0020).
pub const QUEUE: usize = 256;
/// Connections at once, those still in their handshake included; more are closed at accept.
/// ponytail: a local user can hold the slots with idle handshakes ([`HELLO_WAIT`] each);
/// per-user slot limits if that ever matters (it only delays other agents' notices).
pub const MAX_LINKS: usize = 64;
/// How long a new connection has to send its `Hello`.
pub const HELLO_WAIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(10);
/// How often an idle connection checks that its agent is still there.
const IDLE: Duration = Duration::from_secs(1);

/// One accepted connection. `None` from any method means the client is gone or failed.
pub trait Link: Send + Sync {
    /// Bytes waiting to be read, without blocking.
    fn available(&self) -> Option<usize>;
    /// Reads some bytes; 0 at end of stream.
    fn read(&self, buf: &mut [u8]) -> Option<usize>;
    fn write_all(&self, buf: &[u8]) -> Option<()>;
    /// The client's `(SID, session)` from its token (identification level). Never from a message.
    fn identity(&self) -> Option<Identity>;
    /// Ends a read or write blocked in another thread.
    fn cancel(&self);
}

/// Counts only: no names, addresses or identities (ADR-0012).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    /// Resolutions queued to their agent.
    pub delivered: u64,
    /// Resolutions with no agent connected for their `(SID, session)`: dropped.
    pub no_agent: u64,
    /// Resolutions dropped because their agent's queue was full.
    pub queue_full: u64,
    /// Resolutions that cannot be encoded (name over 255 bytes, over 64 addresses): dropped.
    pub unsendable: u64,
    /// Connections closed at accept: [`MAX_LINKS`] reached.
    pub refused: u64,
    /// Connections closed before registration: no valid `Hello` in time, anything after it,
    /// or no identity from the token.
    pub handshake_failed: u64,
    /// Connections registered.
    pub registered: u64,
    /// Registered connections replaced by a newer one of the same key.
    pub replaced: u64,
}

#[derive(Debug, Default)]
struct Shared {
    dropped: AtomicU32,
    events_lost: AtomicBool,
    hosts_changed: AtomicBool,
}

struct Client {
    id: u64,
    tx: SyncSender<Vec<u8>>,
    shared: Arc<Shared>,
    link: Arc<dyn Link>,
}

#[derive(Default)]
struct State {
    clients: HashMap<Identity, Client>,
    next_id: u64,
    counters: Counters,
}

/// A service-wide notice for every connected agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    EventsLost,
    HostsChanged,
}

/// The routing table. Shared by the ETW loop ([`Router::route`]) and the connection threads.
#[derive(Default)]
pub struct Router {
    state: Mutex<State>,
    live: Arc<AtomicUsize>,
}

impl std::fmt::Debug for Router {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Router")
            .field("counters", &self.counters())
            .finish_non_exhaustive()
    }
}

/// A connection slot; freed on drop.
#[derive(Debug)]
pub struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

impl Router {
    fn lock(&self) -> MutexGuard<'_, State> {
        // No code holding the lock can panic; a poisoned table is still consistent.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn counters(&self) -> Counters {
        self.lock().counters
    }

    /// A slot for a new connection, or `None` (counted) if [`MAX_LINKS`] are in use.
    pub fn slot(&self) -> Option<Slot> {
        if self.live.fetch_add(1, SeqCst) >= MAX_LINKS {
            self.live.fetch_sub(1, SeqCst);
            self.lock().counters.refused += 1;
            return None;
        }
        Some(Slot(Arc::clone(&self.live)))
    }

    /// Queues `d` for the agent of its exact `(SID, session)`, or drops it. Never blocks.
    pub fn route(&self, d: &Detection) {
        let mut frame = Vec::new();
        let encoded = ServerMsg::Resolution(d.into()).encode(&mut frame);
        let mut s = self.lock();
        if encoded.is_err() {
            s.counters.unsendable += 1;
            return;
        }
        let sent = s.clients.get(&d.identity).map(|c| {
            let r = c.tx.try_send(frame);
            if matches!(r, Err(TrySendError::Full(_))) {
                c.shared.dropped.fetch_add(1, SeqCst);
            }
            r
        });
        let c = &mut s.counters;
        match sent {
            Some(Ok(())) => c.delivered += 1,
            Some(Err(TrySendError::Full(_))) => c.queue_full += 1,
            // Disconnected: the connection is ending and will unregister.
            None | Some(Err(TrySendError::Disconnected(_))) => c.no_agent += 1,
        }
    }

    /// Flags `notice` on every connection and wakes it.
    pub fn broadcast(&self, notice: Notice) {
        for c in self.lock().clients.values() {
            let flag = match notice {
                Notice::EventsLost => &c.shared.events_lost,
                Notice::HostsChanged => &c.shared.hosts_changed,
            };
            flag.store(true, SeqCst);
            // An empty frame is a wake-up. If the queue is full the flag is seen after it.
            let _ = c.tx.try_send(Vec::new());
        }
    }

    fn register(
        &self,
        key: Identity,
        link: Arc<dyn Link>,
    ) -> (u64, Receiver<Vec<u8>>, Arc<Shared>) {
        let (tx, rx) = sync_channel(QUEUE);
        let shared = Arc::new(Shared::default());
        let mut s = self.lock();
        s.next_id += 1;
        let id = s.next_id;
        s.counters.registered += 1;
        let client = Client {
            id,
            tx,
            shared: Arc::clone(&shared),
            link,
        };
        if let Some(old) = s.clients.insert(key, client) {
            s.counters.replaced += 1;
            // Its sender is dropped with `old`; a blocked write is cancelled.
            old.link.cancel();
        }
        (id, rx, shared)
    }

    fn unregister(&self, key: &Identity, id: u64) {
        let mut s = self.lock();
        if s.clients.get(key).is_some_and(|c| c.id == id) {
            s.clients.remove(key);
        }
    }

    /// Runs one connection to its end: handshake, registration, then frames until the agent
    /// goes away, breaks the protocol, is replaced, or the service stops.
    pub fn serve(&self, link: Arc<dyn Link>, instance: u64) {
        let Some(key) = handshake(link.as_ref()) else {
            self.lock().counters.handshake_failed += 1;
            return;
        };
        let (id, rx, shared) = self.register(key.clone(), Arc::clone(&link));
        let _ = pump(link.as_ref(), &rx, &shared, instance);
        self.unregister(&key, id);
    }
}

/// ADR-0020 rule 7: the agent's first and only frame is an empty `Hello`, then the identity
/// comes from the token. Anything else closes the connection before anything is sent.
fn handshake(link: &dyn Link) -> Option<Identity> {
    let deadline = Instant::now() + HELLO_WAIT;
    while link.available()? < HEADER {
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(POLL);
    }
    let mut buf = [0u8; HEADER];
    let mut got = 0;
    while let Some(rest) = buf.get_mut(got..).filter(|r| !r.is_empty()) {
        match link.read(rest)? {
            0 => return None,
            n => got += n,
        }
    }
    match ClientMsg::decode(&buf) {
        Ok((ClientMsg::Hello, HEADER)) if link.available()? == 0 => link.identity(),
        Ok(_) | Err(_) => None,
    }
}

fn send(link: &dyn Link, msg: &ServerMsg) -> Option<()> {
    let mut frame = Vec::new();
    msg.encode(&mut frame).ok()?;
    link.write_all(&frame)
}

fn pump(link: &dyn Link, rx: &Receiver<Vec<u8>>, shared: &Shared, instance: u64) -> Option<()> {
    send(link, &ServerMsg::Hello { instance })?;
    loop {
        match rx.recv_timeout(IDLE) {
            Ok(frame) if frame.is_empty() => {}
            Ok(frame) => link.write_all(&frame)?,
            // The agent sends nothing after its Hello; bytes waiting break the protocol.
            Err(RecvTimeoutError::Timeout) if link.available()? == 0 => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
        }
        let count = shared.dropped.swap(0, SeqCst);
        if count > 0 {
            send(link, &ServerMsg::Dropped { count })?;
        }
        if shared.events_lost.swap(false, SeqCst) {
            send(link, &ServerMsg::EventsLost)?;
        }
        if shared.hosts_changed.swap(false, SeqCst) {
            send(link, &ServerMsg::HostsChanged)?;
        }
    }
}

/// A value that differs each time the service starts (`Hello { instance }`, F-21), from the
/// OS-seeded hasher keys: no new dependency.
pub fn new_instance() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostspd_core::{Class, Signal};
    use std::sync::Condvar;
    use std::thread;

    /// An in-memory pipe end. `incoming` is what the client sent; `outgoing` what the service
    /// wrote. `identity` is the token's, whatever the client writes.
    #[derive(Default)]
    struct Fake {
        incoming: Mutex<Vec<u8>>,
        outgoing: Mutex<Vec<u8>>,
        written: Condvar,
        identity: Option<Identity>,
        gone: AtomicBool,
        cancelled: AtomicBool,
    }

    impl Fake {
        fn new(sid: u8, session: u32) -> Arc<Self> {
            Arc::new(Self {
                identity: Some(id(sid, session)),
                ..Self::default()
            })
        }
        fn send(&self, b: &[u8]) {
            self.incoming.lock().unwrap().extend_from_slice(b);
        }
        fn hello(&self) {
            let mut b = Vec::new();
            ClientMsg::Hello.encode(&mut b).unwrap();
            self.send(&b);
        }
        /// Decoded frames the service wrote so far.
        fn received(&self) -> Vec<ServerMsg> {
            let out = self.outgoing.lock().unwrap();
            let mut at = 0;
            let mut msgs = Vec::new();
            while at < out.len() {
                let (m, used) = ServerMsg::decode(&out[at..]).unwrap();
                msgs.push(m);
                at += used;
            }
            msgs
        }
        /// Waits until `n` frames were written (or 5 s).
        fn wait_for(&self, n: usize) -> Vec<ServerMsg> {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let got = self.received();
                if got.len() >= n || Instant::now() > deadline {
                    return got;
                }
                let g = self.outgoing.lock().unwrap();
                drop(
                    self.written
                        .wait_timeout(g, Duration::from_millis(20))
                        .unwrap(),
                );
            }
        }
    }

    impl Link for Fake {
        fn available(&self) -> Option<usize> {
            (!self.gone.load(SeqCst)).then(|| self.incoming.lock().unwrap().len())
        }
        fn read(&self, buf: &mut [u8]) -> Option<usize> {
            let mut inc = self.incoming.lock().unwrap();
            let n = buf.len().min(inc.len());
            buf[..n].copy_from_slice(&inc[..n]);
            inc.drain(..n);
            Some(n)
        }
        fn write_all(&self, buf: &[u8]) -> Option<()> {
            if self.gone.load(SeqCst) || self.cancelled.load(SeqCst) {
                return None;
            }
            self.outgoing.lock().unwrap().extend_from_slice(buf);
            self.written.notify_all();
            Some(())
        }
        fn identity(&self) -> Option<Identity> {
            self.identity.clone()
        }
        fn cancel(&self) {
            self.cancelled.store(true, SeqCst);
        }
    }

    fn id(sid: u8, session: u32) -> Identity {
        Identity {
            sid: vec![1, 1, 0, 0, 0, 0, 0, 5, sid, 0, 0, 0],
            session,
        }
    }

    fn detection(who: &Identity, name: &str) -> Detection {
        Detection {
            identity: who.clone(),
            pid: 7,
            name: name.into(),
            qtype: 1,
            class: Class::Confirmed(Signal::S1Companion),
            addrs: vec!["192.0.2.1".parse().unwrap()],
        }
    }

    fn names(msgs: &[ServerMsg]) -> Vec<String> {
        msgs.iter()
            .filter_map(|m| match m {
                ServerMsg::Resolution(r) => Some(r.name.clone()),
                ServerMsg::Hello { .. }
                | ServerMsg::EventsLost
                | ServerMsg::Dropped { .. }
                | ServerMsg::HostsChanged => None,
            })
            .collect()
    }

    /// Starts `serve` for `link` and waits until its Hello was answered.
    fn connect(router: &Arc<Router>, link: &Arc<Fake>) -> thread::JoinHandle<()> {
        link.hello();
        let (r, l) = (Arc::clone(router), Arc::clone(link));
        let h = thread::spawn(move || r.serve(l, 42));
        assert_eq!(
            link.wait_for(1).first(),
            Some(&ServerMsg::Hello { instance: 42 })
        );
        h
    }

    fn close(link: &Fake, h: thread::JoinHandle<()>) {
        link.gone.store(true, SeqCst);
        h.join().unwrap();
    }

    /// Acceptance: a client never receives another `(SID, session)`: not another user in the
    /// same session, not the same user in another session.
    #[test]
    fn each_agent_gets_only_its_own_key() {
        let router = Arc::new(Router::default());
        let keys = [(1, 0), (1, 1), (2, 0), (2, 1)];
        let links: Vec<_> = keys.iter().map(|&(s, n)| Fake::new(s, n)).collect();
        let hs: Vec<_> = links.iter().map(|l| connect(&router, l)).collect();
        for &(s, n) in &keys {
            for i in 0..3 {
                router.route(&detection(&id(s, n), &format!("{s}-{n}-{i}.test")));
            }
        }
        for (l, &(s, n)) in links.iter().zip(&keys) {
            let want: Vec<String> = (0..3).map(|i| format!("{s}-{n}-{i}.test")).collect();
            assert_eq!(names(&l.wait_for(4)), want);
        }
        for (l, h) in links.iter().zip(hs) {
            close(l, h);
        }
        assert_eq!(router.counters().delivered, 12);
        assert_eq!(router.counters().no_agent, 0);
    }

    /// Acceptance: identity comes from the token only. Whatever the client claims, it is routed
    /// by `Link::identity`; a Hello with a body (a would-be identity field) is refused.
    #[test]
    fn identity_is_the_tokens_and_hello_has_no_body() {
        let router = Arc::new(Router::default());
        let victim = id(9, 1);
        let attacker = Fake::new(3, 1);
        // A frame of the Hello kind with a body: oversize for its kind, refused, nothing sent.
        attacker.send(&[1, 0x80, 12, 0]);
        attacker.send(&victim.sid);
        router.serve(attacker.clone(), 1);
        assert!(attacker.received().is_empty());
        assert_eq!(router.counters().handshake_failed, 1);
        router.route(&detection(&victim, "victim.test"));
        assert_eq!(router.counters().no_agent, 1);
    }

    /// No valid Hello in time, a bad frame, bytes after the Hello, or no token identity: the
    /// connection is closed and receives nothing at all.
    #[test]
    fn bad_handshakes_get_nothing() {
        let cases: Vec<(&str, Vec<u8>, bool)> = vec![
            ("silent", vec![], true),
            ("short", vec![1, 0x80], true),
            ("other version", vec![2, 0x80, 0, 0], true),
            ("server kind", vec![1, 0x05, 0, 0], true),
            ("unknown kind", vec![1, 0x81, 0, 0], true),
            (
                "bytes after hello",
                vec![1, 0x80, 0, 0, 1, 0x80, 0, 0],
                true,
            ),
            ("no token identity", vec![1, 0x80, 0, 0], false),
        ];
        let router = Router::default();
        for (what, bytes, has_identity) in &cases {
            let link = Arc::new(Fake {
                identity: has_identity.then(|| id(1, 1)),
                ..Fake::default()
            });
            link.send(bytes);
            let t = Instant::now();
            router.serve(link.clone(), 1);
            assert!(link.received().is_empty(), "{what}");
            assert!(t.elapsed() < HELLO_WAIT + Duration::from_secs(1), "{what}");
        }
        let c = router.counters();
        assert_eq!((c.handshake_failed, c.registered), (cases.len() as u64, 0));
    }

    /// A gone client fails its handshake at once, without waiting for the timeout.
    #[test]
    fn a_gone_client_is_not_waited_for() {
        let router = Router::default();
        let link = Fake::new(1, 1);
        link.gone.store(true, SeqCst);
        let t = Instant::now();
        router.serve(link, 1);
        assert!(t.elapsed() < HELLO_WAIT);
    }

    /// Acceptance: with no agent for the key, a detection is dropped and counted, and a client
    /// that connects later never receives it.
    #[test]
    fn no_agent_drops_and_never_delivers_later() {
        let router = Arc::new(Router::default());
        let who = id(1, 1);
        router.route(&detection(&who, "early.test"));
        assert_eq!(router.counters().no_agent, 1);
        let link = Fake::new(1, 1);
        let h = connect(&router, &link);
        router.route(&detection(&who, "late.test"));
        assert_eq!(names(&link.wait_for(2)), ["late.test"]);
        close(&link, h);
        // After it left, nothing is kept either.
        router.route(&detection(&who, "after.test"));
        assert_eq!(router.counters().no_agent, 2);
    }

    /// A full queue drops (never blocks the caller), counts, and the agent is told how many.
    #[test]
    fn full_queue_drops_and_reports() {
        let router = Router::default();
        let who = id(1, 1);
        // Registered but not pumping: nothing drains the queue.
        let (reg, rx, shared) = router.register(who.clone(), Fake::new(1, 1));
        let t = Instant::now();
        for i in 0..QUEUE + 10 {
            router.route(&detection(&who, &format!("{i}.test")));
        }
        assert!(t.elapsed() < Duration::from_secs(1));
        let c = router.counters();
        assert_eq!((c.delivered, c.queue_full), (QUEUE as u64, 10));
        assert_eq!(shared.dropped.load(SeqCst), 10);
        // The pump delivers what was queued and reports the count once, as soon as it runs.
        let link = Fake::new(1, 1);
        link.gone.store(false, SeqCst);
        let pumped = thread::spawn({
            let l = link.clone();
            let s = Arc::clone(&shared);
            move || pump(l.as_ref(), &rx, &s, 5)
        });
        let msgs = link.wait_for(QUEUE + 2);
        let dropped: Vec<_> = msgs
            .iter()
            .filter(|m| matches!(m, ServerMsg::Dropped { .. }))
            .collect();
        assert_eq!(dropped, [&ServerMsg::Dropped { count: 10 }]);
        assert_eq!(names(&msgs).len(), QUEUE);
        link.gone.store(true, SeqCst);
        router.unregister(&who, reg);
        let _ = pumped.join().unwrap();
    }

    /// Oversize resolutions are not sent: dropped and counted.
    #[test]
    fn unsendable_is_counted() {
        let router = Router::default();
        let mut d = detection(&id(1, 1), "x.test");
        d.name = "a".repeat(300);
        router.route(&d);
        assert_eq!(router.counters().unsendable, 1);
    }

    /// Acceptance: hosts changes go to every connected agent, without content.
    #[test]
    fn notices_reach_every_agent() {
        let router = Arc::new(Router::default());
        let links = [Fake::new(1, 1), Fake::new(2, 2)];
        let hs: Vec<_> = links.iter().map(|l| connect(&router, l)).collect();
        router.broadcast(Notice::HostsChanged);
        router.broadcast(Notice::EventsLost);
        for l in &links {
            let got = l.wait_for(3);
            assert!(got.contains(&ServerMsg::HostsChanged), "{got:?}");
            assert!(got.contains(&ServerMsg::EventsLost), "{got:?}");
        }
        for (l, h) in links.iter().zip(hs) {
            close(l, h);
        }
    }

    /// A second connection of one key replaces the first: the old one is cancelled and ends,
    /// and only the new one receives.
    #[test]
    fn a_new_connection_replaces_the_old() {
        let router = Arc::new(Router::default());
        let old = Fake::new(1, 1);
        let h_old = connect(&router, &old);
        let new = Fake::new(1, 1);
        let h_new = connect(&router, &new);
        h_old.join().unwrap();
        assert!(old.cancelled.load(SeqCst));
        router.route(&detection(&id(1, 1), "a.test"));
        assert_eq!(names(&new.wait_for(2)), ["a.test"]);
        assert_eq!(names(&old.received()), Vec::<String>::new());
        close(&new, h_new);
        assert_eq!(router.counters().replaced, 1);
    }

    /// Bytes from the agent after its Hello close the connection.
    #[test]
    fn bytes_after_registration_close() {
        let router = Arc::new(Router::default());
        let link = Fake::new(1, 1);
        let h = connect(&router, &link);
        link.hello();
        h.join().unwrap();
        router.route(&detection(&id(1, 1), "a.test"));
        assert_eq!(router.counters().no_agent, 1);
    }

    #[test]
    fn slots_are_bounded_and_freed() {
        let router = Router::default();
        let slots: Vec<_> = (0..MAX_LINKS).map_while(|_| router.slot()).collect();
        assert_eq!(slots.len(), MAX_LINKS);
        assert!(router.slot().is_none());
        assert_eq!(router.counters().refused, 1);
        drop(slots);
        assert!(router.slot().is_some());
    }

    #[test]
    fn instances_differ() {
        assert_ne!(new_instance(), new_instance());
    }
}
