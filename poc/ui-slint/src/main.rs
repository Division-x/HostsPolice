//! DEP-02 candidate C: the owner's design (docs/design/agent-ui) drawn with Slint 1.19.1.
//! Tray icon (own Shell_NotifyIcon), popup, history window and a styled tray menu.
//! Args: [--light] [--all] [--tray-only] [--no-focus] [icon.ico]. Writes `<exe>.log`. Lab prototype, not product code.
#![cfg_attr(windows, windows_subsystem = "windows")]

slint::include_modules!();

use slint::{ComponentHandle, Model, VecModel};
use std::io::Write;
use std::rc::Rc;

pub fn log(line: &str) {
    let p = std::env::current_exe()
        .unwrap_or_default()
        .with_extension("log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn rows() -> Rc<VecModel<Row>> {
    let r = |t: &str, h: &str, a: &str, p: &str, c| Row {
        time: t.into(),
        host: h.into(),
        addr: a.into(),
        process: p.into(),
        confirmed: c,
    };
    Rc::new(VecModel::from(vec![
        r(
            "20:24",
            "api.example.com",
            "192.168.1.50",
            "chrome.exe",
            true,
        ),
        r("20:19", "ads.example.net", "0.0.0.0", "—", false),
        r("20:07", "local.test", "::1", "curl.exe", true),
        r("19:58", "intranet.example", "10.0.0.12", "msedge.exe", true),
    ]))
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let light = args.iter().any(|a| a == "--light");
    let all = args.iter().any(|a| a == "--all");
    let tray_only = args.iter().any(|a| a == "--tray-only");
    let no_focus = args.iter().any(|a| a == "--no-focus");
    let icon = args.iter().find(|a| !a.starts_with("--")).cloned();

    let popup = Popup::new()?;
    let history = History::new()?;
    let menu = TrayMenu::new()?;
    if light {
        popup.invoke_force_light();
        history.invoke_force_light();
        menu.invoke_force_light();
    }
    let model = rows();
    history.set_rows(model.clone().into());

    let p = popup.as_weak();
    popup.on_dismiss(move || {
        log("popup dismiss");
        if let Some(p) = p.upgrade() {
            let _ = p.hide();
        }
    });
    let p = popup.as_weak();
    popup.on_mute(move |m| {
        log(&format!("popup mute {m}"));
        if let Some(p) = p.upgrade() {
            let _ = p.hide();
        }
    });
    let p = popup.as_weak();
    popup.on_mute_session(move || {
        log("popup mute session");
        if let Some(p) = p.upgrade() {
            let _ = p.hide();
        }
    });
    history.on_clear(move || {
        log("history clear");
        while model.row_count() > 0 {
            model.remove(0);
        }
    });
    let h = history.as_weak();
    let m = menu.as_weak();
    menu.on_history(move || {
        log("menu history");
        if let Some(m) = m.upgrade() {
            let _ = m.hide();
        }
        if let Some(h) = h.upgrade() {
            let _ = h.show();
        }
    });
    let m = menu.as_weak();
    menu.on_mute_all(move || {
        log("menu mute all");
        if let Some(m) = m.upgrade() {
            let _ = m.hide();
        }
    });
    menu.on_quit(|| {
        log("menu quit");
        let _ = slint::quit_event_loop();
    });

    if !tray_only {
        popup.show()?;
        history.show()?;
    }
    if all && !tray_only {
        menu.show()?;
    }
    // Native handles exist once the event loop has created the windows.
    let (p, h, m) = (popup.as_weak(), history.as_weak(), menu.as_weak());
    slint::Timer::single_shot(std::time::Duration::from_millis(50), move || {
        let (Some(p), Some(h), Some(m)) = (p.upgrade(), h.upgrade(), m.upgrade()) else {
            return;
        };
        #[cfg(windows)]
        win::setup(&p, &h, &m, icon.as_deref(), all);
        if no_focus {
            h.invoke_unfocus();
            p.invoke_unfocus();
        }
        log(&format!(
            "started scale popup={} history={}",
            p.window().scale_factor(),
            h.window().scale_factor()
        ));
    });
    slint::run_event_loop_until_quit()?;
    #[cfg(windows)]
    win::remove_tray();
    Ok(())
}

#[cfg(windows)]
mod win {
    use super::{History, Popup, TrayMenu, log};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::{ComponentHandle, PhysicalPosition};
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
        NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WM_TRAY: u32 = WM_APP + 1;

    struct S {
        tray: HWND,
        popup: slint::Weak<Popup>,
        menu: slint::Weak<TrayMenu>,
    }
    thread_local!(static ST: RefCell<Option<S>> = const { RefCell::new(None) });

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn hwnd(win: &slint::Window) -> HWND {
        match win.window_handle().window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
            _ => null_mut(),
        }
    }

    /// Rounded DWM corners; tool windows stay out of the taskbar and Alt+Tab.
    fn style(win: &slint::Window, tool: bool) {
        let h = hwnd(win);
        if h.is_null() {
            log("no hwnd");
            return;
        }
        // SAFETY: `h` is a live top-level window owned by this thread; the attribute value
        // pointer is valid for the call.
        unsafe {
            let pref = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&pref as *const i32).cast(),
                4,
            );
            if tool {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW as isize));
                // The taskbar reads the style when the window is shown: show it again.
                if IsWindowVisible(h) != 0 {
                    ShowWindow(h, SW_HIDE);
                    ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }
        }
    }

    fn work_area() -> RECT {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        // SAFETY: `r` is a valid RECT for SPI_GETWORKAREA.
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) };
        r
    }

    fn place_popup(p: &Popup) {
        let wa = work_area();
        let s = p.window().size();
        let m = (12.0 * p.window().scale_factor()) as i32;
        p.window().set_position(PhysicalPosition::new(
            wa.right - s.width as i32 - m,
            wa.bottom - s.height as i32 - m,
        ));
    }

    pub fn setup(p: &Popup, h: &History, m: &TrayMenu, icon: Option<&str>, all: bool) {
        style(p.window(), true);
        style(m.window(), true);
        style(h.window(), false);
        place_popup(p);
        if all {
            let wa = work_area();
            let s = m.window().size();
            let ps = p.window().size();
            m.window().set_position(PhysicalPosition::new(
                wa.right - s.width as i32 - ps.width as i32 - 40,
                wa.bottom - s.height as i32 - 12,
            ));
        }
        // SAFETY: registers a class and creates a message-only window on this thread; all
        // pointers are to live, NUL-terminated buffers.
        let tray = unsafe {
            let inst = GetModuleHandleW(null());
            let cls = w("hostspd_slint_tray");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc_),
                hInstance: inst,
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                0,
                cls.as_ptr(),
                cls.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                inst,
                null(),
            )
        };
        ST.with(|s| {
            *s.borrow_mut() = Some(S {
                tray,
                popup: p.as_weak(),
                menu: m.as_weak(),
            });
        });
        notify(NIM_ADD, icon);
    }

    fn nid(tray: HWND) -> NOTIFYICONDATAW {
        // SAFETY: NOTIFYICONDATAW is plain data; zero is a valid initial state.
        let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = tray;
        n.uID = 1;
        n
    }

    fn notify(op: u32, icon: Option<&str>) {
        let Some(tray) = ST.with(|s| s.borrow().as_ref().map(|s| s.tray)) else {
            return;
        };
        let mut n = nid(tray);
        // SAFETY: valid icon path buffer or null; `n` is fully initialised for the call.
        unsafe {
            let sz = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem());
            let path = w(icon.unwrap_or("hostspd.ico"));
            let mut ic = LoadImageW(
                null_mut(),
                path.as_ptr(),
                IMAGE_ICON,
                sz,
                sz,
                LR_LOADFROMFILE,
            );
            if ic.is_null() {
                ic = LoadIconW(null_mut(), IDI_APPLICATION);
            }
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
            n.uCallbackMessage = WM_TRAY;
            n.hIcon = ic as _;
            for (d, s) in n
                .szTip
                .iter_mut()
                .zip("hostspd (DEP-02 Slint)".encode_utf16())
            {
                *d = s;
            }
            let ok = Shell_NotifyIconW(op, &n);
            n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &n);
            log(&format!("tray ok={} icon_px={sz}", ok != 0));
        }
    }

    pub fn remove_tray() {
        if let Some(tray) = ST.with(|s| s.borrow().as_ref().map(|s| s.tray)) {
            // SAFETY: `n` identifies our own icon.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &nid(tray)) };
        }
    }

    unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_TRAY {
            let ev = (lp & 0xffff) as u32;
            let (p, m) = ST.with(|s| {
                s.borrow()
                    .as_ref()
                    .map(|s| (s.popup.clone(), s.menu.clone()))
                    .unzip()
            });
            if ev == NIN_SELECT || ev == NIN_SELECT + 1 {
                if let Some(p) = p.and_then(|p| p.upgrade()) {
                    let _ = p.show();
                    place_popup(&p);
                    log("tray select: popup");
                }
            } else if ev == WM_CONTEXTMENU {
                if let Some(m) = m.and_then(|m| m.upgrade()) {
                    let mut pt = POINT { x: 0, y: 0 };
                    // SAFETY: `pt` is a valid out pointer.
                    unsafe { GetCursorPos(&mut pt) };
                    let s = m.window().size();
                    m.window().set_position(PhysicalPosition::new(
                        pt.x - s.width as i32,
                        pt.y - s.height as i32,
                    ));
                    let _ = m.show();
                    log("tray menu");
                }
            }
            return 0;
        }
        let _ = wp;
        // SAFETY: default handling for our own window.
        unsafe { DefWindowProcW(h, msg, wp, lp) }
    }
}
