//! WRT-01 lab tests of the hosts writer's Windows checks (ADR-0023, ADR-0017 rule 2): run by the
//! lab battery, elevated, with `-- --ignored`. They work on files they create under the
//! temporary folder and only read `hosts`. Assertion messages carry no names or SIDs.
#![cfg(all(windows, feature = "writer", feature = "ui"))]

use hostspd_win::files::{File, Unprotected, check_level, check_protected, sha256};
use hostspd_win::writer::{self, Check, OwnerWrite};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A fresh folder under the temporary folder, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> std::io::Result<Self> {
        let p = std::env::temp_dir().join(format!("hostspd-wrt01-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p)?;
        Ok(Self(p))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = Command::new("cmd")
            .args(["/c", "rmdir", "/s", "/q"])
            .arg(&self.0)
            .status();
    }
}

fn junction(link: &Path, target: &Path) -> bool {
    Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
#[ignore = "needs:windows-lab"]
fn sha256_is_cng_sha256() {
    let h = sha256(b"abc").unwrap();
    assert_eq!(
        h[..4],
        [0xba, 0x78, 0x16, 0xbf],
        "SHA-256(\"abc\") starts ba7816bf"
    );
    assert_eq!(h[28..], [0xf2, 0x00, 0x15, 0xad]);
}

#[test]
#[ignore = "needs:windows-lab"]
fn system_binary_is_protected_and_temp_is_not() {
    let ipconfig = writer::system_dir().unwrap().join("ipconfig.exe");
    assert_eq!(check_protected(&ipconfig), Ok(()));
    let s = Scratch::new("prot").unwrap();
    let f = s.0.join("w.exe");
    std::fs::write(&f, b"x").unwrap();
    assert!(
        check_protected(&f).is_err(),
        "a temp-folder file is not protected"
    );
}

#[test]
#[ignore = "needs:windows-lab"]
fn reparse_points_are_refused() {
    let s = Scratch::new("reparse").unwrap();
    let real = s.0.join("real");
    std::fs::create_dir(&real).unwrap();
    let link = s.0.join("etc");
    assert!(junction(&link, &real), "mklink /J");
    // A level that is a reparse point fails the protected-path check before its owner counts.
    assert!(matches!(
        check_level(&link, 0),
        Err(Unprotected::ReparsePoint(_))
    ));
    // `etc` as a junction (ADR-0023 rule 4 step 2).
    assert!(matches!(writer::open_etc(&link), Err(Check::ReparsePoint)));
    // A file symbolic link in place of `hosts`.
    let target = real.join("hosts");
    std::fs::write(&target, b"127.0.0.1 x\r\n").unwrap();
    let sym = s.0.join("hosts");
    std::os::windows::fs::symlink_file(&target, &sym).unwrap();
    assert!(matches!(
        writer::Locked::open(&sym),
        Err(Check::ReparsePoint)
    ));
    assert!(matches!(
        writer::open_checked(&sym),
        Err(Check::ReparsePoint)
    ));
}

#[test]
#[ignore = "needs:windows-lab"]
fn extra_hard_link_is_refused() {
    let s = Scratch::new("links").unwrap();
    let f = s.0.join("hosts");
    std::fs::write(&f, b"127.0.0.1 x\r\n").unwrap();
    assert!(writer::Locked::open(&f).is_ok(), "one link: accepted");
    std::fs::hard_link(&f, s.0.join("other")).unwrap();
    assert!(matches!(writer::Locked::open(&f), Err(Check::Links(2))));
    assert!(matches!(writer::delete_checked(&f), Err(Check::Links(2))));
    assert!(f.exists(), "a refused delete deletes nothing");
}

#[test]
#[ignore = "needs:windows-lab"]
fn unexpected_final_path_is_refused() {
    let s = Scratch::new("path").unwrap();
    let real = s.0.join("real");
    std::fs::create_dir(&real).unwrap();
    std::fs::write(real.join("hosts"), b"x").unwrap();
    let via = s.0.join("via");
    assert!(junction(&via, &real), "mklink /J");
    // The file itself is fine; the path through a junction resolves elsewhere.
    assert!(matches!(
        writer::open_checked(&via.join("hosts")),
        Err(Check::Path(_))
    ));
}

/// HYP2 (ADR-0023): owner SYSTEM written back from an elevated token. Prints whether it needed
/// `SeRestorePrivilege`; the descriptor must end byte-for-byte as the source's.
#[test]
#[ignore = "needs:windows-lab"]
fn descriptor_written_back_exactly() {
    let (_, hosts) = writer::hosts_paths().unwrap();
    let src = File::open_level(&hosts).unwrap().security().unwrap();
    assert_eq!(
        src.owner_sid().as_deref(),
        Some("S-1-5-18"),
        "hosts owner is SYSTEM"
    );
    let s = Scratch::new("sd").unwrap();
    let f = s.0.join("hosts");
    std::fs::write(&f, b"x").unwrap();
    let how = writer::restore_security(&f, &src).unwrap();
    eprintln!(
        "owner write: {}",
        match how {
            OwnerWrite::Plain => "plain",
            OwnerWrite::WithRestorePrivilege => "SeRestorePrivilege",
        }
    );
    let got = File::open_level(&f).unwrap().security().unwrap();
    assert_eq!(got.sddl(), src.sddl(), "descriptor identical");
}
