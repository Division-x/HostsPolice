//! Lossless model of the Windows `hosts` file for the editor (CORE-04, F-32).
//!
//! - **Lossless.** [`Document::parse`] never fails and keeps every line as it was read, with its
//!   own line ending; [`Document::to_bytes`] gives back the exact bytes until a line is edited,
//!   and only edited lines are rewritten. So the SHA-256 the writer checks (ADR-0023: computed
//!   in `hostspd-win` over the bytes read) is also the hash of an unedited document.
//! - **Encodings** (FX-21, C-50: all read by Windows): UTF-16 LE with BOM, UTF-8 with or
//!   without BOM, and anything else as ANSI, kept byte for byte.
//! - **Entries.** `address name [name …] [# comment]`; a line commented out with `#` whose rest
//!   is such an entry is a disabled entry (OD-19). Other lines are kept and never rewritten.
//! - **Validation** ([`Problem`]): addresses by the standard library (IPv4 and IPv6, R-06, no
//!   zone), name syntax and Windows' limits measured in FX-21 (C-51), repeated name and address.

use std::collections::HashSet;
use std::net::IpAddr;

/// Most names Windows reads from one line (FX-21: the tenth and later are ignored).
pub const MAX_NAMES_PER_LINE: usize = 9;
/// Longest line Windows was seen to read, in characters (FX-21: 992 read, 999 ignored whole).
pub const MAX_LINE_CHARS: usize = 992;
/// Longest name (DNS limit; FX-21: 248 read, 258 not).
pub const MAX_NAME_LEN: usize = 253;
/// Longest label (FX-21: 63 read, 64 not).
pub const MAX_LABEL_LEN: usize = 63;

/// How the file was encoded; edits are written back the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16LeBom,
    /// Not valid UTF-8 or UTF-16: one char per byte (U+0000..U+00FF), so it prints back exactly.
    /// ponytail: shown as Latin-1, not the machine's code page; only comments can differ.
    Ansi,
}

/// One host entry, enabled or commented out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub enabled: bool,
    pub addr: IpAddr,
    pub names: Vec<String>,
    /// Text after `#`, trimmed; `None` when there is no `#`.
    pub comment: Option<String>,
}

/// Why an entry or edit is refused, or what is wrong with a line already in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The line is not an entry (edit of a comment, blank or unreadable line, or no such line).
    NotAnEntry,
    /// A line that is neither blank, a comment nor an entry: Windows ignores it.
    Unreadable,
    NoNames,
    /// More than [`MAX_NAMES_PER_LINE`] names.
    TooManyNames,
    /// The name at this position breaks the syntax or length rules.
    BadName(usize),
    /// The comment holds a line break, or a character the file's encoding cannot hold.
    BadComment,
    /// Longer than [`MAX_LINE_CHARS`]: Windows ignores the whole line.
    LineTooLong,
    /// The name at this position already maps to this address in an earlier enabled entry.
    Duplicate(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    /// Without the line ending.
    text: String,
    /// `""`, `"\n"` or `"\r\n"`.
    ending: &'static str,
}

/// The `hosts` file as lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    encoding: Encoding,
    lines: Vec<Line>,
    /// Ending for new lines: the first one in the file, CRLF if none.
    newline: &'static str,
}

impl Document {
    /// Reads `hosts` bytes. Never fails, and `to_bytes` returns `bytes` until an edit.
    pub fn parse(bytes: &[u8]) -> Self {
        let (encoding, text) = decode(bytes);
        let mut lines = Vec::new();
        for raw in text.split_inclusive('\n') {
            let (text, ending) = if let Some(t) = raw.strip_suffix("\r\n") {
                (t, "\r\n")
            } else if let Some(t) = raw.strip_suffix('\n') {
                (t, "\n")
            } else {
                (raw, "")
            };
            lines.push(Line {
                text: text.to_owned(),
                ending,
            });
        }
        let newline = lines
            .iter()
            .map(|l| l.ending)
            .find(|e| !e.is_empty())
            .unwrap_or("\r\n");
        Self {
            encoding,
            lines,
            newline,
        }
    }

    /// The file's bytes, in its own encoding.
    pub fn to_bytes(&self) -> Vec<u8> {
        let text: String = self
            .lines
            .iter()
            .flat_map(|l| [l.text.as_str(), l.ending])
            .collect();
        match self.encoding {
            Encoding::Utf8 => text.into_bytes(),
            Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
            Encoding::Utf16LeBom => [0xFEFF]
                .into_iter()
                .chain(text.encode_utf16())
                .flat_map(u16::to_le_bytes)
                .collect(),
            // Every char came from one byte or passed `entry_problem`'s ASCII check.
            Encoding::Ansi => text
                .chars()
                .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
                .collect(),
        }
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Number of lines.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Every line's text, without its line ending.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|l| l.text.as_str())
    }

