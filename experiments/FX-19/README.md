# FX-19: native notifications without an installer (F-11)

| Field | Value |
|---|---|
| Experiment ID | FX-19 (run 1) |
| Backlog item | [backlog/items/FX-19.md](../../backlog/items/FX-19.md) |
| Research question | What does an unpackaged process need to show a native Windows toast? Can the toast stay until dismissed (F-14)? Does Do Not Disturb hold it back? |
| Hypothesis | Stated before the run: an AppUserModelID registered under `HKCU\Software\Classes\AppUserModelId` is enough to show a toast, without a Start menu shortcut or a COM activator; activating the app from a button needs more |
| Related requirements | F-11, F-12, F-14, F-17 |
| Related ADRs | ADR-0016 |
| Related claims | C-42 |
| Git commit | procedure as committed in this PR (`procedure/toast.ps1`) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Environment | the owner's interactive session; Windows PowerShell 5.1 (WinRT projection), started from the elevated lab MCP shell |
| Date / operator | 2026-12-08 / Division-x (agent) |
| Lab lock | taken about 12:40, released about 13:35 (lab time), shared with DEP-02, ART-01 and FX-18 |

## Preconditions
No `HostsPolice.FX19.*` key under `HKCU\Software\Classes\AppUserModelId` and no matching entry
under the notification settings. Toasts enabled.

## Procedure
[`procedure/toast.ps1`](procedure/toast.ps1) raises one toast per run and prints one line.
The screenshot is taken 1.5 s later.
- `-Register none`: the AUMID is used without registering it anywhere.
- `-Register registry`: only the key `HKCU\Software\Classes\AppUserModelId\<AUMID>`, with a
  `DisplayName`. No shortcut and no COM server.
- `-Scenario default`: a plain two-line toast.
- `-Scenario reminder`: `scenario="reminder"` with two buttons: `Dismiss`
  (`activationType="system"`) and `Mute 15 min`.

Runs:
- With DND on (during [FX-18](../FX-18/README.md)): registry/default, then registry/reminder.
- With DND off: none/default, registry/default, registry/reminder.
- `-Cleanup` at the end.

## Actual observations
Raw: [`raw/toast.txt`](raw/toast.txt), [`raw/shots/`](raw/shots/), `raw/SHA256SUMS`.

| DND | Registration | Scenario | `Show()` | In history | Banner on screen |
|---|---|---|---|---|---|
| off | none | default | no error | yes | **no** (`none-default.png`) |
| off | registry key | default | no error | yes | **yes**, gone within 10 s (`registry-default*.png`) |
| off | registry key | reminder | no error | yes | **yes**, still there after 40 s, until `Dismiss` (`registry-reminder*.png`) |
| on | registry key | default | no error | yes | **no** (`dnd-registry-default.png`) |
| on | registry key | reminder | no error | yes | **yes**, still there after 60 s, until `Dismiss` (`dnd-registry-reminder.png`, `dnd-reminder-after60s.png`) |

- `ToastNotifier.Setting` was `Enabled` in every run, DND on or off.
- The banner shows the registered `DisplayName` (`hostspd (FX-19)`) as sender.
- After the first toast from the registered AUMID, Windows added a sender entry for it under
  the notification settings (`HKCU\…\Notifications\Settings\HostsPolice.FX19.registry`).
- `Dismiss` (system activation) closed the reminder toast.

## Interpretation
- **Minimum registration:** the per-user key
  `HKCU\Software\Classes\AppUserModelId\<AUMID>` with `DisplayName`, and optionally
  `IconUri`. No shortcut and no COM activator. Without it, `Show()` succeeds silently and nothing
  appears on screen, so the agent cannot tell from the call that the toast was not shown.
- **What the installer (Phase 4) must create:** that key. The agent could write it itself, since
  it is per-user and needs no privilege. Its removal belongs to the uninstaller, along with the
  sender entry Windows adds under the notification settings.
- **F-14:** a `scenario="reminder"` toast with a button stays until dismissed, so native mode can
  meet F-14.
- **F-17:** with DND on, Windows held back the default toast (history only) but showed the
  reminder. So for native mode:
  - with default toasts, DND is respected by Windows itself;
  - with reminder toasts, DND is broken through.
  - F-14 and F-17 conflict here. The owner's F-17 decision (2026-12-08, documented signals only)
    relies on Windows holding back native toasts under DND, which holds for default toasts only.
    Whether native mode uses reminder toasts (F-14) or default ones (DND) is left to AGT-02.
- **Not shown:** a button that reaches the app (`Mute 15 min` with foreground or background
  activation). That needs a COM activator (`CustomActivator` value under the AUMID key and a
  registered CLSID) or a protocol. It is left to AGT-02 or the installer.

## Limitations
- Activation of the app from a button was not tested (above).
- One build, one session, one DisplayName. `IconUri` was not set (the banner showed a generic
  icon).
- The toasts were raised from PowerShell 5.1, which ran elevated (started from the MCP shell).
  The agent will raise them unelevated through the `windows` crate (ADR-0010 for COM/WinRT); it
  was not prototyped in Rust.

## Cleanup and rollback
`toast.ps1 -Cleanup` cleared both AUMIDs' history and removed the registry key
(`keys_left=0`). The sender entry Windows had added under the notification settings was also
removed, and the check after that found none. DND was turned off (FX-18's final probe line).

## Verdict
**Supported** for build 26300.9974:
- an unpackaged process shows native toasts once a per-user AUMID key with `DisplayName` exists;
- a reminder toast stays until dismissed and breaks through DND;
- a default toast is held back under DND.

Button activation of the app: **not executed**.
