# INS-05: the installer's "Start HostsPolice at sign-in, for every user"

| | |
|---|---|
| Item | [INS-05](../../backlog/items/INS-05.md); [ADR-0031](../../docs/adr/0031-opt-in-start-at-sign-in.md) |
| Candidate | `HostsPolice-0.1.0-x64.msi` from CI run 49124980573 (commit `a299b32`; its `installer/` is unchanged at the runs' commits), sha256 `bf345c85…5ef4` |
| Procedure | [run.sh](procedure/run.sh) and [ed5.ps1](procedure/ed5.ps1), with INS-04's [ed.ps1](../INS-04/procedure/ed.ps1) and [FX-22's uac.ps1](../FX-22/procedure/uac.ps1) |
| Windows | Windows 11 Home 26H2, build 26300.10251, x64 |
| Date / operator | 2026-12-13 / Division-x (agent) |
| Lab lock | taken and released by each run. The restore reinstalled the MSI that was there before and started its agent again in the console user's session. The test administrator and its profile were removed |

## Question
Does ticking the box make HostsPolice start at every sign-in? Does it start as that user and not
elevated, stay off once the user turns it off, and leave nothing behind when unticked or
uninstalled? Does the ADR-0030 start after install still hold with the dialog in front of it?

## Procedure
Every install is started by the user's shell, as a double-click is. The dialog's controls are
clicked with the mouse: Windows Installer's controls show to UI Automation as bare panes, with no
toggle or invoke.

- **D:** a temporary administrator at the console ticks the box and installs, answering the
  consent prompt.
  - Check the Active Setup entry and the agent started after the install.
  - Sign that user out and in again. Check the user's own `Run` value, the per-user Active Setup
    version and the agent.
- **E:** remove that user's `Run` value, as the settings switch does when turned off.
  - Sign out and in again: no agent, and no new `Run` value.
  - Uninstall: the entry is gone.
- **F:** the standard test user leaves the box unticked and installs with the administrator's
  credentials. Check that there is no entry, and check the agent started after the install.
- **G:** a silent install with `AUTOSTART=1` writes the entry, and the uninstall removes it.
- Restore.

## Expected observations
- **D:** after the install, the entry exists, and the agent runs as the administrator with
  `elevated=0` and integrity `0x2000`. After a new sign-in, the user's `Run` value points at the
  installed agent, the per-user Active Setup version is 1, and the agent runs again, not
  elevated.
- **E:** after the next sign-in, no `Run` value and no agent. After uninstall, no entry.
- **F:** no entry, and the agent runs as the standard user, `elevated=0`, `0x2000`.
- **G:** the entry exists, with the exact stub; after uninstall it is gone.

## Actual observations
| Run | Verdict | Notes |
|---|---|---|
| [run1](raw/run1/log.txt) | G: PASS; D–F not executed | Harness: the dialog step looked for a toggle pattern the controls do not have |
| [run2](raw/run2/log.txt) | F, G: PASS; D, E not executed | Harness: on a newly created profile, the clicks landed before the dialog came to the front, so no UAC prompt came up. The run now waits a minute after that first sign-in |
| [run3](raw/run3/log.txt) | **PASS** | **D:** entry; agent `hostspd-admin-t` s19, `elevated=0`, `0x2000`, parent its `explorer.exe`. After a new sign-in: `Run` = `"C:\Program Files\hostspd\hostspd-agent.exe"`, version 1, agent in s20, not elevated. **E:** no `Run` value, no agent; no entry after uninstall. **F:** no entry; agent `hostspd-user-a`, `elevated=0`, `0x2000`. **G:** entry with the exact stub, removed by the uninstall |
| [run4](raw/run4/log.txt) | **PASS** | The same as run3 (D in s22 and, after the new sign-in, s23) |

## Interpretation
Active Setup runs the stub once for each user, as that user, at their first sign-in after the
install. The stub writes the same `Run` value as the settings window, and Windows then starts the
agent with the user's normal, unelevated token. Turning the switch off sticks: Active Setup does not
run again for a version it has already run. The opt-in condition keeps an unticked install free of
the entry, and so does a silent install without `AUTOSTART=1`.

## Limits
- One Windows build, and only the Home edition.
- The settings switch was turned off by removing its registry value, the same value the window
  removes. The window itself was not clicked.
- The dialog is English only (ADR-0031 §5).
- The upgrade that keeps the choice (`RegistrySearch`) was not run: no later package has the
  dialog yet. It is checked by the table check only.
