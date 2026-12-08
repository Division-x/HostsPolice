# FX-17: named-pipe security between agent and service

| Field | Value |
|---|---|
| Experiment ID | FX-17, runs 1–6 (run 3 is the scored run; runs 4–6 are a diagnostic) |
| Backlog item | [backlog/items/FX-17.md](../../backlog/items/FX-17.md) |
| Research question | Does ADR-0016 rule 3 hold on this build: only the intended client gets data, the client's identity comes from its token, a squatter is refused or detected, remote clients are rejected? |
| Hypothesis | Stated before run 1: yes, as documented. A pipe DACL that grants interactive users read/write without `FILE_CREATE_PIPE_INSTANCE`, plus `FILE_FLAG_FIRST_PIPE_INSTANCE` and `PIPE_REJECT_REMOTE_CLIENTS`, refuses every other instance and every remote client; the service reads SID and session from an identification-level token; the agent detects a squatter by the pipe owner or the server PID |
| Related requirements | R-03, invariant 4 (`AGENTS.md`) |
| Related ADRs | ADR-0006, ADR-0016 |
| Related claims | C-43 (new) |
| Code | [`harness/`](harness/) (throwaway, outside the workspace, `windows-sys` 0.59.0 as pinned by ADR-0018). Run 3 from commit `f549074`, runs 4–6 from `7e54daa`, `26b9182`, `8e96f7f` (`raw/run*/commit.txt`); `cargo fmt` applied after the runs, no other change |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Environment | Server: temporary service `hostspd-fx17`, `NT AUTHORITY\LocalService`, `SERVICE_SID_TYPE_UNRESTRICTED`, required privileges `SeChangeNotifyPrivilege` only (ADR-0016 rule 1), session 0. Clients: LAB-002's two standard accounts in session 0 and in the console session 1, SYSTEM, and SMB loopback. LanmanServer running |
| Date / operator | 2026-12-08 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/drive.sh`](procedure/drive.sh) for each run (21:22–21:31 lab time for runs 1–3, then once per diagnostic run) |

## Procedure
[`procedure/drive.sh`](procedure/drive.sh) `<run> [script]` takes the lock and builds the
harness on the lab. Then:
1. [`setup.ps1`](procedure/setup.ps1) creates the work folder, the ACLs, one credential file per
   account and the events file. Credentials and events sit in folders only SYSTEM and
   Administrators can read; LocalService may read the events.
2. A scheduled task runs [`run.ps1`](procedure/run.ps1) (or `diag-scm.ps1`) as SYSTEM.
3. The logs are copied back.
4. [`cleanup.ps1`](procedure/cleanup.ps1) removes everything and prints the final state.
5. The lock is released.

SYSTEM is used only to start the test accounts' processes in a chosen session:
`LogonUser(LOGON32_LOGON_INTERACTIVE)`, then `TokenSessionId` set to 0 or 1, then
`CreateProcessAsUser`. Each such token carries the `INTERACTIVE` SID.

**Server** (`fx17 service <cfg>`):
- Pipe `\\.\pipe\hostspd-fx17`, created with `FILE_FLAG_FIRST_PIPE_INSTANCE`,
  `PIPE_REJECT_REMOTE_CLIENTS`, unlimited instances. It reuses one instance, so the name never
  goes away while the server runs.
- Security descriptor `O:{SVC}D:P(A;;FA;;;{SVC})(A;;0x12019b;;;IU)`, where `{SVC}` is the service
  SID `NT SERVICE\hostspd-fx17`. `0x12019b` is read/write data, read/write attributes,
  `READ_CONTROL` and `SYNCHRONIZE`. It leaves out `FILE_CREATE_PIPE_INSTANCE` (`0x4`), which
  `GENERIC_WRITE` would include.
- Per client, the server reads one bounded request (512 bytes), then calls
  `ImpersonateNamedPipeClient`, `OpenThreadToken` (as self), `TokenUser`, `TokenSessionId`,
  `TokenImpersonationLevel` and `RevertToSelf`. It answers with the events routed to that
  `(SID, session)` and nothing else.
- The request carries a claimed identity, which the server logs and ignores.

**Client** (`fx17 client`):
- Opens the pipe with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`.
- Checks the server end two ways: `GetNamedPipeServerProcessId` against the PID the SCM gives
  for the service, and the pipe owner (`GetSecurityInfo`) against the service SID.
- It trusts the server if either check passes (ADR-0016 rule 3), and sends nothing otherwise.

**Events:** two markers for each of `USER-A`/`USER-B` × session 0/1. SIDs stay in the lab-only
events file; every log uses labels.

**Run 3 cases** (expectations in [`analysis/score.py`](analysis/score.py), written before run 1):

