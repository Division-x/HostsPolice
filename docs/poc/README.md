# Proof-of-concept rules

The PoC is a **measurement harness, not a product** (llm-01 §R–S). It exists only to answer the
feasibility questions in `backlog/`.

- Writing PoC code needs an authorized backlog item. Existing: [`poc/hostspd-monitor`](../../poc/hostspd-monitor/README.md)
  (POC-01). FX-02 stimuli are PowerShell + P/Invoke in `experiments/FX-02/procedure/`.
- Location: `poc/<name>/`, crate name `poc-<name>`, added to the workspace in that item's PR.
  Product crates must never depend on `poc-*` crates (ADR-0011).
- Every PoC crate starts with: `//! EXPERIMENTAL PoC — not production detection logic.`
- Allowed: dump raw events as JSON lines, generate resolution stimuli, compare against ground
  truth. Not allowed: classification UI, notifications, persistence, services intended to stay
  installed, any "Confirmed" labelling outside an analysis report.
- **Exception (POC-01):** the owner asked on 2026-12-05 for the PoC to end as a working app.
  `poc-hostspd-monitor` therefore has a tray icon, notifications and `Confirmed`/`Inferred`
  labels. This conflicts with the rule above and is recorded as X-20 in
  [`contradictions.md`](../research/contradictions.md); the rule stays in force for other PoCs.
- Native builds run on the lab (LAB-002: rustup 1.99.1, host `x86_64-pc-windows-gnu`).
