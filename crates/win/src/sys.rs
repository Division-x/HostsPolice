//! The Windows side, and the only module of the workspace's product code with `unsafe`
//! (ADR-0011, ADR-0018): the real-time session, TDH schemas, extended data, the Dnscache PID and
//! the build number. Every `unsafe` block states the invariant it relies on.
use crate::decode::{
    self, Counters, Decoded, Degraded, Extended, Field, Header, LossTracker, Rejected, Schema,
};
use hostspd_core::{Build, Event};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows_sys::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, ENABLE_TRACE_PARAMETERS,
    ENABLE_TRACE_PARAMETERS_VERSION_2, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
    EVENT_ENABLE_PROPERTY_PROCESS_START_KEY, EVENT_ENABLE_PROPERTY_SID,
    EVENT_ENABLE_PROPERTY_TS_ID, EVENT_HEADER_FLAG_32_BIT_HEADER, EVENT_PROPERTY_INFO,
    EVENT_RECORD, EVENT_TRACE_CONTROL, EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_CONTROL_STOP,
    EVENT_TRACE_LOGFILEW, EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING, EVENT_TRACE_PROPERTIES,
    EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD,
    PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE, ProcessTrace, PropertyStruct, StartTraceW,
    TRACE_EVENT_INFO, TdhGetEventInformation, WNODE_FLAG_TRACED_GUID,
};
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_QUERY_STATUS, SERVICE_STATUS_PROCESS,
};
use windows_sys::core::GUID;

/// `EVENT_TRACE_USE_MS_FLUSH_TIMER` (`evntrace.h`; not in `windows-sys` 0.59): `FlushTimer` is
/// in milliseconds. A 50 ms flush keeps detection-to-report latency inside OD-08 (FX-11).
const USE_MS_FLUSH_TIMER: u32 = 0x10;
/// How often [`Session::next`] reads the loss counters and the Dnscache PID. Dnscache gets a
/// new PID within 1 s of a restart (FX-14).
const CHECK_EVERY: Duration = Duration::from_millis(250);
const INVALID_PROCESSTRACE_HANDLE: u64 = u64::MAX;

/// Session settings. The defaults are the product's.
#[derive(Debug, Clone)]
pub struct Config {
    /// Must start with `hostspd-`: only such sessions are ours to stop (lab protocol §5).
    pub name: String,
    pub buffer_kb: u32,
    pub min_buffers: u32,
    pub max_buffers: u32,
    pub flush_ms: u32,
    /// Capacity of the callback-to-consumer queue.
    pub queue: usize,
    /// Lab tests only: the callback spins this long per DNS-Client event, to force real ETW
    /// loss (DEP-01). Zero in the product.
    pub callback_spin: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            name: "hostspd-detector".into(),
            buffer_kb: 64,
            min_buffers: 4,
            max_buffers: 64,
            flush_ms: 50,
            queue: 4096,
            callback_spin: Duration::ZERO,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The session name does not start with `hostspd-` or is too long.
    Name,
    /// A Win32 call failed; the code is kept (AGENTS.md).
    Win32 { call: &'static str, code: u32 },
    /// The pump thread could not be started.
    Thread,
    /// The pipe's owner is not the expected service: refused before anything was sent.
    NotService,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Name => write!(f, "session name must start with hostspd- (max 200 chars)"),
            Error::Win32 { call, code } => write!(f, "{call} failed: Win32 error {code}"),
            Error::Thread => write!(f, "cannot start the ETW pump thread"),
            Error::NotService => write!(f, "the pipe's owner is not the detector service"),
        }
    }
}

impl std::error::Error for Error {}

/// What [`Session::next`] hands to the detector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Event(Event),
    /// The Dnscache service PID from the SCM, at start and whenever it changes (ADR-0016 rule 5).
    /// `None` while the service is not running: every lookup must then be rejected.
    Resolver(Option<u32>),
}

#[derive(Debug, Default)]
struct Stats {
    records: AtomicU64,
    queued: AtomicU64,
    queue_full: AtomicU64,
    not_network_service: AtomicU64,
    no_start_key: AtomicU64,
    unknown_version: AtomicU64,
    undecodable: AtomicU64,
    lost_records: AtomicU64,
    kernel_loss: AtomicU64,
}

