# ADR-0014: Supported Windows builds and validation matrix

- **Status:** Accepted (OD-06 decided by the owner, 2026-12-05)
- **Date:** 2026-12-05
- **Decision owner:** project owner
- **Related requirements:** P-03, R-06
- **Related experiments / work items:** FX-10, LAB-001
- **Supersedes:** —
- **Superseded by:** —

## Context
Earlier drafts and the research reports proposed matrices with Windows 10 22H2 and several
Windows 11 feature updates (X-08). The owner rejected them: the product targets the current
Windows 11 release only.

## Decision
- Supported matrix: **Windows 11 26H2, x64** (build 26300.x). Nothing else: no Windows 10 and
  no older Windows 11 feature update.
- Validated build: 26300.9974 (lab, [FX-02](../../experiments/FX-02/README.md),
  [FX-04](../../experiments/FX-04/README.md)). Each new UBR is checked by rerunning
  `experiments/FX-02/procedure/capture.ps1`. Until that check runs, detection results on that
  UBR are `Inferred` at most (ADR-0004).
- Windows Server runners do not count.

## Alternatives
Win10 22H2 plus every serviced Win11 release (earlier draft); llm-01 (4 builds), llm-02 (Win10 plus
three Win11), llm-03 (8 builds). All rejected by the owner.

## Evidence
LAB✓ inventory (`docs/lab/windows-lab.md`); FX-02/FX-04 on 26300.9974.

## Consequences
- GATE-005 is decided on the lab build.
- A user on any other Windows version is unsupported. The installer should refuse to
  install, or warn (post-GO).

## Security implications
Narrower matrix, fewer schema variants to trust. Unvalidated UBRs degrade the classification
and never upgrade it.

## Validation requirements
FX-02 capture on every new 26H2 UBR adopted by the lab.

## Conditions for reconsideration
A new Windows 11 feature update (27H2 or later) or an owner request.
