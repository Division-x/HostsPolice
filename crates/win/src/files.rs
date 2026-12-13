//! File and security helpers shared by the hosts writer (feature `writer`) and the agent's side
//! of it (feature `ui`) (WRT-01, ADR-0023). Every handle is owned and closed on drop; every
//! `unsafe` block states its invariant.
//!
//! - [`sha256`]: CNG, `BCryptHash` with the SHA-256 pseudo-handle (ADR-0023 rule 7).
//! - [`File`]: a file or folder opened by handle **without following a reparse point**, with the
//!   checks the writer makes through the handle: attributes, link count, final path, content,
//!   security descriptor.
//! - [`check_protected`] and [`check_folder`]: the level-based protected-path check of FX-22
//!   (ADR-0023 rules 1 and 5).
use crate::sys::Error;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_ALL, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW, GetSecurityInfo,
    SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PUBLIC_P256_MAGIC,
    BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDestroyKey,
    BCryptGenRandom, BCryptHash, BCryptImportKeyPair, BCryptVerifySignature,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_SIZE_INFORMATION, AclSizeInformation,
    DACL_SECURITY_INFORMATION, GROUP_SECURITY_INFORMATION, GetAce, GetAclInformation,
    INHERIT_ONLY_ACE, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, DELETE, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers,
    GetFileInformationByHandle, GetFinalPathNameByHandleW, OPEN_EXISTING, READ_CONTROL, ReadFile,
    VOLUME_NAME_DOS, WRITE_DAC, WRITE_OWNER, WriteFile,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

pub(crate) fn last(call: &'static str) -> Error {
    // SAFETY: no preconditions.
    Error::Win32 {
        call,
        code: unsafe { GetLastError() },
    }
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(crate) fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// A path from a UTF-16 buffer filled by the system, up to its first NUL.
pub(crate) fn path_from(buf: &[u16]) -> PathBuf {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    PathBuf::from(OsString::from_wide(buf.get(..n).unwrap_or_default()))
}

/// An owned kernel handle, closed on drop.
#[derive(Debug)]
pub(crate) struct Handle(pub(crate) HANDLE);

// SAFETY: a kernel handle is a process-wide value; any thread may use or close it. It is closed
// once, in `drop`, after every borrow has ended.
unsafe impl Send for Handle {}
// SAFETY: as above; the calls made through `&Handle` are thread-safe on one handle.
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a valid handle owned by this value and closed only here.
        unsafe { CloseHandle(self.0) };
    }
}

/// Memory returned by a Win32 call that must be released with `LocalFree`.
#[derive(Debug)]
pub(crate) struct Local(pub(crate) *mut core::ffi::c_void);

// SAFETY: the block is only read after creation; LocalFree may be called from any thread.
unsafe impl Send for Local {}

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: allocated by the Win32 call that produced it, freed once here.
        unsafe { LocalFree(self.0) };
    }
}

/// SHA-256 of `data` through CNG (ADR-0023 rule 7).
pub fn sha256(data: &[u8]) -> Result<[u8; 32], Error> {
    let mut out = [0u8; 32];
    let len = u32::try_from(data.len()).map_err(|_| Error::Win32 {
        call: "BCryptHash (input over 4 GiB)",
        code: 0,
    })?;
    // SAFETY: the SHA-256 pseudo-handle needs no open or close; no secret; `data` is readable
    // for `len` bytes and `out` writable for 32, the digest size.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            data.as_ptr(),
            len,
            out.as_mut_ptr(),
            32,
        )
    };
    if status != 0 {
        return Err(Error::Win32 {
            call: "BCryptHash",
            code: status as u32,
        });
    }
    Ok(out)
}

/// `STATUS_INVALID_SIGNATURE`.
const INVALID_SIGNATURE: i32 = 0xC000_A000_u32 as i32;

struct Key(BCRYPT_KEY_HANDLE);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: a key BCryptImportKeyPair returned, destroyed once, here.
        unsafe { BCryptDestroyKey(self.0) };
    }
}

