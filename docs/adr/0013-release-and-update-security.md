# ADR-0013: Release and update security

- **Status:** Proposed (deferred until there is a releasable application)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** F-44..F-47, P-07
- **Related experiments / work items:** OD-05, OD-11
- **Supersedes:** —
- **Superseded by:** —

## Context
An updater that runs downloaded installers with privileges is a top-tier risk. The owner wants
confirmation-based install (F-45) and signing for stable (F-46). These are in tension before v1.0
(T-02).

## Decision (proposed, direction only)
- No updater exists before GO and a releasable app.
- Invariant: nothing downloaded is executed with privileges unless its authenticity was verified
  against a public key shipped in the app (a signed manifest: version, SHA-256 of the MSI,
  minimum version, expiry; anti-downgrade; anti-freeze). A hash published next to the package is
  not authentication.
- Signing key kept outside CI, or in a protected environment with required reviewers. Never an
  unprotected CI secret (rejecting [external-reference]'s practice; llm-01 §U).
- Releases: a rehearsal workflow without secrets, the same build path as the real release, version
  consistency (tag = Cargo = MSI ProductVersion), `docs/releases/vX.Y.Z.md`, SBOM, build
  attestations, draft-then-verify-then-publish.
- Authenticode: optional/complementary (F-47).
- MSI tooling: WiX, pending OD-11 (OSMF terms).

## Alternatives
Auto-install unsigned pre-v1.0 (conflicts with the invariant; OD-05).

## Evidence
llm-01 §Q/§AC, llm-02 §Q/§AC, llm-03 §Q/§AC; reference release.yml (rehearsal pattern).

## Consequences
Pre-v1.0 updates may be "notify + open release page" unless the owner decides otherwise.

## Security implications
Core supply-chain control.

## Validation requirements
Owner decisions OD-05/OD-11; release rehearsal implemented and run.

## Conditions for reconsideration
Owner decision.
