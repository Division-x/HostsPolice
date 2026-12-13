# A11Y-01: Narrator pass of the agent's windows

| Field | Value |
|---|---|
| Experiment ID | A11Y-01 (manual lab runs) |
| Backlog item | [backlog/items/A11Y-01.md](../../backlog/items/A11Y-01.md) |
| Research question | What does Narrator say for the agent's popup, tray menu, history and settings window? Do the settings window's radio options and switches report `IsKeyboardFocusable = True`? |
| Hypothesis | Stated before the runs: Narrator announces every control with its name, role and state, as UI Automation already showed (AGT-02); the focusable flag stays `False` on Slint 1.19.1 |
| Related requirements | P-05, F-11, F-15, F-30 |
| Related ADRs | ADR-0017, ADR-0019, ADR-0022 |
| Related claims | C-48 (new) |
| Git commit | `fab33f1` (the branch's procedure commit; product code equal to `dev` `b5120b9`); the probe scripts were refined between runs and are committed as last run |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64, Spanish display language (Narrator speaks Spanish), 125 % scale, one monitor |
| Environment | Service `hostspd-a11y01` with ADR-0016's identity; agent started by a scheduled task as the console user, interactive, limited token, session 1, test settings file in the work folder; Narrator 26300.10248 started by the probe; the owner's desktop in use |
| Date / operator | 2026-12-10 / Division-x (agent) |
| Lab lock | taken by hand before the first change, released after the restore check below |

## Preconditions
Recorded before the first change ([raw/initial-and-final-state.txt](raw/initial-and-final-state.txt)):
`hosts` SHA-256, no `hostspd*` service, task, process or ETW session, Narrator not running, the
default render endpoint not muted, and the console user's Narrator and accessibility keys
(dumped, and exported for the restore).

## Procedure
- [`procedure/lab.sh`](procedure/lab.sh) sends the branch as a bundle and builds on the lab;
  [`procedure/agt.ps1`](procedure/agt.ps1) installs the service, adds fixture names
  (`a11y01-*.hostspd.test`, RFC 5737 addresses) to `hosts` and starts the agent (`--lang en` for
  the English pass, the Windows language otherwise).
- [`procedure/narrate.ps1`](procedure/narrate.ps1) (`agt.ps1 narrate run`) runs in the console
  session as one process. It mutes the default render endpoint, starts Narrator, minimizes
  Narrator Home, then for each window: opens it (a detection for the popup; a second start of the
  agent with `--show menu`, no argument, `--show settings`), brings it in front and sends keys only
  while an agent window is the foreground window: Tab through the popup, history and settings
  window, Down through the menu; in the popup and the history, Narrator's scan mode (Narrator key +
  Space) and Up/Down item by item, 2.5 s each. After each window it opens Narrator's speech recap
  (Narrator key + Alt + X) and records the text added since the previous recap. It exits Narrator
  with its own toggle (Ctrl + Windows + Enter) and unmutes only after Narrator has gone.
- The probe runs with the console user's elevated token: Narrator's recap window is above a
  limited token, whose UI Automation sees the window but not its content (first runs).
- `IsKeyboardFocusable`, content view and control view of every element: `agt.ps1 flags`
  ([`procedure/probe.ps1`](procedure/probe.ps1), mode `flags`) with a card open.
- Slint source: `i-slint-backend-winit` 1.19.1 (`accesskit.rs`) and upstream `master`
  (`internal/core/accessibility/accesskit_tree.rs`), read on 2026-12-10.

## Expected observations
Every control of the four windows announced with its name, a role and its state; the card's
texts (classification, name, address, process) readable in scan mode; the radio options and
switches focusable by Tab but `IsKeyboardFocusable = False`.

## Actual observations
Transcripts: [raw/narrate-es.txt](raw/narrate-es.txt) (Spanish UI),
[raw/narrate-en.txt](raw/narrate-en.txt) (English UI). Narrator's own words (roles, states) are
Spanish in both, the lab's display language.

- **Popup** (card): the window is announced as a region named *hostspd — Confirmed — answered
  from the hosts file: <name>*. Tab: *Mute duration, Mute for 15 minutes, combo box, collapsed*;
  *Mute, button*; *Mute for this session, button*. Scan mode, Up from *Mute* to the top and back
  down, reads every element in order: *hostspd*; *Dismiss, button*; *Confirmed — answered from
  the hosts file*; *Confirmed: <name>*; the address; the process name and PID; *Windows' own
  events show the answer came from hosts.*; the combo box. The classification comes first in the
  window name and in the text (security invariant 2).
- **Tray menu**: *hostspd menu, region*; Down: *Recent detections, button*; *Mute all: Off,
  button*; *Settings…, button*; *Quit, button*; then it wraps to the first item.
