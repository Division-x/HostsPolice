# LAB-004: per-build regression run, runs 1–3

| Field | Value |
|---|---|
| Experiment ID | LAB-004 runs 1 and 2 |
| Backlog item | [backlog/items/LAB-004.md](../../backlog/items/LAB-004.md) |
| Research question | Does one command validate a build against OD-08 through the detector service, with the same verdict when repeated? |
| Hypothesis | Stated before the runs: yes, PASS twice. The procedure is SVC-01 run 1's, which met OD-08 on this build |
| Related requirements | OD-08 (`docs/requirements.md` §5), R-03, R-04, R-05 |
| Related ADRs | ADR-0004, ADR-0014, ADR-0015, ADR-0016 |
| Related claims | C-38 |
| Git commit | `ea7f91735920d5c7d635ff180583ff6342217304` (clean tree: yes; tested commit and scripts) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Environment | the owner's lab; SSH lab account (elevated) runs the procedure; owner logged on at the console; AC power |
| Date / operator | 2026-12-08 / Division-x (agent) |
| Lab lock | taken and released by `winlab.sh regression` for each run (run 1 09:25–09:46, run 2 09:46–10:06, lab time) |

## Procedure
One command per run, from Linux:

```bash
scripts/lab/winlab.sh regression ea7f91735920d5c7d635ff180583ff6342217304 experiments/LAB-004/raw/runN
```

