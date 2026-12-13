# Requirements

**Authoritative product specification.** Owner-confirmed requirements below override every
research report, ADR proposal and agent opinion. Changing a requirement needs the owner's
explicit approval, recorded in this file's Git history (PR approved by the owner).

Status legend: **Confirmed** (owner), **Proposed** (from research, not approved), **Open**
(needs an owner decision, see the last section).

## 1. Product

| ID | Requirement | Status |
|---|---|---|
| P-01 | Independent open-source Windows utility | Confirmed |
| P-02 | Written in Rust | Confirmed (ADR-0001) |
| P-03 | **Windows 11 26H2, x64 only** | Decided (OD-06, owner 2026-12-05; [ADR-0014](adr/0014-supported-windows-builds.md)) |
| P-04 | Extremely lightweight | Confirmed (budgets by benchmark, F-40) |
| P-05 | Resident in the system tray | Confirmed |
| P-06 | English and Spanish | Confirmed |
| P-07 | Distributed as an MSI installer | Confirmed |
| P-08 | Main purpose: detect resolutions originating from the Windows `hosts` file | Confirmed |
| P-09 | Name and license | License: **GPL-3.0** (OD-03 decided 2026-12-05). Name: **HostsPolice** (OD-02 decided 2026-12-12) |
| P-10 | Architecture, detection mechanism, crate layout, OS APIs | **Not approved** |

## 2. Non-negotiable requirements (elimination criteria)

| ID | Requirement | Gate |
|---|---|---|
| R-01 | At least one reliable mechanism must confirm hosts-file provenance for a concrete resolution | GATE-001 |
| R-02 | Inference-only detection is insufficient to justify the product | GATE-001 |
| R-03 | Events that cannot be reliably attributed to the current user are discarded | GATE-002 |
| R-04 | Monitoring is passive | GATE-003 |
| R-05 | The monitor performs no additional DNS queries | GATE-003 |
| R-06 | IPv4 and IPv6 are supported | GATE-005 |
| R-07 | The application must not interfere with system connectivity | GATE-003 |
| R-08 | Detection history remains exclusively in memory | GATE-004 |
| R-09 | Privileged operations are isolated | GATE-004 |
| R-10 | If the elimination criteria cannot be satisfied, the product does not proceed | all |

Gates (names shared with the research inputs; decision rules in ADR-0015):

- **GATE-001 Verifiable provenance** — R-01, R-02.
- **GATE-002 User attribution** — R-03.
- **GATE-003 Passive monitoring** — R-04, R-05, R-07.
- **GATE-004 Security** — R-08, R-09.
- **GATE-005 Platform** — P-03, R-06.

Interpretation adopted for R-05 (Proposed, conservative, from LLM-01 §B): the monitor calls **no**
name-resolution API at all, including cache-only queries.

## 3. Other confirmed requirements

### Detection and evidence
| ID | Requirement |
|---|---|
| F-01 | Notify localhost, loopback and null addresses (127.0.0.0/8, ::1, 0.0.0.0, ::) |
| F-02 | Detect hosts-file modifications independently of resolutions |
| F-03 | Process identification desirable, not mandatory in the UI |
| F-04 | Distinguish confirmed detections from inferred detections |

### Notifications
| ID | Requirement |
|---|---|
| F-10 | Start automatically at user login |
| F-11 | Custom popup by default; native Windows notifications as an alternative |
| F-12 | One visible popup at a time |
| F-13 | Aggregate notifications by hostname, with occurrence counts |
| F-14 | Popup stays until manually dismissed; a dismissed alert may reappear on the next resolution |
| F-15 | Per-hostname mute for 5, 15, 30 or 60 minutes, or for the monitoring session |
| F-16 | Global mute from the tray |
| F-17 | Respect Do Not Disturb |
| F-18 | Optional sound |
| F-19 | No permanent exclusions |
| F-20 | History of at most 100 events |
| F-21 | Mutes reset on: user login/logout, workstation lock, suspension, hibernation, application restart, monitoring service restart, shutdown, reboot |

### Settings and hosts editor
| ID | Requirement |
|---|---|
| F-30 | Native settings window |
| F-31 | Persistent configuration in AppData |
| F-32 | Validated tabular hosts editor |
| F-33 | Automatic backup before saving |
| F-34 | Automatic DNS cache flush after a successful edit |
| F-35 | Confirmation before overwriting concurrent external modifications |

