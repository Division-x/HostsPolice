//! What the per-session agent (AGT-01) needs from Windows and Slint does not provide
//! (ADR-0019): the tray icon, the popup's window style and place, the quiet state of F-17, process
//! names for F-03, the UI language and the taskbar theme. Behind the `ui` feature, so the service
//! does not build it. Every `unsafe` block states its invariant.
//!
//! - **Tray** ([`Tray`]): `Shell_NotifyIconW` version 4. Its window is a hidden top-level window
//!   rather than a message-only one: only top-level windows receive the `TaskbarCreated`,
//!   `WM_SETTINGCHANGE` and `WM_POWERBROADCAST` broadcasts that re-add the icon after an Explorer
//!   restart, follow the taskbar theme and see suspension (F-21). It is never shown (ADR-0021).
//! - **Quiet** ([`quiet`], F-17, FX-18, owner decision T-03): documented signals only: a focus
//!   session (`Windows.UI.Shell.FocusSessionManager`) or `SHQueryUserNotificationState` reporting
//!   busy, D3D full screen or presentation mode.
//! - **Process names** ([`process_name`], F-03, ADR-0016 rule 1): only for a PID in this
//!   process's own session, opened with `PROCESS_QUERY_LIMITED_INFORMATION`.
//! - **Settings** (AGT-02, ADR-0022): native toasts for a per-user AUMID ([`toast`],
//!   [`set_aumid`], [`clear_toasts`]), the alert sound ([`alert_sound`]) and start at sign-in
//!   ([`run_at_sign_in`], [`set_run_at_sign_in`]). Everything under HKCU; no elevation.
//! - **Hosts writer** (WRT-01, ADR-0023): the protected-path check, the writer's pipe, `runas`
//!   and the client checks ([`writer`]).
use crate::sys::Error;

pub mod writer;
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Recovery::{
    RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT, RegisterApplicationRestart,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_ANY, RRF_RT_REG_DWORD, RegDeleteKeyValueW, RegDeleteKeyW,
    RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, ProcessIdToSessionId, WTSRegisterSessionNotification,
    WTSUnRegisterSessionNotification,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow,
    FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW, HICON,
    IsWindowVisible, LR_DEFAULTCOLOR, PBT_APMSUSPEND, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SM_CXSMICON, SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, WM_APP, WM_CONTEXTMENU,
    WM_ENDSESSION, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WTS_SESSION_LOCK,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// What the tray window reports to the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// Left click, or Enter/Space on the icon (`NIN_SELECT`, `NIN_KEYSELECT`).
    Select,
    /// Right click or the context-menu key, at this screen point.
    Menu { x: i32, y: i32 },
    /// This session was locked (F-21).
    Lock,
    /// The machine is suspending or hibernating (F-21).
    Suspend,
    /// A system setting changed: the taskbar theme may have.
    Settings,
    /// A second start of the agent in this session asked to show a surface ([`show_running`]).
    Show(Surface),
    /// The session is ending, or the Restart Manager closes the agent for an install
    /// (`WM_ENDSESSION`, ADR-0027): quit now.
    EndSession,
}

/// What a second start asks the running agent to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    History,
    Menu,
    /// The settings window (AGT-02).
    Settings,
    /// The hosts editor (AGT-04).
    Editor,
}

/// The tray icon's state (ART-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Active,
    Muted,
    Degraded,
}

const ICONS: [&[u8]; 6] = [
    include_bytes!("../../../assets/icons/tray-active-dark.ico"),
    include_bytes!("../../../assets/icons/tray-muted-dark.ico"),
    include_bytes!("../../../assets/icons/tray-degraded-dark.ico"),
    include_bytes!("../../../assets/icons/tray-active-light.ico"),
    include_bytes!("../../../assets/icons/tray-muted-light.ico"),
    include_bytes!("../../../assets/icons/tray-degraded-light.ico"),
];

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW: u32 = WM_APP + 2;
/// `NIN_KEYSELECT` (shellapi.h), not declared by windows-sys 0.59.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
const CLASS: &str = "hostspd-agent-tray";

type Handler = Rc<dyn Fn(TrayEvent)>;

struct Shared {
    handler: Handler,
    taskbar_created: u32,
    /// What to re-add after an Explorer restart.
    current: Option<NOTIFYICONDATAW>,
}

thread_local!(static SHARED: RefCell<Option<Shared>> = const { RefCell::new(None) });

