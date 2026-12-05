# ADR-0002: Repository governance

- **Status:** Proposed (in force provisionally since the bootstrap, pending owner acceptance)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** all
- **Related experiments / work items:** OD-04
- **Supersedes:** —
- **Superseded by:** —

## Context
Several AI agents and few humans (one known maintainer) will work concurrently. The reference
project, [external-reference] (commit `[commit]`), uses: AGENTS.md as the
single contract (CLAUDE.md = `@AGENTS.md`), ADRs with Conditional status and supersession, an
agent map per component, one task per branch, protected `dev`+`main` with merge queue, CODEOWNERS
on security paths, SHA-pinned Actions, cargo-deny, release rehearsals, and "CI is the only
reviewer" (its ADR-012).

## Decision
1. `AGENTS.md` is the only rule set; agent-specific files point to it. Component detail lives in
   `docs/agent-map/`.
2. **`dev` + `main`** (owner decision, 2026-12-05): all development lands in the protected
   integration branch `dev` through PRs from short task branches `<ITEM-ID>-<slug>`, with
   green required CI and squash merge (one task = one commit). `main` receives only `dev`, through a merge-commit PR (no squash, so the two never diverge). No
   force-push or deletion of either. No merge queue until concurrent PR volume justifies it.
3. **CI is necessary, not sufficient**: we reject [external-reference]'s ADR-012 premise. Critical paths
   (detection/classification, attribution, privileged code, IPC, updater, workflows, deny.toml,
   AGENTS.md, ADRs, CODEOWNERS) need human approval through CODEOWNERS. One maintainer cannot
   independently approve their own PR: OD-04 (separate agent identity) decides how this is
   enforced. Until then the PR must state that independent review is missing.
4. Work tracking: local `backlog/` files until GitHub Issues exist. One item per PR. Discovered
   work becomes a new item.
5. Tests that need an unavailable environment are **not executed**, never "passed" (ADR-0009).
6. Conventional, English commit subjects. **No attribution trailers or footers** (`Co-authored-by`,
   `Signed-off-by`, "Generated with"…), by owner decision (2026-12-05).

## Alternatives
- Trunk-based single `main`: the first proposal; replaced by the owner's `dev` + `main` decision.
- Merge queue ([external-reference]): deferred; its value comes with many concurrent PRs.
- DCO `Signed-off-by`: rejected by the owner (no attribution trailers).
- CI as the only reviewer: rejected (the typical failure here, a false `Confirmed` or a
  cross-user leak, is invisible to green CI).
- Plane / external tracker: rejected (extra system and credentials).

## Evidence
[external-reference] files inspected at the commit above: AGENTS.md, CLAUDE.md, CONTRIBUTING.md,
`.github/CODEOWNERS`, `.github/workflows/ci.yml`, `deny.toml`, `docs/adr/README.md`, ADR-012,
`docs/agent-map/`. Its server-side settings (branch protection, rulesets) cannot be verified from
a clone. Research: llm-01 §U–§AA, llm-02 §U–§AB, llm-03 §U–§AB.

## Consequences
Low ceremony. Human review is a bottleneck that has to be planned for.

## Security implications
Protects detection, attribution and privileged code from unreviewed agent changes, once the
remote settings in `docs/github-setup.md` are applied. **Until then nothing is enforced.**

## Validation requirements
Owner acceptance; remote settings applied and verified (`docs/github-setup.md`).

## Conditions for reconsideration
More than ~5 concurrent PRs/day (merge queue); a second maintainer (2-person review); a release
branch needed for patches.
