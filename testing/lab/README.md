# Lab battery (ADR-0017 rule 10, LAB-006)

`battery.ps1` tests **one commit** on a Windows desktop.

1. It fetches the commit into an empty directory and verifies it is the exact commit.
2. It builds the workspace natively and runs the workspace tests, then the
   `needs:windows-lab` tests (`-- --ignored`).
3. It runs the smoke checks of the real binaries.
4. It stops whatever it started and compares the machine's state with the state before.

It prints one line per check (`passed`, `failed`, `skipped`, `not executed`) and a
`RESULT: PASS|FAIL` line. It exits 0 only on PASS, and it fails if any check failed or was not
executed. `skipped` is used only for "this commit has nothing to run here".

Whether a branch needs the battery is decided by
`python3 scripts/check_platform_independent.py --battery origin/dev`, not by judgement. Paste the
summary into the PR (template, "Checks"). A new push needs a new run.

## Running it

**On the owner's lab** (from Linux, with SSH access):

```bash
scripts/lab/winlab.sh battery <commit> [ITEM-ID]
```

The wrapper does the following:
- It takes the lab lock, and stops with "not executed" if the lab is busy.
- It sends the commit as a `git bundle`, so the lab does not fetch from GitHub.
- It runs **this checkout's** `battery.ps1`, so the tested commit cannot change what tests it.
- It releases the lock only if the restore check passed. Otherwise the lock stays and the
  recovery is manual (`docs/lab/windows-lab.md` §6).

**On a code owner's own machine** (ADR-0017 rules 9 and 12), in PowerShell:

```powershell
git clone https://github.com/Division-x/HostsPolice hostspd; cd hostspd
git fetch origin pull/<N>/head:pr-<N>            # external PRs: review the whole diff first
powershell -NoProfile -ExecutionPolicy Bypass -File testing\lab\battery.ps1 `
  -Source $PWD -Commit (git rev-parse pr-<N>) -WorkDir $env:TEMP\hostspd-battery-<N> -Operator <you>