/// The tray icon. Removed on drop. One per thread.
#[derive(Debug)]
pub struct Tray {
    hwnd: HWND,
    hicon: HICON,
}

impl Tray {
    /// Creates the hidden tray window and registers it for lock and suspend notices. The icon
    /// appears with the first [`Tray::set`].
    pub fn new(handler: impl Fn(TrayEvent) + 'static) -> Result<Self, Error> {
        let class = wide(CLASS);
        // SAFETY: registers a window class for this module and creates one hidden top-level
        // window on this thread; every pointer is to a live NUL-terminated buffer. The window
        // is destroyed in `drop`, on this thread (`Tray` is not `Send`).
        let hwnd = unsafe {
            let inst = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(proc_),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: inst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                inst,
                null(),
            )
        };
        if hwnd.is_null() {
            // SAFETY: no preconditions.
            let code = unsafe { GetLastError() };
            return Err(Error::Win32 {
                call: "CreateWindowExW",
                code,
            });
        }
        let name = wide("TaskbarCreated");
        // SAFETY: `name` is NUL-terminated; `hwnd` is our live window. Failures only lose the
        // lock or suspend notice; the agent still works.
        let taskbar_created = unsafe {
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            RegisterWindowMessageW(name.as_ptr())
        };
        SHARED.with(|s| {
            *s.borrow_mut() = Some(Shared {
                handler: Rc::new(handler),
                taskbar_created,
                current: None,
            });
        });
        Ok(Self {
            hwnd,
            hicon: null_mut(),
        })
    }

    /// Shows `icon` with tooltip `tip`, in the variant for the taskbar's theme. Adds the icon the
    /// first time and after an Explorer restart.
    pub fn set(&mut self, icon: Icon, tip: &str) {
        let index = match icon {
            Icon::Active => 0,
            Icon::Muted => 1,
            Icon::Degraded => 2,
        } + if light_taskbar() { 3 } else { 0 };
        // SAFETY: plain query.
        let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, primary_dpi()) };
        let img = ICONS
            .get(index)
            .and_then(|ico| crate::icon::pick(ico, u32::try_from(size).unwrap_or(16)));
        let hicon = img.map_or(null_mut(), |img| {
            // SAFETY: `img` is a complete PNG or BMP icon image from our own `.ico` file, valid
            // for the call; the returned icon is owned below and destroyed once.
            unsafe {
                CreateIconFromResourceEx(
                    img.as_ptr(),
                    u32::try_from(img.len()).unwrap_or(0),
                    1,
                    0x0003_0000,
                    size,
                    size,
                    LR_DEFAULTCOLOR,
                )
            }
        });
        let mut n = nid(self.hwnd);
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        n.uCallbackMessage = WM_TRAY;
        n.hIcon = hicon;
        for (d, s) in n
            .szTip
            .iter_mut()
            .take(127)
            .zip(tip.encode_utf16().chain(Some(0)))
        {
            *d = s;
        }
        let first = SHARED.with(|s| s.borrow().as_ref().is_some_and(|s| s.current.is_none()));
        add_or_modify(&n, first);
        if !self.hicon.is_null() {
            // SAFETY: the previous icon, created above and no longer used by the shell (it
            // copies the icon in Shell_NotifyIconW).
            unsafe { DestroyIcon(self.hicon) };
        }
        self.hicon = hicon;
        SHARED.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.current = Some(n);
            }
        });
    }
}

fn add_or_modify(n: &NOTIFYICONDATAW, add: bool) {
    // SAFETY: `n` is fully initialised and names our own window and icon ID.
    unsafe {
        if add {
            Shell_NotifyIconW(NIM_ADD, n);
            let mut v = *n;
            v.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &v);
        } else if Shell_NotifyIconW(NIM_MODIFY, n) == 0 {
            // Not there (Explorer restarted before we knew): add it again.
            add_or_modify(n, true);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        SHARED.with(|s| s.borrow_mut().take());
        // SAFETY: our own icon, window and registration, released once on the creating thread.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid(self.hwnd));
            WTSUnRegisterSessionNotification(self.hwnd);
            DestroyWindow(self.hwnd);
            if !self.hicon.is_null() {
                DestroyIcon(self.hicon);
            }
        }
    }
}

fn nid(hwnd: HWND) -> NOTIFYICONDATAW {
    // SAFETY: NOTIFYICONDATAW is plain data; all-zero is a valid initial value.
    let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n
}

