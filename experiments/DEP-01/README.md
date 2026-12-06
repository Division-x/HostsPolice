# DEP-01: Is real-time ETW event loss visible through each binding?

| Field | Value |
|---|---|
| Experiment ID | DEP-01, run 1 (a 10 s pilot before it, same procedure, not committed) |
| Backlog item | [backlog/items/DEP-01.md](../../backlog/items/DEP-01.md) |
| Research question | Can the consumer tell that a real-time session lost events, through `ferrisetw` 1.2.0 and through its own bindings on `windows-sys` 0.59? |
| Hypothesis | Stated before the run, from reading the `ferrisetw` 1.2.0 source: its callback dispatcher hands a record only to the providers whose GUID matches, and it exposes no session statistics. So `RT_LostEvent` records never reach a `ferrisetw` callback unless the lost-event GUID is itself enabled as a provider. Own bindings see every record and can query the kernel's counters |
| Related requirements | R-01, R-04 |
| Related ADRs | ADR-0004 (condition 6, no loss), ADR-0005, ADR-0010, ADR-0011 |
| Related claims | C-36 (new) |
| Git commit | `da1ec26` (clean tree: yes); probe `poc/hostspd-monitor/src/lossprobe.rs`; binary SHA-256 `ED98DB0D…E840D1`, built natively on the lab (rustup 1.99.1, `x86_64-pc-windows-gnu`) |
| Windows | Windows 11 Home 26H2, build 26300.9974, x64 |
| Environment | Lab laptop, SSH lab account (admin token). Before the run there was no `hostspd-*` ETW session (`raw/run1/state-before.json`) |
| Date / operator | 2026-12-06 / Division-x (agent) |
| Lab lock | acquired 22:42, released after the restore check (lab time) |

## Preconditions
Recorded in [`raw/run1/state-before.json`](raw/run1/state-before.json): build, UBR, the
binary's hash, and the `hostspd` sessions present (none).

## Procedure
[`procedure/dep01.ps1`](procedure/dep01.ps1) runs 2 repetitions × 2 consumer speeds × 3 modes.
Each run lasts 20 s.

- **Load.** Four processes run `[Net.Dns]::GetHostAddresses('localhost')` in a loop. This
  produces DNS-Client events and no network traffic.
- **Probe.** `poc-hostspd-monitor --loss-probe <mode> 20 <spin_us>`.
  - The session uses ADR-0005's enable configuration (keyword `0x8000000000000000`, level 4,
    SID and TS_ID). Its buffers are deliberately tiny: 4 KB × 2, real time.
  - The callback spins `spin_us` per DNS-Client event: 0 µs for a fast consumer, 1,000 µs to
    force loss.
- **Modes.**
  - `raw`: `StartTraceW`/`EnableTraceEx2`/`OpenTraceW`/`ProcessTrace` from `windows-sys`, with
    an `EventRecordCallback` that sees every record.
  - `ferris`: `ferrisetw` 1.2.0, DNS-Client provider only.
  - `ferris-lost`: `ferrisetw` with the lost-event GUID `6a399ae0-4bc6-4de9-870b-3657f8947e7e`
    also enabled as a provider.
- **Ground truth.** The kernel's own counters for the session: `ControlTraceW` with
  `EVENT_TRACE_CONTROL_QUERY`, by session name, before stopping. That call is made through
  `windows-sys` in every mode, because `ferrisetw` has no public API for it.

## Expected observations
- Fast consumer: no loss in any mode.
- Slow consumer: the kernel counts lost events in every mode.
  - `raw` receives `RT_LostEvent` records.
  - `ferris` receives none.
  - `ferris-lost` receives them if enabling the lost-event GUID is accepted.

## Actual observations
[`raw/run1/results.jsonl`](raw/run1/results.jsonl):

