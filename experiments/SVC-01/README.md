# SVC-01: the detector service in the lab

| Field | Value |
|---|---|
| Experiment ID | SVC-01 run 1 (agent-only phases) and load soak 1. The FX-14 transitions are pending (they need the owner at the console) |
| Backlog item | [backlog/items/SVC-01.md](../../backlog/items/SVC-01.md) |
| Question | Does `hostspd-service`, under ADR-0016's identity, meet OD-08 under the FX-11 protocol, keep each event with its own user and session, follow a Dnscache restart, recover from its own crash and stop cleanly? |
| Hypothesis | Stated before run 1: yes. The service is the WIN-01 harness's loop under the SCM, so the classification results of WIN-01 run 2 should hold under LocalService |
| Related requirements | R-03, R-04, R-05, R-08, F-21; OD-08 (`docs/requirements.md` §5) |
| Related ADRs | ADR-0004, ADR-0006, ADR-0012, ADR-0016, ADR-0018 |
| Related claims | C-38 (new) |
| Code | `crates/service` (`--features lab-sink`), commit `51cb18b`; service binary SHA-256 in [`raw/run1/state-before.json`](raw/run1/state-before.json) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Ground truth | LAB-003 server + NRPT rule (FX-11); each isolation stimulus records its own SID and session |
| Date / operator | 2026-12-07 / Division-x (agent) |
| Lab lock | held for the whole run, released after the restore check |

## Procedure
[`procedure/run.ps1`](procedure/run.ps1) records the state, then runs six phases.

**0. Install.** The service is installed as `hostspd-detector`:
- `NT AUTHORITY\LocalService`;
- `SERVICE_SID_TYPE_UNRESTRICTED`;
- required privileges `SeChangeNotifyPrivilege` only;
- recovery: restart after 1 s, also on a non-zero exit (failure flag);
- demand start (the installer, Phase 2+, sets automatic).

The configuration is read back from the registry into [`config.txt`](raw/run1/svc/config.txt).

**1. FX-11.** [`../FX-11/procedure/fx11.ps1`](../FX-11/procedure/fx11.ps1) runs with
`-MonitorPid <service PID>`: it measures the running service instead of starting a monitor.
The LAB-003 server and NRPT rule provide the ground truth. The idle window is 600 s.

**2. Isolation**, with FX-06-style identities. Each resolves its own `hosts` name 5 times, all at
once:

| Identity | Session |
|---|---|
| the owner, elevated | 1 |
| the owner, limited | 1 |
| a temporary standard user, by secondary logon | 1 |
| SYSTEM | 0 |
| the SSH lab account | 0 |

FX-06's batch identity is left out. A new standard user lacks "log on as a batch job" (FX-06's
had it through Performance Log Users), and a secondary logon from SSH fails in session 0
(`0xC0000142`). Session 0 still holds two users, and session 1 two.

**3. Dnscache restart.** 20 `AF_UNSPEC` lookups; Dnscache killed as in FX-14; 20 more lookups.

**4. Service crash.** The service process is killed. The SCM's recovery action restarts it, then
20 more lookups.

**5. Stop.** `sc stop`, then three checks:
- the exit code;
- SCM events 7031 and 7034;
- no `hostspd-*` ETW session left.

**Cleanup.** The service, the user, its profile, the tasks and the fixture are removed, and the
state is compared with the state before.

**SIDs stay on the lab.** The sink lines and stimulus records are written with labels:
`SID-OWNER`, `SID-TEST-USER`, `SID-SYSTEM`, `SID-SSH`, and `SID-OTHER` for any other.

**Scoring:**
- FX-11: [`../FX-11/analysis/budget.py`](../FX-11/analysis/budget.py) and
  [`../WIN-01/analysis-signals.py`](../WIN-01/analysis-signals.py), unchanged;
- phases 3 and 4: [`analysis/bursts.py`](analysis/bursts.py);
- isolation: scored in `run.ps1` itself.

## Observations
**FX-11 under the service** ([`raw/run1/fx11/`](raw/run1/fx11/),
[`fx11-budget.txt`](raw/run1/fx11-budget.txt)):

| OD-08 metric | Run 1 | Budget |
|---|---|---|
| False `Confirmed` | **0** in 2,062 negatives, 550 of them same-name/same-IP collisions; the server logged every collision | 0 in ≥ 2,000, ≥ 500 collisions |
| Recall of `Confirmed` | **550 / 550** | ≥ 95 % |
| Detection-to-report latency | p50 64 ms, **P95 65 ms**, max 66 ms | P95 ≤ 500 ms |
| Working set | **7.1 MB** | ≤ 15 MB |
| CPU while idle | 1,688 ms in 600 s = **0.28 %** of one core | < 1 % |
| Handles | 86 | — |

Detector counters through FX-11, isolation and the Dnscache restart (the notes line just before
the service was killed):
- 0 unattributed, 0 ambiguous, 0 lost;
- 1 `not_from_resolver`, in the Dnscache gap;
- 0 session rejections or losses.

