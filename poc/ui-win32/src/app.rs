use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Write;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, DeleteObject, HFONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    GetSystemMetricsForDpi, SetProcessDpiAwarenessContext, SystemParametersInfoForDpi,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NIN_SELECT,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const CMD_POPUP: usize = 31;
const CMD_HISTORY: usize = 32;
const CMD_MUTE_ALL: usize = 33;
const CMD_QUIT: usize = 34;
const ID_DISMISS: i32 = 10;
const ID_MUTE: i32 = 11;
const ID_LIST: i32 = 20;
const ID_CLOSE: i32 = 21;

/// Child controls per window, in logical (96 DPI) pixels: id, class, text, style, rect.
type Ctrl = (i32, &'static str, &'static str, u32, [i32; 4]);
const POPUP: (&str, [i32; 2], &[Ctrl]) = (
    "hostspd: hosts answered",
    [360, 132],
    &[
        (
            101,
            "STATIC",
            "example.test \u{2192} 127.0.0.1  (\u{00d7}3)",
            0,
            [12, 10, 336, 20],
        ),
        (
            102,
            "STATIC",
            "Confirmed: Windows' own events show this came from hosts.",
            0,
            [12, 34, 336, 40],
        ),
        (
            ID_DISMISS,
            "BUTTON",
            "&Dismiss",
            BS_DEFPUSHBUTTON as u32 | WS_TABSTOP,
            [12, 88, 110, 30],
        ),
        (
            ID_MUTE,
            "BUTTON",
            "&Mute 15 min",
            BS_PUSHBUTTON as u32 | WS_TABSTOP,
            [130, 88, 130, 30],
        ),
    ],
);
const HISTORY: (&str, [i32; 2], &[Ctrl]) = (
    "hostspd history",
    [400, 300],
    &[
        (
            ID_LIST,
            "LISTBOX",
            "History",
            LBS_NOTIFY as u32 | WS_VSCROLL | WS_BORDER | WS_TABSTOP,
            [10, 10, 364, 190],
        ),
        (
            ID_CLOSE,
            "BUTTON",
            "&Close",
            BS_PUSHBUTTON as u32 | WS_TABSTOP,
            [274, 210, 100, 30],
        ),
    ],
);

#[derive(Default)]
struct State {
    main: HWND,
    popup: HWND,
    history: HWND,
    fonts: HashMap<usize, HFONT>,
    log: Option<std::fs::File>,
}

thread_local! { static S: RefCell<State> = RefCell::new(State::default()); }

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn log(line: &str) {
    S.with(|s| {
        if let Some(f) = s.borrow_mut().log.as_mut() {
            let _ = writeln!(f, "{line}");
        }
    });
}

fn scale(v: i32, dpi: u32) -> i32 {
    v * dpi as i32 / 96
}

