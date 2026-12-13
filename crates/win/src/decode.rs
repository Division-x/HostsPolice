//! Decoding without the Windows API: from an event's header, extended data, TDH schema and
//! payload bytes to a [`hostspd_core::Event`]. Everything here builds and is tested on Linux;
//! `sys` only copies the bytes out of ETW and calls [`decode`].
use hostspd_core::{Build, Event, Identity, Lookup, Request, parse_results};

/// `Microsoft-Windows-DNS-Client` (ADR-0005).
pub const DNS_CLIENT: u128 = 0x1c95126e_7eea_49a9_a3fe_a378b03ddb4d;
/// ETW's `RT_LostEvent` provider: the session lost events or buffers (DEP-01, ADR-0018).
pub const LOST_EVENT: u128 = 0x6a399ae0_4bc6_4de9_870b_3657f8947e7e;
/// Enable configuration measured by FX-08/FX-11 (ADR-0005).
pub const KEYWORD: u64 = 0x8000_0000_0000_0000;
pub const LEVEL: u8 = 4;
/// S-1-5-20 (NT AUTHORITY\NETWORK SERVICE), the identity the Dnscache service writes 3018 under.
pub const NETWORK_SERVICE_SID: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 20, 0, 0, 0];
/// Builds that passed the FX-02/FX-04/FX-11 protocol: `(build, UBR)` (ADR-0014). 10248: FX-20,
/// 10251: FX-24 (FX-02's capture identical to 9974's).
pub const VALIDATED_BUILDS: &[(u32, u32)] = &[(26300, 9974), (26300, 10248), (26300, 10251)];

const REQUEST: u16 = 3006;
const REQUEST_VERSION: u8 = 0;
const CACHE_LOOKUP: u16 = 3018;
const CACHE_LOOKUP_VERSION: u8 = 2;

const EXT_SID: u16 = 2;
const EXT_TS_ID: u16 = 3;
const EXT_PROCESS_START_KEY: u16 = 13;

/// TDH in-types the walker can step over (`tdh.h`).
mod in_type {
    pub const UNICODE_STRING: u16 = 1;
    pub const ANSI_STRING: u16 = 2;
    pub const INT8: u16 = 3;
    pub const UINT8: u16 = 4;
    pub const INT16: u16 = 5;
    pub const UINT16: u16 = 6;
    pub const INT32: u16 = 7;
    pub const UINT32: u16 = 8;
    pub const INT64: u16 = 9;
    pub const UINT64: u16 = 10;
    pub const BOOLEAN: u16 = 13;
    pub const GUID: u16 = 15;
    pub const POINTER: u16 = 16;
    pub const FILETIME: u16 = 17;
    pub const SYSTEMTIME: u16 = 18;
    pub const HEXINT32: u16 = 20;
    pub const HEXINT64: u16 = 21;
}

/// Whether a `(build, UBR)` is validated (ADR-0014). Anything else caps detections at `Inferred`.
pub fn build_status(build: u32, ubr: u32) -> Build {
    if VALIDATED_BUILDS.contains(&(build, ubr)) {
        Build::Validated
    } else {
        Build::Unvalidated
    }
}

/// One top-level property of an event's TDH schema, in payload order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub in_type: u16,
    /// No struct, array or length-parameter flags: its size follows from `in_type` alone.
    pub simple: bool,
}

/// The event's own schema, as TDH reports it (ADR-0005: never hard-coded offsets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema(pub Vec<Field>);

/// The parts of `EVENT_HEADER` the decoder uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub provider: u128,
    pub id: u16,
    pub version: u8,
    /// Written by the ETW runtime, not by the event's writer.
    pub pid: u32,
    /// 4 or 8, from `EVENT_HEADER_FLAG_32_BIT_HEADER`.
    pub pointer_size: usize,
}

/// Extended data items filled in by the ETW runtime (ADR-0006).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Extended {
    pub sid: Option<Vec<u8>>,
    pub session: Option<u32>,
    pub start_key: Option<u64>,
}

impl Extended {
    /// Records one `EVENT_HEADER_EXTENDED_DATA_ITEM`. Items of the wrong size are ignored, which
    /// leaves the field missing: missing identity is discarded downstream, never guessed.
    pub fn add(&mut self, ext_type: u16, data: &[u8]) {
        match ext_type {
            EXT_SID if sid_len(data) == Some(data.len()) => self.sid = Some(data.to_vec()),
            EXT_TS_ID => self.session = le(data, 4).map(|v| v as u32),
            EXT_PROCESS_START_KEY => self.start_key = le(data, 8),
            _ => {}
        }
    }
}

