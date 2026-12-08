# DEP-02: Desktop UI binding (ADR-0010 review)

- **Status:** In review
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
- [x] At least two candidates prototyped on the lab: tray icon with menu, one popup, one small window; working set, idle CPU, binary size and per-monitor DPI measured.
- [x] ADR-0010 review for every new crate (maintenance, `unsafe`, licence, transitive tree, `cargo deny`).
- [x] The ADR names which crate holds `unsafe` and how screen-reader names and keyboard access are provided.
- [ ] The owner sets the agent's resource budget (OD-14) from the measurements. Memory: 128 MB (owner, 2026-12-08). Idle CPU: **pending, owner**.

## Result
[experiments/DEP-02](../../experiments/DEP-02/README.md), [ADR-0019](../../docs/adr/0019-desktop-ui-binding.md) (Proposed), design reference [docs/design/agent-ui](../../docs/design/agent-ui/README.md).
- Run 1, plain Win32 and `winsafe` with standard controls: 16 MB working set, 2.3 MB private, 0 idle CPU. The owner rejected the look and chose a design.
- Run 2, the design drawn twice:
  - Slint 1.19.1 with its software renderer matches the design at 16 MB working set, 6.6 MB private, peak 28 MB and 0 idle CPU (text fields focused only while visible), with per-monitor DPI, UIA names and keyboard access.
  - WebView2 matches it too, but takes 335–420 MB in 8 processes.
- ADR-0019 proposes Slint.
- Waiting for the owner: acceptance of ADR-0019 and OD-14's idle CPU budget.

## Definition of Done
See `AGENTS.md` → Definition of Done.
