# FX-22: Elevation path for the writer

| Field | Value |
|---|---|
| Experiment ID | FX-22 (run 1) |
| Backlog item | [backlog/items/FX-22.md](../../backlog/items/FX-22.md) |
| Research question | How does the agent start the writer elevated, what does UAC show for an administrator and a standard user, can the content travel without a path or command line, and can the agent refuse a writer outside a protected folder? |
| Hypothesis | `ShellExecuteExW` "runas" from the agent's limited token; a named pipe served by the agent, open only to elevated administrators, both ends checking the other's PID; UAC itself does not tell a protected folder from a user-writable one, so the agent must check |
| Related requirements | F-33, R-09, OD-15, OD-18 |
| Related ADRs | ADR-0016 rule 4; security invariant 5; T3 |
| Related claims | C-53 |
| Git commit | procedure at this branch's FX-22 commits (`procedure/`) |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64 |
| UAC settings | EnableLUA=1, ConsentPromptBehaviorAdmin=5, ConsentPromptBehaviorUser=3, PromptOnSecureDesktop=1, ValidateAdminCodeSignatures=0, EnableSecureUIAPaths=1 (defaults) |
| Environment | Owner's administrator session (limited token) and `hostspd-user-a` (standard user), both at the console; temporary administrator `hostspd-admin-t` for the credential prompt (owner-approved, deleted with its profile) |
| Date / operator | 2026-12-10 / Division-x (agent) |
| Lab lock | taken before setup, released after the verified cleanup (file 13) |

## Procedure
Test harness only, not product code (`procedure/`):

- `writer.cs`: an unsigned test writer built on the lab with the .NET Framework `csc.exe`. It
  takes no arguments. It finds its parent PID, connects to the pipe `hostspd-fx22-<parent>`,
  and refuses it unless `GetNamedPipeServerProcessId` is that parent. It reads
  length + bytes, answers with the SHA-256 and its own Administrators role, and writes a report to a
  fixed path. It never touches `hosts`.
