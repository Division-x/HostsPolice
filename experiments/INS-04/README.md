# INS-04: the MSI starts the tray app after an interactive install; app icon

| | |
|---|---|
| Item | [INS-04](../../backlog/items/INS-04.md); [ADR-0030](../../docs/adr/0030-launch-after-install-and-app-icon.md) |
| Candidate | `HostsPolice-0.1.0-x64.msi` from CI run 49122702001 (commit `02c4e84`), sha256 `15e64b30…b628` |
| Procedure | [run.sh](procedure/run.sh), [ed.ps1](procedure/ed.ps1); UAC answered by [FX-22's uac.ps1](../FX-22/procedure/uac.ps1) |
| Windows | Windows 11 Home 26H2, build 26300.10251, x64 |
| Date / operator | 2026-12-13 / Division-x (agent) |
| Lab lock | taken and released by each run. The restore reinstalled the MSI that was there before and started its agent again in the console user's session |

## Question
After a double-click install, does the agent start by itself as the installing user, not elevated,
in their session? Does a silent install start nothing? Do the Start menu and Installed apps show
the HostsPolice icon?

## Procedure
1. Uninstall what is installed.
2. **A:** a temporary administrator at the console installs with the full UI, started as a
   double-click (by the shell, from a limited token), and answers the consent prompt.
3. **B:** the standard test user installs the same way, and gives the temporary administrator's
   credentials.
4. **C:** a silent install (`/qn`).
5. For every agent process, record:
   - its user, session, `TokenElevation`, integrity level and parent;
   - the install log's `UILevel` and `LaunchAgent` lines;
   - the files behind the shortcut's icon and Installed apps' icon (`ProductIcon`), with their
     hashes against `assets/icons/app.ico`.
6. Restore.

## Expected observations
- **A and B:** one agent, run by the installing user in the console session, with
  `elevated=0` and integrity `0x2000` (medium).
- **C:** no agent, and no `LaunchAgent` in the log.
- **Icons:** both are `app.ico`, with the hash of `assets/icons/app.ico`.

## Actual observations
| Run | Verdict | Notes |
|---|---|---|
| [run1](raw/run1/log.txt) | not executed | Harness: msiexec was started by a scheduled task, which has no foreground. UAC then only flashed in the taskbar, and no prompt came up. Stopped by hand and restored |
| [run2](raw/run2/log.txt) | **A, C: PASS** | **A:** agent `hostspd-admin-t`, session 10, `elevated=0`, `0x2000`. `LaunchAgent` ran after the install ended with status 0. **Icons:** both `app.ico`, `D122DC45…B44E`, the same as `assets/icons/app.ico`. **C:** no agent, and no `LaunchAgent` in the log. **B:** not counted, harness. A test account left from run1 had a different password from the harness's, so the credentials were refused (1602) |
| [run3](raw/run3/log.txt) | not executed | Harness: a newly created profile kept the foreground, so no UAC prompt came up. The pending install blocked C (1618). The harness now cancels a pending install |

The harness now starts msiexec through the shell, as a double-click does. INS-05's runs 3 and 4
then passed the same checks on the INS-05 package, which contains this change and adds a setup
dialog:
- **administrator (D):** the agent ran as that user, in their session, `elevated=0`, `0x2000`,
  and its parent is that user's `explorer.exe`;
- **standard user with an administrator's credentials (F):** the same, as the standard user.

These count as this item's B, twice.

A capture of Start's search in run2 showed the HostsPolice entry with the app icon. It is not
committed, because it shows the lab's desktop.

## Interpretation
`LaunchAgent` runs in the UI sequence after `ExecuteAction`, so it runs in the msiexec that the
user started, only with a UI, and only after the install succeeded. Starting it through
`explorer.exe` hands the start to the user's shell, so the agent never takes on the installer's
elevation. That holds for the over-the-shoulder case too: the agent belongs to the standard user,
not to the administrator who approved the install.

## Limits
- One Windows build, and only the Home edition.
- A remote-desktop session was not tested.
