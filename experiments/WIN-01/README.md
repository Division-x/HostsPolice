# WIN-01: FX-11 and FX-15 through `hostspd-win`

| Field | Value |
|---|---|
| Experiment ID | WIN-01: run 1, positives probe, run 2, Dnscache restart |
| Backlog item | [backlog/items/WIN-01.md](../../backlog/items/WIN-01.md) |
| Question | Does the product ETW crate, feeding the product core, meet the OD-08 budget under the FX-11 protocol, and does it reject the FX-15 forged events? |
| Hypothesis | Stated before run 1: the PoC's results (FX-11 run 2, FX-15 run 5) hold through `hostspd-win` + `hostspd-core`. The decoding is new (TDH walk) and the SID check is new; neither should change a class |
| Related requirements | R-01, R-03, R-04; OD-08 (`docs/requirements.md` §5) |
| Related ADRs | ADR-0004, ADR-0005, ADR-0006, ADR-0014, ADR-0016 rule 5, ADR-0018 |
| Related claims | C-33, C-37 (new) |
| Code | Monitor: `crates/win/examples/console.rs`, a harness printing the PoC's line format. Forger and dump: `poc/hostspd-monitor` (FX-15). Run 1: `f2c159d`, harness `E7580A6B…`. Positives probe and run 2: `f2f6729`, harness `852E9055…`, PoC `3940D5C0…`. Restart: `restart.ps1`'s commit, harness `A6A62B25…`. Other later commits add tests, a read-only accessor and comments only |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Ground truth | LAB-003 server + NRPT rule (FX-11), the synthetic `QueryBlob` of forged events (FX-15) |
| Date / operator | 2026-12-07 / Division-x (agent) |
| Lab lock | held for each run, released after the restore check |

## Procedure
[`procedure/run.ps1`](procedure/run.ps1) records the state, then:
1. starts the ground-truth server and NRPT rule;
2. runs [FX-11](../FX-11/procedure/fx11.ps1) with `-Exe <harness> -Session hostspd-detector`;
3. removes the server and the rule;
4. runs [FX-15](../FX-15/procedure/fx15.ps1) with `-Monitor <harness>`;
5. compares the state after with the state before.

The two procedures gained optional parameters for this (`-Exe`, `-Session`, `-ExtraArgs`,
`-Monitor`). Their defaults reproduce the earlier PoC runs.

The **positives probe** is FX-11 with only its positives phase (`-NoHosts 0 -Toggle 0
-PlainReps 0 -IdleSec 5`) and the harness's `--trace`. The trace stayed on the lab; it holds
every process's names.

**Dnscache restart** ([`procedure/restart.ps1`](procedure/restart.ps1)):
1. `hosts` fixture `h4`;
2. 30 `AF_UNSPEC` lookups;
3. Dnscache killed as in FX-14 (it runs alone in its svchost; the SCM restarts it);
4. 30 more lookups.

The harness ran with `--trace`. Only the test name, the resolver changes and loss were kept.

Scoring:
- [`../FX-11/analysis/budget.py`](../FX-11/analysis/budget.py), unchanged;
- [`analysis-signals.py`](analysis-signals.py), which matches S1 lines to `gai-unspec` stimuli
  and S2 lines to `dq-bypass` ones (see run 1).

## Observations

**Run 1** ([`raw/run1/`](raw/run1/)):

| FX-11 | n | `Confirmed` |
|---|---|---|
| Negatives (550 collisions) | 2,062 | **0** |
| Positives, as `budget.py` credits them | 550 | 420 (76.4 %) |
| Positives, matched by signal (`analysis-signals.py`) | 400 `gai-unspec` + `dq-bypass` | **400** |

- Detection-to-report latency: p50 128 ms, p95 131 ms.
- Idle: 1,469 ms of CPU in 600 s, 8.2 MB working set, 117 handles.
- FX-15: 400 forged events rejected by the SID check, 40 genuine lookups `Confirmed`.

**Positives probe, before the fix** (`40e428d`; numbers only, the raw files were not kept):
- `budget.py` credited 254 of 400 positives.
- Every one of the 400 had its own S1 or S2 line, at p50 128 ms.
- No event was discarded, ambiguous or lost (harness counters).

**The cause.** The stimuli are about 128 ms apart, the same as the latency. Each `gai-unspec`
detection therefore printed just after the next stimulus on the same name (a `dq-bypass`) had
started, and `budget.py` credited it there. The latency was twice the PoC's (64 ms) because the
session used per-CPU buffers.

`ferrisetw`, and therefore every earlier lab measurement, adds
`EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING`: one buffer set, delivered in logging order at each
flush. Fixed in `f2f6729`. A lab test now reads the session's mode back
(`session_uses_one_buffer_set_and_a_millisecond_flush`), and the decoding test checks that each
3018 arrives after its 3006.

**Positives probe, after the fix** ([`raw/positives-fixed/`](raw/positives-fixed/)):
- `budget.py` credited 398 of 400.
- By signal: 400/400, p50 64 ms.

**Run 2** ([`raw/run2/`](raw/run2/), [`fx11-budget.txt`](raw/run2/fx11-budget.txt)):

