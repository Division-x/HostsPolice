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
| 3 | [LAB-002](items/LAB-002.md) | Lab provisioning: native Rust toolchain and test identities | — | Done |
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
| 23 | [GOV-08](items/GOV-08.md) | Close Phase 1 | LAB-004 | Done (#30) |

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

## Phase 2: desktop (done 2026-12-10, GOV-10)

Goal: the per-session agent of ADR-0016 (tray, custom popup, queue, mutes, history, EN/ES) and a
minimal settings window, fed by the detector service over the ADR-0016 pipe. Plan:
[PLAN-02](items/PLAN-02.md). The hosts editor and writer (Phase 3), installer and updater
(Phases 4–5) and telemetry stay out. LAB-002 (done: test accounts and MSVC toolchain) unblocks FX-17 and LAB-007. FX-17 (done) unblocked IPC-01; IPC-01 (done, ADR-0020) unblocked SVC-02; SVC-02 (done) unblocked AGT-01; AGT-01 (done, #47) unblocked AGT-02; AGT-02 (done, #49) unblocks LAB-007.

| Order | ID | Title | Depends on | Status |
|---|---|---|---|---|
| 1 | [PLAN-02](items/PLAN-02.md) | Phase 2 plan | GOV-08 | Done |
| 2 | [FX-17](items/FX-17.md) | Named-pipe IPC security between agent and service | LAB-002 (test accounts) | Done |
| 3 | [DEP-02](items/DEP-02.md) | Desktop UI binding (ADR-0010 review); sets OD-14 | — | Done |
| 4 | [CORE-03](items/CORE-03.md) | Presentation model in the core crate | — | Done |
| 5 | [ART-01](items/ART-01.md) | Tray and application icons from the logo | — | Done |
| 6 | [FX-18](items/FX-18.md) | Do Not Disturb state on 26H2 (T-03) | — | Done |
| 7 | [FX-19](items/FX-19.md) | Native notifications without an installer (F-11) | — | Done |
| 8 | [IPC-01](items/IPC-01.md) | Agent–service protocol (ADR) | FX-17 | Done |
| 9 | [SVC-02](items/SVC-02.md) | Service: per-session routing and hosts change notice | IPC-01, FX-17 | Done (0 leaks on the lab; LAB-004 PASS) |
| 10 | [AGT-01](items/AGT-01.md) | Per-session agent: tray, popup, history, EN/ES | DEP-02, CORE-03, IPC-01, SVC-02, ART-01 | Done (#47; battery PASS, OD-14 met) |
| 11 | [AGT-02](items/AGT-02.md) | Minimal settings window (owner 2026-12-08) | AGT-01, FX-19 | Done (#49; battery PASS, OD-14 met) |
| 12 | [LAB-007](items/LAB-007.md) | Phase 2 exit run: two users, one machine | AGT-01, AGT-02, SVC-02, LAB-002 | Done (owner closed 2026-12-10 with limitations: one run, FAIL on the service-restart check) |
| 13 | [LAB-008](items/LAB-008.md) | Battery: ETW session listing that cannot pass by failing | — | Done |
| 14 | [WIN-02](items/WIN-02.md) | Static C runtime on MSVC builds (no Visual C++ Redistributable) | — | Done |
| 15 | [FX-20](items/FX-20.md) | Validate build 26300.10248 (ADR-0014); found by SVC-02 | — | Done (FX-02 capture identical) |
| 16 | [LAB-009](items/LAB-009.md) | Battery hangs on a lingering MSVC child process; found by SVC-02 | — | Done |
| 17 | [GOV-09](items/GOV-09.md) | CODEOWNERS covers every FFI and product crate; found by AGT-01 | — | Done (#51) |
| 18 | [A11Y-01](items/A11Y-01.md) | Screen-reader pass of the agent's windows; focusable radio and switch controls; found by AGT-02 | AGT-02 | Done (#55; Narrator, EN/ES; focusable flag gap accepted by the owner until DEP-03) |
| 18b | [DEP-03](items/DEP-03.md) | Slint upgrade: radio buttons and switches keyboard-focusable; found by A11Y-01 | Slint release with upstream #15348 | Blocked (upstream) |
| 19 | [AGT-03](items/AGT-03.md) | Service-down notice in a session not at the console; found by LAB-007 | LAB-007 | Done (not the agent: notice shown in every session state) |
| 20 | [LAB-010](items/LAB-010.md) | Switch users on the lab without anyone at the console (owner 2026-12-10) | LAB-002 | Done (#54) |
| 21 | [LAB-011](items/LAB-011.md) | Finish the Phase 2 exit run with remote switching (owner 2026-12-10) | LAB-007, LAB-010 | Done (two runs PASS 11/11) |
| 22 | [GOV-10](items/GOV-10.md) | Close Phase 2 (owner 2026-12-10) | LAB-011, AGT-03 | Done |
| — | [DOC-01](items/DOC-01.md) | Public README with the logo | PLAN-02 | Done |

**Phase 2 exit:** LAB-007 passes twice (two interactive users, 0 leaks, F-11..F-21 checks, LAB-004
still PASS, agent within OD-14), and the owner approves the icons (ART-01). LAB-007 was closed by
the owner on 2026-12-10 after one run, accepting its limitations (`experiments/LAB-007/`);
LAB-011 then ran it twice with remote switching, both PASS 11/11 (`experiments/LAB-011/`). The
owner closed Phase 2 on 2026-12-10 ([GOV-10](items/GOV-10.md)).

## Phase 3: hosts management (authorized 2026-12-10, done 2026-12-12, GOV-11)

Goal: the hosts editor in the agent and the per-operation elevated writer of ADR-0016. Plan and
owner decisions OD-15..OD-19: [PLAN-03](items/PLAN-03.md). The writer is written only after its ADR
(WRT-00) is Accepted; the installer stays in Phase 4, so Phase 3 is validated on the lab only (OD-15).

| Order | ID | Title | Depends on | Status |
|---|---|---|---|---|
| 1 | [PLAN-03](items/PLAN-03.md) | Phase 3 plan | GOV-08 | Done (owner approved 2026-12-10) |
| 2 | [DES-01](items/DES-01.md) | Editor and conflict dialog design | PLAN-03 | Done (#70, owner approved 2026-12-11) |
| 3 | [FX-21](items/FX-21.md) | Writing `hosts` on 26H2: what survives and what reacts | PLAN-03, LAB-002 | Done |
| 4 | [FX-22](items/FX-22.md) | Elevation path for the writer | PLAN-03, LAB-002 | Done |
| 5 | [FX-23](items/FX-23.md) | DNS cache flush without a resolution API | PLAN-03 | Done |
| 6 | [CORE-04](items/CORE-04.md) | Lossless `hosts` document model | PLAN-03 | Done (#68) |
| 7 | [WRT-00](items/WRT-00.md) | Hosts writer ADR (ADR-0023) | FX-21, FX-22, FX-23 | Done (ADR-0023 Accepted 2026-12-10) |
| 8 | [WRT-01](items/WRT-01.md) | Hosts writer executable | WRT-00 Accepted (done), CORE-04 (done) | Done (#69) |
| — | [DEP-04](items/DEP-04.md) | Replace the yanked owned_ttf_parser 0.25.1 (CI's cargo-deny) | — | Done (#75) |
| 9 | [AGT-04](items/AGT-04.md) | Editor window in the agent | DES-01 approved (done), CORE-04, WRT-01 (done) | Done (#73) |
| 10 | [LAB-012](items/LAB-012.md) | Phase 3 exit run | AGT-04, WRT-01 | Done (#74: PASS twice, LAB-004 PASS) |
| — | [FX-24](items/FX-24.md) | Validate build 26300.10251 (ADR-0014); found by AGT-04's battery | — | Done (FX-02 capture identical) |
| — | [AGT-05](items/AGT-05.md) | No shell error box when the writer's elevation fails; found by LAB-012 | AGT-04 | Done (#76) |
| — | [LAB-013](items/LAB-013.md) | Lab script fixes found during Phase 3 (Narrator, LAB-004 isolation, foreground) | — | Done (#77) |
| — | [DOC-02](items/DOC-02.md) | README brought up to date with Phases 2 and 3 (owner 2026-12-11) | DOC-01 | Done (#71) |

**Phase 3 exit:** LAB-012 passes twice, and the owner approves the editor design (DES-01).

Closed by [GOV-11](items/GOV-11.md) (#78).

## Phase 4: preview (authorized 2026-12-12)

Goal: the MSI, installer tests, the manual update notice and benchmarks, then a preview release.
Plan and owner decisions (OD-02 HostsPolice, OD-11, OD-21, OD-22): [PLAN-04](items/PLAN-04.md). The
installer is written only after its ADR (INS-00) is Accepted.

| Order | ID | Title | Depends on | Status |
|---|---|---|---|---|
| 1 | [PLAN-04](items/PLAN-04.md) | Phase 4 plan | GOV-11 | Done (owner approved 2026-12-12) |
| 2 | [FX-25](items/FX-25.md) | MSI tooling on this toolchain | OD-11 | In review (WiX v6 + Util) |
| 3 | [INS-00](items/INS-00.md) | Installer ADR ([ADR-0025](../docs/adr/0025-installer.md)) | FX-25, OD-02 | In review (ADR-0025 Accepted 2026-12-12) |
| 4 | [INS-01](items/INS-01.md) | MSI build | INS-00 Accepted | In review |
| 5 | [LAB-014](items/LAB-014.md) | Installer run on the lab | INS-01 | In review (PASS ×3) |
| 6 | [CI-03](items/CI-03.md) | Install smoke on GitHub's Windows runner | INS-01 | In review |
| 7 | [UPD-00](items/UPD-00.md) | Manual update notice | OD-21 | In review (lab PASS) |
| 8 | [BEN-01](items/BEN-01.md) | Benchmarks | INS-01 | In review |
| 9 | [REL-01](items/REL-01.md) | Preview release | LAB-014, BEN-01, OD-22 | Done ([v0.1.0](https://github.com/Division-x/HostsPolice/releases/tag/v0.1.0), 2026-12-13) |
| 10 | [LAB-015](items/LAB-015.md) | Phase 4 exit run | all Phase 4 items | In review |
| — | [REL-02](items/REL-02.md) | Automatic release on every push to `main` ([ADR-0029](../docs/adr/0029-automatic-release-on-main.md), OD-24) | REL-01 | Done (ADR-0029 Accepted 2026-12-13) |
| — | [REL-03](items/REL-03.md) | The preview is downloadable without asking; merging releases by itself | REL-02 | In review |
| — | [INS-04](items/INS-04.md) | Start the tray app after install; app icon in Start and Installed apps ([ADR-0030](../docs/adr/0030-launch-after-install-and-app-icon.md)) | INS-01 | In review (ADR-0030 Accepted 2026-12-13; lab PASS) |
| — | [INS-05](items/INS-05.md) | Installer option "Start HostsPolice at sign-in, for every user" ([ADR-0031](../docs/adr/0031-opt-in-start-at-sign-in.md), OD-25) | INS-04 | In review (ADR-0031 Accepted 2026-12-13; lab PASS ×2) |
| — | [UPD-01](items/UPD-01.md) | Signed update from the tray menu ([ADR-0032](../docs/adr/0032-signed-update.md), OD-26) | UPD-00, REL-02 | In progress (ADR-0032 Proposed) |
| — | [AGT-06](items/AGT-06.md) | Show the product name HostsPolice in the agent | INS-00 | In review |
| — | [INS-02](items/INS-02.md) | Installer service name is `hostspd-detector` ([ADR-0026](../docs/adr/0026-installer-service-name.md)); found by LAB-014's preparation | INS-01, CI-03 | In review (ADR-0026 Accepted 2026-12-12) |
| — | [INS-03](items/INS-03.md) | Running agents keep the old version after an upgrade; found by LAB-014 | LAB-014 | In review (LAB-014 run14 PASS) |

**Phase 4 exit:** LAB-015 passes twice, and the owner publishes the preview by merging `dev` into `main` (REL-01, REL-02).

## Later: product validation (Phase 3+)

Candidates only, listed so they are not forgotten. Each becomes a full item when its phase is planned:
Modern Standby behaviour of the agent, hosts writer
safety (ReplaceFileW, ACL/attributes, reparse points, Defender HostsFileHijack; F-32..F-35), event
loss and saturation behaviour, LLMNR/mDNS/NetBIOS classification, resource benchmarks (F-40),
installer per-user vs per-machine (T-01).
Editor, installer and updater work is **not** scheduled in Phase 2.
