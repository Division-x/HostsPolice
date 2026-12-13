//! AGT-01 lab tests of the agent's Windows helpers (ADR-0017 rule 2): run by the lab battery
//! with `-- --ignored`. Assertion messages carry no names or SIDs.
#![cfg(all(windows, feature = "ui"))]

use hostspd_win::{pipe, ui};
use std::process::Command;

/// Regression (AGT-01, found on the lab): `LookupAccountNameW` leaves the buffer length as
/// passed on success, so the agent compared 68 bytes with the pipe owner's SID and refused the
/// real service. The SID must be exactly the one `sc.exe showsid` reports.
#[test]
#[ignore = "needs:windows-lab"]
fn service_sid_is_exactly_the_scm_one() {
    let sid = pipe::service_sid("Dnscache").unwrap();
    let count = usize::from(sid[1]);
    assert_eq!(
        sid.len(),
        8 + 4 * count,
        "SID length matches its sub-authority count"
    );
    let text = pipe::sid_string(&sid).unwrap();
    let out = Command::new("sc.exe")
        .args(["showsid", "Dnscache"])
        .output()
        .unwrap();
    let scm = String::from_utf8_lossy(&out.stdout);
    let want = scm
        .split_whitespace()
        .find(|w| w.starts_with("S-1-5-80-"))
        .unwrap();
    assert_eq!(text, want, "service SID differs from sc.exe showsid");
}

#[test]
#[ignore = "needs:windows-lab"]
fn process_names_only_for_real_pids() {
    let own = ui::process_name(std::process::id()).unwrap();
    assert!(own.to_lowercase().ends_with(".exe"));
    assert!(!own.contains('\\'), "image name only, not the path");
    assert_eq!(ui::process_name(0), None);
    assert_eq!(ui::process_name(u32::MAX - 3), None, "no such process");
}

#[test]
#[ignore = "needs:windows-lab"]
fn one_agent_per_session() {
    let first = ui::single_instance("hostspd-agent-labtest");
    assert!(first.is_some());
    assert!(ui::single_instance("hostspd-agent-labtest").is_none());
    drop(first);
    assert!(ui::single_instance("hostspd-agent-labtest").is_some());
}

/// The documented quiet signals answer without failing (their values depend on the desktop).
#[test]
#[ignore = "needs:windows-lab"]
fn quiet_state_and_desktop_queries_answer() {
    let _ = ui::quiet();
    let _ = ui::spanish_ui();
    let _ = ui::light_taskbar();
    assert!(ui::local_minute() < 24 * 60);
    assert!(ui::primary_dpi() >= 96);
    let (l, t, r, b) = ui::work_area();
    assert!(r > l && b > t);
}
