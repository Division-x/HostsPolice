# AGT-01: the per-session agent on the lab

| Field | Value |
|---|---|
| Experiment ID | AGT-01 (lab battery run on `4de4d8c`, plus manual runs the same day) |
| Backlog item | [backlog/items/AGT-01.md](../../backlog/items/AGT-01.md) |
| Research question | Does the agent show what CORE-03 decides, as the design does, with keyboard and screen-reader access, a degraded state instead of silence, quiet during focus and full screen, within OD-14? |
| Hypothesis | Stated before the runs: yes, with the working set near DEP-02's 16 MB and idle CPU near 0 % |
| Related requirements | P-04..P-06, F-01, F-03, F-04, F-10..F-21, R-08, OD-14 |
| Related ADRs | ADR-0004, ADR-0012, ADR-0016, ADR-0017 (rule 11), ADR-0019, ADR-0020, ADR-0021 |
| Related claims | C-45 (new) |
| Git commit | battery: `4de4d8c951f525a8a8926bb1218ee011c4d2758d` (clean tree). Manual OD-14, Esc, focus-session, tray-click and logon runs: `4de4d8c`. Earlier manual runs (captures, full screen, mutes, degraded state, aggregation) on the branch's work commits before it, whose agent fixes are listed under Placement |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64, Spanish display language, 125 % scale, one monitor |
| Environment | Service `hostspd-battery-svc` (battery) or `hostspd-agt01` (manual) with ADR-0016's identity; agent started by a scheduled task as the console user, interactive, limited token, session 1; the owner's desktop in use |
| Date / operator | 2026-12-09 / Division-x (agent); tray clicks and the focus session by the owner |
| Lab lock | battery: taken and released by `winlab.sh battery`; manual runs: taken by hand, released after the restore checks below |

## Procedure
- **Battery** (ADR-0017 rule 10): `scripts/lab/winlab.sh battery <commit> AGT-01`. Its new
  check *agent GUI (AGT-01)* ([`testing/lab/battery.ps1`](../../testing/lab/battery.ps1),
  probe [`testing/lab/agent-probe.ps1`](../../testing/lab/agent-probe.ps1)) is described in
  [`testing/lab/README.md`](../../testing/lab/README.md).
- **Manual runs**: [`procedure/lab.sh`](procedure/lab.sh) sends the branch as a bundle and builds
  on the lab; [`procedure/agt.ps1`](procedure/agt.ps1) installs the service, adds four fixture
  names (`agt01-a..d.hostspd.test`, 192.0.2.10–13) to `hosts`, starts the agent in the console
  session and runs [`procedure/probe.ps1`](procedure/probe.ps1) there (UI Automation dump and
  invoke, `PrintWindow` captures of the agent's own windows only, the Esc check, focus-session
  state). Full screen: FX-18's [`fullscreen.ps1`](../FX-18/procedure/fullscreen.ps1).
  OD-14: [`procedure/measure.ps1`](procedure/measure.ps1), every 10 s.
- **Start at logon**: [`scripts/lab/agent-logon.ps1`](../../scripts/lab/agent-logon.ps1) run as
  the console user, `-Register` then `-Remove`.

## Expected observations
A `Confirmed` card for a fixture name, all controls named; mutes hold until the service
restarts; a *Not monitoring* notice after the 10 s grace and gone after reconnection; no card
during full screen or a focus session, shown after; menu from the tray; the working set well
under 128 MB and idle CPU well under 3 %.

## Actual observations
- **Battery** on `4de4d8c` ([raw](raw/battery-4de4d8c.txt)): PASS, 10 passed. Agent GUI check:
  `Confirmed` card with named controls and the own-session process name, foreground kept, no
  taskbar button; session mute held; peak working set 43.3 MB, idle CPU 0.00 % of 8 cores over
  30 s; notice 12 s after the stop, cleared 4 s after the start; mutes reset by the restart;
  second start opened the menu and *Quit* ended the agent. Restore: unchanged.
  The run before it, on `4f888f3`, failed this check: it waited a fixed 4 s for reconnection
  (the agent retries every 10 s at most) and invoked *Quit* from a second task, whose start took
  the foreground and closed the menu, as a tray menu must. Both were faults of the check, fixed
  in `4de4d8c`; the product code did not change.
