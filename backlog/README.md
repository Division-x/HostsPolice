# Backlog (local, until GitHub Issues exist)

One file per item in `items/`. Claim an item by setting `Owner` and `Status: In progress` in the
first commit of your branch (`AGENTS.md`). Statuses: **Ready**, **Blocked** (by dependency or
owner decision), **In progress**, **In review**, **Done**, **Cancelled** (with reason).

An item is **eligible** when it is Ready and all its dependencies are Done.
Ordering: cheapest way to kill uncertainty first. FX-04 (collisions) can end the project, so
everything is arranged to reach it as early as possible.

## Phase 0: feasibility (done: GO 2026-12-06)

| Order | ID | Title | Depends on | Status |
|---|---|---|---|---|
| 1 | [FX-01](items/FX-01.md) | DNS-Client provider schema inventory (read-only) | — | Done |
| 2 | [LAB-001](items/LAB-001.md) | Lab access hardening and recovery validation | — | Blocked (owner: token rotation, reboot window) |
| 3 | [LAB-002](items/LAB-002.md) | Lab provisioning: native Rust toolchain and test identities | — | In progress (Division-x): toolchain done, test identities not created |
| 4 | [LAB-003](items/LAB-003.md) | Independent ground truth: controlled DNS zone and capture | — | Done |
| 5 | [FX-07](items/FX-07.md) | Privileges needed to consume the provider | FX-01 | Done |
| 6 | [FX-02](items/FX-02.md) | Discovery capture: hosts vs DNS, cold and warm cache | FX-01, LAB-003* | Done |
| 7 | [FX-03](items/FX-03.md) | Does the resolver cache record origin? | FX-02 | Cancelled (never run; not needed: GOV-08) |
| 8 | [FX-04](items/FX-04.md) | Deliberate hostname/IP collisions (decisive for GATE-001) | FX-02, LAB-003 | Done |
| 9 | [FX-05](items/FX-05.md) | Request↔result correlation | FX-02 | Done |
| 10 | [FX-06](items/FX-06.md) | User, session and process attribution and isolation | FX-05, LAB-002 | Done |
| 11 | [FX-08](items/FX-08.md) | Passivity and non-interference | FX-07, LAB-003 | Done |
| 12 | [FX-09](items/FX-09.md) | Client coverage: APIs, runtimes, browsers, DoH | FX-02 | Done |
| 13 | [FX-10](items/FX-10.md) | Build compatibility matrix | FX-04, OD-06 | Done (matrix = 26H2 only) |
| 13b | [FX-11](items/FX-11.md) | OD-08 budget verification on 26H2 | FX-02, FX-08, OD-08 | Done (all OD-08 metrics met) |
| 14 | [FEAS-001](items/FEAS-001.md) | Feasibility decision record | all FX, OD-01 (decided), OD-08 | Done: **GO** (owner approval 2026-12-06) |
| 15 | [POC-01](items/POC-01.md) | End-to-end PoC monitor (tray) | FX-02, FX-04 | Done |
| 16 | [GOV-01](items/GOV-01.md) | Document stacked PRs for dependent items | — | Done |
| 17 | [GOV-02](items/GOV-02.md) | No third-party project names in the public repository | — | Done (repository recreated 2026-12-05) |
| 18 | [GOV-03](items/GOV-03.md) | Lab gate for desktop changes and external PRs (ADR-0009) | — | Done |
| 19 | [GOV-04](items/GOV-04.md) | One stack per author; merge-stack preflight | — | Done |
| 20 | [GOV-05](items/GOV-05.md) | Record owner acceptance of ADR-0002, 0010, 0011, 0012 | — | Done |
| 21 | [GOV-06](items/GOV-06.md) | Scope the lab battery to Windows-facing changes (ADR-0017) | — | Done (ADR-0017 accepted 2026-12-07) |
| 22 | [GOV-07](items/GOV-07.md) | merge-stack.sh merges stacks of three or more | — | Done (#26) |
| 23 | [GOV-08](items/GOV-08.md) | Close Phase 1 | LAB-004 | In review (Division-x) |

\* FX-02 may run its hosts-only/NXDOMAIN scenarios before LAB-003. DNS-side scenarios need LAB-003.

## Phase 1: detection core (authorized 2026-12-06, done 2026-12-08)

Goal: the detection pipeline as product code (core crate, Windows ETW crate, headless service),
on accepted ADRs, regression-tested on Linux and validated in the lab against OD-08.
Plan and reasoning: [PLAN-01](items/PLAN-01.md). Desktop, editor, installer and updater stay
out (Phases 2–5).

| Order | ID | Title | Depends on | Status |
|---|---|---|---|---|
| 1 | [PLAN-01](items/PLAN-01.md) | Phase 1 plan | FEAS-001 | Done |
| 2 | [FX-12](items/FX-12.md) | Service identity: LocalService + restricted SID end to end | LAB-003 | Done (LocalService works; restricted SID denied) |
| 3 | [FX-13](items/FX-13.md) | Requester binding without PID reuse (Process Start Key) | — | Done (0 misbindings; start key on 3006) |
| 4 | [FX-14](items/FX-14.md) | Detector lifecycle: sleep, Modern Standby, user switching | LAB-002 (test account) | Done (survives all transitions, 0 lost; Dnscache PID changes; clock jumps on hibernation) |
| 4b | [FX-15](items/FX-15.md) | Forged DNS-Client events from a user process (security) | LAB-002 | Done (delivered; header-PID rule rejects 400/400) |
| 5 | [CORE-02](items/CORE-02.md) | Replay corpus from the lab captures | — | Done (#21, #28; 2,783 negatives, 0 false `Confirmed`) |
| 5a | [FX-16](items/FX-16.md) | Event-level capture of the negative set for the replay corpus | LAB-003 | Done (#28) |
| 6 | [DEP-01](items/DEP-01.md) | ETW binding choice (ADR-0010 review) | — | Done (ADR-0018 accepted 2026-12-07: own `windows-sys` bindings) |
| 7 | [LAB-004](items/LAB-004.md) | Repeatable lab regression run per build and release | LAB-003 | Done (#29; PASS twice on 26300.9974) |
| 7a | [LAB-006](items/LAB-006.md) | Per-change lab test battery (ADR-0017 rule 10) | LAB-003 | Done (#24; `testing/lab/battery.ps1`, `winlab.sh battery`) |
| 7b | [LAB-005](items/LAB-005.md) | Remove leftover profiles of earlier test identities | — | Done |
| 8 | [ADR-DET](items/ADR-DET.md) | Accept ADR-0004/0005/0006 with the measured evidence | FEAS-001, FX-13 (done) | Done (ADR-0004/0005/0006 Accepted) |
| 9 | [ADR-ARCH](items/ADR-ARCH.md) | Architecture ADR: process model and service identity | FX-12, OD-07 (decided) | Done (ADR-0016 Accepted) |
| 10 | [CORE-01](items/CORE-01.md) | Platform-independent detection core crate | ADR-DET, ADR-0011, CORE-02 replay (done) | Done (replay 0/721 false `Confirmed`; FX-16 extends the corpus) |
| 11 | [WIN-01](items/WIN-01.md) | Windows ETW crate | DEP-01 (done), ADR-DET (done) | Done (#25; OD-08 met through the product crates) |
| 12 | [SVC-01](items/SVC-01.md) | Headless detector service | ADR-ARCH, CORE-01, WIN-01, FX-14 (done) | Done (#27) |

**Phase 1 exit:** SVC-01 under the chosen identity passes the LAB-004 run (OD-08 budget, FX-06
isolation re-run with 0 leaks; the 24 h soak is FX-11's, never repeated: owner 2026-12-07), and the CORE-02 replay gives 0 false `Confirmed`.
Both conditions are met, and the phase is closed (GOV-08, owner 2026-12-08): LAB-004 runs 1 and 2 PASS ([evidence](../experiments/LAB-004/README.md)), and #28's replay.

## Later: product validation (Phase 2+)

Candidates only, listed so they are not forgotten. Each becomes a full item when its phase is planned:
session/power transitions and Modern Standby (F-21), DND detection (F-17, T-03), hosts writer
safety (ReplaceFileW, ACL/attributes, reparse points, Defender HostsFileHijack; F-32..F-35), event
loss and saturation behaviour, LLMNR/mDNS/NetBIOS classification, resource benchmarks (F-40),
installer per-user vs per-machine (T-01), toast notifications with AppUserModelID (F-11).
Editor, tray, installer and updater work is **not** scheduled in Phase 1.