/// ECDSA P-256 over SHA-256 (ADR-0032 §1): whether `signature` (`r || s`) is `key`'s (`X || Y`)
/// over `message`. `Ok(false)` for a signature that does not verify; `Err` if CNG fails
/// otherwise (the caller refuses then too).
pub fn verify_p256(key: &[u8; 64], message: &[u8], signature: &[u8; 64]) -> Result<bool, Error> {
    let digest = sha256(message)?;
    let mut blob = Vec::with_capacity(8 + 64);
    blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(key);
    let mut h: BCRYPT_KEY_HANDLE = null_mut();
    // SAFETY: the P-256 ECDSA pseudo-handle needs no open or close; `blob` is a
    // BCRYPT_ECCKEY_BLOB header followed by X and Y, readable for its length; `h` receives a key
    // owned by `Key` below.
    let status = unsafe {
        BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut h,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        )
    };
    if status != 0 {
        return Err(Error::Win32 {
            call: "BCryptImportKeyPair",
            code: status as u32,
        });
    }
    let key = Key(h);
    // SAFETY: `key.0` is live; no padding for ECDSA; the digest is 32 bytes and the signature
    // 64, both readable.
    let status = unsafe {
        BCryptVerifySignature(
            key.0,
            null(),
            digest.as_ptr(),
            32,
            signature.as_ptr(),
            64,
            0,
        )
    };
    match status {
        0 => Ok(true),
        INVALID_SIGNATURE => Ok(false),
        s => Err(Error::Win32 {
            call: "BCryptVerifySignature",
            code: s as u32,
        }),
    }
}