| Phase | Cases |
|---|---|
| P2 identity and routing | 4 identities (A/B × session 0/1) with honest claims; 6 forged claims (other user, other session, both directions); an anonymous-SQOS client; a client that offers full impersonation; SYSTEM (not an interactive user) |
| P3 squatters against the running server | A (session 1), B (session 0) and SYSTEM each try `CreateNamedPipe` on the name, with and without `FILE_FLAG_FIRST_PIPE_INSTANCE`; B tries again while the only instance is busy with a client; then a client checks the real server still answers |
| P4 remote | `\\localhost\pipe\…` and `\\127.0.0.1\pipe\…` against the real configuration. Control: a server without the flag and with Authenticated Users in the DACL, to show the SMB path works. Flag only: the same DACL with the flag |
| P5 squatter first | A creates the name first (permissive DACL, fake data), then the service starts. B's clients run with and without the check. Control: the service without `FILE_FLAG_FIRST_PIPE_INSTANCE` |

## Observations
**Run 1** stopped at setup: the lab blocks unsigned scripts unless `-ExecutionPolicy Bypass` is
passed, and setup was started without it. The run itself started anyway. Cleanup unregistered
the task, but unregistering does not stop a running instance, so that `run.ps1` kept running as
SYSTEM.

**Run 2** was contaminated by that leftover. The SCM log shows the orphan installing
`hostspd-fx17` at 21:23:05. At about 21:24:02 it re-pointed run 2's service to its own deleted
folder and stopped it. Run 2's results before that point match run 3 (P2: 13/13). Everything
after is void: the squatters found no pipe and created it
([`analysis/score-run2.txt`](analysis/score-run2.txt)). The procedure was fixed:
- `cleanup.ps1` now stops the task instance and kills every process of the work folder;
- `run.ps1` exits if its folder is gone;
- setup failure aborts the driver.

**Run 3** passed every case: 32 of 32 ([`analysis/score-run3.txt`](analysis/score-run3.txt)).

| Case | Result |
|---|---|
| Service pipe | Created with owner = service SID (`create ok owner=SVC`) |
| A/B × session 0/1 | Each got exactly its own two markers. The server logged `token_user`/`token_session` matching the client every time |
| 6 forged claims | Each got its own markers; the claim was logged and ignored |
| Impersonation level | `imp_level=1` (Identification) for all 13 identified clients, including the one that offered `SECURITY_IMPERSONATION`: the service has no `SeImpersonatePrivilege` |
| Anonymous SQOS | `OpenThreadToken` failed with 1347 (`ERROR_CANT_OPEN_ANONYMOUS`); server answered `ERR identity`, no data |
| SYSTEM client | `CreateFile` 5: not in the DACL |
| 7 squat attempts on the running pipe (A s1, B s0, SYSTEM; with/without first-instance flag; while busy) | All `CreateNamedPipe` = 5 (`ERROR_ACCESS_DENIED`); the server kept answering afterwards |
| Remote, real configuration | `CreateFile` 5 for both `\\localhost` and `\\127.0.0.1` |
| Remote control (no flag, AU in DACL) | Connected. The server saw `USER-A` with **token session 0** and sent A's session-0 markers; `GetNamedPipeClientProcessId`/`SessionId` returned meaningless values (65279, 25) |
| Remote, flag only (AU in DACL) | `CreateFile` 5; local clients of the same server got their data |
| Squatter first | The service's `CreateNamedPipe` with the first-instance flag failed with 5; the service stopped with exit code 5. B's verifying clients in sessions 0 and 1 refused the server (`owner=not-service`, PID ≠ service PID) and sent nothing. B's non-verifying control received the squatter's `FAKE-1`, `FAKE-2` |
| Squatter first, service without the flag (control) | The service started and joined the squatter's pipe as a second instance: owner `USER-A`, the squatter's DACL. All 4 clients reached the squatter and refused it |
| Squatter sees its victims | The squatter logged each victim's `token_user` and session at identification level before the client hung up |

**Server PID from the SCM.**
- Run 3: every client in session 1 got `OpenSCManager` = 5; every client in session 0 got the
  PID. The owner check alone carried `trusted=true` for session-1 clients.
- Runs 4–6 isolated the cause with the `scm` subcommand against `Dnscache`
  ([`procedure/diag-scm.ps1`](procedure/diag-scm.ps1)):