```

Run the `battery.ps1` from your own reviewed checkout (`dev`), not from the PR. The script
removes environment variables that look like secrets (`*TOKEN*`, `*SECRET*`, `GH_*`, …) before
anything is built.

## Prerequisites for a machine

- A Windows **desktop** on a supported build (ADR-0014: 26H2, build 26300). The battery fails
  on Windows Server or another build.
- Git for Windows, and `rustup` with the version in `rust-toolchain.toml`.
  - The owner's lab builds with the `x86_64-pc-windows-msvc` host and VS Build Tools 2022 since
    2026-12-08 (LAB-002, [windows-lab §10](../../docs/lab/windows-lab.md#10-build-toolchain-lab-002)).
  - The `x86_64-pc-windows-gnu` host works for the product workspace too.
  - The summary records which toolchain was used.
- An elevated administrator, or a member of **Performance Log Users**, for the checks that start
  ETW sessions (FX-07). Under a standard user those checks are *not executed* and the run fails.
- Disk: one release build of the workspace (about 1 GB in `-WorkDir`). The sources and the build
  tree are deleted at the end; the summary and `logs\` stay.

## What it checks today

| Check | Fails when |
|---|---|
| preconditions | not a desktop, unsupported build, `git`/`cargo`/`rustup` missing, `-WorkDir` not empty |
| checkout | the commit cannot be fetched, or `HEAD` differs from it |
| build | `cargo build --workspace --release --locked` fails |
| tests | `cargo test --workspace --release --locked` fails or runs 0 tests |
| `needs:windows-lab` tests | `-- --ignored` fails (*skipped* if the commit has none) |
| poc loss probe (DEP-01) | `--loss-probe` in any mode exits non-zero, does not print JSON, cannot query its session, or leaves `hostspd-dep01` running |
| detector service (SVC-01) | The product `hostspd-service`, installed as `hostspd-battery-svc` with ADR-0016's identity, does not reach Running, has no `hostspd-detector` ETW session within 15 s of Running (the failure names the service state and the sessions listed), does not stop with exit 0, or leaves its session behind. Not executed without an elevated admin; fails without touching anything if a `hostspd-detector` session already exists |
| agent pipe (SVC-02) | The same service, with a `hosts` fixture added: its pipe's owner is not the service SID, the elevated battery account can create a second pipe instance, the lab client (`examples\pipe_client.exe`, started by a task in the console user's session with a limited token) does not get `Hello` first or does not receive its own detection of the fixture name, no `hosts-changed` follows the fixture's removal, the client reports a protocol error, the stop is not exit 0, or the pipe is still listed after it. Not executed without an elevated admin or without a console user. Prints only verdicts and counts |
| agent GUI (AGT-01, AGT-02, AGT-04) | The same service with a `hosts` fixture, and the real `hostspd-agent` started by a task in the console user's session with a limited token; `agent-probe.ps1` drives it through UI Automation in that session. Fails when no `Confirmed` card names the fixture, a focusable control has no name, the own-session process name is missing, the card takes the foreground or the agent has a taskbar button, *Mute for this session* does not close the card or the name shows again, the idle peak working set exceeds 128 MB or idle CPU exceeds 3 % over 30 s (OD-14), no *Not monitoring* notice appears with the service stopped or it stays after the restart, the mute survives the restart (F-21), or a second start's menu *Quit* does not end the agent. AGT-02: the agent starts with an unreadable test settings file (`--settings`); fails when no *Your settings could not be read* notice appears or the file changes at start; when the menu's *Settings…* does not open the window, a control has no name, the banner or the Do Not Disturb note is missing, the defaults are not shown, Tab does not walk the controls in order, or switching to Windows notifications, sound and start at sign-in is not applied; when the saved file is not exactly the expected preferences (or holds the `--lang` of the run), the unreadable file is not kept aside, the `Run` value or the AUMID key is not written; when peak working set or CPU over 30 s with the window open exceed OD-14; when a detection in native mode gives no `Confirmed` toast or also a card, or toasts remain after *Quit*; when the settings are not kept across a restart, or switching back does not remove the `Run` value and the AUMID key. AGT-04: when the menu's *Edit hosts file…* does not open the editor, a control has no name, the fixture's row is missing, toggling it does not show *1 unsaved change* or *Discard changes* does not bring back *No changes*, a line another program adds is not shown within 15 s (`HostsChanged`), peak working set or CPU over 30 s with the editor open exceed OD-14, or the editor does not close without changes. No save: a save needs the UAC prompt answered (see `experiments/AGT-04`). Puts back any `Run` value the user had and removes the AUMID key and the sender entry Windows adds. Removes the tray-icon entry the shell keeps for its path. Not executed without an elevated admin or a console user |
| hosts writer (WRT-01) | The real `hostspd-writer` installed in `%ProgramFiles%\hostspd` (removed after) and driven by `examples\writer-drive.exe` through the product's agent side. Fails when a second instance of the agent's pipe name is not refused, a writer outside a protected folder is started, a save is not `Saved` with exact bytes, the same SDDL, one backup of the previous bytes, the protected backup folder and one `ipconfig` flush; when a wrong hash, a malformed or oversize frame, an unknown backup, a read-only `hosts`, an extra hard link, a `ProgramData\hostspd` owned by Users or a junction there is not refused with its code (`Conflict`, `Rejected`, `ReadOnly`, `Unsafe`) leaving `hosts`, its SDDL, the backups and the flush count unchanged; when a change 2 s after a write is not `ChangedAfterSave`; when retention does not keep 20; or when restoring the first backup does not give back the original bytes. Fails if `%ProgramFiles%\hostspd` or `%ProgramData%\hostspd` already exist. Not executed without an elevated admin |
| restore | `hosts` SHA-256, its SDDL and attributes, the writer's folders, `hostspd*` ETW sessions, processes, services and scheduled tasks, the product pipe, the tray-icon entries remembered for `hostspd-agent.exe`, the agent's `Run` value, AUMID key and notification sender entry in the console user's hive, or the Dnscache state differ from before, or the sessions could not be listed. The values are written only to `logs\restore.log` |

ETW sessions are listed with `logman query -ets`; its exit code is checked, with three tries. If it
still fails, every check that looks at sessions fails, rather than reading the failure as "no session" (LAB-008).
`battery-selftest.ps1` checks these helpers, with a simulated `logman` failure, and that a command returns when its own process exits even if a descendant lingers (LAB-009: MSVC's `VCTIP.EXE` hung a run that waited with `Start-Process -Wait`); run it after changing them.

The tests run in release mode so that one build serves the tests and the smoke checks. CI runs
them in debug mode on every PR.

## Adding a check

A Windows-facing or GUI feature adds its check **in the same PR**:

- **A Rust integration test** that needs the lab: mark it `#[ignore = "needs:windows-lab"]`
  (ADR-0017 rule 2). The battery runs it with `--ignored`; nothing else changes.
