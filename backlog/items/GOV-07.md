# GOV-07: merge-stack.sh merges stacks of three or more

- **Status:** In review
- **Owner:** Division-x
- **Type:** Governance

## Objective
`scripts/git/merge-stack.sh 23 24 25` (2026-12-07) merged #23 and #24, then stopped at #25 with
conflicts. After squashing #23 it merged `dev` into #24's branch with `-s ours`, a new commit,
and then required #25's branch to contain that commit. #25 contained #24's tip from before the
merge, which holds the same content, so the script fell back to a real merge of `dev` and
conflicted on the shared indexes. Every stack of three or more hits this.

## Context
Resolved by hand for #25: `dev`'s tree equalled #24's tip, which #25 contained, so `-s ours`
was safe.

## Related requirements / ADRs
ADR-0002 (repository workflow); CONTRIBUTING (stacked PRs, GOV-01, GOV-04)

## Constraints
`-s ours` only when it cannot drop anything: `dev`'s tree equals the previous branch's tree,
and the branch contains the previous branch's content. Never weaken that check.

## Dependencies
—

## Expected artifacts
Fix in `scripts/git/merge-stack.sh`; a regression test that runs offline (local remote, stub
`gh`) and its CI step.

## Acceptance criteria
- [x] A stack of three PRs whose items all touch the same line merges without conflicts
      (`scripts/git/test-merge-stack.sh`, scenario "still"; fails without the fix at #3, as #25
      did).
- [x] Nothing `dev` holds beyond the stack is dropped (scenario "moved": `dev` gains a commit
      after the stack branched, the first PR gets a real merge, and the fix carries it up. The
      first version of the fix dropped it; the test caught that).
- [x] The test runs in CI (Linux job).
