//! Agent–writer protocol and the writer's decisions (WRT-01, ADR-0023 rules 3 and 5).
//!
//! A separate protocol from the agent–service one ([`crate::ipc`]). Every message is one frame:
//!
//! ```text
//! version: u8 | kind: u8 | len: u32 LE | body: len bytes
//! ```
//!
//! - Agent → writer kinds are `0x80..`, writer → agent below `0x80`: a frame sent the wrong way
//!   is an unknown kind.
//! - Version, kind, direction and size are judged from the header alone ([`header`]), so a reader
//!   never buffers more than its kind allows ([`max_body`]).
//! - Truncated or malformed bodies and bytes left over are rejected; a decoded frame re-encodes
//!   to the same bytes. Decoding never panics (fuzzed in the tests).
//! - Nothing on the wire is a path, a file name or a command: content bytes, SHA-256 hashes,
//!   `u64` backup identifiers, and for an update (ADR-0032) a version, a signature and the
//!   package bytes (invariant 5).
//!
//! The writer's decisions that need no Windows API live here too: result precedence
//! ([`Code`]'s order), backup names ([`backup_name`], [`parse_backup_name`]), the next backup
//! identifier ([`next_backup_id`]) and retention ([`expired`], [`listed`]).

/// The protocol version this build speaks.
pub const VERSION: u8 = 1;
/// Frame header: version, kind, body length.
pub const HEADER: usize = 6;
/// Largest `hosts` content the writer accepts (ADR-0023 rule 3).
pub const MAX_CONTENT: usize = 4 * 1024 * 1024;
/// Backups kept (OD-16).
pub const KEEP: usize = 20;
/// A SHA-256 digest.
pub type Hash = [u8; 32];

const K_BACKUPS: u8 = 0x01;
const K_RESULT: u8 = 0x02;
const K_SAVE: u8 = 0x80;
const K_LIST: u8 = 0x81;
const K_RESTORE: u8 = 0x82;
const K_UPDATE: u8 = 0x83;
const UPDATE_HEAD: usize = 12 + crate::update::SIG_LEN;
const BACKUP_ENTRY: usize = 8 + 4 + 32;

/// Why a frame was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The buffer ends inside the frame.
    Truncated,
    /// The frame is of another protocol version.
    Version(u8),
    /// No message of this kind exists in this direction.
    UnknownKind(u8),
    /// The body is longer than this kind allows (decoding), or the message does not fit
    /// (encoding).
    Oversize { kind: u8, len: usize },
    /// The body of this kind is not valid.
    Malformed(u8),
}

/// Agent → writer: exactly one operation per elevation, except [`Request::ListBackups`], which
/// may be followed by one [`Request::Restore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Replace `hosts` with `content` if its current bytes hash to `expected` (F-35).
    Save { expected: Hash, content: Vec<u8> },
    /// List the backups (answered with [`Reply::Backups`]).
    ListBackups,
    /// Put backup `backup` back, if the current bytes hash to `expected`.
    Restore { backup: u64, expected: Hash },
    /// Install `msi` if `signature` verifies over its manifest and `version` is above the
    /// writer's own (ADR-0032 §3).
    InstallUpdate {
        version: crate::update::Version,
        signature: [u8; crate::update::SIG_LEN],
        msi: Vec<u8>,
    },
}

/// One backup as the writer lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backup {
    pub id: u64,
    pub size: u32,
    pub sha256: Hash,
}

