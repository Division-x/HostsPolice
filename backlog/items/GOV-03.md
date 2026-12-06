# GOV-03: Lab gate for desktop changes and external PRs (ADR-0009)

- **Status:** Done (merged 2026-12-06)
- **Owner:** Division-x
- **Type:** Governance

## Objective
Owner decision (2026-12-06): everything desktop/GUI is proven in the Windows lab before its PR,
external and fork PRs are validated by any code owner's run on their own Windows machine (the
project lab is the owner's personal machine and is not shared), the rest stays in CI, and one lab
battery runs on every code change.

## Related requirements / ADRs
ADR-0009 (amended and Accepted by the owner, 2026-12-06), ADR-0014

## Acceptance criteria
- [x] ADR-0009 states the CI/lab split, the per-change battery, the pre-PR gate and the
      external-PR procedure (rules 8–12), and that lab machines are per code owner (rule 9).
- [x] PR template and `CONTRIBUTING.md` carry the battery row and the external-PR steps.
- [x] ADR-0009 Accepted by the owner.
- [x] The battery itself is a backlog item (LAB-006).