fn emit(e: TrayEvent) {
    // Cloned out first: the handler may re-enter (create windows, set the icon).
    if let Some(h) = SHARED.with(|s| s.borrow().as_ref().map(|s| s.handler.clone())) {
        h(e);
    }
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let taskbar_created = SHARED.with(|s| s.borrow().as_ref().map_or(0, |s| s.taskbar_created));
    match msg {
        WM_TRAY => {
            // Version 4: event in LOWORD(lParam), anchor point in wParam.
            let x = i32::from((wp & 0xffff) as u16 as i16);
            let y = i32::from(((wp >> 16) & 0xffff) as u16 as i16);
            match (lp & 0xffff) as u32 {
                NIN_SELECT | NIN_KEYSELECT => emit(TrayEvent::Select),
                WM_CONTEXTMENU => emit(TrayEvent::Menu { x, y }),
                _ => {}
            }
            0
        }
        WM_SHOW => {
            match wp {
                1 => emit(TrayEvent::Show(Surface::History)),
                2 => emit(TrayEvent::Show(Surface::Menu)),
                3 => emit(TrayEvent::Show(Surface::Settings)),
                4 => emit(TrayEvent::Show(Surface::Editor)),
                _ => {}
            }
            0
        }
        WM_WTSSESSION_CHANGE => {
            if wp as u32 == WTS_SESSION_LOCK {
                emit(TrayEvent::Lock);
            }
            0
        }
        WM_POWERBROADCAST => {
            if wp as u32 == PBT_APMSUSPEND {
                emit(TrayEvent::Suspend);
            }
            1
        }
        WM_SETTINGCHANGE => {
            emit(TrayEvent::Settings);
            0
        }
        // ADR-0027: the Restart Manager asks (ENDSESSION_CLOSEAPP) before an install replaces the
        // agent's files; agreeing lets it close the agent and restart it after the install.
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wp != 0 {
                emit(TrayEvent::EndSession);
            }
            0
        }
        m if m != 0 && m == taskbar_created => {
            if let Some(n) = SHARED.with(|s| s.borrow().as_ref().and_then(|s| s.current)) {
                add_or_modify(&n, true);
            }
            0
        }
        // SAFETY: default handling for our own window, with the arguments we received.
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

/// Popup and menu style: DWM rounded corners, and a tool window without `WS_EX_APPWINDOW` (no
/// taskbar button, no Alt+Tab). If the window is visible it is shown again, without activation, so the taskbar
/// drops its button. `hwnd` must be a live top-level window of this thread.
pub fn style_tool_window(hwnd: isize) {
    let h = hwnd as HWND;
    if h.is_null() {
        return;
    }
    // SAFETY: `h` is a live top-level window owned by this thread (caller's contract); the
    // attribute pointer is valid for the call.
    unsafe {
        let pref = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const pref).cast(),
            4,
        );
        // winit sets WS_EX_APPWINDOW, which keeps a taskbar button even on a tool window (seen
        // on the lab): clear it.
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let want = (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
        if ex != want {
            SetWindowLongPtrW(h, GWL_EXSTYLE, want);
            if IsWindowVisible(h) != 0 {
                ShowWindow(h, SW_HIDE);
                ShowWindow(h, SW_SHOWNOACTIVATE);
            }
        }
    }
}

/// A framed window's title bar in the dark or light theme (history window).
pub fn style_frame(hwnd: isize, dark: bool) {
    let h = hwnd as HWND;
    if h.is_null() {
        return;
    }
    let v: i32 = dark.into();
    // SAFETY: `h` is a live window of this thread; the value pointer is valid for the call.
    unsafe {
        DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const v).cast(),
            4,
        );
    }
}

/// The primary monitor's work area (screen minus taskbar), in physical pixels:
/// `(left, top, right, bottom)`.
pub fn work_area() -> (i32, i32, i32, i32) {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    // SAFETY: `r` is a valid RECT for SPI_GETWORKAREA.
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) };
    (r.left, r.top, r.right, r.bottom)
}

/// Effective DPI of the primary monitor (96 if unknown).
pub fn primary_dpi() -> u32 {
    let (mut x, mut y) = (96u32, 96u32);
    // SAFETY: plain queries; out pointers are valid.
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) != 0 {
            return 96;
        }
    }
    x
}

/// The window that has the keyboard now.
pub fn foreground() -> isize {
    // SAFETY: no preconditions.
    unsafe { GetForegroundWindow() as isize }
}

