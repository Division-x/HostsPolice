# ADR-0010: Dependency and supply-chain policy

- **Status:** Proposed (in force provisionally)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** P-04, R-09
- **Related experiments / work items:** —
- **Supersedes:** —
- **Superseded by:** —

## Context
A lightweight, security-sensitive utility should have few dependencies, all reviewed.

## Decision (proposed)
1. Default: standard library + Microsoft's Windows bindings (`windows-sys`, or `windows` where
   COM/WinRT is needed; the choice between them is decided by measurement in a later ADR).
2. A new dependency needs, in its PR: purpose, alternatives (including "write it"), license,
   maintenance status, transitive count, `unsafe`/build-script review, features minimized, and
   human approval. Dev-only dependencies (e.g. `proptest`) follow the same rule.
3. No async runtime, GUI framework, database or web stack without an ADR.
4. `Cargo.lock` is committed; every cargo command in CI uses `--locked`.
5. `cargo deny check` (advisories, licenses, bans, sources) runs in CI. Sources are limited to
   crates.io. Every exception carries a reason, a tracking item and a review date.
6. Toolchain pinned in `rust-toolchain.toml`. GitHub Actions are pinned by full commit SHA with
   the version in a comment, and updated by Dependabot PRs that get human review.
7. Build reproducibility is not claimed until two independent builds have been shown to match.

## Alternatives
`anyhow`/`thiserror` freely, `tokio` by default ([external-reference]). Rejected for this size and risk
profile; `thiserror` may be proposed when justified.

## Evidence
Reference `deny.toml`, `ci.yml` (commit [commit]); llm-01 §AD, llm-02 §AD, llm-03 §AD.

## Consequences
More hand-written FFI; slower feature work.

## Security implications
Smaller supply-chain surface; reviewed changes.

## Validation requirements
Owner acceptance.

## Conditions for reconsideration
A dependency that clearly reduces `unsafe` or risk.