/// 16 lowercase hex digits from the system RNG.
#[cfg(feature = "writer")]
pub(crate) fn random_hex16() -> Result<String, Error> {
    let mut b = [0u8; 8];
    // SAFETY: `b` is writable for 8 bytes; no algorithm handle with the system-preferred flag.
    let status = unsafe {
        BCryptGenRandom(
            null_mut(),
            b.as_mut_ptr(),
            8,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(Error::Win32 {
            call: "BCryptGenRandom",
            code: status as u32,
        });
    }
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// The string form (`S-1-…`) of a SID the system handed out.
pub(crate) fn sid_string(sid: PSID) -> Option<String> {
    let mut out = null_mut();
    // SAFETY: `sid` is a valid SID from a security descriptor that the caller keeps alive; `out`
    // receives a LocalAlloc'd string, freed below.
    if unsafe { ConvertSidToStringSidW(sid, &mut out) } == 0 {
        return None;
    }
    let _free = Local(out.cast());
    // SAFETY: `out` is a NUL-terminated UTF-16 string from the call above.
    let len = (0..).take_while(|&i| unsafe { *out.add(i) } != 0).count();
    // SAFETY: `len` u16s up to the terminator are valid.
    String::from_utf16(unsafe { std::slice::from_raw_parts(out, len) }).ok()
}

/// The owner, group and DACL read from a file, kept to write back (ADR-0023 rule 4 step 7).
#[derive(Debug)]
pub struct Descriptor {
    /// The self-relative descriptor as read: owner, group, DACL and control bits. Written back
    /// as it is (no inheritance recomputation), so the file ends exactly as before.
    pub(crate) sd: Local,
    pub(crate) owner: PSID,
    pub(crate) dacl: *mut ACL,
}

// SAFETY: the pointers point into `_sd`, owned by this value and never written after creation.
unsafe impl Send for Descriptor {}

impl Descriptor {
    /// The owner as `S-1-…`.
    pub fn owner_sid(&self) -> Option<String> {
        sid_string(self.owner)
    }

    /// Owner, group and DACL as SDDL, control bits included (lab comparisons).
    pub fn sddl(&self) -> Option<String> {
        let mut out = null_mut();
        // SAFETY: `self.sd` is a valid self-relative descriptor; `out` receives a LocalAlloc'd
        // string, freed below.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                self.sd.0,
                SDDL_REVISION_1,
                OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut out,
                null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        let _free = Local(out.cast());
        // SAFETY: `out` is a NUL-terminated UTF-16 string from the call above.
        let len = (0..).take_while(|&i| unsafe { *out.add(i) } != 0).count();
        // SAFETY: `len` u16s up to the terminator are valid.
        String::from_utf16(unsafe { std::slice::from_raw_parts(out, len) }).ok()
    }
}

/// A file or folder opened by handle without following a reparse point.
#[derive(Debug)]
pub struct File(pub(crate) Handle);

impl File {
    /// Opens `path` with `FILE_FLAG_OPEN_REPARSE_POINT` (and `FILE_FLAG_BACKUP_SEMANTICS` for a
    /// folder). `share` and `disposition` as `CreateFileW`'s.
    pub(crate) fn open(
        path: &Path,
        access: u32,
        share: u32,
        disposition: u32,
        folder: bool,
    ) -> Result<Self, Error> {
        let p = wide_path(path);
        let flags = FILE_FLAG_OPEN_REPARSE_POINT
            | if folder {
                FILE_FLAG_BACKUP_SEMANTICS
            } else {
                0
            };
        // SAFETY: `p` is NUL-terminated; no security attributes or template.
        let h = unsafe {
            CreateFileW(
                p.as_ptr(),
                access,
                share,
                null(),
                disposition,
                flags,
                null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(last("CreateFileW"));
        }
        Ok(Self(Handle(h)))
    }

    /// Opens a file or folder to read its attributes and security (no data access).
    pub fn open_level(path: &Path) -> Result<Self, Error> {
        Self::open(
            path,
            READ_CONTROL | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            OPEN_EXISTING,
            true,
        )
    }

    pub(crate) fn info(&self) -> Result<BY_HANDLE_FILE_INFORMATION, Error> {
        // SAFETY: plain-data structure, all-zero is valid.
        let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: valid handle; `i` is writable.
        if unsafe { GetFileInformationByHandle(self.0.0, &mut i) } == 0 {
            return Err(last("GetFileInformationByHandle"));
        }
        Ok(i)
    }

    /// `true` if the opened object is itself a reparse point.
    /// The file's identity on its volume: volume serial number and file index. A newly written
    /// file always has another one, even under the same name with the same times and size
    /// (ADR-0027: NTFS tunnelling keeps the creation time; LAB-014 run7).
    pub fn identity(&self) -> Result<u128, Error> {
        let i = self.info()?;
        let index = (u64::from(i.nFileIndexHigh) << 32) | u64::from(i.nFileIndexLow);
        Ok((u128::from(i.dwVolumeSerialNumber) << 64) | u128::from(index))
    }

    pub fn is_reparse_point(&self) -> Result<bool, Error> {
        Ok(self.info()?.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0)
    }

    /// The number of hard links to the file.
    pub fn links(&self) -> Result<u32, Error> {
        Ok(self.info()?.nNumberOfLinks)
    }

    /// The normalized DOS path of the open object (`\\?\C:\…`).
    pub fn final_path(&self) -> Result<PathBuf, Error> {
        let mut buf = vec![0u16; 1024];
        // SAFETY: `buf` is writable for its length in u16s.
        let n = unsafe {
            GetFinalPathNameByHandleW(
                self.0.0,
                buf.as_mut_ptr(),
                buf.len() as u32,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        } as usize;
        if n == 0 || n >= buf.len() {
            return Err(last("GetFinalPathNameByHandleW"));
        }
        Ok(path_from(&buf))
    }

    /// Reads from the current position to the end; more than `limit` bytes is `Ok(None)`.
    pub fn read_to_end(&self, limit: usize) -> Result<Option<Vec<u8>>, Error> {
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            // SAFETY: `buf` is writable for its length; synchronous handle, no OVERLAPPED.
            if unsafe {
                ReadFile(
                    self.0.0,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut n,
                    null_mut(),
                )
            } == 0
            {
                return Err(last("ReadFile"));
            }
            if n == 0 {
                return Ok(Some(out));
            }
            out.extend_from_slice(buf.get(..n as usize).unwrap_or_default());
            if out.len() > limit {
                return Ok(None);
            }
        }
    }

    #[cfg(feature = "writer")]
    pub(crate) fn write_all(&self, mut data: &[u8]) -> Result<(), Error> {
        while !data.is_empty() {
            let len = u32::try_from(data.len()).unwrap_or(u32::MAX);
            let mut n = 0u32;
            // SAFETY: `data` is readable for `len` bytes; synchronous handle, no OVERLAPPED.
            if unsafe { WriteFile(self.0.0, data.as_ptr(), len, &mut n, null_mut()) } == 0 {
                return Err(last("WriteFile"));
            }
            data = data.get(n as usize..).unwrap_or_default();
        }
        Ok(())
    }

    #[cfg(feature = "writer")]
    pub(crate) fn flush(&self) -> Result<(), Error> {
        // SAFETY: valid handle opened for writing.
        if unsafe { FlushFileBuffers(self.0.0) } == 0 {
            return Err(last("FlushFileBuffers"));
        }
        Ok(())
    }

    /// Owner, group and DACL (needs `READ_CONTROL`).
    pub fn security(&self) -> Result<Descriptor, Error> {
        let (mut owner, mut group, mut dacl, mut sd): (PSID, PSID, *mut ACL, PSECURITY_DESCRIPTOR) =
            (null_mut(), null_mut(), null_mut(), null_mut());
        // SAFETY: valid handle; the out pointers point into `sd`, a LocalAlloc'd descriptor that
        // `Descriptor` owns and frees.
        let code = unsafe {
            GetSecurityInfo(
                self.0.0,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                &mut group,
                &mut dacl,
                null_mut(),
                &mut sd,
            )
        };
        if code != 0 {
            return Err(Error::Win32 {
                call: "GetSecurityInfo",
                code,
            });
        }
        let sd = Local(sd);
        Ok(Descriptor { sd, owner, dacl })
    }
}

/// Why a path is not protected (ADR-0023 rules 1 and 5). Paths and SIDs are for the user's
/// message and the lab; they are never logged (invariant 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unprotected {
    /// A level is a reparse point.
    ReparsePoint(PathBuf),
    /// A level's owner is not SYSTEM, Administrators or TrustedInstaller.
    Owner(PathBuf, String),
    /// Another SID holds a right that counts at this level.
    Right {
        path: PathBuf,
        sid: String,
        mask: u32,
    },
    /// The DACL holds an entry this check cannot judge, or no DACL at all (everyone may write).
    Dacl(PathBuf),
    /// A level could not be opened or read.
    Io(PathBuf, Error),
}

impl std::fmt::Display for Unprotected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReparsePoint(p) => write!(f, "{} is a reparse point", p.display()),
            Self::Owner(p, s) => write!(f, "{} is owned by {s}", p.display()),
            Self::Right { path, sid, mask } => {
                write!(f, "{sid} holds 0x{mask:x} on {}", path.display())
            }
            Self::Dacl(p) => write!(f, "{} has a DACL this check cannot judge", p.display()),
            Self::Io(p, e) => write!(f, "{}: {e}", p.display()),
        }
    }
}