/// The outcome of one operation. The declaration order is the precedence: when several apply,
/// the smallest wins ([`Code::first`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    /// A code this build does not know: shown as a failure, never as success, and first in
    /// precedence so that combining never turns it into one.
    Unknown(u8),
    /// Protocol error, oversize content, unknown backup identifier. `hosts` unchanged.
    Rejected,
    /// `hosts`, `etc` or the backup folder failed a check. `hosts` unchanged.
    Unsafe,
    /// `hosts` is read-only; the writer does not clear it. `hosts` unchanged.
    ReadOnly,
    /// The current bytes are not the ones the editor loaded. `hosts` unchanged.
    Conflict,
    /// The backup could not be written and flushed. `hosts` unchanged.
    BackupFailed,
    /// The replace failed (`detail`: Win32 error). `hosts` unchanged.
    WriteFailed,
    /// The bytes read back are not the bytes sent. `hosts` changed.
    VerifyFailed,
    /// Saved and verified; the original owner, group or DACL could not be written back.
    SecurityNotRestored,
    /// Verified, then different or gone within the watch window (T12).
    ChangedAfterSave,
    /// Saved and verified; `ipconfig /flushdns` failed (`detail`: exit code).
    FlushFailed,
    /// Saved, verified, descriptor restored, flushed, unchanged through the watch window.
    Saved,
    /// Update: the signature does not verify over the package received (ADR-0032 §3).
    BadSignature,
    /// Update: the package could not be started (`detail`: Win32 error).
    StartFailed,
    /// Update: verified, written to the protected folder and handed to msiexec.
    UpdateStarted,
}

impl Code {
    /// The code that wins when both apply.
    pub fn first(self, other: Self) -> Self {
        self.min(other)
    }

    /// `true` only for [`Code::Saved`].
    pub fn is_saved(self) -> bool {
        self == Self::Saved
    }

    /// Whether `hosts` may differ from what the editor loaded. Unknown codes say yes: the agent
    /// re-reads.
    pub fn hosts_changed(self) -> bool {
        match self {
            Self::Rejected
            | Self::Unsafe
            | Self::ReadOnly
            | Self::Conflict
            | Self::BackupFailed
            | Self::WriteFailed
            | Self::BadSignature
            | Self::StartFailed
            | Self::UpdateStarted => false,
            Self::VerifyFailed
            | Self::SecurityNotRestored
            | Self::ChangedAfterSave
            | Self::FlushFailed
            | Self::Saved
            | Self::Unknown(_) => true,
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::Saved => 0,
            Self::Rejected => 1,
            Self::Unsafe => 2,
            Self::ReadOnly => 3,
            Self::Conflict => 4,
            Self::BackupFailed => 5,
            Self::WriteFailed => 6,
            Self::VerifyFailed => 7,
            Self::SecurityNotRestored => 8,
            Self::ChangedAfterSave => 9,
            Self::FlushFailed => 10,
            Self::BadSignature => 11,
            Self::StartFailed => 12,
            Self::UpdateStarted => 13,
            Self::Unknown(c) => c,
        }
    }

    fn from_u8(c: u8) -> Self {
        match c {
            0 => Self::Saved,
            1 => Self::Rejected,
            2 => Self::Unsafe,
            3 => Self::ReadOnly,
            4 => Self::Conflict,
            5 => Self::BackupFailed,
            6 => Self::WriteFailed,
            7 => Self::VerifyFailed,
            8 => Self::SecurityNotRestored,
            9 => Self::ChangedAfterSave,
            10 => Self::FlushFailed,
            11 => Self::BadSignature,
            12 => Self::StartFailed,
            13 => Self::UpdateStarted,
            c => Self::Unknown(c),
        }
    }
}

/// Writer → agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// At most [`KEEP`] entries, newest first.
    Backups(Vec<Backup>),
    /// The operation's outcome; `detail` is a Win32 error or exit code, or 0.
    Result { code: Code, detail: u32 },
}

/// Maximum body length of a kind, `None` for an unknown kind.
pub fn max_body(kind: u8) -> Option<usize> {
    match kind {
        K_BACKUPS => Some(1 + KEEP * BACKUP_ENTRY),
        K_RESULT => Some(5),
        K_SAVE => Some(32 + MAX_CONTENT),
        K_LIST => Some(0),
        K_RESTORE => Some(8 + 32),
        K_UPDATE => Some(UPDATE_HEAD + crate::update::MAX_MSI),
        _ => None,
    }
}

