# Contradictions

Disagreements between the research inputs, and between them and the owner's requirements. None
is settled by majority. Each one is resolved by an experiment, a primary source, or an owner
decision. When one is resolved, record the outcome here and keep the row.

## Between the research inputs

| ID | Topic | llm-01 | llm-02 | llm-03 | Resolution path | Status |
|---|---|---|---|---|---|---|
| X-01 | Who may enable DNS-Client in a cross-process session | Admins, Performance Log Users, or services running as LocalSystem/**LocalService**/NetworkService (EnableTraceEx docs) | Performance Log Users, Admin or **SYSTEM** (no mention of LocalService) | Admins, PLU, "certain service accounts" (StartTraceW docs) | Read the primary docs (DOC✓) + FX-07 | **Resolved (build 26300.9974):** elevated admin, PLU, LocalService, NetworkService and SYSTEM can start the session; standard user and non-elevated admin cannot ([FX-07](../../experiments/FX-07/README.md)) |
| X-02 | Attribution mechanism | ETW extended data (SID, TS_ID, Process Start Key) in the event itself | After-the-fact `OpenProcess`/`OpenProcessToken` + `GetProcessTimes` vs event time | Both; warns the ETW SID may identify the emitter, not the requester | FX-06 | **Resolved (build 26300.9974):** extended SID/TS_ID on event 3006 (emitted in the requester's process) identify the requester; on 3016–3020 the emitter is Dnscache, so the after-the-fact lookup is only a fallback ([FX-06](../../experiments/FX-06/README.md)) |
| X-03 | Preferred architecture | A3 service (LocalService, restricted SID) + tray + helper; A1/A2 excluded | Service + tray + editor; A1/A2 "descartadas" | Unprivileged monitor + helper first; service only as fallback; service ranked **lowest** (6.45 vs 7.15) | FX-07 decides feasibility of A1/A2; then an ADR | Open |
| X-04 | Collision case (same name+IP in DNS and hosts) without a provenance signal | `Inferred` at most | `Unknown` / discard | `GroundTruthUnknown` in experiments | ADR-0004 (Proposed) + OD-01 | Open |
| X-05 | Request↔result correlation key | Same thread + Process Start Key; never time windows | ActivityId + PID + TID + hostname | ActivityId/RelatedActivityId to be validated; hostname+time insufficient | FX-05 | Open |
| X-06 | Event Log channel `DNS-Client/Operational` | Rejected (persists every user's queries) | Rejected as engine | Investigate | ADR-0012 privacy + FX-01 | Open |
| X-07 | `DnsGetCacheDataTable` | Isolated auxiliary experiment (E3) | Rejected | Complementary | FX-03 (lab only; never a product dependency without ADR) | Open |
| X-08 | Build matrix | 19045, 22631, 26100, 26200 | Win10 22H2, Win11 22H2/23H2/24H2 | 19045, 22000, 22621, 22631, 26100, 26200, 28000 (26H1), 26300 (26H2) | OD-06. Lab now: **26300 only** (LAB✓) | **Resolved by the owner (OD-06, 2026-12-05):** Windows 11 26H2 x64 only (ADR-0014) |
| X-09 | Resource budgets and thresholds | ≤ 8 MB svc / ≤ 12 MB tray, P95 ≤ 250 ms, 10 % regression, 72 h soak | ≤ 15 MB, P95 ≤ 100 ms, 24 h soak | ≤ 20 MiB / ≤ 15 MiB, P95 ≤ 250 ms, 20 % regression, 24 h + 72 h | Owner: budgets come from benchmarks (F-40), OD-08 | Open |
| X-10 | DNS cache flush after edit | `ipconfig.exe /flushdns` (documented path) | `DnsFlushResolverCache` or ipconfig | — | Post-GO ADR; prefer documented | Open |
| X-11 | DND detection | Only via undocumented WNF; offer native toasts | WinRT `UserNotificationListener` as complement | Investigate | Post-GO experiment (T-03) | **Partly resolved (build 26300.9974, [FX-18](../../experiments/FX-18/README.md)):** DND turned on by hand is seen only by the undocumented WNF state; focus sessions are seen by the documented `FocusSessionManager`, full-screen by `SHQueryUserNotificationState`. `UserNotificationListener` not tested (needs package identity). Owner decision 2026-12-08: documented signals only (requirements T-03) |
| X-12 | Service account | LocalService + restricted SID; LocalSystem only if FX-07 forces it | Dedicated account in PLU, or SYSTEM | Least privileged; never LocalSystem by default | FX-07 | **Narrowed (build 26300.9974):** any of LocalService, NetworkService or a PLU member can consume; LocalSystem is not required ([FX-07](../../experiments/FX-07/README.md)). Choice belongs to ADR-0007/0008 |
| X-13 | Queue / mute limits | 50 pending, 256 mutes, 1,024 svc queue | 50 pending, 200 mutes, 1,024 | 128 pending, 512 mutes, 1,024 | Post-GO, benchmark-driven | Open |
| X-14 | ADR initial set and statuses | 15 ADRs; only Rust Accepted | 5 ADRs, all Proposed | 18 ADRs; Rust, gates and passive invariant Accepted | Our set: ADR-0001/0003 Accepted (owner requirements), rest Proposed/Conditional | Resolved in bootstrap |
| X-16 | License recommendation | Dual MIT/Apache-2.0 | Dual or Apache-2.0 | Apache-2.0 | OD-03 (owner) | Open |
| X-17 | Name | HostTrace provisional; 12 candidates | 12 candidates | Collisions found for HostTrace, HostsLens | OD-02; working name `hostspd` | Open |
| X-18 | Lab nature | — | "2 VMs" | Assumes `C:\AgentLab` workspace | LAB✓: one physical laptop, no snapshots | Resolved (fact) |
| X-19 | Is the hosts file read on every query? | No (preloaded cache) | No when Dnscache runs; in-process if Dnscache disabled | Cache shared | FX-02/FX-03 | **Resolved (build 26300.9974):** answered from the resolver cache, no per-query read; hosts changes override cached DNS answers at once ([FX-02](../../experiments/FX-02/README.md), P09). Dnscache-disabled case not tested |

## Between research and owner requirements

| ID | Owner requirement | Research position | Status |
|---|---|---|---|
| Y-01 | F-43 per-user install when possible | llm-01: service ⇒ per-machine MSI; llm-03: per-user only without service | Tension T-01 → OD-07 |
| Y-02 | F-45 download + install after confirmation | llm-01/02: before v1.0 only open the release page, no install of unauthenticated packages | Tension T-02 → OD-05 |
| Y-03 | F-17 respect DND | No documented API for the Windows 11 DND state (llm-01) | Tension T-03 |
| Y-04 | R-01 "reliable mechanism" | llm-01 asks whether an undocumented, per-build-validated signal counts | Tension T-04 → OD-01 |
| Y-05 | F-21 mutes reset on lock | All agree; llm-01 extends it to any lock cause (timeout, Dynamic Lock) | Adopt the wider reading (Proposed) |
| Y-06 | F-40 budgets by benchmark | All three propose numbers | Numbers are proposals only (OD-08) |

## Between project rules and owner instructions

| ID | Topic | Rule | Instruction | Resolution | Status |
|---|---|---|---|---|---|
| X-20 | PoC with UI and notifications | `docs/poc/README.md`: no classification UI, notifications or `Confirmed` labels in a PoC | Owner, 2026-12-05: finish the PoC and end with a working app or a NO-GO | POC-01 built as a tray app under `poc/`, labelled experimental; exception recorded in `docs/poc/README.md`. The owner should confirm or reject the exception when reviewing the PR | Open (owner review) |

| X-21 | Interference in the GO rule | [ADR-0003](../adr/0003-feasibility-gates.md) (Accepted): GO needs "no measurable interference" | Owner, 2026-12-05 (OD-08): approved budget of ≤ +50 µs p50 added latency per cached resolution, and accepts some overhead beyond it | FX-08 measured +15–35 µs: inside the budget, but measurable. An Accepted ADR's text cannot be edited, so a new ADR has to supersede that clause of ADR-0003 with the OD-08 budget. FEAS-001 records the conflict until then | **Resolved (owner, 2026-12-05):** [ADR-0015](../adr/0015-feasibility-gates-budget.md) supersedes ADR-0003; interference is judged against the OD-08 budget |