/// SYSTEM, Administrators, TrustedInstaller.
const TRUSTED: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];

const FILE_WRITE_DATA: u32 = 0x2; // also FILE_ADD_FILE on a folder
const FILE_APPEND_DATA: u32 = 0x4; // also FILE_ADD_SUBDIRECTORY
const FILE_WRITE_EA: u32 = 0x10;
const FILE_DELETE_CHILD: u32 = 0x40;
const FILE_WRITE_ATTRIBUTES: u32 = 0x100;

/// Rights that count on the file itself: any write-type right.
pub const FILE_RIGHTS: u32 = FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | FILE_WRITE_EA
    | FILE_WRITE_ATTRIBUTES
    | DELETE
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_WRITE
    | GENERIC_ALL;
/// Rights that count on the folder holding it: add file or folder, delete, ACL or owner.
pub const FOLDER_RIGHTS: u32 = FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | DELETE
    | FILE_DELETE_CHILD
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_WRITE
    | GENERIC_ALL;
/// Rights that count on the folders above: delete, delete child, ACL or owner. Creating a new
/// sibling folder (Authenticated Users on `C:\`) does not let anyone swap the path (FX-22).
pub const ABOVE_RIGHTS: u32 = DELETE | FILE_DELETE_CHILD | WRITE_DAC | WRITE_OWNER | GENERIC_ALL;

