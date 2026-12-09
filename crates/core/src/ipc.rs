//! Agent–service protocol (IPC-01, ADR-0020): the messages on the ADR-0016 pipe.
//!
//! Every message is one frame:
//!
//! ```text
//! version: u8 | kind: u8 | len: u16 LE | body: len bytes
//! ```
//!
//! - **Version.** Every frame carries [`VERSION`]. A frame of any other version is rejected
//!   ([`Error::Version`]); nothing is guessed from it (invariant 2).
//! - **Size.** Each kind has a maximum body ([`max_body`]); a larger `len` is rejected from the
//!   header alone, so a reader never buffers more than [`MAX_FRAME`] bytes.
//! - **Strict.** Unknown kinds, unknown class or address codes, bad UTF-8 and bytes left over in
//!   a body are rejected. A decoded frame re-encodes to the same bytes.
//! - **No identity.** No message carries a SID, session or user name. The service takes the
//!   client's identity from its token (FX-17) and routes by it; [`Resolution`] is a
//!   [`Detection`] without its identity.
//!
//! Decoding never panics (fuzzed in the tests).
use crate::{Class, Detection, MAX_RESULTS, Signal};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The protocol version this build speaks.
pub const VERSION: u8 = 1;
/// Frame header: version, kind, body length.
pub const HEADER: usize = 4;
/// Longest hostname carried, in UTF-8 bytes (a DNS name is at most 253 characters).
pub const MAX_NAME: usize = 255;
/// Most addresses in one [`Resolution`]: as many as the core keeps.
pub const MAX_ADDRS: usize = MAX_RESULTS;
const MAX_RESOLUTION: usize = 4 + 2 + 1 + 1 + MAX_NAME + 1 + MAX_ADDRS * 17;
/// Largest frame of any kind.
pub const MAX_FRAME: usize = HEADER + MAX_RESOLUTION;

// Kinds. Service → agent below 0x80, agent → service from 0x80: a frame sent the wrong way is
// an unknown kind.
const K_HELLO: u8 = 0x01;
const K_RESOLUTION: u8 = 0x02;
const K_EVENTS_LOST: u8 = 0x03;
const K_DROPPED: u8 = 0x04;
const K_HOSTS_CHANGED: u8 = 0x05;
const K_CLIENT_HELLO: u8 = 0x80;

/// Why a frame was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The buffer ends inside the frame. On a byte stream, read more; at end of stream, reject.
    Truncated,
    /// The frame is of another protocol version.
    Version(u8),
    /// No message of this kind exists in this direction.
    UnknownKind(u8),
    /// The body is longer than this kind allows (decoding), or the message does not fit
    /// (encoding: name over [`MAX_NAME`], more than [`MAX_ADDRS`] addresses).
    Oversize { kind: u8, len: usize },
    /// The body of this kind is not valid, or an `Unknown` class was to be encoded.
    Malformed(u8),
}

/// One `Confirmed` or `Inferred` resolution of the connected user, as the agent receives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// Requesting process, for F-03 (the agent names only PIDs of its own session).
    pub pid: u32,
    pub name: String,
    pub qtype: u16,
    /// Never `Unknown` on the wire.
    pub class: Class,
    pub addrs: Vec<IpAddr>,
}

impl From<&Detection> for Resolution {
    /// Drops the identity: the route already chose the agent (ADR-0016 rule 3).
    fn from(d: &Detection) -> Self {
        Self {
            pid: d.pid,
            name: d.name.clone(),
            qtype: d.qtype,
            class: d.class,
            addrs: d.addrs.clone(),
        }
    }
}

/// Service → agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerMsg {
    /// The service's answer to [`ClientMsg::Hello`], before anything else. `instance` is new
    /// each time the service starts: a different value after a reconnect means the service
    /// restarted (F-21).
    Hello {
        instance: u64,
    },
    Resolution(Resolution),
    /// The ETW session lost events, or one could not be decoded: some resolutions may be
    /// missing (degraded state, AGT-01).
    EventsLost,
    /// This connection's queue was full: `count` resolutions for this agent were dropped.
    Dropped {
        count: u32,
    },
    /// The `hosts` file changed (F-02). Never its content (ADR-0012).
    HostsChanged,
}

/// Agent → service. No request names a user or a session (ADR-0016 rule 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientMsg {
    /// The first frame of a connection. The service sends nothing before a valid one.
    Hello,
}

