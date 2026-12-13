# REL-01: Preview release

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Release

## Objective
Publish the preview, per OD-22.

## Context
Phase 4, authorized by the owner on 2026-12-12 ([PLAN-04](PLAN-04.md)).

## Plan
Owner decision 2026-12-13: version **0.1.0**. The MSI's version has numbers only, so the tag is
`v0.1.0` (no `-preview.N`); GitHub's pre-release flag and the title mark it preview.
1. This PR: workspace version 0.1.0, its ProductCode, release notes
   ([docs/releases/v0.1.0.md](../../docs/releases/v0.1.0.md)).
2. LAB-015 runs twice on the MSI CI builds from the merged commit (the release candidate).
3. ~~The owner tags, the agent drafts, the owner publishes.~~ Replaced on 2026-12-13 (OD-24,
   [ADR-0029](../../docs/adr/0029-automatic-release-on-main.md), REL-02): the owner merges `dev`
   into `main` (`scripts/git/release.sh`), and CI tags `v0.1.0` and publishes the pre-release
   with these notes.

## Dependencies
LAB-014, BEN-01, OD-22 (decided)

## Acceptance criteria
- [ ] A GitHub pre-release with the MSI and its SHA-256, clearly marked preview, unsigned (F-47)
- [ ] Release notes in English and Spanish with the known limitations
- [ ] Owner publishes it (by merging `dev` into `main`, REL-02)

## Definition of Done
See `AGENTS.md` → Definition of Done.
