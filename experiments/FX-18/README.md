# FX-18: Do Not Disturb state on 26H2 (T-03)

| Field | Value |
|---|---|
| Experiment ID | FX-18 (run 1) |
| Backlog item | [backlog/items/FX-18.md](../../backlog/items/FX-18.md) |
| Research question | Can an unprivileged agent tell, with a documented API, that Windows 11's Do Not Disturb (or a focus session) is on, so it can respect it (F-17)? |
| Hypothesis | Stated before the run: `SHQueryUserNotificationState` does not report modern DND (C-08). The documented `FocusSessionManager` reports focus sessions. Only the undocumented WNF quiet-hours state follows DND |
| Related requirements | F-17, F-11, T-03 |
| Related ADRs | ADR-0010 (no undocumented API in the product without an ADR) |
| Related claims | C-08, C-41 |
| Git commit | procedure as committed in this PR (`procedure/probe.ps1`, `procedure/fullscreen.ps1`) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Environment | the owner's interactive session; probes in Windows PowerShell 5.1 (WinRT projection), started from the elevated lab MCP shell |
| Date / operator | 2026-12-08 / Division-x (agent) |
| Lab lock | taken about 12:40, released about 13:35 (lab time), shared with DEP-02, ART-01 and FX-19 |

## Preconditions
DND off, no focus session, toasts enabled. Automatic DND rules as found:
- time window: off;
- duplicating the display, playing a game, full-screen apps, first hour after a feature
  update: on.

## Procedure
[`procedure/probe.ps1`](procedure/probe.ps1) (read-only) prints one line per state with each
candidate signal:

| Candidate | Documented | What it is |
|---|---|---|
| `SHQueryUserNotificationState` | yes (shell32) | `QUNS_*` state |
| `Windows.UI.Shell.FocusSessionManager` `IsFocusActive` | yes (WinRT, Windows 11) | focus session running |
| `ToastNotifier.Setting` | yes (WinRT) | whether toasts from an app are enabled |
| WNF `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED` via `NtQueryWnfStateData` | **no** (lab harness only) | active quiet-hours profile |
| `HKCU\…\Notifications\Settings` `NOC_GLOBAL_SETTING_TOASTS_ENABLED` | no | the global "notifications off" switch |

States, in order, changed with the notification centre (Win+N) through the lab MCP:
1. off;
2. DND turned on by hand;
3. DND turned off by hand;
4. a focus session started (Concentración);
5. the focus session ended;
6. the full-screen automatic rule, triggered by [`procedure/fullscreen.ps1`](procedure/fullscreen.ps1)
   (a borderless window covering the screen for 15 s; probe 6 s in);
7. after it;
8. final.

FX-19 used the same DND-on state to raise toasts ([FX-19](../FX-19/README.md)).

## Expected observations
`quns` stays `ACCEPTS_NOTIFICATIONS` under DND. `focus_active` follows focus sessions.
`wnf_quiet_profile` is non-zero whenever DND is on.

## Actual observations
Raw: [`raw/probe.txt`](raw/probe.txt).

| State | `SHQueryUserNotificationState` | `IsFocusActive` | WNF quiet profile (undocumented) | `ToastNotifier.Setting` |
|---|---|---|---|---|
| off | `ACCEPTS_NOTIFICATIONS` | False | 0 | — |
| DND on by hand | `ACCEPTS_NOTIFICATIONS` | False | **1** | `Enabled` (FX-19's AUMID) |
| DND off by hand | `ACCEPTS_NOTIFICATIONS` | False | 0 | — |
| focus session | `ACCEPTS_NOTIFICATIONS` | **True** | **1** (the session turned DND on) | — |
| focus session ended | `ACCEPTS_NOTIFICATIONS` | False | 0 | — |
| full-screen window (automatic rule) | **`BUSY`** | False | **2** | — |
| after it, and final | `ACCEPTS_NOTIFICATIONS` | False | 0 | — |

- `ToastNotifier.Setting` for the PowerShell AUMID returned nothing in every state (empty column
  in the raw file). For FX-19's registered AUMID it was `Enabled` while DND was on.
- `NOC_GLOBAL_SETTING_TOASTS_ENABLED` was absent in every state.
- Behaviour under DND (from FX-19, same session):
  - a default toast was not shown on screen; it went to the notification centre;
  - a `scenario="reminder"` toast was shown and stayed.

## Interpretation
- **DND switched on by hand:** no documented signal sees it.
  - `SHQueryUserNotificationState` ignores it, which confirms C-08.
  - `ToastNotifier.Setting` stays `Enabled`.
  - Only the undocumented WNF state follows it.
- **Focus sessions:** they are visible through a documented API (`FocusSessionManager`), and a
  focus session also turns DND on.
- **Full-screen and presentation:** visible through `SHQueryUserNotificationState` (`BUSY`), the
  same condition that triggers the automatic DND rule.
- **Windows itself honours DND for native toasts:** default toasts are held back
  (FX-19). So F-17 is met for free when the user picks native notifications (F-11). The custom
  popup has to decide on its own.
- **Owner decision needed (T-03).** F-17 for the custom popup cannot be met completely with
  documented APIs. Options:
  1. **Documented only:** the popup stays quiet during focus sessions (`FocusSessionManager`)
     and while `SHQueryUserNotificationState` is `BUSY`, `RUNNING_D3D_FULL_SCREEN` or
     `PRESENTATION_MODE`. DND switched on by hand is not seen. The settings window (AGT-02) says
     so, and points to native notifications, which Windows holds back under DND.
  2. Option 1, plus the undocumented WNF state, behind a new ADR and with lab validation per
     build (ADR-0014). Risk: it can change or disappear in any Windows update.
  3. F-17 is met only in native-notification mode. The custom popup ignores DND.

## Limitations
- **The scheduled time-window rule was not executed.** Setting its times needs the Settings time
  pickers on the owner's live desktop, and the attempt was stopped before any change was made.
  The full-screen automatic rule was tested instead. The WNF value differed for it (2, against 1
  by hand), so a time-window profile may report yet another value.
- Gaming and display-duplication rules were not triggered.
- `UserNotificationListener` (X-11) needs package identity and user consent, so it was not
  tested. The agent is unpackaged.
- One build, one session. The WNF state name and values are undocumented and build-specific.
- The probe ran elevated (started from the elevated MCP shell). The APIs read per-user state;
  an unelevated agent was not tested.

## Cleanup and rollback
DND off, no focus session (checked by the final probe line). The Clock app that the focus
session opened was closed. No setting was changed: the time-window checkbox was left as it was
(an attempted click missed it, and the screenshot afterwards shows it unticked). Lock released
after the FX-19 cleanup.

## Verdict
For build 26300.9974:
- **Refuted** that a documented API reports DND switched on by hand.
- **Supported** for focus sessions (`FocusSessionManager`) and for full-screen
  (`SHQueryUserNotificationState` = `BUSY`).
- F-17: the owner chose option 1, documented signals only (2026-12-08, requirements T-03).
