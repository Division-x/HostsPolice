# POC-01: End-to-end PoC monitor (tray) on the FX-02/FX-04 signals

- **Status:** Done (merged into dev; see its experiment README)
- **Authorization:** Owner authorization 2026-12-05 (session instruction): finish the PoC using the lab with full admin rights, install whatever is needed, and end with either a working app or a NO-GO.
- **Owner:** Division-x
- **Type:** Feasibility experiment (PoC harness)

## Objective
Show that a passive monitor built on the signals found in FX-02/FX-04 reports hosts resolutions
live, with no false `Confirmed` and no DNS activity of its own.

## Constraints
Code under `poc/`, crate `poc-hostspd-monitor`, never a dependency of `crates/*` (ADR-0011).
Not a product: no installer, service, updater, settings or editor.

## Dependencies
FX-02, FX-04, LAB-002 (toolchain), LAB-003 (ground truth).

## Expected artifacts
`poc/hostspd-monitor/`, `experiments/POC-01/`.

## Acceptance criteria
- [x] Builds on the lab; clippy `-D warnings`, fmt, unit tests pass there.
- [x] Headless run against ground truth: hosts → Confirmed/Inferred, non-hosts → nothing.
- [x] Tray notification observed in the interactive session.
- [x] No DNS-Client event attributable to the monitor.
- [ ] Tray menu exercised (not executed).

## Definition of Done
See `AGENTS.md`.
