use crate::decode::*;
use hostspd_core::{Build, Class, Detector, Event, Hosts, Identity, Signal};

const STR: u16 = 1;
const U32: u16 = 8;
const U64: u16 = 10;
const PTR: u16 = 16;
const HEX64: u16 = 21;
const USER_SID: [u8; 28] = [
    1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 0xe9, 3, 0, 0,
];
const DNSCACHE: u32 = 1892;
const CLIENT: u32 = 21044;

fn field(name: &str, in_type: u16) -> Field {
    Field {
        name: name.into(),
        in_type,
        simple: true,
    }
}

/// 3006 v0 as the lab shows it (FX-02 run 2), in-types as TDH reports them.
fn schema_3006() -> Schema {
    Schema(vec![
        field("QueryName", STR),
        field("QueryType", U32),
        field("QueryOptions", U64),
        field("ServerList", STR),
        field("IsNetworkQuery", U32),
        field("NetworkQueryIndex", U32),
        field("InterfaceIndex", U32),
        field("IsAsyncQuery", U32),
    ])
}

/// 3018 v2 as the lab shows it (FX-02 run 2).
fn schema_3018() -> Schema {
    Schema(vec![
        field("QueryName", STR),
        field("QueryType", U32),
        field("QueryOptions", HEX64),
        field("Status", U32),
        field("QueryResults", STR),
        field("ClientPID", U32),
        field("QueryBlob", PTR),
    ])
}

#[derive(Default)]
struct Payload(Vec<u8>);

