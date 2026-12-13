# FX-16: event-level capture of the FX-11 negatives for the replay corpus

| Field | Value |
|---|---|
| Experiment ID | FX-16 run 1 |
| Backlog item | [backlog/items/FX-16.md](../../backlog/items/FX-16.md) |
| Question | Can the FX-11 negatives (including same-name/same-IP collisions) be captured at event level, so the CORE-02 replay corpus reaches its target? |
| Code | procedure at commit `084563a`; no monitor runs |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Ground truth | LAB-003 server + NRPT rule (`dns-log.jsonl`) |
| Date / operator | 2026-12-07 / Division-x (agent) |
| Lab lock | held for the whole run, released after the restore check |

## Procedure
[`procedure/fx16.ps1`](procedure/fx16.ps1):
- starts the LAB-003 server and NRPT rule;
- starts a file ETW session on Microsoft-Windows-DNS-Client (all keywords, as FX-02);
- runs [`../FX-11/procedure/fx11.ps1`](../FX-11/procedure/fx11.ps1) unchanged, with its default
  counts (no monitor: `-MonitorPid` is the script itself, `-IdleSec 1`);
- reads buffer loss from `logman`, stops the session, removes the server and rule, and checks
  `hosts`, NRPT, UDP/53 and the sessions against the state before.

Export: only events whose `QueryName` is a fixture name (`*.hostspd.test`), and only the fields
the corpus reads (`QueryName`, `QueryType`, `QueryOptions`, `Status`, `QueryResults`,
`ClientPID`, `QueryBlob`). The ETL holds every process's names and stays on the lab (its
SHA-256 is in [`etl.sha256`](raw/run1/etl.sha256)).

## Observations
- 26,298 events exported; **0 buffers lost** (618 written).
- [`testing/corpus/build.py`](../../testing/corpus/build.py) checks the server log per stimulus
  and fails on any mismatch. All agreed:

| Kind | n | Ground truth |
|---|---|---|
| negative, collision `NO_HOSTS_FILE` | 400 | server answered within the stimulus |
| negative, collision toggle | 150 | server answered within the stimulus |
| negative, plain | 1,512 | cold: server answered; warm: answered earlier, served from cache |
| positive (AF_UNSPEC, bypass) | 400 | server silent |
| positive, toggle | 150 | server silent |

- Replay through `hostspd-core` (`crates/core/tests/replay.rs`): **0 false `Confirmed` in
  2,062 negatives**, 550 of them collisions; 550/550 positives `Confirmed`.
- Restore: `changed=[] ok=True`.

## Raw evidence
[`raw/run1/`](raw/run1/), with `SHA256SUMS`.

## Limitations
- One run, one build, one machine; identity not exported (as in the other corpus files).
- The `d4` add and removal times are not logged by `fx11.ps1`; the corpus places them 300 ms
  before each toggle stimulus, when the script wrote `hosts`.

## Verdict
The negative set exists at event level: the corpus now holds 2,783 negatives (550 collisions)
and 1,547 positives, and replays with 0 false `Confirmed`.