**Isolation** ([`isolation.txt`](raw/run1/svc/isolation.txt),
[`identities.txt`](raw/run1/svc/identities.txt)):

| Identity | Expected | Detections | With that identity | Leaks |
|---|---|---|---|---|
| owner, elevated | SID-OWNER, session 1 | 5 | 5 | **0** |
| owner, limited | SID-OWNER, session 1 | 5 | 5 | **0** |
| test user (secondary logon) | SID-TEST-USER, session 1 | 5 | 5 | **0** |
| SYSTEM | SID-SYSTEM, session 0 | 5 | 5 | **0** |
| SSH account | SID-SSH, session 0 | 5 | 5 | **0** |

No sink line carried an unknown SID (`SID-OTHER`: 0).

**Dnscache restart and service crash** ([`bursts.tsv`](raw/run1/bursts.tsv),
[`marks.tsv`](raw/run1/marks.tsv), [`sink.txt.notes`](raw/run1/svc/sink.txt.notes)):

| Phase | Lookups | `Confirmed` |
|---|---|---|
| before the Dnscache kill | 20 | 20 |
| after the Dnscache restart (new PID 1.9 s after the kill) | 20 | **20** |
| after the service was killed and the SCM restarted it (1.5 s) | 20 | **20** |

- The resolver PID went unknown, then to the new Dnscache PID, 1.0 s apart.
- The service counts resolver changes: 3 in the first instance (start, unknown, new PID).
- The restarted instance stopped the dead instance's leftover ETW session, then started its own.

**Stop** ([`stop.txt`](raw/run1/svc/stop.txt)):
- `SERVICE_STOPPED` 0.5 s after `sc stop`, exit code 0;
- one 7031 since install, for the deliberate kill, and none after the stop;
- no 7034;
- no `hostspd-*` ETW session left.

**Restore:** `restore: changed=[] ok=True`. That covers:
- `hosts`;
- NRPT and UDP/53;
- the service;
- the user and its profile;
- the tasks and the shared folder;
- the sessions;
- Dnscache.

## Load soak
The owner asked on 2026-12-07 for no more 24 h test runs. A leak grows with the events processed,
not with wall time, so the soak was run as load instead:
[`procedure/load.ps1`](procedure/load.ps1), scored by [`analysis/load.py`](analysis/load.py).
- The service is installed as in run 1.
- 4 workers resolve 4 `hosts` names with `GetAddrInfoW` (`AF_UNSPEC`), 25,000 times each.
- The service's working set, private bytes, handles and PID are sampled every 10 s.
- Then it is stopped through the SCM.

Results ([`raw/load1/`](raw/load1/), [`load-score.txt`](raw/load1/load-score.txt)):

| | Result |
|---|---|
| Lookups | 100,000 in 408 s (245/s), 0 failed |
| `Confirmed` | **100,000** (one per lookup, 0 missed) |
| Events handled | 901,971 session records, 400,688 to the core; 0 lost, 0 queue full, 0 rejected |
| Working set | 7.3 MB, flat |
| Private bytes | 2.1–2.2 MB, flat (2,164 KB at the start and at the end) |
| Handles | 88, constant |
| Crash | none: one PID for the run, no 7031/7034; stop with exit 0, no session left |

For scale: the FX-11 24 h soak handled 826,020 events in a day; this run handled 901,971 in
under 7 minutes.

## Raw evidence
[`raw/run1/`](raw/run1/), with `SHA256SUMS`. Not kept: the raw sink and the stimulus records,
which hold SIDs. They stayed on the lab.

## Interpretation
- **The product service meets OD-08 under its real identity** (LocalService, unrestricted SID,
  one privilege), with the same figures as the WIN-01 harness (run 2) and the PoC.
- **Attribution and isolation hold through the service**: every detection carried the user and
  session of the process that resolved, across two users in each of sessions 0 and 1.
- **A Dnscache restart costs one rejected event and nothing else**, and the service's own crash
  costs about 1.5 s of coverage, through the SCM recovery action.

## Limitations
- **Not yet covered** (they need the owner at the console): the FX-14 transitions (lock and
  unlock, Modern Standby, hibernation, fast user switching, AC/battery) and the power and
  session controls arriving at the service. These are prepared in
  `procedure/lifecycle-start.ps1` and `lifecycle-stop.ps1`, scored by `analysis/lifecycle.py`,
  as a short attended session, not a 24 h run.
- The load soak replaces the 24 h soak by owner request. The OD-08 text in
  `docs/requirements.md` still says 24 h until the owner amends it.
- One run, one build, one machine.
- The isolation identities lack FX-06's batch logon (see Procedure).
- Built with the gnu host toolchain on the lab (LAB-002).

## Cleanup and rollback
`run.ps1` removes everything it created and compares the state before and after (`ok=True`).

## Verdict
- **OD-08 met** under the service identity (FX-11 part).
- **0 leaks** (isolation).
- **Dnscache restart, crash recovery and stop correct.**
- **Load soak: no growth, no crash, 0 missed in 100,000 lookups.**
- Lifecycle transitions: **not executed yet** (owner at the console).
