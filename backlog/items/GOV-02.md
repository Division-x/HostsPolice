# GOV-02: No third-party project names in the public repository

- **Status:** Done (2026-12-06)
- **Owner:** Division-x
- **Depends on:** —

## Scope
Remove every mention of the external project used as a governance reference during research
(owner decision, 2026-12-05) from the working tree and from history. Decisions stand on their
own arguments. Originals are kept only in the git-ignored private notes.

## Acceptance criteria
- `git grep` and `git log --all` (content and messages) find no mention in any pushed branch.
- Rewritten history pushed; open PRs keep working.
- Remaining exposure outside our control (GitHub caches of closed PRs) documented to the owner.