/// Maximum body length of a kind, `None` for an unknown kind.
pub fn max_body(kind: u8) -> Option<usize> {
    match kind {
        K_HELLO => Some(8),
        K_RESOLUTION => Some(MAX_RESOLUTION),
        K_DROPPED => Some(4),
        K_EVENTS_LOST | K_HOSTS_CHANGED | K_CLIENT_HELLO => Some(0),
        _ => None,
    }
}

impl ServerMsg {
    /// Appends this message as one frame.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        let mut body = Vec::new();
        let kind = match self {
            Self::Hello { instance } => {
                body.extend_from_slice(&instance.to_le_bytes());
                K_HELLO
            }
            Self::Resolution(r) => {
                encode_resolution(r, &mut body)?;
                K_RESOLUTION
            }
            Self::EventsLost => K_EVENTS_LOST,
            Self::Dropped { count } => {
                body.extend_from_slice(&count.to_le_bytes());
                K_DROPPED
            }
            Self::HostsChanged => K_HOSTS_CHANGED,
        };
        frame(kind, &body, out)
    }

    /// Decodes the first frame of `buf`. Returns the message and the bytes it used.
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), Error> {
        let (kind, body, used) = split(buf, |k| k < 0x80)?;
        let mut r = Reader(body);
        let msg = match kind {
            K_HELLO => r.u64().map(|instance| Self::Hello { instance }),
            K_RESOLUTION => decode_resolution(&mut r).map(Self::Resolution),
            K_EVENTS_LOST => Some(Self::EventsLost),
            K_DROPPED => r.u32().map(|count| Self::Dropped { count }),
            K_HOSTS_CHANGED => Some(Self::HostsChanged),
            _ => None,
        };
        match msg {
            Some(m) if r.0.is_empty() => Ok((m, used)),
            _ => Err(Error::Malformed(kind)),
        }
    }
}

impl ClientMsg {
    /// Appends this message as one frame.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Self::Hello => frame(K_CLIENT_HELLO, &[], out),
        }
    }

    /// Decodes the first frame of `buf`. Returns the message and the bytes it used.
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), Error> {
        let (kind, body, used) = split(buf, |k| k >= 0x80)?;
        match kind {
            K_CLIENT_HELLO if body.is_empty() => Ok((Self::Hello, used)),
            _ => Err(Error::Malformed(kind)),
        }
    }
}

fn frame(kind: u8, body: &[u8], out: &mut Vec<u8>) -> Result<(), Error> {
    let len = body.len();
    match (max_body(kind), u16::try_from(len)) {
        (Some(max), Ok(len16)) if len <= max => {
            out.extend_from_slice(&[VERSION, kind]);
            out.extend_from_slice(&len16.to_le_bytes());
            out.extend_from_slice(body);
            Ok(())
        }
        _ => Err(Error::Oversize { kind, len }),
    }
}

/// Checks the header in order (version, kind, size, completeness) and splits off the body.
fn split(buf: &[u8], ours: fn(u8) -> bool) -> Result<(u8, &[u8], usize), Error> {
    let mut r = Reader(buf);
    let version = r.u8().ok_or(Error::Truncated)?;
    if version != VERSION {
        return Err(Error::Version(version));
    }
    let kind = r.u8().ok_or(Error::Truncated)?;
    let max = max_body(kind)
        .filter(|_| ours(kind))
        .ok_or(Error::UnknownKind(kind))?;
    let len = usize::from(r.u16().ok_or(Error::Truncated)?);
    if len > max {
        return Err(Error::Oversize { kind, len });
    }
    let body = r.take(len).ok_or(Error::Truncated)?;
    Ok((kind, body, HEADER + len))
}

fn encode_resolution(r: &Resolution, out: &mut Vec<u8>) -> Result<(), Error> {
    let class = match r.class {
        Class::Inferred => 1,
        Class::Confirmed(Signal::S1Companion) => 2,
        Class::Confirmed(Signal::S2BypassCache) => 3,
        Class::Unknown => return Err(Error::Malformed(K_RESOLUTION)),
    };
    let name_len = u8::try_from(r.name.len());
    let addr_count = u8::try_from(r.addrs.len());
    let (Ok(name_len), Ok(addr_count)) = (name_len, addr_count) else {
        return Err(oversize(r));
    };
    if r.addrs.len() > MAX_ADDRS {
        return Err(oversize(r));
    }
    out.extend_from_slice(&r.pid.to_le_bytes());
    out.extend_from_slice(&r.qtype.to_le_bytes());
    out.push(class);
    out.push(name_len);
    out.extend_from_slice(r.name.as_bytes());
    out.push(addr_count);
    for a in &r.addrs {
        match a {
            IpAddr::V4(v4) => {
                out.push(4);
                out.extend_from_slice(&v4.octets());
            }
            IpAddr::V6(v6) => {
                out.push(6);
                out.extend_from_slice(&v6.octets());
            }
        }
    }
    Ok(())
}

