# Backlog (local, until GitHub Issues exist)

One file per item in `items/`. Claim an item by setting `Owner` and `Status: In progress` in the
first commit of your branch (`AGENTS.md`). Statuses: **Ready**, **Blocked** (by dependency or
owner decision), **In progress**, **In review**, **Done**, **Cancelled** (with reason).

An item is **eligible** when it is Ready and all its dependencies are Done.
Ordering: cheapest way to kill uncertainty first. FX-04 (collisions) can end the project, so
everything is arranged to reach it as early as possible.

## Phase 0: feasibility (authorized scope)

| Order | ID | Title | Depends on | Status |
|---|---|---|---|---|
| 1 | [FX-01](items/FX-01.md) | DNS-Client provider schema inventory (read-only) | — | In review (Division-x) |
| 2 | [LAB-001](items/LAB-001.md) | Lab access hardening and recovery validation | — | Blocked (owner: token rotation, reboot window) |
| 3 | [LAB-002](items/LAB-002.md) | Lab provisioning: native Rust toolchain and test identities | — | In progress (Division-x): toolchain done, test identities not created |
| 4 | [LAB-003](items/LAB-003.md) | Independent ground truth: controlled DNS zone and capture | — | In review (Division-x): minimal variant, no packet capture |
| 5 | [FX-07](items/FX-07.md) | Privileges needed to consume the provider | FX-01 | Done |
| 6 | [FX-02](items/FX-02.md) | Discovery capture: hosts vs DNS, cold and warm cache | FX-01, LAB-003* | In review (Division-x) |
| 7 | [FX-03](items/FX-03.md) | Does the resolver cache record origin? | FX-02 | Done |
| 8 | [FX-04](items/FX-04.md) | Deliberate hostname/IP collisions (decisive for GATE-001) | FX-02, LAB-003 | In review (Division-x): signal survives collisions for dual-family/bypass requests |
| 9 | [FX-05](items/FX-05.md) | Request↔result correlation | FX-02 | Done |
| 10 | [FX-06](items/FX-06.md) | User, session and process attribution and isolation | FX-05, LAB-002 | Done |
| 11 | [FX-08](items/FX-08.md) | Passivity and non-interference | FX-07, LAB-003 | Done |
| 12 | [FX-09](items/FX-09.md) | Client coverage: APIs, runtimes, browsers, DoH | FX-02 | Done |
| 13 | [FX-10](items/FX-10.md) | Build compatibility matrix | FX-04, OD-06 | Done (matrix = 26H2 only) |
| 13b | [FX-11](items/FX-11.md) | OD-08 budget verification on 26H2 | FX-02, FX-08, OD-08 | Done (all OD-08 metrics met) |
| 14 | [FEAS-001](items/FEAS-001.md) | Feasibility decision record | all FX, OD-01 (decided), OD-08 | Draft: not NO-GO, formally INDETERMINATE (owner approval pending) |
| 15 | [POC-01](items/POC-01.md) | End-to-end PoC monitor (tray) | FX-02, FX-04 | In review (Division-x), owner-requested |
| 16 | [GOV-01](items/GOV-01.md) | Document stacked PRs for dependent items | — | Done |
| 17 | [GOV-02](items/GOV-02.md) | No third-party project names in the public repository | — | In progress (Division-x) |

\* FX-02 may run its hosts-only/NXDOMAIN scenarios before LAB-003. DNS-side scenarios need LAB-003.

## Later: product validation (NOT authorized before GO; not yet tasks)

Candidates only, listed so they are not forgotten. Each becomes a full item after FEAS-001 = GO:
session/power transitions and Modern Standby (F-21), DND detection (F-17, T-03), hosts writer
safety (ReplaceFileW, ACL/attributes, reparse points, Defender HostsFileHijack; F-32..F-35), event
loss and saturation behaviour, LLMNR/mDNS/NetBIOS classification, resource benchmarks (F-40),
installer per-user vs per-machine (T-01), toast notifications with AppUserModelID (F-11).
Editor, tray, installer and updater work is **not** scheduled before the gate.
