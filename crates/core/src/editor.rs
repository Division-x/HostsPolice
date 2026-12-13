//! The hosts editor's model (AGT-04, design DES-01), platform-independent so that it is tested
//! on Linux; the agent draws it and talks to the writer.
//!
//! - **Rows** are the file's entries, enabled or commented out (OD-19), as text the user edits
//!   ([`Draft`]), plus new rows. Comment, blank and unreadable lines are not rows: they are
//!   kept byte for byte by [`Document`] (CORE-04) and only counted ([`Editor::kept`]).
//! - **Checks** ([`Issue`]) run on every draft as the user types. An issue on a row the user
//!   changed or added blocks saving, except [`Issue::Duplicate`], a warning (owner, 2026-12-11).
//!   An untouched line keeps its bytes, so its issue is shown but never blocks.
//! - **Content** ([`Editor::content`]) rewrites only the changed lines; enabling or disabling
//!   alone only adds or removes the `#`.
//! - **Conflict** ([`diff`]): the lines another program removed and added (F-35).
//! - **Outcome** ([`Outcome`]): what the editor shows for each writer result (ADR-0023).
use crate::hosts_doc::{self, Document, Entry, NameFault, Problem};
use crate::writer::Code;
use std::collections::HashSet;
use std::net::IpAddr;

/// One entry as the user edits it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub enabled: bool,
    pub addr: String,
    /// Names separated by blanks.
    pub names: String,
    /// Without the `#`.
    pub comment: String,
}

impl Draft {
    fn of(e: &Entry) -> Self {
        Self {
            enabled: e.enabled,
            addr: e.addr.to_string(),
            names: e.names.join(" "),
            comment: e.comment.clone().unwrap_or_default(),
        }
    }

    fn entry(&self) -> Result<Entry, Issue> {
        let addr: IpAddr = self
            .addr
            .trim()
            .parse()
            .map_err(|_| Issue::BadAddress(self.addr.trim().to_owned()))?;
        let comment = self.comment.trim();
        Ok(Entry {
            enabled: self.enabled,
            addr,
            names: self.names.split_whitespace().map(str::to_owned).collect(),
            comment: (!comment.is_empty()).then(|| comment.to_owned()),
        })
    }
}

/// What is wrong with a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// Not an IPv4 or IPv6 address (the text typed).
    BadAddress(String),
    NoNames,
    /// More than Windows reads from one line.
    TooManyNames,
    BadName(String, NameFault),
    /// A line break, or a character the file's encoding cannot hold.
    BadComment,
    /// Longer than Windows reads.
    LineTooLong,
    /// This name already points to this address in an earlier enabled row. Only a warning.
    Duplicate(String),
}

impl Issue {
    /// Whether it stops a changed row from being saved.
    pub fn blocks(&self) -> bool {
        !matches!(self, Issue::Duplicate(_))
    }
}

/// The field an issue is shown under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Address,
    Names,
    Comment,
}

impl Issue {
    pub fn field(&self) -> Field {
        match self {
            Issue::BadAddress(_) => Field::Address,
            Issue::NoNames
            | Issue::TooManyNames
            | Issue::BadName(..)
            | Issue::LineTooLong
            | Issue::Duplicate(_) => Field::Names,
            Issue::BadComment => Field::Comment,
        }
    }
}

#[derive(Debug, Clone)]
struct Row {
    /// The line in the loaded file; `None` for a new row.
    line: Option<usize>,
    /// As loaded; `None` for a new row.
    orig: Option<Draft>,
    draft: Draft,
    deleted: bool,
}

impl Row {
    fn changed(&self) -> bool {
        self.deleted || self.orig.as_ref() != Some(&self.draft)
    }
}

/// The loaded file and the user's edits. Rows are addressed by their index in
/// [`Editor::rows`]; a deleted row keeps its index (hidden) until the next load.
#[derive(Debug, Clone)]
pub struct Editor {
    doc: Document,
    bytes: Vec<u8>,
    rows: Vec<Row>,
}

