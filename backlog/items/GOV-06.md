# GOV-06: Scope the lab battery to Windows-facing changes

- **Status:** Done (ADR-0017 accepted by the owner, 2026-12-07)
- **Owner:** Division-x
- **Type:** Governance

## Objective
End the contradiction in ADR-0009. Rule 4 says Windows Server runners prove pure-logic tests,
but rule 10 requires the lab battery for every code change. That held #20 and #21 (std-only
`hostspd-core`) as drafts, although no lab run could test anything more than CI already did.

## Context
2026-12-06, owner: "if there is something to test in the lab, the task is not done without it;
if there is nothing, it is not an exception either". The battery (LAB-006) does not exist yet,
so the literal rule blocks every code PR.

## Related requirements / ADRs
ADR-0009, ADR-0011

## Constraints
Accepted ADR text is not edited: a new ADR supersedes ADR-0009. The criterion must be mechanical
(a script), not a judgement call in each PR. Windows-facing changes keep the full gate.

## Dependencies
—

## Expected artifacts
ADR-0017; `scripts/check_platform_independent.py` and its CI step; AGENTS.md, CONTRIBUTING.md,
PR template and agent map updated.

## Acceptance criteria
- [x] ADR-0017 accepted by the owner (2026-12-07); ADR-0009 superseded.
- [x] CI fails if a crate declared platform-independent gains Windows-specific code, a
      dependency outside the list, a build script or `unsafe`. Checked by hand: `cfg(windows)`,
      `unsafe` and a `windows-sys` dependency in `crates/core` are each reported.
- [x] `--battery <base>` prints whether a branch needs the battery, from its diff alone. It says
      "not required" for #20 and #21, and "required" for a `poc/` change and for a new
      `Cargo.lock` package.
