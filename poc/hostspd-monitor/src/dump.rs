//! EXPERIMENTAL (FX-13, FX-14): dump the binding-relevant fields of DNS-Client events 3006 and
//! 3016/3018-3020 as tab-separated lines, with the extended data items SID, TS_ID and Process
//! Start Key, so binding strategies can be compared offline against ground truth. Lab only:
//! the output contains SIDs and names and is sanitized before anything is committed.
use ferrisetw::parser::{Parser, Pointer};
use ferrisetw::provider::{Provider, TraceFlags};
use ferrisetw::trace::{UserTrace, stop_trace_by_name};
use ferrisetw::{EventRecord, SchemaLocator};
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{TrySendError, sync_channel};
use std::time::{Duration, Instant};

const SESSION: &str = "hostspd-dump";
const DNS_CLIENT: &str = "1c95126e-7eea-49a9-a3fe-a378b03ddb4d";
const EXT_SID: u16 = 2;
const EXT_TS_ID: u16 = 3;
const EXT_PROCESS_START_KEY: u16 = 13; // EVENT_HEADER_EXT_TYPE_PROCESS_START_KEY

/// Same layout as `win::ExtItem` (`EVENT_HEADER_EXTENDED_DATA_ITEM`, evntcons.h).
#[repr(C)]
struct ExtItem {
    _reserved1: u16,
    ext_type: u16,
    _linkage: u16,
    data_size: u16,
    data_ptr: u64,
}

fn ext(record: &EventRecord) -> (String, String, String) {
    let (mut sid, mut ts, mut key) = (String::from("-"), String::from("-"), String::from("-"));
    for item in record.extended_data() {
        // SAFETY: EventHeaderExtendedDataItem is #[repr(transparent)] over
        // EVENT_HEADER_EXTENDED_DATA_ITEM, whose C layout `ExtItem` mirrors.
        let raw = unsafe { &*(item as *const _ as *const ExtItem) };
        if raw.data_ptr == 0 {
            continue;
        }
        // SAFETY: ETW guarantees `data_ptr` points to `data_size` readable bytes for the
        // duration of the callback; we copy them out immediately.
        let b = unsafe {
            std::slice::from_raw_parts(raw.data_ptr as *const u8, raw.data_size as usize)
        };
        match raw.ext_type {
            EXT_SID => sid = b.iter().map(|x| format!("{x:02x}")).collect(),
            EXT_TS_ID if b.len() >= 4 => {
                ts = u32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string()
            }
            EXT_PROCESS_START_KEY if b.len() >= 8 => {
                key =
                    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]).to_string()
            }
            _ => {}
        }
    }
    (sid, ts, key)
}

/// Runs for `secs`, writing one line per event to `out`; returns the counters line.
pub fn run(secs: u64, out: impl Write) -> Result<String, String> {
    let (tx, rx) = sync_channel::<String>(65_536);
    let dropped = Arc::new(AtomicU64::new(0));
    let d = Arc::clone(&dropped);
    let callback = move |record: &EventRecord, locator: &SchemaLocator| {
        let id = record.event_id();
        if id != 3006 && !(3016..=3020).contains(&id) {
            return;
        }
        let Ok(schema) = locator.event_schema(record) else {
            return;
        };
        let p = Parser::create(record, &schema);
        let name = p
            .try_parse::<String>("QueryName")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let qtype = p.try_parse::<u32>("QueryType").unwrap_or_default();
        let cpid = p
            .try_parse::<u32>("ClientPID")
            .map_or("-".into(), |v| v.to_string());
        let blob = p
            .try_parse::<Pointer>("QueryBlob")
            .map_or("-".into(), |v| format!("{:x}", *v as u64));
        let (sid, ts, key) = ext(record);
        let line = format!(
            "{}\t{id}\t{}\t{}\t{}\t{cpid}\t{blob}\t{name}\t{qtype}\t{sid}\t{ts}\t{key}",
            record.raw_timestamp(),
            record.version(),
            record.process_id(),
            record.thread_id()
        );
        // Never block the ETW thread: a full queue drops with a counter.
        if let Err(TrySendError::Full(_)) = tx.try_send(line) {
            d.fetch_add(1, Ordering::Relaxed);
        }
    };
    let provider = Provider::by_guid(DNS_CLIENT)
        .any(0x8000_0000_0000_0000)
        .trace_flags(
            TraceFlags::EVENT_ENABLE_PROPERTY_SID
                | TraceFlags::EVENT_ENABLE_PROPERTY_TS_ID
                | TraceFlags::EVENT_ENABLE_PROPERTY_PROCESS_START_KEY,
        )
        .level(4)
        .add_callback(callback)
        .build();
    let _ = stop_trace_by_name(SESSION);
    let trace = UserTrace::new()
        .named(SESSION.into())
        .enable(provider)
        .start_and_process()
        .map_err(|e| format!("cannot start ETW session: {e:?}"))?;
    let mut out = std::io::BufWriter::new(out);
    let _ = writeln!(
        out,
        "ts\tid\tver\thdr_pid\thdr_tid\tclient_pid\tblob\tname\tqtype\tsid\tsession\tstart_key"
    );
    let deadline = Instant::now() + Duration::from_secs(secs);
    let mut lines = 0u64;
    while Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(l) => {
                let _ = writeln!(out, "{l}");
                lines += 1;
            }
            // Idle: flush, so a long run (FX-14) stopped by the SCM loses at most one burst.
            Err(_) => {
                let _ = out.flush();
            }
        }
    }
    let _ = trace.stop();
    while let Ok(l) = rx.try_recv() {
        let _ = writeln!(out, "{l}");
        lines += 1;
    }
    let _ = out.flush();
    Ok(format!(
        "lines={lines} dropped_full={}",
        dropped.load(Ordering::Relaxed)
    ))
}
