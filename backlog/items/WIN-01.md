# WIN-01: Windows ETW crate: session, decoding, identity

- **Status:** Ready (DEP-01 done: ADR-0018; ADR-DET done)
- **Owner:** —
- **Type:** Product (Phase 1)

## Objective
The only crate with `unsafe`: real-time session RAII, enable with SID/TS_ID (and Process Start Key per FX-13), TDH decoding, bounded hand-off to the core with loss counters, build/schema check against the validated list (ADR-0014).

## Context
PoC `win.rs` is the reference.

## Related requirements / ADRs
R-01..R-05 / ADR-0005, ADR-0006, ADR-0011, ADR-0014

## Constraints
Every `unsafe` block with `// SAFETY:`. A full queue drops with a counter and never blocks the ETW callback. Unknown build or schema degrades to Inferred at most.

## Dependencies
DEP-01, ADR-DET

## Expected artifacts
`crates/<windows>`.

## Acceptance criteria
- [ ] Lab: FX-11 protocol through this crate meets OD-08.
- [ ] Loss and unknown-build paths covered by tests.
- [ ] Provenance (ADR-0016 rule 5, FX-15): 3016/3018–3020 are accepted only when the header PID is
      the Dnscache service process from the SCM, re-resolved when Dnscache restarts
      (FX-14: new PID within 1 s; the session itself needs no re-enable). While it is
      unknown, every such event is rejected. The extended SID must be `S-1-5-20`. Rejections are
      counted.
- [ ] Negative tests: unit tests with events from another PID, or with another SID, are rejected;
      the FX-15 lab procedure through this crate gives 0 `Confirmed` from forged events.