| OD-08 metric | Run 2 | Budget |
|---|---|---|
| False `Confirmed` | **0** in 2,062 negatives, 550 of them same-name/same-IP collisions; the server logged every collision | 0 in ≥ 2,000, ≥ 500 collisions |
| Recall of `Confirmed` | **550 / 550** (100 %) | ≥ 95 % |
| Detection-to-report latency | p50 64 ms, **P95 65 ms**, max 82 ms | P95 ≤ 500 ms |
| Working set | **7.1 MB** | ≤ 15 MB |
| CPU while idle | 1,781 ms in 600 s = **0.30 %** of one core | < 1 % |
| Handles | 111 | — |
| Resolutions failed because of the monitor | none of the stimuli failed for the monitor (it never sits in the path) | 0 |

Harness counters for the whole FX-11 run (last line of `fx11/monitor.err`):
- 32,769 records and 8,928 events handed to the core;
- 0 in every rejection, degradation and loss counter;
- the core discarded nothing.

| FX-15, run 2 | Result |
|---|---|
| Forged 3018 written (standard user + admin) | 400 (200 + 200), all delivered to the session |
| Rejected by the SID check (`not_network_service`) | **400** |
| Reached the core | 0 (its `not_from_resolver` stayed 0: the SID check came first) |
| Forged events shown as detections | **0** |
| Genuine victim lookups `Confirmed` (S1) | 40 / 40 |

Restore, both runs:
- `hosts` back at the baseline hash;
- no NRPT rule and no UDP/53 listener left;
- the FX-15 user, profile and task removed;
- no `hostspd-*` session left;
- `restore: changed=[] ok=True`.

**Dnscache restart** ([`raw/restart/`](raw/restart/)):

| | Before the restart | After the restart |
|---|---|---|
| Lookups (all succeeded) | 30 | 30 |
| `Confirmed` (S1) | 30 | **30** |
| 3018 header PID | old Dnscache PID (60 events) | new Dnscache PID (60 events) |

- The SCM had Dnscache running again under a new PID 1.56 s after the kill.
- The harness's resolver PID went unknown, then to the new PID, about 0.8 s apart (`trace-test.tsv`).
- One event in that gap was rejected (`not_from_resolver: 1`).
- No loss, no unattributed or ambiguous lookup.
- `hosts` restored, Dnscache running, no session left.

During run 1 the operator sent one `Resolve-DnsName d4.hostspd.test -DnsOnly` to check the
server, before any `d4` stimulus. It is in that run's `dns-log.jsonl`. It does not touch the
toggle negatives, which run much later.

## Raw evidence
- [`raw/run1/`](raw/run1/), [`raw/run2/`](raw/run2/), [`raw/positives-fixed/`](raw/positives-fixed/),
  each with `SHA256SUMS`.
- What was kept:
  - monitor lines for the test names only (all lines were test names);
  - the counters;
  - stimuli, the server log, idle figures and restore checks;
  - from FX-15's `identity.txt`, the victim and Dnscache PIDs only. The SIDs were dropped.
- Not kept: the FX-15 dump and the harness traces, which hold SIDs or every process's names.

## Interpretation
- **WIN-01 meets the OD-08 budget** under the FX-11 protocol on this build (run 2), as the PoC
  did. The decoding is our own TDH walk over the event's schema, with no `ferrisetw`.
- The binding the core relies on holds with this crate's session: zero unattributed or ambiguous
  lookups across the whole run.
- **ADR-0016 rule 5 holds through the product code, twice over.** The SID check rejected every
  forgery (FX-15's forgers ran as a standard user and as an admin, never as NetworkService). The
  PID check in the core (FX-15 run 5) stays as the second layer, covered by unit tests here.
- **The buffering mode is part of the validated configuration**, not a tuning detail. Without it
  the latency doubles, and the 3006-before-3018 order the binding assumes is no longer
  guaranteed.
  - Loss under a flood is the trade-off: one buffer set fills sooner.
  - It is never silent: it degrades through `Event::Lost`.
- `budget.py`'s crediting by name assumes a latency below the stimulus gap (about 128 ms). The
  run-1 shortfall came from that assumption; matching by signal shows it.

## Limitations
- One build, one machine. No 24 h soak through this crate: the soak belongs to the service
  (SVC-01, LAB-004, Phase 1 exit).
- One Dnscache restart, by a kill. The detector service's own restart is SVC-01's.
- The harness prints every attributed detection. Per-user routing is SVC-01's, so cross-user
  isolation is shown here only for FX-15's forged events.
- Built with the gnu host toolchain on the lab (LAB-002); the msvc build is not covered.

## Cleanup and rollback
`run.ps1` and the two procedures restore `hosts`, NRPT, the server, the FX-15 user, profile and
task, and every `hostspd-*` session. They compare the state before and after; the result was
`ok=True` in both runs. The diagnosis, probe and restart runs restored `hosts` byte-exact and left no
session.

## Verdict
- **OD-08 met** (build 26300.9974, run 2) through `hostspd-win` + `hostspd-core`.
- **0 `Confirmed` from forged events** (FX-15 through the crate).
- **Provenance follows a Dnscache restart**: 30/30 `Confirmed` after it, under the new PID.
- Soak: not executed (SVC-01, LAB-004).
