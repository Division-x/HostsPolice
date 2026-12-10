# LAB-011: LAB-007's two-user run with remote switching

Raw evidence under `raw/`; the run procedure is `testing/lab/two-users.ps1` driven by
`scripts/lab/winlab.sh two-users <commit> <dir> -Remote` (LAB-010 switching, nobody at the console).

## Interrupted run (2026-12-10 13:01, commit 98d6230)

`raw/20261210T130115-98d623050a93-interrupted/`. Every two-user check up to LAB-004 passed,
both user switches done remotely (`progress.log`). At 13:15 the operator machine lost power;
the SSH session died and took `two-users.ps1` with it during LAB-004's FX-11 phase, so neither
restore block ran. **Not a verdict**: LAB-004, OD-14, end histories and restore were not executed.

Recovery at 13:33 (lock still held): the two restore blocks run by hand (NRPT rule and
ground-truth DNS server removed, service stopped and deleted, ETW session stopped, hosts copied
back from the baseline backup, agents stopped, both accounts signed out with `session.ps1`,
agent keys, tasks and shared folder removed). The state then matched `state-before.txt` exactly,
profiles included (`recovery.log`, `logs/state-after-recovery.txt`); the lock was released.

## Full runs (2026-12-10, commit 006cdeb)

| Run | Evidence | Duration | Verdict |
|---|---|---|---|
| 1 | `raw/run1-20261210T133412/summary.txt` | 33 min | **PASS**, 11/11 |
| 2 | `raw/run2-20261210T140752/summary.txt` | 34 min | **PASS**, 11/11 |

Same verdict on every check in both runs. Both user switches of each run were done by the
script itself (`switch to …: at console: True`), nobody at the console. Highlights, identical
in both runs unless stated: 4 identities resolved at once with 0 foreign rows; popup, counts and
mutes as F-12..F-16 say; F-21 resets after service restart, lock and logoff/logon; LAB-004 PASS
against OD-08 with 2 agents registered and alive, their histories untouched; agents peak
≤ 39.1 MB and 0.00 % CPU (OD-14); restore with no machine or test-profile change.

The "Not monitoring" notice on service restart was seen in **both** sessions in both runs
(A after 15 s, B after 2 s), including the one not at the console. LAB-007's run missed it in
a disconnected session; here it did not reproduce. AGT-03 then traced that miss to the test,
not the agent ([AGT-03](../AGT-03/README.md)).

## Limitations

- One machine, one Windows build (26300.10248), two test accounts.
- The interrupted run above is evidence of the recovery only, not a verdict.
- Like LAB-007, only LAB-004's summary is kept per run; its raw sink and FX-11 traces stay on the lab.