/// Length of a binary SID from its header: revision 1, then 8 + 4 × sub-authority count bytes.
fn sid_len(data: &[u8]) -> Option<usize> {
    match data {
        [1, n, ..] if *n <= 15 => Some(8 + 4 * usize::from(*n)),
        _ => None,
    }
}

/// A little-endian integer of exactly `n` bytes.
fn le(data: &[u8], n: usize) -> Option<u64> {
    (data.len() == n).then(|| {
        data.iter()
            .rev()
            .fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
    })
}

/// Why an event of interest became [`Event::Lost`]: the detector cannot trust what it missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Degraded {
    /// An `RT_LostEvent` record: the session dropped events.
    LostRecord,
    /// A 3006 or 3018 version this build was not validated with (ADR-0004, ADR-0005).
    UnknownVersion,
    /// No schema, a schema without the fields, or a payload that does not match it.
    Undecodable,
}

/// Why an event was dropped without affecting open requests. Counted by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
    /// A 3018 without the Dnscache service's SID (WIN-01, FX-15): forged or foreign.
    NotNetworkService,
    /// A 3006 without a Process Start Key cannot be bound (ADR-0006).
    NoStartKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    Event(Event),
    Degraded(Degraded),
    Rejected(Rejected),
    /// Not an event the detector uses.
    Ignored,
}

/// Does this event need its schema and extended data? Lets the caller skip TDH for the rest.
pub fn wanted(h: &Header) -> bool {
    h.provider == DNS_CLIENT
        && (h.id == REQUEST || (h.id == CACHE_LOOKUP && h.version >= CACHE_LOOKUP_VERSION))
}

/// Decodes one event. `schema` is needed only when [`wanted`] is true.
pub fn decode(h: &Header, ext: &Extended, schema: Option<&Schema>, data: &[u8]) -> Decoded {
    if h.provider == LOST_EVENT {
        return Decoded::Degraded(Degraded::LostRecord);
    }
    if !wanted(h) {
        return Decoded::Ignored;
    }
    if h.id == REQUEST {
        if h.version != REQUEST_VERSION {
            return Decoded::Degraded(Degraded::UnknownVersion);
        }
        let Some(start_key) = ext.start_key else {
            return Decoded::Rejected(Rejected::NoStartKey);
        };
        let Some(schema) = schema else {
            return Decoded::Degraded(Degraded::Undecodable);
        };
        return match request(h, ext, start_key, schema, data) {
            Some(r) => Decoded::Event(Event::Request(r)),
            None => Decoded::Degraded(Degraded::Undecodable),
        };
    }
    // 3018 v2 or later. v0/v1 lack QueryBlob or ClientPID: `wanted` already ignored them.
    if h.version != CACHE_LOOKUP_VERSION {
        return Decoded::Degraded(Degraded::UnknownVersion);
    }
    if ext.sid.as_deref() != Some(&NETWORK_SERVICE_SID[..]) {
        return Decoded::Rejected(Rejected::NotNetworkService);
    }
    let Some(schema) = schema else {
        return Decoded::Degraded(Degraded::Undecodable);
    };
    match lookup(h, schema, data) {
        Some(l) => Decoded::Event(Event::CacheLookup(l)),
        None => Decoded::Degraded(Degraded::Undecodable),
    }
}

fn request(
    h: &Header,
    ext: &Extended,
    start_key: u64,
    schema: &Schema,
    data: &[u8],
) -> Option<Request> {
    let [name, qtype] = walk(schema, data, h.pointer_size, ["QueryName", "QueryType"])?;
    Some(Request {
        pid: h.pid,
        start_key,
        name: normalize(name.text()?),
        qtype: u16::try_from(number(qtype)?).ok()?,
        identity: match (&ext.sid, ext.session) {
            (Some(sid), Some(session)) => Some(Identity {
                sid: sid.clone(),
                session,
            }),
            _ => None,
        },
    })
}

fn lookup(h: &Header, schema: &Schema, data: &[u8]) -> Option<Lookup> {
    let [name, qtype, options, status, results, client_pid, blob] = walk(
        schema,
        data,
        h.pointer_size,
        [
            "QueryName",
            "QueryType",
            "QueryOptions",
            "Status",
            "QueryResults",
            "ClientPID",
            "QueryBlob",
        ],
    )?;
    Some(Lookup {
        header_pid: h.pid,
        client_pid: u32::try_from(number(client_pid)?).ok()?,
        blob: number(blob)?,
        name: normalize(name.text()?),
        qtype: u16::try_from(number(qtype)?).ok()?,
        options: number(options)?,
        status: u32::try_from(number(status)?).ok()?,
        addrs: parse_results(results.text()?),
    })
}

