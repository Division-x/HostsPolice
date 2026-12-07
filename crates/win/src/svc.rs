//! The SCM side of the detector service (SVC-01): dispatcher, control handler and status.
//! With `sys`, the only product code with `unsafe` (ADR-0011); every block states its invariant.
//!
//! The handler runs on the SCM's thread and never blocks: it reports `STOP_PENDING` and sets a
//! flag for a stop, and hands other controls over a bounded queue (a full queue drops them; a
//! stop is never dropped).
use crate::control::{self, Control};
use crate::sys::Error;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    ERROR_CALL_NOT_IMPLEMENTED, ERROR_SERVICE_SPECIFIC_ERROR, GetLastError, NO_ERROR,
};
use windows_sys::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_POWEREVENT, SERVICE_ACCEPT_SESSIONCHANGE,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_RUNNING, SERVICE_START_PENDING,
    SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STATUS_HANDLE, SERVICE_STOP_PENDING,
    SERVICE_STOPPED, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus,
    StartServiceCtrlDispatcherW,
};
use windows_sys::core::PWSTR;

/// The service's name. Ignored by the SCM for an own-process service, but must be valid.
const NAME: &str = "hostspd-detector";
const QUEUE: usize = 64;

static MAIN: OnceLock<fn(&Service) -> u32> = OnceLock::new();
static CONTROLS: OnceLock<SyncSender<Control>> = OnceLock::new();
/// The status handle, as an address; 0 until registered.
static HANDLE: AtomicUsize = AtomicUsize::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// The running service, handed to the main function by [`dispatch`].
#[derive(Debug)]
pub struct Service {
    controls: Receiver<Control>,
}

impl Service {
    /// Reports `SERVICE_RUNNING` and the accepted controls: stop, shutdown, power and session
    /// events (SVC-01).
    pub fn running(&self) {
        set(
            SERVICE_RUNNING,
            SERVICE_ACCEPT_STOP
                | SERVICE_ACCEPT_SHUTDOWN
                | SERVICE_ACCEPT_POWEREVENT
                | SERVICE_ACCEPT_SESSIONCHANGE,
            0,
            0,
        );
    }

    /// True once the SCM asked the service to stop or the system is shutting down.
    pub fn stopping(&self) -> bool {
        STOP.load(SeqCst)
    }

    /// The next power or session control, waiting at most `timeout`.
    pub fn next(&self, timeout: Duration) -> Option<Control> {
        self.controls.recv_timeout(timeout).ok()
    }

    /// Controls dropped because the queue was full.
    pub fn dropped(&self) -> u64 {
        DROPPED.load(SeqCst)
    }
}

/// Connects to the SCM and runs `main` as the service; returns when it has stopped. `main`
/// returns 0, or a service-specific exit code that the SCM records (and its recovery actions
/// act on). Fails if the process was not started by the SCM.
pub fn dispatch(main: fn(&Service) -> u32) -> Result<(), Error> {
    if MAIN.set(main).is_err() {
        return Err(Error::Win32 {
            call: "dispatch (called twice)",
            code: 0,
        });
    }
    let mut name = wide(NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: null_mut(),
            lpServiceProc: None,
        },
    ];
    // SAFETY: `table` is NULL-terminated and, with `name`, outlives the call, which blocks
    // until the service has stopped.
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        return Err(Error::Win32 {
            call: "StartServiceCtrlDispatcherW",
            // SAFETY: no preconditions.
            code: unsafe { GetLastError() },
        });
    }
    Ok(())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn set(state: SERVICE_STATUS_CURRENT_STATE, accept: u32, exit: u32, wait_ms: u32) {
    let h = HANDLE.load(SeqCst);
    if h == 0 {
        return;
    }
    let st = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: accept,
        dwWin32ExitCode: if exit == 0 {
            NO_ERROR
        } else {
            ERROR_SERVICE_SPECIFIC_ERROR
        },
        dwServiceSpecificExitCode: exit,
        dwCheckPoint: 0,
        dwWaitHint: wait_ms,
    };
    // SAFETY: `h` came from RegisterServiceCtrlHandlerExW and stays valid for the process;
    // `st` lives for the call.
    unsafe { SetServiceStatus(h as SERVICE_STATUS_HANDLE, &st) };
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
    let (tx, rx) = sync_channel(QUEUE);
    let _ = CONTROLS.set(tx);
    let name = wide(NAME);
    // SAFETY: `name` is NUL-terminated and lives for the call; `handler` is a valid callback
    // for the life of the process and uses no context.
    let h = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), null_mut()) };
    if h.is_null() {
        return;
    }
    HANDLE.store(h as usize, SeqCst);
    set(SERVICE_START_PENDING, 0, 0, 5_000);
    let exit = match MAIN.get() {
        Some(main) => main(&Service { controls: rx }),
        None => 1,
    };
    set(SERVICE_STOPPED, 0, exit, 0);
}

unsafe extern "system" fn handler(
    code: u32,
    event_type: u32,
    data: *mut c_void,
    _context: *mut c_void,
) -> u32 {
    let session = if code == control::SESSIONCHANGE && !data.is_null() {
        // SAFETY: for SERVICE_CONTROL_SESSIONCHANGE, `data` points to a WTSSESSION_NOTIFICATION
        // (cbSize: u32, dwSessionId: u32), valid for the duration of this call.
        Some(unsafe { data.cast::<[u32; 2]>().read_unaligned() }[1])
    } else {
        None
    };
    match control::control(code, event_type, session) {
        None => ERROR_CALL_NOT_IMPLEMENTED,
        Some(Control::Interrogate) => NO_ERROR,
        Some(Control::Stop | Control::Shutdown) => {
            STOP.store(true, SeqCst);
            set(SERVICE_STOP_PENDING, 0, 0, 10_000);
            NO_ERROR
        }
        Some(c @ (Control::Power(_) | Control::Session(..))) => {
            if CONTROLS.get().is_none_or(|tx| tx.try_send(c).is_err()) {
                DROPPED.fetch_add(1, SeqCst);
            }
            NO_ERROR
        }
    }
}