| Token | Session | Elevated | SCM PID |
|---|---|---|---|
| A, B (LogonUser by SYSTEM, kept in session 0) | 0 | 0 | OK |
| A, B (LogonUser by SYSTEM, moved to session 1 with `TokenSessionId`) | 1 | 0 | **5** (runs 4, 5, 6) |
| SYSTEM | 0 | 1 | OK |
| Console user, elevated (MCP) | 1 | 1 | OK (runs 4, 5) |
| Console user, `runas /trustlevel:0x20000` | 1 | **1** | OK (runs 4, 5). Not a non-elevated token, so it proves nothing about one |
| Console user, task with `RunLevel Limited` (logon by winlogon) | 1 | 0 | OK (run 6) |

`sc.exe` started the same way wrote empty files (no console for `cmd.exe`). Those files are kept
in `raw/` and not used.

## Raw evidence
`raw/run1` … `raw/run6`, with the files as produced and the SHA-256 of each in
[`raw/SHA256SUMS`](raw/SHA256SUMS). Logs carry labels instead of SIDs. `run.log` also carries
the lab work path and Spanish `sc.exe` output.

## Interpretation
- **Identity comes from the token.** The service, as LocalService with only
  `SeChangeNotifyPrivilege`, gets an identification-level token for every client. That is enough
  for `TokenUser` and `TokenSessionId`, and a client cannot offer more. A message never changed
  what a client received: 0 of 6 forged claims leaked anything, in either direction or across
  sessions of one user.
- **Routing key.** Same user in another session, and another user in the same session, both got
  nothing of the other's. The key must be the pair `(SID, session)`.
- **Squatting.**
  - The DACL without `FILE_CREATE_PIPE_INSTANCE` refuses every other instance, even from SYSTEM.
  - `FILE_FLAG_FIRST_PIPE_INSTANCE` makes the service fail if the name is already taken. Without
    the flag it silently shares the squatter's pipe: the control shows why the flag is required.
  - The owner check detects a first squatter, because the pipe's security descriptor (owner
    included) is the first creator's.
  - A first squatter still learns who connects, and from which session, before the agent hangs
    up. The service should be up before users log on (automatic start).
- **Remote clients.** Over SMB loopback a client arrives with a network logon in session 0, so
  without the flag a remote user would be routed session-0 data. The `INTERACTIVE`-only DACL
  refuses it, and `PIPE_REJECT_REMOTE_CLIENTS` refuses it on its own (flag-only case). Both
  layers are worth keeping. `GetNamedPipeClientSessionId`/`ProcessId` are meaningless for remote
  clients and must not feed identity.
- **Which squatter check the agent should use.**
  - The owner check worked for every token tested.
  - The SCM PID check failed only for tokens that SYSTEM moved into session 1. It worked for the
    console user's own non-elevated token in its real session, so the failure looks like an
    artefact of the moved token. That is not proven for a standard user in a session of their
    own (see Limitations).
  - IPC-01/AGT-01 should use the owner SID as the primary check, and treat the PID as a second
    signal that may be unavailable.

## Limitations
- One build (26300.9974), one machine.
- Interactive sessions: the test accounts' "session 1" processes are LogonUser tokens moved into
  the console session, not Fast User Switching sessions. The tokens are interactive (`INTERACTIVE`
  SID present, the DACL admitted them), but winlogon did not create them.
  - A standard user signed in at the console was **not executed**: it needs the owner at the
    laptop (`docs/lab/windows-lab.md` §9). FX-17's criteria do not depend on it, because every
    check above is a token or DACL check. It would only settle the SCM PID question for a
    standard user.
- The console user is an administrator (filtered token in run 6), not a standard user.
- Remote: SMB loopback only. No second machine, and the Public profile firewall was not changed.
- The harness is single-threaded and sequential. It says nothing about throughput or about many
  instances at once; that is IPC-01/SVC-02's job.

## Cleanup and rollback
Every run ends with `cleanup.ps1` and a state check: `raw/run*/state-before.json` against
`raw/run*/state-after.json`. After runs 3–6:
- no `hostspd*` service, task or pipe;
- no harness process;
- the work folder (credentials, events, ACL grants) is gone;
- both test accounts still exist and are enabled, unchanged;
- LanmanServer still running;
- the lock is released.

After run 1 the lock was removed by hand: the driver had been stopped before it got there. The
lock content was recorded first; it was this item's own lock.

## Verdict (build 26300.9974)
- Identity from the token, never from a message: **supported**.
- Session A gets nothing routed to session B, both directions, same and different users:
  **supported**.
- Creating an instance before (first-instance flag) and after (DACL) the server: **refused**.
  A first squatter is **detected** by the owner check.
- Remote clients over SMB loopback: **rejected**, by the flag alone and by the DACL alone.
- SCM PID check for an unprivileged agent: **inconclusive** for a standard user in their own
  session. It works for real session tokens tested, and fails for tokens moved between sessions.