/// Checks a frame header: version, kind in this direction (`to_writer`: agent → writer) and
/// size. Returns the kind and the body length to read.
pub fn header(buf: &[u8; HEADER], to_writer: bool) -> Result<(u8, usize), Error> {
    let [version, kind, l0, l1, l2, l3] = *buf;
    if version != VERSION {
        return Err(Error::Version(version));
    }
    let max = max_body(kind)
        .filter(|_| (kind >= 0x80) == to_writer)
        .ok_or(Error::UnknownKind(kind))?;
    let len = usize::try_from(u32::from_le_bytes([l0, l1, l2, l3])).unwrap_or(usize::MAX);
    if len > max {
        return Err(Error::Oversize { kind, len });
    }
    Ok((kind, len))
}

impl Request {
    /// Appends this request as one frame.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Self::Save { expected, content } => frame(K_SAVE, &[expected, content], out),
            Self::ListBackups => frame(K_LIST, &[], out),
            Self::Restore { backup, expected } => {
                frame(K_RESTORE, &[&backup.to_le_bytes(), expected], out)
            }
            Self::InstallUpdate {
                version: [a, b, c],
                signature,
                msi,
            } => frame(
                K_UPDATE,
                &[
                    &a.to_le_bytes(),
                    &b.to_le_bytes(),
                    &c.to_le_bytes(),
                    signature,
                    msi,
                ],
                out,
            ),
        }
    }

    /// Decodes the body of a frame whose header [`header`] accepted (`to_writer`).
    pub fn decode_body(kind: u8, body: &[u8]) -> Result<Self, Error> {
        let mut r = Reader(body);
        let msg = match kind {
            K_SAVE => r.array().map(|expected| Self::Save {
                expected,
                content: r.rest().to_vec(),
            }),
            K_LIST => Some(Self::ListBackups),
            K_RESTORE => match (r.u64(), r.array()) {
                (Some(backup), Some(expected)) => Some(Self::Restore { backup, expected }),
                _ => None,
            },
            K_UPDATE => match (r.u32(), r.u32(), r.u32(), r.array()) {
                (Some(a), Some(b), Some(c), Some(signature)) => Some(Self::InstallUpdate {
                    version: [a, b, c],
                    signature,
                    msi: r.rest().to_vec(),
                }),
                _ => None,
            },
            _ => None,
        };
        match msg {
            Some(m) if r.0.is_empty() => Ok(m),
            _ => Err(Error::Malformed(kind)),
        }
    }

    /// Decodes the first frame of `buf`. Returns the request and the bytes it used.
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), Error> {
        let (kind, body, used) = split(buf, true)?;
        Ok((Self::decode_body(kind, body)?, used))
    }
}

impl Reply {
    /// Appends this reply as one frame.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Self::Backups(entries) => {
                let count = u8::try_from(entries.len())
                    .ok()
                    .filter(|&n| usize::from(n) <= KEEP)
                    .ok_or(Error::Oversize {
                        kind: K_BACKUPS,
                        len: entries.len(),
                    })?;
                let mut body = vec![count];
                for b in entries {
                    body.extend_from_slice(&b.id.to_le_bytes());
                    body.extend_from_slice(&b.size.to_le_bytes());
                    body.extend_from_slice(&b.sha256);
                }
                frame(K_BACKUPS, &[&body], out)
            }
            Self::Result { code, detail } => {
                frame(K_RESULT, &[&[code.to_u8()], &detail.to_le_bytes()], out)
            }
        }
    }

    /// Decodes the body of a frame whose header [`header`] accepted (`!to_writer`).
    pub fn decode_body(kind: u8, body: &[u8]) -> Result<Self, Error> {
        let mut r = Reader(body);
        let msg = match kind {
            K_BACKUPS => r.u8().and_then(|n| {
                (usize::from(n) <= KEEP).then_some(())?;
                (0..n)
                    .map(|_| {
                        Some(Backup {
                            id: r.u64()?,
                            size: r.u32()?,
                            sha256: r.array()?,
                        })
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(Self::Backups)
            }),
            K_RESULT => match (r.u8(), r.u32()) {
                (Some(c), Some(detail)) => Some(Self::Result {
                    code: Code::from_u8(c),
                    detail,
                }),
                _ => None,
            },
            _ => None,
        };
        match msg {
            Some(m) if r.0.is_empty() => Ok(m),
            _ => Err(Error::Malformed(kind)),
        }
    }

    /// Decodes the first frame of `buf`. Returns the reply and the bytes it used.
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), Error> {
        let (kind, body, used) = split(buf, false)?;
        Ok((Self::decode_body(kind, body)?, used))
    }
}

