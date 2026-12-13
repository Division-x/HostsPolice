# ADR-0025: Installer: per-machine MSI built with WiX v6

- **Status:** Accepted (owner, 2026-12-12)
- **Date:** 2026-12-12
- **Decision owner:** project owner (Accepted needs the project owner)
- **Related requirements:** P-07, P-09, F-41..F-43, F-46, F-47, T-01, OD-02, OD-07, OD-11, OD-22
- **Related experiments / work items:** FX-25, INS-00, INS-01, CI-03, LAB-014
- **Supersedes:** —
- **Superseded by:** —

## Context
Phase 4 ships the product as an MSI (P-07). Each of the three binaries has an Accepted ADR:
- `hostspd-service`: identity and recovery in ADR-0016.
- `hostspd-agent`: its start at sign-in is the user's own switch (ADR-0022 §3).
- `hostspd-writer`: lives in an admin-only folder the agent checks before every elevation
  (ADR-0023 §1, OD-15).

Until now the lab set all of this up by hand.

Decisions already taken:
- per-machine install (OD-07, T-01);
- the product name **HostsPolice** (OD-02);
- unsigned until the stable release, with a published SHA-256 (F-47, OD-22).

FX-25 (C-57) chose the tool and found three limits:
- **WiX v6.0.x with the Util extension.** wixl cannot express the service or the folder DACL.
- **Recovery needs the Util extension.** MSI's own `MsiServiceConfigFailureActions` fails on 26H2
  with error 5.
- **Reproducible tables, not bytes.** Two builds give identical tables but different bytes (the
  summary stream).

## Decision

### 1. Tool and build
- WiX **6.0.x** (`wix` .NET tool) with `WixToolset.Util.wixext` of the same version, pinned in
  `.config/dotnet-tools.json`. A move to WiX v7 needs the owner, who would accept v7's EULA.
- The MSI is built only by CI, on GitHub's Windows runner, from a tag. A build from any other path
  is not a release.
- Release artefacts: the MSI, its SHA-256, and a dump of its tables. Two CI builds of the same tag
  must give identical tables (FX-25), and CI checks this. Byte reproducibility is not claimed
  (ADR-0010 rule 7).
- **ADR-0010 review:** WiX is a build tool, not linked into any binary.
  - Source license: MS-RL. The binaries carry the Open Source Maintenance Fee EULA: a fee for users
    who generate revenue. This project generates none.
  - Anyone who rebuilds the MSI with WiX's binaries is bound by WiX's EULA, not by ours.
    `README.md` says so.
  - It is downloaded from nuget.org at the pinned version. CI checks each `.nupkg` against a
    SHA-256 committed next to the manifest.

### 2. Package
- Per-machine, x64, Windows Installer 5. Installing asks for administrator approval (UAC; F-41).
- `UpgradeCode` is fixed for the product's life. `ProductCode` is fixed per version in the source
  (never `*`), so the tables reproduce. Every version is a major upgrade: no patches, no minor
  upgrades, and a downgrade is refused.
- Unsigned (F-47). Its SHA-256 is published with the release (OD-22).
- No custom actions other than the Util extension's service configuration. No scripts, no network,
  no write to `hosts`.

### 3. Names (OD-02)
- What the user sees says **HostsPolice**:
  - Installed apps (Add/Remove Programs);
  - the Start menu shortcut;
  - the service's display name, "HostsPolice detector", and its description;
  - the window titles, tray tooltip and notification name (changed in the agent: AGT-06).
