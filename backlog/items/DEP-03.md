# DEP-03: Slint upgrade that makes radio buttons and switches keyboard-focusable

- **Status:** Blocked (upstream: no Slint release with slint-ui/slint#15348 yet)
- **Owner:** —
- **Type:** Dependency upgrade (Phase 2); found by A11Y-01

## Objective
Move the agent from Slint 1.19.1 to the first release that contains upstream commit
`8b6ed5918d` (*a11y: Make Switch and RadioButton keyboard-focusable*, slint-ui/slint#15348), so
that UI Automation reports the settings window's radio options and switches as
`IsKeyboardFocusable = True`.

## Context
A11Y-01 heard every control of the agent's windows with Narrator; the only gap left is that flag,
which Slint 1.19.1 sets only for some roles ([experiments/A11Y-01](../../experiments/A11Y-01/README.md)).
The owner accepted the gap until this upgrade (2026-12-10). On 2026-12-10 the latest release was
1.19.1.

## Related requirements / ADRs
P-05, F-30 / ADR-0010, ADR-0019

## Constraints
ADR-0019 pins Slint exactly (`=1.19.1`); a new version gets the ADR-0010 review (licence still
GPL-3.0 option, software renderer, AccessKit, transitive tree, `cargo deny`) and, if it changes
anything ADR-0019 records, a superseding ADR. Windows-facing: the lab battery runs before the PR.

## Dependencies
A Slint release containing slint-ui/slint#15348.

## Acceptance criteria
- [ ] Slint upgraded in `crates/agent` with the ADR-0010 review recorded.
- [ ] On the lab, the radio options and switches report `IsKeyboardFocusable = True`
      (`experiments/A11Y-01/procedure` `agt.ps1 flags` with the settings window open), and the
      battery passes.

## Definition of Done
See `AGENTS.md` → Definition of Done.
