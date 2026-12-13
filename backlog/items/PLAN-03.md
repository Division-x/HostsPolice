# PLAN-03: Phase 3 plan: hosts management

- **Status:** Done (owner approved the plan and every proposal on 2026-12-10)
- **Owner:** Division-x
- **Type:** Planning

## Objective
Propose an ordered, gated backlog for Phase 3 (roadmap: editor, backups, flush, external-change
detection, elevated writer) and list the owner decisions it needs, so that the owner can
authorize the phase, change it or refuse it. Nothing here is authorization: the items below get
their own files, the `backlog/README.md` table and the `AGENTS.md` phase rules only after the
owner approves this plan.

## Context
Phase 1 is closed (GOV-08). Phase 2 has every item Done or handed over (AGT-03, other session;
DEP-03 waits for a Slint release); its exit is the owner's decision (LAB-007 closed with
limitations on 2026-12-10). Roadmap entry condition for Phase 3: Phase 1 + owner approval.

What already exists and Phase 3 builds on:
- **ADR-0016 rule 4** fixes the shape of the writer: a separate executable started by the agent
  through UAC for one save, then it exits; it accepts typed operations (new content plus the hash
  of the content it replaces), never paths or commands, and backs up before writing
  (security invariants 5 and 7).
- **Threat model T3** (writer abuse: arbitrary path, reparse points, hard links, TOCTOU, DLL
  hijack) and **T12** (Defender reverts or flags a write); research proposals in llm-01 §M and
  the hosts-writer experiment E8 (llm-01, EXP-009/EXP-010), all unvalidated.
- **F-02** is already met for display: the service sends `HostsChanged` to every agent (SVC-02).
- `hostspd_core::hosts` parses `hosts` only as a lookup snapshot for `Inferred` (CORE-01); it
  does not keep comments, order or formatting, so it cannot be the editor's model.
- The agent's Slint windows, design rules and EN/ES tables (AGT-01, AGT-02, ADR-0019, ADR-0022).

## Related requirements / ADRs
F-02, F-30, F-32..F-35, P-04..P-06, R-05, R-07, R-09 / ADR-0010, ADR-0011, ADR-0012, ADR-0016,
ADR-0017, ADR-0019; threat model T3, T11, T12; security invariants 1, 5, 6, 7.

## Constraints
Planning only: no product code, no lab change, no new item files or ADRs in this item.

## Dependencies
GOV-08 (Done). Owner approval of this plan.

## Proposed items
Ordered by the cheapest way to kill uncertainty first: the lab experiments decide what the ADR
can say, and the writer is not written before its ADR is Accepted.

| Order | ID | Title | Depends on | Scope and acceptance (summary) |
|---|---|---|---|---|
| 1 | PLAN-03 | Phase 3 plan (this item) | GOV-08 | Owner approves, changes or refuses the plan; on approval: item files, table, `AGENTS.md` phase section, roadmap row |
| 2 | DES-01 | Editor and conflict dialog design | — | Mockup in `docs/design/` in the agreed style, dark and light, EN and ES: the table (enabled, address, names, comment), validation messages, save, the conflict dialog (F-35), the backups view if OD-17 keeps it. **Owner approves the mockup** before AGT-04 starts |
| 3 | FX-21 | Writing `hosts` on 26H2: what survives and what reacts | LAB-002 | Lab, under the lock, on a copy-first procedure with byte-exact restore: `ReplaceFileW` vs in-place write; ACL, owner, attributes (read-only, hidden), encoding (ANSI, UTF-8 with and without BOM, UTF-16) and line endings preserved or not; Dnscache picks up the change with and without a flush; Defender `HostsFileHijack` on a triggering entry (quarantine, revert, event); a reparse point or second hard link on `etc` or `hosts` is detected with the handle-based checks. Raw evidence and a verdict per case |
| 4 | FX-22 | Elevation path for the writer | LAB-002 (test accounts) | Lab: the agent starts a writer through `ShellExecuteExW` `runas` from (a) an admin-only folder and (b) a user-writable folder; what UAC shows (publisher, path) for an administrator and for a standard user (credential prompt); how the content reaches the elevated process without a path or command line (candidates: a named pipe the agent serves with a DACL for the writer, checked by PID and image; stdin is not inheritable through `runas`); refusal when the binary is not in a protected folder |
| 5 | FX-23 | DNS cache flush without a resolution API | — | Lab: `ipconfig /flushdns` by absolute System32 path vs `MSFT_DnsClientCache` (WMI) vs `DnsFlushResolverCache`: which are documented, which work from the writer's token, what each changes; confirm that a flush is the only resolver effect and that the monitor still never calls a resolution API (invariant 1, R-05) |
| 6 | CORE-04 | Lossless `hosts` document model | — (platform-independent) | In `hostspd-core`: parse and print back byte-identical (comments, blank lines, order, inline comments, encoding and line endings from FX-21); typed edits (add, change, enable/disable by comment, remove); validation (IPv4/IPv6 per R-06, name syntax and length, duplicates, line limits Windows applies, measured in FX-21); the SHA-256 the writer checks. Round-trip, negative and fuzz tests; CI only (ADR-0017) |
| 7 | WRT-00 | Hosts writer ADR (next free number) | FX-21, FX-22, FX-23 | Proposed then Accepted by the owner: executable and where it lives until the installer (OD-15), the content channel and its checks, the typed operations and result codes, the write sequence (open by handle, reject reparse/multi-link, hash under the same handle, backup, temp + `ReplaceFileW` or what FX-21 shows, re-read and verify, flush), backups (OD-16), Defender handling (T12), `SetDefaultDllDirectories`, crate layout and its `unsafe` (ADR-0011), ADR-0010 review if any crate is added |
| 8 | WRT-01 | Hosts writer executable | WRT-00 Accepted, CORE-04 | The ADR as code with negative tests: wrong hash → conflict and no write; reparse point, extra hard link, unexpected path → refused; Defender revert → reported; backup written before the replace and kept per OD-16; flush only after a verified write. Windows-facing: lab battery extended with writer cases (ADR-0017 rule 10) |
| 9 | AGT-04 | Editor window in the agent | DES-01 approved, CORE-04, WRT-01 | The approved design in Slint: load `hosts` read-only as the user, validate as the user types, save through the writer (UAC), F-35 conflict dialog with the external change shown, reload on `HostsChanged`, F-34 result shown, EN/ES, keyboard and Narrator as in A11Y-01; OD-14 still met; battery PASS |
| 10 | LAB-012 | Phase 3 exit run | AGT-04, WRT-01 | On the lab: an administrator and a standard user edit and save; backup present and restorable; flush seen by a later resolution and a hosts-file detection by the product; concurrent external edit → confirmation; Defender case; refusal cases; `hosts` byte-identical after restore; LAB-004 still PASS |