- **UI Automation**: card window title "hostspd — Confirmed — answered from the hosts file:
  `<name>`"; controls Dismiss, Mute duration (combo box), Mute, Mute for this session; host text
  labelled "Confirmed: `<name>`". History: filter box "Filter by name", one list item per row
  with time, name, address, process and source, Clear. Menu: one button per item; Settings is
  disabled (AGT-02).
- **Aggregation and classes**: two resolutions of one name gave one card "×2"; a name with two
  addresses showed the first and "+1 more"; a lookup through `ping -4` arrived as `Inferred`
  (amber badge) and a lookup through `GetHostAddresses` as `Confirmed` (teal badge), in the card
  and the history.
- **Process name (F-03)**: shown (`powershell.exe`) for a requester that was still running; a
  requester that had already exited showed "Process unknown".
- **Degraded state**: with the service stopped, the amber *Not monitoring* card; it went away
  on its own once the service was back.
- **Quiet (F-17)**: during FX-18's full-screen window a resolution showed no card; the card came
  when the window closed. During a focus session started by the owner (`IsFocusActive` = true,
  read through the documented API) a resolution showed no card; it came a few seconds after the
  owner stopped the session. Starting a focus session from the agent's side failed ("Feature …
  is not available", a limited-access feature), so the owner started it.
- **Tray (owner, 2026-12-09)**: left and right click on the icon open the menu next to it; it
  closes on Esc and on a click outside.
- **Keyboard**: with the card's Dismiss button focused through UI Automation and the card in the
  foreground, Esc closed it. Enter on the tray icon focuses the card (code path; not driven).
- **Placement and look**: at 125 %, the card first ran off the right edge (placed by its
  unscaled size) and had a taskbar button (winit's `WS_EX_APPWINDOW`); both fixed by styling and
  placing again once the native window exists. Captures of the agent's windows were compared
  with [the design](../../docs/design/agent-ui/mockup.png), dark and light theme, English and
  Spanish. Captures are not committed (taken on the owner's desktop).
- **OD-14, 300 s idle, connected** ([raw](raw/od14-idle-connected.csv)): mean CPU 0.000 % of 8
  cores, peak working set 32.1 MB (18.1 MB at the end), private bytes 5.4 MB at most.
  **120 s with a card and the history open** ([raw](raw/od14-card-and-history.csv)): mean CPU
  0.016 %, at most 0.039 % in a 10 s interval, working set at most 26.6 MB.
- **Start at logon**: `-Register` wrote `HKCU\…\Run\hostspd-agent` = the agent's quoted path
  plus `--lang es`; `-Remove` deleted it. A real sign-in that starts the agent was not executed.
- **Generated code and `forbid`**: with `unsafe_code = "forbid"` in `crates/agent`,
  `cargo check` fails with E0453 at the generated file's own `allow(unsafe_code)` (ADR-0021).

## Raw evidence
`raw/` with SHA-256 in [`raw/SHA256SUMS`](raw/SHA256SUMS). The battery summary is the one the
battery prints (no names, no SIDs).

## Interpretation
The agent meets AGT-01's acceptance criteria on this build: the battery's GUI check and the
manual runs cover tray, menu, card, aggregation, both classes, mutes and their reset, history,
the degraded state, quiet states, keyboard and screen-reader names. Its resources are far inside
OD-14: about a quarter of the memory budget at peak and no measurable idle CPU.

## Limitations
- One build (26300.10248), one machine, one monitor at 125 %: per-monitor DPI changes between
  monitors were not exercised (ADR-0019 recreates the card on a DPI change).
- Tray clicks were made by the owner once; no automated tray click (no documented API).
- `SHQueryUserNotificationState` presentation mode and D3D full screen were not produced. Which
  state held the card back during the full-screen window was not recorded (FX-18 saw
  `QUNS_BUSY` for the same window).
- Start at logon after a real sign-in, and an Explorer restart (icon re-added on
  `TaskbarCreated`), were not executed: both disturb the owner's session.
- The resource figures are short runs (300 s and 120 s), not soak runs.

## Cleanup and rollback
After each manual run: `agt.ps1 teardown` (agent stopped, tasks removed, service deleted,
`hosts` restored from its backup, DNS cache flushed) and the shell's tray-icon entries for the
work-folder executable removed. Checked before releasing the lock: no `hostspd*` service, task,
process, ETW session or pipe; no `Run` value; no tray entry for `hostspd-agent.exe`; `hosts`
SHA-256 equal to the initial one; Dnscache running.

## Verdict
C-45 supported for build 26300.10248, with the limitations above.
