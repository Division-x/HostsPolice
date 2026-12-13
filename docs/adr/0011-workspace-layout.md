# ADR-0011: Workspace layout

- **Status:** Accepted (owner, 2026-12-06)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** P-02
- **Related experiments / work items:** FX-02 (first PoC harness)
- **Supersedes:** —
- **Superseded by:** —

## Context
The architecture was undecided when this was written (ADR-0007, since superseded by ADR-0016),
so the crate layout must not presuppose it.

## Decision
- Now: one anchor crate, `crates/scaffold`. It contains no logic and exists only so the quality
  gates run. Delete it when the first real crate lands.
- PoC/experiment code lives under `poc/`, in crates named `poc-*` that are never depended on by
  `crates/*`. Each starts with a doc comment saying it is experimental and not detection logic.
  A PoC crate may opt out of the workspace `unsafe_code = "forbid"` lint only in its own manifest,
  with every `unsafe` block carrying a `// SAFETY:` comment.
- After GO (given 2026-12-06, FEAS-001): a platform-independent core crate (classification,
  state machines, hosts parser; `#![forbid(unsafe_code)]`, builds and tests on Linux) and one
  Windows FFI crate where all `unsafe` lives. Binaries are added according to the chosen
  architecture. No further splitting without a reason (dependency, security or reuse boundary).

## Alternatives
Five crates up front (llm-01), three crates + three apps (llm-02). Rejected: they presuppose A3.

## Evidence
llm-01 §J/§AG, llm-02 §AG, llm-03 §AG.

## Consequences
The first PoC PR adds `poc/` to the workspace members.

## Security implications
Keeps experimental `unsafe` out of product crates.

## Validation requirements
Owner acceptance; post-GO architecture ADR.

## Conditions for reconsideration
Architecture decision.