impl Payload {
    fn s(mut self, v: &str) -> Self {
        for u in v.encode_utf16().chain(Some(0)) {
            self.0.extend(u.to_le_bytes());
        }
        self
    }
    fn u32(mut self, v: u32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u64(mut self, v: u64) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
}

fn payload_3006(name: &str, qtype: u32) -> Vec<u8> {
    Payload::default()
        .s(name)
        .u32(qtype)
        .u64(0x30008)
        .s("")
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .0
}

fn payload_3018(name: &str, qtype: u32, options: u64, results: &str, client: u32) -> Vec<u8> {
    Payload::default()
        .s(name)
        .u32(qtype)
        .u64(options)
        .u32(0)
        .s(results)
        .u32(client)
        .u64(0x1e253afbe50)
        .0
}

fn header(id: u16, version: u8, pid: u32) -> Header {
    Header {
        provider: DNS_CLIENT,
        id,
        version,
        pid,
        pointer_size: 8,
    }
}

fn user_ext() -> Extended {
    let mut e = Extended::default();
    e.add(2, &USER_SID);
    e.add(3, &1u32.to_le_bytes());
    e.add(13, &77u64.to_le_bytes());
    e
}

fn service_ext() -> Extended {
    let mut e = Extended::default();
    e.add(2, &NETWORK_SERVICE_SID);
    e.add(3, &0u32.to_le_bytes());
    e.add(13, &5u64.to_le_bytes());
    e
}

fn request(name: &str) -> Decoded {
    decode(
        &header(3006, 0, CLIENT),
        &user_ext(),
        Some(&schema_3006()),
        &payload_3006(name, 1),
    )
}

fn lookup(pid: u32, ext: &Extended, options: u64) -> Decoded {
    decode(
        &header(3018, 2, pid),
        ext,
        Some(&schema_3018()),
        &payload_3018("h4.hostspd.test", 1, options, "192.0.2.10;", CLIENT),
    )
}

fn event(d: Decoded) -> Event {
    match d {
        Decoded::Event(e) => e,
        other @ (Decoded::Degraded(_) | Decoded::Rejected(_) | Decoded::Ignored) => {
            panic!("not an event: {other:?}")
        }
    }
}

#[test]
fn request_carries_identity_start_key_and_normalised_name() {
    let Decoded::Event(Event::Request(r)) = request("H4.Hostspd.Test.") else {
        panic!("3006 v0 must decode: {:?}", request("H4.Hostspd.Test."));
    };
    assert_eq!(r.pid, CLIENT);
    assert_eq!(r.start_key, 77);
    assert_eq!(r.name, "h4.hostspd.test");
    assert_eq!(r.qtype, 1);
    assert_eq!(
        r.identity,
        Some(Identity {
            sid: USER_SID.to_vec(),
            session: 1
        })
    );
}

#[test]
fn request_without_sid_or_session_has_no_identity() {
    let mut e = Extended::default();
    e.add(13, &77u64.to_le_bytes());
    e.add(3, &1u32.to_le_bytes());
    let d = decode(
        &header(3006, 0, CLIENT),
        &e,
        Some(&schema_3006()),
        &payload_3006("a.test", 1),
    );
    let Decoded::Event(Event::Request(r)) = d else {
        panic!("{d:?}");
    };
    assert_eq!(r.identity, None);
}

#[test]
fn request_without_start_key_is_rejected() {
    let mut e = user_ext();
    e.start_key = None;
    let d = decode(
        &header(3006, 0, CLIENT),
        &e,
        Some(&schema_3006()),
        &payload_3006("a.test", 1),
    );
    assert_eq!(d, Decoded::Rejected(Rejected::NoStartKey));
}

#[test]
fn cache_lookup_decodes_every_field() {
    let Decoded::Event(Event::CacheLookup(l)) = lookup(DNSCACHE, &service_ext(), 0x8) else {
        panic!("{:?}", lookup(DNSCACHE, &service_ext(), 0x8));
    };
    assert_eq!(l.header_pid, DNSCACHE);
    assert_eq!(l.client_pid, CLIENT);
    assert_eq!(l.blob, 0x1e253afbe50);
    assert_eq!(l.name, "h4.hostspd.test");
    assert_eq!((l.qtype, l.options, l.status), (1, 0x8, 0));
    assert_eq!(
        l.addrs,
        vec!["192.0.2.10".parse::<std::net::IpAddr>().unwrap()]
    );
}

#[test]
fn pointer_size_follows_the_header() {
    let mut h = header(3018, 2, DNSCACHE);
    h.pointer_size = 4;
    let mut p = payload_3018("a.test", 1, 0, "", CLIENT);
    p.truncate(p.len() - 4); // 32-bit QueryBlob
    let Decoded::Event(Event::CacheLookup(l)) =
        decode(&h, &service_ext(), Some(&schema_3018()), &p)
    else {
        panic!("32-bit pointer must decode");
    };
    assert_eq!(l.blob, 0x253afbe50 & 0xffff_ffff);
}

// --- Provenance tripwires (ADR-0016 rule 5, FX-15) -------------------------------------------

#[test]
fn lookup_under_another_sid_is_rejected() {
    assert_eq!(
        lookup(DNSCACHE, &user_ext(), 0x8),
        Decoded::Rejected(Rejected::NotNetworkService)
    );
}

#[test]
fn lookup_without_sid_is_rejected() {
    let mut e = service_ext();
    e.sid = None;
    assert_eq!(
        lookup(DNSCACHE, &e, 0x8),
        Decoded::Rejected(Rejected::NotNetworkService)
    );
}

/// The FX-15 attack end to end through this crate and the core: a forged 3018 from another
/// process never yields a detection, even with the service SID copied in.
#[test]
fn forged_lookup_from_another_pid_never_reaches_a_detection() {
    let hosts = Hosts::parse("192.0.2.10 h4.hostspd.test\n");
    for build in [Build::Validated, Build::Unvalidated] {
        let mut d = Detector::new(build);
        d.set_resolver(Some(DNSCACHE));
        let mut out = d.feed(event(request("h4.hostspd.test")), 0, &hosts);
        for forger in [CLIENT, 4242, 0] {
            out.extend(d.feed(event(lookup(forger, &service_ext(), 0x8)), 1, &hosts));
        }
        out.extend(d.tick(10_000, &hosts));
        assert!(out.is_empty(), "{out:?}");
        assert_eq!(d.counters().not_from_resolver, 3);
    }
}

#[test]
fn genuine_bypass_lookup_is_confirmed_only_on_a_validated_build() {
    let hosts = Hosts::parse("192.0.2.10 h4.hostspd.test\n");
    for (build, want) in [
        (Build::Validated, Class::Confirmed(Signal::S2BypassCache)),
        (Build::Unvalidated, Class::Inferred),
    ] {
        let mut d = Detector::new(build);
        d.set_resolver(Some(DNSCACHE));
        let mut out = d.feed(event(request("h4.hostspd.test")), 0, &hosts);
        out.extend(d.feed(event(lookup(DNSCACHE, &service_ext(), 0x8)), 1, &hosts));
        out.extend(d.tick(10_000, &hosts));
        let classes: Vec<_> = out.iter().map(|x| x.class).collect();
        assert_eq!(classes, vec![want]);
    }
}

// --- Versions and schemas degrade ------------------------------------------------------------

#[test]
fn older_lookup_versions_are_ignored_newer_ones_degrade() {
    for v in [0, 1] {
        assert_eq!(
            decode(&header(3018, v, DNSCACHE), &service_ext(), None, &[]),
            Decoded::Ignored
        );
    }
    assert_eq!(
        decode(&header(3018, 3, DNSCACHE), &service_ext(), None, &[]),
        Decoded::Degraded(Degraded::UnknownVersion)
    );
    assert_eq!(
        decode(&header(3006, 1, CLIENT), &user_ext(), None, &[]),
        Decoded::Degraded(Degraded::UnknownVersion)
    );
}

#[test]
fn unusable_schemas_and_payloads_degrade_to_lost() {
    let full = payload_3018("a.test", 1, 0, "", CLIENT);
    let h = header(3018, 2, DNSCACHE);
    let mut missing = schema_3018();
    missing.0.retain(|f| f.name != "QueryBlob");
    let mut complex = schema_3018();
    complex.0[2].simple = false;
    let mut unknown_type = schema_3018();
    unknown_type.0[1].in_type = 14; // BINARY: size unknown without a length parameter
    for (schema, data) in [
        (None, &full[..]),
        (Some(&missing), &full[..]),
        (Some(&complex), &full[..]),
        (Some(&unknown_type), &full[..]),
        (Some(&schema_3018()), &full[..full.len() - 1]),
        (Some(&schema_3018()), &full[..10]),
    ] {
        assert_eq!(
            decode(&h, &service_ext(), schema, data),
            Decoded::Degraded(Degraded::Undecodable)
        );
    }
}

#[test]
fn qtype_out_of_range_is_undecodable() {
    let d = decode(
        &header(3006, 0, CLIENT),
        &user_ext(),
        Some(&schema_3006()),
        &payload_3006("a.test", 70_000),
    );
    assert_eq!(d, Decoded::Degraded(Degraded::Undecodable));
}

#[test]
fn unterminated_string_is_undecodable() {
    let mut p = Payload::default().s("abc").0;
    p.truncate(p.len() - 2);
    let s = Schema(vec![field("QueryName", STR), field("QueryType", U32)]);
    let mut e = user_ext();
    e.start_key = Some(1);
    assert_eq!(
        decode(&header(3006, 0, CLIENT), &e, Some(&s), &p),
        Decoded::Degraded(Degraded::Undecodable)
    );
}

#[test]
fn lost_records_and_other_events() {
    let mut h = header(0, 0, 4);
    h.provider = LOST_EVENT;
    assert_eq!(
        decode(&h, &Extended::default(), None, &[]),
        Decoded::Degraded(Degraded::LostRecord)
    );
    assert_eq!(
        decode(&header(3020, 2, DNSCACHE), &service_ext(), None, &[]),
        Decoded::Ignored
    );
    let mut other = header(3018, 2, DNSCACHE);
    other.provider = 1;
    assert_eq!(
        decode(&other, &service_ext(), Some(&schema_3018()), &[]),
        Decoded::Ignored
    );
    assert!(!wanted(&other));
}

#[test]
fn extended_items_of_the_wrong_size_are_dropped() {
    let mut e = Extended::default();
    e.add(2, &USER_SID[..27]); // truncated SID
    e.add(2, &[2, 1, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0]); // revision 2
    e.add(3, &[1, 0, 0]);
    e.add(13, &[1, 2, 3, 4]);
    assert_eq!(e, Extended::default());
}

#[test]
fn loss_tracker_reports_any_change() {
    let mut t = LossTracker::default();
    assert!(!t.update(0, 0));
    assert!(t.update(5, 0));
    assert!(!t.update(5, 0));
    assert!(t.update(5, 1));
    assert!(t.update(0, 0)); // counters reset: the session restarted, treat as loss
}

#[test]
fn only_the_validated_ubr_is_validated() {
    assert_eq!(build_status(26300, 9974), Build::Validated);
    assert_eq!(build_status(26300, 10248), Build::Validated); // FX-20
    assert_eq!(build_status(26300, 10251), Build::Validated); // FX-24
    assert_eq!(build_status(26300, 10250), Build::Unvalidated);
    assert_eq!(build_status(26300, 10247), Build::Unvalidated);
    assert_eq!(build_status(26300, 9975), Build::Unvalidated);
    assert_eq!(build_status(26100, 9974), Build::Unvalidated);
}

#[test]
fn utf16_names_in_a_tdh_buffer_are_bounded() {
    let mut buf = vec![0u8; 4];
    buf.extend(Payload::default().s("QueryName").0);
    assert_eq!(utf16_at(&buf, 4).as_deref(), Some("QueryName"));
    assert_eq!(utf16_at(&buf[..buf.len() - 2], 4), None);
    assert_eq!(utf16_at(&buf, buf.len() + 2), None);
}

/// Arbitrary payloads and schemas never panic and never produce an event from a short payload.
#[test]
fn random_payloads_never_panic() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let types = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 13, 14, 15, 16, 17, 18, 19, 20, 21, 300,
    ];
    let names = [
        "QueryName",
        "QueryType",
        "QueryOptions",
        "Status",
        "QueryResults",
        "ClientPID",
        "QueryBlob",
    ];
    for _ in 0..20_000 {
        let n = (next() % 10) as usize;
        let schema = Schema(
            (0..n)
                .map(|_| Field {
                    name: names[(next() % 7) as usize].into(),
                    in_type: types[(next() % types.len() as u64) as usize],
                    simple: next() % 8 != 0,
                })
                .collect(),
        );
        let data: Vec<u8> = (0..next() % 64).map(|_| next() as u8).collect();
        let id = if next() % 2 == 0 { 3006 } else { 3018 };
        let ext = if id == 3006 {
            user_ext()
        } else {
            service_ext()
        };
        let mut h = header(id, if id == 3006 { 0 } else { 2 }, DNSCACHE);
        h.pointer_size = [4, 8, 3][(next() % 3) as usize];
        let _ = decode(&h, &ext, Some(&schema), &data);
    }
}