- **History**: *hostspd — Recent detections, region*; Tab: *Filter by name, edit*; *Clear,
  button*. Scan mode reads the column header, each row as *<time> <name> <address> <process>
  Confirmed, 5 of 8* (name, classification and position in the list), the footer *Kept in memory
  only · last 100 · cleared at sign-out* and *Clear, button*.
- **Settings window**: Tab: *Show hostspd in, English, combo box, collapsed*; *hostspd popup,
  radio button, selected,* followed by its description; *Windows notification, radio button, not
  selected,* and its description; *Play a sound with each alert, button, off*; *Start hostspd when
  I sign in, button, off, For this Windows account only*; *Close, button*. The switches are
  toggle buttons to Narrator (*button, off*), with their state.
- **Not in the Tab order**: the card's *Dismiss* button (Esc dismisses the card, ADR-0019, and
  Narrator reaches the button in scan mode) and the history rows (read-only; scan mode reads
  them). Recorded, not changed here.
- **UI Automation flags** (card): every element is in the content and control views and on
  screen; the texts are not keyboard-focusable, the buttons and the combo box are.
- **`IsKeyboardFocusable`**: Slint 1.19.1 adds the AccessKit *Focus* action to button, check box,
  combo box, list item, text inputs, slider, spin button and tab only, so radio buttons and
  switches report `False` (AGT-02). Upstream commit `8b6ed5918d` (*a11y: Make Switch and
  RadioButton keyboard-focusable*, slint-ui/slint#15348, 2026-12-04) adds both roles; no release
  contains it yet (latest 1.19.1 on 2026-12-10). The gap changes nothing Narrator says: Tab
  reaches both controls and Narrator announces them as above.
- The combo box showed *Mute for 60 minutes* in the later Spanish runs: an earlier run's arrow
  keys had changed the card's selection while scan mode was off (a probe timing fault, fixed by
  starting scan mode from *Mute*); no mute was applied, and the setting went with the test
  settings folder.
- When an agent window closed, Windows gave the foreground back to another window of the owner's
  desktop and Narrator announced it (redacted in the transcripts). No key was sent while it was
  in front: every key is sent only after checking that an agent window is the foreground window.

## Interpretation
Narrator announces every control of the popup, the menu, the history and the settings window
with its name, role and state, in English and Spanish, and reads the card's and the history's
texts in scan mode, with the classification first. ADR-0019's screen-reader condition for
reconsideration is not met: no gap needed more than `accessible-label`. The one gap left is
UI Automation's `IsKeyboardFocusable` on radio buttons and switches, already fixed in Slint and
waiting for a release; the owner accepted it on 2026-12-10, and [DEP-03](../../backlog/items/DEP-03.md)
takes the upgrade.

## Limitations
- One build (26300.10248), one machine, Narrator only (NVDA not run: the owner did not ask for it).
- Speech was read from Narrator's speech recap with the audio muted, not heard by ear.
- Keys were synthesized; a person using Narrator may navigate differently (other Narrator
  commands, touch, Braille were not tried).
- The tray icon itself was not navigated with Narrator (the menu was opened by `--show menu`).
- The first discovery run restored the endpoint's mute state while Narrator was still running
  (its limited token could not stop Narrator); Narrator was killed about a minute later from the
  elevated session. It was idle on its own home page; whether it spoke in that minute is not
  known. Every later run restored the audio only after Narrator had exited.

## Raw evidence
`raw/` with SHA-256 in [`raw/SHA256SUMS`](raw/SHA256SUMS). The transcripts are the last full run
in each language, with what Narrator read from another window of the owner's desktop replaced
by `[redacted]`. Earlier, partial runs refined the probe (foreground, window titles, scan-mode
timing) and are not committed.

## Cleanup and rollback
`agt.ps1 teardown`: agent and tasks stopped, service deleted, `hosts` restored from its backup,
DNS cache flushed, `Run` value, AUMID key, sender entry, tray-icon entry and test settings
removed; Narrator stopped; the Narrator keys deleted and the exported Narrator and accessibility
keys imported again (Narrator writes its defaults on first start), `AccessibilityTemp` (absent
before) deleted. Checked before releasing the lock, against the preconditions: everything absent
again, `hosts` SHA-256 equal, Narrator and accessibility key dumps identical, the endpoint not
muted, Dnscache running ([raw/initial-and-final-state.txt](raw/initial-and-final-state.txt)).

## Verdict
C-48 supported for build 26300.10248 (Narrator), with the limitations above; the
`IsKeyboardFocusable` gap of radio buttons and switches stays until DEP-03 (owner acceptance
2026-12-10).
