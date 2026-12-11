# LAB-012: Phase 3 exit run (hosts management end to end)

| Field | Value |
|---|---|
| Experiment ID | LAB-012 runs 1–11, plus LAB-004 runs |
| Backlog item | [backlog/items/LAB-012.md](../../backlog/items/LAB-012.md) |
| Question | Do the editor (AGT-04) and the writer (WRT-01) do on the lab what F-32..F-35 and OD-15..OD-19 ask, for a standard user and for an administrator, with every refusal case, and leave the lab as found? |
| Hypothesis | Stated before the runs: yes; the Defender case saves, shows the note and is not reverted (FX-21) |
| Related requirements | F-02, F-32..F-35, OD-14..OD-19 |
| Related ADRs | ADR-0017, ADR-0019, ADR-0022, ADR-0023, ADR-0024 |
| Related claims | C-55, C-56 |
| Git commit | first line of each `raw/<run>/log.txt` (the passing runs: `4409603` and `348ed9e`, same product and driver code) |
| Windows | Windows 11 Home 26H2, build 26300.10251, x64 (validated by FX-24) |
| Environment | Lab laptop; console users `hostspd-user-a` (standard) and `hostspd-admin-t` (temporary administrator, random password generated on the lab, deleted at teardown); UAC answered by FX-22's `uac.ps1` as SYSTEM on the secure desktop |
| Date / operator | 2026-12-11 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/run.sh`](procedure/run.sh); released only when the state after equals the state before |

## Procedure
[`procedure/run.sh`](procedure/run.sh) `<run>` drives everything from the workstation through
[`lab.sh`](procedure/lab.sh), [`ed.ps1`](procedure/ed.ps1) (lab side) and
[`probe.ps1`](procedure/probe.ps1) (UI Automation in the console user's session):

1. Lock; record the state (hosts hash, SDDL, attributes, product folders, temporary admin,
   services, tasks, agent processes, active Defender threats, Narrator, console user).
2. Build the branch on the lab; install the service and writer under test names; a hosts fixture
   with four `lab012-*` entries; create the temporary administrator.
3. **Standard user** (credential prompt, answered with the temporary administrator):
   - U1: a new name does not resolve; add `192.0.2.60 lab012-u.hostspd.test`, save → banner,
     line written, SDDL and attributes kept, one backup, a later resolution gets the address,
     and the product's card says `Confirmed`.
   - U2: prompt answered No → "not saved, cancelled" banner, hosts unchanged.
   - U3: `hosts` read-only → refusal banner, hosts unchanged.
   - U4: a second hard link to `hosts` → "not where expected" refusal, hosts unchanged.
   - U5: another program appends a line while an edit is pending → the conflict dialog shows the
     external line; "keep editing" and Save → the writer refuses the stale save (`Conflict`) and
     the dialog returns; hosts unchanged; "reload" → no changes left.
   - U6: backups listed; the oldest restored → "backup restored" banner, hosts equal to the
     fixture byte for byte.
4. **Administrator** (consent prompt, Yes), after a switch of the console to that account:
   - A1: add `192.0.2.62 lab012-adm.hostspd.test`, save → banner, a later resolution gets it,
     one more backup.
   - A2 (only if Defender had no active threat before): add
     `0.0.0.0 settings-win.data.microsoft.com`, save → banner with the Defender note; after 20 s
     the entry is still there; Defender's events 1116/1117 since the save are recorded;
     `Remove-MpThreat` only if the run itself raised a threat.
5. Console back to the standard user, administrator signed out and deleted, teardown, state
   compared with the state before.

## Results

| Run | Commit | Result | Cause of failure |
|---|---|---|---|
| run1 | `262e4ab` | FAIL (8) | driver: the console switch to the administrator got an array where a hashtable was needed; accented text matched as UTF-8 |
| run2 | `fe3210c` | FAIL (15) | driver: entry fields set before the new row existed |
| run3 | `16a90ab` | FAIL (15) | driver: `LC_ALL=C` also broke the UTF-8 commands sent to the lab |
| run4 | `59f899d` | FAIL (5) | lab: the new profile's first sign-in opened Start, which held the foreground; Windows then gave the elevation only a flashing taskbar shield, no prompt. The editor showed its "waiting for approval" dialog with the hint about the shield, as designed |
| run5 | `a36ba34` | FAIL (3) | same, later: a detection card's probe took the foreground before A2 |
| run6 | `423fd76` | FAIL (4) | the foreground lock refused the driver's "bring to front" |
| run7 | `cd035e9` | FAIL (4) | `SearchHost` (a shell surface) held the foreground |
| run8 | `bb8d76e` | FAIL (2) | Defender raised no event 1116; the driver's key-driven row delete missed |
| run9 | `cdd8457` | FAIL (2) | the driver's row delete through the menu item missed |
| **run10** | `4409603` | **PASS (28/28)** | — |
| **run11** | `348ed9e` | **PASS (28/28)** | — |

Every failure was in the driver or the lab's state; no product code changed between run1 and
run11. Both passing runs ended with the state after equal to the state before (hosts
`2D6BDFB3…E57085`, SDDL and attributes unchanged) and the lock released.

### Findings
- **Defender** raised no event 1116 in runs 8–11 for `0.0.0.0 settings-win.data.microsoft.com`
  written by the writer, where FX-21 saw one 2 s after a PowerShell write (signatures have
  changed since; 1.465.39.0 on 2026-12-11). The entry stayed; the note was shown. The 1116 event is
  Defender's choice, so the driver records it and does not check it; ADR-0023 §6 needs only that
  the save stands with the note.
- **Foreground and UAC:** an elevation requested by a window that is not in the foreground gets
  a flashing taskbar shield, not the prompt. The waiting dialog's hint covers that case. Drivers
  must bring the window to the front first ([LAB-013](../../backlog/items/LAB-013.md)).
- **Ending `consent.exe`** while the editor waits makes Windows show its own "Restrictions" box
  (no `SEE_MASK_FLAG_NO_UI`): [AGT-05](../../backlog/items/AGT-05.md).
- **No Cancel in the waiting dialog** (deviation from DES-01): owner decision 2026-12-11, kept
  without it. The UAC prompt has its own "No", and the agent cannot close that prompt.
- The row delete is not in the run (AGT-04's manual runs covered it); A2's entry stays until the
  teardown restores `hosts`.

### LAB-004
`raw/lab004-run1/` (standard user at the console): FAIL on isolation only, 4/5 identities,
0 leaks, 0 unknown SIDs. Everything else passed. SVC-01's isolation step takes the console user
as the owner and needs an administrator. A standard console user cannot read the `iso-std`
stimulus's secret file, so that stimulus never ran. [`procedure/lab004.sh`](procedure/lab004.sh)
puts the temporary administrator at the console for the run; result below.

`raw/lab004-run2/` (commit `1553b64`, temporary administrator at the console): **PASS against
OD-08**. 0 false `Confirmed` in 2,062 negatives and 550 collisions; recall 550/550; P95 65 ms;
working set 7.8 MB; idle CPU 0.24 %; isolation 5/5 identities, 0 leaks, 0 unknown SIDs; service
stop clean; restore ok. Afterwards the console went back to the standard user, and the
administrator was signed out and deleted.

## Raw evidence
`raw/<run>/`: `log.txt` (every check with its evidence on failure), `state-before.json`,
`state-after.json`, final screenshots of both sessions. `raw/lab004-run*/`: LAB-004's summary
and sanitized run files.

## Limitations
- One lab, one build (26300.10251), Spanish UI only in the run (English is covered by the
  battery and unit tests).
- The administrator is a fresh local account each run; a long-lived profile was exercised in
  AGT-04's manual runs.
- UAC answers come from a SYSTEM driver on the secure desktop, not a human.
