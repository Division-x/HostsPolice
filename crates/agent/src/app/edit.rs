//! The hosts editor and the backups window (AGT-04, design DES-01, ADR-0023).
//!
//! - `hosts` is read as the signed-in user, read-only (OD-18); edits live only in memory
//!   ([`Editor`], invariant 6) until a save.
//! - Every save and the backups list run the elevated writer on a worker thread
//!   ([`run_job`]): `Session::start` blocks while Windows shows the approval prompt, and the
//!   window must keep painting meanwhile. One writer at a time: its pipe name is per agent.
//! - The writer's answer is shown as one banner per result; a `Conflict` re-reads the file and
//!   shows what another program changed (F-35); `HostsChanged` from the service does the same
//!   when there are unsaved edits, and reloads otherwise.
use super::{
    App, BackupsWindow, BkRow, DiffLine, EdRow, EditorWindow, Palette, Theme, hwnd, later,
};
use crate::text::{self, Banner, Tone};
use hostspd_core::editor::{self, Editor, Field, Outcome, Side};
use hostspd_core::writer::{Backup, Hash, Reply, Request};
use hostspd_win::ui::{self, writer};
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, Timer, VecModel};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::time::Duration;

/// How long a listed writer waits for a restore; the writer itself waits 300 s (ADR-0023).
const LIST_WAIT: Duration = Duration::from_secs(290);
/// Lines of an external change shown in the conflict dialog.
const DIFF_SHOWN: usize = 200;

/// What the user asked the writer for.
enum Job {
    Save { expected: Hash, content: Vec<u8> },
    List { expected: Hash },
}

/// What the worker reports back to the UI thread.
enum Done {
    Outcome(Outcome),
    /// The list, and where to send the backup to restore.
    Backups(Vec<Backup>, SyncSender<u64>),
    /// The listed writer was released without a restore.
    ListEnded,
}

/// What follows a save that put the content in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    Nothing,
    Close,
    Quit,
}

/// Sheets over the editor (`EditorWindow.sheet`).
const SHEET_NONE: i32 = 0;
const SHEET_WAIT: i32 = 1;
const SHEET_CLOSE: i32 = 2;
const SHEET_CONFLICT: i32 = 3;

pub(super) struct Ed {
    win: EditorWindow,
    rows: Rc<VecModel<EdRow>>,
    model: Editor,
    shown: Vec<usize>,
    filter: String,
    editing: Option<usize>,
    banner: Option<Banner>,
    defender: bool,
    /// A writer runs (save, list or restore).
    busy: bool,
    sheet: i32,
    /// The file on disk when it no longer matches what was loaded (conflict dialog).
    disk: Option<Vec<u8>>,
    /// The content sent with the save in flight.
    sent: Option<Vec<u8>>,
    after: After,
    /// The writer in flight restores a backup (its `Saved` reads "Backup restored").
    restoring: bool,
    /// Unreadable or over 4 MB: shown, not editable.
    notice: String,
}

pub(super) struct Bk {
    win: BackupsWindow,
    list: Vec<Backup>,
    restore: Option<SyncSender<u64>>,
    confirm: Option<usize>,
}

fn run_job(job: Job) {
    let done = |d: Done| later(move |a| a.job_done(d));
    let Ok(path) = writer::writer_path() else {
        return done(Done::Outcome(Outcome::NotStarted));
    };
    let session = match writer::Session::start(&path) {
        Ok(s) => s,
        Err(writer::Failure::Cancelled) => return done(Done::Outcome(Outcome::Cancelled)),
        Err(_) => return done(Done::Outcome(Outcome::NotStarted)),
    };
    let result = |s: &writer::Session| match s.recv() {
        Ok(Reply::Result { code, detail }) => Outcome::from_code(code, detail),
        Ok(Reply::Backups(_)) | Err(_) => Outcome::Unknown,
    };
    match job {
        Job::Save { expected, content } => {
            let o = match session.send(&Request::Save { expected, content }) {
                Ok(()) => result(&session),
                Err(_) => Outcome::Unknown,
            };
            done(Done::Outcome(o));
        }
        Job::List { expected } => {
            let list = match session
                .send(&Request::ListBackups)
                .and_then(|()| session.recv())
            {
                Ok(Reply::Backups(list)) => list,
                Ok(Reply::Result { .. }) | Err(_) => return done(Done::Outcome(Outcome::Unknown)),
            };
            let (tx, rx) = sync_channel(1);
            done(Done::Backups(list, tx));
            match rx.recv_timeout(LIST_WAIT) {
                Ok(backup) => {
                    let o = match session.send(&Request::Restore { backup, expected }) {
                        Ok(()) => result(&session),
                        Err(_) => Outcome::Unknown,
                    };
                    done(Done::Outcome(o));
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    done(Done::ListEnded);
                }
            }
        }
    }
    let _ = session.wait(Duration::from_secs(10));
}

