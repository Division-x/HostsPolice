# FX-25: MSI tooling on this toolchain

| Field | Value |
|---|---|
| Backlog item | [backlog/items/FX-25.md](../../backlog/items/FX-25.md) |
| Question | Which tool builds a per-machine MSI whose service gets ADR-0016's identity and recovery and whose folder gets an admin-only DACL, from CI and on the lab, under terms this project can accept? |
| Candidates | WiX Toolset v6.0.2 (.NET tool) with `WixToolset.Util.wixext` 6.0.2; msitools `wixl` 0.106 (LGPL, builds on Linux) |
| Related | OD-11 (owner, 2026-12-12: the agent decides on this evidence), ADR-0016, ADR-0023 rule 1, F-47 |
| Git commit | first line of each `raw/run*/log.txt` |
| Windows | Lab: Windows 11 Home 26H2, build 26300.10251. CI: GitHub `windows-2025-vs2026` image 20261207.335.1 |
| Date / operator | 2026-12-12 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/run.sh`](procedure/run.sh) |

## Procedure
- One throwaway package, two sources with the same content: one file
  (`hostspd-service.exe`), one service (`hostspd-fx25`), per-machine.
  - [`procedure/wix.wxs`](procedure/wix.wxs) for WiX.
  - [`procedure/wixl-min.wxs`](procedure/wixl-min.wxs) for wixl.
- The service is set up as ADR-0016 says and the battery does by hand:
  - `NT AUTHORITY\LocalService`, own process;
  - unrestricted service SID;
  - required privilege `SeChangeNotifyPrivilege`;
  - restart on the first two failures.
- The install folder gets an explicit, protected SDDL: SYSTEM and Administrators full control,
  Users read and execute.
- wixl ran in a Fedora container (`dnf install msitools`); output in [`raw/wixl/`](raw/wixl/build.txt).
- WiX ran on the lab with [`procedure/run.sh`](procedure/run.sh):
  - take the lock;
  - install WiX as a local .NET tool;
  - build twice and compare the hashes and the decompiled tables;
  - `msiexec /i /qn`;
  - read the service with `sc qc`, `qsidtype`, `qprivs` and `qfailure`, and the folder's DACL;
  - `msiexec /x /qn`;
  - remove everything and compare the state.
- WiX also ran once on GitHub's Windows runner, from a temporary workflow removed in the same PR (run 48953633998; the run was deleted afterwards with its commit, the log is kept here)
  ([`raw/ci/`](raw/ci/run-48953633998.txt)).

## Results

| Case | wixl 0.106 | WiX v6.0.2 |
|---|---|---|
| Unrestricted SID and required privilege (`MsiServiceConfig`, Windows Installer 5) | **not supported**: `unhandled child ServiceInstall node ServiceConfig` | applied (run2, run3: `NO_RESTRINGIDO`, `SeChangeNotifyPrivilege`) |
| Recovery through MSI's own `MsiServiceConfigFailureActions` | **not supported** | **fails**: `Error: 5. Failed to change current configuration of failure action`, Error 1939, install rolled back with 1603 (run1). WiX warns WIX1149, quoting the SDK: "not [work] as expected" |
| Recovery through `util:ServiceConfig` (custom action) | — | applied: restart after 5 s, twice, reset after 1 day (run2, run3) |
| Explicit folder DACL (`PermissionEx` SDDL, `MsiLockPermissionsEx`) | **not supported** (`Permission` neither) | applied: `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`, inheritance off |
| Uninstall leaves nothing | — | service and folder gone, `msiexec` exit 0 (run2, run3) |
| Two builds, same input | different bytes, even with a fixed ProductCode and `SOURCE_DATE_EPOCH` | different bytes. Tables identical (decompiled diff 0) once the ProductCode is fixed in the source (run3, CI); the summary stream (package code, times) differs |
| Size | 258 KB (no service config) | 228 KB native only; 644 KB with the Util extension's custom action DLL |
| Builds in CI | yes (Linux) | yes (GitHub Windows runner, .NET SDK already there) |
| License | GPL-2.0+/LGPL-2.1+, no fee | source MS-RL. The v6 binaries carry the Open Source Maintenance Fee EULA: "users of this package who generate revenue must pay" ([NuGet](https://www.nuget.org/packages/WixToolset.Sdk/6.0.2)). v7's EULA v1.1 exempts users under US$10,000 a year, but must be accepted explicitly ([license](https://feed.nuget.org/packages/WixToolset.Versioning/7.0.0/License)) |

Each lab run restored the state (`state-before.json` equals `state-after.json`) and released the
lock. Only the relevant lines of the msiexec logs are kept (`install-excerpt.txt`): the full logs
name the machine and its accounts.

## Verdict
**WiX v6 with the Util extension** (OD-11, decided by the agent as the owner delegated):
- It is the only candidate that gives the service ADR-0016's identity and recovery and gives the
  folder an admin-only DACL, from CI and on the lab.
- wixl cannot express either without custom actions it does not support.

Consequences for INS-00 and INS-01:
- Recovery goes through `util:ServiceConfig`, not `ServiceConfigFailureActions`. The SID type and
  privileges can stay native (`ServiceConfig`).
- Reproducibility means **identical tables**, checked by decompiling and comparing; the bytes are
  not reproducible. The ProductCode is fixed per version in the source, not `*`.
- The project earns no revenue, so v6's fee does not apply to building our MSI. A company that
  rebuilds the MSI from source with WiX's binaries falls under WiX's EULA, not ours: INS-00 says so.
- v7 changes the terms and needs an explicit acceptance, which only the owner gives. We stay on 6.0.x.
- The agent's writer path `<ProgramFiles>\hostspd\` (ADR-0023) and the name HostsPolice (OD-02)
  meet in INS-00: either the install folder stays `hostspd`, or ADR-0023 is superseded.

## Limitations
- One lab, one build. The service was registered but not started: its start is the battery's and
  LAB-014's job.
- Only wixl was compared. Commercial tools were not considered (cost, closed source).
