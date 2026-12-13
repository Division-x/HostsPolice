//! EXPERIMENTAL (DEP-01): can the consumer see real-time ETW event loss through each binding?
//!
//! `--loss-probe <raw|ferris|ferris-lost> <secs> <spin_us>` runs a real-time session on
//! DNS-Client with deliberately tiny buffers (4 KB × 2) and a callback that spins `spin_us` per
//! DNS-Client event, so a load generator makes the session drop events. It prints one JSON line:
//! - what the callback saw: DNS-Client events, `RT_LostEvent` records (provider `6a399ae0…`),
//!   other records;
//! - the kernel's own counters for the session (`ControlTraceW` QUERY by name): `EventsLost`,
//!   `RealTimeBuffersLost`, `BuffersWritten`. This is the ground truth for loss.
//!
//! Modes:
//! - `raw`: own bindings on `windows-sys`. `EventRecordCallback` receives every record of the
//!   session.
//! - `ferris`: `ferrisetw` 1.2.0 with the DNS-Client provider.
//! - `ferris-lost`: `ferrisetw` with the lost-event GUID also enabled as a provider.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, ENABLE_TRACE_PARAMETERS,
    ENABLE_TRACE_PARAMETERS_VERSION_2, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
    EVENT_ENABLE_PROPERTY_SID, EVENT_ENABLE_PROPERTY_TS_ID, EVENT_RECORD, EVENT_TRACE_CONTROL,
    EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW,
    EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW,
    PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE,
    ProcessTrace, StartTraceW, WNODE_FLAG_TRACED_GUID,
};
use windows_sys::core::GUID;

const SESSION: &str = "hostspd-dep01";
const DNS_CLIENT: GUID = GUID::from_u128(0x1c95126e_7eea_49a9_a3fe_a378b03ddb4d);
const LOST_EVENT: GUID = GUID::from_u128(0x6a399ae0_4bc6_4de9_870b_3657f8947e7e);
const KEYWORD: u64 = 0x8000_0000_0000_0000; // ADR-0005 enable configuration
const BUFFER_KB: u32 = 4;
const BUFFERS: u32 = 2;

static DNS: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);
static OTHER: AtomicU64 = AtomicU64::new(0);
static SPIN_US: AtomicU64 = AtomicU64::new(0);

