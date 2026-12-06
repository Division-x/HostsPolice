# FX-13: Requester binding under PID reuse; Process Start Key

| Field | Value |
|---|---|
| Experiment ID | FX-13: run 1 (no start key: wrong extended-data type constant), runs 2–3 (with start key) |
| Backlog item | [backlog/items/FX-13.md](../../backlog/items/FX-13.md) |
| Question | Can PID reuse bind a 3018 to the wrong requester? Does the Process Start Key (extended data) close that gap? |
| Code | `poc/hostspd-monitor --dump` (new, FX-13 only). Run 1 build `4895ED64…F39D47`, runs 2–3 build `E92E101B…62EE13` |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Date / operator | 2026-12-06 / Division-x (agent) |

## Procedure
[`procedure/fx13.ps1`](procedure/fx13.ps1).
- Two identities run tight loops of short-lived `ping -n 1` processes for 180 s: the elevated SSH
  user, and SYSTEM through a scheduled task.
- Each process resolves a `hosts` name that encodes who resolved it: `a-<n>` for the SSH user,
  `s-<n>` for SYSTEM. **Ground truth is the name prefix.**
- One loop per identity in run 1, two in runs 2–3.
- `--dump` records every 3006 and 3016–3020 with extended SID, session and (runs 2–3) Process
  Start Key, without dropping events.

[`analysis/binding.py`](analysis/binding.py) replays two binding strategies in delivery order:
- `pid`: the 3006 last seen with that PID;
- `pid_name_type`: the 3006 last seen with that PID, query name and type.

The SYSTEM task runs a script from the output directory. Runs 1–3 inherited an ACL where Users
had read and execute only (verified on the lab after the runs). The procedure now sets an
Administrators-and-SYSTEM-only ACL itself.

It also measures reuse and timing. Run 1 enabled the Process Start Key but read extended-data
type 15 instead of 13 (`EVENT_HEADER_EXT_TYPE_PROCESS_START_KEY`), so it has no keys; its
binding results are still valid.

## Raw evidence
[`raw/run1/`](raw/run1/), [`raw/run2/`](raw/run2/), [`raw/run3/`](raw/run3/):
`dump-fx13.tsv.gz` and `restore.txt`, with `SHA256SUMS`.
- Only the test names are kept.
- SIDs are replaced by labels: `SID-SSH-USER`, `SID-SYSTEM`, and `SID-OTHER` for events the
  Dnscache service writes.

Results per run: [`analysis/run1.json`](analysis/run1.json), [`run2.json`](analysis/run2.json),
[`run3.json`](analysis/run3.json). The unsanitized captures give identical results; they are
kept off the repository.

## Results (build 26300.9974)

| | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| 3006 / 3018 events (test names) | 1,444 / 1,444 | 2,888 / 2,888 | 2,888 / 2,888 |
| PIDs used by processes of **both** identities | 59 | 214 | 211 |
| PIDs seen with two different start keys | — | 370 | 381 |
| Wrong identity, `pid` strategy | **0** | **0** | **0** |
| Wrong identity, `pid_name_type` strategy | **0** | **0** | **0** |
| 3018 delivered before its 3006 | 0 | 0 | 0 |
| 3006 → 3018 latency p50 / p99 / max | 0.8 / 3.6 / 4.7 ms | 1.0 / 4.1 / 5.2 ms | 1.0 / 4.2 / 5.4 ms |
| Shortest gap before a PID is reused by the other identity | 40.5 s | 21.5 s | 21.0 s |

- **The Process Start Key is delivered on 3006**, one distinct key per requesting process:
  1,444 keys for 2,888 events, because each `ping` resolves A and AAAA.
- On 3018 the key is the **Dnscache service's**: a single value per run. 3018 carries no key of
  the requester, so it cannot be bound by key alone. The binding stays `ClientPID` → the 3006 of
  that PID.
- PID reuse is common under process churn, across identities too. The shortest observed reuse
  gap (≥ 21 s) is more than 3,900 times the longest 3006 → 3018 latency (≤ 5.4 ms).
- Delivery kept 3006 before its 3018 in every case: 0 inversions in 7,220 pairs.

## Interpretation
- C-04's open part is answered: the Process Start Key exists on the requester's 3006 and
  identifies the process instance; it is not on the requester side of 3018.
- PID-only binding was never wrong here, and the margin is large. The product rule for
  ADR-0006 / ADR-DET (defence in depth, each part cheap):
  1. Bind a 3016/3018–3020 to the 3006 with the same PID, query name and type, not the PID
     alone.
  2. Key the binding table by `(PID, Process Start Key)`. A 3006 with a new key for a known PID
     replaces the old process's entries.
  3. Expire a binding after a short bound (proposal: 1 s, about 200 times the observed maximum
     latency). A 3018 with no live binding is discarded (unattributed), never guessed.
- These rules close the theoretical window without any per-process lookup, which is also what
  ADR-0016 requires of the service.

## Limits
- One build, 180 s per run, about 8 to 16 processes per second.
- Two identities; other users and sessions were covered by FX-06.
- Delivery order was always kept here. Under ETW buffer pressure it is not guaranteed; the
  expiry rule and discard-if-unbound cover that case.
