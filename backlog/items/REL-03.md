# REL-03: The preview is downloadable without asking; merging releases by itself

- **Status:** In review
- **Owner:** Division-x
- **Type:** Release / Docs

## Objective
Owner, 2026-12-13, after v0.1.0: the README still said there was nothing to download, it did
not point anyone to the installer, and promoting `dev` to `main` was a second command by hand.

## Scope
- README: a download link at the top, and an Install section for people who try it: download
  the MSI from the releases page, check its SHA-256, SmartScreen, Start menu, uninstall. No
  version number in the README, so it never goes stale after a release.
- `scripts/git/merge-stack.sh` runs `scripts/git/release.sh` after the last merge: the owner's
  one merge command also promotes `dev` to `main`, and CI publishes (ADR-0029).
- Close REL-01 and REL-02 (v0.1.0 published), ADR-0029 Accepted.

## Acceptance criteria
- [x] README: download link at the top and install steps without compiling.
- [x] `merge-stack.sh` ends by running `release.sh`; its offline test still passes
      (`MERGE_STACK_NO_RELEASE=1` there, since the test has no `main`).
- [ ] Merging this PR with `merge-stack.sh` publishes the next release (0.1.1) without another
      command (verified after the owner's merge).

## Definition of Done
See `AGENTS.md` → Definition of Done.