- `agent.ps1`: run by a scheduled task with the session user's limited token, as the agent runs.
  It checks that the writer's path is protected, then:
  1. creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE` and the DACL
     `D:P(A;;GA;;;SY)(A;;GA;;;BA)`;
  2. tries to open the pipe from another process holding its own limited token (negative case);
  3. starts the writer with `ShellExecuteExW` "runas";
  4. accepts the client only if `GetNamedPipeClientProcessId` equals the started process's PID
     and the client's image path is the expected one.

  Modes:
  - `nocheck` launches even when the check refuses, to see the prompt for that path.
  - `squat` makes a child process serve the pipe name first.
- `uac.ps1`: run as SYSTEM on the secure desktop of the session through PsExec
  (`-s -i <session> -x`), like `testing/lab/session.ps1`'s LogonUI step. It records the prompt's
  UI Automation tree and answers No, Yes, or the test administrator's credentials. It types a
  password only after checking that the selected account is the test administrator.
- `run.ps1`: setup, one case, and cleanup.

Two copies of the same `writer.exe` were used:
- `C:\Program Files\hostspd\` (created by hand, as OD-15 says): the default ACL, where only
  TrustedInstaller, SYSTEM and Administrators can write;
- `C:\Users\Public\hostspd-fx22\`: INTERACTIVE, SERVICE and BATCH have Modify.

## Actual observations
Raw console captures are in [raw/run1/](raw/run1/), in the lab's display language (Spanish) and
sanitized. Earlier attempts that failed because of procedure bugs are kept and named as such.

### What UAC shows
| Case | Session | Path | Prompt | Shown |
|---|---|---|---|---|
| d1, a1, a3, a4 | administrator (limited token) | Program Files / Public | consent: Yes / No | "unknown publisher" question; `writer.exe`; "Editor: Desconocido"; "Origen del archivo: Unidad de disco duro en este equipo"; full program location |
| b0, b1, b3 | standard user | Program Files / Public | credentials | the same lines, plus "type an administrator user name and password". The first administrator account is preselected. "More choices" opens `CredentialsList` with every administrator, including the console owner and `hostspd-admin-t` |

For the unsigned writer, the prompt looks the same for both folders apart from the location
line (files 01, 02, 06, 11). UAC gives no sign that the Public copy is user-writable.

### Elevation and channel
| Case | Result |
|---|---|
| a1 (administrator, Yes) | `runas` err 0. The client PID equals the started writer's PID and the image matches. The writer's parent PID is the agent's PID, its server-PID check passed, and it has the Administrators role. Content delivered (SHA-256 matched both ways). File 04 |
| b1 (standard user, `hostspd-admin-t` credentials) | `runas` err 0. Same checks passed and content delivered. Elevation came from another account's credentials, yet the writer's parent is still the agent. File 10 |
| d1, a3, b0, b3 (No) | `runas` returns 1223 (`ERROR_CANCELLED`). No writer process |
| every case where the agent served the pipe | another process holding the same user's limited token was refused (`UnauthorizedAccessException`) |
| a4 squat | A child process of the same user served `hostspd-fx22-<agent PID>` first. Its DACL allowed Administrators, the worst case. The agent's `CreateNamedPipeW` with `FILE_FLAG_FIRST_PIPE_INSTANCE` **failed with 231** (`ERROR_PIPE_BUSY`). The elevated writer connected to the squatter, saw `server pid != parent`, and **refused** before reading. File 05 |

In attempt 1 (file 02) the squatter's pipe had the default DACL. The elevated writer did not
connect to it within 5 s (`TimeoutException`), so the case was rerun with a squatter open to
Administrators.

### Protected-folder check
The agent-side check (`Test-Protected` in `agent.ps1`) walks from the file up to the root. Every
level must be owned by SYSTEM, Administrators or TrustedInstaller. No other SID may hold the
rights below at that level:

| Level | Rights that refuse |
|---|---|
| The file | any write-type right |
| Its folder | add files or folders, delete, change ACL or owner |
| Folders above | delete, delete children, change ACL or owner |

| Case | Result |
|---|---|
| Program Files copy, default ACL (a1, b1) | protected: launched |
| Public copy (a2, b2) | refused: INTERACTIVE (`S-1-5-4`) has Modify on the file. **No prompt was shown** |
| Program Files copy after `Users:(OI)(CI)(W)` was added to the folder (c1) | refused: Users (`S-1-5-32-545`) has Write on the file. The ACE was then removed and the SDDL verified identical |

A first version that counted any write-type right at every level refused even Program Files (d1).
The reason: Authenticated Users may create folders in `C:\`. That right does not let anyone swap
the writer's path, so the check now counts rights by level.

## Interpretation
- **Hypothesis supported.** `ShellExecuteExW` "runas" from the agent's limited token raises the
  correct prompt for both administrators and standard users. A named pipe can deliver the content
  with no path or command line. In this run, the elevated writer's parent was always the agent,
  including the over-the-shoulder case.
- **The pipe is protected at both ends:**
  - The DACL `D:P(A;;GA;;;SY)(A;;GA;;;BA)` keeps out the user's own limited processes. The
    Administrators group is deny-only in a limited token, so BA matches only elevated tokens.
  - `FILE_FLAG_FIRST_PIPE_INSTANCE` makes squatting fail loudly at the agent.
  - The writer's server-PID == parent-PID check makes it refuse a squatter even when that
    squatter's pipe would let it in.
- **UAC does not protect the path.** An unsigned writer in a user-writable folder gets the same
  prompt as one in Program Files. So the agent's own check (OD-15) is required before every
  elevation, and this run shows it refuses both a user-writable folder and a Program Files
  folder that was made writable.
- The publisher reads "unknown" until the writer is signed. A standard user sees every local
  administrator account in the credential prompt.

## Recommendations for the writer ADR (WRT-00)
1. Elevate with `ShellExecuteExW` "runas", passing no arguments.
2. Keep the returned process handle open until the pipe client is verified, so the PID cannot be
   reused. This procedure closed it early; the product must not.
3. The agent creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE` and a DACL for SYSTEM and
   Administrators only. It treats a creation failure as an attack and does not elevate.
4. The agent accepts only a client whose PID is the started process and whose image is the
   checked path.
5. The writer accepts only a server whose PID is its parent. It reads only the length-prefixed
   content and never reads a path from the pipe.
6. The agent runs the level-based protected-path check right before every elevation, and refuses
   with a clear message.

## Limitations
- One run, one build, default UAC settings, an unsigned writer. A signed writer's prompt and
  `ValidateAdminCodeSignatures` were not tested.
- The parent-PID result is what this build did. The ADR should still treat it as an observation
  to recheck, not a documented contract.
- The protected-path check is a PowerShell sketch. Junctions and reparse points on the path were
  not exercised here; FX-21 covers reparse detection for `hosts` itself.
- The time from launch to prompt includes PsExec start-up and is not a UAC measurement.
- The first standard-user attempt (file 07) found no account tile. It typed the test password
  into the preselected lab administrator's box and pressed Yes. The result was one failed sign-in
  on that account (threshold 10, not locked). The driver now types a password only after
  confirming the selected account (file 10).

## Cleanup and rollback
Done in this order (file 13):
1. The console went back to the owner's session and `hostspd-user-a` was signed out.
2. `hostspd-admin-t` was deleted together with its profile, and its line removed from the
   private accounts file.
3. `C:\Program Files\hostspd`, `C:\Users\Public\hostspd-fx22`, `C:\ProgramData\hostspd-fx22` and
   the tasks were removed. No `consent.exe` or `writer.exe` was left running.

`hosts` was never written; its hash matches the baseline.

## Verdict
C-53 (the agent can elevate a writer from a protected folder and hand it the content over a
mutually checked pipe, without a path or command line): **supported** (build 26300.10248) for an
administrator (consent) and a standard user (credentials). The squatting and same-user negatives
held. UAC does not tell a user-writable writer from a protected one; the agent-side check does.