- Internal names stay `hostspd`, so no Accepted ADR changes. They are:
  - the binaries;
  - the service name `hostspd`;
  - `C:\Program Files\hostspd\` (ADR-0023 §1: the agent's fixed writer path);
  - `%ProgramData%\hostspd\backups\` (ADR-0023);
  - `%APPDATA%\hostspd\` (ADR-0022);
  - the AUMID `hostspd.agent`.

### 4. Files and folder
- `C:\Program Files\hostspd\`: `hostspd-service.exe`, `hostspd-agent.exe`,
  `hostspd-writer.exe`, `LICENSE`.
- The folder gets an explicit, protected DACL: `O:BAG:SYD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`.
  That is SYSTEM and Administrators full control, Users read and execute, and nothing inherited.
  This passes ADR-0023 §1's protected-path check (FX-25 run2, run3).

### 5. Service (ADR-0016)
- Name `hostspd`, own process, `NT AUTHORITY\LocalService`, automatic start.
- Native `ServiceConfig`: SID type unrestricted, required privileges exactly
  `SeChangeNotifyPrivilege`.
- Recovery through `util:ServiceConfig`: restart after 5 s on the first and second failure,
  nothing on the third, counter reset after one day.
- Started at the end of the install. Stopped and removed on uninstall, and stopped and replaced on
  upgrade.

### 6. Agent
- The MSI does **not** start the agent: the installer runs elevated and outside the user's
  session.
- The MSI registers **no** sign-in entry. Start at sign-in stays the user's switch (ADR-0022 §3),
  and the machine-wide default that ADR-0022 left open is not added.
- The MSI adds one per-machine Start menu shortcut, **HostsPolice**, to `hostspd-agent.exe`.
- On upgrade, Windows Installer's Restart Manager closes running agents. Whether they close cleanly
  in every session is checked by LAB-014. If they do not, a follow-up item handles the
  Restart Manager's messages in the agent.

### 7. Uninstall
- Removes the service, the program folder, the shortcut and the entry in Installed apps.
- Keeps:
  - `hosts`, never touched;
  - `%ProgramData%\hostspd\backups\`: administrators' copies of `hosts`, removed by hand if wanted;
    the release notes say where.
- Cannot reach other users' profiles, so these stay behind, are harmless, and are documented in
  the release notes:
  - a user's `%APPDATA%\hostspd\settings.ini`;
  - their `Run\hostspd-agent` value (Windows lists it as a startup app whose file is missing);
  - their AUMID key.

## Alternatives
- **wixl (msitools):** refused by FX-25. No service SID, privileges, recovery or DACL.
- **MSI's own `ServiceConfigFailureActions`:** fails with error 5 on 26H2 (FX-25 run1).
- **WiX v7:** its terms exempt projects under US$10,000 a year, but need an explicit EULA
  acceptance. It stays on the owner's table; nothing in v7 is needed.
- **`C:\Program Files\HostsPolice\` as the folder:** would match the product name. It would also
  supersede ADR-0023 §1 and move the agent's fixed path, for a folder users rarely open. Not
  chosen: the visible names already say HostsPolice.
- **A machine-wide sign-in entry (HKLM `Run`):** starts the agent for every user without asking.
  A user could only turn it off in Windows' Startup apps, not in the product's own switch.
- **Per-user install (F-43):** impossible with a service (T-01).

## Evidence
- LAB✓: FX-25 runs 1–3 on build 26300.10251 (C-57):
  - native failure actions fail;
  - the Util extension sets recovery;
  - SID type, privileges and the folder SDDL are applied;
  - uninstall leaves nothing.
- LAB✓/CI: FX-25 on GitHub's `windows-2025-vs2026` image: identical tables with a fixed ProductCode.
- DOC: Windows Installer marks `MsiServiceConfigFailureActions` as not working as expected. WiX
  warns WIX1149.
- DOC: the WiX v6 package page says the fee applies to users who generate revenue. v7's EULA v1.1
  sets a US$10,000 exemption and needs an explicit acceptance (FX-25 README).

## Consequences
- One build path (CI from a tag), and a check on every build that the tables still say what this
  ADR says.
- The product name changes only on screen. If the names ever have to match, a later ADR supersedes
  ADR-0023 §1 and this one.
- Users start the agent from Start once, then decide on start at sign-in themselves.
- An uninstall leaves per-user settings and sign-in values behind.

## Security implications
- The program folder's DACL is what ADR-0023 relies on to make the writer's elevation safe (T3).
  The MSI sets it explicitly instead of inheriting it, and LAB-014 runs the agent's check against
  the installed folder.
- An unsigned MSI can be swapped in transit. The published SHA-256 lets a careful user check it.
  Authenticode and signed updates are Phase 5 (F-46, invariant 8).
- The installer runs as SYSTEM through Windows Installer. Its only code beyond the standard
  actions is WiX Util's service-configuration custom action, pinned and hash-checked.

## Validation requirements
- INS-01: CI builds the MSI from a tag and checks the tables against this ADR:
  - folder SDDL;
  - service account, start type, SID type, privileges and recovery;
  - no custom actions beyond the Util ones;
  - no sign-in entry.
  Two builds must give identical tables.
- CI-03: silent install and uninstall on GitHub's runner. The service has §5's configuration, and
  nothing of ours is left at machine level.
- LAB-014:
  - the protected-path check passes on the installed writer;
  - a standard user and an administrator get the tray, the cards and the editor;
  - upgrade and repair behave as §2 and §6 say;
  - uninstall behaves as §7 says;
  - LAB-004 and the battery pass on the installed product.
