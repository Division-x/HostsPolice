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
- [ ] The owner sets the agent's resource budget (OD-14) from the measurements. Memory: 128 MB at most (owner, 2026-12-08). Idle CPU: **pending, owner**.

## Result
[experiments/DEP-02](../../experiments/DEP-02/README.md), [ADR-0019](../../docs/adr/0019-desktop-ui-binding.md) (Proposed).
- Two candidates on the lab:
  - A: plain Win32 on `windows-sys` 0.59.0;
  - B: `winsafe` 0.0.29.
- Idle cost is the same for both: 0 ms CPU in 300 s, about 16 MB working set and 2.3 MB private.
- Binary size: A 1.25 MB, B 2.41 MB.
- A follows per-monitor DPI changes. B is bitmap-scaled. An existing popup in A got no `WM_DPICHANGED`, so the popup is created when it is shown.
- Both have UIA names from the control text; Tab and Enter work in both.
- ADR-0019 proposes A, with the `unsafe` in `hostspd-win::ui` behind a `ui` feature.
- Waiting for the owner: acceptance of ADR-0019 and OD-14's idle CPU budget. Memory is set at 128 MB.

## Definition of Done
See `AGENTS.md` → Definition of Done.
