//! The agent's windows and their wiring (Windows only). State lives in one [`App`] on the UI
//! thread; every window callback and tray event is deferred to the event loop and handled
//! there, so no handler runs while another holds the state.
/// The code Slint generates from `ui/app.slint`. It does not follow our lints (it unwraps, has
/// `todo!` and `unsafe` in its item tree), so they are relaxed for this module only.
#[allow(
    unsafe_code,
    missing_debug_implementations,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::wildcard_enum_match_arm
)]
mod markup {
    slint::include_modules!();
}
pub use markup::*;

mod edit;

use crate::link::{self, Ev, Link};
use crate::settings::{Alerts, Language, Loaded, Settings, Store};
use crate::state::{self, Notice, Status, Summary};
use crate::text::{self, Text};
use crate::update;
use crate::upgrade::{self, Watch};
use hostspd_core::Class;
use hostspd_core::view::{MuteFor, Origin, Reset, View};
use hostspd_win::{pipe, ui};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{CloseRequestResponse, ComponentHandle, ModelRc, PhysicalPosition, Timer, VecModel};
use std::cell::RefCell;
use std::net::IpAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Options from the command line, for lab runs; the settings window (AGT-02) is the user's way.
#[derive(Debug)]
pub struct Options {
    /// Service whose SID must own the pipe (FX-17).
    pub service: String,
    /// `--lang en|es`: the language for this run, over the saved one (not saved).
    pub spanish: Option<bool>,
    /// `--settings <file>`: another settings file than `%APPDATA%\hostspd\settings.ini`.
    pub settings: Option<PathBuf>,
    /// `Some(true)` light, `Some(false)` dark, `None` the Windows app theme (`--theme`).
    pub light: Option<bool>,
    /// What a second start asks the running agent to show (`--show menu`; history otherwise).
    pub show: ui::Surface,
}

impl Options {
    pub fn parse(args: &[String]) -> Self {
        let value = |flag: &str| {
            args.iter()
                .position(|a| a == flag)
                .and_then(|i| args.get(i + 1))
        };
        Self {
            service: value("--service").map_or_else(|| SERVICE.into(), Clone::clone),
            spanish: value("--lang").and_then(|l| match l.as_str() {
                "es" => Some(true),
                "en" => Some(false),
                _ => None,
            }),
            settings: value("--settings").map(PathBuf::from),
            light: value("--theme").and_then(|l| match l.as_str() {
                "light" => Some(true),
                "dark" => Some(false),
                _ => None,
            }),
            show: match value("--show").map(String::as_str) {
                Some("menu") => ui::Surface::Menu,
                Some("settings") => ui::Surface::Settings,
                Some("editor") => ui::Surface::Editor,
                _ => ui::Surface::History,
            },
        }
    }
}

/// The detector service's name. The installer (Phase 4) creates it; lab procedures use the same.
const SERVICE: &str = "hostspd-detector";
const QUIET_POLL: Duration = Duration::from_secs(3);
const MENU_POLL: Duration = Duration::from_millis(150);
const DURATIONS: [MuteFor; 4] = [
    MuteFor::Min5,
    MuteFor::Min15,
    MuteFor::Min30,
    MuteFor::Min60,
];

/// The settings window's warning banner (ADR-0022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Banner {
    None,
    Unreadable,
    SaveFailed,
}

/// What the popup shows now.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Shown {
    Alert(String),
    Notice(Notice),
}

struct App {
    t: &'static Text,
    light: Option<bool>,
    view: View,
    status: Status,
    start: Instant,
    detections: u64,
    overflow_seen: u64,
    link: Link,
    tray: ui::Tray,
    tray_now: Option<(state::Icon, String, bool)>,
    alert: Option<(AlertPopup, u32)>,
    notice: Option<(NoticePopup, u32)>,
    shown: Option<Shown>,
    menu: Option<(TrayMenu, u32)>,
    menu_was_front: bool,
    history: Option<History>,
    filter: String,
    prefs: Settings,
    forced: Option<Language>,
    store: Option<Store>,
    banner: Banner,
    settings_win: Option<SettingsWindow>,
    /// The hosts editor and its backups window (AGT-04).
    ed: Option<edit::Ed>,
    bk: Option<edit::Bk>,
    quiet_timer: Timer,
    check_timer: Timer,
    menu_timer: Timer,
    /// INS-03 (ADR-0027): the executable this agent started from, and the watch over it.
    exe: Option<(PathBuf, Watch<ExeId>)>,
    exe_timer: Timer,
    /// Set when the watch asks for a restart: `run` starts the new executable after the loop.
    restart: bool,
    /// ADR-0028: the newer release found, if any; a request in flight; the check timer.
    update: Option<update::Version>,
    update_busy: bool,
    update_timer: Timer,
    /// ADR-0032: where the Update button's install is.
    install: Install,
}

/// The Update button's steps (ADR-0032 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Install {
    Idle,
    Downloading,
    /// The UAC prompt is up.
    Approving,
    /// msiexec runs; the new agent replaces this one (ADR-0027).
    Installing,
    Failed(InstallFail),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InstallFail {
    Download,
    /// The signature does not verify: nothing is installed.
    Signature,
    /// The writer did not take it.
    Start,
    /// Still this version 5 minutes after msiexec started.
    Unfinished,
}

