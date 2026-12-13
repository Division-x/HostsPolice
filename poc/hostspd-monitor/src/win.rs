//! Windows side: ETW consumer, session attribution, classifier thread, tray icon.
use crate::classify::{self, Class, Classifier, Detection, Hosts, Input, Lookup};
use ferrisetw::parser::{Parser, Pointer};
use ferrisetw::provider::{Provider, TraceFlags};
use ferrisetw::trace::LoggingMode;
use ferrisetw::trace::{TraceProperties, UserTrace, stop_trace_by_name};
use ferrisetw::{EventRecord, SchemaLocator};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Security::{
    GetLengthSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_MANAGER_CONNECT,
    SC_STATUS_PROCESS_INFO, SERVICE_QUERY_STATUS, SERVICE_STATUS_PROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SESSION: &str = "hostspd-poc";
const DNS_CLIENT: &str = "1c95126e-7eea-49a9-a3fe-a378b03ddb4d";
const HOSTS: &str = r"C:\Windows\System32\drivers\etc\hosts";
const QUEUE: usize = 4096;
const HISTORY: usize = 100; // F-20
const WM_TRAY: u32 = WM_APP + 1;
const ID_HISTORY: usize = 1;
const ID_PAUSE: usize = 2;
const ID_EXIT: usize = 3;

pub enum Note {
    Detection(Detection, String),
    HostsChanged,
}

#[derive(Default)]
struct Counters {
    seen: AtomicU64,
    dropped_full: AtomicU64,
    dropped_attribution: AtomicU64,
    dropped_notes: AtomicU64,
    by_emitter: AtomicU64,
    dropped_foreign: AtomicU64,
}

/// Who we report for: our own Windows session **and** our own token user (invariant 3).
#[derive(Clone, PartialEq, Eq)]
struct Owner {
    session: u32,
    sid: Vec<u8>,
}

impl Owner {
    fn of(pid: u32) -> Option<Owner> {
        Some(Owner {
            session: session_of(pid)?,
            sid: user_sid(pid)?,
        })
    }
}

pub fn fatal(msg: &str, console: bool) {
    eprintln!("hostspd PoC: {msg}");
    if console {
        return; // no dialog: a headless run must never block on a message box
    }
    let text = wide(&format!("{msg}\n\nRun as administrator (ETW needs it)."));
    let title = wide("hostspd PoC");
    // SAFETY: both pointers are NUL-terminated UTF-16 buffers alive for the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

/// `console`: print instead of tray. `for_secs`: console mode exits cleanly after that long.
pub fn run(console: bool, for_secs: Option<u64>) -> Result<String, String> {
    let (tx, rx) = sync_channel::<Input>(QUEUE);
    let counters = Arc::new(Counters::default());
    let trace = start_trace(tx, Arc::clone(&counters))?;
    let (ntx, nrx) = sync_channel::<Note>(QUEUE);
    let wc = Arc::clone(&counters);
    std::thread::spawn(move || worker(rx, ntx, wc));
    let result = if console {
        console_loop(nrx, for_secs)
    } else {
        tray_loop(nrx)
    };
    let _ = trace.stop();
    let counters = format!(
        "events_seen={} (identity from 3006: {}) dropped: queue_full={} unattributed={} ui_full={} not_from_dnscache={}",
        counters.seen.load(Ordering::Relaxed),
        counters.by_emitter.load(Ordering::Relaxed),
        counters.dropped_full.load(Ordering::Relaxed),
        counters.dropped_attribution.load(Ordering::Relaxed),
        counters.dropped_notes.load(Ordering::Relaxed),
        counters.dropped_foreign.load(Ordering::Relaxed)
    );
    result.map(|()| counters)
}

fn session_of(pid: u32) -> Option<u32> {
    let mut s = 0u32;
    // SAFETY: `s` is a valid out pointer for the duration of the call.
    (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
}

/// Token user SID of `pid`, as bytes. `None` if the process or its token cannot be opened.
fn user_sid(pid: u32) -> Option<Vec<u8>> {
    // SAFETY: plain call; a null handle is checked.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut tok = std::ptr::null_mut();
    // SAFETY: `h` is a live process handle; `tok` is a valid out pointer.
    let ok = unsafe { OpenProcessToken(h, TOKEN_QUERY, &mut tok) };
    // SAFETY: `h` came from OpenProcess and is closed exactly once.
    unsafe { CloseHandle(h) };
    if ok == 0 {
        return None;
    }
    let mut buf = [0u64; 32]; // 256 bytes, 8-aligned: enough for TOKEN_USER + any SID.
    let mut len = 0u32;
    // SAFETY: `buf` is writable for its full size, which is what we pass; `tok` is live.
    let ok = unsafe {
        GetTokenInformation(
            tok,
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as u32,
            &mut len,
        )
    };
    // SAFETY: `tok` came from OpenProcessToken and is closed exactly once.
    unsafe { CloseHandle(tok) };
    if ok == 0 {
        return None;
    }
    // SAFETY: on success the buffer starts with a TOKEN_USER whose Sid points inside `buf`
    // (still alive); GetLengthSid reads a valid SID and the slice stays within it.
    unsafe {
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        let n = GetLengthSid(tu.User.Sid) as usize;
        Some(std::slice::from_raw_parts(tu.User.Sid as *const u8, n).to_vec())
    }
}

/// PID of the Dnscache service process, from the SCM (a trusted source, not an event).
fn dnscache_pid() -> Option<u32> {
    let name = wide("Dnscache");
    // SAFETY: null machine/database = local SCM; handles are closed below; `st` is a live,
    // correctly sized SERVICE_STATUS_PROCESS for SC_STATUS_PROCESS_INFO.
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return None;
        }
        let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        let mut st: SERVICE_STATUS_PROCESS = std::mem::zeroed();
        let mut needed = 0u32;
        let ok = !svc.is_null()
            && QueryServiceStatusEx(
                svc,
                SC_STATUS_PROCESS_INFO,
                (&mut st as *mut SERVICE_STATUS_PROCESS).cast(),
                size_of::<SERVICE_STATUS_PROCESS>() as u32,
                &mut needed,
            ) != 0;
        if !svc.is_null() {
            CloseServiceHandle(svc);
        }
        CloseServiceHandle(scm);
        (ok && st.dwProcessId != 0).then_some(st.dwProcessId)
    }
}

fn start_trace(tx: SyncSender<Input>, counters: Arc<Counters>) -> Result<UserTrace, String> {
    // SAFETY: no preconditions.
    let own_session =
        Owner::of(unsafe { GetCurrentProcessId() }).ok_or("cannot read own session/user")?;
    // ponytail: resolved once; if Dnscache restarts, every event is rejected (fails closed) until
    // the PoC restarts. The product re-resolves it (FX-14, WIN-01).
    let resolver = dnscache_pid().ok_or("cannot find the Dnscache service process")?;
    let build = || {
        UserTrace::new()
            .named(SESSION.into())
            .set_trace_properties(low_latency())
            .enable(provider(
                tx.clone(),
                Arc::clone(&counters),
                own_session.clone(),
                resolver,
            ))
            .start_and_process()
    };
    match build() {
        Ok(t) => Ok(t),
        Err(_) => {
            // ponytail: a leftover session from a crashed run blocks the name; stop it once.
            let _ = stop_trace_by_name(SESSION);
            build().map_err(|e| format!("cannot start ETW session: {e:?}"))
        }
    }
}

/// Real-time buffers flushed every 50 ms instead of 1 s. Attribution opens the requesting process
/// when the event arrives; with 1 s batches, processes that exit right after resolving were
/// gone (FX-06) and their events had to be discarded.
/// ponytail: shrinks the race, does not close it; a Kernel-Process start subscription would.
fn low_latency() -> TraceProperties {
    const EVENT_TRACE_USE_MS_FLUSH_TIMER: u32 = 0x10;
    let mut p = TraceProperties::default();
    // SAFETY: 0x10 is a documented EVENT_TRACE_PROPERTIES.LogFileMode flag that ferrisetw's
    // bitflags type does not list; the value is passed through unchanged to StartTraceW.
    p.log_file_mode = unsafe {
        LoggingMode::from_bits_unchecked(p.log_file_mode.bits() | EVENT_TRACE_USE_MS_FLUSH_TIMER)
    };
    // ferrisetw writes `as_secs()` into FlushTimer; with the MS flag Windows reads it as ms.
    p.flush_timer = Duration::from_secs(50);
    p
}

/// Layout of `EVENT_HEADER_EXTENDED_DATA_ITEM` (evntcons.h).
#[repr(C)]
struct ExtItem {
    _reserved1: u16,
    ext_type: u16,
    _linkage: u16,
    data_size: u16,
    data_ptr: u64,
}
const EXT_SID: u16 = 2;
const EXT_TS_ID: u16 = 3;

/// Requester identity captured *when the event was logged*: events 3006 are written by the
/// client process itself, so their extended SID / TS_ID items are the requester's user and
/// session. No process lookup, hence no race with process exit (FX-06/FX-09).
fn emitter_owner(record: &EventRecord) -> Option<Owner> {
    let (mut sid, mut session) = (None, None);
    for item in record.extended_data() {
        // SAFETY: EventHeaderExtendedDataItem is #[repr(transparent)] over
        // EVENT_HEADER_EXTENDED_DATA_ITEM, whose C layout `ExtItem` mirrors.
        let raw = unsafe { &*(item as *const _ as *const ExtItem) };
        if raw.data_ptr == 0 {
            continue;
        }
        // SAFETY: ETW guarantees `data_ptr` points to `data_size` readable bytes for the
        // duration of the callback; we copy them out immediately.
        let bytes = unsafe {
            std::slice::from_raw_parts(raw.data_ptr as *const u8, raw.data_size as usize)
        };
        match raw.ext_type {
            EXT_SID => sid = Some(bytes.to_vec()),
            EXT_TS_ID if bytes.len() >= 4 => {
                session = Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
            _ => {}
        }
    }
    Some(Owner {
        session: session?,
        sid: sid?,
    })
}

fn provider(tx: SyncSender<Input>, counters: Arc<Counters>, own: Owner, resolver: u32) -> Provider {
    // pid -> identity seen in the requester's own 3006 event. A new 3006 from a reused PID
    // overwrites the entry before that process's 3016/3018 arrive (events are in order).
    // ponytail: cleared wholesale at 4096 entries; an LRU if that ever matters.
    let mut seen_owner: HashMap<u32, Owner> = HashMap::new();
    let callback = move |record: &EventRecord, locator: &SchemaLocator| {
        let id = record.event_id();
        if id == 3006 {
            if let Some(o) = emitter_owner(record) {
                if seen_owner.len() >= 4096 {
                    seen_owner.clear();
                }
                seen_owner.insert(record.process_id(), o);
            }
            return;
        }
        if !(3018..=3020).contains(&id) || record.version() < 2 {
            return; // v0/v1 lack QueryBlob (and v0 ClientPID): cannot bind or attribute.
        }
        // Provenance (ADR-0016, FX-15): any process can register the DNS-Client GUID and write
        // these events. Only the Dnscache service writes the real ones; the header PID is set by
        // the system, not by the writer.
        if record.process_id() != resolver {
            counters.dropped_foreign.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let Ok(schema) = locator.event_schema(record) else {
            return;
        };
        let p = Parser::create(record, &schema);
        let (Ok(pid), Ok(blob)) = (
            p.try_parse::<u32>("ClientPID"),
            p.try_parse::<Pointer>("QueryBlob"),
        ) else {
            return;
        };
        counters.seen.fetch_add(1, Ordering::Relaxed);
        // Invariant 3: discard before any queue unless the requester is in our session AND runs
        // as our user. Identity from the requester's own 3006 (logged in its context); if none was
        // seen, look the live process up; if that fails too => discard (degrade, never guess).
        let owner = match seen_owner.get(&pid) {
            Some(o) => {
                counters.by_emitter.fetch_add(1, Ordering::Relaxed);
                Some(o.clone())
            }
            None => Owner::of(pid),
        };
        if owner.as_ref() != Some(&own) {
            counters.dropped_attribution.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let blob = *blob as u64;
        let input = if id == 3018 {
            Input::CacheLookup(Lookup {
                blob,
                pid,
                name: p
                    .try_parse::<String>("QueryName")
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
                qtype: p.try_parse::<u32>("QueryType").unwrap_or_default(),
                options: p.try_parse::<u64>("QueryOptions").unwrap_or_default(),
                status: p.try_parse::<u32>("Status").unwrap_or(u32::MAX),
                addrs: classify::parse_results(
                    &p.try_parse::<String>("QueryResults").unwrap_or_default(),
                ),
            })
        } else {
            Input::Wire { blob }
        };
        // Never block the ETW thread: a full queue drops with a counter.
        if let Err(TrySendError::Full(_)) = tx.try_send(input) {
            counters.dropped_full.fetch_add(1, Ordering::Relaxed);
        }
    };
    Provider::by_guid(DNS_CLIENT)
        .any(0x8000_0000_0000_0000)
        .trace_flags(
            TraceFlags::EVENT_ENABLE_PROPERTY_SID | TraceFlags::EVENT_ENABLE_PROPERTY_TS_ID,
        )
        .level(4)
        .add_callback(callback)
        .build()
}

fn read_hosts() -> (Hosts, Option<SystemTime>) {
    let mtime = std::fs::metadata(HOSTS).and_then(|m| m.modified()).ok();
    let text = std::fs::read(HOSTS)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    (classify::parse_hosts(&text), mtime)
}

fn worker(rx: Receiver<Input>, tx: SyncSender<Note>, counters: Arc<Counters>) {
    let start = Instant::now();
    let mut c = Classifier::default();
    let (mut hosts, mut mtime) = read_hosts();
    let mut last_check = Instant::now();
    // ponytail: pid -> image name, cleared at 1024 entries (FX-08: an OpenProcess per detection was a hot spot).
    let mut names: HashMap<u32, String> = HashMap::new();
    loop {
        let now = start.elapsed().as_millis() as u64;
        let mut out = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(input) => c.feed(input, now),
            Err(RecvTimeoutError::Timeout) => Vec::new(),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        out.extend(c.tick(now, &hosts));
        for d in out {
            if names.len() >= 1024 {
                names.clear();
            }
            let exe = names
                .entry(d.pid)
                .or_insert_with(|| image_name(d.pid))
                .clone();
            if tx.try_send(Note::Detection(d, exe)).is_err() {
                counters.dropped_notes.fetch_add(1, Ordering::Relaxed); // UI saturated: drop (bounded)
            }
        }
        if last_check.elapsed() >= Duration::from_secs(1) {
            last_check = Instant::now();
            let (h, m) = read_hosts();
            if m != mtime {
                hosts = h;
                mtime = m;
                let _ = tx.try_send(Note::HostsChanged); // F-02
            }
        }
    }
}

fn image_name(pid: u32) -> String {
    // SAFETY: plain call; a null handle is checked below.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return format!("pid {pid}");
    }
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    // SAFETY: `buf`/`len` describe a valid writable buffer; `h` is a live handle closed below.
    let ok =
        unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) };
    // SAFETY: `h` was returned by OpenProcess and is closed exactly once.
    unsafe { CloseHandle(h) };
    if ok == 0 {
        return format!("pid {pid}");
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let exe = path.rsplit('\\').next().unwrap_or_default().to_owned();
    format!("{exe} (pid {pid})")
}

fn describe(d: &Detection, exe: &str) -> String {
    let addrs: Vec<String> = d.addrs.iter().map(ToString::to_string).collect();
    format!(
        "{} -> {} | {} | {}",
        d.name,
        addrs.join(", "),
        d.class.label(),
        exe
    )
}

fn console_loop(rx: Receiver<Note>, for_secs: Option<u64>) -> Result<(), String> {
    use std::io::Write;
    let mut out = std::io::stdout();
    let deadline = for_secs.map(|s| Instant::now() + Duration::from_secs(s));
    loop {
        let wait = deadline.map_or(Duration::from_secs(3600), |d| {
            d.saturating_duration_since(Instant::now())
        });
        if wait.is_zero() {
            return Ok(());
        }
        let note = match rx.recv_timeout(wait) {
            Ok(n) => n,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        let line = match note {
            Note::Detection(d, exe) => describe(&d, &exe),
            Note::HostsChanged => "hosts file modified".into(),
        };
        let _ = writeln!(out, "{} {line}", unix_ms());
        let _ = out.flush();
    }
}

fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- tray -----------------------

struct Ui {
    rx: Receiver<Note>,
    /// Aggregated per hostname (F-13): count, last line.
    counts: HashMap<String, u64>,
    history: VecDeque<String>,
    paused: bool,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill(dst: &mut [u16], s: &str) {
    let n = dst.len().saturating_sub(1);
    for (d, c) in dst
        .iter_mut()
        .zip(s.encode_utf16().take(n).chain(std::iter::repeat(0)))
    {
        *d = c;
    }
}

fn nid(hwnd: HWND) -> NOTIFYICONDATAW {
    // SAFETY: NOTIFYICONDATAW is a plain C struct for which all-zero is a valid value.
    let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n
}

fn balloon(hwnd: HWND, title: &str, text: &str) {
    let mut n = nid(hwnd);
    n.uFlags = NIF_INFO;
    n.dwInfoFlags = NIIF_WARNING;
    fill(&mut n.szInfoTitle, title);
    fill(&mut n.szInfo, text);
    // SAFETY: `n` is fully initialised and refers to our own icon.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &n) };
}

fn tray_loop(rx: Receiver<Note>) -> Result<(), String> {
    UI.with(|u| {
        *u.borrow_mut() = Some(Ui {
            rx,
            counts: HashMap::new(),
            history: VecDeque::new(),
            paused: false,
        })
    });
    let class = wide("hostspd-poc-tray");
    // SAFETY: Win32 window setup on this thread; all strings outlive the calls and the window
    // procedure is a valid `extern "system"` function.
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        if RegisterClassW(&wc) == 0 {
            return Err("RegisterClassW failed".into());
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err("CreateWindowExW failed".into());
        }
        let mut n = nid(hwnd);
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = WM_TRAY;
        n.hIcon = LoadIconW(std::ptr::null_mut(), IDI_WARNING);
        fill(&mut n.szTip, "hostspd PoC: watching hosts resolutions");
        if Shell_NotifyIconW(NIM_ADD, &n) == 0 {
            return Err("Shell_NotifyIconW failed".into());
        }
        SetTimer(hwnd, 1, 200, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn drain(hwnd: HWND) {
    let mut popups = Vec::new();
    UI.with(|u| {
        let mut u = u.borrow_mut();
        let Some(ui) = u.as_mut() else { return };
        while let Ok(note) = ui.rx.try_recv() {
            let (title, text) = match note {
                Note::Detection(d, exe) => {
                    let count = ui.counts.entry(d.name.clone()).or_default();
                    *count += 1;
                    let title = match d.class {
                        Class::ConfirmedBypassCache | Class::ConfirmedCompanion => {
                            "Resolved from hosts (Confirmed)"
                        }
                        Class::Inferred => "Probably from hosts (Inferred)",
                    };
                    (title, format!("{} (x{count})", describe(&d, &exe)))
                }
                Note::HostsChanged => ("hosts file modified", HOSTS.to_owned()),
            };
            let stamp = unix_ms() / 1000 % 86_400;
            ui.history.push_front(format!(
                "{:02}:{:02}:{:02} UTC  {title}: {text}",
                stamp / 3600,
                stamp / 60 % 60,
                stamp % 60
            ));
            ui.history.truncate(HISTORY);
            if !ui.paused {
                popups.push((title, text));
            }
        }
    });
    // ponytail: one balloon per drain (F-12 "one popup at a time"); Windows queues/merges the rest.
    if let Some((title, text)) = popups.pop() {
        balloon(hwnd, title, &text);
    }
}

fn menu(hwnd: HWND) {
    let paused = UI.with(|u| u.borrow().as_ref().is_some_and(|ui| ui.paused));
    let (h, p, e) = (
        wide("Recent detections..."),
        wide("Pause notifications"),
        wide("Exit"),
    );
    // SAFETY: menu handle is created and destroyed here; strings outlive the calls.
    unsafe {
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, ID_HISTORY, h.as_ptr());
        AppendMenuW(
            m,
            MF_STRING | if paused { MF_CHECKED } else { MF_UNCHECKED },
            ID_PAUSE,
            p.as_ptr(),
        );
        AppendMenuW(m, MF_STRING, ID_EXIT, e.as_ptr());
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(m, TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, std::ptr::null());
        DestroyMenu(m);
    }
}

fn show_history(hwnd: HWND) {
    let text = UI.with(|u| {
        u.borrow()
            .as_ref()
            .map(|ui| {
                ui.history
                    .iter()
                    .take(25)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    });
    let text = wide(if text.is_empty() {
        "No detections yet."
    } else {
        &text
    });
    let title = wide("hostspd PoC: recent detections (memory only)");
    // SAFETY: NUL-terminated buffers alive for the call.
    unsafe {
        MessageBoxW(
            hwnd,
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        )
    };
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => drain(hwnd),
        WM_TRAY if matches!(lp as u32, WM_RBUTTONUP | WM_CONTEXTMENU) => menu(hwnd),
        WM_TRAY if lp as u32 == WM_LBUTTONDBLCLK => show_history(hwnd),
        WM_COMMAND => match wp & 0xffff {
            ID_HISTORY => show_history(hwnd),
            ID_PAUSE => UI.with(|u| {
                if let Some(ui) = u.borrow_mut().as_mut() {
                    ui.paused = !ui.paused;
                }
            }),
            ID_EXIT => {
                // SAFETY: removes our own icon, then destroys our own window.
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &nid(hwnd));
                    DestroyWindow(hwnd);
                }
            }
            _ => {}
        },
        // SAFETY: plain call.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: default processing for every other message.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}