fn start(job: Job) -> bool {
    std::thread::Builder::new()
        .name("writer".into())
        .spawn(move || run_job(job))
        .is_ok()
}

fn hash(bytes: &[u8]) -> Option<Hash> {
    writer::sha256(bytes).ok()
}

fn tone(t: Tone) -> i32 {
    match t {
        Tone::Ok => 1,
        Tone::Warn => 2,
        Tone::Err => 3,
    }
}

/// The file now: `Ok(bytes)`, or the notice that replaces the table.
fn read(t: &text::Text) -> Result<Vec<u8>, String> {
    match writer::read_hosts() {
        Ok(Some(b)) => Ok(b),
        Ok(None) => Err(t.ed_too_large.into()),
        Err(e) => {
            let code = match e {
                hostspd_win::Error::Win32 { code, .. } => code,
                hostspd_win::Error::Name
                | hostspd_win::Error::Thread
                | hostspd_win::Error::NotService => 0,
            };
            Err(text::put(t.ed_read_failed, &[("n", &code.to_string())]))
        }
    }
}

impl App {
    pub(super) fn open_editor(&mut self) {
        if let Some(e) = &self.ed {
            let _ = e.win.show();
            ui::activate(hwnd(e.win.window()));
            return;
        }
        let Ok(w) = EditorWindow::new() else { return };
        self.theme(w.global::<Palette>());
        let rows = Rc::new(VecModel::default());
        w.set_rows(ModelRc::from(rows.clone()));
        w.on_filter_edited(|s| {
            let s = s.to_string();
            later(move |a| a.ed_with(|e, _| e.filter = s))
        });
        w.on_toggle(|i| later(move |a| a.ed_with(|e, _| e.model.toggle(idx(i)))));
        w.on_edit(|i| later(move |a| a.ed_with(|e, _| e.editing = Some(idx(i)))));
        w.on_edit_done(|| later(|a| a.ed_with(|e, _| e.editing = None)));
        w.on_field_edited(|i, f, s| {
            let s = s.to_string();
            later(move |a| {
                a.ed_with(|e, _| {
                    let i = idx(i);
                    if let Some(mut d) = e.model.draft(i).cloned() {
                        match f {
                            1 => d.addr = s,
                            2 => d.names = s,
                            _ => d.comment = s,
                        }
                        e.model.set(i, d);
                    }
                })
            });
        });
        w.on_add(|| {
            later(|a| {
                a.ed_with(|e, _| {
                    e.filter.clear();
                    e.win.set_filter("".into());
                    e.editing = Some(e.model.add());
                })
            })
        });
        w.on_duplicate(|i| later(move |a| a.ed_with(|e, _| e.editing = e.model.duplicate(idx(i)))));
        w.on_delete(|i| {
            later(move |a| {
                a.ed_with(|e, _| {
                    e.model.delete(idx(i));
                    e.editing = None;
                })
            })
        });
        w.on_discard(|| {
            later(|a| {
                a.ed_with(|e, _| {
                    e.model.discard();
                    e.editing = None;
                })
            })
        });
        w.on_save(|| later(|a| a.save(After::Nothing, false)));
        w.on_backups(|| later(App::list_backups));
        w.on_banner_close(|| later(|a| a.ed_with(|e, _| e.banner = None)));
        w.on_banner_action(|| {
            later(|a| {
                let retry =
                    a.ed.as_ref()
                        .and_then(|e| e.banner.as_ref())
                        .is_some_and(|b| b.retry);
                if retry {
                    a.save(After::Nothing, false);
                } else {
                    a.list_backups();
                }
            })
        });
        w.on_close_requested(|| later(App::close_editor_asked));
        w.window().on_close_requested(|| {
            later(App::close_editor_asked);
            CloseRequestResponse::KeepWindowShown
        });
        w.on_close_choice(|c| {
            later(move |a| {
                let after = a.ed.as_ref().map_or(After::Close, |e| e.after);
                a.ed_with(|e, _| e.sheet = SHEET_NONE);
                match c {
                    1 => a.close_editor(after),
                    2 => a.save(after, false),
                    _ => a.ed_with(|e, _| e.after = After::Nothing),
                }
            })
        });
        w.on_conflict_choice(|c| {
            later(move |a| match c {
                1 => a.ed_with(|e, _| {
                    if let Some(b) = e.disk.take() {
                        e.model = Editor::load(b);
                    }
                    e.sheet = SHEET_NONE;
                    e.editing = None;
                }),
                2 => a.save(After::Nothing, true),
                _ => a.ed_with(|e, _| e.sheet = SHEET_NONE),
            })
        });
        let (model, notice) = match read(self.t) {
            Ok(b) => (Editor::load(b), String::new()),
            Err(n) => (Editor::load(Vec::new()), n),
        };
        self.ed = Some(Ed {
            win: w,
            rows,
            model,
            shown: Vec::new(),
            filter: String::new(),
            editing: None,
            banner: None,
            defender: false,
            busy: false,
            sheet: SHEET_NONE,
            disk: None,
            sent: None,
            after: After::Nothing,
            restoring: false,
            notice,
        });
        self.update_editor();
        if let Some(e) = &self.ed {
            let _ = e.win.show();
            self.frame_editor();
            // Again once the native window exists (see `show_card`).
            Timer::single_shot(Duration::from_millis(60), || later(|a| a.frame_editor()));
        }
    }