fn frame(kind: u8, parts: &[&[u8]], out: &mut Vec<u8>) -> Result<(), Error> {
    let len: usize = parts.iter().map(|p| p.len()).sum();
    match (max_body(kind), u32::try_from(len)) {
        (Some(max), Ok(len32)) if len <= max => {
            out.extend_from_slice(&[VERSION, kind]);
            out.extend_from_slice(&len32.to_le_bytes());
            parts.iter().for_each(|p| out.extend_from_slice(p));
            Ok(())
        }
        _ => Err(Error::Oversize { kind, len }),
    }
}

fn split(buf: &[u8], to_writer: bool) -> Result<(u8, &[u8], usize), Error> {
    let mut r = Reader(buf);
    // The version is judged before completeness, as on a stream.
    if let Some(&v) = buf.first().filter(|&&v| v != VERSION) {
        return Err(Error::Version(v));
    }
    let head = r.array::<HEADER>().ok_or(Error::Truncated)?;
    let (kind, len) = header(&head, to_writer)?;
    let body = r.take(len).ok_or(Error::Truncated)?;
    Ok((kind, body, HEADER + len))
}

/// The file name of backup `id`: `hosts-<id>.bak`, at least 13 digits (ADR-0023 rule 5).
pub fn backup_name(id: u64) -> String {
    format!("hosts-{id:013}.bak")
}

/// The identifier of a backup file name, only for names of exactly [`backup_name`]'s form.
pub fn parse_backup_name(name: &str) -> Option<u64> {
    let digits = name.strip_prefix("hosts-")?.strip_suffix(".bak")?;
    if digits.len() < 13 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let id = digits.parse().ok()?;
    (backup_name(id) == name).then_some(id)
}

/// The identifier for a new backup: the time in ms since the Unix epoch, but always after every
/// existing one, so a clock set back cannot make the new backup the first to expire.
pub fn next_backup_id(now_ms: u64, existing: &[u64]) -> u64 {
    existing
        .iter()
        .max()
        .map_or(now_ms, |&newest| now_ms.max(newest.saturating_add(1)))
}

/// The backups to delete: all but the newest [`KEEP`].
pub fn expired(ids: &[u64]) -> Vec<u64> {
    let mut v = ids.to_vec();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v.split_off(KEEP.min(v.len()))
}

