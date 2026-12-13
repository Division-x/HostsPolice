# ADR-0018: ETW binding: own bindings on `windows-sys`, no `ferrisetw`

- **Status:** Accepted (owner, 2026-12-07)
- **Date:** 2026-12-06
- **Decision owner:** project owner
- **Related requirements:** R-01, R-04, P-04
- **Related experiments / work items:** DEP-01, WIN-01, FX-11, POC-01
- **Supersedes:** —
- **Superseded by:** —

## Context
WIN-01 consumes `Microsoft-Windows-DNS-Client` in real time (ADR-0005) in the Windows FFI crate
(ADR-0011). The PoC used `ferrisetw` 1.2.0 plus `windows-sys` 0.59. ADR-0010 requires a reasoned
choice for every product dependency, and DEP-01 asked for the comparison to be measured.

ADR-0004 condition 6 makes loss part of the evidence model: no `Confirmed` if events were lost
while the request was open. The consumer therefore has to **see** loss. The FX-11 soak's "0
dropped" counted the PoC's own queue; ETW loss had never been measured.

## Decision
- WIN-01 talks to ETW and TDH through **its own bindings on `windows-sys`**.
  - Session lifecycle: `StartTraceW`, `EnableTraceEx2`, `OpenTraceW`, `ProcessTrace`,
    `ControlTraceW`, `CloseTrace`.
  - Decoding: `TdhGetEventInformation` plus the event's own property offsets.
  - All of this lives in the one Windows FFI crate that ADR-0011 allows to use `unsafe`.
- `ferrisetw` is not a product dependency. It stays in `poc/` only.
- **Loss is consumed from both sources**, and either one becomes `Event::Lost` for the core:
  - every `RT_LostEvent` record (provider `6a399ae0-4bc6-4de9-870b-3657f8947e7e`) the callback
    receives;
  - any increase of the session's `EventsLost` or `RealTimeBuffersLost`, from a periodic
    `ControlTraceW` QUERY.
- **Version.**
  - `windows-sys = "=0.59.0"`, the version the PoC and DEP-01 built and ran on the lab.
  - Features are limited to what WIN-01 uses: today `Win32_Foundation`,
    `Win32_System_Diagnostics_Etw` and `Win32_System_Time` (`EVENT_TRACE_LOGFILEW`), plus the
    service-query feature WIN-01 needs to find Dnscache's PID.
  - Each added feature is justified in its PR.
- **Dependabot.**
  - The weekly cargo updates keep running (`.github/dependabot.yml`). A `windows-sys` update
    changes a Windows-facing crate, so it needs the lab battery (ADR-0017 rule 10) and human
    review. It is never merged automatically.
  - A 0.x → 0.y jump is a breaking API change: its own PR, with the DEP-01 loss probe and WIN-01's
    lab tests re-run on it.

## ADR-0010 checklist

| Item | `windows-sys` 0.59.0 (chosen) | `ferrisetw` 1.2.0 (rejected) |
|---|---|---|
| Purpose | Raw Win32 declarations, nothing else | Safe-ish ETW session, parser and TDH schema wrapper |
| Alternatives | "Write it": these are the declarations we would otherwise write by hand | `ferrisetw` + `windows-sys` for what it lacks (below) |
| License | MIT OR Apache-2.0 | MIT OR Apache-2.0 |
| Maintenance (crates.io, 2026-12-06) | Microsoft; latest 0.101.0 on 2026-11-30 | Latest 1.2.0 on 2024-06-27, the only release since 2023-02. Pins `windows` 0.57 |
| Transitive crates (`cargo tree`, msvc target) | 2 (`windows-targets`, `windows_x86_64_msvc`) | 34, including `rand`, `num`/`num-bigint`, `windows` 0.57, and proc macros (`syn`, `quote`, `num-derive`, `windows-implement`) |
| `unsafe` / build scripts | Declarations only; `unsafe` sits at our call sites. Build script in `windows-targets` only (import libraries) | 75 `unsafe` in 5,668 lines, plus `windows` 0.57; `memoffset`/`autocfg` build scripts |
| TDH schema decoding | We write it (`TdhGetEventInformation`, offsets) | Provided (`SchemaLocator`, `Parser`) |
| Extended data (SID, TS_ID, Process Start Key) | We read `EVENT_HEADER_EXTENDED_DATA_ITEM` | Provided (`ExtendedDataItem`) |
| Loss visible to the callback (DEP-01, LAB✓) | **Yes**: every `RT_LostEvent` record reaches `EventRecordCallback` (3–5 per run) | **No** by default: 0 records with about 600,000 events lost. Yes only if the lost-event GUID is enabled as a provider (3–4) |
| Session counters (`EventsLost`, `RealTimeBuffersLost`) | `ControlTraceW` QUERY | Not exposed (crate-private); would need `windows-sys` anyway |

## Alternatives
- **`ferrisetw` + lost-GUID workaround + `windows-sys` for the counters.** Rejected:
  - it works (DEP-01 `ferris-lost`), but costs 34 crates and a second generation of Windows
    bindings;
  - it relies on a dependency without a release since 2024-06;
  - it still needs the raw FFI we would write anyway;
  - loss handling would depend on a workaround its API does not document.
- **`windows` (non-sys) crate:** ADR-0010 reserves it for COM/WinRT, which ETW does not need.
- **TraceLogging/`tracelogging` crates:** these produce events and do not consume them.

## Evidence
- LAB✓ [DEP-01](../../experiments/DEP-01/README.md) (build 26300.9974): loss behaviour per
  binding, 2 repetitions, kernel counters as ground truth. C-36.
- LAB✓ POC-01/FX-11: `ferrisetw` decodes the DNS-Client events correctly on this build. That
  is not in dispute, and TDH decoding has to match it.
- DOC: crates.io metadata and `cargo tree` (above); `ferrisetw` 1.2.0 source (callback
  dispatch by provider GUID, `EVENT_TRACE_CONTROL_QUERY` not public).

## Consequences
- WIN-01 writes and owns roughly the session lifecycle that the DEP-01 probe needed (11
  `unsafe` occurrences), plus TDH decoding and extended data.
  - That is more `unsafe` code of ours, all in one crate, each site with a `// SAFETY:` comment.
  - Decoding takes bounded byte buffers and is fuzzed (ADR-0005).
- Two lab-proven numbers carry over into WIN-01's tests:
  - loss must surface as `Event::Lost`;
  - the 0-loss case must stay 0.
- The PoC keeps `ferrisetw`. It is never a product dependency (ADR-0011).

## Security implications
- A smaller supply chain on the most privileged resident component (ADR-0016): 2 crates
  instead of 34, with no proc macros running at build time.
- Loss becomes visible, so the "no loss" condition of `Confirmed` can be honoured instead of
  being silently assumed.
- The cost is more of our own `unsafe`, under review (CODEOWNERS) and fuzzing.

## Validation requirements
- Owner acceptance.
- WIN-01 shows, in the lab, that its own decoding matches the PoC's on the FX-02 scenarios and
  that a forced loss reaches the core as `Event::Lost`.

## Conditions for reconsideration
- A maintained ETW consumer crate that exposes loss and counters, has few dependencies and is
  reviewed under ADR-0010.
- WIN-01's TDH decoding proving disproportionately risky.