/// State the ETW callback reaches through `EVENT_RECORD.UserContext`.
#[derive(Debug)]
struct Shared {
    tx: SyncSender<Event>,
    /// Set when the queue was full; the consumer turns it into one `Event::Lost`.
    overflow: AtomicBool,
    spin: Duration,
    stats: Stats,
    /// TDH schema per `(event id, version)`. `None`: TDH could not describe it.
    schemas: Mutex<HashMap<(u16, u8), Option<Schema>>>,
}

/// A running real-time session on DNS-Client. Stopping and closing happen in `Drop`.
#[derive(Debug)]
pub struct Session {
    name: Vec<u16>,
    control: u64,
    trace: u64,
    pump: Option<JoinHandle<u32>>,
    /// Kept alive until the pump thread has returned: the callback points into it.
    shared: Arc<Shared>,
    rx: Receiver<Event>,
    loss: LossTracker,
    resolver: Option<u32>,
    next_check: Instant,
    pending: VecDeque<Input>,
}

impl Session {
    /// Starts the session, enables DNS-Client with SID, TS_ID and Process Start Key (ADR-0005,
    /// ADR-0006, FX-13) and starts consuming. A leftover session with the same name, from a
    /// crashed run of ours, is stopped first.
    pub fn start(cfg: &Config) -> Result<Self, Error> {
        if !cfg.name.starts_with("hostspd-") || cfg.name.len() > 200 {
            return Err(Error::Name);
        }
        let name = wide(&cfg.name);
        let _ = control(&name, 0, EVENT_TRACE_CONTROL_STOP);

        let mut props = Props::new();
        {
            let p = props.get_mut();
            p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            p.Wnode.ClientContext = 1; // QPC timestamps
            p.BufferSize = cfg.buffer_kb;
            p.MinimumBuffers = cfg.min_buffers;
            p.MaximumBuffers = cfg.max_buffers.max(cfg.min_buffers);
            p.FlushTimer = cfg.flush_ms;
            // One buffer set for all CPUs, as in every lab measurement (POC-01, FX-02..FX-15):
            // events arrive in logging order, so a 3006 precedes its 3018 (ADR-0006), and each
            // flush delivers them. Per-CPU buffering doubled the latency in the WIN-01 run.
            // Trade-off: one buffer set saturates sooner under a flood than per-CPU sets. Any
            // process can flood DNS-Client anyway (FX-15), and loss is never silent: it becomes
            // `Event::Lost` and degrades (ADR-0004). Surfacing it to the user is SVC-01's.
            p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE
                | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING
                | USE_MS_FLUSH_TIMER;
        }
        let mut handle = CONTROLTRACE_HANDLE { Value: 0 };
        // SAFETY: `props` is a writable EVENT_TRACE_PROPERTIES with room for the name after it
        // (LoggerNameOffset); `name` is NUL-terminated; both outlive the call.
        let rc = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
        if rc != ERROR_SUCCESS {
            return Err(Error::Win32 {
                call: "StartTraceW",
                code: rc,
            });
        }
        let params = ENABLE_TRACE_PARAMETERS {
            Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
            EnableProperty: EVENT_ENABLE_PROPERTY_SID
                | EVENT_ENABLE_PROPERTY_TS_ID
                | EVENT_ENABLE_PROPERTY_PROCESS_START_KEY,
            ControlFlags: 0,
            SourceId: GUID::from_u128(0),
            EnableFilterDesc: std::ptr::null_mut(),
            FilterDescCount: 0,
        };
        let provider = GUID::from_u128(decode::DNS_CLIENT);
        // SAFETY: `handle` came from StartTraceW above; `provider` and `params` are valid for the
        // call.
        let rc = unsafe {
            EnableTraceEx2(
                handle,
                &provider,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                decode::LEVEL,
                decode::KEYWORD,
                0,
                0,
                &params,
            )
        };
        if rc != ERROR_SUCCESS {
            let _ = control(&name, handle.Value, EVENT_TRACE_CONTROL_STOP);
            return Err(Error::Win32 {
                call: "EnableTraceEx2",
                code: rc,
            });
        }

        let (tx, rx) = sync_channel(cfg.queue.max(1));
        let shared = Arc::new(Shared {
            tx,
            overflow: AtomicBool::new(false),
            spin: cfg.callback_spin,
            stats: Stats::default(),
            schemas: Mutex::new(HashMap::new()),
        });
        let mut logger = name.clone();
        // SAFETY: EVENT_TRACE_LOGFILEW is plain C data; all-zero is a valid starting value.
        let mut log: EVENT_TRACE_LOGFILEW = unsafe { std::mem::zeroed() };
        log.LoggerName = logger.as_mut_ptr();
        log.Anonymous1.ProcessTraceMode =
            PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(on_event);
        log.Context = Arc::as_ptr(&shared).cast_mut().cast();
        // SAFETY: `log` is initialised as OpenTraceW requires and `logger` outlives the call.
        // `Context` points at `shared`, which the Session keeps until ProcessTrace has returned.
        let trace = unsafe { OpenTraceW(&mut log) }.Value;
        if trace == INVALID_PROCESSTRACE_HANDLE {
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            let _ = control(&name, handle.Value, EVENT_TRACE_CONTROL_STOP);
            return Err(Error::Win32 {
                call: "OpenTraceW",
                code,
            });
        }
        let pump = std::thread::Builder::new()
            .name("hostspd-etw".into())
            .spawn(move || {
                let h = PROCESSTRACE_HANDLE { Value: trace };
                // SAFETY: `h` is an open real-time trace handle. ProcessTrace blocks until the
                // session stops or the handle is closed, which only `Session::drop` does.
                unsafe { ProcessTrace(&h, 1, std::ptr::null(), std::ptr::null()) }
            });
        let Ok(pump) = pump else {
            let _ = control(&name, handle.Value, EVENT_TRACE_CONTROL_STOP);
            // SAFETY: closes the handle opened above, once; no thread is using it.
            unsafe { CloseTrace(PROCESSTRACE_HANDLE { Value: trace }) };
            return Err(Error::Thread);
        };
        let resolver = dnscache_pid();
        Ok(Self {
            name,
            control: handle.Value,
            trace,
            pump: Some(pump),
            shared,
            rx,
            loss: LossTracker::default(),
            resolver,
            next_check: Instant::now() + CHECK_EVERY,
            pending: VecDeque::from([Input::Resolver(resolver)]),
        })
    }