pub fn run() {
    let path = std::env::current_exe().unwrap_or_default();
    let log_file = std::fs::File::create(path.with_extension("log")).ok();
    S.with(|s| s.borrow_mut().log = log_file);
    // SAFETY: plain Win32 calls on this thread; every pointer passed is to a live local or a
    // NUL-terminated buffer that outlives the call.
    unsafe {
        let ok = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        log(&format!("per-monitor-v2 ok={}", ok != 0));
        let inst = GetModuleHandleW(null());
        let class = w("poc-ui-win32");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: 16usize as _, // COLOR_BTNFACE + 1
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
        let main = CreateWindowExW(
            0,
            class.as_ptr(),
            w("hostspd").as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        let popup = window(
            inst,
            &class,
            POPUP,
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            WS_POPUP | WS_BORDER,
            true,
        );
        let history = window(inst, &class, HISTORY, 0, WS_OVERLAPPEDWINDOW, false);
        S.with(|s| {
            let mut s = s.borrow_mut();
            s.main = main;
            s.popup = popup;
            s.history = history;
        });
        for row in [
            "10:02  example.test  127.0.0.1  Confirmed",
            "10:05  ads.test  0.0.0.0  Inferred",
            "10:07  local.test  ::1  Confirmed",
        ] {
            let t = w(row);
            SendMessageW(
                GetDlgItem(history, ID_LIST),
                LB_ADDSTRING,
                0,
                t.as_ptr() as LPARAM,
            );
        }
        tray(main, NIM_ADD);
        if std::env::args().nth(2).as_deref() != Some("--tray-only") {
            ShowWindow(popup, SW_SHOWNOACTIVATE);
            ShowWindow(history, SW_SHOWNORMAL);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let fg = GetForegroundWindow();
            if (fg == popup || fg == history) && IsDialogMessageW(fg, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// SAFETY: `inst` is this module; `class` is registered.
unsafe fn window(
    inst: *mut c_void,
    class: &[u16],
    spec: (&str, [i32; 2], &[Ctrl]),
    ex: u32,
    style: u32,
    bottom_right: bool,
) -> HWND {
    unsafe {
        let dpi = GetDpiForSystem();
        let (cx, cy) = (scale(spec.1[0], dpi), scale(spec.1[1], dpi));
        let (mut x, mut y) = (CW_USEDEFAULT, CW_USEDEFAULT);
        if bottom_right {
            let mut wa: RECT = std::mem::zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut c_void, 0);
            (x, y) = (
                wa.right - cx - scale(12, dpi),
                wa.bottom - cy - scale(12, dpi),
            );
        }
        let hwnd = CreateWindowExW(
            ex | WS_EX_CONTROLPARENT,
            class.as_ptr(),
            w(spec.0).as_ptr(),
            style,
            x,
            y,
            cx,
            cy,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        for &(id, cls, text, st, _) in spec.2 {
            CreateWindowExW(
                0,
                w(cls).as_ptr(),
                w(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | st,
                0,
                0,
                0,
                0,
                hwnd,
                id as usize as _,
                inst,
                null(),
            );
        }
        layout(hwnd, GetDpiForWindow(hwnd));
        log(&format!("create {} dpi={}", spec.0, GetDpiForWindow(hwnd)));
        hwnd
    }
}

/// Font from the system message font at `dpi`, children placed at `dpi`.
unsafe fn layout(hwnd: HWND, dpi: u32) {
    unsafe {
        let spec = if GetDlgItem(hwnd, ID_DISMISS).is_null() {
            HISTORY
        } else {
            POPUP
        };
        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS,
            ncm.cbSize,
            &mut ncm as *mut _ as *mut c_void,
            0,
            dpi,
        );
        let font = CreateFontIndirectW(&ncm.lfMessageFont);
        for &(id, _, _, _, r) in spec.2 {
            let c = GetDlgItem(hwnd, id);
            MoveWindow(
                c,
                scale(r[0], dpi),
                scale(r[1], dpi),
                scale(r[2], dpi),
                scale(r[3], dpi),
                1,
            );
            SendMessageW(c, WM_SETFONT, font as WPARAM, 1);
        }
        if let Some(old) = S.with(|s| s.borrow_mut().fonts.insert(hwnd as usize, font)) {
            DeleteObject(old);
        }
    }
}

unsafe fn tray(main: HWND, op: u32) {
    unsafe {
        let dpi = GetDpiForSystem();
        let sz = GetSystemMetricsForDpi(SM_CXSMICON, dpi);
        // argv[1]: icon file (ART-01 previews run one instance per icon); default hostspd.ico.
        let ico = std::env::args_os()
            .nth(1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_exe()
                    .unwrap_or_default()
                    .with_file_name("hostspd.ico")
            });
        let mut icon = LoadImageW(
            null_mut(),
            w(&ico.to_string_lossy()).as_ptr(),
            IMAGE_ICON,
            sz,
            sz,
            LR_LOADFROMFILE,
        );
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = main;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon as _;
        let tip = format!(
            "hostspd (DEP-02 A) {}",
            ico.file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
        );
        for (d, s) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *d = s;
        }
        let ok = Shell_NotifyIconW(op, &nid);
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &nid);
        log(&format!("tray op={op} ok={} icon_px={sz}", ok != 0));
    }
}

unsafe fn menu(main: HWND, x: i32, y: i32) {
    unsafe {
        let m = CreatePopupMenu();
        for (id, t) in [
            (CMD_POPUP, "Show &popup"),
            (CMD_HISTORY, "&History"),
            (CMD_MUTE_ALL, "&Mute all"),
            (CMD_QUIT, "&Quit"),
        ] {
            AppendMenuW(m, MF_STRING, id, w(t).as_ptr());
        }
        SetForegroundWindow(main);
        TrackPopupMenu(m, TPM_RIGHTBUTTON, x, y, 0, main, null());
        PostMessageW(main, WM_NULL, 0, 0);
        DestroyMenu(m);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: called by the system with a valid window; pointers come from the system.
    unsafe {
        let (main, popup, history) = S.with(|s| {
            let s = s.borrow();
            (s.main, s.popup, s.history)
        });
        match msg {
            WM_TRAY => {
                let ev = (lp & 0xffff) as u32;
                let (x, y) = (
                    (wp & 0xffff) as i16 as i32,
                    ((wp >> 16) & 0xffff) as i16 as i32,
                );
                if ev == WM_CONTEXTMENU {
                    menu(main, x, y);
                } else if ev == NIN_SELECT || ev == NIN_SELECT + 1
                /* NIN_KEYSELECT */
                {
                    ShowWindow(history, SW_SHOWNORMAL);
                    SetForegroundWindow(history);
                }
                0
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as i32;
                match id {
                    x if x == CMD_POPUP as i32 => {
                        ShowWindow(popup, SW_SHOWNORMAL);
                        SetForegroundWindow(popup);
                    }
                    x if x == CMD_HISTORY as i32 => {
                        ShowWindow(history, SW_SHOWNORMAL);
                        SetForegroundWindow(history);
                    }
                    x if x == CMD_MUTE_ALL as i32 => log("mute all"),
                    x if x == CMD_QUIT as i32 => {
                        tray(main, NIM_DELETE);
                        PostQuitMessage(0);
                    }
                    ID_DISMISS | ID_MUTE | 1 | 2 => {
                        log(&format!("popup command {id}"));
                        ShowWindow(popup, SW_HIDE);
                    }
                    ID_CLOSE => {
                        ShowWindow(history, SW_HIDE);
                    }
                    _ => {}
                }
                0
            }
            WM_DPICHANGED => {
                let r = &*(lp as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let dpi = (wp & 0xffff) as u32;
                layout(hwnd, dpi);
                log(&format!(
                    "dpichanged hwnd={} dpi={dpi}",
                    if hwnd == popup { "popup" } else { "history" }
                ));
                0
            }
            WM_ACTIVATE
                if (wp & 0xffff) as u32 != WA_INACTIVE && (hwnd == popup || hwnd == history) =>
            {
                // As a dialog does: keyboard focus to the first tab stop, so Tab, Enter, Esc and
                // mnemonics reach IsDialogMessageW.
                SetFocus(GetNextDlgTabItem(hwnd, null_mut(), 0));
                0
            }
            WM_CLOSE if hwnd == popup || hwnd == history => {
                ShowWindow(hwnd, SW_HIDE);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