impl Editor {
    /// The file as read; never fails (unreadable lines are kept, not shown).
    pub fn load(bytes: Vec<u8>) -> Self {
        let doc = Document::parse(&bytes);
        let rows = doc
            .entries()
            .into_iter()
            .map(|(line, e)| {
                let d = Draft::of(&e);
                Row {
                    line: Some(line),
                    orig: Some(d.clone()),
                    draft: d,
                    deleted: false,
                }
            })
            .collect();
        Self { doc, bytes, rows }
    }

    /// The bytes loaded, whose hash the writer checks (`expected`).
    pub fn loaded(&self) -> &[u8] {
        &self.bytes
    }

    /// Number of row indices, deleted ones included.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn draft(&self, i: usize) -> Option<&Draft> {
        self.rows.get(i).filter(|r| !r.deleted).map(|r| &r.draft)
    }

    /// Whether row `i` differs from the file (changed, new or deleted).
    pub fn changed(&self, i: usize) -> bool {
        self.rows.get(i).is_some_and(Row::changed)
    }

    /// Visible rows whose names contain `filter` (case-insensitive), in file order; new rows
    /// last, as they will be written.
    pub fn visible(&self, filter: &str) -> Vec<usize> {
        let needle = filter.trim().to_lowercase();
        (0..self.rows.len())
            .filter(|&i| {
                self.draft(i)
                    .is_some_and(|d| needle.is_empty() || d.names.to_lowercase().contains(&needle))
            })
            .collect()
    }

    pub fn set(&mut self, i: usize, draft: Draft) {
        if let Some(r) = self.rows.get_mut(i).filter(|r| !r.deleted) {
            r.draft = draft;
        }
    }

    pub fn toggle(&mut self, i: usize) {
        if let Some(r) = self.rows.get_mut(i).filter(|r| !r.deleted) {
            r.draft.enabled = !r.draft.enabled;
        }
    }

    /// A new, enabled, empty row; its index.
    pub fn add(&mut self) -> usize {
        self.push(Draft {
            enabled: true,
            ..Draft::default()
        })
    }

    /// A new row with row `i`'s values; its index.
    pub fn duplicate(&mut self, i: usize) -> Option<usize> {
        let d = self.draft(i)?.clone();
        Some(self.push(d))
    }

    fn push(&mut self, draft: Draft) -> usize {
        self.rows.push(Row {
            line: None,
            orig: None,
            draft,
            deleted: false,
        });
        self.rows.len() - 1
    }

    /// A new row disappears; a loaded one is removed from the file on save.
    pub fn delete(&mut self, i: usize) {
        if let Some(r) = self.rows.get_mut(i) {
            r.deleted = true;
        }
    }

    /// Every edit undone.
    pub fn discard(&mut self) {
        *self = Self::load(std::mem::take(&mut self.bytes));
    }

    /// Rows changed, added or deleted (a new row deleted again does not count).
    pub fn changes(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.changed() && !(r.deleted && r.line.is_none()))
            .count()
    }

    /// Every visible row's issue, by row index (duplicates in row order).
    pub fn issues(&self) -> Vec<(usize, Issue)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (i, r) in self.rows.iter().enumerate().filter(|(_, r)| !r.deleted) {
            let entry = match r.draft.entry() {
                Ok(e) => e,
                Err(issue) => {
                    out.push((i, issue));
                    continue;
                }
            };
            let mut issue = self.doc.check(&entry).err().map(|p| match p {
                Problem::NoNames => Issue::NoNames,
                Problem::TooManyNames => Issue::TooManyNames,
                Problem::BadName(n) => {
                    let name = entry.names.get(n).cloned().unwrap_or_default();
                    let fault = hosts_doc::name_fault(&name).unwrap_or(NameFault::EmptyLabel);
                    Issue::BadName(name, fault)
                }
                Problem::BadComment => Issue::BadComment,
                Problem::LineTooLong => Issue::LineTooLong,
                Problem::NotAnEntry | Problem::Unreadable | Problem::Duplicate(_) => Issue::NoNames,
            });
            if entry.enabled {
                for name in &entry.names {
                    if !seen.insert((hosts_doc::normalize(name), entry.addr)) && issue.is_none() {
                        issue = Some(Issue::Duplicate(name.clone()));
                    }
                }
            }
            if let Some(issue) = issue {
                out.push((i, issue));
            }
        }
        out
    }

    /// Changed rows with an issue that stops saving.
    pub fn blocking(&self) -> usize {
        self.issues()
            .iter()
            .filter(|(i, issue)| issue.blocks() && self.changed(*i))
            .count()
    }

    /// `(lines that are not rows, 1-based numbers of the lines Windows ignores)`.
    pub fn kept(&self) -> (usize, Vec<usize>) {
        let ignored = self
            .doc
            .problems()
            .into_iter()
            .filter(|(_, p)| matches!(p, Problem::Unreadable | Problem::LineTooLong))
            .map(|(i, _)| i + 1)
            .collect();
        let entries = self.rows.iter().filter(|r| r.line.is_some()).count();
        (self.doc.len().saturating_sub(entries), ignored)
    }

    /// The file with the edits, in its own encoding and line endings; `None` while a changed
    /// row has a blocking issue.
    pub fn content(&self) -> Option<Vec<u8>> {
        if self.blocking() > 0 {
            return None;
        }
        let mut doc = self.doc.clone();
        let mut old: Vec<&Row> = self
            .rows
            .iter()
            .filter(|r| r.line.is_some() && r.changed())
            .collect();
        // Bottom up, so a removal does not move the lines still to change.
        old.sort_by_key(|r| std::cmp::Reverse(r.line));
        for r in old {
            let (Some(line), Some(orig)) = (r.line, &r.orig) else {
                continue;
            };
            if r.deleted {
                doc.remove(line).ok()?;
            } else if (Draft {
                enabled: orig.enabled,
                ..r.draft.clone()
            }) == *orig
            {
                doc.set_enabled(line, r.draft.enabled).ok()?;
            } else {
                doc.change(line, &r.draft.entry().ok()?).ok()?;
            }
        }
        for r in self.rows.iter().filter(|r| r.line.is_none() && !r.deleted) {
            doc.add(&r.draft.entry().ok()?).ok()?;
        }
        Some(doc.to_bytes())
    }

    /// Whether an enabled row blocks a Microsoft name (unspecified or loopback address): Defender
    /// may report it (FX-21, T12).
    /// ponytail: a suffix list, not Defender's signatures; it only decides whether a note shows.
    pub fn blocks_microsoft(&self) -> bool {
        const SUFFIXES: [&str; 4] = [
            "microsoft.com",
            "windows.com",
            "windowsupdate.com",
            "live.com",
        ];
        self.rows
            .iter()
            .filter(|r| !r.deleted)
            .filter_map(|r| r.draft.entry().ok())
            .filter(|e| e.enabled && (e.addr.is_unspecified() || e.addr.is_loopback()))
            .flat_map(|e| e.names)
            .any(|n| {
                let n = hosts_doc::normalize(&n);
                SUFFIXES
                    .iter()
                    .any(|s| n == *s || n.ends_with(&format!(".{s}")))
            })
    }
}

