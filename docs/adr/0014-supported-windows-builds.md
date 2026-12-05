# ADR-0014: Supported Windows builds and validation matrix

- **Status:** Proposed (needs OD-06)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** P-03, R-06
- **Related experiments / work items:** FX-10, LAB-001
- **Supersedes:** —
- **Superseded by:** —

## Context
The owner requires Windows 10 22H2 and Windows 11 x64. The reports propose different matrices
(X-08). The only lab machine is Windows 11 Home 26H2, build 26300.9974 (LAB✓).

## Decision (proposed)
- Minimum matrix: Windows 10 22H2 (19045.x) and every Windows 11 feature update in Microsoft
  servicing at the time of FEAS-001, x64, each recorded with its full build.UBR and edition.
- Detection results are valid only for builds in a validated list; any other build degrades to
  `Inferred` at most (ADR-0004).
- Windows Server runners do not count.

## Alternatives
llm-01 (4 builds), llm-02 (Win10 + three Win11), llm-03 (8 builds incl. 26H1/26H2).

## Evidence
LAB✓ inventory (`docs/lab/windows-lab.md`).

## Consequences
**GATE-005 cannot pass with the current lab**: at least a Windows 10 22H2 machine is needed.

## Security implications
—

## Validation requirements
Owner decides OD-06; machines for each build are provisioned.

## Conditions for reconsideration
Microsoft servicing changes.