/// One level: not a reparse point, a trusted owner, and no other SID with an allowed,
/// effective (not inherit-only) entry holding any of `rights`. Deny entries are ignored; an
/// allow entry of another type, or a missing DACL, fails.
pub fn check_level(path: &Path, rights: u32) -> Result<(), Unprotected> {
    let io = |e| Unprotected::Io(path.to_path_buf(), e);
    let f = File::open_level(path).map_err(io)?;
    if f.is_reparse_point().map_err(io)? {
        return Err(Unprotected::ReparsePoint(path.to_path_buf()));
    }
    let sd = f.security().map_err(io)?;
    let owner = sd.owner_sid().unwrap_or_default();
    if !TRUSTED.contains(&owner.as_str()) {
        return Err(Unprotected::Owner(path.to_path_buf(), owner));
    }
    if sd.dacl.is_null() {
        return Err(Unprotected::Dacl(path.to_path_buf()));
    }
    // SAFETY: plain-data structure, all-zero is valid.
    let mut size: ACL_SIZE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `sd.dacl` is a valid ACL inside the descriptor `sd` keeps alive; `size` is
    // writable for its own size.
    let ok = unsafe {
        GetAclInformation(
            sd.dacl,
            (&raw mut size).cast(),
            size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
    };
    if ok == 0 {
        return Err(io(last("GetAclInformation")));
    }
    for i in 0..size.AceCount {
        let mut ace = null_mut();
        // SAFETY: `i` is below the ACL's entry count; `ace` receives a pointer into the ACL.
        if unsafe { GetAce(sd.dacl, i, &mut ace) } == 0 {
            return Err(io(last("GetAce")));
        }
        // SAFETY: every ACE starts with an ACE_HEADER; the pointer is inside the live ACL.
        let header = unsafe { *ace.cast::<ACE_HEADER>() };
        if u32::from(header.AceFlags) & INHERIT_ONLY_ACE != 0 {
            continue;
        }
        match header.AceType {
            // ACCESS_DENIED_ACE_TYPE: only takes rights away.
            1 => continue,
            // ACCESS_ALLOWED_ACE_TYPE
            0 => {}
            _ => return Err(Unprotected::Dacl(path.to_path_buf())),
        }
        let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
        // SAFETY: an ACCESS_ALLOWED_ACE (type 0): mask, then the SID starting at `SidStart`,
        // inside the live ACL.
        let (mask, sid) = unsafe { ((*allowed).Mask, (&raw mut (*allowed).SidStart).cast()) };
        let sid = sid_string(sid).unwrap_or_default();
        if mask & rights != 0 && !TRUSTED.contains(&sid.as_str()) {
            return Err(Unprotected::Right {
                path: path.to_path_buf(),
                sid,
                mask,
            });
        }
    }
    Ok(())
}

/// The protected-path check of ADR-0023 rule 1 (FX-22), from `file` up to the volume root:
/// [`FILE_RIGHTS`] on the file, [`FOLDER_RIGHTS`] on its folder, [`ABOVE_RIGHTS`] above.
pub fn check_protected(file: &Path) -> Result<(), Unprotected> {
    for (level, p) in file.ancestors().enumerate() {
        let rights = match level {
            0 => FILE_RIGHTS,
            1 => FOLDER_RIGHTS,
            _ => ABOVE_RIGHTS,
        };
        check_level(p, rights)?;
    }
    Ok(())
}

/// A folder the writer owns (ADR-0023 rule 5): [`FOLDER_RIGHTS`] at that level.
pub fn check_folder(folder: &Path) -> Result<(), Unprotected> {
    check_level(folder, FOLDER_RIGHTS)
}

/// `GetSystemDirectoryW` (`C:\Windows\System32`).
pub fn system_dir() -> Result<PathBuf, Error> {
    let mut buf = [0u16; 260];
    // SAFETY: `buf` is writable for its length in u16s.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Err(last("GetSystemDirectoryW"));
    }
    Ok(path_from(&buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostspd_core::update::{RELEASE_KEY, TEST_KEY, TEST_SIGNATURE, manifest};

    /// ADR-0032: the fixed vector made with `scripts/release/sign.py`'s code and a test key.
    #[test]
    fn p256_signature_vectors() {
        let msi = sha256(b"test msi").unwrap();
        let m = manifest([1, 2, 3], &msi);
        assert_eq!(verify_p256(&TEST_KEY, &m, &TEST_SIGNATURE), Ok(true));
        // Another version, another package, another key, a changed signature: refused.
        assert_eq!(
            verify_p256(&TEST_KEY, &manifest([1, 2, 4], &msi), &TEST_SIGNATURE),
            Ok(false)
        );
        let other = sha256(b"test msj").unwrap();
        assert_eq!(
            verify_p256(&TEST_KEY, &manifest([1, 2, 3], &other), &TEST_SIGNATURE),
            Ok(false)
        );
        assert_eq!(verify_p256(&RELEASE_KEY, &m, &TEST_SIGNATURE), Ok(false));
        for i in [0, 31, 32, 63] {
            let mut bad = TEST_SIGNATURE;
            bad[i] ^= 1;
            assert_eq!(verify_p256(&TEST_KEY, &m, &bad), Ok(false), "byte {i}");
        }
        assert!(!matches!(verify_p256(&TEST_KEY, &m, &[0; 64]), Ok(true)));
        // A point not on the curve is not a key.
        assert!(verify_p256(&[0; 64], &m, &TEST_SIGNATURE).is_err());
    }
}