/// One side of a changed line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Removed,
    Added,
}

/// Largest middle part (lines × lines) compared line by line; beyond it every middle line is
/// listed as removed then added.
/// ponytail: quadratic LCS with a cap, enough for hand-edited files; Myers if blocklists matter.
const DIFF_CELLS: usize = 4_000_000;

/// The lines that differ between two versions of the file, in file order (F-35). Equal
/// leading and trailing lines are skipped first.
pub fn diff(old: &[u8], new: &[u8]) -> Vec<(Side, String)> {
    let (a, b) = (Document::parse(old), Document::parse(new));
    let a: Vec<&str> = a.lines().collect();
    let b: Vec<&str> = b.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let removed = |l: &&str| (Side::Removed, (*l).to_owned());
    let added = |l: &&str| (Side::Added, (*l).to_owned());
    if (a.len() + 1).saturating_mul(b.len() + 1) > DIFF_CELLS {
        return a.iter().map(removed).chain(b.iter().map(added)).collect();
    }
    // lcs[i][j]: longest common subsequence of a[i..] and b[j..].
    let w = b.len() + 1;
    let mut lcs = vec![0u32; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i * w + j] = if a[i] == b[j] {
                lcs[(i + 1) * w + j + 1] + 1
            } else {
                lcs[(i + 1) * w + j].max(lcs[i * w + j + 1])
            };
        }
    }
    // Each run of changes between equal lines: removed lines first, as people read a change.
    let (mut i, mut j, mut out, mut run) = (0, 0, Vec::new(), Vec::new());
    let flush = |run: &mut Vec<(Side, String)>, out: &mut Vec<(Side, String)>| {
        run.sort_by_key(|(side, _)| *side == Side::Added);
        out.append(run);
    };
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            flush(&mut run, &mut out);
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i * w + j + 1] >= lcs[(i + 1) * w + j]) {
            run.push(added(&b[j]));
            j += 1;
        } else {
            run.push(removed(&a[i]));
            i += 1;
        }
    }
    flush(&mut run, &mut out);
    out
}

