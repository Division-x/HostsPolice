# DEP-04: Replace the yanked owned_ttf_parser 0.25.1

- **Status:** In review
- **Owner:** Division-x
- **Type:** Dependency maintenance

## Objective
CI's `cargo deny check` passes again.

## Context
On 2026-12-11 crates.io yanked `owned_ttf_parser` 0.25.1 (a transitive dependency of Slint's
font stack), and `cargo-deny` fails every PR with `error[yanked]` (seen on #72). The fix is
`cargo update -p owned_ttf_parser` to 0.25.3: same minor version, no new crate, only `Cargo.lock`
changes (ADR-0010 rule 4: the lock file is committed and updated by reviewed PRs).

## Dependencies
—

## Acceptance criteria
- [x] `Cargo.lock` takes `owned_ttf_parser` 0.25.3; no other package changes.
- [x] fmt, clippy, tests, `cargo deny check` and doc links pass locally; CI green.