It runs [`testing/lab/regression.ps1`](../../testing/lab/regression.ps1) and
[`testing/lab/verdict.py`](../../testing/lab/verdict.py) (described in
[testing/lab/README.md](../../testing/lab/README.md#per-build-regression-run-lab-004)):
- builds `hostspd-service` (`--features lab-sink`) from the commit;
- runs the [SVC-01 procedure](../SVC-01/procedure/run.ps1) unchanged: install as LocalService,
  FX-11 protocol with the LAB-003 ground truth, five-identity isolation, Dnscache restart,
  service crash, SCM stop, restore check;
- scores the FX-11 part with [`budget.py`](../FX-11/analysis/budget.py), unchanged.

A `-Quick` trial ran first to check the plumbing. Its verdict was FAIL on the trial counts
(34 negatives), as designed. It is not part of the evidence.

## Expected observations
PASS in both runs. Figures close to SVC-01 run 1: 0 false `Confirmed`, 550/550, P95 about 65 ms,
about 7 MB, about 0.3 % idle CPU, 0 leaks.

## Actual observations
Summaries: [`raw/run1/summary.txt`](raw/run1/summary.txt),
[`raw/run2/summary.txt`](raw/run2/summary.txt).

| OD-08 metric | Run 1 | Run 2 | Budget |
|---|---|---|---|
| False `Confirmed` | **0** in 2,062 negatives (550 collisions) | **0** in 2,062 (550) | 0 in ≥ 2,000, ≥ 500 collisions |
| Server logged each collision | 550 / 550 | 550 / 550 | — |
| Recall of `Confirmed` | **550 / 550** | **550 / 550** | ≥ 95 % |
| Detection-to-report | p50 64, **P95 65**, max 70 ms | p50 64, **P95 65**, max 71 ms | P95 ≤ 500 ms |
| Working set | **7.6 MB** | **7.6 MB** | ≤ 15 MB |
| CPU while idle | 1,625 ms in 600 s = **0.27 %** | 1,703 ms in 600 s = **0.28 %** | < 1 % |
| Handles | 92 | 92 | — |
| Isolation, 5 identities in sessions 0 and 1 | 5 × 5 detections, **0 leaks**, 0 unknown SIDs | same | 0 leaks |
| Service stop | exit 0, no 7031/7034 after it, no session left | same | — |
| Restore | `changed=[] ok=True` | `changed=[] ok=True` | — |
| **Verdict** | **PASS** | **PASS** | |

FX-11 tables: [`raw/run1/run/fx11-budget.txt`](raw/run1/run/fx11-budget.txt),
[`raw/run2/run/fx11-budget.txt`](raw/run2/run/fx11-budget.txt).

Not scored by the verdict, from the same runs ([`analysis/`](analysis/), SVC-01's
[`bursts.py`](../SVC-01/analysis/bursts.py)):
- Dnscache restart and service crash: 20/20 `Confirmed` before the Dnscache kill, after it and
  after the SCM restarted the killed service, in both runs.
- Detector counters of the first service instance, last line before the kill
  (`raw/runN/run/svc/sink.txt.notes`):
  - run 1: 0 lost, 0 queue full; 3 unattributed, 2 ambiguous;
  - run 2: 0 lost, 0 queue full; 3 `not_from_resolver`.
  SVC-01 run 1 had 0 unattributed and 0 ambiguous. These counters only drop or degrade an event.
- The service binary's SHA-256 differs between runs (`summary.txt`): each run builds in its own
  folder, and the build is not byte-reproducible.

The machine was checked again after run 2, outside the script: lock gone, `hosts` at the
baseline, no NRPT rule, nothing on UDP/53, no `hostspd*` service, process, ETW session, user,
profile or task, Dnscache running.

## Run 3: SVC-02's pipe server, build 26300.10248
Run for SVC-02's criterion "LAB-004 still PASS with the pipe server active", on its branch head
`c3558107f8333bddf235d942bd3b0d1781c40bff` (stacked on FX-20, which validated 26300.10248). Same
command, same unchanged procedure; the service now also serves the agent pipe, with no agent
connected. Summary: [`raw/run3/summary.txt`](raw/run3/summary.txt).

| OD-08 metric | Run 3 | Budget |
|---|---|---|
| False `Confirmed` | **0** in 2,062 negatives (550 collisions) | 0 in ≥ 2,000, ≥ 500 collisions |
| Recall of `Confirmed` | **550 / 550** | ≥ 95 % |
| Detection-to-report P95 | **65 ms** | ≤ 500 ms |
| Working set | **7.6 MB** | ≤ 15 MB |
| CPU while idle | 1,594 ms in 600 s = **0.27 %** | < 1 % |
| Isolation, 5 identities in sessions 0 and 1 | **0 leaks**, 0 unknown SIDs | 0 leaks |
| Service stop | exit 0, no 7031/7034 after it, no session left | — |
| Restore | `changed=[] ok=True` | — |
| **Verdict** | **PASS** | |

- The figures match runs 1 and 2 on 26300.9974: the pipe server costs no measurable working set
  or idle CPU (its accept thread blocks in `ConnectNamedPipe`).
- Router counters, last line of the restarted instance: `delivered 0, no_agent 20` and every
  other counter 0. With no agent connected each detection is dropped and counted, as SVC-02
  requires.
- Detector counters: 0 unattributed, 0 ambiguous, 0 lost.

## Raw evidence
`raw/runN/`: `summary.txt` and `run/` as `run.ps1` writes them, with `SHA256SUMS`. As in SVC-01,
the raw sink and the stimulus records hold SIDs and stayed on the lab, in each run's
`work\private\`. The copied files were checked for SIDs and account names: none.

## Interpretation
- **The verdict repeats:** two runs on 26300.9974 gave PASS. Every figure matches except idle CPU
  (0.27 % and 0.28 %) and the maximum latency (70 and 71 ms).
- **Phase 1 exit (`backlog/README.md`):** SVC-01, under ADR-0016's identity, passes the LAB-004
  run: OD-08 budget met and FX-06-style isolation with 0 leaks. The other condition, 0 false
  `Confirmed` in the CORE-02 replay, was met by #28.
- The unattributed, ambiguous and `not_from_resolver` counts differ from run to run. They change
  no verdict, but a later run that shows many more should be looked at.

## Limitations
- One build, one machine. The runs check this build and this commit, nothing else (ADR-0014).
- Three OD-08 rows are not measured by this protocol: failed resolutions and added latency (FX-08
  harness), and the 24 h soak (FX-11's, never repeated: owner 2026-12-07).
- The FX-14 power and session transitions are not part of the run (FX-14 covers them).
- The isolation identities lack FX-06's batch logon (see SVC-01).
- The procedures come from the tested commit, so the command is for commits from `dev` or a
  release branch, not external PRs.

## Cleanup and rollback
`run.ps1` removes the service, the user and its profile, the tasks, the fixture, the NRPT rule and
the DNS server, and compares the state before and after (`ok=True` in both runs).
`winlab.sh` released the lock only after that check. The manual check after run 2 is above.

## Verdict
**Supported** for build 26300.9974: the service meets OD-08 and keeps 0 leaks, and the
regression run gives the same verdict (PASS) twice. Run 3: **PASS** on 26300.10248 with SVC-02's
pipe server active.