fn same(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

/// Counts one record; spins on DNS-Client events to make the consumer slow.
fn on_record(provider: &GUID) {
    if same(provider, &DNS_CLIENT) {
        DNS.fetch_add(1, Relaxed);
        let until = Instant::now() + Duration::from_micros(SPIN_US.load(Relaxed));
        while Instant::now() < until {
            std::hint::spin_loop();
        }
    } else if same(provider, &LOST_EVENT) {
        LOST.fetch_add(1, Relaxed);
    } else {
        OTHER.fetch_add(1, Relaxed);
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `EVENT_TRACE_PROPERTIES` followed by room for the session name, 8-byte aligned.
struct Props(Vec<u64>);

impl Props {
    fn new(real_time_session: bool) -> Self {
        let head = size_of::<EVENT_TRACE_PROPERTIES>();
        let total = head + 2 * 1024;
        let mut buf = vec![0u64; total.div_ceil(8)];
        // SAFETY: `buf` is zeroed, 8-byte aligned and at least `head` bytes long, so it holds one
        // EVENT_TRACE_PROPERTIES (plain C data, all-zero is valid) followed by the name area.
        let p = unsafe { &mut *(buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES) };
        p.Wnode.BufferSize = total as u32;
        p.LoggerNameOffset = head as u32;
        if real_time_session {
            p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            p.Wnode.ClientContext = 1; // QPC timestamps
            p.BufferSize = BUFFER_KB;
            p.MinimumBuffers = BUFFERS;
            p.MaximumBuffers = BUFFERS;
            p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            p.FlushTimer = 1;
        }
        Self(buf)
    }
    fn ptr(&mut self) -> *mut EVENT_TRACE_PROPERTIES {
        self.0.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES
    }
    fn get(&self) -> &EVENT_TRACE_PROPERTIES {
        // SAFETY: built by `new`, which placed an EVENT_TRACE_PROPERTIES at the start.
        unsafe { &*(self.0.as_ptr() as *const EVENT_TRACE_PROPERTIES) }
    }
}

/// `ControlTraceW` on the session, addressed by name.
fn control(code: EVENT_TRACE_CONTROL) -> Result<Props, u32> {
    let mut props = Props::new(false);
    let name = wide(SESSION);
    // SAFETY: `props` is a valid, writable EVENT_TRACE_PROPERTIES with room for the name;
    // `name` is NUL-terminated and outlives the call.
    let rc = unsafe {
        ControlTraceW(
            CONTROLTRACE_HANDLE { Value: 0 },
            name.as_ptr(),
            props.ptr(),
            code,
        )
    };
    if rc == ERROR_SUCCESS {
        Ok(props)
    } else {
        Err(rc)
    }
}

unsafe extern "system" fn raw_callback(record: *mut EVENT_RECORD) {
    // SAFETY: ETW passes a valid EVENT_RECORD for the duration of the callback.
    if let Some(r) = unsafe { record.as_ref() } {
        on_record(&r.EventHeader.ProviderId);
    }
}

fn run_raw(secs: u64) -> Result<(), String> {
    let mut props = Props::new(true);
    let name = wide(SESSION);
    let mut handle = CONTROLTRACE_HANDLE { Value: 0 };
    // SAFETY: valid properties buffer and NUL-terminated name, both outlive the call.
    let rc = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
    if rc != ERROR_SUCCESS {
        return Err(format!("StartTraceW: {rc}"));
    }
    let params = ENABLE_TRACE_PARAMETERS {
        Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
        EnableProperty: EVENT_ENABLE_PROPERTY_SID | EVENT_ENABLE_PROPERTY_TS_ID,
        ControlFlags: 0,
        SourceId: GUID::from_u128(0),
        EnableFilterDesc: std::ptr::null_mut(),
        FilterDescCount: 0,
    };
    // SAFETY: `handle` came from StartTraceW; GUID and params are valid for the call.
    let rc = unsafe {
        EnableTraceEx2(
            handle,
            &DNS_CLIENT,
            EVENT_CONTROL_CODE_ENABLE_PROVIDER,
            4,
            KEYWORD,
            0,
            0,
            &params,
        )
    };
    if rc != ERROR_SUCCESS {
        let _ = control(EVENT_TRACE_CONTROL_STOP);
        return Err(format!("EnableTraceEx2: {rc}"));
    }
    let mut logger = wide(SESSION);
    // SAFETY: EVENT_TRACE_LOGFILEW is plain C data; all-zero is a valid starting value.
    let mut log: EVENT_TRACE_LOGFILEW = unsafe { std::mem::zeroed() };
    log.LoggerName = logger.as_mut_ptr();
    log.Anonymous1.ProcessTraceMode =
        PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
    log.Anonymous2.EventRecordCallback = Some(raw_callback);
    // SAFETY: `log` is initialised as OpenTraceW requires; `logger` outlives the call.
    let trace = unsafe { OpenTraceW(&mut log) };
    if trace.Value == u64::MAX {
        let _ = control(EVENT_TRACE_CONTROL_STOP);
        return Err("OpenTraceW failed".into());
    }
    let value = trace.Value;
    let pump = std::thread::spawn(move || {
        let h = PROCESSTRACE_HANDLE { Value: value };
        // SAFETY: `h` is an open real-time trace handle; ProcessTrace blocks until it closes.
        unsafe { ProcessTrace(&h, 1, std::ptr::null(), std::ptr::null()) }
    });
    std::thread::sleep(Duration::from_secs(secs));
    let stats = control(EVENT_TRACE_CONTROL_QUERY);
    let _ = control(EVENT_TRACE_CONTROL_STOP);
    // SAFETY: closes the handle opened above, once.
    unsafe { CloseTrace(PROCESSTRACE_HANDLE { Value: value }) };
    let _ = pump.join();
    report("raw", stats);
    Ok(())
}

fn run_ferris(secs: u64, with_lost: bool) -> Result<(), String> {
    use ferrisetw::provider::{Provider, TraceFlags};
    use ferrisetw::trace::{LoggingMode, TraceProperties, UserTrace};
    let dns = Provider::by_guid("1c95126e-7eea-49a9-a3fe-a378b03ddb4d")
        .any(KEYWORD)
        .level(4)
        .trace_flags(
            TraceFlags::EVENT_ENABLE_PROPERTY_SID | TraceFlags::EVENT_ENABLE_PROPERTY_TS_ID,
        )
        .add_callback(|r: &ferrisetw::EventRecord, _: &ferrisetw::SchemaLocator| {
            let g = r.provider_id();
            on_record(&GUID {
                data1: g.data1,
                data2: g.data2,
                data3: g.data3,
                data4: g.data4,
            });
        })
        .build();
    let mut builder = UserTrace::new()
        .named(SESSION.into())
        .set_trace_properties(TraceProperties {
            buffer_size: BUFFER_KB,
            min_buffer: BUFFERS,
            max_buffer: BUFFERS,
            flush_timer: Duration::from_secs(1),
            log_file_mode: LoggingMode::EVENT_TRACE_REAL_TIME_MODE,
        })
        .enable(dns);
    if with_lost {
        let lost = Provider::by_guid("6a399ae0-4bc6-4de9-870b-3657f8947e7e")
            .add_callback(|_: &ferrisetw::EventRecord, _: &ferrisetw::SchemaLocator| {
                LOST.fetch_add(1, Relaxed);
            })
            .build();
        builder = builder.enable(lost);
    }
    let trace = builder
        .start_and_process()
        .map_err(|e| format!("ferrisetw start: {e:?}"))?;
    std::thread::sleep(Duration::from_secs(secs));
    let stats = control(EVENT_TRACE_CONTROL_QUERY);
    let _ = trace.stop();
    report(if with_lost { "ferris-lost" } else { "ferris" }, stats);
    Ok(())
}

fn report(mode: &str, stats: Result<Props, u32>) {
    let (lost, rt_lost, written, err) = match &stats {
        Ok(p) => {
            let p = p.get();
            (p.EventsLost, p.RealTimeBuffersLost, p.BuffersWritten, 0)
        }
        Err(e) => (0, 0, 0, *e),
    };
    println!(
        "{{\"mode\":\"{mode}\",\"spin_us\":{},\"callback_dns\":{},\"callback_lost_event\":{},\"callback_other\":{},\"kernel_events_lost\":{lost},\"kernel_rt_buffers_lost\":{rt_lost},\"kernel_buffers_written\":{written},\"query_error\":{err}}}",
        SPIN_US.load(Relaxed),
        DNS.load(Relaxed),
        LOST.load(Relaxed),
        OTHER.load(Relaxed),
    );
}

/// Entry point for `--loss-probe <mode> <secs> <spin_us>`.
pub fn run(mode: &str, secs: u64, spin_us: u64) -> Result<(), String> {
    SPIN_US.store(spin_us, Relaxed);
    let _ = control(EVENT_TRACE_CONTROL_STOP); // leftover from a crashed run
    match mode {
        "raw" => run_raw(secs),
        "ferris" => run_ferris(secs, false),
        "ferris-lost" => run_ferris(secs, true),
        other => Err(format!("unknown mode {other}")),
    }
}