Not proposed (stay later): restoring a backup over a newer file without the conflict check,
import/export, editing other files, any persistent setting beyond AGT-02's (unless OD-17 adds one),
the installer (Phase 4).

## Owner decisions needed
| ID | Decision | Needed by | Proposal |
|---|---|---|---|
| OD-15 | Where the writer runs from before the installer (Phase 4). UAC elevates whatever binary the agent names; a writer in a user-writable folder can be replaced by any process of that user (T3) | ADR-WRT | Phase 3 ships no installer and no release: the writer is run on the lab from an admin-only folder (`Program Files\hostspd\`, created by hand), and the agent refuses to elevate a writer outside a protected folder. Users get the editor with the Phase 4 MSI |
| OD-16 | Backups: where, how many, how long | ADR-WRT | `%ProgramData%\hostspd\backups\`, DACL Administrators and SYSTEM only, the last 20 kept (llm-01's proposal), written and flushed before every replace |
| OD-17 | Restore from the UI | DES-01 | A backups list in the editor that restores through the writer, with the same hash check as a save; or no restore UI in Phase 3 (manual restore from the protected folder) |
| OD-18 | Standard users | FX-22, DES-01 | Allowed: they can view and edit, and saving asks for an administrator's credentials (UAC). The alternative is a read-only editor for standard users |
| OD-19 | Editor scope beyond F-32 | DES-01 | Enable/disable an entry (comment it out) and a filter by name; no import, no bulk operations, no permanent "disabled" state outside the file |
| — | F-34 and security invariant 1 | ADR-WRT | Confirm the reading: invariant 1 binds the monitor; the flush is done by the writer, once, after a user's successful save (F-34), and is the only resolver effect the product has |

## Proposed `AGENTS.md` phase section (applied only on approval)
> Phase 3, authorized by the owner on `<date>`, builds hosts management: the editor in the agent
> and the per-operation elevated writer of ADR-0016 (PLAN-03).
> - Allowed: DES-01, FX-21..FX-23, CORE-04, the writer ADR, WRT-01, AGT-04, LAB-012, fixes to
>   Phase 1–2 crates. The writer is written only after its ADR is Accepted.
> - Forbidden in Phase 3: installer, updater, telemetry, any write to `hosts` except through the
>   writer after an explicit user save, any setting that relaxes a security barrier (T11).

## Risks
- Defender may revert or quarantine writes that block Microsoft domains (C-10); the product can
  only report it (T12). FX-21 measures it.
- The writer is the only elevated code in the product: every mistake there is a privilege
  problem. ADR first, negative tests, CODEOWNERS review (security-sensitive path).
- Without an installer, the editor cannot reach users in Phase 3 (OD-15); Phase 3 is validated
  on the lab only.

## Expected artifacts
On approval: one file per item, the Phase 3 table in `backlog/README.md`, the `AGENTS.md` phase
section, the roadmap row, the owner decisions in `docs/requirements.md` §6.

## Acceptance criteria
- [x] Every proposed Phase 3 item has scope, dependencies and acceptance criteria.
- [x] The ADR Phase 3 needs is named, with the item that writes it.
- [x] The owner decisions Phase 3 needs are listed with a proposal each.
- [x] The owner approves, changes or refuses the plan; on approval, the artifacts above exist and
      `AGENTS.md` says exactly what Phase 3 allows and forbids.

## Definition of Done
See `AGENTS.md` → Definition of Done.

## Owner decision
2026-12-10: "apruebo todo como propones": the plan, OD-15..OD-19 as proposed, and the reading of F-34 and invariant 1. Applied: item files, the Phase 3 table, `AGENTS.md`, the roadmap row and `docs/requirements.md` §6. The writer ADR item is WRT-00.