| Rep | Mode | Spin (µs) | DNS-Client events in callback | `RT_LostEvent` records in callback | Kernel `EventsLost` | Kernel `RealTimeBuffersLost` |
|---|---|---|---|---|---|---|
| 1 | raw | 0 | 630,757 | 0 | 0 | 0 |
| 1 | ferris | 0 | 620,469 | 0 | 0 | 0 |
| 1 | ferris-lost | 0 | 619,216 | 0 | 0 | 0 |
| 1 | raw | 1,000 | 31,570 | **5** | 582,678 | 0 |
| 1 | ferris | 1,000 | 18,338 | **0** | 600,026 | 0 |
| 1 | ferris-lost | 1,000 | 18,281 | **3** | 602,617 | 0 |
| 2 | raw | 0 | 623,858 | 0 | 0 | 0 |
| 2 | ferris | 0 | 615,568 | 0 | 0 | 0 |
| 2 | ferris-lost | 0 | 619,421 | 0 | 0 | 0 |
| 2 | raw | 1,000 | 24,400 | **3** | 624,822 | 0 |
| 2 | ferris | 1,000 | 19,845 | **0** | 593,113 | 0 |
| 2 | ferris-lost | 1,000 | 18,159 | **4** | 610,948 | 0 |

- `ControlTraceW` QUERY succeeded in every run (`query_error` 0).
- Enabling the lost-event GUID as a provider through `ferrisetw` started without error.
- The 10 s pilot gave the same pattern: `raw` 5, `ferris` 0 and `ferris-lost` 4 lost-event
  records, with about 270,000 events lost each.
- The restore check passed: 0 `hostspd-dep01` sessions and 0 load processes left
  ([`raw/run1/restore.txt`](raw/run1/restore.txt)).
- In the same lab session, `cargo test -p hostspd-core --locked` ran natively on this build:
  34 + 2 passed.

## Raw evidence
[`raw/run1/`](raw/run1/) with [`SHA256SUMS`](raw/run1/SHA256SUMS). The files contain counts,
the build and the binary's hash only: no names, SIDs or addresses.

## Interpretation
- **C-36, supported.**
  - Loss happens: about 600,000 events in 20 s with a slow consumer and small buffers.
  - The kernel counts it, and the consumer receives a few `RT_LostEvent` notifications: one per
    loss episode, not one per lost event.
  - With `ferrisetw` 1.2.0 as used by the PoC, the callback receives **no** loss signal at all.
    A product built that way would classify through a loss with condition 6 of ADR-0004 silently
    unmet.
- **The `ferrisetw` workaround works**, as `ferris-lost` shows. But the counters, the other loss
  source, are not exposed by `ferrisetw`, so even with it the product needs direct `windows-sys`
  calls (`ControlTraceW`).
- **The FX-11 soak's "0 dropped in 826,020"** counted the PoC's own queue, not ETW loss. ETW
  loss was not measured before this experiment.
- **Event counts with the slow consumer** (`raw` 24–32 k against `ferris` 18–20 k) are not a
  throughput comparison. The `raw` run counts events delivered while the session is stopped and
  closed, and `ferris` does not. With a fast consumer the counts match within 2 %.

## Limitations
- One build, one machine, one load shape (`localhost` lookups from 4 processes). The buffers are
  deliberately much smaller than the product's will be.
- Not measured:
  - when an `RT_LostEvent` is delivered relative to the events around the loss. CORE-01 marks
    every request open at the time of `Event::Lost` as degraded; WIN-01 must check that
    ordering;
  - whether `RealTimeBuffersLost` moves under other loss shapes. It stayed 0 here: the loss
    showed in `EventsLost`.
- The binary was built with the `gnu` host toolchain on the lab, as the PoC always is. The
  product's msvc build is not covered.

## Cleanup and rollback
- The procedure stops its session and load processes in `finally` and checks for both
  (`restore.txt`: ok).
- No `hosts`, DNS or system setting was changed.
- The lock was released after the check. The build tree remains under the lab's
  `Workspace\hostspd\DEP-01\`, like the earlier experiments' trees.

## Verdict
- **C-36 supported** (build 26300.9974): real-time loss is observable through `RT_LostEvent`
  and the session counters.
- `ferrisetw` 1.2.0 hides it unless the lost-event GUID is enabled as a provider, and it does
  not expose the counters at all.
