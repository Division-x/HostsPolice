# DEP-02: Desktop UI binding (ADR-0010 review)

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Decision (Phase 2)

## Objective
Choose how the agent draws the tray icon, popup, history and settings window, and record it in a new ADR with the ADR-0010 dependency review.

## Context
P-04 asks for an extremely lightweight product; the detector service runs in 7.6 MB. Candidates: Win32 directly on `windows-sys` (already a dependency, ADR-0018) inside an FFI crate allowed to opt out of `unsafe`; or a Rust GUI crate. A GUI framework needs an ADR (`AGENTS.md`).

## Related requirements / ADRs
P-04, P-05, F-11, F-12, F-30 / ADR-0010, ADR-0011, ADR-0018

## Constraints
No new dependency without the ADR-0010 review. Prototypes stay under `poc/` in `poc-*` crates.

## Dependencies
—

## Expected artifacts
An ADR (next free number), Proposed then Accepted by the owner; prototype measurements under `experiments/DEP-02/`.

## Acceptance criteria
- [ ] At least two candidates prototyped on the lab: tray icon with menu, one popup, one small window; working set, idle CPU, binary size and per-monitor DPI measured.
- [ ] ADR-0010 review for every new crate (maintenance, `unsafe`, licence, transitive tree, `cargo deny`).
- [ ] The ADR names which crate holds `unsafe` and how screen-reader names and keyboard access are provided.
- [ ] The owner sets the agent's resource budget (OD-14) from the measurements.

## Definition of Done
See `AGENTS.md` → Definition of Done.
