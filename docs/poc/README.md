# Proof-of-concept rules

The PoC is a **measurement harness, not a product** (llm-01 §R–S). It exists only to answer the
feasibility questions in `backlog/`.

- No PoC code exists yet. Writing any needs an authorized backlog item (e.g. a stimulus program
  for FX-02, an ETW dump tool for FX-02/FX-05/FX-06).
- Location: `poc/<name>/`, crate name `poc-<name>`, added to the workspace in that item's PR.
  Product crates must never depend on `poc-*` crates (ADR-0011).
- Every PoC crate starts with: `//! EXPERIMENTAL PoC — not production detection logic.`
- Allowed: dump raw events as JSON lines, generate resolution stimuli, compare against ground
  truth. Not allowed: classification UI, notifications, persistence, services intended to stay
  installed, any "Confirmed" labelling outside an analysis report.
- Until LAB-002, native code can only be built on the Linux host if cross-compilation is set up
  (it is not). PowerShell and built-in tools (`logman`, `wevtutil`, `tracerpt`, `Resolve-DnsName`)
  cover FX-01 and the first FX-02 runs.
