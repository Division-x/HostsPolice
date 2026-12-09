# AGT-02: the agent's settings window on the lab

| Field | Value |
|---|---|
| Experiment ID | AGT-02 (lab battery runs plus manual runs the same day) |
| Backlog item | [backlog/items/AGT-02.md](../../backlog/items/AGT-02.md) |
| Research question | Does the settings window look like the approved design, with keyboard and screen-reader access, keep its preferences across restarts, handle an unreadable file as ADR-0022 says, raise native toasts only through what FX-19 proved, and stay within OD-14? |
| Hypothesis | Stated before the runs: yes; the window adds a few MB at most and no idle CPU |
| Related requirements | F-10, F-11, F-17, F-18, F-30, F-31, T-03, P-06, OD-14 |
| Related ADRs | ADR-0012, ADR-0016, ADR-0017 (rules 10–11), ADR-0019, ADR-0021, ADR-0022 |
| Related claims | C-46 (new) |
| Git commit | battery: `b6bae5e874c8a97e71dd4e7f5a1105711f5cbd3a` (PASS) and `a2f37b3` (FAIL, fault of the check); the final commit's run is recorded in the PR. Manual runs: the branch's work commits `17ff3fe`…`b6bae5e` (fixes found there are listed below) |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64, Spanish display language, 125 % scale, one monitor |
| Environment | Service `hostspd-agt02` (manual) or `hostspd-battery-svc` (battery) with ADR-0016's identity; agent started by a scheduled task as the console user, interactive, limited token, session 1, with `--settings` pointing at a test file in the work folder (never the user's `%APPDATA%`); the owner's desktop in use |
| Date / operator | 2026-12-09 / Division-x (agent) |
| Lab lock | manual runs: taken by hand before the first change, released after the restore check below; battery: taken and released by `winlab.sh battery` |

## Preconditions
Recorded before the first change ([raw/initial-and-final-state.txt](raw/initial-and-final-state.txt)):
in the console user's hive no `Run\hostspd-agent` value, no `AppUserModelId\hostspd.agent` key, no
notification sender entry for it, no `%APPDATA%\hostspd` folder, no tray-icon entry for
`hostspd-agent.exe`; `hosts` SHA-256 noted; no `hostspd*` service, task or process.

## Procedure
- **Manual runs**: [`procedure/lab.sh`](procedure/lab.sh) sends the branch as a bundle and builds on
  the lab; [`procedure/agt.ps1`](procedure/agt.ps1) installs the service, adds fixture names
  (`agt02-a..d.hostspd.test`, RFC 5737 addresses) to `hosts`, starts the agent in the console
  session and runs [`procedure/probe.ps1`](procedure/probe.ps1) there: UI Automation dump, act
  (toggle or select a named control), keys (Tab and arrows sent only while the agent's settings
  window is in front), `PrintWindow` captures of the agent's own windows only, toast history for
  the agent's AUMID, audio sessions of the agent's process. OD-14:
  [`procedure/measure.ps1`](procedure/measure.ps1), every 10 s.
- **Battery** (ADR-0017 rule 10): `scripts/lab/winlab.sh battery <commit> AGT-02`. Its agent GUI
  check now covers the settings window
  ([`testing/lab/battery.ps1`](../../testing/lab/battery.ps1),
  [`testing/lab/agent-probe.ps1`](../../testing/lab/agent-probe.ps1),
  [`testing/lab/README.md`](../../testing/lab/README.md)).

## Expected observations
The window as in design sections 4 and 5, every control named, Tab through all controls; changes
applied and saved at once; an unreadable file gives defaults, the notice and the banner, and is
kept; native mode gives a toast with the classification first and no card; start at sign-in
writes and removes the `Run` value; preferences survive a restart; the working set stays far below
128 MB and idle CPU near 0.