fn oversize(r: &Resolution) -> Error {
    Error::Oversize {
        kind: K_RESOLUTION,
        len: r.name.len().max(r.addrs.len()),
    }
}

fn decode_resolution(r: &mut Reader) -> Option<Resolution> {
    let pid = r.u32()?;
    let qtype = r.u16()?;
    let class = match r.u8()? {
        1 => Class::Inferred,
        2 => Class::Confirmed(Signal::S1Companion),
        3 => Class::Confirmed(Signal::S2BypassCache),
        _ => return None,
    };
    let name_len = usize::from(r.u8()?);
    let name = std::str::from_utf8(r.take(name_len)?).ok()?.to_owned();
    let count = usize::from(r.u8()?);
    if count > MAX_ADDRS {
        return None;
    }
    let mut addrs = Vec::with_capacity(count);
    for _ in 0..count {
        addrs.push(match r.u8()? {
            4 => IpAddr::V4(Ipv4Addr::from(r.array::<4>()?)),
            6 => IpAddr::V6(Ipv6Addr::from(r.array::<16>()?)),
            _ => return None,
        });
    }
    Some(Resolution {
        pid,
        name,
        qtype,
        class,
        addrs,
    })
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(u8::from_le_bytes)
    }
    fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Identity;

    fn resolution(name: &str, addrs: Vec<IpAddr>, class: Class) -> Resolution {
        Resolution {
            pid: 4242,
            name: name.to_owned(),
            qtype: 28,
            class,
            addrs,
        }
    }

    fn largest() -> Resolution {
        let v6 = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
        resolution(&"a".repeat(MAX_NAME), vec![v6; MAX_ADDRS], Class::Inferred)
    }

    fn all_server() -> Vec<ServerMsg> {
        let v4 = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7));
        let v6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
        vec![
            ServerMsg::Hello { instance: 0 },
            ServerMsg::Hello {
                instance: u64::MAX - 1,
            },
            ServerMsg::Resolution(resolution(
                "intranet.example",
                vec![v4, v6],
                Class::Confirmed(Signal::S1Companion),
            )),
            ServerMsg::Resolution(resolution(
                "x.test",
                vec![IpAddr::V4(Ipv4Addr::UNSPECIFIED)],
                Class::Confirmed(Signal::S2BypassCache),
            )),
            ServerMsg::Resolution(resolution("ñandú.example", vec![], Class::Inferred)),
            ServerMsg::Resolution(resolution("", vec![], Class::Inferred)),
            ServerMsg::Resolution(largest()),
            ServerMsg::EventsLost,
            ServerMsg::Dropped { count: 0 },
            ServerMsg::Dropped { count: u32::MAX },
            ServerMsg::HostsChanged,
        ]
    }

    fn enc(m: &ServerMsg) -> Vec<u8> {
        let mut out = Vec::new();
        m.encode(&mut out).unwrap();
        out
    }

    #[test]
    fn every_message_round_trips() {
        for m in all_server() {
            let bytes = enc(&m);
            assert_eq!(bytes[0], VERSION);
            assert!(bytes.len() <= MAX_FRAME);
            assert_eq!(ServerMsg::decode(&bytes), Ok((m, bytes.len())));
        }
        let mut out = Vec::new();
        ClientMsg::Hello.encode(&mut out).unwrap();
        assert_eq!(out, [VERSION, 0x80, 0, 0]);
        assert_eq!(ClientMsg::decode(&out), Ok((ClientMsg::Hello, 4)));
    }

    #[test]
    fn largest_message_is_max_frame() {
        assert_eq!(enc(&ServerMsg::Resolution(largest())).len(), MAX_FRAME);
    }

    #[test]
    fn a_stream_of_frames_decodes_in_order() {
        let msgs = all_server();
        let stream: Vec<u8> = msgs.iter().flat_map(enc).collect();
        let mut at = 0;
        for m in msgs {
            let (got, used) = ServerMsg::decode(&stream[at..]).unwrap();
            assert_eq!(got, m);
            at += used;
        }
        assert_eq!(at, stream.len());
    }

    #[test]
    fn every_truncation_is_truncated() {
        for m in all_server() {
            let bytes = enc(&m);
            for cut in 0..bytes.len() {
                assert_eq!(ServerMsg::decode(&bytes[..cut]), Err(Error::Truncated));
            }
        }
        assert_eq!(
            ClientMsg::decode(&[VERSION, 0x80, 0]),
            Err(Error::Truncated)
        );
    }

    #[test]
    fn other_versions_are_rejected() {
        for v in [0, 2, 0xff] {
            let mut bytes = enc(&ServerMsg::HostsChanged);
            bytes[0] = v;
            assert_eq!(ServerMsg::decode(&bytes), Err(Error::Version(v)));
            assert_eq!(ClientMsg::decode(&bytes), Err(Error::Version(v)));
            assert_eq!(ServerMsg::decode(&[v]), Err(Error::Version(v)));
        }
    }

    #[test]
    fn unknown_and_wrong_direction_kinds_are_rejected() {
        for k in [0x00, 0x06, 0x7f, 0x81, 0xff] {
            assert_eq!(
                ServerMsg::decode(&[VERSION, k, 0, 0]),
                Err(Error::UnknownKind(k))
            );
        }
        // A client frame sent to the agent, and a server frame sent to the service.
        assert_eq!(
            ServerMsg::decode(&[VERSION, 0x80, 0, 0]),
            Err(Error::UnknownKind(0x80))
        );
        assert_eq!(
            ClientMsg::decode(&enc(&ServerMsg::HostsChanged)),
            Err(Error::UnknownKind(K_HOSTS_CHANGED))
        );
    }

    #[test]
    fn oversize_is_rejected_from_the_header() {
        // Only the header is given: the length alone rejects it, no body is awaited.
        for (kind, len) in [
            (K_HELLO, 9),
            (K_RESOLUTION, MAX_RESOLUTION + 1),
            (K_RESOLUTION, 0xffff),
            (K_EVENTS_LOST, 1),
            (K_DROPPED, 5),
            (K_HOSTS_CHANGED, 1),
        ] {
            let l = u16::try_from(len).unwrap().to_le_bytes();
            assert_eq!(
                ServerMsg::decode(&[VERSION, kind, l[0], l[1]]),
                Err(Error::Oversize { kind, len })
            );
        }
        assert_eq!(
            ClientMsg::decode(&[VERSION, 0x80, 1, 0, 0]),
            Err(Error::Oversize { kind: 0x80, len: 1 })
        );
    }

    #[test]
    fn oversize_messages_are_not_encoded() {
        let long = resolution(&"a".repeat(MAX_NAME + 1), vec![], Class::Inferred);
        let v4 = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let many = resolution("a.test", vec![v4; MAX_ADDRS + 1], Class::Inferred);
        let mut out = Vec::new();
        for r in [long, many] {
            let err = ServerMsg::Resolution(r).encode(&mut out);
            assert!(matches!(
                err,
                Err(Error::Oversize {
                    kind: K_RESOLUTION,
                    ..
                })
            ));
        }
        assert!(out.is_empty());
    }

    #[test]
    fn unknown_class_is_never_sent() {
        let mut out = Vec::new();
        let r = resolution("a.test", vec![], Class::Unknown);
        assert_eq!(
            ServerMsg::Resolution(r).encode(&mut out),
            Err(Error::Malformed(K_RESOLUTION))
        );
        assert!(out.is_empty());
    }

    /// Body offsets of a resolution: pid 0..4, qtype 4..6, class 6, name length 7, name 8..
    #[test]
    fn malformed_bodies_are_rejected() {
        let base = enc(&ServerMsg::Resolution(resolution(
            "ab",
            vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
            Class::Inferred,
        )));
        let body = HEADER;
        let bad = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut b = base.clone();
            f(&mut b);
            let len = u16::try_from(b.len() - HEADER).unwrap().to_le_bytes();
            b[2] = len[0];
            b[3] = len[1];
            assert_eq!(
                ServerMsg::decode(&b),
                Err(Error::Malformed(K_RESOLUTION)),
                "{b:?}"
            );
        };
        for class in [0, 4, 0xff] {
            bad(&|b| b[body + 6] = class); // unknown class: never upgraded, never guessed
        }
        bad(&|b| b[body + 8] = 0xff); // invalid UTF-8 in the name
        bad(&|b| b[body + 7] = 3); // name length past the name
        bad(&|b| b[body + 11] = 5); // unknown address family
        bad(&|b| b[body + 10] = 2); // more addresses than present
        bad(&|b| b[body + 10] = u8::try_from(MAX_ADDRS + 1).unwrap()); // over MAX_ADDRS
        bad(&|b| b.push(0)); // trailing byte
        bad(&|b| {
            b.pop();
        }); // short address, length consistent
        // Fixed-size bodies shorter than their size.
        assert_eq!(
            ServerMsg::decode(&[VERSION, K_DROPPED, 3, 0, 1, 2, 3]),
            Err(Error::Malformed(K_DROPPED))
        );
        assert_eq!(
            ServerMsg::decode(&[VERSION, K_HELLO, 0, 0]),
            Err(Error::Malformed(K_HELLO))
        );
    }

    /// Acceptance: no request carries a SID, session or user name. This match lists every
    /// [`ClientMsg`] variant with all its fields; a variant or field added later breaks it and
    /// must be reviewed against ADR-0016 rule 3.
    #[test]
    fn requests_carry_no_identity() {
        let fields = |m: ClientMsg| match m {
            ClientMsg::Hello => {}
        };
        fields(ClientMsg::Hello);
    }

    /// Acceptance: identity is never read from a message. A detection's SID and session are not
    /// on the wire, and nothing decoded carries an [`Identity`].
    #[test]
    fn identity_is_not_on_the_wire() {
        let sid: Vec<u8> = vec![1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0, 0xde, 0xad, 0xbe, 0xef];
        let d = Detection {
            identity: Identity {
                sid: sid.clone(),
                session: 0x5a5a_5a5a,
            },
            pid: 7,
            name: "a.test".into(),
            qtype: 1,
            class: Class::Inferred,
            addrs: vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
        };
        let bytes = enc(&ServerMsg::Resolution(Resolution::from(&d)));
        assert!(!bytes.windows(sid.len()).any(|w| w == sid.as_slice()));
        assert!(!bytes.windows(4).any(|w| w == [0x5a; 4]));
        let (got, _) = ServerMsg::decode(&bytes).unwrap();
        let ServerMsg::Resolution(r) = got else {
            panic!("not a resolution")
        };
        // `Resolution` has exactly these fields; an added identity field breaks this pattern.
        let Resolution {
            pid,
            name,
            qtype,
            class,
            addrs,
        } = r;
        assert_eq!(
            (pid, name, qtype, class, addrs),
            (7, d.name, 1, d.class, d.addrs)
        );
    }

    /// Decoder fuzz run: random bytes and mutated valid frames, deterministic seed. A decode
    /// never panics, never uses more bytes than given, and anything accepted re-encodes to the
    /// exact bytes it came from (no lenient parse can turn into a different message).
    #[test]
    fn fuzz_decoders() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let corpus: Vec<Vec<u8>> = all_server().iter().map(enc).collect();
        let mut accepted = 0u32;
        for i in 0..300_000u32 {
            let mut b = if i % 4 == 0 {
                let n = usize::try_from(rnd() % 64).unwrap();
                (0..n).map(|_| rnd() as u8).collect()
            } else {
                let mut b = corpus[usize::try_from(rnd()).unwrap() % corpus.len()].clone();
                for _ in 0..1 + rnd() % 4 {
                    let at = usize::try_from(rnd()).unwrap() % b.len().max(1);
                    match rnd() % 5 {
                        0 if !b.is_empty() => b[at] ^= 1 << (rnd() % 8),
                        1 if !b.is_empty() => b[at] = rnd() as u8,
                        2 => b.truncate(at),
                        3 => b.insert(at.min(b.len()), rnd() as u8),
                        _ if b.len() > HEADER => b[2] = rnd() as u8, // length byte
                        _ => {}
                    }
                }
                b
            };
            if i % 2 == 0 && b.len() > 1 {
                b[0] = VERSION; // keep most inputs past the version check
            }
            if let Ok((m, used)) = ServerMsg::decode(&b) {
                accepted += 1;
                assert!(used <= b.len());
                assert_eq!(enc(&m), b[..used]);
            }
            if let Ok((m, used)) = ClientMsg::decode(&b) {
                let mut out = Vec::new();
                m.encode(&mut out).unwrap();
                assert_eq!(out, b[..used]);
            }
        }
        assert!(accepted > 1_000, "the mutations reach the body decoders");
    }
}