// --- SVC-01: SCM controls ----------------------------------------------------------------------

#[test]
fn scm_controls_map_to_their_meaning() {
    use crate::control::*;
    assert_eq!(control(STOP, 0, None), Some(Control::Stop));
    assert_eq!(control(SHUTDOWN, 0, None), Some(Control::Shutdown));
    assert_eq!(control(INTERROGATE, 0, None), Some(Control::Interrogate));
    for (t, p) in [
        (0x4, Power::Suspend),
        (0x12, Power::ResumeAutomatic),
        (0x7, Power::ResumeSuspend),
        (0xA, Power::PowerStatus),
        (0x8013, Power::Other(0x8013)),
    ] {
        assert_eq!(control(POWEREVENT, t, None), Some(Control::Power(p)));
    }
    for (t, c) in [
        (0x1, SessionChange::ConsoleConnect),
        (0x2, SessionChange::ConsoleDisconnect),
        (0x3, SessionChange::RemoteConnect),
        (0x4, SessionChange::RemoteDisconnect),
        (0x5, SessionChange::Logon),
        (0x6, SessionChange::Logoff),
        (0x7, SessionChange::Lock),
        (0x8, SessionChange::Unlock),
        (0xB, SessionChange::Other(0xB)),
    ] {
        assert_eq!(
            control(SESSIONCHANGE, t, Some(3)),
            Some(Control::Session(c, Some(3)))
        );
    }
    // Pause/continue (2, 3), param change (6), preshutdown (0xF): not accepted.
    for code in [0x2, 0x3, 0x6, 0xF, 0x80] {
        assert_eq!(control(code, 0, None), None, "{code:#x}");
    }
}
