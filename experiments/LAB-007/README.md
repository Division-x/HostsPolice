# LAB-007: Phase 2 exit run, two users on one machine

| Field | Value |
|---|---|
| Experiment ID | LAB-007 (one full run and rehearsals; closed by the owner on 2026-12-10 with the limitations below) |
| Backlog item | [backlog/items/LAB-007.md](../../backlog/items/LAB-007.md) |
| Research question | With two interactive users signed in at once (Fast User Switching), does each agent show only its own user's detections and behave as F-10..F-21 say, and does the detector still meet OD-08 with the agents connected? |
| Hypothesis | Stated before the runs: yes, every check passes |
| Related requirements | F-10..F-21, R-03, invariant 4, OD-08, OD-14 |
| Related ADRs | ADR-0016, ADR-0017, ADR-0020, ADR-0022 |
| Related claims | C-47 (new) |
| Git commit | full run 1: `16c6dc149ce3fff3a813ff57bb8241ecae9b2c34`; rehearsal after the fix: `e88c27bf0797f9c087ffef7c0d7af3cf5810d98c` |
| Windows | Windows 11 Home 26H2, build 26300.10248, x64 |
| Environment | Service `hostspd-detector` with ADR-0016's identity and the file sink; the agent in `hostspd-user-a` and `hostspd-user-b` (LAB-002), started by their `Run` value at a real sign-in, `--settings` pointing at test files; the owner signed in at the console and switching users by hand (owner decision, option A) |
| Date / operator | 2026-12-10 / Division-x (agent), owner at the console |
| Lab lock | taken and released by `scripts/lab/winlab.sh two-users` |

## Procedure
[`testing/lab/two-users.ps1`](../../testing/lab/two-users.ps1), driven by
`scripts/lab/winlab.sh two-users <commit>`; checks in
[`testing/lab/README.md`](../../testing/lab/README.md#phase-2-exit-run-two-users-lab-007). The
script builds on the lab, adds RFC 5737 fixture names to `hosts`, installs the service, writes
the `Run` values, asks the owner for two switching steps and drives each agent through UI
Automation probes run as scheduled tasks in that user's session
([`testing/lab/agent-probe.ps1`](../../testing/lab/agent-probe.ps1)). It then runs LAB-004 with
both agents connected and restores everything, signing both test accounts out.

`-Rehearse` runs the same script in the console user's own session only, with no switching:
it cannot observe sign-in, lock or logoff, and gives no verdict.

## Results (raw evidence separate)

Full run 1, [raw/run1/summary.txt](raw/run1/summary.txt): **RESULT: FAIL** (2 of 11 checks).

| Check | Verdict | Observed |
|---|---|---|
| start at sign-in (F-10) | passed | both agents started from their `Run` value at a real sign-in |
| two sessions at once, 0 leaks (invariant 4) | passed | A, B, the owner and SYSTEM resolving at once; each history equal to the service's attributions for that user and session, 0 foreign names |
| popup and aggregation (F-12..F-14) | passed | one card at a time, counts ×4/×3 and ×4/×2, card stays until Dismiss |
| mutes and global mute (F-15, F-16) | passed | session and timed mutes, Mute all on and off, history kept recording |
| F-21 reset: service restart | **failed** | no "Not monitoring" notice seen in either session within 30 s; A still muted (see Interpretation) |
| F-21 reset: lock | passed | same agent and service process, mutes reset |
| F-21 reset: logoff and logon | passed | B's agent ended at logoff; after signing in again, mutes reset |
| LAB-004 with the agents connected | passed | LAB-004 PASS against OD-08 ([raw/run1/lab004-summary.txt](raw/run1/lab004-summary.txt)): 0 false `Confirmed` in 2,062, 550/550, P95 65 ms, 7.8 MB, 0.28 % idle CPU, 0 leaks; 2 agents registered; histories unchanged by LAB-004's resolutions |
| agent resources (OD-14) | passed | peak 49 MB, idle CPU 0.00 % per agent ([raw/run1/od14-lab004.csv](raw/run1/od14-lab004.csv)) |
| histories at the end, 0 leaks | **failed** | 0 foreign names; A's history one row short of the service's attributions |
| restore | passed | machine and both test profiles as before ([raw/run1/state-before.txt](raw/run1/state-before.txt), [raw/run1/state-after.txt](raw/run1/state-after.txt)) |

Rehearsal on `e88c27b` ([raw/rehearsal/summary.txt](raw/rehearsal/summary.txt)), console
session only: 0 failed; the service-restart check passed there (notice after 14 s, cleared, mutes
reset).

## Interpretation
- **Isolation held.** No name of another user or session reached either agent, in any check
  (invariant 4).
- **The service-restart failure is two problems.**
  1. A script race, now fixed (`e88c27b`). The service notes show the new instance up at
     10:15:53, with A registered at 10:16:03 and B at 10:16:13. The script checked A's reset
     before A had reconnected (the agent backs off for up to 10 s). So A's check saw the old
     state, and one resolution was attributed with no agent connected (`no_agent: 1`). That
     missing row is also why the final history check failed.
  2. Unexplained: during the 68 s outage, the "Not monitoring" notice was not seen in either
     session. At that moment both sessions were disconnected, because the owner was at the
     console. In the console session (rehearsals) the notice appears after 14–15 s. Whether the
     agent does not show it in a disconnected session, or the probe cannot see it there, was not
     established. The probe now records the session's notification state and the agent's window
     count for that case; the follow-up is [AGT-03](../../backlog/items/AGT-03.md).
- **Not met:** "run twice with matching verdicts". After run 1 the owner closed the experiment
  (2026-12-10) and accepted these limitations, so there was no second full run.

## Limitations
- One full run, not two; its verdict is FAIL.
- The service-down notice in a session that is not at the console is unverified.
- Rehearsals cover only the console user's session.
- No suspend, hibernate or shutdown resets (not in this item's scope).
