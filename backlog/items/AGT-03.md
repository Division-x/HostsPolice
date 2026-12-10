# AGT-03: Service-down notice in a session that is not at the console

- **Status:** Done
- **Owner:** Division-x
- **Type:** Investigation and fix (Phase 2); found by LAB-007

## Objective
Find out whether the agent shows its "Not monitoring" notice (F-21 context, service outage) in a session that is signed in but not at the console (Fast User Switching), and fix it if not.

## Context
In LAB-007 run 1 the notice was not seen in either test session during a 68 s service outage, while both sessions were disconnected; in the console session it appears after 14–15 s. It is not known whether the agent did not show it or the UI Automation probe could not see it. `testing/lab/agent-probe.ps1` `windows` now records the session's notification state (`quns`) and the agent's top-level window count for this case.

## Related requirements / ADRs
F-21, R-03 / ADR-0016, ADR-0017

## Constraints
Users are switched remotely (LAB-010). Lab lock; restore verified.

## Dependencies
LAB-007

## Acceptance criteria
- [x] The cause is established on the lab (agent or probe), with evidence.
- [x] (not applicable: not the agent) If the agent: fixed, with a regression test, and the notice is observed in a disconnected session.

## Definition of Done
See `AGENTS.md` → Definition of Done.

## Result
Not the agent: it showed the notice, and the probe saw it, with the session at the console, disconnected, locked, and locked and disconnected (`quns` 1 or 5, never quiet), and in both LAB-011 runs. LAB-007's miss was on the test side; its probe of that day kept no diagnostics (`experiments/AGT-03/`).