    /// Why `entry` could not be written to this file, if it could not (the checks of
    /// [`Document::add`] and [`Document::change`], without changing anything).
    pub fn check(&self, entry: &Entry) -> Result<(), Problem> {
        self.checked_text(entry).map(drop)
    }

    /// Every entry with its line index, in file order.
    pub fn entries(&self) -> Vec<(usize, Entry)> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| parse_line(&l.text).map(|e| (i, e)))
            .collect()
    }

    /// Problems of the lines already in the file, by line index, in file order.
    pub fn problems(&self) -> Vec<(usize, Problem)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            if line.text.chars().count() > MAX_LINE_CHARS {
                out.push((i, Problem::LineTooLong));
                continue;
            }
            let Some(e) = parse_line(&line.text) else {
                let t = line.text.trim();
                if !t.is_empty() && !t.starts_with('#') {
                    out.push((i, Problem::Unreadable));
                }
                continue;
            };
            if let Some(p) = names_problem(&e.names) {
                out.push((i, p));
            }
            if e.enabled {
                for (n, name) in e.names.iter().enumerate() {
                    if !seen.insert((normalize(name), e.addr)) {
                        out.push((i, Problem::Duplicate(n)));
                    }
                }
            }
        }
        out
    }

    /// Appends `entry` as a new line; returns its index.
    pub fn add(&mut self, entry: &Entry) -> Result<usize, Problem> {
        let text = self.checked_text(entry)?;
        if let Some(last) = self.lines.last_mut()
            && last.ending.is_empty()
        {
            last.ending = self.newline;
        }
        self.lines.push(Line {
            text,
            ending: self.newline,
        });
        Ok(self.lines.len() - 1)
    }

    /// Replaces the entry on line `index`; the line ending is kept.
    pub fn change(&mut self, index: usize, entry: &Entry) -> Result<(), Problem> {
        self.entry_at(index)?;
        let text = self.checked_text(entry)?;
        if let Some(line) = self.lines.get_mut(index) {
            line.text = text;
        }
        Ok(())
    }

    /// Comments the entry on line `index` out (`#` before its first character) or back in
    /// (that `#` and the blanks after it removed), changing nothing else on the line.
    pub fn set_enabled(&mut self, index: usize, enabled: bool) -> Result<(), Problem> {
        let entry = self.entry_at(index)?;
        let Some(line) = self.lines.get_mut(index) else {
            return Err(Problem::NotAnEntry);
        };
        if entry.enabled == enabled {
            return Ok(());
        }
        let indent = line.text.len() - line.text.trim_start().len();
        let (head, rest) = line.text.split_at(indent);
        line.text = if enabled {
            let rest = rest.strip_prefix('#').unwrap_or(rest);
            format!("{head}{}", rest.trim_start())
        } else {
            format!("{head}#{rest}")
        };
        Ok(())
    }

    /// Removes line `index`, which must be an entry.
    pub fn remove(&mut self, index: usize) -> Result<(), Problem> {
        self.entry_at(index)?;
        self.lines.remove(index);
        Ok(())
    }

    fn entry_at(&self, index: usize) -> Result<Entry, Problem> {
        self.lines
            .get(index)
            .and_then(|l| parse_line(&l.text))
            .ok_or(Problem::NotAnEntry)
    }

    /// The line for `entry`, or why it cannot be written.
    fn checked_text(&self, entry: &Entry) -> Result<String, Problem> {
        if let Some(p) = names_problem(&entry.names) {
            return Err(p);
        }
        if let Some(c) = &entry.comment {
            let ascii_only = self.encoding == Encoding::Ansi;
            if c.chars()
                .any(|ch| ch.is_control() || (ascii_only && !ch.is_ascii()))
            {
                return Err(Problem::BadComment);
            }
        }
        let mut text = format!(
            "{}{} {}",
            if entry.enabled { "" } else { "# " },
            entry.addr,
            entry.names.join(" ")
        );
        if let Some(c) = &entry.comment {
            text.push_str(" # ");
            text.push_str(c);
        }
        if text.chars().count() > MAX_LINE_CHARS {
            return Err(Problem::LineTooLong);
        }
        Ok(text)
    }
}