/// What the editor shows after a writer operation, or when none could run (ADR-0023 rule 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Saved,
    /// Saved; `ipconfig` exited with this code.
    FlushFailed(u32),
    ChangedAfterSave,
    /// Saved; the descriptor could not be written back (Win32 error).
    SecurityNotRestored(u32),
    VerifyFailed,
    /// The file changed since it was loaded: the conflict dialog, not a banner.
    Conflict,
    /// The UAC prompt was declined.
    Cancelled,
    ReadOnly,
    Unsafe,
    BackupFailed,
    /// Win32 error of the replace.
    WriteFailed(u32),
    /// The writer is not in a protected folder, or did not start or connect.
    NotStarted,
    /// No result, an unknown code, or `Rejected` (a hostspd bug). Never success.
    Unknown,
}

impl Outcome {
    pub fn from_code(code: Code, detail: u32) -> Self {
        match code {
            Code::Saved => Self::Saved,
            Code::FlushFailed => Self::FlushFailed(detail),
            Code::ChangedAfterSave => Self::ChangedAfterSave,
            Code::SecurityNotRestored => Self::SecurityNotRestored(detail),
            Code::VerifyFailed => Self::VerifyFailed,
            Code::Conflict => Self::Conflict,
            Code::ReadOnly => Self::ReadOnly,
            Code::Unsafe => Self::Unsafe,
            Code::BackupFailed => Self::BackupFailed,
            Code::WriteFailed => Self::WriteFailed(detail),
            // Update codes never answer a save: a hostspd bug.
            Code::Rejected
            | Code::BadSignature
            | Code::StartFailed
            | Code::UpdateStarted
            | Code::Unknown(_) => Self::Unknown,
        }
    }

    /// Whether `hosts` may have changed, so the editor reads it again.
    pub fn changed_file(self) -> bool {
        matches!(
            self,
            Self::Saved
                | Self::FlushFailed(_)
                | Self::ChangedAfterSave
                | Self::SecurityNotRestored(_)
                | Self::VerifyFailed
                | Self::Unknown
        )
    }

