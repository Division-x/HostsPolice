# GOV-09: CODEOWNERS covers every FFI and product crate

- **Status:** In progress
- **Owner:** Division-x
- **Type:** Governance (found by AGT-01)

## Objective
Make `.github/CODEOWNERS` list the paths `AGENTS.md` says need code-owner review.

## Context
`AGENTS.md` (*Paths that will need CODEOWNERS review*, also `docs/agent-map/security-boundaries.md`)
names "any FFI crate", IPC and classification code. `.github/CODEOWNERS` lists `crates/core/` but
not `crates/win/` (the one FFI crate, with the pipe and the tray code), `crates/service/` or
`crates/agent/` (whose one `allow(unsafe_code)` ADR-0021 leaves to review). Found while writing
ADR-0021; not changed in AGT-01's PR because it is outside that item.

## Related requirements / ADRs
Invariant 5 (`AGENTS.md`) / ADR-0011, ADR-0017, ADR-0021

## Constraints
A change to `.github/` is itself code-owner reviewed. Only the owner decides who the owners are.

## Dependencies
—

## Expected artifacts
`.github/CODEOWNERS` updated.

## Acceptance criteria
- [ ] `crates/win/`, `crates/service/` and `crates/agent/` are listed, or the owner records why not.

## Definition of Done
See `AGENTS.md` → Definition of Done.
