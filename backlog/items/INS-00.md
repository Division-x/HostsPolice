# INS-00: Installer ADR

- **Status:** In review (ADR-0025 Accepted by the owner 2026-12-12)
- **Owner:** Division-x
- **Type:** ADR

## Objective
Write the installer ADR ([ADR-0025](../../docs/adr/0025-installer.md)), Proposed then Accepted by the owner.

## Context
Phase 4, authorized by the owner on 2026-12-12 ([PLAN-04](PLAN-04.md)).

## Dependencies
FX-25, OD-02 (decided: HostsPolice)

## Acceptance criteria
- [x] What the MSI installs and where (`Program Files\HostsPolice\`); which names carry the product name (OD-02) and which stay `hostspd` internally
- [x] Service registration exactly as ADR-0016; the writer's folder DACL as ADR-0023 rule 1; the agent's start at logon stays the user's setting (ADR-0022)
- [x] Upgrade, repair and uninstall; uninstall removes everything of ours except `hosts` and its backups
- [x] No write to `hosts`, no network, unsigned per F-47 with SHA-256 published
- [x] Owner accepts the ADR

## Definition of Done
See `AGENTS.md` → Definition of Done.