/// How long the agent waits to be replaced after msiexec started (ADR-0032 §3).
const INSTALL_WAIT: Duration = Duration::from_secs(300);

/// ADR-0032 §2: download the package and its signature, check them here, then hand them to the
/// elevated writer, which checks them again (§3). Runs on its own thread.
fn run_install(v: hostspd_core::update::Version) {
    use hostspd_core::update as up;
    use hostspd_core::writer::{Code, Reply, Request};
    use hostspd_win::net;
    use hostspd_win::ui::writer;
    const UA: &str = concat!("HostsPolice/", env!("CARGO_PKG_VERSION"));
    let step = |s: Install| later(move |a| a.install_step(s));
    let fail = |f: InstallFail| step(Install::Failed(f));
    let got = net::download(&up::asset_path(v, true), UA, up::SIG_LEN)
        .ok()
        .and_then(|s| <[u8; up::SIG_LEN]>::try_from(s.as_slice()).ok())
        .and_then(|sig| {
            net::download(&up::asset_path(v, false), UA, up::MAX_MSI)
                .ok()
                .map(|msi| (sig, msi))
        });
    let Some((signature, msi)) = got else {
        return fail(InstallFail::Download);
    };
    // The agent's own check: a bad file never brings up UAC.
    let authentic = writer::sha256(&msi)
        .ok()
        .map(|h| up::manifest(v, &h))
        .is_some_and(|m| writer::verify_p256(&up::PUBLIC_KEY, &m, &signature) == Ok(true));
    if !authentic {
        return fail(InstallFail::Signature);
    }
    step(Install::Approving);
    let session = match writer::writer_path()
        .map_err(writer::Failure::Launch)
        .and_then(|p| writer::Session::start(&p))
    {
        Ok(s) => s,
        // The user's No: nothing changed.
        Err(writer::Failure::Cancelled) => return step(Install::Idle),
        Err(_) => return fail(InstallFail::Start),
    };
    let reply = session
        .send(&Request::InstallUpdate {
            version: v,
            signature,
            msi,
        })
        .and_then(|()| session.recv());
    match reply {
        Ok(Reply::Result {
            code: Code::UpdateStarted,
            ..
        }) => step(Install::Installing),
        Ok(Reply::Result {
            code: Code::BadSignature,
            ..
        }) => fail(InstallFail::Signature),
        Ok(Reply::Result { .. } | Reply::Backups(_)) | Err(_) => fail(InstallFail::Start),
    }
    let _ = session.wait(Duration::from_secs(10));
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Runs `f` on the state later, from the event loop (never inside another handler).
fn later(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        APP.with(|a| {
            if let Ok(mut a) = a.try_borrow_mut()
                && let Some(a) = a.as_mut()
            {
                f(a);
            }
        });
    });
}