### Installation, updates, privacy
| ID | Requirement |
|---|---|
| F-40 | Resource budgets are determined through benchmarking (no model-generated number is a requirement) |
| F-41 | Administrative privileges acceptable during installation |
| F-42 | A Windows service is acceptable if justified |
| F-43 | Per-user installation when possible |
| F-44 | Automatic update checks |
| F-45 | Download and installation after user confirmation |
| F-46 | Cryptographic package signing planned for the stable release |
| F-47 | Authenticode not required initially |
| F-48 | Opt-in telemetry from v1.0, disabled by default |
| F-49 | Manual, anonymized diagnostic export |

## 4. Known tensions between requirements (need owner decisions)

| ID | Tension |
|---|---|
| T-01 | F-43 (per-user install) vs a Windows service (F-42): a service requires a per-machine MSI. **Resolved by OD-07 (2026-12-06): per-machine accepted.** |
| T-02 | F-45 (install after confirmation) before v1.0 vs F-46 (signing only for stable) and the "no unauthenticated privileged updates" invariant. Decided by OD-05. |
| T-03 | F-17 (respect DND): research reports no documented API for the Windows 11 Do Not Disturb state (LLM-01 §L). Needs a product-validation experiment after GO. **Decided 2026-12-08 (owner), from [FX-18](../experiments/FX-18/README.md): documented signals only.** The custom popup stays quiet during a focus session (`FocusSessionManager`) and while `SHQueryUserNotificationState` reports full-screen or presentation; Do Not Disturb turned on by hand is not detected, and the settings window says so and points to native notifications, which Windows holds back under DND. No undocumented DND signal. |
| T-04 | R-01 vs "documented" mechanism: if the only provenance signal is undocumented but validated per build, does it satisfy R-01? **Resolved by OD-01 (2026-12-05): yes, with sufficient evidence.** |

## 5. Feasibility budget (OD-08, approved by the owner 2026-12-05)

Measured per supported build (Windows 11 26H2). The owner accepts some overhead beyond these
values if a measurement needs it; any such case is recorded in FEAS-001, never silently.

| Metric | Budget |
|---|---|
| False `Confirmed` | 0 in ≥ 2,000 negatives per build, ≥ 500 of them same-name/same-IP collisions |
| Recall of `Confirmed` on dual-family / bypass-cache requests | ≥ 95 % |
| Resolutions failed because of the monitor | 0 |
| Added latency per cached resolution (p50) | ≤ +50 µs |
| Throughput at synthetic saturation | recorded, no threshold |
| Monitor memory (working set) | ≤ 15 MB |
| Detection-to-report latency (P95) | ≤ 500 ms |
| Monitor CPU while idle | < 1 % of one core |
| Soak | 24 h without growth in memory or handles and without a crash. Done once (FX-11). **Owner decision 2026-12-07:** no further 24 h test runs, ever; later changes are checked under load instead (SVC-01: 100,000 resolutions, no growth, no crash) |

Other research numbers (MSI size, queue limits, mute counts) are out of Phase 0 and stay
proposals in `docs/research/consolidated.md` §8.

## 6. Open owner decisions