## Actual observations
- **Battery on `b6bae5e`** ([raw](raw/battery-b6bae5e.txt)): PASS, 10 passed. Agent GUI check:
  unreadable settings file → notice, defaults, file unchanged; *Settings…* from the menu opened
  the window with every control named, the banner and the Do Not Disturb note; Tab walked *Show
  hostspd in → hostspd popup → Windows notification → Play a sound… → Start hostspd… → Close*;
  switching to Windows notifications, sound and start at sign-in was applied; the saved file was
  exactly the four preference lines (without the run's `--lang en`), the unreadable file was kept
  aside as `settings.unreadable.ini`, the `Run` value and the AUMID key were written; with the
  window open the peak working set was 48 MB and CPU 0.00 % over 30 s; in native mode a
  detection gave a toast whose first line is `Confirmed`, and no card; no toast was left after
  *Quit*; after a restart the preferences were kept and switching back removed the `Run` value
  and the AUMID key. Restore: unchanged, now including the agent's keys.
- **Battery on `a2f37b3`** ([raw](raw/battery-a2f37b3.txt)): FAIL, only the Tab-order step: the
  probe pressed Tab after acting on controls through UI Automation, which moves the focus to the
  last control acted on. The order itself was right. Fixed in the probe (keyboard first); the
  product code did not change.
- **Look** (captures of the agent's windows, not committed): dark English and light Spanish match
  design sections 4 and 5; the notice card and the banner match section 5. The title bar shows a
  greyed maximize button (Windows draws it while the minimize button exists); the design shows
  none.
- **Found and fixed on the lab**:
  - A window of fixed width and height (Slint makes it non-resizable) left its bottom 36 px
    unpainted at 125 %, cutting the footer; with a fixed width, a minimum height equal to its
    content and no maximize box it paints fully.
  - `--lang` was saved with the first change; it now applies to that run only.
  - The test settings file was deleted by the manual probe's own clean-up (`out\settings*`);
    moved to its own folder. Not a product fault.
- **Keyboard and UI Automation**: radio options expose `SelectionItem`, switches `Toggle`, the
  language list is a named combo box; Tab, Shift+Tab and the arrow keys move the focus, and UI
  Automation's focused element follows it. Slint 1.19.1 gives the radio-button and switch roles
  no *Focus* action, so UI Automation reports them `IsKeyboardFocusable = False` although they
  take the keyboard focus.
- **Language**: Down on the language list switched every string to Spanish at once and saved
  `language = es`.
- **Persistence**: Spanish, native, sound on and start at sign-in survived a restart.
- **Start at sign-in**: the switch wrote `HKCU\…\Run\hostspd-agent` = the agent's quoted path and
  deleted it again. A real sign-in that starts the agent was not executed.
- **Native toasts**: with native mode on, Windows added its sender entry for `hostspd.agent`;
  going back to the popup removed the AUMID key and left 0 toasts in the history.
- **Sound (F-18)** ([raw/sound.txt](raw/sound.txt)): with sound on, a card opened an active audio
  session of the agent's process; with sound off, none. Not checked by ear.
- **OD-14**, manual: settings window open 120 s ([raw](raw/od14-settings-open.csv)): mean CPU
  0.002 % of 8 cores, peak working set 32.6 MB, private 6.2 MB; then closed, 300 s idle
  ([raw](raw/od14-idle-after-settings.csv)): mean CPU 0.001 %, working set 19.3 MB at the end.

## Interpretation
The settings window meets AGT-02's acceptance criteria on this build: it persists per user, an
unreadable or unknown-version file gives defaults, a notice and is kept, both languages and the
keyboard work, controls are named for screen readers, and the battery checks all of it on every
run. Native mode uses only what FX-19 proved (HKCU AUMID, default toast, no buttons). Resources
stay far inside OD-14.

## Limitations
- One build (26300.10248), one machine, one monitor at 125 %.
- No screen reader was listened to; names, roles, states and focus were read through UI
  Automation. The `IsKeyboardFocusable` gap of the radio and switch roles is Slint's
  ([A11Y-01](../../backlog/items/A11Y-01.md)).
- The native toast was checked through the notification history, not by a capture of the banner
  (it is drawn on the owner's desktop). That Windows holds it back under Do Not Disturb rests on
  FX-19; it was not run again.
- Start at sign-in after a real sign-in was not executed (it disturbs the owner's session).
- The sound was checked through Core Audio sessions, not by ear.
- A toast left between a sign-out that kills the agent and its next start was not produced
  (ADR-0022 accepts it).


## Raw evidence
`raw/` with SHA-256 in [`raw/SHA256SUMS`](raw/SHA256SUMS). Battery summaries are the ones the
battery prints (no names, no SIDs). Captures of the agent's windows were compared with the design
and are not committed (taken on the owner's desktop).

## Cleanup and rollback
After the manual runs: `agt.ps1 teardown` (agent stopped, tasks removed, service deleted, `hosts`
restored from its backup, DNS cache flushed, `Run` value, AUMID key, sender entry, tray-icon entry
and test settings folder removed). Checked before releasing the lock, against the preconditions:
everything absent again, `hosts` SHA-256 equal to the initial one, Dnscache running
([raw/initial-and-final-state.txt](raw/initial-and-final-state.txt)). The battery restores the same
items itself and its restore check now compares them too (`agentkeys`).

## Verdict
C-46 supported for build 26300.10248, with the limitations above.
