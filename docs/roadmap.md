# Roadmap

Gated, not scheduled. Durations in the research are estimates, not commitments (OD-09).

| Phase | Content | Entry condition | Status |
|---|---|---|---|
| 0A Bootstrap | Repository, governance, research consolidation, lab discovery, backlog | — | **Done** (2026-12-04) |
| 0B Feasibility | LAB-001..003, FX-01..FX-11 | 0A | **Done** (2026-12-06) |
| Gate | FEAS-001: GO / NO-GO / INDETERMINATE, owner sign-off | All FX items, OD-01, OD-08 | **GO**, approved by the owner 2026-12-06 ([record](feasibility-decision.md)) |
| 1 Detection core | Validated detection, evidence classification, attribution, regression tests; architecture ADR | GO + owner approval | **Done** (2026-12-08): LAB-004 PASS twice on 26300.9974, CORE-02 replay 0 false `Confirmed` ([backlog](../backlog/README.md), [evidence](../experiments/LAB-004/README.md)) |
| 2 Desktop | Tray, popup, queue, mutes, sessions, EN/ES; minimal settings window (owner 2026-12-08) | Phase 1 + owner approval | **Done** (2026-12-10): LAB-007 run PASS twice with two users (LAB-011), icons approved ([backlog](../backlog/README.md), [evidence](../experiments/LAB-011/README.md)) |
| 3 Hosts management | Editor, backups, flush, external-change detection, elevated writer | Phase 1 + owner approval | **Done** (2026-12-12): LAB-012 PASS twice, LAB-004 PASS, editor design approved ([backlog](../backlog/README.md), [evidence](../experiments/LAB-012/README.md)) |
| 4 Preview | MSI, smoke/installer tests on the build matrix, manual update notice, benchmarks | Phases 2–3; license (OD-03) | **Current**: authorized by the owner 2026-12-12 ([backlog](../backlog/README.md), [PLAN-04](../backlog/items/PLAN-04.md)) |
| 5 v1.0 | Signed updates, opt-in telemetry, security review, validated budgets | Phase 4; OD-05 | Not authorized |

If FEAS-001 = NO-GO: record the evidence, recommend cancellation (R-10), archive.
