# Architecture decision records

An ADR records one decision, why it was taken, and what would reopen it. Use [template.md](template.md).

## Statuses

| Status | Meaning |
|---|---|
| **Proposed** | Under discussion. **Not** authorization to implement. |
| **Conditional** | Direction chosen for experiments; becomes Accepted only when its *Validation requirements* are met by recorded evidence. Names its experiments. |
| **Accepted** | Approved decision. Binding. Requires the project owner's approval. |
| **Rejected** | Considered and refused; kept for the record. |
| **Superseded** | Replaced by a later ADR named in *Superseded by*. |

Rules:

- An Accepted ADR's text is never edited, except its *Status* and *Superseded by* lines. To
  change it, write a new ADR that supersedes it.
- Nothing becomes Accepted on the strength of research reports, or of one experiment on one
  Windows build (ADR-0015).
- An ADR that changes architecture, privileges, dependencies or the evidence model needs the
  owner's review (`.github/CODEOWNERS` once owners are configured).
- Numbering is sequential; never reuse a number.

## Index

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-rust.md) | Rust is the implementation language | **Accepted** (owner requirement P-02) |
| [0002](0002-repository-governance.md) | Repository governance: AGENTS.md contract, trunk-based `main`, CI + human review of critical paths | **Accepted** (owner, 2026-12-06) |
| [0003](0003-feasibility-gates.md) | Feasibility gates GATE-001..005 decide whether the product proceeds | Superseded by 0015 |
| [0004](0004-detection-evidence-model.md) | Evidence model: Confirmed (S1/S2 signals, validated build, provenance, attribution, no loss) / Inferred / Unknown | **Accepted** (owner, 2026-12-06) |
| [0005](0005-candidate-detection-mechanism-etw.md) | Detection source: real-time ETW `Microsoft-Windows-DNS-Client` | **Accepted** (owner, 2026-12-06) |
| [0006](0006-user-attribution.md) | User and session attribution: 3006 extended data, PID + name + type binding, provenance | **Accepted** (owner, 2026-12-06) |
| [0007](0007-process-architecture.md) | Process architecture: undecided between A1/A2/A3 | Superseded by 0016 |
| [0008](0008-windows-privileges.md) | Windows privilege model | Superseded by 0016 |
| [0009](0009-testing-strategy.md) | Testing strategy, honest reporting, lab gate for desktop and external PRs | Superseded by 0017 |
| [0010](0010-dependency-policy.md) | Dependency and supply-chain policy | **Accepted** (owner, 2026-12-06) |
| [0011](0011-workspace-layout.md) | Workspace layout: platform-independent core, isolated FFI, PoC crates apart | **Accepted** (owner, 2026-12-06) |
| [0012](0012-privacy.md) | Privacy: memory-only history, no sensitive data in logs/telemetry | **Accepted** (owner, 2026-12-06) |
| [0013](0013-release-and-update-security.md) | Release and update security | Proposed |
| [0014](0014-supported-windows-builds.md) | Supported Windows builds and the validation matrix | Accepted (OD-06: 26H2 only) |
| [0015](0015-feasibility-gates-budget.md) | Feasibility gates judged against the owner-approved OD-08 budget; evidence per release | **Accepted** (owner, 2026-12-05) |
| [0016](0016-process-architecture-and-service-identity.md) | A3: LocalService detector service (unrestricted SID, one privilege) + per-session agent + per-operation elevated writer | **Accepted** (owner, 2026-12-06; FX-14 done, results in SVC-01) |
| [0017](0017-testing-strategy-battery-scope.md) | Testing strategy (supersedes 0009): lab battery only for Windows-facing changes, decided by `scripts/check_platform_independent.py` | **Accepted** (owner, 2026-12-07) |
| [0018](0018-etw-binding.md) | ETW binding: own bindings on `windows-sys` 0.59.0, loss from `RT_LostEvent` + session counters; no `ferrisetw` | **Accepted** (owner, 2026-12-07) |
| [0019](0019-desktop-ui-binding.md) | Desktop UI binding: Slint 1.19.1 with its software renderer, tray and window styles in `hostspd-win::ui` | **Accepted** (owner, 2026-12-08) |
| [0020](0020-agent-service-protocol.md) | Agent–service protocol: version, kind and length frames, one protocol version, per-kind size limits, strict decoding, no identity on the wire; module `hostspd_core::ipc` | **Accepted** (owner, 2026-12-09) |
| [0021](0021-agent-lint-and-tray-window.md) | Agent crate `unsafe` lint (`deny`, one `allow` on the generated Slint code) and the tray icon on a hidden top-level window; amends two sentences of ADR-0019 | **Accepted** (owner, 2026-12-09) |
| [0022](0022-agent-settings.md) | Agent settings: strict `settings.ini` in `%APPDATA%` (no new crate), native default toasts through `windows` 0.62.2 (already in the tree) with an HKCU AUMID, start at sign-in by the agent's own `Run` value | **Accepted** (owner, 2026-12-09) |
| [0023](0023-hosts-writer.md) | Hosts writer: `hostspd-writer.exe` in an admin-only folder checked by the agent before every UAC elevation; content over a mutually PID-checked pipe; `Save`/`ListBackups`/`Restore` with typed results; hash under the handle, backup, `ReplaceFileW` + descriptor written back, verify, `ipconfig /flushdns`, 5 s watch window; backups in `ProgramData\hostspd\backups` (last 20) | **Accepted** (owner, 2026-12-10) |
| [0024](0024-writer-descriptor-write-back.md) | Writer descriptor write-back with `SetKernelObjectSecurity`, the descriptor as read; amends one phrase of ADR-0023 rule 4 step 7 (`SetSecurityInfo` adds `AI`, C-54) | **Accepted** (owner, 2026-12-11) |
| [0025](0025-installer.md) | Installer: per-machine MSI built with WiX v6 (Util extension for recovery), visible name HostsPolice, internal names `hostspd` | **Accepted** (owner, 2026-12-12) |
| [0026](0026-installer-service-name.md) | Installer service name is `hostspd-detector`, the name the code and pipe use (amends ADR-0025 §3 and §5) | **Accepted** (owner, 2026-12-12) |
| [0027](0027-agent-restart-on-upgrade.md) | The agent restarts itself when its executable is replaced (upgrade), and exits when it is gone (uninstall) | Accepted (2026-12-12) |
| [0028](0028-update-notice.md) | Update notice: the agent asks GitHub's releases API at most once a day, shows a link, downloads nothing; off switch | Accepted (2026-12-12) |
| [0029](0029-automatic-release-on-main.md) | Automatic release on every push to `main`: CI sets the version, tags and publishes; no manual steps (supersedes one sentence each of ADR-0025 §1 and §2) | **Accepted** (owner, 2026-12-13) |
| [0030](0030-launch-after-install-and-app-icon.md) | The MSI starts the tray app after an interactive first install, through the user's shell, never elevated; app icon on the shortcut and in Installed apps (supersedes ADR-0025 §6 first bullet) | **Accepted** (owner, 2026-12-13) |
| [0031](0031-opt-in-start-at-sign-in.md) | The installer offers "Start HostsPolice at sign-in, for every user", off by default, through Active Setup into each user's own switch (supersedes ADR-0025 §6 second bullet) | **Accepted** (owner, 2026-12-13) |
| [0032](0032-signed-update.md) | Signed update from the tray menu: the release job signs the MSI (ECDSA P-256, project key), the agent downloads on "Update", the elevated writer verifies and starts msiexec (supersedes ADR-0028 §4 last sentence and §6; amends ADR-0023 §3) | Proposed |
