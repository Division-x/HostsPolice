# FX-08: Passivity and non-interference under load

| Field | Value |
|---|---|
| Experiment ID | FX-08 (run 4 is the reference run; runs 1–3 below) |
| Backlog item | [backlog/items/FX-08.md](../../backlog/items/FX-08.md) |
| Question | Does the monitor change resolution latency, throughput or success? What does it lose under load, and what happens to resolution if it dies? |
| Code | `poc/hostspd-monitor` from this branch (classifier keyed by `QueryBlob`, 50 ms flush, attribution from 3006); the reference run predates only the `identity from 3006` counter |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64, 8 logical CPUs, on AC power (checked right after the run, not logged during it) |
| Ground truth | LAB-003 server + NRPT rule (`d4.hostspd.test` = DNS name); hosts name `load-h.hostspd.test` |
| Date / operator | 2026-12-05 / Division-x (agent) |

## Procedure
[`procedure/fx08.ps1`](procedure/fx08.ps1) calls `GetAddrInfoW` (AF_UNSPEC) through P/Invoke
from one PowerShell process, both names warm in the cache:
1. **Latency:** 3 blocks. Each block measures 2,000 calls per name with the monitor off, then
   on. p50/p95/p99 come from `Stopwatch`.
2. **Saturating burst:** 8 threads for 15 s, alternating hosts/DNS names, monitor on. Records
   monitor CPU and memory, ETW `EventsLost` (`Win32_PerfRawData_Counters_EventTracingforWindowsSession`)
   and the lines the monitor reported.
3. **Paced load:** 1 thread at 100/s and at 1,000/s for 20 s, monitor on.
4. **Burst without monitor**, then the same burst with the monitor **killed** (`Stop-Process
   -Force`) half way.

## Observations (run 4, [`raw/run4/results.jsonl`](raw/run4/results.jsonl))
**Latency per call** (warm cache, µs):

| | p50, monitor off | p50, monitor on | p95, monitor off | p95, monitor on |
|---|---|---|---|---|
| hosts name, block 1/2/3 | 139 / 152 / 152 | 175 / 175 / 174 | 155 / 222 / 339 | 205 / 202 / 203 |
| DNS name, block 1/2/3 | 144 / 155 / 153 | 168 / 168 / 169 | 163 / 335 / 312 | 319 / 285 / 244 |

The monitor adds about **15–35 µs** to the p50 of a cached resolution (≈ +10–25 %). p95/p99
noise from the machine is larger than the difference.

**Load:**

| Test | Resolutions | Errors | Monitor | Reported / lost |
|---|---|---|---|---|
| paced 100/s, 20 s | 1,000 hosts + 1,000 DNS | 0 | — | **1,000 / 1,000 reported**, ETW lost 0, queue drops 0 |
| paced 1,000/s, 20 s | 9,997 + 9,997 | 0 | — | **9,997 / 9,997 reported**, ETW lost 0, queue drops 0 |
| burst, 8 threads, monitor on | 196,461 + 196,457 (≈ 26,000/s) | 0 | CPU 14.2 s in 15 s (≈ 1 core), working set 12.6 MB, private 5.8 MB | 109,982 lines; ETW `EventsLost` 1,069,527; UI-queue drops 33,033; worker-queue drops 0 |
| burst, no monitor | 261,304 + 261,301 | 0 | — | — |
| burst, monitor killed half way | 219,577 + 219,570 | **0** | — | — |

- **Resolution never failed:** 0 errors in about 1.4 million resolutions, including the burst in
  which the monitor was killed.
- At saturation, throughput dropped by about **25 %** with the monitor on (392,918 vs 522,605
  resolutions in 15 s): ETW event writing in the resolver plus one core of monitor CPU on an
  8-CPU machine.
- Under saturation the monitor **loses events and says so**: ETW drops them before delivery
  (`EventsLost`), and the console UI queue drops lines (`ui_full`). Neither blocks the resolver.
  Losing events can only cost a detection; a lost companion turns a `Confirmed` into an
  `Inferred` (seen in the burst), never the reverse.

## Earlier runs (kept on the lab)
- **run 1:** the classifier scanned the whole pending list for every event (linear).
  `queue_full=614,892` drops out of 799,451 events. Rewritten to a `QueryBlob`-keyed map with
  an expiry queue (regression test `many_interleaved_requests_stay_separate`), plus a
  per-PID image-name cache.
- **run 2:** `queue_full=0`; 56 % of hosts resolutions reported. Unexplained at the time.
- **run 3:** counters added for ETW `EventsLost` and UI-queue drops. They explain the gap from
  run 2: 644,275 events lost by ETW and 90,149 UI drops.

## Verdict (build 26300.9974)
- C-26 **supported with a measured cost**: no failed resolution, no blocking. The cost is
  +15–35 µs per cached resolution and −25 % throughput at synthetic saturation.
- R-07: killing the monitor during resolution has no effect on connectivity.
- Recall: 100 % at 1,000 resolutions/s. Above that, losses are counted and the class degrades,
  never upgrades.
- Not measured: battery or idle-power impact, and long runs (hours).