/// The backups to list: the newest [`KEEP`], newest first.
pub fn listed(ids: &[u64]) -> Vec<u64> {
    let mut v = ids.to_vec();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v.truncate(KEEP);
    v
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(u8::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc_req(r: &Request) -> Vec<u8> {
        let mut out = Vec::new();
        r.encode(&mut out).unwrap();
        out
    }

    fn enc_rep(r: &Reply) -> Vec<u8> {
        let mut out = Vec::new();
        r.encode(&mut out).unwrap();
        out
    }

    fn requests() -> Vec<Request> {
        vec![
            Request::Save {
                expected: [7; 32],
                content: b"127.0.0.1 a.test\r\n".to_vec(),
            },
            Request::Save {
                expected: [0; 32],
                content: Vec::new(),
            },
            Request::ListBackups,
            Request::Restore {
                backup: 1_765_000_000_000,
                expected: [9; 32],
            },
            Request::InstallUpdate {
                version: [0, 1, 3],
                signature: [5; 64],
                msi: b"MSI bytes".to_vec(),
            },
        ]
    }

    fn replies() -> Vec<Reply> {
        let b = |i: u64| Backup {
            id: 1_765_000_000_000 + i,
            size: 100 + i as u32,
            sha256: [i as u8; 32],
        };
        vec![
            Reply::Backups(Vec::new()),
            Reply::Backups((0..20).map(b).collect()),
            Reply::Result {
                code: Code::Saved,
                detail: 0,
            },
            Reply::Result {
                code: Code::WriteFailed,
                detail: 32,
            },
            Reply::Result {
                code: Code::Unknown(200),
                detail: 1,
            },
        ]
    }

    #[test]
    fn round_trip() {
        for r in requests() {
            let b = enc_req(&r);
            assert_eq!(Request::decode(&b), Ok((r, b.len())));
        }
        for r in replies() {
            let b = enc_rep(&r);
            assert_eq!(Reply::decode(&b), Ok((r, b.len())));
        }
    }

    #[test]
    fn layout_is_the_adr_one() {
        let b = enc_req(&Request::Restore {
            backup: 0x0102_0304_0506_0708,
            expected: [0xaa; 32],
        });
        assert_eq!(&b[..HEADER], &[1, 0x82, 40, 0, 0, 0]);
        assert_eq!(&b[HEADER..HEADER + 8], &[8, 7, 6, 5, 4, 3, 2, 1]);
        let b = enc_rep(&Reply::Result {
            code: Code::Conflict,
            detail: 5,
        });
        assert_eq!(b, [1, 0x02, 5, 0, 0, 0, 4, 5, 0, 0, 0]);
    }

    #[test]
    fn wrong_direction_version_and_kind_are_rejected() {
        let save = enc_req(&requests()[0]);
        assert_eq!(Reply::decode(&save), Err(Error::UnknownKind(0x80)));
        let result = enc_rep(&replies()[2]);
        assert_eq!(Request::decode(&result), Err(Error::UnknownKind(0x02)));
        let mut v2 = save.clone();
        v2[0] = 2;
        assert_eq!(Request::decode(&v2), Err(Error::Version(2)));
        assert_eq!(Request::decode(&[2]), Err(Error::Version(2)));
        for k in [0x00, 0x03, 0x7f, 0x84, 0xff] {
            assert_eq!(
                header(&[1, k, 0, 0, 0, 0], true),
                Err(Error::UnknownKind(k))
            );
        }
    }

    #[test]
    fn oversize_is_judged_from_the_header() {
        let len = 32 + MAX_CONTENT + 1;
        let mut h = [1, 0x80, 0, 0, 0, 0];
        h[2..].copy_from_slice(&u32::try_from(len).unwrap().to_le_bytes());
        assert_eq!(header(&h, true), Err(Error::Oversize { kind: 0x80, len }));
        assert_eq!(
            header(&[1, 0x80, 0xff, 0xff, 0xff, 0xff], true),
            Err(Error::Oversize {
                kind: 0x80,
                len: u32::MAX as usize
            })
        );
        assert_eq!(
            header(&[1, 0x81, 1, 0, 0, 0], true),
            Err(Error::Oversize { kind: 0x81, len: 1 })
        );
        // The largest content is accepted; one byte more is not encoded.
        let ok = Request::Save {
            expected: [0; 32],
            content: vec![b'x'; MAX_CONTENT],
        };
        assert!(ok.encode(&mut Vec::new()).is_ok());
        let big = Request::Save {
            expected: [0; 32],
            content: vec![b'x'; MAX_CONTENT + 1],
        };
        assert_eq!(
            big.encode(&mut Vec::new()),
            Err(Error::Oversize { kind: 0x80, len })
        );
        let many = Reply::Backups(vec![
            Backup {
                id: 1,
                size: 1,
                sha256: [0; 32]
            };
            KEEP + 1
        ]);
        assert!(many.encode(&mut Vec::new()).is_err());
    }

    #[test]
    fn malformed_and_leftover_bodies_are_rejected() {
        // Save shorter than its hash.
        assert_eq!(
            Request::decode(
                &[1, 0x80, 31, 0, 0, 0]
                    .iter()
                    .copied()
                    .chain([0; 31])
                    .collect::<Vec<_>>()
            ),
            Err(Error::Malformed(0x80))
        );
        // Restore one byte short and one long (the long one is oversize from the header).
        let r = enc_req(&requests()[3]);
        let mut short = r.clone();
        short[2] = 39;
        short.pop();
        assert_eq!(Request::decode(&short), Err(Error::Malformed(0x82)));
        // Backups: count says 2, one entry present.
        let mut b = enc_rep(&Reply::Backups(vec![Backup {
            id: 1,
            size: 2,
            sha256: [3; 32],
        }]));
        b[HEADER] = 2;
        assert_eq!(Reply::decode(&b), Err(Error::Malformed(0x01)));
        // Count over KEEP, with the entries present.
        let mut body = vec![21u8];
        body.extend(std::iter::repeat_n(0u8, 21 * BACKUP_ENTRY));
        assert!(Reply::decode_body(0x01, &body).is_err());
        // Truncated frames.
        let full = enc_req(&requests()[0]);
        for n in 0..full.len() {
            assert_eq!(Request::decode(&full[..n]), Err(Error::Truncated));
        }
    }

    #[test]
    fn update_layout_and_limits() {
        let b = enc_req(&Request::InstallUpdate {
            version: [1, 2, 0x0304_0506],
            signature: [0xee; 64],
            msi: vec![0x4d; 3],
        });
        assert_eq!(&b[..HEADER], &[1, 0x83, 79, 0, 0, 0]);
        assert_eq!(
            &b[HEADER..HEADER + 12],
            &[1, 0, 0, 0, 2, 0, 0, 0, 6, 5, 4, 3]
        );
        assert_eq!(&b[HEADER + 12..HEADER + 76], &[0xee; 64]);
        assert_eq!(&b[HEADER + 76..], &[0x4d; 3]);
        // The largest package is accepted; one byte more is refused from the header.
        let max = UPDATE_HEAD + crate::update::MAX_MSI;
        let mut h = [1, 0x83, 0, 0, 0, 0];
        h[2..].copy_from_slice(&u32::try_from(max).unwrap().to_le_bytes());
        assert_eq!(header(&h, true), Ok((0x83, max)));
        h[2..].copy_from_slice(&u32::try_from(max + 1).unwrap().to_le_bytes());
        assert_eq!(
            header(&h, true),
            Err(Error::Oversize {
                kind: 0x83,
                len: max + 1
            })
        );
        // Shorter than version and signature; an empty package is a valid frame.
        assert_eq!(
            Request::decode_body(0x83, &[0; UPDATE_HEAD - 1]),
            Err(Error::Malformed(0x83))
        );
        assert!(matches!(
            Request::decode_body(0x83, &[0; UPDATE_HEAD]),
            Ok(Request::InstallUpdate { msi, .. }) if msi.is_empty()
        ));
        // The writer never sends it.
        assert_eq!(Reply::decode(&b), Err(Error::UnknownKind(0x83)));
    }

    #[test]
    fn precedence_follows_the_adr_list() {
        use Code::*;
        let order = [
            Rejected,
            Unsafe,
            ReadOnly,
            Conflict,
            BackupFailed,
            WriteFailed,
            VerifyFailed,
            SecurityNotRestored,
            ChangedAfterSave,
            FlushFailed,
            Saved,
            BadSignature,
            StartFailed,
            UpdateStarted,
        ];
        for (i, a) in order.iter().enumerate() {
            for b in &order[i..] {
                assert_eq!(a.first(*b), *a);
                assert_eq!(b.first(*a), *a);
            }
            assert_eq!(Code::from_u8(a.to_u8()), *a);
        }
        assert!(Saved.is_saved());
        assert!(!Unknown(0xee).is_saved());
        assert!(Unknown(0xee).hosts_changed());
        assert!(!Conflict.hosts_changed());
        // Combining with an unknown code never gives success.
        assert_eq!(Saved.first(Unknown(99)), Unknown(99));
        assert_eq!(Rejected.first(Unknown(99)), Unknown(99));
    }

    #[test]
    fn backup_names() {
        assert_eq!(backup_name(1_765_000_000_123), "hosts-1765000000123.bak");
        assert_eq!(backup_name(5), "hosts-0000000000005.bak");
        assert_eq!(
            parse_backup_name("hosts-1765000000123.bak"),
            Some(1_765_000_000_123)
        );
        assert_eq!(parse_backup_name("hosts-0000000000005.bak"), Some(5));
        assert_eq!(
            parse_backup_name("hosts-17650000001234.bak"),
            Some(17_650_000_001_234)
        );
        for bad in [
            "hosts-176500000012.bak",   // 12 digits
            "hosts-00000000000005.bak", // padded beyond 13
            "hosts-1765000000123.BAK",
            "Hosts-1765000000123.bak",
            "hosts-1765000000123.bak ",
            "hosts-+765000000123.bak",
            "hosts-176500000012x.bak",
            "hosts-99999999999999999999.bak", // over u64
            "hosts-1765000000123.bak:ads",
            "..\\hosts-1765000000123.bak",
            "hosts-.bak",
            "hosts",
        ] {
            assert_eq!(parse_backup_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn retention_keeps_the_newest_twenty() {
        let ids: Vec<u64> = (1..=25).rev().collect();
        assert_eq!(expired(&ids), vec![5, 4, 3, 2, 1]);
        assert_eq!(listed(&ids), (6..=25).rev().collect::<Vec<_>>());
        assert!(expired(&ids[..20]).is_empty());
        assert!(expired(&[]).is_empty());
        assert_eq!(listed(&[3, 1, 2]), vec![3, 2, 1]);
    }

    #[test]
    fn next_id_never_goes_back() {
        assert_eq!(next_backup_id(1000, &[]), 1000);
        assert_eq!(next_backup_id(1000, &[10, 999]), 1000);
        assert_eq!(next_backup_id(1000, &[1000]), 1001);
        assert_eq!(next_backup_id(5, &[2000, 10]), 2001);
        assert_eq!(next_backup_id(5, &[u64::MAX]), u64::MAX);
        // The new backup is never the one retention removes first.
        let existing: Vec<u64> = (100..120).collect();
        let id = next_backup_id(1, &existing);
        let mut all = existing.clone();
        all.push(id);
        assert!(!expired(&all).contains(&id));
    }

    /// Fixed-seed fuzz: random bytes and mutated valid frames. A decode never panics, never uses
    /// more bytes than given, and anything accepted re-encodes to exactly the bytes it came from.
    #[test]
    fn fuzz_decoders() {
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let corpus: Vec<Vec<u8>> = requests()
            .iter()
            .map(enc_req)
            .chain(replies().iter().map(enc_rep))
            .collect();
        let mut accepted = 0u32;
        for i in 0..300_000u32 {
            let mut b = if i % 4 == 0 {
                let n = usize::try_from(rnd() % 64).unwrap();
                (0..n).map(|_| rnd() as u8).collect()
            } else {
                let mut b = corpus[usize::try_from(rnd()).unwrap() % corpus.len()].clone();
                for _ in 0..1 + rnd() % 4 {
                    let at = usize::try_from(rnd()).unwrap() % b.len().max(1);
                    match rnd() % 6 {
                        0 if !b.is_empty() => b[at] ^= 1 << (rnd() % 8),
                        1 if !b.is_empty() => b[at] = rnd() as u8,
                        2 => b.truncate(at),
                        3 => b.insert(at.min(b.len()), rnd() as u8),
                        4 if b.len() > HEADER => b[1] = rnd() as u8, // kind
                        _ if b.len() > HEADER => b[2] = rnd() as u8, // length
                        _ => {}
                    }
                }
                b
            };
            if i % 2 == 0 && !b.is_empty() {
                b[0] = VERSION;
            }
            if let Ok((m, used)) = Request::decode(&b) {
                accepted += 1;
                assert!(used <= b.len());
                assert_eq!(enc_req(&m), b[..used]);
            }
            if let Ok((m, used)) = Reply::decode(&b) {
                accepted += 1;
                assert!(used <= b.len());
                assert_eq!(enc_rep(&m), b[..used]);
            }
            if let Some(h) = b.first_chunk::<HEADER>() {
                for dir in [true, false] {
                    if let Ok((kind, len)) = header(h, dir) {
                        assert!(len <= max_body(kind).unwrap());
                    }
                }
            }
        }
        assert!(accepted > 1_000, "the mutations reach the body decoders");
    }
}
