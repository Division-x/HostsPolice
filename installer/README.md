# Installer

The HostsPolice MSI, as [ADR-0025](../docs/adr/0025-installer.md) says. CI's `msi` job builds it on
every PR and push and keeps it as the `msi` artefact. A push to `main` is a release: CI sets the
version, then tags and publishes that build ([ADR-0029](../docs/adr/0029-automatic-release-on-main.md)).

| File | Role |
|---|---|
| [`hostspd.wxs`](hostspd.wxs) | The package: folder and its DACL, service, agent shortcut, writer, licence |
| [`product-codes.tsv`](product-codes.tsv) Fixed ProductCodes of early versions; any other version gets UUIDv5(UpgradeCode, version) at release time (ADR-0029). Never change a line |
| [`tools.sha256`](tools.sha256) | SHA-256 of the WiX 6.0.2 and Util extension packages; the build refuses others |
| [`build.ps1`](build.ps1) | Downloads and checks WiX, builds twice, compares the tables, runs the check, writes the SHA-256 |
| [`dump-tables.ps1`](dump-tables.ps1) | Every table as sorted text, through Windows Installer's API (the decompiler drops the DACL row) |
| [`smoke.ps1`](smoke.ps1) | Silent install and uninstall, checked through the registry and the file system (CI-03; also usable on the lab) |
| [`check_msi.py`](check_msi.py) | The ADR-0025, ADR-0030 and ADR-0031 rules over that dump; `--self-test` runs it on [`testdata/tables-good.txt`](testdata/tables-good.txt) (a real CI dump, INS-05) and on 20 forbidden mutations |

Local build on Windows (PowerShell 5.1 or 7, .NET SDK, Python):

```powershell
cargo build --release --locked -p hostspd-service -p hostspd-agent -p hostspd-writer
.\installer\build.ps1 -BinDir target\release -OutDir msi-out
```

Building with WiX's binaries binds you to WiX's own licence terms (its Open Source Maintenance Fee),
not to this project's.

## Silent repair and restarts

A silent repair goes through `/i`, never `/f`. `msiexec /f` calls `MsiReinstallProduct`, which takes
no properties, so `/norestart` and `REBOOT` do not apply. When an agent in another session holds
`hostspd-agent.exe`, such a repair restarts Windows on its own (exit 1641, LAB-014 run12/run13):

```
msiexec /i HostsPolice-<version>-x64.msi REINSTALL=ALL REINSTALLMODE=pecms REBOOT=ReallySuppress /qn
```

That command returns 3010 (restart needed) instead. Agents keep running until their session
ends ([ADR-0027](../docs/adr/0027-agent-restart-on-upgrade.md) §6).
