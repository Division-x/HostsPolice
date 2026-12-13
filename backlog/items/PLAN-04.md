# PLAN-04: Phase 4 plan: preview

- **Status:** Done (owner approved 2026-12-12)
- **Owner:** Division-x
- **Type:** Planning

## Objective
Propose an ordered, gated backlog for Phase 4 (roadmap: MSI, smoke/installer tests on the build
matrix, manual update notice, benchmarks) and list the owner decisions it needs, so that the owner
can authorize the phase, change it or refuse it. Nothing here is authorization: the items get their
own files, the `backlog/README.md` table and the `AGENTS.md` phase rules only after the owner
approves this plan.

## Context
Phase 3 is closed (GOV-11). Roadmap entry condition for Phase 4: Phases 2–3 done and the license
(OD-03: GPL-3.0, decided 2026-12-05).

What exists and Phase 4 builds on:
- **Three binaries:**
  - `hostspd-service`: LocalService with an unrestricted service SID and SCM recovery
    (ADR-0016). Until now it is installed by hand on the lab.
  - `hostspd-agent`: per session, start at logon as its own setting (ADR-0022).
  - `hostspd-writer`: elevated per save, and refused unless it lives in a protected folder
    (ADR-0023, OD-15). Until now it sits in `Program Files\hostspd\`, created by hand on the lab.
- **Decisions already taken:** per-machine MSI accepted (OD-07, T-01); Authenticode not required
  initially (F-47); signed updates and opt-in telemetry are Phase 5 (F-46, F-48, OD-05).
- **Validation:** one lab laptop, 26H2 builds only (ADR-0014), the lab battery and LAB-004 per build
  (ADR-0017). GitHub's Windows Server runners build and run tests but do not validate the desktop.
- **Open:** the product name (OD-02), which the MSI, the service name and `Program Files\<name>`
  carry, and the MSI tooling (OD-11, WiX v6 and its Open Source Maintenance Fee terms).

## Related requirements / ADRs
P-07, P-09, F-40..F-47, F-49, OD-02, OD-05, OD-07, OD-11 / ADR-0010, ADR-0014..ADR-0017, ADR-0022,
ADR-0023; security invariants 5, 7, 8.

## Constraints
Planning only: no product code, no lab change, no new item files or ADRs in this item.

## Dependencies
GOV-11. Owner approval of this plan.

## Proposed items
Ordered so that the decisions and the ADR come before any installer code.

| Order | ID | Title | Depends on | Scope and acceptance (summary) |
|---|---|---|---|---|
| 1 | PLAN-04 | Phase 4 plan (this item) | GOV-11 | Owner approves, changes or refuses |
| 2 | FX-25 | MSI tooling on this toolchain | OD-11 | Build a throwaway MSI (one file, one service, per-machine) with the candidate tool(s) from CI and on the lab. Record license terms, reproducibility, size, and whether the service gets ADR-0016's identity and recovery and the folder gets an admin-only DACL. Raw evidence and a verdict |
| 3 | INS-00 | Installer ADR | FX-25, OD-02 | Proposed then Accepted. Covers: what the MSI installs and where; service registration exactly as ADR-0016; the writer's folder DACL (ADR-0023 rule 1); the agent's start at logon (still the user's setting, ADR-0022); upgrade, repair and uninstall, with removal of everything except `hosts` and its backups; no write to `hosts`; no network; unsigned per F-47 with SHA-256 published |
| 4 | INS-01 | MSI build | INS-00 Accepted | CI builds the MSI from a tag, reproducibly, with its checksum. Negative tests: an MSI built outside the pipeline is rejected by the checklist; an uninstall leaves no service, task, folder or registry key of ours |
| 5 | LAB-014 | Installer run on the lab | INS-01 | Under the lock: install as administrator; standard user and administrator get tray, cards and editor; upgrade from the previous build keeps settings and backups; repair; uninstall leaves the lab as found and `hosts` byte-identical; LAB-004 and the battery against the installed product |
| 6 | CI-03 | Install smoke on GitHub's Windows runner | INS-01 | Silent install, the service starts with ADR-0016's identity, silent uninstall, nothing left. Not desktop validation (ADR-0017) |
| 7 | UPD-00 | Manual update notice | OD-21 | Per OD-21: the agent shows "a newer version exists" with a link to the releases page, or no network at all in Phase 4. Downloads nothing and runs nothing (invariant 8); off switch in settings only if OD-21 says so |
| 8 | BEN-01 | Benchmarks (F-40) | INS-01 | On the lab, installed build: agent, service and writer working set, CPU idle and under LAB-004's load, editor open time, MSI install time. The numbers become the budgets that replace the provisional ones; no model-generated number |
| 9 | REL-01 | Preview release | LAB-014, BEN-01, OD-22 | Per OD-22: a GitHub pre-release with the MSI, its SHA-256, release notes EN/ES and the known limitations |
| 10 | LAB-015 | Phase 4 exit run | all above | LAB-014 and LAB-004 PASS on the release candidate twice (ADR-0015 rule 4) |

Not proposed (stay in Phase 5): signed updates and an updater that downloads (F-45, F-46, OD-05),
telemetry (F-48), Authenticode, per-user install (F-43 is not possible with a service, T-01).

## Owner decisions needed
| ID | Decision | Needed by | Proposal |
|---|---|---|---|
| OD-02 | Product name (MSI, service, folder, window titles) | INS-00 | Choose before INS-00. Renaming after a public MSI means migrating installs |
| OD-11 | MSI tooling | FX-25 | Evaluate WiX v6 (and its Open Source Maintenance Fee terms) against one alternative in FX-25, then decide |
| OD-21 | Update notice in Phase 4 | UPD-00 | Proposal: one request per day to the public releases API, version compared, a notice with a link. Nothing downloaded or run. An "off" switch in settings. The alternative is no network at all until Phase 5 |
| OD-22 | Preview distribution | REL-01 | Proposal: a GitHub pre-release, unsigned (F-47) with SHA-256, clearly marked preview, no promise of upgrade support beyond the next preview |

## Proposed `AGENTS.md` phase section (applied only on approval)
> Phase 4, authorized by the owner on `<date>`, builds the preview: the MSI, installer tests, the
> manual update notice (per OD-21) and benchmarks (PLAN-04).
> - Allowed: FX-25, INS-00, INS-01, LAB-014, CI-03, UPD-00, BEN-01, REL-01, LAB-015, fixes to
>   Phase 1–3 crates. The installer is written only after INS-00 is Accepted.
> - Forbidden in Phase 4: an updater that downloads or runs anything, telemetry, any write to
>   `hosts` except through the writer after an explicit user save, any setting that relaxes a
>   security barrier (T11).

## Owner decision (2026-12-12)
Plan approved as proposed. OD-02: the product is named **HostsPolice**. OD-11: FX-25 tests WiX v6
against one alternative and the agent decides on its evidence. OD-21 and OD-22: accepted as proposed.