- **A smoke check of a real binary:** add an entry to `$SmokeChecks` in `battery.ps1`.
  - `Applies` returns `$true` when the tested commit contains the feature, so older commits skip
    the check.
  - `Run` returns `'passed'|'failed', '<detail>'`, using the release binaries in `$Bin`.
  - Anything the check changes must be restorable. If the restore check does not already cover
    it, extend `Get-LabState`.
- **A GUI check** follows the same pattern once the desktop phase starts. The battery has none
  today.

Never print user names, SIDs, host names or addresses in a detail line: the summary is public.

## Limitations

- It runs under the caller's identity. A non-admin test identity per check needs LAB-002's test
  accounts.
- It does not check `hosts`-writing or DNS behaviour: no such product code exists yet (Phase 1).
  LAB-004 is the long per-build run (below).

## Per-build regression run (LAB-004)

`regression.ps1` validates **a Windows build** (a new UBR, ADR-0014) or **a release candidate**
(ADR-0015 rule 4) against the OD-08 budget (`docs/requirements.md` §5). It is not a per-change
check: the battery above is.

It builds `hostspd-service` (`--features lab-sink`) from one commit and runs that commit's
[SVC-01 procedure](../../experiments/SVC-01/procedure/run.ps1), unchanged:

1. the service installed as ADR-0016 says (LocalService, unrestricted service SID,
   `SeChangeNotifyPrivilege` only, SCM recovery);
2. the [FX-11 protocol](../../experiments/FX-11/procedure/fx11.ps1) against the running service,
   with the LAB-003 DNS server and NRPT rule as ground truth: 2,062 negatives (550 same-name,
   same-IP collisions), 550 positives, a 600 s idle window;
3. FX-06-style isolation: five identities in sessions 0 and 1 resolve at once;
   the console user plays the owner and must be an administrator, or the run stops with
   `precondition failed` and changes nothing (LAB-013). With a standard test user at the
   console, [`lab004.sh`](../../experiments/LAB-012/procedure/lab004.sh) puts a temporary
   administrator there for the run;
4. Dnscache restart, service crash with SCM recovery, SCM stop;
5. removal of everything it created and a comparison of the state before and after.

[`verdict.py`](verdict.py) then scores the run with FX-11's
[`budget.py`](../../experiments/FX-11/analysis/budget.py), unchanged, and prints:

| Check | Fails when |
|---|---|
| false `Confirmed` | any negative is `Confirmed`, or fewer than 2,000 negatives / 500 collisions ran |
| recall of `Confirmed` | below 95 % |
| detection-to-report P95 | above 500 ms |
| working set | above 15 MB at the end of the idle window |
| CPU while idle | 1 % of one core or more |
| isolation | an identity has no detection, a detection carries another identity, or a sink line has an unknown SID |
| service stop | not exit 0, a 7031/7034 after the stop, or an ETW session left |
| restore | anything differs from the state before (`hosts`, NRPT, UDP/53, service, user, profile, tasks, sessions, Dnscache) |

Three OD-08 rows are listed as `not measured`: failed resolutions and added latency need the
FX-08 harness, and the 24 h soak is FX-11's, never repeated (owner 2026-12-07). The last line is
`RESULT: PASS|FAIL against OD-08`; the script exits 0 only on PASS. A missing or unreadable
output file fails its check.