fn decode(bytes: &[u8]) -> (Encoding, String) {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE])
        && rest.len() % 2 == 0
    {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        if let Ok(text) = String::from_utf16(&units) {
            return (Encoding::Utf16LeBom, text);
        }
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF])
        && let Ok(text) = std::str::from_utf8(rest)
    {
        return (Encoding::Utf8Bom, text.to_owned());
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => (Encoding::Utf8, text.to_owned()),
        Err(_) => (
            Encoding::Ansi,
            bytes.iter().map(|&b| char::from(b)).collect(),
        ),
    }
}

/// The entry on a line, enabled or commented out; `None` for anything else.
fn parse_line(text: &str) -> Option<Entry> {
    let t = text.trim_start();
    let (enabled, body) = match t.strip_prefix('#') {
        Some(rest) => (false, rest),
        None => (true, t),
    };
    let (fields, comment) = match body.split_once('#') {
        Some((f, c)) => (f, Some(c.trim().to_owned())),
        None => (body, None),
    };
    let mut fields = fields.split_whitespace();
    let addr = fields.next()?.parse().ok()?;
    let names: Vec<String> = fields.map(str::to_owned).collect();
    if names.is_empty() {
        return None;
    }
    Some(Entry {
        enabled,
        addr,
        names,
        comment,
    })
}

fn names_problem(names: &[String]) -> Option<Problem> {
    if names.is_empty() {
        return Some(Problem::NoNames);
    }
    if names.len() > MAX_NAMES_PER_LINE {
        return Some(Problem::TooManyNames);
    }
    names
        .iter()
        .position(|n| !valid_name(n))
        .map(Problem::BadName)
}

/// Why a name is not valid, for the editor's message (AGT-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFault {
    /// Two dots in a row, a leading dot, or an empty name.
    EmptyLabel,
    /// Over [`MAX_NAME_LEN`] characters.
    TooLong,
    /// A label over [`MAX_LABEL_LEN`] characters.
    LabelTooLong,
    /// A label that starts or ends with `-`.
    Hyphen,
    /// A character other than letters, digits, `-`, `_` and `.`.
    Character(char),
}