| ID | Decision | Blocks |
|---|---|---|
| OD-01 | May an undocumented but per-build-validated ETW signal ground `Confirmed`? **Decided 2026-12-05 (owner): yes**, provided there is sufficient evidence that the signal means what we claim. **Confirmed by the owner 2026-12-06:** "sufficient" = the FX-02/FX-04/FX-11 protocol run on that exact build against independent ground truth, with zero false `Confirmed`; numeric trial counts remain OD-08 | — |
| OD-02 | Product name. **Decided 2026-12-12 (owner): HostsPolice** (installer, service display name, install folder, window titles; internal names per INS-00) | — |
| OD-03 | License: **decided, GPL-3.0** (2026-12-05) | — |
| OD-04 | Reviewer model. **Decided 2026-12-05 (owner):** agents use the owner's account; the owner merging a PR is the human review, with protected branches and required CI as the barrier. A separate agent identity with enforced code-owner review will come as a new ADR when needed (expected at GO) | — |
| OD-05 | Pre-v1.0 update policy (T-02) | Updater design (post-GO) |
| OD-06 | Supported builds. **Decided 2026-12-05 (owner): Windows 11 26H2 x64 only** (ADR-0014) | — |
| OD-07 | Per-machine MSI acceptable if a service is required (T-01). **Decided 2026-12-06 (owner): yes**; per-machine also suits corporate deployment (Group Policy / AD) | — |
| OD-08 | Numerical thresholds. **Decided 2026-12-05 (owner):** the budget in §5 is approved, and the owner accepts some overhead beyond it if a measurement needs it | — |
| OD-09 | Phase 0 time box | Planning |
| OD-10 | RDP disconnect/reconnect: does it end the monitoring session? | Post-GO session design |
| OD-11 | MSI tooling. **Decided 2026-12-12 (owner):** FX-25 tests WiX v6 (and its Open Source Maintenance Fee terms) against one alternative; the agent chooses on that evidence and records it. **Chosen 2026-12-12 (FX-25): WiX v6.0.x with the Util extension** | — |
| OD-14 | Agent resource budget (P-04, F-40): working set and idle CPU of the per-session agent. Set by the owner from DEP-02's measurements. **Decided 2026-12-08 (owner): at most 128 MB of memory and at most 3 % idle CPU, the lower the better** (DEP-02 measured 16 MB working set and 0 % idle CPU with Slint, ADR-0019) | AGT-01, LAB-007 |
| OD-12 | Restore `windows-lab` MCP authentication (Bearer token). **Addressed 2026-12-05:** the 401 came from sessions started without `WINLAB_MCP_TOKEN`; `scripts/lab/winlab.sh` fetches the current token per session, supervises the tunnel and rotates the token with rollback (owner to run `install-tunnel` and `rotate`) | — |
| OD-15 | Where the writer runs from before the installer. **Decided 2026-12-10 (owner):** from an admin-only folder (`Program Files\hostspd\`, created by hand on the lab); the agent refuses to elevate a writer outside a protected folder; users get the editor with the Phase 4 MSI | WRT-00 |
| OD-16 | Backups. **Decided 2026-12-10 (owner):** `%ProgramData%\hostspd\backups\`, Administrators and SYSTEM only, the last 20 kept, written and flushed before every replace | WRT-00 |
| OD-17 | Restore from the UI. **Decided 2026-12-10 (owner):** a backups list in the editor that restores through the writer with the same hash check as a save | DES-01, AGT-04 |
| OD-18 | Standard users. **Decided 2026-12-10 (owner):** they can view and edit; saving asks for an administrator's credentials (UAC) | FX-22, DES-01 |
| OD-19 | Editor scope beyond F-32. **Decided 2026-12-10 (owner):** enable/disable an entry by commenting it out and a filter by name; no import, no bulk operations, no "disabled" state outside the file | DES-01 |
| OD-20 | F-34 and security invariant 1. **Decided 2026-12-10 (owner):** invariant 1 binds the monitor; the writer flushes the DNS cache once, after a user's successful save (F-34), and that is the product's only resolver effect | FX-23, WRT-00 |
| OD-21 | Update notice in Phase 4. **Decided 2026-12-12 (owner):** at most one request a day to the public GitHub releases API; a notice with a link; nothing downloaded or run; an off switch in settings | UPD-00 |
| OD-22 | Preview distribution. **Decided 2026-12-12 (owner):** GitHub pre-release, unsigned (F-47) with SHA-256, marked preview, no upgrade promise beyond the next preview | REL-01 |
| OD-23 | Budgets from BEN-01 (P-04, F-40). **Decided 2026-12-13 (owner):** OD-08 and OD-14 stay as they are; added: the editor opens in at most 500 ms, the writer uses at most 32 MB of working set, and the MSI installs in at most 30 s (BEN-01 measured 31–120 ms, 10.5 MB and about 2 s on build 26300.10251) | LAB-015 |
| OD-24 | Release process. **Decided 2026-12-13 (owner):** merging `dev` into `main` releases by itself: version, tag, build and GitHub release, no manual steps (ADR-0029) | REL-02 |
| OD-25 | Always-on tray app. **Decided 2026-12-13 (owner):** a checkbox in the installer, "Start HostsPolice at sign-in, for every user", off by default; each user can still turn it off (ADR-0031) | INS-05 |
| OD-26 | Self-update. **Decided 2026-12-13 (owner):** an **Update** button in the tray menu downloads, verifies and installs the new release; no manual MSI per release. Brings Phase 5's signed updates forward (ADR-0032) | UPD-01 |
