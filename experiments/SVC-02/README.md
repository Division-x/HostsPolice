# SVC-02: per-session routing over the agent pipe, two users × two sessions

| Field | Value |
|---|---|
| Experiment ID | SVC-02, runs 1–4 (run 4 is the scored run; runs 1–3 failed in the procedure, see Observations) |
| Backlog item | [backlog/items/SVC-02.md](../../backlog/items/SVC-02.md) |
| Research question | Does the product service, serving the ADR-0016 pipe, deliver to each connected client exactly the detections of its own `(SID, session)` and nothing of anyone else's? |
| Hypothesis | Stated before run 1 ([`analysis/score.py`](analysis/score.py)): yes. Every client gets all of its own resolutions and none of another identity's, the pipe owner is the service SID, SYSTEM is refused, no queue overflows |
| Related requirements | R-03, R-07, invariants 3 and 4 (`AGENTS.md`) |
| Related ADRs | ADR-0016, ADR-0020 |
| Related claims | C-44 (new) |
| Code | `hostspd-service` (`--features lab-sink`) and the lab client `crates/win/examples/pipe_client.rs`, both from the commit in `raw/run*/commit.txt`; FX-17's harness only for its `spawn` subcommand |
| Windows | Windows 11 Home 26H2, build **26300.10248**, x64 (the lab updated itself after FX-17; see [FX-20](../FX-20/README.md)) |
| Environment | Service `hostspd-detector` as ADR-0016 says (LocalService, unrestricted service SID, `SeChangeNotifyPrivilege` only), session 0. Clients: LAB-002's two standard accounts in session 0 and in the console session 1, the owner (limited token, console session), SYSTEM |
| Date / operator | 2026-12-09 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/drive.sh`](procedure/drive.sh) for each run |

## Procedure
[`procedure/drive.sh`](procedure/drive.sh) `<run>` takes the lock, sends the commit as a bundle,
builds on the lab, then:
1. [`setup.ps1`](procedure/setup.ps1) records the initial state, makes the work folder and its
   ACLs, writes one credential file per account (folder readable by SYSTEM and Administrators
   only), appends five fixture names to `hosts` ([`fixture.txt`](procedure/fixture.txt)), and
   installs and starts the service with the lab sink.
2. A scheduled task runs [`run.ps1`](procedure/run.ps1) as SYSTEM:
   - starts `pipe_client 45 --resolve <own name> 20 --out <file>` as `hostspd-user-a` and
     `hostspd-user-b` in session 0 and in the console session, through FX-17's `spawn`
     (`LogonUser` interactive, `TokenSessionId`, `CreateProcessAsUser`);
   - starts the same as the owner through a task with an interactive, limited logon;
   - records the owner SID and session of every client process while it runs;
   - runs the client as SYSTEM;
   - waits for every client to end, then replaces every SID by a label in the copies that leave
     the lab. The raw sink and the `.who` files with SIDs stay in the lab's private folder.
3. The files are copied back; [`cleanup.ps1`](procedure/cleanup.ps1) stops the service through
   the SCM, kills what is left, removes the tasks, restores `hosts` byte-exact and removes the
   work folder; the driver compares the state with the state before and releases the lock only
   if it matches.

Each client connects, sends `Hello`, waits 3 s, then resolves its own name 20 times every
500 ms while it keeps reading. All five clients start within about 2 s, so their resolutions
overlap.

## Expected observations
All of [`analysis/score.py`](analysis/score.py)'s cases pass: identity as labelled, owner =
service SID, Hello first with one instance for all, own resolutions received, 0 foreign,
received = sink's detections for the client's `(SID, session)`, clean end, SYSTEM refused with
error 5, router counters `queue_full 0` and `unsendable 0`.

## Observations
**Run 1** did not start the four test-account clients. They ran PowerShell, which a process
of another user cannot start in session 0 or in the console session without access to its
desktop (the same `0xC0000142` SVC-01 met). The owner's client passed (20 of 20, owner =
service SID, SYSTEM refused). Its cleanup killed the service process before stopping it, so the
service's ETW session stayed behind: it was stopped by hand (`logman stop hostspd-detector -ets`,
lab notes §6) and the state checked before the lock was released. Fixed: `cleanup.ps1` stops
the service through the SCM first; the client resolves its own stimulus (`--resolve`).

**Run 2:** the four `spawn` calls failed with "usage": PowerShell 5.1 split the command line at
its embedded quotes. Fixed: no quotes inside (the work path has no spaces).

**Run 3:** the session-0 clients connected and the service delivered their 40 resolutions
(router: `delivered 60, registered 3`), but `cmd.exe`'s redirection left their output files
empty, and `cmd.exe` did not start in the console session. Fixed: the client writes its own
file (`--out`) and is started directly, built for the GUI subsystem so it opens no window on the
owner's desktop.

**Run 4** passed every case: **38 of 38**, **0 leaks**
([`raw/run4/`](raw/run4/), score below).

| Client | Ran as | Received own | Foreign | Sink for its key |
|---|---|---|---|---|
| A-S0 | USER-A, session 0 | 20 | 0 | 20 |
| A-S1 | USER-A, session 1 | 20 | 0 | 20 |
| B-S0 | USER-B, session 0 | 20 | 0 | 20 |
| B-S1 | USER-B, session 1 | 20 | 0 | 20 |
| OWNER-S1 | OWNER (limited), session 1 | 20 | 0 | 20 |
| SYS | SYSTEM, session 0 | `CreateFileW` error 5 | — | — |

- Every client saw the pipe owner as `SID-SERVICE` and the same `hello` instance.
- The five clients' resolutions overlapped within one 10 s window (sink timestamps).
- Router counters at the end: `delivered 100, no_agent 0, queue_full 0, unsendable 0, refused 0,
  handshake_failed 0, registered 5, replaced 0`.
- All detections were `Inferred`: the build is not validated (ADR-0014), which caps the class.
  Routing does not depend on the class.
- Service stop: `Stopped`, exit 0; state after = state before.

Score of run 4 (`python3 analysis/score.py raw/run4`): 38/38 passed; identities leaking: 0.

## Raw evidence
`raw/run1` … `raw/run4` as produced, SIDs replaced by labels on the lab (`OWNER`, `USER-A`,
`USER-B`, `SYSTEM`, `SID-SERVICE`, `SID-OTHER`). No `SID-OTHER` occurs. `run.log` was written in
UTF-16 by PowerShell and converted to UTF-8; no other change.

## Interpretation
- The product's routing keeps each `(SID, session)` to itself on the real pipe: same user in two
  sessions and two users in one session got nothing of each other's, with the five clients
  connected and resolving at once.
- Identity came from the token: the clients sent only an empty `Hello`, and each got exactly
  what the sink attributed to its own token's user and session.
- The pipe the product creates has the owner FX-17 fixed (the service SID) and refuses SYSTEM.
- Nothing was lost on the way: received = attributed, for every client.

## Limitations
- One build (26300.10248), one machine. The "session 1" test-account processes are LogonUser
  tokens moved into the console session, as in FX-17, not Fast User Switching sessions
  (LAB-007 covers two real interactive users).
- Five clients, 20 resolutions each: no load or queue-overflow case on the lab (the unit tests
  cover a full queue, drops and the `Dropped` report).
- Negative protocol cases (bad `Hello`, bytes after it, a replaced connection) are covered by the
  unit tests in `crates/service/src/route.rs`, not on the lab.

## Cleanup and rollback
Every run ends with `cleanup.ps1` and the driver's comparison of `state-before.json` and
`state-after.json`: `hosts` at its baseline hash, no `hostspd*` service, task, pipe or ETW
session, both test accounts unchanged, Dnscache running, work folder gone. Run 1 needed the
manual session stop described above.

## Verdict (build 26300.10248)
- A client never receives another `(SID, session)`: **supported** (0 leaks, 5 identities,
  sessions 0 and 1).
- Identity from the token only: **supported**.
- SYSTEM refused, pipe owned by the service SID: **supported**.
