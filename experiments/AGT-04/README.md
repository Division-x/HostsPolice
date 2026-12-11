# AGT-04: the hosts editor on the lab

| Field | Value |
|---|---|
| Experiment ID | AGT-04 (manual runs, then the lab battery) |
| Backlog item | [backlog/items/AGT-04.md](../../backlog/items/AGT-04.md) |
| Research question | Does the editor in the agent work as designed (DES-01) on a real desktop: reading `hosts` as the user, validating as the user types, saving and restoring only through the writer after the approval prompt, showing every writer result, handling a change by another program, with keyboard and Narrator, within OD-14? |
| Hypothesis | Stated before the runs: yes, for a standard user (credential prompt) and an administrator (consent prompt) |
| Related requirements | F-02, F-32..F-35, OD-14, OD-15..OD-19 |
| Related ADRs | ADR-0017 (rules 10–11), ADR-0019, ADR-0023, ADR-0024 |
| Related claims | C-55 (new) |
| Git commit | manual runs: `1cd6835`, `53a6bdb`, `4f866b5` (fixes found there are listed below); battery: `676d8d5` (FAIL 10/11: `Inferred` card, the build was not yet validated, see [FX-24](../FX-24/README.md)), `7f50117` on top of FX-24 (PASS 11/11); the final commit's run is recorded in the PR |
| Windows | Windows 11 Home 26H2, build 26300.10251 (the battery's report; no restart during the runs), x64, Spanish display language, 125 % scale, one monitor |
| Environment | Service `hostspd-agt04` (ADR-0016's identity) or `hostspd-battery-svc` (battery); the real `hostspd-writer.exe` in `%ProgramFiles%\hostspd` (OD-15); agent started by a scheduled task as the console user, limited token. Console users: `hostspd-user-a` (standard user, LAB-002 test account) and `hostspd-admin-t`, a temporary administrator created for the run with a random password generated on the lab, deleted after |
| Date / operator | 2026-12-11 / Division-x (agent) |
| Lab lock | manual runs: taken by hand before the first change, released after the teardown; battery: taken and released by `winlab.sh battery` |

## Preconditions
No one was signed in at the console (sign-in screen). No `hostspd*` service, task or process;
`%ProgramFiles%\hostspd` and `%ProgramData%\hostspd` absent. `hosts` SHA-256, SDDL and attributes
recorded by `ed.ps1 setup` before the fixture was added.

## Procedure
- [`procedure/lab.sh`](procedure/lab.sh) sends the branch as a bundle and builds the agent, the
  service and the writer on the lab (release).
- [`procedure/ed.ps1`](procedure/ed.ps1): `setup` installs the service and the writer, saves
  `hosts` and appends a fixture (`agt04-*.hostspd.test`, RFC 5737 and loopback addresses, one
  entry commented out); `agent`, `show editor`; `uac yes|no|credentials` answers the next prompt
  with FX-22's [`uac.ps1`](../FX-22/procedure/uac.ps1) as SYSTEM on the secure desktop (the
  temporary administrator's password goes through a file only SYSTEM and Administrators can
  read, deleted on reading); `external` appends a line as another program would; `state`;
  `teardown` puts everything back and compares `hosts` with what `setup` saved.
- [`procedure/probe.ps1`](procedure/probe.ps1) runs in the user's session: UI Automation dump,
  act (toggle or invoke a named control), set (an edit's value), keys (only while the agent's
  window is in front), the tray menu, `PrintWindow` captures of the agent's windows only.
- [`procedure/narrate.ps1`](procedure/narrate.ps1) (A11Y-01's, editor steps): Narrator with the
  audio muted for the run, its speech recap read through UI Automation.
- Users were signed in and switched remotely with
  [`testing/lab/session.ps1`](../../testing/lab/session.ps1).
- Battery (ADR-0017 rule 10): `scripts/lab/winlab.sh battery <commit> AGT-04`; its agent GUI
  check now opens the editor (see [`testing/lab/README.md`](../../testing/lab/README.md)).

## Expected observations
The window as in DES-01, every control named; a save only after the prompt, with exact bytes,
the same SDDL and one more backup; no write after No or on a hash conflict; the external change
shown as a diff; backups listed and restored byte for byte; keyboard through all controls;
Narrator reading names, roles and states; `hosts` byte-identical after the teardown.

## Raw evidence
- [raw/manual-runs.txt](raw/manual-runs.txt): every manual case as printed, in order.
- Captures of the agent's windows: [opened](raw/01-opened.png), [one change](raw/02-one-change.png),
  [waiting for approval](raw/03-waiting-for-approval.png), [saved](raw/04-saved.png),
  [approval cancelled](raw/05-approval-cancelled.png), [external change](raw/06-external-change.png),
  [backups](raw/07-backups.png), [restore confirmation](raw/08-restore-confirm.png),
  [restored](raw/09-restored.png), [invalid address](raw/10-invalid-address.png),
  [close with changes](raw/11-close-with-changes.png), [row menu](raw/12-row-menu.png).
- Battery on `7f50117`, agent GUI line: "editor from the menu: named controls, fixture row, toggle counted and discarded, reload on HostsChanged; editor open: peak working set 55,5 MB, CPU 0,00 %"; idle 47.9 MB, 0.00 % of 8 cores; all 11 checks passed, restore unchanged. The first battery (`676d8d5`) failed only its `Confirmed` card check, as `dev` (`b5141d6`) did on the same build: the lab had updated to 26300.10251, not yet validated (FX-24).

## Results
| Case | Observed |
|---|---|
| Open (standard user) | `hosts` read as the user; entries and commented-out entries as rows; "19 comment, blank or unreadable lines, kept as they are"; Save and Discard disabled |
| Toggle and save, credential prompt | Waiting dialog while the prompt is shown; after approval `hosts` holds the change, SDDL unchanged, 1 backup, "Saved." banner, no changes left |
| Approval cancelled | `hosts` unchanged, "Not saved: approval was cancelled.", Try again, edits kept |
| Change by another program, edits pending | `HostsChanged` opens the conflict dialog with the added line; Keep editing → Save: the writer refuses (`Conflict`), nothing written, the dialog again; Save mine: written over, 2 backups, the external line gone as the dialog says |
| Change by another program, no edits | Reloaded at once |
| Backups and restore | One prompt; the list (date, size); confirm; restore without a second prompt; `hosts` back to the backup's bytes (same SHA-256 as the fixture), SDDL unchanged, 3 backups |
| New entry, bad address | Inline error under the row, footer "1 unsaved change · 1 to fix before saving", Save disabled; fixed, then Ctrl+S saved it, appended with its comment |
| Close and Quit with changes | "Save the changes?" (Cancel, Don't save, Save); Esc closes it; Don't save closes without writing; Quit from the tray asks the same, then ends the agent |
| Tray menu | "Edit hosts file…" between History and Mute all; opens the editor |
| Keyboard | Tab: filter, Add, Backups, then per row checkbox and More actions; Space toggles; Enter opens the row menu, arrows move, Enter chooses, Esc returns to the button |
| Narrator (administrator session) | Reads window, field, buttons, "Enabled: rhino.acme.com check box, not checked", "More actions: …, button", the menu items, the Address field and its value, "Discard changes, disabled" |
| Administrator, consent prompt | Yes: saved, 5 backups, SDDL unchanged |
| Teardown | `hosts` byte-identical with its original SDDL and attributes; service, folders, tasks, agent and the temporary account gone |

**Fixes found in the runs** (in the branch): the restore result said "Saved." (now "Backup
restored."); counts in sentences read "1 changes" (texts made count-neutral); the restore
question put "Today" mid-sentence in capitals; an empty address said "“” is not an address" (now
"Type an IPv4 or IPv6 address."); the row menu opened without a focused item (now the first
item, with arrows); the path in the header was cut (filter field narrower); layout warnings from
Slint for positioned children inside layouts (replaced by padding).

## Interpretation
The editor meets DES-01 and AGT-04's criteria on this build for a standard user and an
administrator: no write without the prompt, every result shown, conflicts never overwrite
silently, restore byte for byte, keyboard and Narrator usable. The battery repeats the
read, toggle, reload and OD-14 parts on each commit; the prompt cases stay manual, since the
battery does not answer UAC.

## Limitations
- One machine, one build, Spanish display language for the manual runs (the battery runs the
  agent in English).
- Narrator's speech recap cannot be read from a standard user's token; the Narrator pass ran in
  the temporary administrator's session. The text of a banner announced live was not checked.
- The waiting dialog has no Cancel button (DES-01 drew one): the prompt is on the secure desktop,
  and after approval the write must not be cut. Reported to the owner.
- In `hostspd-user-a`'s session, Narrator ended by force restarted itself about a minute later
  with its settings window (its running mark stays set in the user's hive); the owner saw it on
  the lab screen. It was closed and the mark cleared; `narrate.ps1` and `ed.ps1 narrate` now
  clear it and look again after 15 s.
- After a deletion through the row menu the focus goes to the window, not to the next row.
- The temporary administrator's profile folder stayed after its account was deleted (its
  registry hive was still loaded); it holds nothing of the product.

## Conclusion
Supported: C-55.