/// Brings our window to the foreground. Windows allows it after the user clicked the tray icon
/// or one of our windows; otherwise the taskbar may only flash.
pub fn activate(hwnd: isize) {
    // SAFETY: a window handle of this process; a stale one makes the call fail harmlessly.
    unsafe { SetForegroundWindow(hwnd as HWND) };
}

/// F-17: true while the popup must stay quiet (FX-18, owner decision T-03).
pub fn quiet() -> bool {
    let mut state = 0;
    // SAFETY: `state` is a valid out pointer.
    let busy = unsafe { SHQueryUserNotificationState(&mut state) } == 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        );
    busy || focus_session()
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const fn guid(v: u128) -> Guid {
    Guid(
        (v >> 96) as u32,
        (v >> 80) as u16,
        (v >> 64) as u16,
        (v as u64).to_be_bytes(),
    )
}

/// `IFocusSessionManagerStatics` (Windows.UI.Shell, Windows 11).
const IID_STATICS: Guid = guid(0x834df764_cb9a_5d0a_aa9f_73df4f249395);

// combase's WinRT activation, which windows-sys 0.59 does not declare. `raw-dylib`: no import
// library needed.
#[link(name = "combase", kind = "raw-dylib")]
unsafe extern "system" {
    fn RoInitialize(kind: i32) -> i32;
    fn RoGetActivationFactory(class: *mut c_void, iid: *const Guid, out: *mut *mut c_void) -> i32;
    fn WindowsCreateString(s: *const u16, len: u32, out: *mut *mut c_void) -> i32;
    fn WindowsDeleteString(s: *mut c_void) -> i32;
}

/// A WinRT object pointer, released on drop.
struct Com(*mut c_void);

impl Com {
    /// Vtable slot `i` (IInspectable: 0–5 are QueryInterface … GetTrustLevel).
    ///
    /// # Safety
    /// `self.0` is a live COM object whose vtable has more than `i` entries.
    unsafe fn slot(&self, i: usize) -> *const c_void {
        // SAFETY: per the contract, the object's first field is its vtable pointer.
        unsafe { *(*(self.0 as *const *const *const c_void)).add(i) }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: a live object we hold one reference to; slot 2 is IUnknown::Release.
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(self.slot(2));
            release(self.0);
        }
    }
}

type GetPtr = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type GetBool = unsafe extern "system" fn(*mut c_void, *mut u8) -> i32;

/// A focus session is running (`FocusSessionManager.GetDefault().IsFocusActive`). False if the
/// API is unavailable or any call fails.
fn focus_session() -> bool {
    let class: Vec<u16> = "Windows.UI.Shell.FocusSessionManager"
        .encode_utf16()
        .collect();
    // SAFETY: WinRT calls with valid out pointers. Each object comes from the call before it,
    // is held by a `Com` (released once) and used through the vtable layout of the interface
    // it was obtained as (IFocusSessionManagerStatics: GetDefault = 6, IsSupported = 7;
    // IFocusSessionManager: IsFocusActive = 6). WinRT `bool` is one byte.
    unsafe {
        // Already initialised by the UI thread (S_FALSE) or in another mode: both are fine.
        RoInitialize(0);
        let mut name = null_mut();
        if WindowsCreateString(class.as_ptr(), class.len() as u32, &mut name) != 0 {
            return false;
        }
        let mut f = null_mut();
        let hr = RoGetActivationFactory(name, &IID_STATICS, &mut f);
        WindowsDeleteString(name);
        if hr != 0 || f.is_null() {
            return false;
        }
        let statics = Com(f);
        let mut supported = 0u8;
        let is_supported: GetBool = std::mem::transmute(statics.slot(7));
        if is_supported(statics.0, &mut supported) != 0 || supported == 0 {
            return false;
        }
        let mut m = null_mut();
        let get_default: GetPtr = std::mem::transmute(statics.slot(6));
        if get_default(statics.0, &mut m) != 0 || m.is_null() {
            return false;
        }
        let manager = Com(m);
        let mut active = 0u8;
        let is_active: GetBool = std::mem::transmute(manager.slot(6));
        is_active(manager.0, &mut active) == 0 && active != 0
    }
}

/// The Windows display language is Spanish (any region).
pub fn spanish_ui() -> bool {
    // SAFETY: no preconditions.
    let lang = unsafe { GetUserDefaultUILanguage() };
    lang & 0x3ff == 0x0a
}