    fn frame_editor(&self) {
        if let Some(e) = &self.ed {
            let w = hwnd(e.win.window());
            ui::style_frame(w, e.win.global::<Theme>().get_dark());
            ui::activate(w);
            e.win.invoke_focus_first();
        }
    }

    /// Runs `f` on the editor, then brings the window in line with it.
    fn ed_with(&mut self, f: impl FnOnce(&mut Ed, &'static text::Text)) {
        let t = self.t;
        if let Some(e) = self.ed.as_mut() {
            f(e, t);
        }
        self.update_editor();
    }

    pub(super) fn update_editor(&mut self) {
        let t = self.t;
        let listing = self.bk.as_ref().is_some_and(|b| b.restore.is_some());
        let Some(e) = self.ed.as_mut() else { return };
        let w = &e.win;
        w.set_t(t.to_slint());
        w.set_window_title(
            format!(
                "{} — {}{}",
                t.app_name,
                t.ed_title,
                if e.model.changes() > 0 { " •" } else { "" }
            )
            .into(),
        );
        w.set_path(
            writer::hosts_path()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
                .into(),
        );
        let issues: HashMap<usize, editor::Issue> = e.model.issues().into_iter().collect();
        let shown = e.model.visible(&e.filter);
        let row = |i: usize| -> EdRow {
            let d = e.model.draft(i).cloned().unwrap_or_default();
            let issue = issues.get(&i);
            let changed = e.model.changed(i);
            let msg = issue
                .map(|x| text::issue(t, x, d.addr.trim()))
                .unwrap_or_default();
            EdRow {
                index: i32::try_from(i).unwrap_or(-1),
                enabled: d.enabled,
                label: format!(
                    "{}: {}. {} {} {} {msg}",
                    t.ed_col_enabled,
                    if d.enabled { t.on } else { t.off },
                    d.addr,
                    d.names,
                    d.comment
                )
                .into(),
                addr: d.addr.into(),
                names: d.names.into(),
                comment: d.comment.into(),
                changed,
                issue_field: match issue.map(editor::Issue::field) {
                    None => 0,
                    Some(Field::Address) => 1,
                    Some(Field::Names) => 2,
                    Some(Field::Comment) => 3,
                },
                issue: msg.into(),
                blocks: issue.is_some_and(|x| x.blocks() && changed),
            }
        };
        // In place when the same rows are shown, so the field being typed in keeps its focus.
        if shown == e.shown {
            for (k, &i) in shown.iter().enumerate() {
                let r = row(i);
                if e.rows.row_data(k).as_ref() != Some(&r) {
                    e.rows.set_row_data(k, r);
                }
            }
        } else {
            e.rows
                .set_vec(shown.iter().map(|&i| row(i)).collect::<Vec<_>>());
            e.shown = shown;
        }
        let editing = e.editing.filter(|i| e.model.draft(*i).is_some());
        e.editing = editing;
        w.set_editing(editing.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
        let (kept, ignored) = e.model.kept();
        w.set_kept(
            if e.filter.trim().is_empty() {
                text::kept(t, kept, &ignored)
            } else {
                text::put(
                    t.ed_matches,
                    &[
                        ("n", &e.shown.len().to_string()),
                        ("total", &e.model.visible("").len().to_string()),
                        ("text", e.filter.trim()),
                    ],
                )
            }
            .into(),
        );
        let changes = e.model.changes();
        w.set_footer(text::footer(t, changes, e.model.blocking()).into());
        let read_only = !e.notice.is_empty();
        w.set_read_only(read_only);
        w.set_notice(e.notice.clone().into());
        w.set_dirty(changes > 0 && !e.busy);
        w.set_can_save(changes > 0 && !e.busy && !read_only && !listing && e.model.blocking() == 0);
        match &e.banner {
            Some(b) => {
                w.set_banner_tone(tone(b.tone));
                w.set_banner_title(b.title.clone().into());
                w.set_banner_body(b.body.clone().into());
                w.set_banner_retry(b.retry);
                w.set_banner_restore(b.restore);
            }
            None => w.set_banner_tone(0),
        }
        w.set_defender(e.defender);
        w.set_close_body(text::put(t.ed_close_body, &[("n", &changes.to_string())]).into());
        w.set_conflict_mine(text::put(t.ed_conflict_mine, &[("n", &changes.to_string())]).into());
        w.set_sheet(e.sheet);
    }

    /// Saves the edits; `anyway`: over the file on disk now (conflict dialog).
    fn save(&mut self, after: After, anyway: bool) {
        if self.bk.as_ref().is_some_and(|b| b.restore.is_some()) {
            return;
        }
        let Some(e) = self.ed.as_mut() else { return };
        if e.busy {
            return;
        }
        let Some(content) = e.model.content() else {
            return;
        };
        let base = match (&e.disk, anyway) {
            (Some(d), true) => d.as_slice(),
            _ => e.model.loaded(),
        };
        let Some(expected) = hash(base) else { return };
        e.sent = Some(content.clone());
        if start(Job::Save { expected, content }) {
            e.after = after;
            e.busy = true;
            e.sheet = SHEET_WAIT;
            e.editing = None;
            e.banner = None;
            e.defender = false;
        }
        self.update_editor();
    }

    fn list_backups(&mut self) {
        if let Some(b) = &self.bk {
            let _ = b.win.show();
            ui::activate(hwnd(b.win.window()));
            return;
        }
        let Some(e) = self.ed.as_mut() else { return };
        if e.busy {
            return;
        }
        let Some(expected) = hash(e.model.loaded()) else {
            return;
        };
        if start(Job::List { expected }) {
            e.busy = true;
            e.sheet = SHEET_WAIT;
            e.editing = None;
            e.banner = None;
        }
        self.update_editor();
    }

    fn job_done(&mut self, d: Done) {
        match d {
            Done::Outcome(o) => self.outcome(o),
            Done::Backups(list, tx) => {
                self.ed_with(|e, _| {
                    e.busy = false;
                    e.sheet = SHEET_NONE;
                });
                self.open_backups(list, tx);
            }
            Done::ListEnded => {
                if let Some(b) = self.bk.as_mut() {
                    b.restore = None;
                    b.confirm = None;
                }
                self.update_backups();
                self.update_editor();
            }
        }
    }

    fn outcome(&mut self, o: Outcome) {
        let t = self.t;
        // A restore ends the listed writer: its window closes, the editor shows the result.
        if let Some(b) = self.bk.take() {
            let _ = b.win.hide();
        }
        let Some(e) = self.ed.as_mut() else { return };
        e.busy = false;
        e.sheet = SHEET_NONE;
        let sent = e.sent.take();
        let restoring = std::mem::take(&mut e.restoring);
        if o == Outcome::Conflict {
            match read(t) {
                Ok(b) => {
                    let mut d: Vec<DiffLine> = editor::diff(e.model.loaded(), &b)
                        .into_iter()
                        .map(|(side, text)| DiffLine {
                            removed: side == Side::Removed,
                            text: text.into(),
                        })
                        .collect();
                    let more = d.len().saturating_sub(DIFF_SHOWN);
                    d.truncate(DIFF_SHOWN);
                    e.win.set_diff(ModelRc::from(Rc::new(VecModel::from(d))));
                    e.win.set_diff_more(if more > 0 {
                        text::put(t.ed_conflict_more, &[("n", &more.to_string())]).into()
                    } else {
                        "".into()
                    });
                    e.disk = Some(b);
                    e.sheet = SHEET_CONFLICT;
                }
                Err(n) => e.notice = n,
            }
            self.update_editor();
            return;
        }
        e.banner = text::outcome(t, o);
        if restoring && let (Some(b), Outcome::Saved) = (e.banner.as_mut(), o) {
            b.title = t.r_restored.into();
        }
        if o.changed_file() {
            match read(t) {
                // Unknown: the edits stay unless the file holds exactly what was sent.
                Ok(b) if o != Outcome::Unknown || sent.as_deref() == Some(b.as_slice()) => {
                    e.model = Editor::load(b);
                    e.editing = None;
                    e.disk = None;
                }
                Ok(_) => {}
                Err(n) => e.notice = n,
            }
        }
        e.defender = o.in_use() && e.model.blocks_microsoft();
        let after = std::mem::replace(&mut e.after, After::Nothing);
        self.update_editor();
        if o.in_use() {
            match after {
                After::Nothing => {}
                After::Close => self.close_editor(After::Close),
                After::Quit => {
                    let _ = slint::quit_event_loop();
                }
            }
        }
    }

    /// `HostsChanged` (F-02): reload, or the conflict dialog when there are unsaved edits.
    pub(super) fn hosts_changed(&mut self) {
        let t = self.t;
        let Some(e) = self.ed.as_mut() else { return };
        if e.busy || e.sheet != SHEET_NONE {
            return;
        }
        let Ok(b) = read(t) else { return };
        if b == e.model.loaded() {
            return;
        }
        if e.model.changes() == 0 {
            e.model = Editor::load(b);
            e.editing = None;
            self.update_editor();
        } else {
            // Shown as if a save had conflicted: same dialog, same choices.
            e.sent = None;
            self.outcome(Outcome::Conflict);
        }
    }

    fn close_editor_asked(&mut self) {
        let Some(e) = self.ed.as_mut() else { return };
        if e.busy {
            return;
        }
        if e.model.changes() > 0 {
            e.after = After::Close;
            e.sheet = SHEET_CLOSE;
            self.update_editor();
        } else {
            self.close_editor(After::Close);
        }
    }

    fn close_editor(&mut self, after: After) {
        if let Some(e) = self.ed.take() {
            e.win.invoke_unfocus();
            let _ = e.win.hide();
        }
        if let Some(b) = self.bk.take() {
            let _ = b.win.hide();
        }
        if after == After::Quit {
            let _ = slint::quit_event_loop();
        }
    }

    /// ADR-0027 §3: unsaved edits or a running save hold an upgrade restart or exit.
    pub(super) fn editor_holds(&self) -> bool {
        self.ed
            .as_ref()
            .is_some_and(|e| e.busy || e.model.changes() > 0)
    }

    /// Quit from the tray: unsaved edits are asked about first; a running writer is waited for.
    pub(super) fn quit_asked(&mut self) {
        match self.ed.as_mut() {
            Some(e) if e.busy => {}
            Some(e) if e.model.changes() > 0 => {
                e.after = After::Quit;
                e.sheet = SHEET_CLOSE;
                self.update_editor();
                self.open_editor();
            }
            Some(_) | None => {
                let _ = slint::quit_event_loop();
            }
        }
    }

    fn open_backups(&mut self, list: Vec<Backup>, tx: SyncSender<u64>) {
        let Ok(w) = BackupsWindow::new() else { return };
        self.theme(w.global::<Palette>());
        w.on_restore(|i| {
            later(move |a| {
                if let Some(b) = a.bk.as_mut() {
                    b.confirm = Some(idx(i));
                }
                a.update_backups();
            })
        });
        w.on_confirm_choice(|yes| {
            later(move |a| {
                let pick = a.bk.as_mut().and_then(|b| {
                    let i = b.confirm.take()?;
                    Some((b.list.get(i)?.id, b.restore.take()?))
                });
                if let (true, Some((id, tx))) = (yes, pick) {
                    if tx.send(id).is_ok() {
                        a.ed_with(|e, _| {
                            e.busy = true;
                            e.restoring = true;
                            e.banner = None;
                        });
                    }
                    // Kept so that the window shows it is busy until the result closes it.
                    if let Some(b) = a.bk.as_mut() {
                        b.restore = Some(tx);
                    }
                }
                a.update_backups();
            })
        });
        let close = || {
            later(|a| {
                if let Some(b) = a.bk.take() {
                    let _ = b.win.hide();
                }
                a.update_editor();
            })
        };
        w.on_close_requested(close);
        w.window().on_close_requested(move || {
            close();
            CloseRequestResponse::HideWindow
        });
        self.bk = Some(Bk {
            win: w,
            list,
            restore: Some(tx),
            confirm: None,
        });
        self.update_backups();
        self.update_editor();
        if let Some(b) = &self.bk {
            let _ = b.win.show();
            self.frame_backups();
            Timer::single_shot(Duration::from_millis(60), || later(|a| a.frame_backups()));
        }
    }

    fn frame_backups(&self) {
        if let Some(b) = &self.bk {
            let w = hwnd(b.win.window());
            ui::style_frame(w, b.win.global::<Theme>().get_dark());
            ui::activate(w);
            b.win.invoke_focus_first();
        }
    }

    pub(super) fn update_backups(&self) {
        let t = self.t;
        let Some(b) = &self.bk else { return };
        let busy = self.ed.as_ref().is_some_and(|e| e.busy);
        let now = hash(self.ed.as_ref().map_or(&[][..], |e| e.model.loaded()));
        let (local, utc) = ui::local_and_utc();
        let rows: Vec<BkRow> = b
            .list
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let made = text::backup_time(t, x.id, local, utc);
                let size = text::size(t, x.size);
                let same = now == Some(x.sha256);
                BkRow {
                    index: i32::try_from(i).unwrap_or(-1),
                    label: format!(
                        "{made}, {size}{}",
                        if same {
                            format!(", {}", t.bk_same)
                        } else {
                            String::new()
                        }
                    )
                    .into(),
                    made: made.into(),
                    size: size.into(),
                    same,
                }
            })
            .collect();
        let w = &b.win;
        w.set_t(t.to_slint());
        w.set_window_title(format!("{} — {}", t.app_name, t.bk_window).into());
        w.set_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        w.set_expired(b.restore.is_none() && !busy);
        w.set_busy(busy);
        let pick = b.confirm.and_then(|i| b.list.get(i));
        w.set_confirm(
            b.confirm
                .and_then(|i| i32::try_from(i).ok())
                .filter(|_| pick.is_some())
                .unwrap_or(-1),
        );
        if let Some(x) = pick {
            // Mid-sentence: "Restore the backup from today, 09:25?"
            let made = text::backup_time(t, x.id, local, utc);
            let mut c = made.chars();
            let made = c
                .next()
                .map(|f| f.to_lowercase().chain(c).collect::<String>())
                .unwrap_or_default();
            w.set_confirm_title(text::put(t.bk_confirm_title, &[("time", &made)]).into());
            w.set_confirm_body(
                text::put(t.bk_confirm_body, &[("size", &text::size(t, x.size))]).into(),
            );
            let changes = self.ed.as_ref().map_or(0, |e| e.model.changes());
            w.set_confirm_unsaved(if changes > 0 {
                text::put(t.bk_confirm_unsaved, &[("n", &changes.to_string())]).into()
            } else {
                "".into()
            });
        }
    }
}

fn idx(i: i32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}
