# ADR-0024: Writer descriptor write-back with `SetKernelObjectSecurity` (amends ADR-0023)

- **Status:** Accepted (owner, 2026-12-11)
- **Date:** 2026-12-11
- **Decision owner:** project owner
- **Related requirements:** F-32, R-05, R-07; invariants 5 and 7 (`AGENTS.md`)
- **Related experiments / work items:** FX-21, WRT-01; evidence row C-54
- **Supersedes:** one phrase of [ADR-0023](0023-hosts-writer.md), rule 4 step 7: "written back
  with `SetSecurityInfo`". The rest of ADR-0023 stands, step 7's outcome included ("so it ends
  exactly as before").
- **Superseded by:** —

## Context
ADR-0023 rule 4 step 7 says the writer writes `hosts`' original owner, group and DACL back
"with `SetSecurityInfo`, so it ends exactly as before (FX-21 `replace+sd`)". On the lab (build
26300.10248, WRT-01), the first save that followed that text left the DACL with the
`SE_DACL_AUTO_INHERITED` flag set: `D:AI(…)` instead of `D:(…)`. Owner, group and ACEs were
equal, but the descriptor was not. `SetSecurityInfo` recomputes inheritance when it sets a
DACL, and marks it auto-inherited. FX-21's `replace+sd`, the evidence step 7 cites, used
`SetFileSecurityW`, which writes the descriptor as given. So the named call and the required
outcome do not agree, and the outcome is what the ADR and FX-21 actually rely on.

## Decision
- In step 7, the writer writes the owner, group and DACL read in step 3 with
  **`SetKernelObjectSecurity`** on the handle opened and checked in step 7
  (`OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION`), passing
  the self-relative descriptor read in step 3 unchanged.
- Everything else in step 7 is unchanged:
  - the reparse and link checks on the new handle;
  - `SeRestorePrivilege` enabled only for that call, and only if the owner write fails with
    `ERROR_INVALID_OWNER`;
  - `SecurityNotRestored` on failure.
- Step 3 keeps reading the descriptor with `GetSecurityInfo`.
- `SetSecurityInfo` and `SetNamedSecurityInfoW` are not used to write `hosts`' descriptor.

## Alternatives
- **`SetSecurityInfo`, as ADR-0023 says:** fails the outcome the ADR requires (the `AI` flag),
  so the writer could never answer `Saved` honestly by the ADR's own definition.
- **`SetSecurityInfo` then accept `AI`:** changes the requirement instead of the call. The file
  still works, but it no longer ends "exactly as before", and the difference would show in
  every comparison against a backup or baseline.
- **`SetFileSecurityW` (what FX-21 used):** writes by path, not by the checked handle. That
  would reopen the path race that rule 4 closes by working through handles.

## Evidence
- **LAB✓** C-54, [experiments/WRT-01](../../experiments/WRT-01/README.md):
  - `SetSecurityInfo` adds `AI` to the DACL.
  - `SetKernelObjectSecurity` with the descriptor as read restores it exactly, owner SYSTEM
    included, from a UAC-elevated token without `SeRestorePrivilege`. This held in the lab
    battery on `75a3dab` and in the UAC runs under both the consent and the credential prompt.
- **LAB✓** FX-21 `replace+sd`: writing the descriptor as given restores it exactly (C-49).
- **DOC** `SetKernelObjectSecurity` writes the parts of the descriptor named by its
  `SECURITY_INFORMATION` flags. The descriptor is taken as given; inheritance is not recomputed.

## Consequences
- The file ends exactly as before, as ADR-0023 requires. The battery checks this by comparing
  SDDL.
- The writer has no extra code and no extra feature: `SetKernelObjectSecurity` is in the
  `Win32_Security` feature already used.
- If a later Windows build made `SetKernelObjectSecurity` behave like `SetSecurityInfo`, the
  battery's SDDL comparison would catch it.

## Security implications
None beyond ADR-0023:
- The same handle, the same checks and the same rights.
- The privilege is still enabled for one call at most.
- The descriptor written is the one read from `hosts` itself, never one from the agent.

## Validation requirements
Met by WRT-01 (C-54): the descriptor is identical after a save and after a restore, in the
battery and under UAC, on build 26300.10248.

## Conditions for reconsideration
- A build where the SDDL after a save differs from the one before.
- A need to change `hosts`' permissions on purpose. That is out of scope (T11), and any such
  change would need its own ADR.
