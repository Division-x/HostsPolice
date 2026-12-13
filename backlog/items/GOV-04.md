# GOV-04: One stack per author; merge-stack preflight

- **Status:** Done (merged 2026-12-06)
- **Owner:** Division-x agent
- **Type:** Governance

## Objective
Stop open PRs from reaching the owner with merge conflicts.

## Context
2026-12-06: #12 (ADR-DET) and #13 (ADR-0016 acceptance) were both branched from `dev`, side by
side. Both edited the same rows of `docs/adr/README.md`, `docs/architecture.md` and
`backlog/README.md`. Once #12 was squashed, #13 conflicted and could not be merged.
`merge-stack.sh` only handled one linear stack. Worse, for a PR outside the stack it merged
`dev` with `-s ours`, which would have silently undone the PR just merged.

## Related requirements / ADRs
ADR-0002 (repository governance), GOV-01 (stacked PRs)

## Constraints
No change to repository settings or rulesets (owner only). No rebase or force-push of open PRs.

## Dependencies
—

## Expected artifacts
`scripts/git/merge-stack.sh`, `CONTRIBUTING.md`, `AGENTS.md`, PR template.

## Acceptance criteria
- [x] `merge-stack.sh --check <PRs>` refuses, before merging anything, when:
  - the PRs are not one chain;
  - a branch lacks the tip of the one below it;
  - the bottom PR conflicts with `dev`.
  It changes nothing. Tested on the real PRs:
  - `13 15` passes;
  - `15` and `15 13` are refused as not one stack;
  - a merged PR is refused;
  - the pre-fix #13 is detected as conflicting.
- [x] `-s ours` is used only when the branch contains the PR just merged. Otherwise `dev` is
      merged for real, and the script aborts on a conflict.
- [x] The script runs from a copy, so checking out a branch that changes it cannot corrupt the
      running script.
- [x] Rule documented: one stack per author; `--check` before handing PRs over (CONTRIBUTING
      step 5–6, AGENTS.md, PR template).