    /// The next input, waiting at most `timeout`. `None` on timeout, or when the session has
    /// ended (the pump returned): check [`Session::is_running`].
    pub fn next(&mut self, timeout: Duration) -> Option<Input> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(input) = self.pending.pop_front() {
                return Some(input);
            }
            if self.shared.overflow.swap(false, Relaxed) {
                return Some(Input::Event(Event::Lost));
            }
            let now = Instant::now();
            if now >= self.next_check {
                self.next_check = now + CHECK_EVERY;
                self.check();
                continue;
            }
            if now >= deadline {
                return None;
            }
            match self.rx.recv_timeout(deadline.min(self.next_check) - now) {
                Ok(event) => return Some(Input::Event(event)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// False once the pump thread has returned (session stopped from outside, or failed).
    pub fn is_running(&self) -> bool {
        self.pump.as_ref().is_some_and(|p| !p.is_finished())
    }

    pub fn counters(&self) -> Counters {
        let s = &self.shared.stats;
        Counters {
            records: s.records.load(Relaxed),
            queued: s.queued.load(Relaxed),
            queue_full: s.queue_full.load(Relaxed),
            not_network_service: s.not_network_service.load(Relaxed),
            no_start_key: s.no_start_key.load(Relaxed),
            unknown_version: s.unknown_version.load(Relaxed),
            undecodable: s.undecodable.load(Relaxed),
            lost_records: s.lost_records.load(Relaxed),
            kernel_loss: s.kernel_loss.load(Relaxed),
        }
    }

    /// The session's `LogFileMode` as the kernel reports it (diagnostics and lab tests).
    pub fn log_file_mode(&self) -> Option<u32> {
        control(&self.name, self.control, EVENT_TRACE_CONTROL_QUERY)
            .ok()
            .map(|p| p.get().LogFileMode)
    }

    /// Loss counters (backstop for `RT_LostEvent`) and the Dnscache PID.
    fn check(&mut self) {
        let lost = match control(&self.name, self.control, EVENT_TRACE_CONTROL_QUERY) {
            Ok(p) => {
                let p = p.get();
                self.loss.update(p.EventsLost, p.RealTimeBuffersLost)
            }
            Err(_) => true, // cannot tell: degrade
        };
        if lost {
            self.shared.stats.kernel_loss.fetch_add(1, Relaxed);
            self.pending.push_back(Input::Event(Event::Lost));
        }
        let pid = dnscache_pid();
        if pid != self.resolver {
            self.resolver = pid;
            self.pending.push_back(Input::Resolver(pid));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = control(&self.name, self.control, EVENT_TRACE_CONTROL_STOP);
        // SAFETY: closes the handle opened in `start`, once. ProcessTrace then returns.
        unsafe { CloseTrace(PROCESSTRACE_HANDLE { Value: self.trace }) };
        if let Some(pump) = self.pump.take() {
            let _ = pump.join();
        }
        // `shared` is dropped after this, when no callback can run any more.
    }
}

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    // SAFETY: ETW passes a valid EVENT_RECORD for the duration of the callback.
    let Some(r) = (unsafe { record.as_ref() }) else {
        return;
    };
    // SAFETY: UserContext is the `Context` set in `Session::start`: a pointer to `Shared`, which
    // the Session keeps alive until ProcessTrace (the only caller of this function) returned.
    let Some(shared) = (unsafe { r.UserContext.cast::<Shared>().as_ref() }) else {
        return;
    };
    shared.handle(r);
}

impl Shared {
    fn handle(&self, r: &EVENT_RECORD) {
        self.stats.records.fetch_add(1, Relaxed);
        let d = &r.EventHeader.EventDescriptor;
        let g = &r.EventHeader.ProviderId;
        let h = Header {
            provider: guid(g),
            id: d.Id,
            version: d.Version,
            pid: r.EventHeader.ProcessId,
            pointer_size: if u32::from(r.EventHeader.Flags) & EVENT_HEADER_FLAG_32_BIT_HEADER != 0 {
                4
            } else {
                8
            },
        };
        if h.provider == decode::DNS_CLIENT && !self.spin.is_zero() {
            let until = Instant::now() + self.spin;
            while Instant::now() < until {
                std::hint::spin_loop();
            }
        }
        let decoded = if decode::wanted(&h) {
            let ext = extended(r);
            let mut schemas = self.schemas.lock().unwrap_or_else(|e| e.into_inner());
            let schema = schemas
                .entry((h.id, h.version))
                .or_insert_with(|| tdh_schema(r))
                .as_ref();
            decode::decode(&h, &ext, schema, user_data(r))
        } else {
            decode::decode(&h, &Extended::default(), None, &[])
        };
        let s = &self.stats;
        match decoded {
            Decoded::Event(e) => self.send(e),
            Decoded::Degraded(why) => {
                match why {
                    Degraded::LostRecord => &s.lost_records,
                    Degraded::UnknownVersion => &s.unknown_version,
                    Degraded::Undecodable => &s.undecodable,
                }
                .fetch_add(1, Relaxed);
                self.send(Event::Lost);
            }
            Decoded::Rejected(Rejected::NotNetworkService) => {
                s.not_network_service.fetch_add(1, Relaxed);
            }
            Decoded::Rejected(Rejected::NoStartKey) => {
                s.no_start_key.fetch_add(1, Relaxed);
            }
            Decoded::Ignored => {}
        }
    }

    /// Never blocks the ETW thread: a full queue drops, counts and flags loss.
    fn send(&self, e: Event) {
        match self.tx.try_send(e) {
            Ok(()) => {
                self.stats.queued.fetch_add(1, Relaxed);
            }
            Err(TrySendError::Full(_)) => {
                self.stats.queue_full.fetch_add(1, Relaxed);
                self.overflow.store(true, Relaxed);
            }
            Err(TrySendError::Disconnected(_)) => {}
        }
    }
}

fn guid(g: &GUID) -> u128 {
    (u128::from(g.data1) << 96)
        | (u128::from(g.data2) << 80)
        | (u128::from(g.data3) << 64)
        | u128::from(u64::from_be_bytes(g.data4))
}

/// The payload bytes, valid for the duration of the callback.
fn user_data(r: &EVENT_RECORD) -> &[u8] {
    if r.UserData.is_null() || r.UserDataLength == 0 {
        return &[];
    }
    // SAFETY: ETW guarantees UserData points to UserDataLength readable bytes while the
    // callback runs; the slice borrows `r`, which does not outlive the callback.
    unsafe { std::slice::from_raw_parts(r.UserData.cast::<u8>(), usize::from(r.UserDataLength)) }
}

fn extended(r: &EVENT_RECORD) -> Extended {
    let mut ext = Extended::default();
    if r.ExtendedData.is_null() {
        return ext;
    }
    // SAFETY: ETW guarantees ExtendedData points to ExtendedDataCount items while the callback
    // runs.
    let items =
        unsafe { std::slice::from_raw_parts(r.ExtendedData, usize::from(r.ExtendedDataCount)) };
    for item in items {
        if item.DataPtr == 0 {
            continue;
        }
        // SAFETY: each item's DataPtr points to DataSize readable bytes while the callback runs;
        // `add` copies what it keeps.
        let data = unsafe {
            std::slice::from_raw_parts(item.DataPtr as *const u8, usize::from(item.DataSize))
        };
        ext.add(item.ExtType, data);
    }
    ext
}

/// The event's top-level properties from `TdhGetEventInformation`.
fn tdh_schema(r: &EVENT_RECORD) -> Option<Schema> {
    let mut size = 0u32;
    // SAFETY: a size query: null buffer with `size` 0 as documented; `r` is a live record.
    let rc =
        unsafe { TdhGetEventInformation(r, 0, std::ptr::null(), std::ptr::null_mut(), &mut size) };
    if rc != ERROR_INSUFFICIENT_BUFFER || (size as usize) < size_of::<TRACE_EVENT_INFO>() {
        return None;
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    // SAFETY: `buf` is 8-byte aligned and at least `size` bytes long, as TDH asked for.
    let rc = unsafe {
        TdhGetEventInformation(r, 0, std::ptr::null(), buf.as_mut_ptr().cast(), &mut size)
    };
    let len = (size as usize).min(buf.len() * 8);
    if rc != ERROR_SUCCESS || len < size_of::<TRACE_EVENT_INFO>() {
        return None;
    }
    // SAFETY: the u64 buffer is viewed as its first `len` bytes, all initialised.
    let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), len) };
    // SAFETY: on success the buffer starts with a TRACE_EVENT_INFO; it is aligned (u64 buffer).
    let info = unsafe { &*buf.as_ptr().cast::<TRACE_EVENT_INFO>() };
    let count = info.TopLevelPropertyCount as usize;
    let first = std::mem::offset_of!(TRACE_EVENT_INFO, EventPropertyInfoArray);
    if first + count * size_of::<EVENT_PROPERTY_INFO>() > len {
        return None;
    }
    // SAFETY: bounds checked just above; EVENT_PROPERTY_INFO is plain C data inside `buf`.
    let props = unsafe { std::slice::from_raw_parts(info.EventPropertyInfoArray.as_ptr(), count) };
    let mut fields = Vec::with_capacity(count);
    for p in props {
        let simple = p.Flags == 0;
        let in_type = if p.Flags & PropertyStruct == 0 {
            // SAFETY: without PropertyStruct, `nonStructType` is the active union member.
            unsafe { p.Anonymous1.nonStructType.InType }
        } else {
            0
        };
        fields.push(Field {
            name: decode::utf16_at(bytes, p.NameOffset as usize)?,
            in_type,
            simple,
        });
    }
    Some(Schema(fields))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// `EVENT_TRACE_PROPERTIES` followed by room for the session name, 8-byte aligned.
struct Props(Vec<u64>);

impl Props {
    fn new() -> Self {
        let head = size_of::<EVENT_TRACE_PROPERTIES>();
        let total = head + 2 * 1024;
        let mut p = Self(vec![0u64; total.div_ceil(8)]);
        let e = p.get_mut();
        e.Wnode.BufferSize = total as u32;
        e.LoggerNameOffset = head as u32;
        p
    }
    fn ptr(&mut self) -> *mut EVENT_TRACE_PROPERTIES {
        self.0.as_mut_ptr().cast()
    }
    fn get_mut(&mut self) -> &mut EVENT_TRACE_PROPERTIES {
        // SAFETY: the buffer is zero-initialised (valid for this plain C struct), 8-byte aligned
        // and at least size_of::<EVENT_TRACE_PROPERTIES>() bytes long.
        unsafe { &mut *self.ptr() }
    }
    fn get(&self) -> &EVENT_TRACE_PROPERTIES {
        // SAFETY: as in `get_mut`.
        unsafe { &*self.0.as_ptr().cast() }
    }
}

/// `ControlTraceW` on the session, by handle, or by name when `handle` is 0.
fn control(name: &[u16], handle: u64, code: EVENT_TRACE_CONTROL) -> Result<Props, u32> {
    let mut props = Props::new();
    // SAFETY: `props` is a writable EVENT_TRACE_PROPERTIES with room for the name; `name` is
    // NUL-terminated (from `wide`) and outlives the call.
    let rc = unsafe {
        ControlTraceW(
            CONTROLTRACE_HANDLE { Value: handle },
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

/// A service-control handle closed on drop.
struct ScHandle(SC_HANDLE);

impl Drop for ScHandle {
    fn drop(&mut self) {
        // SAFETY: a non-null handle from OpenSCManagerW/OpenServiceW, closed once.
        unsafe { CloseServiceHandle(self.0) };
    }
}

/// PID of the Dnscache service process, from the SCM: never from an event (ADR-0016 rule 5).
pub fn dnscache_pid() -> Option<u32> {
    let name = wide("Dnscache");
    // SAFETY: null machine and database: the local SCM.
    let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if scm.is_null() {
        return None;
    }
    let scm = ScHandle(scm);
    // SAFETY: `scm` is open; `name` is NUL-terminated and outlives the call.
    let svc = unsafe { OpenServiceW(scm.0, name.as_ptr(), SERVICE_QUERY_STATUS) };
    if svc.is_null() {
        return None;
    }
    let svc = ScHandle(svc);
    // SAFETY: plain C struct; all-zero is valid.
    let mut st: SERVICE_STATUS_PROCESS = unsafe { std::mem::zeroed() };
    let mut needed = 0u32;
    // SAFETY: `st` is a live SERVICE_STATUS_PROCESS of the size passed, as
    // SC_STATUS_PROCESS_INFO requires.
    let ok = unsafe {
        QueryServiceStatusEx(
            svc.0,
            SC_STATUS_PROCESS_INFO,
            (&mut st as *mut SERVICE_STATUS_PROCESS).cast(),
            size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        )
    };
    (ok != 0 && st.dwProcessId != 0).then_some(st.dwProcessId)
}

/// `(CurrentBuildNumber, UBR)` from the registry.
pub fn windows_build() -> Option<(u32, u32)> {
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let mut text = [0u16; 32];
    let mut size = size_of_val(&text) as u32;
    let value = wide("CurrentBuildNumber");
    // SAFETY: `text`/`size` describe a writable buffer; key and value names are NUL-terminated.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let units = (size as usize / 2).min(text.len());
    let build: u32 = String::from_utf16(&text[..units])
        .ok()?
        .trim_end_matches('\0')
        .parse()
        .ok()?;
    let mut ubr = 0u32;
    let mut size = size_of::<u32>() as u32;
    let value = wide("UBR");
    // SAFETY: `ubr`/`size` describe a writable DWORD; names are NUL-terminated.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut ubr as *mut u32).cast(),
            &mut size,
        )
    };
    (rc == ERROR_SUCCESS).then_some((build, ubr))
}

/// The running build checked against the validated list (ADR-0014). Unknown: `Unvalidated`.
pub fn build() -> Build {
    windows_build().map_or(Build::Unvalidated, |(b, u)| decode::build_status(b, u))
}
