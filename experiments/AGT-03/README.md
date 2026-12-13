# AGT-03: service-down notice in a session that is not at the console

| Field | Value |
|---|---|
| Experiment ID | AGT-03 (run 1) |
| Backlog item | [backlog/items/AGT-03.md](../../backlog/items/AGT-03.md) |
| Research question | Does the agent show its "Not monitoring" notice when its session is not at the console, and if LAB-007 did not see it, was that the agent or the probe? |
| Hypothesis | Stated before the run: the agent stays quiet (F-17's `ui::quiet()`, which hides every card while `SHQueryUserNotificationState` reports busy, D3D full screen or presentation mode) in a **locked** session. LAB-007's manual switch locked the sessions; LAB-011's remote switch (`WTSDisconnectSession`) does not, which would explain why LAB-011 saw the notice |
| Related requirements | F-17, F-21, R-03 |
| Related ADRs | ADR-0016, ADR-0017 |
| Related claims | C-47 |
| Git commit | `29207f69d19f0830e1fba4747a80185f48f9d927` (clean tree; no agent code change since LAB-007's run commit `16c6dc1`) |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64 |
| Environment | Service `hostspd-detector` (ADR-0016 identity, file sink); agent in `hostspd-user-a`, started by its `Run` value at a remote sign-in (LAB-010); owner's session at the console otherwise |
| Date / operator | 2026-12-10 / Division-x (agent), nobody at the console |
| Lab lock | taken 15:53, released 16:03 after the restore check |

## Procedure
[`procedure/run.ps1`](procedure/run.ps1). It builds the service and agent, signs A in remotely,
then, for each condition, polls A's agent windows with `testing/lab/agent-probe.ps1 -Mode windows`
every ~4 s through a 40 s service stop and reports the session's
`SHQueryUserNotificationState` (`quns`) on each poll:

| Condition | How it is reached |
|---|---|
| `console` | A at the console, unlocked (control) |
| `disc` | owner's session connected by `session.ps1` (WTSConnectSession): A disconnected, not locked, as in LAB-011 |
| `lock-con` | A brought back, `LockWorkStation` run in A's session: A locked at the console |
| `lock-disc` | then the owner's session connected: A locked and disconnected, as after LAB-007's manual switch |

Restore: A signed out, its agent keys removed, service, tasks and folder removed, state compared.

## Expected observations
Hypothesis true: notice in `console` and `disc`; none in `lock-con` and `lock-disc`, with
`quns` 2, 3 or 4 there.

## Actual observations
[`raw/run1/observations.log`](raw/run1/observations.log):

| Condition | `quns` | Notice |
|---|---|---|
| `console` | 5 (accepts notifications) | seen after 12 s, gone after the restart |
| `disc` | 1 (not present) | seen after 12 s, gone after the restart |
| `lock-con` | 1 | seen after 12 s, gone after the restart |
| `lock-disc` | 1 | seen after 12 s, gone after the restart |

Restore: `changed=[]` ([before](raw/run1/logs/state-before.txt), [after](raw/run1/logs/state-after.txt)).

## Interpretation
- **Hypothesis refuted.** A locked or disconnected session reports `QUNS_NOT_PRESENT` (1),
  which `ui::quiet()` does not treat as quiet. The agent showed the notice, and the probe saw it,
  in every session state, including LAB-007's locked and disconnected one.
- **Cause of LAB-007's miss: not the agent.** The same agent code showed the notice in a
  session away from the console in three independent runs (LAB-011 runs 1 and 2, this run).
  LAB-007's miss was on the test side. Its probe of that day recorded nothing on a miss (the
  diagnostics came after, in `e88c27b`), so exactly which probe call failed cannot be
  recovered. It did not reproduce in any later run.
- No agent change, so no regression test is due (acceptance criterion 2 applies only to an
  agent cause).

## Limitations
- One run, one account, one build. LAB-007's exact conditions (a person at the console using
  the Start-menu switch) were reproduced with `LockWorkStation` plus WTSConnectSession, not by
  hand.