**On the owner's lab** (from Linux): `scripts/lab/winlab.sh regression <commit> [local-dir]`.
- It takes the lab lock (3 h), sends the commit as a bundle and runs **this checkout's**
  `regression.ps1` and `verdict.py`. The procedures (`run.ps1`, `fx11.ps1`, `budget.py`, the
  ground-truth server) come from the tested commit, so only commits from `dev` or a release
  branch are run this way.
- It copies the run's evidence and `summary.txt` back to `<local-dir>` (default
  `experiments/LAB-004/raw/<run>`). The raw sink and the stimulus records hold SIDs: they stay on
  the lab, in the work folder's `private\`.
- It releases the lock only if the restore check passed, or if a precondition failed before
  anything was changed.
- `-Quick` after the local dir runs a short FX-11 to try the procedure; its verdict is FAIL on
  the trial counts by design.

**Prerequisites:** an elevated administrator, an interactive owner logon (the isolation tasks run
in that session), AC power, `hosts` at the lab baseline, the build tools of the battery, and
Python (`-Python`, default the lab's). It takes about 25 minutes.

Summaries of runs: [experiments/LAB-004](../../experiments/LAB-004/README.md).

## Switching users remotely (LAB-010)

[`session.ps1`](session.ps1) signs in, switches between and signs out interactive users on the
lab with nobody at the console. Run it elevated, with the lab lock held. The password (private
notes) travels in a temporary file that the script deletes; never on a command line:

```powershell
.\session.ps1 list
.\session.ps1 switch hostspd-user-a -PasswordFile <temp file>   # new sign-in; the file is deleted after reading
.\session.ps1 switch hostspd-user-a                                       # existing session: no password
.\session.ps1 switch <console user>                                       # back to the owner's session
.\session.ps1 logoff hostspd-user-a
```

It needs Sysinternals PsExec (see [windows-lab.md](../../docs/lab/windows-lab.md) §9). A switch
away from a session disconnects it; that session's apps keep running. The console user's
session is never signed out. Shown on the lab on 2026-12-10: A new, B new, A again, the console
user again, then A and B signed out, all `True`.

## Phase 2 exit run: two users (LAB-007)

`two-users.ps1` shows end to end that each signed-in user's agent sees only that user's
detections and behaves as F-11..F-21 say, and that the detector still meets OD-08 with the
agents connected. It is a per-build or per-release run like LAB-004, not a per-change check.

Two standard test accounts (LAB-002,
[windows-lab §9](../../docs/lab/windows-lab.md#9-test-accounts-lab-002)) sign in by **Fast User
Switching**. With `-Remote` (`winlab.sh two-users <commit> [dir] -Remote`, LAB-011) the script
does the switching itself through [`session.ps1`](session.ps1) (LAB-010) and nobody is needed at
the console. The passwords come from the git-ignored private notes, travel in a file that the
script deletes on reading, and each sign-in hands its password over in a file only SYSTEM and
Administrators can read. Without `-Remote`, a line starting with `OWNER` asks the person at the
console to do the step. Either way the script observes each step (sessions, agent processes,
console session) and waits up to 30 minutes for it.

1. Builds `hostspd-service` (`--features lab-sink`) and `hostspd-agent` from the commit, installs
   the service as `hostspd-detector` with ADR-0016's identity, adds nine fixture names to
   `hosts`, and writes the agent's own `Run` value (ADR-0022) in each test profile, with a test
   settings file under `C:\ProgramData\hostspd-lab007` (never the user's `%APPDATA%`).
2. **Step 1** (remote, or `OWNER 1`): switch to account A, then to account B, then back. Each agent must start from its
   `Run` value at that real sign-in (F-10).
3. `agent-probe.ps1` runs in each account's session through a scheduled task. The two accounts,
   the owner (no agent) and SYSTEM resolve their names **at the same time**; a name all four
   resolve is included. Each history must equal, name by name, what the service's sink
   attributed to that account's `(SID, session)` since its agent started, with no name of anyone
   else (invariant 4).
4. Per account: one card at a time with the aggregated count, kept until *Dismiss* (F-12..F-14);
   *Mute for this session* and the timed *Mute* keep the name quiet (F-15); *Mute all* on and off
   (F-16); the history keeps recording while muted.
5. F-21: the service is restarted (degraded notice, cleared, mutes and *Mute all* reset); account
   B is signed out by the script (its agent and session end); **step 2** (remote, or `OWNER 2`): switch to A (unlock),
   to B (sign in again), then back. A's mutes must be reset by the lock alone (same agent and
   service processes), B's new agent must start with none.
6. OD-14: each agent's peak working set and CPU over 30 s idle.
7. The fixture and service are removed and **LAB-004** (`regression.ps1`, above) runs with both
   agents connected: it must PASS, its service must register both agents, both agents must stay
   up, and their histories must not change (LAB-004's identities are others). Each agent's
   working set and CPU are sampled every 10 s through it (`logs\od14-lab004.csv`).
8. Restore: both agents quit from their menu, both accounts are signed out, their `Run` value,
   tray-icon entries, AUMID key and notification sender entry are removed, and each test
   profile's state (unloaded, `Run` value names, those keys, `%APPDATA%\hostspd`, files named
   `*hostspd*`) and the machine's (`hosts`, services, tasks, processes, ETW sessions, pipe,
   Dnscache) must equal the state before.

| Check | Fails when |
|---|---|
| start at sign-in (F-10) | an agent does not start from its `Run` value at the sign-in |
| two sessions at once, 0 leaks | a lookup fails, the service did not register both agents, or a history differs from its own attributions or holds a name of another identity |
| popup and aggregation | not exactly one card on screen, a count differs from the lookups, or a card closes before *Dismiss* |
| mutes and global mute | a muted name, or any name under *Mute all*, shows a card; *Mute all* does not switch; the history stops matching |
| F-21 reset: service restart | no *Not monitoring* notice, it does not clear, or a mute survives |
| F-21 reset: lock | A's mute or *Mute all* survives the switch away, or its agent or the service restarted |
| F-21 reset: logoff and logon | B's agent or session survives the logoff, or a mute shows after signing in again |
| LAB-004 with the agents connected | LAB-004 is not PASS, its service registered fewer than 2 agents, an agent ended, or a history changed |
| agent resources (OD-14) | a peak working set above 128 MB or CPU above 3 % (idle, or mean through LAB-004) |
| histories at the end | as the concurrent check, after everything above |
| restore | the machine or a test profile differs from before |

**On the owner's lab** (from Linux): `scripts/lab/winlab.sh two-users <commit> [local-dir]`. It takes
the lock (4 h), sends the commit as a bundle, runs **this checkout's** `two-users.ps1`,
`agent-probe.ps1`, `regression.ps1` and `verdict.py`, copies `summary.txt`, `logs\` and the LAB-004
evidence to `<local-dir>` (default `experiments/LAB-007/raw/<run>`) and releases the lock only if
the restore passed or a precondition failed. The raw sinks hold SIDs and stay on the lab.
`-NoRegression` after the local dir skips LAB-004 for a trial; the run then fails by design.
`-Rehearse` needs nobody at the console: the console user's own session is the only account (its
agent started by a task, its profile not inspected beyond the tray entry removed), there is no
switching, the lock and logoff checks are skipped, nobody is signed out and LAB-004 runs with
`-Quick`. It ends with `RESULT: REHEARSAL` and is never a LAB-007 verdict: run it before asking
anyone to the console, so that the console trip is for a run expected to pass.

**Prerequisites:** those of LAB-004, the two test accounts signed out, and their first
interactive sign-in already done (Windows' first-run setup is not part of the run). About 1 h, of
which the person at the console needs about 10 minutes.

**On a code owner's own machine:** the same command line as `regression.ps1`, with `-Accounts` naming
two standard local accounts with profiles, and `-Python`.

Summaries of runs: [experiments/LAB-007](../../experiments/LAB-007/README.md).