fn hwnd(w: &slint::Window) -> isize {
    match w.window_handle().window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

/// Bottom-right of the primary work area, 12 px from its edges.
fn place_corner(w: &slint::Window) {
    let (_, _, right, bottom) = ui::work_area();
    let s = w.size();
    let m = (12.0 * w.scale_factor()) as i32;
    w.set_position(PhysicalPosition::new(
        right - s.width as i32 - m,
        bottom - s.height as i32 - m,
    ));
}

pub fn run(opts: Options) -> ExitCode {
    // One agent per session: a second start asks the first to show its history (or menu).
    let Some(instance) = ui::single_instance("hostspd-agent") else {
        ui::show_running(opts.show);
        return ExitCode::SUCCESS;
    };
    // ADR-0022: defaults if missing; defaults, a notice and the file kept if unreadable.
    let mut store = opts
        .settings
        .clone()
        .or_else(Store::default_path)
        .map(Store::new);
    let loaded = store.as_mut().map_or(Loaded::Missing, Store::load);
    let prefs = match loaded {
        Loaded::Read(s) => s,
        Loaded::Missing | Loaded::Unreadable => Settings::default(),
    };
    // `--lang`: this run only, never saved; picking a language in the window ends it.
    let forced = opts
        .spanish
        .map(|es| if es { Language::Es } else { Language::En });
    let t = language(forced.unwrap_or(prefs.language));
    // Creating a component initialises the Slint backend, which the pipe thread's wake-ups
    // need; the window itself is created only when shown.
    if TrayMenu::new().is_err() {
        return ExitCode::FAILURE;
    }
    let Ok(tray) = ui::Tray::new(|e| later(move |a| a.tray_event(e))) else {
        return ExitCode::FAILURE;
    };
    let link = link::start(pipe::NAME.into(), opts.service, || {
        later(App::drain);
    });
    let app = App {
        t,
        light: opts.light,
        view: View::new(),
        status: Status::new(0),
        start: Instant::now(),
        detections: 0,
        overflow_seen: 0,
        link,
        tray,
        tray_now: None,
        alert: None,
        notice: None,
        shown: None,
        menu: None,
        menu_was_front: false,
        history: None,
        filter: String::new(),
        prefs,
        forced,
        store,
        banner: if loaded == Loaded::Unreadable {
            Banner::Unreadable
        } else {
            Banner::None
        },
        settings_win: None,
        ed: None,
        bk: None,
        quiet_timer: Timer::default(),
        check_timer: Timer::default(),
        menu_timer: Timer::default(),
        exe: std::env::current_exe()
            .ok()
            .and_then(|p| exe_id(&p).map(|id| (p, Watch::new(id)))),
        exe_timer: Timer::default(),
        restart: false,
        update: None,
        update_busy: false,
        update_timer: Timer::default(),
        install: Install::Idle,
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    later(move |a| {
        if loaded == Loaded::Unreadable {
            a.status.settings_unreadable();
        }
        if a.prefs.alerts == Alerts::Native {
            // FX-19: the key must exist for Windows to show the toasts; earlier ones go (ADR-0022).
            let _ = ui::set_aumid(true, a.t.app_name);
            let _ = ui::clear_toasts();
        }
        a.refresh();
        a.exe_timer
            .start(slint::TimerMode::Repeated, upgrade::POLL, || {
                later(App::look_at_exe);
            });
        // ADR-0028 §1: first look 5 minutes after the start, then hourly (`update::due` keeps it
        // to one request a day).
        a.update_timer
            .start(slint::TimerMode::Repeated, Duration::from_secs(300), || {
                later(|a| {
                    a.update_timer.set_interval(Duration::from_secs(3600));
                    a.check_update();
                });
            });
    });
    let r = slint::run_event_loop_until_quit();
    // ADR-0022: native toasts do not outlive the agent in the notification centre.
    APP.with(|a| {
        if let Some(a) = a.borrow().as_ref()
            && a.prefs.alerts == Alerts::Native
        {
            let _ = ui::clear_toasts();
        }
    });
    // Drops the windows and removes the tray icon.
    let restart = APP
        .with(|a| a.borrow_mut().take())
        .and_then(|a| a.restart.then_some(a.exe));
    if let Some(Some((exe, _))) = restart {
        // The new agent must find the session's mutex free (ADR-0027).
        drop(instance);
        let args: Vec<String> = std::env::args().skip(1).collect();
        return match std::process::Command::new(exe)
            .args(upgrade::restart_args(&args))
            .spawn()
        {
            Ok(_) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if r.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// What identifies the file at a path (ADR-0027): its volume and file index, read through a
/// handle that only reads attributes, shares everything and is closed at once. Times and size are
/// not enough: NTFS tunnelling gives a new file of the same name the old creation time, and an
/// upgrade can keep the size and write time (LAB-014 run7).
type ExeId = u128;

fn exe_id(path: &std::path::Path) -> Option<ExeId> {
    hostspd_win::files::File::open_level(path)
        .and_then(|f| f.identity())
        .ok()
}

fn language(l: Language) -> &'static Text {
    let forced = match l {
        Language::Auto => None,
        Language::En => Some(false),
        Language::Es => Some(true),
    };
    text::pick(forced, ui::spanish_ui())
}

impl App {
    /// `--theme`: force the std-widgets palette; otherwise it follows the Windows app theme.
    fn theme(&self, p: Palette<'_>) {
        if let Some(light) = self.light {
            p.set_color_scheme(if light {
                slint::language::ColorScheme::Light
            } else {
                slint::language::ColorScheme::Dark
            });
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn drain(&mut self) {
        let now = self.now();
        for ev in self.link.drain() {
            match ev {
                Ev::Connected(instance) => {
                    if self.status.connected(instance) {
                        self.view.reset(Reset::ServiceRestart);
                    }
                }
                Ev::Resolution(r, process) => {
                    if r.class != Class::Unknown {
                        self.detections += 1;
                    }
                    let origin = Origin {
                        pid: r.pid,
                        process,
                        minute: ui::local_minute(),
                    };
                    self.view
                        .detect_from(&r.name, r.class, &r.addrs, origin, now);
                }
                Ev::Lost => self.status.lost(now, ui::local_minute()),
                Ev::Disconnected => self.status.disconnected(now),
                Ev::HostsChanged => self.hosts_changed(),
            }
        }
        let o = self.link.overflow();
        if o > self.overflow_seen {
            self.overflow_seen = o;
            self.status.lost(now, ui::local_minute());
        }
        self.refresh();
    }

    /// Brings every surface in line with the state.
    /// INS-03 (ADR-0027): one look at the executable; restart into a new one, exit if it is gone.
    fn look_at_exe(&mut self) {
        let now = self.now();
        // An open editor with nothing unsaved does not hold the restart (ADR-0027 §3).
        let hold = self.editor_holds();
        let Some((path, watch)) = self.exe.as_mut() else {
            return;
        };
        match watch.look(exe_id(path), hold, now) {
            upgrade::Action::Stay => {}
            upgrade::Action::Restart => {
                self.restart = true;
                let _ = slint::quit_event_loop();
            }
            upgrade::Action::Exit => {
                let _ = slint::quit_event_loop();
            }
        }
    }

    /// ADR-0028: at most one request a day, from a worker thread; a failure shows nothing.
    fn check_update(&mut self) {
        if !self.prefs.update_check || self.update_busy {
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if !update::due(self.prefs.update_checked, now) {
            return;
        }
        // Kept before the request, so a failure still counts (§1). An unreadable settings file
        // is not moved aside for this: the time then lives in memory only.
        self.prefs.update_checked = now;
        if let Some(st) = self.store.as_mut()
            && !st.keeps_original()
        {
            let _ = st.save(self.prefs);
        }
        self.update_busy = true;
        let spawned = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(|| {
                const VERSION: &str = env!("CARGO_PKG_VERSION");
                let found = hostspd_win::net::https_get(
                    update::API_HOST,
                    update::API_PATH,
                    concat!("HostsPolice/", env!("CARGO_PKG_VERSION")),
                    "application/vnd.github+json",
                    update::MAX_BODY,
                )
                .ok()
                .filter(|(status, _)| *status == 200)
                .and_then(|(_, body)| update::newer(VERSION, &body));
                later(move |a| {
                    a.update_busy = false;
                    if let Some(v) = found {
                        a.update = Some(v);
                        a.refresh();
                    }
                });
            });
        if spawned.is_err() {
            self.update_busy = false;
        }
    }

    /// The Update button (ADR-0032 §2): one install at a time; a failed one can be retried.
    fn start_install(&mut self) {
        let Some(v) = self.update.and_then(update::Version::release) else {
            return;
        };
        if !matches!(self.install, Install::Idle | Install::Failed(_)) {
            return;
        }
        self.install = Install::Downloading;
        let spawned = std::thread::Builder::new()
            .name("update-install".into())
            .spawn(move || run_install(v));
        if spawned.is_err() {
            self.install = Install::Failed(InstallFail::Start);
        }
        self.update_menu(self.now());
    }

    fn install_step(&mut self, s: Install) {
        self.install = s;
        if s == Install::Installing {
            Timer::single_shot(INSTALL_WAIT, || {
                later(|a| {
                    if a.install == Install::Installing {
                        a.install_step(Install::Failed(InstallFail::Unfinished));
                    }
                });
            });
        }
        self.update_menu(self.now());
    }

    fn refresh(&mut self) {
        let now = self.now();
        self.status.tick(now);
        self.update_tray(now);
        self.update_popup(false);
        self.update_menu(now);
        self.update_history();
        match self.status.next_check(now) {
            Some(at) => self.check_timer.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(at.saturating_sub(now).max(1)),
                || later(App::refresh),
            ),
            None => self.check_timer.stop(),
        }
    }

    fn summary_text(&self, now: u64) -> (String, String, bool) {
        let t = self.t;
        match self.status.summary(now, self.view.global_mute()) {
            Summary::Connecting => (
                t.status_unavailable.into(),
                t.status_connecting.into(),
                true,
            ),
            Summary::Unavailable => (
                t.status_unavailable.into(),
                t.status_reconnecting.into(),
                true,
            ),
            Summary::Missing { minute } => (
                t.status_missing.into(),
                text::fill(t.status_missing_detail, 0, minute),
                true,
            ),
            Summary::Muted => (t.status_muted.into(), t.status_muted_detail.into(), false),
            Summary::Monitoring => (
                t.status_monitoring.into(),
                if self.detections == 1 {
                    t.status_detection_one.into()
                } else {
                    text::fill(t.status_detections, self.detections, 0)
                },
                false,
            ),
        }
    }

    fn update_tray(&mut self, now: u64) {
        let icon = self.status.icon(now, self.view.global_mute());
        let (title, _, _) = self.summary_text(now);
        let tip = format!("{} — {title}", self.t.app_name);
        let light = ui::light_taskbar();
        let want = (icon, tip, light);
        if self.tray_now.as_ref() != Some(&want) {
            let ui_icon = match icon {
                state::Icon::Active => ui::Icon::Active,
                state::Icon::Muted => ui::Icon::Muted,
                state::Icon::Degraded => ui::Icon::Degraded,
            };
            self.tray.set(ui_icon, &want.1);
            self.tray_now = Some(want);
        }
    }

    /// F-12, F-17: one card at a time; a new card waits while Windows says the user is busy.
    /// `asked`: the user clicked the tray icon, so show even if quiet.
    fn update_popup(&mut self, asked: bool) {
        if self.status.notice().is_none() {
            self.toast_alerts();
        }
        let want = match (self.status.notice(), self.view.popup()) {
            (Some(n), _) => Some(Shown::Notice(n)),
            (None, Some(a)) => Some(Shown::Alert(a.name.clone())),
            (None, None) => None,
        };
        let Some(want) = want else {
            self.hide_popups();
            self.quiet_timer.stop();
            return;
        };
        let changing_card =
            self.shown.as_ref().map(std::mem::discriminant) != Some(std::mem::discriminant(&want));
        if (self.shown.is_none() || changing_card) && !asked && ui::quiet() {
            self.hide_popups();
            if !self.quiet_timer.running() {
                self.quiet_timer
                    .start(slint::TimerMode::Repeated, QUIET_POLL, || {
                        later(|a| a.update_popup(false));
                    });
            }
            return;
        }
        self.quiet_timer.stop();
        match &want {
            Shown::Notice(n) => self.show_notice(*n),
            Shown::Alert(_) => self.show_alert(),
        }
        self.shown = Some(want);
    }

    /// Native mode (ADR-0022): each queued alert becomes a Windows toast and leaves the queue;
    /// Windows applies Do Not Disturb. A toast that fails falls back to the card: never silent.
    fn toast_alerts(&mut self) {
        if self.prefs.alerts != Alerts::Native {
            return;
        }
        while let Some(a) = self.view.popup() {
            let t = self.t;
            let badge = if matches!(a.class, Class::Confirmed(_)) {
                t.badge_confirmed
            } else {
                t.badge_inferred
            };
            let host = if a.count > 1 {
                format!("{} ×{}", a.name, a.count)
            } else {
                a.name.clone()
            };
            let process = a
                .origin
                .process
                .clone()
                .unwrap_or_else(|| t.process_unknown.into());
            let mut detail = first_addr(&a.addrs);
            let extra = extra_addrs(t, &a.addrs);
            if !extra.is_empty() {
                detail = format!("{detail} {extra}");
            }
            let xml = text::toast_xml(
                badge,
                &host,
                &format!("{detail} · {process}"),
                self.prefs.sound,
            );
            if ui::toast(&xml).is_err() {
                return;
            }
            self.view.dismiss();
        }
    }

    fn hide_popups(&mut self) {
        if let Some((p, _)) = &self.alert {
            let _ = p.hide();
        }
        if let Some((p, _)) = &self.notice {
            let _ = p.hide();
        }
        self.shown = None;
    }

    fn show_alert(&mut self) {
        let Some(a) = self.view.popup().cloned() else {
            return;
        };
        if let Some((p, _)) = &self.notice {
            let _ = p.hide();
        }
        let dpi = ui::primary_dpi();
        let fresh = !matches!(self.shown, Some(Shown::Alert(_)));
        if fresh && self.alert.as_ref().is_none_or(|(_, d)| *d != dpi) {
            // ADR-0019: created when shown, at the DPI of its monitor.
            let Ok(p) = AlertPopup::new() else { return };
            self.theme(p.global::<Palette>());
            p.on_dismiss(|| {
                later(|a| {
                    a.view.dismiss();
                    a.refresh();
                });
            });
            p.on_mute(|i| {
                later(move |a| {
                    let len = DURATIONS
                        .get(usize::try_from(i).unwrap_or(1))
                        .copied()
                        .unwrap_or(MuteFor::Min15);
                    a.mute_current(len);
                });
            });
            p.on_mute_session(|| later(|a| a.mute_current(MuteFor::Session)));
            p.window().on_close_requested(|| {
                later(|a| {
                    a.view.dismiss();
                    a.refresh();
                });
                CloseRequestResponse::KeepWindowShown
            });
            self.alert = Some((p, dpi));
        }
        let Some((p, _)) = &self.alert else { return };
        let t = self.t;
        let confirmed = matches!(a.class, Class::Confirmed(_));
        let badge = if confirmed {
            t.badge_confirmed
        } else {
            t.badge_inferred
        };
        p.set_t(t.to_slint());
        p.set_window_title(format!("{} — {badge}: {}", t.app_name, a.name).into());
        p.set_confirmed(confirmed);
        p.set_host(a.name.clone().into());
        p.set_count(i32::try_from(a.count).unwrap_or(i32::MAX));
        p.set_addr(first_addr(&a.addrs).into());
        p.set_extra(extra_addrs(t, &a.addrs).into());
        p.set_process(a.origin.process.clone().unwrap_or_default().into());
        p.set_pid(i32::try_from(a.origin.pid).unwrap_or(0));
        if fresh {
            // Not focused here: a card appears without taking the keyboard from the user's
            // window, so a focus ring would be wrong. The tray icon (Enter) focuses it.
            show_card(p.window());
            if self.prefs.sound {
                ui::alert_sound();
            }
        } else {
            later_place();
        }
    }

    fn show_notice(&mut self, n: Notice) {
        if let Some((p, _)) = &self.alert {
            let _ = p.hide();
        }
        let dpi = ui::primary_dpi();
        let fresh = self.shown != Some(Shown::Notice(n));
        if fresh && self.notice.as_ref().is_none_or(|(_, d)| *d != dpi) {
            let Ok(p) = NoticePopup::new() else { return };
            self.theme(p.global::<Palette>());
            p.on_dismiss(|| {
                later(|a| {
                    a.status.dismiss_notice();
                    a.refresh();
                });
            });
            p.window().on_close_requested(|| {
                later(|a| {
                    a.status.dismiss_notice();
                    a.refresh();
                });
                CloseRequestResponse::KeepWindowShown
            });
            self.notice = Some((p, dpi));
        }
        let Some((p, _)) = &self.notice else { return };
        let t = self.t;
        let (badge, body) = match n {
            Notice::ServiceDown => (t.notice_down_badge.to_string(), t.notice_down_body.into()),
            Notice::Lost { minute } => (
                t.notice_lost_badge.to_string(),
                text::fill(t.notice_lost_body, 0, minute),
            ),
            Notice::Settings => (
                t.set_unreadable_title.to_string(),
                t.set_unreadable_body.into(),
            ),
        };
        p.set_t(t.to_slint());
        p.set_window_title(format!("{} — {badge}", t.app_name).into());
        p.set_badge(badge.into());
        p.set_body(body.into());
        if fresh {
            // Not focused here: a card appears without taking the keyboard from the user's
            // window, so a focus ring would be wrong. The tray icon (Enter) focuses it.
            show_card(p.window());
        }
    }

    fn mute_current(&mut self, len: MuteFor) {
        if let Some(Shown::Alert(name)) = self.shown.clone() {
            let now = self.now();
            if !self.view.mute(&name, len, now) {
                // MAX_MUTES held: close it at least; it may come back (F-14).
                self.view.dismiss();
            }
        }
        self.refresh();
    }

    fn tray_event(&mut self, e: ui::TrayEvent) {
        match e {
            ui::TrayEvent::Select => {
                // A card the quiet state held back, or the visible one, gets the keyboard;
                // otherwise the menu opens.
                if self.status.notice().is_some() || self.view.popup().is_some() {
                    self.update_popup(true);
                    let w = match &self.shown {
                        Some(Shown::Alert(_)) => self.alert.as_ref().map(|(p, _)| {
                            p.invoke_focus_first();
                            hwnd(p.window())
                        }),
                        Some(Shown::Notice(_)) => self.notice.as_ref().map(|(p, _)| {
                            p.invoke_focus_first();
                            hwnd(p.window())
                        }),
                        None => None,
                    };
                    if let Some(w) = w {
                        ui::activate(w);
                    }
                } else {
                    self.open_menu_in_corner();
                }
            }
            ui::TrayEvent::Menu { x, y } => self.open_menu(x, y),
            ui::TrayEvent::Lock => {
                self.view.reset(Reset::Lock);
                self.refresh();
            }
            ui::TrayEvent::Suspend => {
                self.view.reset(Reset::Suspend);
                self.refresh();
            }
            ui::TrayEvent::Show(ui::Surface::History) => self.open_history(),
            ui::TrayEvent::Show(ui::Surface::Menu) => {
                self.open_menu_in_corner();
            }
            ui::TrayEvent::Show(ui::Surface::Settings) => self.open_settings(),
            ui::TrayEvent::Show(ui::Surface::Editor) => self.open_editor(),
            ui::TrayEvent::Settings => {
                let now = self.now();
                self.update_tray(now);
            }
        }
    }

    /// The menu without a click point (keyboard, second start): bottom-right, 12 px in.
    fn open_menu_in_corner(&mut self) {
        let (_, _, r, b) = ui::work_area();
        let m = (12 * ui::primary_dpi() / 96) as i32;
        self.open_menu(r - m, b - m);
    }

    fn open_menu(&mut self, x: i32, y: i32) {
        let dpi = ui::primary_dpi();
        let visible = self.menu_timer.running();
        if !visible && self.menu.as_ref().is_none_or(|(_, d)| *d != dpi) {
            let Ok(m) = TrayMenu::new() else { return };
            self.theme(m.global::<Palette>());
            m.on_history(|| {
                later(|a| {
                    a.close_menu();
                    a.open_history();
                });
            });
            m.on_settings(|| {
                later(|a| {
                    a.close_menu();
                    a.open_settings();
                });
            });
            m.on_editor(|| {
                later(|a| {
                    a.close_menu();
                    a.open_editor();
                });
            });
            m.on_install_update(|| later(App::start_install));
            m.on_open_releases(|| {
                later(|a| {
                    a.close_menu();
                    let _ = ui::open_url(update::RELEASES_URL);
                });
            });
            m.on_toggle_mute(|| {
                later(|a| {
                    let on = !a.view.global_mute();
                    a.view.set_global_mute(on);
                    a.close_menu();
                    a.refresh();
                });
            });
            m.on_quit(|| {
                later(|a| {
                    a.close_menu();
                    a.quit_asked();
                });
            });
            m.on_close_requested(|| later(App::close_menu));
            m.window().on_close_requested(|| {
                later(App::close_menu);
                CloseRequestResponse::KeepWindowShown
            });
            self.menu = Some((m, dpi));
        }
        let now = self.now();
        self.update_menu(now);
        let Some((m, _)) = &self.menu else { return };
        let _ = m.show();
        self.place_menu(x, y);
        // Again once the native window exists (see `show_card`).
        Timer::single_shot(Duration::from_millis(60), move || {
            later(move |a| a.place_menu(x, y))
        });
        self.menu_was_front = false;
        // Closes when another window takes the keyboard (click outside), like a menu.
        self.menu_timer
            .start(slint::TimerMode::Repeated, MENU_POLL, || {
                later(|a| {
                    let Some((m, _)) = &a.menu else { return };
                    let front = ui::foreground() == hwnd(m.window());
                    if front {
                        a.menu_was_front = true;
                    } else if a.menu_was_front {
                        a.close_menu();
                    }
                });
            });
        // If it never got the keyboard, it still closes after a while.
        Timer::single_shot(Duration::from_secs(10), || {
            later(|a| {
                if !a.menu_was_front {
                    a.close_menu();
                }
            });
        });
    }

    /// Tool-window style, bottom-right corner at the click (inside the work area), keyboard.
    fn place_menu(&self, x: i32, y: i32) {
        let Some((m, _)) = &self.menu else { return };
        let h = hwnd(m.window());
        ui::style_tool_window(h);
        let (l, t, r, b) = ui::work_area();
        let s = m.window().size();
        let (w, hh) = (s.width as i32, s.height as i32);
        let px = (x - w).clamp(l, (r - w).max(l));
        let py = (y - hh).clamp(t, (b - hh).max(t));
        m.window().set_position(PhysicalPosition::new(px, py));
        ui::activate(h);
        m.invoke_focus_first();
    }

    fn close_menu(&mut self) {
        self.menu_timer.stop();
        if let Some((m, _)) = &self.menu {
            let _ = m.hide();
        }
    }

    fn update_menu(&self, now: u64) {
        let Some((m, _)) = &self.menu else { return };
        let (title, detail, warn) = self.summary_text(now);
        m.set_t(self.t.to_slint());
        m.set_status_title(title.into());
        m.set_status_detail(detail.into());
        m.set_status_warn(warn);
        m.set_global_mute(self.view.global_mute());
        m.set_update_version(
            self.update
                .map(|v| v.to_string())
                .unwrap_or_default()
                .into(),
        );
        // ADR-0032: the button only for a release (a preview has no signed package).
        let t = &self.t;
        let (step, error) = match self.install {
            Install::Idle => ("", ""),
            Install::Downloading => (t.upd_downloading, ""),
            Install::Approving => (t.upd_approving, ""),
            Install::Installing => (t.upd_installing, ""),
            Install::Failed(f) => (
                "",
                match f {
                    InstallFail::Download => t.upd_fail_download,
                    InstallFail::Signature => t.upd_fail_signature,
                    InstallFail::Start => t.upd_fail_start,
                    InstallFail::Unfinished => t.upd_fail_unfinished,
                },
            ),
        };
        m.set_update_installable(self.update.and_then(update::Version::release).is_some());
        m.set_update_step(step.into());
        m.set_update_error(error.into());
    }

    fn open_history(&mut self) {
        if let Some(h) = &self.history {
            let _ = h.show();
            ui::activate(hwnd(h.window()));
            return;
        }
        let Ok(h) = History::new() else { return };
        self.theme(h.global::<Palette>());
        h.set_t(self.t.to_slint());
        h.set_window_title(format!("{} — {}", self.t.app_name, self.t.history_title).into());
        h.on_filter_edited(|s| {
            let s = s.to_string();
            later(move |a| {
                a.filter = s;
                a.update_history();
            });
        });
        h.on_clear(|| {
            later(|a| {
                a.view.clear_history();
                a.update_history();
            });
        });
        // Closed means gone: no focused text field stays behind (ADR-0019 idle rule).
        h.on_close_requested(|| later(App::close_history));
        h.window().on_close_requested(|| {
            later(App::close_history);
            CloseRequestResponse::HideWindow
        });
        self.filter.clear();
        self.history = Some(h);
        self.update_history();
        if let Some(h) = &self.history {
            let _ = h.show();
            self.frame_history();
            // Again once the native window exists (see `show_card`).
            Timer::single_shot(Duration::from_millis(60), || later(|a| a.frame_history()));
        }
    }

    /// Title bar in the Slint theme's colours, keyboard to the filter box.
    fn frame_history(&self) {
        if let Some(h) = &self.history {
            let w = hwnd(h.window());
            ui::style_frame(w, h.global::<Theme>().get_dark());
            ui::activate(w);
            h.invoke_focus_first();
        }
    }

    fn close_history(&mut self) {
        if let Some(h) = self.history.take() {
            h.invoke_unfocus();
            let _ = h.hide();
        }
    }

    fn update_history(&self) {
        let Some(h) = &self.history else { return };
        let t = self.t;
        let needle = self.filter.to_lowercase();
        let rows: Vec<Row> = self
            .view
            .history()
            .rev()
            .filter(|e| needle.is_empty() || e.name.to_lowercase().contains(&needle))
            .map(|e| {
                let confirmed = matches!(e.class, Class::Confirmed(_));
                let time = text::clock(e.origin.minute);
                let mut addr = first_addr(&e.addrs);
                if e.addrs.len() > 1 {
                    addr = format!("{addr} +{}", e.addrs.len() - 1);
                }
                let process = e.origin.process.clone().unwrap_or_else(|| "—".into());
                let class = if confirmed { t.confirmed } else { t.inferred };
                Row {
                    label: format!("{time} {} {addr} {process} {class}", e.name).into(),
                    time: time.into(),
                    host: e.name.clone().into(),
                    addr: addr.into(),
                    process: process.into(),
                    confirmed,
                }
            })
            .collect();
        h.set_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    }
}

impl App {
    fn open_settings(&mut self) {
        if let Some(w) = &self.settings_win {
            let _ = w.show();
            ui::activate(hwnd(w.window()));
            return;
        }
        let Ok(w) = SettingsWindow::new() else { return };
        self.theme(w.global::<Palette>());
        w.on_language_picked(|i| {
            later(move |a| {
                let l = match i {
                    1 => Language::En,
                    2 => Language::Es,
                    _ => Language::Auto,
                };
                a.forced = None;
                a.change(|s| s.language = l);
            });
        });
        w.on_native_picked(|native| {
            later(move |a| {
                let k = if native {
                    Alerts::Native
                } else {
                    Alerts::Popup
                };
                a.change(|s| s.alerts = k);
            });
        });
        w.on_sound_toggled(|on| later(move |a| a.change(|s| s.sound = on)));
        w.on_update_check_toggled(|on| later(move |a| a.change(|s| s.update_check = on)));
        w.on_start_toggled(|on| {
            later(move |a| {
                if ui::set_run_at_sign_in(on).is_err() {
                    a.banner = Banner::SaveFailed;
                }
                a.update_settings();
            });
        });
        w.on_close_requested(|| later(App::close_settings));
        w.window().on_close_requested(|| {
            later(App::close_settings);
            CloseRequestResponse::HideWindow
        });
        self.settings_win = Some(w);
        self.update_settings();
        if let Some(w) = &self.settings_win {
            let _ = w.show();
            self.frame_settings();
            // Again once the native window exists (see `show_card`).
            Timer::single_shot(Duration::from_millis(60), || later(|a| a.frame_settings()));
        }
    }

    fn frame_settings(&self) {
        if let Some(w) = &self.settings_win {
            let h = hwnd(w.window());
            ui::style_frame(h, w.global::<Theme>().get_dark());
            ui::no_maximize(h);
            ui::activate(h);
            w.invoke_focus_first();
        }
    }

    fn close_settings(&mut self) {
        if let Some(w) = self.settings_win.take() {
            let _ = w.hide();
        }
    }

    fn update_settings(&self) {
        let Some(w) = &self.settings_win else { return };
        let t = self.t;
        w.set_t(t.to_slint());
        w.set_window_title(format!("{} — {}", t.app_name, t.settings_title).into());
        w.set_language(match self.forced.unwrap_or(self.prefs.language) {
            Language::Auto => 0,
            Language::En => 1,
            Language::Es => 2,
        });
        w.set_native(self.prefs.alerts == Alerts::Native);
        w.set_sound(self.prefs.sound);
        w.set_update_check(self.prefs.update_check);
        // The `Run` value is the truth; the file never holds it (it would be a path).
        w.set_start(ui::run_at_sign_in());
        let (title, body) = match self.banner {
            Banner::None => ("", ""),
            Banner::Unreadable => (t.set_unreadable_title, t.set_unreadable_body),
            Banner::SaveFailed => (t.set_save_failed, ""),
        };
        w.set_banner_title(title.into());
        w.set_banner_body(body.into());
    }

    /// Applies a preference at once and saves it (ADR-0022).
    fn change(&mut self, f: impl FnOnce(&mut Settings)) {
        let old = self.prefs;
        f(&mut self.prefs);
        let t = language(self.forced.unwrap_or(self.prefs.language));
        if self.prefs == old && std::ptr::eq(t, self.t) {
            return;
        }
        if self.prefs.alerts != old.alerts {
            let native = self.prefs.alerts == Alerts::Native;
            let _ = ui::set_aumid(native, self.t.app_name);
            if !native {
                let _ = ui::clear_toasts();
            }
        }
        if !std::ptr::eq(t, self.t) {
            self.t = t;
            if let Some(h) = &self.history {
                h.set_t(self.t.to_slint());
                h.set_window_title(
                    format!("{} — {}", self.t.app_name, self.t.history_title).into(),
                );
            }
        }
        self.banner = match self.store.as_mut().map(|st| st.save(self.prefs)) {
            Some(Ok(_)) => Banner::None,
            Some(Err(_)) | None => Banner::SaveFailed,
        };
        self.update_settings();
        self.update_editor();
        self.update_backups();
        // The tray tip, menu and cards follow the language; a queued alert follows the mode.
        self.tray_now = None;
        self.refresh();
    }
}

/// Shows a card at the bottom-right corner as a tool window with rounded corners. Slint creates
/// the native window, and gives it its scaled size, only once the event loop runs, so style and
/// place are applied again a moment later (seen on the lab: without it the card kept a taskbar
/// button and, placed by its unscaled size, ran off the right edge at 125 %).
fn show_card(w: &slint::Window) {
    let _ = w.show();
    ui::style_tool_window(hwnd(w));
    place_corner(w);
    later_place();
}

fn later_place() {
    Timer::single_shot(Duration::from_millis(60), || {
        later(|a| {
            let w = match &a.shown {
                Some(Shown::Alert(_)) => a.alert.as_ref().map(|(p, _)| p.window()),
                Some(Shown::Notice(_)) => a.notice.as_ref().map(|(p, _)| p.window()),
                None => None,
            };
            if let Some(w) = w {
                ui::style_tool_window(hwnd(w));
                place_corner(w);
            }
        });
    });
}

fn first_addr(addrs: &[IpAddr]) -> String {
    addrs.first().map(ToString::to_string).unwrap_or_default()
}

fn extra_addrs(t: &Text, addrs: &[IpAddr]) -> String {
    match addrs.len() {
        0 | 1 => String::new(),
        n => text::fill(t.more_addresses, (n - 1) as u64, 0),
    }
}