/// The same form the core's `hosts` parser uses, so 3006 and 3018 names bind.
fn normalize(name: &str) -> String {
    name.trim_end_matches('.').to_ascii_lowercase()
}

fn number(v: Value) -> Option<u64> {
    match v {
        Value::Int(n) => Some(n),
        Value::Text(_) => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Int(u64),
    Text(String),
}

impl Value {
    fn text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            Value::Int(_) => None,
        }
    }
}

/// Steps through the payload in schema order until every wanted field is read. Fails on a
/// missing field, a field it cannot size before the last wanted one, or a short payload.
fn walk<const N: usize>(
    schema: &Schema,
    data: &[u8],
    pointer_size: usize,
    want: [&str; N],
) -> Option<[Value; N]> {
    let mut found: [Option<Value>; N] = std::array::from_fn(|_| None);
    let mut left = N;
    let mut at = 0usize;
    for field in &schema.0 {
        if left == 0 {
            break;
        }
        if !field.simple {
            return None;
        }
        let rest = data.get(at..)?;
        let (value, size) = read(field.in_type, rest, pointer_size)?;
        at += size;
        if let Some(i) = want.iter().position(|w| *w == field.name) {
            if found[i].is_none() {
                left -= 1;
            }
            found[i] = Some(value);
        }
    }
    if left != 0 {
        return None;
    }
    let mut out = found.into_iter();
    Some(std::array::from_fn(|_| {
        out.next().flatten().unwrap_or(Value::Int(0))
    }))
}

/// One value at the start of `data` and its size in bytes.
fn read(t: u16, data: &[u8], pointer_size: usize) -> Option<(Value, usize)> {
    use in_type::*;
    let int =
        |n: usize| -> Option<(Value, usize)> { Some((Value::Int(le(data.get(..n)?, n)?), n)) };
    match t {
        UNICODE_STRING => {
            let units: Vec<u16> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .take_while(|u| *u != 0)
                .collect();
            let size = (units.len() + 1) * 2;
            if size > data.len() {
                return None; // no terminator
            }
            Some((Value::Text(String::from_utf16(&units).ok()?), size))
        }
        ANSI_STRING => {
            let end = data.iter().position(|b| *b == 0)?;
            let text = std::str::from_utf8(data.get(..end)?).ok()?;
            Some((Value::Text(text.to_owned()), end + 1))
        }
        INT8 | UINT8 => int(1),
        INT16 | UINT16 => int(2),
        INT32 | UINT32 | HEXINT32 | BOOLEAN => int(4),
        INT64 | UINT64 | HEXINT64 | FILETIME => int(8),
        POINTER if pointer_size == 4 || pointer_size == 8 => int(pointer_size),
        GUID | SYSTEMTIME => Some((Value::Int(0), data.get(..16).map(|_| 16)?)),
        _ => None,
    }
}

/// A NUL-terminated UTF-16 string at byte offset `at` of a TDH buffer, bounded by the buffer.
pub fn utf16_at(buf: &[u8], at: usize) -> Option<String> {
    let units: Vec<u16> = buf
        .get(at..)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|u| *u != 0)
        .collect();
    let end = at + (units.len() + 1) * 2;
    if end > buf.len() {
        return None;
    }
    String::from_utf16(&units).ok()
}

/// Turns the session's `EventsLost` / `RealTimeBuffersLost` counters into "loss happened since
/// the last query". In-stream `RT_LostEvent` records are the primary signal; this is the backstop.
#[derive(Debug, Default, Clone, Copy)]
pub struct LossTracker {
    events: u32,
    buffers: u32,
}

impl LossTracker {
    pub fn update(&mut self, events_lost: u32, rt_buffers_lost: u32) -> bool {
        let changed = events_lost != self.events || rt_buffers_lost != self.buffers;
        self.events = events_lost;
        self.buffers = rt_buffers_lost;
        changed
    }
}

/// What the session saw, for diagnostics. Counts only: no names, PIDs or SIDs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counters {
    /// Records delivered by ETW, every provider.
    pub records: u64,
    /// Events handed to the consumer queue.
    pub queued: u64,
    /// Dropped because the queue was full; each run of drops becomes one `Event::Lost`.
    pub queue_full: u64,
    pub not_network_service: u64,
    pub no_start_key: u64,
    pub unknown_version: u64,
    pub undecodable: u64,
    /// `RT_LostEvent` records.
    pub lost_records: u64,
    /// Times the session's own loss counters moved, or could not be read.
    pub kernel_loss: u64,
}