/// Letters, digits, `-` and `_`; labels of 1..=63 not starting or ending with `-`; at most
/// 253 characters without the optional trailing dot. `None` when the name is valid.
pub fn name_fault(name: &str) -> Option<NameFault> {
    let name = name.strip_suffix('.').unwrap_or(name);
    if let Some(c) = name
        .chars()
        .find(|&c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'))
    {
        return Some(NameFault::Character(c));
    }
    if name.len() > MAX_NAME_LEN {
        return Some(NameFault::TooLong);
    }
    for label in name.split('.') {
        if label.is_empty() {
            return Some(NameFault::EmptyLabel);
        }
        if label.len() > MAX_LABEL_LEN {
            return Some(NameFault::LabelTooLong);
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Some(NameFault::Hyphen);
        }
    }
    None
}

fn valid_name(name: &str) -> bool {
    name_fault(name).is_none()
}

/// The form two names are compared in: lowercase, without the trailing dot.
pub fn normalize(name: &str) -> String {
    name.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: &str = "# Copyright (c) 1993-2009 Microsoft Corp.\r\n\
#\r\n\
# For example:\r\n\
#\r\n\
#      102.54.94.97     rhino.acme.com          # source server\r\n\
#       38.25.63.10     x.acme.com              # x client host\r\n\
\r\n\
# localhost name resolution is handled within DNS itself.\r\n\
#\t127.0.0.1       localhost\r\n\
#\t::1             localhost\r\n";

    fn entry(addr: &str, names: &[&str]) -> Entry {
        Entry {
            enabled: true,
            addr: addr.parse().unwrap_or(IpAddr::from([0, 0, 0, 0])),
            names: names.iter().map(|n| (*n).to_owned()).collect(),
            comment: None,
        }
    }

    #[test]
    fn round_trips_every_encoding_and_ending() {
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "a\r\n# ñ\n1.2.3.4 x"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let cases: Vec<(Vec<u8>, Encoding)> = vec![
            (DEFAULT.as_bytes().to_vec(), Encoding::Utf8),
            (
                b"\xEF\xBB\xBF# \xC3\xB1\n1.2.3.4 x".to_vec(),
                Encoding::Utf8Bom,
            ),
            (utf16, Encoding::Utf16LeBom),
            (b"# caf\xE9\r\n10.0.0.1 a\n\r\r\n".to_vec(), Encoding::Ansi),
            (b"\xFF\xFEodd".to_vec(), Encoding::Ansi),
            (b"\xEF\xBB\xBF\xFF".to_vec(), Encoding::Ansi),
            (Vec::new(), Encoding::Utf8),
            (b"no newline at end".to_vec(), Encoding::Utf8),
        ];
        for (bytes, enc) in cases {
            let d = Document::parse(&bytes);
            assert_eq!(d.encoding(), enc, "{bytes:?}");
            assert_eq!(d.to_bytes(), bytes);
        }
    }

    #[test]
    fn reads_entries_enabled_and_commented_out() {
        let d = Document::parse(DEFAULT.as_bytes());
        let e = d.entries();
        assert_eq!(e.len(), 4);
        assert_eq!(e[0].0, 4);
        assert!(!e[0].1.enabled);
        assert_eq!(e[0].1.names, ["rhino.acme.com"]);
        assert_eq!(e[0].1.comment.as_deref(), Some("source server"));
        assert_eq!(e[3].1.addr, "::1".parse::<IpAddr>().unwrap_or(e[0].1.addr));
        assert!(d.problems().is_empty());
        // Not entries: a comment, an address without names, a zone id.
        let d = Document::parse(b"# just text\n10.0.0.1\nfe80::1%3 z\n");
        assert!(d.entries().is_empty());
    }

    #[test]
    fn edits_rewrite_only_their_line() {
        let mut d = Document::parse(DEFAULT.as_bytes());
        d.set_enabled(8, true).unwrap_or(());
        let out = String::from_utf8(d.to_bytes()).unwrap_or_default();
        assert!(out.contains("\r\n127.0.0.1       localhost\r\n"));
        d.set_enabled(8, false).unwrap_or(());
        assert!(
            String::from_utf8(d.to_bytes())
                .unwrap_or_default()
                .contains("\r\n#127.0.0.1       localhost\r\n")
        );
        // Disable then enable is byte-identical, indent kept.
        let src = b"  10.0.0.1 a # c\n";
        let mut d = Document::parse(src);
        assert_eq!(d.set_enabled(0, false), Ok(()));
        assert_eq!(d.to_bytes(), b"  #10.0.0.1 a # c\n");
        assert_eq!(d.set_enabled(0, true), Ok(()));
        assert_eq!(d.to_bytes(), src);

        let mut d = Document::parse(b"# head\n10.0.0.1 a\n10.0.0.2 b");
        let mut e = entry("2001:db8::1", &["c.hostspd.test", "d"]);
        e.comment = Some("lab".into());
        assert_eq!(d.add(&e), Ok(3));
        assert_eq!(d.change(1, &entry("10.0.0.9", &["z"])), Ok(()));
        assert_eq!(d.remove(2), Ok(()));
        assert_eq!(
            d.to_bytes(),
            b"# head\n10.0.0.9 z\n2001:db8::1 c.hostspd.test d # lab\n"
        );
        e.enabled = false;
        assert_eq!(d.change(2, &e), Ok(()));
        assert!(!d.entries()[1].1.enabled);
        // Comments and missing lines are not entries.
        assert_eq!(d.remove(0), Err(Problem::NotAnEntry));
        assert_eq!(d.change(9, &e), Err(Problem::NotAnEntry));
        assert_eq!(d.set_enabled(0, true), Err(Problem::NotAnEntry));

        // New lines use the file's ending and encoding.
        let mut d = Document::parse(b"\xFF\xFEa\x00\r\x00\n\x00");
        assert_eq!(d.add(&entry("10.0.0.1", &["x"])), Ok(1));
        assert_eq!(d.encoding(), Encoding::Utf16LeBom);
        let back = Document::parse(&d.to_bytes());
        assert_eq!(back.entries()[0].1, entry("10.0.0.1", &["x"]));
        let mut d = Document::parse(b"");
        assert_eq!(d.add(&entry("10.0.0.1", &["x"])), Ok(0));
        assert_eq!(d.to_bytes(), b"10.0.0.1 x\r\n");
    }

    #[test]
    fn refuses_invalid_entries() {
        let mut d = Document::parse(b"# caf\xE9\n");
        let bad = |names: &[&str]| entry("10.0.0.1", names);
        let long = "a".repeat(MAX_LABEL_LEN + 1);
        let too_long_name = vec!["a".repeat(MAX_LABEL_LEN); 4].join(".");
        let mut d2 = Document::parse(b"");
        for (names, want) in [
            (vec![], Problem::NoNames),
            (vec!["a"; MAX_NAMES_PER_LINE + 1], Problem::TooManyNames),
            (vec!["ok", "-a"], Problem::BadName(1)),
            (vec!["a-"], Problem::BadName(0)),
            (vec!["a..b"], Problem::BadName(0)),
            (vec!["."], Problem::BadName(0)),
            (vec!["sp ace"], Problem::BadName(0)),
            (vec!["ñ.test"], Problem::BadName(0)),
            (vec![long.as_str()], Problem::BadName(0)),
            (vec![too_long_name.as_str()], Problem::BadName(0)),
        ] {
            assert_eq!(d2.add(&bad(&names)), Err(want), "{names:?}");
        }
        let label = "a".repeat(MAX_LABEL_LEN);
        assert!(d2.add(&bad(&["a_b.x-y.test.", label.as_str()])).is_ok());
        // Nine names of 108 characters fit (FX-21: 992-character lines are read).
        let name108 = format!("{}.{}", "a".repeat(54), "b".repeat(53));
        assert!(d2.add(&bad(&[name108.as_str(); 9])).is_ok());
        let mut e = bad(&["x"]);
        e.comment = Some("x".repeat(MAX_LINE_CHARS));
        assert_eq!(d2.add(&e), Err(Problem::LineTooLong));
        e.comment = Some("two\nlines".into());
        assert_eq!(d2.add(&e), Err(Problem::BadComment));
        e.comment = Some("café".into());
        assert!(d2.add(&e).is_ok(), "UTF-8 file holds it");
        assert_eq!(d.add(&e), Err(Problem::BadComment), "ANSI file does not");
        assert_eq!(d.to_bytes(), b"# caf\xE9\n", "nothing written on refusal");
    }

    #[test]
    fn reports_problems_in_the_file() {
        let long = format!("10.0.0.1 {}", "a ".repeat(MAX_LINE_CHARS));
        let text = format!(
            "10.0.0.1 a B.\n10.0.0.1 b\n# 10.0.0.1 a\n10.0.0.2 a\nnot-an-ip x\n10.0.0.3 -x\n{long}\n"
        );
        let d = Document::parse(text.as_bytes());
        assert_eq!(
            d.problems(),
            [
                (1, Problem::Duplicate(0)),
                (4, Problem::Unreadable),
                (5, Problem::BadName(0)),
                (6, Problem::LineTooLong),
            ]
        );
    }

    /// Fixed-seed fuzz: random bytes and hosts-like text always print back exactly, and a
    /// random edit leaves every other line's bytes alone and re-parses to what was written.
    #[test]
    fn fuzz_round_trip_and_edits() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let pieces: [&[u8]; 12] = [
            b"10.0.0.1",
            b"::1",
            b" ",
            b"\t",
            b"#",
            b"\r\n",
            b"\n",
            b"\r",
            b"a.test",
            b"\xE9",
            b"\xFF\xFE",
            b"\xEF\xBB\xBF",
        ];
        for i in 0..20_000u32 {
            let n = usize::try_from(rnd() % 40).unwrap_or(0);
            let bytes: Vec<u8> = if i % 3 == 0 {
                (0..n).map(|_| rnd() as u8).collect()
            } else {
                (0..n)
                    .flat_map(|_| {
                        pieces[usize::try_from(rnd() % 12).unwrap_or(0)]
                            .iter()
                            .copied()
                    })
                    .collect()
            };
            let mut d = Document::parse(&bytes);
            assert_eq!(d.to_bytes(), bytes);
            let entries = d.entries();
            let Some((line, e)) = entries.first().cloned() else {
                continue;
            };
            let before = d.clone();
            let mut new = e.clone();
            new.names = vec!["z.test".into()];
            new.enabled = rnd() % 2 == 0;
            if d.change(line, &new).is_ok() {
                let back = Document::parse(&d.to_bytes());
                if back.encoding() == d.encoding() {
                    assert_eq!(back.entries()[0].1.names, new.names);
                }
                for (k, l) in d.lines.iter().enumerate() {
                    if k != line {
                        assert_eq!(l, &before.lines[k]);
                    }
                }
            }
            let mut d = before;
            if d.set_enabled(line, !e.enabled).is_ok() && d.set_enabled(line, e.enabled).is_ok() {
                assert_eq!(d.entries(), entries);
            }
        }
    }
}