/// The taskbar uses the light theme (`SystemUsesLightTheme`); dark if unknown.
pub fn light_taskbar() -> bool {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("SystemUsesLightTheme");
    let mut data = 0u32;
    let mut len = 4u32;
    // SAFETY: NUL-terminated names; `data` holds a DWORD, as RRF_RT_REG_DWORD requires.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut data).cast(),
            &mut len,
        )
    };
    rc == 0 && data != 0
}

/// Local time of day in minutes since midnight.
pub fn local_minute() -> u16 {
    // SAFETY: SYSTEMTIME is plain data; GetLocalTime fills it.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    t.wHour * 60 + t.wMinute
}

/// `[year, month, day, hour, minute, second]`.
pub type Ymdhms = [u16; 6];

/// The local and the UTC time now, to date the writer's backups (AGT-04).
pub fn local_and_utc() -> (Ymdhms, Ymdhms) {
    let f = |t: windows_sys::Win32::Foundation::SYSTEMTIME| {
        [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
    };
    // SAFETY: SYSTEMTIME is plain data; both calls fill it.
    unsafe {
        let mut l = std::mem::zeroed();
        GetLocalTime(&mut l);
        let mut u = std::mem::zeroed();
        GetSystemTime(&mut u);
        (f(l), f(u))
    }
}

/// F-03: the image name (`chrome.exe`) of `pid`, only if it runs in this process's session.
/// `None` for another session, an exited process or one we may not query.
pub fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let (mut theirs, mut ours) = (0u32, 0u32);
    // SAFETY: valid out pointers.
    let same = unsafe {
        ProcessIdToSessionId(pid, &mut theirs) != 0
            && ProcessIdToSessionId(GetCurrentProcessId(), &mut ours) != 0
    };
    if !same || theirs != ours {
        return None;
    }
    // SAFETY: plain call; the handle is closed below.
    let h: HANDLE = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` holds `len` u16s; `h` is the handle opened above, closed once after.
    let ok = unsafe {
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        ok != 0
    };
    if !ok {
        return None;
    }
    let path = String::from_utf16_lossy(buf.get(..len as usize)?);
    path.rsplit('\\').next().map(str::to_owned)
}

/// Asks the agent already running in this session (and desktop) to show `what`. False if none
/// was found. The message carries only that code.
pub fn show_running(what: Surface) -> bool {
    let class = wide(CLASS);
    let code: usize = match what {
        Surface::History => 1,
        Surface::Menu => 2,
        Surface::Settings => 3,
        Surface::Editor => 4,
    };
    // SAFETY: NUL-terminated class name; posting to a window of our class is harmless if it is
    // gone in between (the call fails).
    unsafe {
        let h = FindWindowW(class.as_ptr(), null());
        !h.is_null() && PostMessageW(h, WM_SHOW, code, 0) != 0
    }
}

/// One agent per session: holds a named mutex in this session's namespace.
#[derive(Debug)]
pub struct Instance(HANDLE);

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: our own mutex handle, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// `None` if another agent already runs in this session.
pub fn single_instance(name: &str) -> Option<Instance> {
    let n = wide(&format!(r"Local\{name}"));
    // SAFETY: NUL-terminated name, default security; the handle is owned by `Instance`.
    let (h, err) = unsafe {
        let h = CreateMutexW(null(), 0, n.as_ptr());
        (h, GetLastError())
    };
    if h.is_null() {
        return None;
    }
    let i = Instance(h);
    (err != ERROR_ALREADY_EXISTS).then_some(i)
}

/// No maximize button (the settings window, AGT-02: it has one width and its content's height).
pub fn no_maximize(hwnd: isize) {
    let h = hwnd as HWND;
    if h.is_null() {
        return;
    }
    // SAFETY: `h` is a live window of this thread; only the style bits change, and the frame is
    // redrawn in place (no move, size, z-order or activation change).
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_STYLE);
        let want = style & !(WS_MAXIMIZEBOX as isize);
        if style != want {
            SetWindowLongPtrW(h, GWL_STYLE, want);
            SetWindowPos(
                h,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
    }
}

/// The agent's AppUserModelID for native toasts (ADR-0022).
pub const AUMID: &str = "hostspd.agent";
const AUMID_KEY: &str = r"Software\Classes\AppUserModelId\hostspd.agent";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "hostspd-agent";

fn reg_set(key: &str, name: &str, data: &str) -> Result<(), Error> {
    let (k, n, d) = (wide(key), wide(name), wide(data));
    // SAFETY: NUL-terminated key and value names; `d` is a NUL-terminated UTF-16 string of
    // `d.len() * 2` bytes, as REG_SZ requires.
    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            REG_SZ,
            d.as_ptr().cast(),
            (d.len() * 2) as u32,
        )
    };
    match rc {
        0 => Ok(()),
        code => Err(Error::Win32 {
            call: "RegSetKeyValueW",
            code,
        }),
    }
}

/// `ERROR_FILE_NOT_FOUND`: already gone, which is what deleting wants.
const GONE: u32 = 2;

/// FX-19: the per-user key that lets Windows show this AUMID's toasts; `false` removes it.
pub fn set_aumid(on: bool, display_name: &str) -> Result<(), Error> {
    if on {
        return reg_set(AUMID_KEY, "DisplayName", display_name);
    }
    let k = wide(AUMID_KEY);
    // SAFETY: NUL-terminated subkey name; the key has values only, no subkeys.
    match unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()) } {
        0 | GONE => Ok(()),
        code => Err(Error::Win32 {
            call: "RegDeleteKeyW",
            code,
        }),
    }
}

fn hr(call: &'static str) -> impl Fn(windows::core::Error) -> Error {
    move |e| Error::Win32 {
        call,
        code: e.code().0 as u32,
    }
}

/// Shows a default toast (not a reminder: Windows holds it back under Do Not Disturb, FX-19)
/// that expires on reboot. `xml` is built by the agent from escaped values.
pub fn toast(xml: &str) -> Result<(), Error> {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;
    let doc = XmlDocument::new().map_err(hr("XmlDocument"))?;
    doc.LoadXml(&HSTRING::from(xml)).map_err(hr("LoadXml"))?;
    let t = ToastNotification::CreateToastNotification(&doc).map_err(hr("ToastNotification"))?;
    t.SetExpiresOnReboot(true)
        .map_err(hr("SetExpiresOnReboot"))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))
        .and_then(|n| n.Show(&t))
        .map_err(hr("ToastNotifier.Show"))
}

/// Removes this AUMID's toasts from the notification centre (ADR-0022, privacy).
pub fn clear_toasts() -> Result<(), Error> {
    use windows::UI::Notifications::ToastNotificationManager;
    ToastNotificationManager::History()
        .and_then(|h| h.ClearWithId(&windows::core::HSTRING::from(AUMID)))
        .map_err(hr("ToastNotificationHistory.Clear"))
}

/// F-18: the Windows notification sound, asynchronously; nothing if the user set none.
pub fn alert_sound() {
    let alias = wide("Notification.Default");
    // SAFETY: NUL-terminated alias, no module; SND_ASYNC copies what it needs.
    unsafe {
        PlaySoundW(
            alias.as_ptr(),
            null_mut(),
            SND_ALIAS | SND_ASYNC | SND_NODEFAULT,
        )
    };
}

/// F-10: whether the `Run` value that starts the agent at sign-in exists for this user.
pub fn run_at_sign_in() -> bool {
    let (k, n) = (wide(RUN_KEY), wide(RUN_VALUE));
    // SAFETY: NUL-terminated names; no data buffer is passed, only existence is asked.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            RRF_RT_ANY,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == 0
    }
}

/// F-10, ADR-0022: writes the `Run` value (the running agent's quoted path) or deletes it.
pub fn set_run_at_sign_in(on: bool) -> Result<(), Error> {
    if on {
        let exe = std::env::current_exe().map_err(|e| Error::Win32 {
            call: "current_exe",
            code: e.raw_os_error().unwrap_or(0) as u32,
        })?;
        return reg_set(RUN_KEY, RUN_VALUE, &format!("\"{}\"", exe.display()));
    }
    let (k, n) = (wide(RUN_KEY), wide(RUN_VALUE));
    // SAFETY: NUL-terminated names.
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr()) } {
        0 | GONE => Ok(()),
        code => Err(Error::Win32 {
            call: "RegDeleteKeyValueW",
            code,
        }),
    }
}

/// ADR-0027: asks Windows to start the agent again, with `args`, after the Restart Manager closed
/// it for an install. Not after a crash, a hang or a reboot.
pub fn register_restart(args: &str) -> Result<(), Error> {
    let w = wide(args);
    // SAFETY: `w` is NUL-terminated and outlives the call, which copies it.
    let hr = unsafe {
        RegisterApplicationRestart(
            w.as_ptr(),
            RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT,
        )
    };
    if hr < 0 {
        return Err(Error::Win32 {
            call: "RegisterApplicationRestart",
            code: hr as u32,
        });
    }
    Ok(())
}
