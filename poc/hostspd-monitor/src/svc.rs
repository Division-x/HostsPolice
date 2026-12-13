//! EXPERIMENTAL (FX-12): run the console capture inside a real Windows service, so the lab can
//! test service identities (LocalService, restricted service SID, virtual accounts). Started by
//! the SCM with `--service --for <secs> --out <file>`; writes the counters line, or the exact
//! error, to `<file>` and stops. FX-14: with `--dump --log <file>` it runs the raw dump instead.
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{GetLastError, NO_ERROR};
use windows_sys::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_STOP, SERVICE_RUNNING,
    SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STATUS_HANDLE, SERVICE_STOPPED,
    SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus, StartServiceCtrlDispatcherW,
};
use windows_sys::core::PWSTR;

pub fn dispatch() -> Result<(), String> {
    // The name is ignored for SERVICE_WIN32_OWN_PROCESS, but must be a valid string.
    let mut name: Vec<u16> = "hostspd-fx12\0".encode_utf16().collect();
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
    // SAFETY: `table` is NULL-terminated and outlives the call, which blocks until the service
    // stops; `name` outlives `table`.
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        // SAFETY: no preconditions.
        return Err(format!("StartServiceCtrlDispatcherW failed: {}", unsafe {
            GetLastError()
        }));
    }
    Ok(())
}

fn set(h: SERVICE_STATUS_HANDLE, state: SERVICE_STATUS_CURRENT_STATE, accept: u32) {
    let st = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: accept,
        dwWin32ExitCode: NO_ERROR,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: 0,
    };
    // SAFETY: `h` came from RegisterServiceCtrlHandlerExW; `st` lives for the call.
    unsafe { SetServiceStatus(h, &st) };
}

unsafe extern "system" fn handler(ctrl: u32, _t: u32, _d: *mut c_void, _c: *mut c_void) -> u32 {
    if ctrl == SERVICE_CONTROL_STOP {
        // ponytail: lab harness; a stop before `--for` ends loses the counters, which is fine.
        std::process::exit(0);
    }
    NO_ERROR
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
    let name: Vec<u16> = "hostspd-fx12\0".encode_utf16().collect();
    // SAFETY: `name` is NUL-terminated; `handler` is a valid callback for the process lifetime.
    let h = unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), null_mut()) };
    if h.is_null() {
        return;
    }
    set(h, SERVICE_RUNNING, SERVICE_ACCEPT_STOP);
    let args: Vec<String> = std::env::args().collect();
    let arg = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let for_secs = arg("--for").and_then(|s| s.parse().ok()).unwrap_or(60);
    let result = match arg("--log") {
        // FX-14: the raw dump inside a real service, appended so an SCM restart keeps history.
        Some(log) if args.iter().any(|a| a == "--dump") => std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .map_err(|e| format!("cannot open {log}: {e}"))
            .and_then(|f| crate::dump::run(for_secs, f)),
        _ => crate::win::run(true, Some(for_secs)),
    };
    let text = match result {
        Ok(counters) => format!("ok {counters}\n"),
        Err(e) => format!("error {e}\n"),
    };
    if let Some(out) = arg("--out") {
        let _ = std::fs::write(out, text);
    }
    set(h, SERVICE_STOPPED, 0);
}
