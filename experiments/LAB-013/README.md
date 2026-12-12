# LAB-013: lab script fixes found during Phase 3

| Field | Value |
|---|---|
| Backlog item | [backlog/items/LAB-013.md](../../backlog/items/LAB-013.md) |
| Windows | Windows 11 Home 26H2, build 26300.10251 |
| Date / operator | 2026-12-12 / Division-x (agent) |
| Lab lock | taken and released by `scripts/lab/winlab.sh` and LAB-012's `lab004.sh` |

## 1. Narrator relaunching itself
On 2026-12-11, Narrator came back on its own three times: in the standard user's session, with
its settings window, and once over the UAC prompt on the secure desktop. Each time it had been
ended by force. Three marks bring it back:
- `HKCU\Software\Microsoft\Narrator\NoRoam\RunningState`;
- `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AccessibilityTemp\narrator` (read on desktop
  switches);
- `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Accessibility\Session<N>\Configuration`
  (the session's AT list; it held `narrator`).

Before, [`../AGT-04/procedure/narrate.ps1`](../AGT-04/procedure/narrate.ps1) cleared only the
first. It now clears all three in its `finally` block, as the elevated console user it runs as.
On the lab the three were cleared by hand on 2026-12-11 and Narrator stayed gone. The changed
script parses on the lab (0 errors). It was not run again: that would start Narrator, and the
cleanup was proved by hand.

## 2. LAB-004 with a standard user at the console
SVC-01's isolation step takes the console user as the owner. It launches its `iso-std` stimulus
from that user's session with a secret file only administrators can read. With the standard test
user at the console, that stimulus never ran: 4/5 identities, 0 leaks
([LAB-012 lab004-run1](../LAB-012/raw/lab004-run1/summary.txt)).
[`testing/lab/regression.ps1`](../../testing/lab/regression.ps1) now checks that precondition
first. If the console user is not in Administrators, it stops with `precondition failed` and changes nothing.

- With `hostspd-user-a` at the console: `precondition failed: console user is not an
  administrator (the isolation identities need one)`. The lock was released and nothing changed
  ([`raw/lab004-precondition/summary.txt`](raw/lab004-precondition/summary.txt)).
- With the temporary administrator at the console, through LAB-012's
  [`lab004.sh`](../LAB-012/procedure/lab004.sh): **PASS against OD-08**, isolation 5/5
  identities, 0 leaks; afterwards the console went back to `hostspd-user-a` and the temporary
  administrator was removed ([`raw/lab004-admin/summary.txt`](raw/lab004-admin/summary.txt)).

## 3. UAC and the foreground
An elevation requested by a window that is not in the foreground gets only a flashing taskbar
shield, no prompt. On a new profile, Start, `SearchHost` or a detection card had taken the
foreground. LAB-012's [`probe.ps1`](../LAB-012/procedure/probe.ps1) `front` mode handles it:
- it brings the target window forward;
- it lifts the foreground lock with a key event;
- it closes a shell surface with Escape.

The LAB-012 and AGT-05 drivers call it before every Save. Later drivers reuse that probe.
FX-22's `uac.ps1` itself is unchanged: it answers a prompt that is already shown.
