use std::io::Write;
use std::sync::{Arc, Mutex};
use winsafe::{self as w, co, gui, prelude::*};

const CMD_POPUP: u16 = 31;
const CMD_HISTORY: u16 = 32;
const CMD_MUTE_ALL: u16 = 33;
const CMD_QUIT: u16 = 34;

type Log = Arc<Mutex<Option<std::fs::File>>>;

fn log(l: &Log, line: &str) {
    if let Ok(mut g) = l.lock()
        && let Some(f) = g.as_mut()
    {
        let _ = writeln!(f, "{line}");
    }
}

fn button(
    parent: &(impl GuiParent + 'static),
    text: &str,
    x: i32,
    y: i32,
    cx: i32,
    default: bool,
) -> gui::Button {
    gui::Button::new(
        parent,
        gui::ButtonOpts {
            text,
            position: gui::dpi(x, y),
            width: gui::dpi_x(cx),
            height: gui::dpi_y(30),
            control_style: if default {
                co::BS::DEFPUSHBUTTON
            } else {
                co::BS::PUSHBUTTON
            },
            ..Default::default()
        },
    )
}

fn label(parent: &(impl GuiParent + 'static), text: &str, y: i32, cy: i32) -> gui::Label {
    gui::Label::new(
        parent,
        gui::LabelOpts {
            text,
            position: gui::dpi(12, y),
            size: gui::dpi(336, cy),
            ..Default::default()
        },
    )
}

pub fn run() {
    let path = std::env::current_exe().unwrap_or_default();
    let lg: Log = Arc::new(Mutex::new(
        std::fs::File::create(path.with_extension("log")).ok(),
    ));
    // winsafe offers system awareness only; per-monitor v2 needs a manifest or raw FFI.
    log(
        &lg,
        &format!("system-aware ok={}", w::SetProcessDPIAware().is_ok()),
    );

    let wnd = gui::WindowMain::new(gui::WindowMainOpts {
        title: "hostspd history",
        size: gui::dpi(384, 250),
        style: co::WS::CAPTION
            | co::WS::SYSMENU
            | co::WS::MINIMIZEBOX
            | co::WS::CLIPCHILDREN
            | co::WS::BORDER
            | co::WS::VISIBLE,
        ..Default::default()
    });
    let _list = gui::ListBox::new(
        &wnd,
        gui::ListBoxOpts {
            position: gui::dpi(10, 10),
            size: gui::dpi(364, 190),
            items: &[
                "10:02  example.test  127.0.0.1  Confirmed",
                "10:05  ads.test  0.0.0.0  Inferred",
                "10:07  local.test  ::1  Confirmed",
            ],
            ..Default::default()
        },
    );
    let close = button(&wnd, "&Close", 274, 210, 100, false);

    let (sx, sy) = (
        w::GetSystemMetrics(co::SM::CXFULLSCREEN),
        w::GetSystemMetrics(co::SM::CYFULLSCREEN),
    );
    let (pcx, pcy) = gui::dpi(360, 132);
    let popup = gui::WindowModeless::new(
        &wnd,
        gui::WindowModelessOpts {
            title: "hostspd: hosts answered",
            size: (pcx, pcy),
            style: co::WS::POPUP | co::WS::BORDER | co::WS::CLIPCHILDREN | co::WS::VISIBLE,
            ex_style: co::WS_EX::TOPMOST | co::WS_EX::TOOLWINDOW | co::WS_EX::CONTROLPARENT,
            ..Default::default()
        },
    );
    {
        // WindowModeless positions are relative to the parent: place it on the screen here.
        let pc = popup.clone();
        popup.on().wm_create(move |_| {
            // Left of candidate A's popup, so both are visible side by side on the lab.
            let pos = w::POINT::with(sx - 2 * pcx - gui::dpi_x(24), sy - pcy - gui::dpi_y(12));
            pc.hwnd().SetWindowPos(
                w::HwndPlace::None,
                pos,
                w::SIZE::with(pcx, pcy),
                co::SWP::NOZORDER | co::SWP::NOACTIVATE,
            )?;
            Ok(0)
        });
    }
    let _l1 = label(
        &popup,
        "example.test \u{2192} 127.0.0.1  (\u{00d7}3)",
        10,
        20,
    );
    let _l2 = label(
        &popup,
        "Confirmed: Windows' own events show this came from hosts.",
        34,
        40,
    );
    let dismiss = button(&popup, "&Dismiss", 12, 88, 110, true);
    let mute = button(&popup, "&Mute 15 min", 130, 88, 130, false);

    for (b, what) in [(&dismiss, "dismiss"), (&mute, "mute")] {
        let (p, l) = (popup.clone(), lg.clone());
        b.on().bn_clicked(move || {
            log(&l, &format!("popup command {what}"));
            p.hwnd().ShowWindow(co::SW::HIDE);
            Ok(())
        });
    }
    let wc = wnd.clone();
    close.on().bn_clicked(move || {
        wc.hwnd().ShowWindow(co::SW::HIDE);
        Ok(())
    });

    let wm_tray = co::WM::APP; // first app message
    {
        let (wc, l) = (wnd.clone(), lg.clone());
        wnd.on().wm_create(move |_| {
            let dpi = wc.hwnd().GetDpiForWindow();
            let sz = w::GetSystemMetricsForDpi(co::SM::CXSMICON, dpi).unwrap_or(16);
            let ico = std::env::current_exe()
                .unwrap_or_default()
                .with_file_name("hostspd.ico");
            let icon = w::HINSTANCE::NULL.LoadImageIcon(
                w::IdOicStr::Str(w::WString::from_str(&ico.to_string_lossy())),
                w::SIZE::with(sz, sz),
                co::LR::LOADFROMFILE,
            );
            let mut nid = w::NOTIFYICONDATA::default();
            // SAFETY: the copies are only read by Shell_NotifyIcon during the call; the window and
            // the icon guard outlive it (the icon guard is leaked below for the process lifetime).
            nid.hWnd = unsafe { wc.hwnd().raw_copy() };
            nid.uID = 1;
            nid.uFlags = co::NIF::ICON | co::NIF::MESSAGE | co::NIF::TIP | co::NIF::SHOWTIP;
            nid.uCallbackMessage = wm_tray;
            if let Ok(g) = &icon {
                // SAFETY: as above.
                nid.hIcon = unsafe { g.raw_copy() };
            }
            nid.set_szTip("hostspd (DEP-02 B)");
            let ok = w::Shell_NotifyIcon(co::NIM::ADD, &nid).is_ok();
            nid.uVersion = 4;
            let _ = w::Shell_NotifyIcon(co::NIM::SETVERSION, &nid);
            std::mem::forget(icon);
            log(&l, &format!("tray ok={ok} icon_px={sz}"));
            log(&l, &format!("create history dpi={dpi}"));
            Ok(0)
        });
    }
    {
        let (wc, pc) = (wnd.clone(), popup.clone());
        wnd.on().wm(wm_tray, move |p| {
            let ev = (p.lparam & 0xffff) as u32;
            if ev == co::WM::CONTEXTMENU.raw() {
                let mut m = w::HMENU::CreatePopupMenu()?;
                for (id, t) in [
                    (CMD_POPUP, "Show &popup"),
                    (CMD_HISTORY, "&History"),
                    (CMD_MUTE_ALL, "&Mute all"),
                    (CMD_QUIT, "&Quit"),
                ] {
                    m.AppendMenu(co::MF::STRING, w::IdMenu::Id(id), w::BmpPtrStr::from_str(t))?;
                }
                let pt = w::GetCursorPos()?;
                wc.hwnd().SetForegroundWindow();
                m.TrackPopupMenu(co::TPM::RIGHTBUTTON, pt, wc.hwnd())?;
                m.DestroyMenu()?;
            } else if ev == 0x400 || ev == 0x401 {
                // NIN_SELECT, NIN_KEYSELECT
                wc.hwnd().ShowWindow(co::SW::SHOWNORMAL);
                wc.hwnd().SetForegroundWindow();
            }
            let _ = &pc;
            Ok(0)
        });
    }
    for (id, what) in [
        (CMD_POPUP, "popup"),
        (CMD_HISTORY, "history"),
        (CMD_MUTE_ALL, "mute all"),
        (CMD_QUIT, "quit"),
    ] {
        let (wc, pc, l) = (wnd.clone(), popup.clone(), lg.clone());
        wnd.on().wm_command_acc_menu(id, move || {
            log(&l, &format!("menu {what}"));
            match id {
                CMD_POPUP => {
                    pc.hwnd().ShowWindow(co::SW::SHOWNORMAL);
                    pc.hwnd().SetForegroundWindow();
                }
                CMD_HISTORY => {
                    wc.hwnd().ShowWindow(co::SW::SHOWNORMAL);
                    wc.hwnd().SetForegroundWindow();
                }
                CMD_QUIT => {
                    let mut nid = w::NOTIFYICONDATA::default();
                    // SAFETY: read during the call only.
                    nid.hWnd = unsafe { wc.hwnd().raw_copy() };
                    nid.uID = 1;
                    let _ = w::Shell_NotifyIcon(co::NIM::DELETE, &nid);
                    w::PostQuitMessage(0);
                }
                _ => {}
            }
            Ok(())
        });
    }
    {
        let l = lg.clone();
        wnd.on().wm(co::WM::DPICHANGED, move |p| {
            log(&l, &format!("dpichanged history dpi={}", p.wparam & 0xffff));
            Ok(0)
        });
        let l = lg.clone();
        popup.on().wm(co::WM::DPICHANGED, move |p| {
            log(&l, &format!("dpichanged popup dpi={}", p.wparam & 0xffff));
            Ok(0)
        });
    }
    let r = wnd.run_main(None);
    log(&lg, &format!("exit {:?}", r.is_ok()));
}