    /// The new content is in use: the edits are done.
    pub fn in_use(self) -> bool {
        matches!(
            self,
            Self::Saved | Self::FlushFailed(_) | Self::SecurityNotRestored(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# Copyright (c) 1993-2009 Microsoft Corp.\r\n\
\r\n\
127.0.0.1   local.test   # dev site\r\n\
192.168.1.50 api.example.com www.api.example.com\r\n\
#\t0.0.0.0     ads.example.net\r\n\
this is not an entry\r\n";

    fn ed() -> Editor {
        Editor::load(FILE.as_bytes().to_vec())
    }

    fn draft(enabled: bool, addr: &str, names: &str, comment: &str) -> Draft {
        Draft {
            enabled,
            addr: addr.into(),
            names: names.into(),
            comment: comment.into(),
        }
    }

    #[test]
    fn rows_are_the_entries_enabled_or_not() {
        let e = ed();
        assert_eq!(e.visible(""), vec![0, 1, 2]);
        assert_eq!(
            e.draft(0),
            Some(&draft(true, "127.0.0.1", "local.test", "dev site"))
        );
        assert_eq!(
            e.draft(2),
            Some(&draft(false, "0.0.0.0", "ads.example.net", ""))
        );
        // Copyright comment, blank line and the unreadable line; line 6 is ignored by Windows.
        assert_eq!(e.kept(), (3, vec![6]));
        assert_eq!(e.changes(), 0);
        assert_eq!(e.content().as_deref(), Some(FILE.as_bytes()));
    }

    #[test]
    fn filter_matches_any_name_case_insensitively() {
        let e = ed();
        assert_eq!(e.visible("EXAMPLE"), vec![1, 2]);
        assert_eq!(e.visible("www."), vec![1]);
        assert_eq!(e.visible("nothing"), Vec::<usize>::new());
    }

    #[test]
    fn toggling_only_adds_or_removes_the_hash() {
        let mut e = ed();
        e.toggle(2);
        e.toggle(0);
        assert_eq!(e.changes(), 2);
        let out = String::from_utf8(e.content().unwrap()).unwrap();
        assert!(out.contains("\r\n0.0.0.0     ads.example.net\r\n"), "{out}");
        assert!(
            out.contains("\r\n#127.0.0.1   local.test   # dev site\r\n"),
            "{out}"
        );
        // Toggled back: no change at all.
        e.toggle(2);
        e.toggle(0);
        assert_eq!(e.changes(), 0);
        assert_eq!(e.content().as_deref(), Some(FILE.as_bytes()));
    }

    #[test]
    fn edit_add_delete_and_discard() {
        let mut e = ed();
        e.set(1, draft(true, "10.0.0.12", "api.example.com", "staging"));
        let n = e.add();
        e.set(n, draft(true, "::1", "ipv6.local.test", ""));
        e.delete(0);
        let gone = e.add();
        e.delete(gone);
        assert_eq!(e.changes(), 3);
        assert_eq!(e.visible(""), vec![1, 2, n]);
        let out = String::from_utf8(e.content().unwrap()).unwrap();
        assert_eq!(
            out,
            "# Copyright (c) 1993-2009 Microsoft Corp.\r\n\r\n\
10.0.0.12 api.example.com # staging\r\n\
#\t0.0.0.0     ads.example.net\r\n\
this is not an entry\r\n\
::1 ipv6.local.test\r\n"
        );
        e.discard();
        assert_eq!(e.changes(), 0);
        assert_eq!(e.content().as_deref(), Some(FILE.as_bytes()));
    }

    #[test]
    fn duplicate_copies_the_values_into_a_new_row() {
        let mut e = ed();
        let n = e.duplicate(1).unwrap();
        assert_eq!(e.draft(n), e.draft(1));
        // Same names, same address: a warning that does not block (owner, 2026-12-11).
        let issues = e.issues();
        assert_eq!(
            issues,
            vec![(n, Issue::Duplicate("api.example.com".into()))]
        );
        assert_eq!(e.blocking(), 0);
        assert!(e.content().is_some());
    }

    #[test]
    fn checks_name_the_value_and_block_only_changed_rows() {
        let mut e = ed();
        e.set(1, draft(true, "10.0.0.300", "a.test", ""));
        assert_eq!(
            e.issues(),
            vec![(1, Issue::BadAddress("10.0.0.300".into()))]
        );
        assert_eq!(e.blocking(), 1);
        assert_eq!(e.content(), None);
        let cases = [
            (draft(true, "10.0.0.1", "  ", ""), Issue::NoNames),
            (
                draft(true, "10.0.0.1", "intranet..example.lan", ""),
                Issue::BadName("intranet..example.lan".into(), NameFault::EmptyLabel),
            ),
            (
                draft(true, "10.0.0.1", "ok.test bad/name", ""),
                Issue::BadName("bad/name".into(), NameFault::Character('/')),
            ),
            (
                draft(true, "10.0.0.1", "-a.test", ""),
                Issue::BadName("-a.test".into(), NameFault::Hyphen),
            ),
            (
                draft(true, "10.0.0.1", &format!("{}.test", "a".repeat(64)), ""),
                Issue::BadName(format!("{}.test", "a".repeat(64)), NameFault::LabelTooLong),
            ),
            (
                draft(true, "10.0.0.1", "a b c d e f g h i j", ""),
                Issue::TooManyNames,
            ),
            (
                draft(true, "10.0.0.1", "a.test", "two\nlines"),
                Issue::BadComment,
            ),
            (
                draft(true, "10.0.0.1", "a.test", &"x".repeat(1000)),
                Issue::LineTooLong,
            ),
        ];
        for (d, want) in cases {
            e.set(1, d.clone());
            assert_eq!(e.issues(), vec![(1, want.clone())], "{d:?}");
            assert!(want.blocks());
            assert_eq!(e.content(), None, "{d:?}");
        }
        assert_eq!(Issue::BadAddress(String::new()).field(), Field::Address);
        assert_eq!(Issue::BadComment.field(), Field::Comment);
        assert_eq!(Issue::TooManyNames.field(), Field::Names);
    }

    #[test]
    fn an_untouched_bad_line_is_shown_but_kept_and_never_blocks() {
        let file = "10.0.0.1 a b c d e f g h i j\r\n";
        let mut e = Editor::load(file.as_bytes().to_vec());
        assert_eq!(e.issues(), vec![(0, Issue::TooManyNames)]);
        assert_eq!(e.blocking(), 0);
        let n = e.add();
        e.set(n, draft(true, "10.0.0.2", "z.test", ""));
        let out = e.content().unwrap();
        assert!(out.starts_with(file.as_bytes()));
    }

    #[test]
    fn ansi_file_refuses_a_comment_it_cannot_hold() {
        let mut bytes = b"10.0.0.1 a.test # caf".to_vec();
        bytes.push(0xE9); // Latin-1 é: not UTF-8, so the file is ANSI.
        let mut e = Editor::load(bytes.clone());
        e.set(0, draft(true, "10.0.0.1", "a.test", "ő"));
        assert_eq!(e.issues(), vec![(0, Issue::BadComment)]);
        e.discard();
        assert_eq!(e.content(), Some(bytes));
    }

    #[test]
    fn microsoft_names_blocked_are_noticed() {
        let mut e = ed();
        assert!(!e.blocks_microsoft());
        let n = e.add();
        e.set(
            n,
            draft(true, "0.0.0.0", "settings-win.data.microsoft.com", ""),
        );
        assert!(e.blocks_microsoft());
        e.set(
            n,
            draft(false, "0.0.0.0", "settings-win.data.microsoft.com", ""),
        );
        assert!(!e.blocks_microsoft());
        e.set(n, draft(true, "10.0.0.1", "microsoft.com", ""));
        assert!(!e.blocks_microsoft());
        e.set(n, draft(true, "::", "notmicrosoft.com", ""));
        assert!(!e.blocks_microsoft());
    }

    #[test]
    fn diff_lists_removed_then_added_per_change() {
        let old = "# c\r\n127.0.0.1 local.test # dev site\r\n10.0.0.1 keep.test\r\n";
        let new = "# c\r\n127.0.0.1 local.test old.local.test # dev site\r\n10.0.0.1 keep.test\r\n0.0.0.0 tracker.example.org\r\n";
        assert_eq!(
            diff(old.as_bytes(), new.as_bytes()),
            vec![
                (Side::Removed, "127.0.0.1 local.test # dev site".into()),
                (
                    Side::Added,
                    "127.0.0.1 local.test old.local.test # dev site".into()
                ),
                (Side::Added, "0.0.0.0 tracker.example.org".into()),
            ]
        );
        assert_eq!(diff(old.as_bytes(), old.as_bytes()), vec![]);
        // Across encodings the text is compared, not the bytes.
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(old.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(diff(old.as_bytes(), &utf16), vec![]);
    }

    #[test]
    fn diff_of_huge_middles_falls_back_without_quadratic_memory() {
        let a: String = (0..3000).map(|i| format!("10.0.0.1 a{i}.test\n")).collect();
        let b: String = (0..3000).map(|i| format!("10.0.0.2 b{i}.test\n")).collect();
        let d = diff(a.as_bytes(), b.as_bytes());
        assert_eq!(d.len(), 6000);
        assert_eq!(d.first().map(|x| x.0), Some(Side::Removed));
        assert_eq!(d.last().map(|x| x.0), Some(Side::Added));
    }

    #[test]
    fn outcomes_never_turn_unknown_into_success() {
        assert_eq!(Outcome::from_code(Code::Saved, 0), Outcome::Saved);
        assert_eq!(Outcome::from_code(Code::Unknown(99), 0), Outcome::Unknown);
        assert_eq!(Outcome::from_code(Code::Rejected, 0), Outcome::Unknown);
        assert_eq!(
            Outcome::from_code(Code::WriteFailed, 5),
            Outcome::WriteFailed(5)
        );
        assert!(!Outcome::Unknown.in_use());
        assert!(Outcome::Unknown.changed_file());
        for o in [
            Outcome::Cancelled,
            Outcome::Conflict,
            Outcome::ReadOnly,
            Outcome::NotStarted,
        ] {
            assert!(!o.changed_file() && !o.in_use(), "{o:?}");
        }
        assert!(Outcome::FlushFailed(1).in_use());
        assert!(!Outcome::ChangedAfterSave.in_use() && Outcome::ChangedAfterSave.changed_file());
    }

    /// Fuzz: random edits on random files never panic, and an editor with no change gives
    /// back the bytes it loaded.
    #[test]
    fn fuzz_edits_never_panic() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let pieces = [
            "127.0.0.1",
            "::1",
            "#",
            " ",
            "\t",
            "\r\n",
            "\n",
            "a.test",
            "x..y",
            "é",
            "0.0.0.0",
            "# c",
            "999.1.1.1",
            "-a",
            "b_c.d",
        ];
        for _ in 0..400 {
            let mut bytes = Vec::new();
            for _ in 0..(next() % 30) {
                bytes.extend_from_slice(pieces[(next() % pieces.len() as u64) as usize].as_bytes());
            }
            if next() % 5 == 0 {
                bytes.push((next() % 256) as u8);
            }
            let mut e = Editor::load(bytes.clone());
            assert_eq!(e.content(), Some(bytes.clone()));
            for _ in 0..8 {
                let i = (next() % (e.len() as u64 + 1)) as usize;
                match next() % 6 {
                    0 => e.toggle(i),
                    1 => {
                        let n = e.add();
                        let p = |k: u64| pieces[(k % pieces.len() as u64) as usize];
                        e.set(n, draft(true, p(next()), p(next()), p(next())));
                    }
                    2 => e.delete(i),
                    3 => {
                        let _ = e.duplicate(i);
                    }
                    4 => e.set(i, draft(next() % 2 == 0, "10.0.0.1", "z.test", "")),
                    _ => {}
                }
                let _ = e.issues();
                let _ = e.kept();
                if let Some(out) = e.content() {
                    let _ = diff(&bytes, &out);
                }
            }
        }
    }
}
