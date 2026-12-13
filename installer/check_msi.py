#!/usr/bin/env python3
"""Checks an MSI's table dump (installer/dump-tables.ps1) against ADR-0025 and ADR-0030.

Usage: check_msi.py <tables.txt> | --self-test
Exit 0 if every rule holds; 1 with one line per broken rule otherwise.
"""
import sys
from pathlib import Path

UPGRADE_CODE = "{92CA71F8-653F-4F74-BEB2-26DCFA9031DC}"
SDDL = "O:BAG:SYD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)"
FILES = {"hostspd-agent.exe", "hostspd-service.exe", "hostspd-writer.exe", "LICENSE.txt"}
ALLOWED_CA = {"Wix4SchedServiceConfig_X64", "Wix4ExecServiceConfig_X64", "Wix4RollbackServiceConfig_X64", "LaunchAgent"}
# ADR-0030: the one launch, through the user's shell (type 34, exe in a directory, + 192 async no wait).
LAUNCH = {"Type": "226", "Source": "INSTALLFOLDER", "Target": '"[WindowsFolder]explorer.exe" "[#AgentExe]"'}
LAUNCH_WHEN = "NOT Installed AND NOT WIX_UPGRADE_DETECTED"
# ADR-0031: the opt-in start at sign-in, through Active Setup into each user's own Run value.
ACTIVE_SETUP = "SOFTWARE\\Microsoft\\Active Setup\\Installed Components\\{9D0A9865-5DAD-40FC-823D-5D215FE50F87}"
STUB = ('"[System64Folder]reg.exe" add HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run '
        '/v hostspd-agent /t REG_SZ /d "\\"[#AgentExe]\\"" /f')


def parse(text):
    tables, name, cols = {}, None, None
    for line in text.splitlines():
        if line.startswith("## "):
            name, cols = line[3:], None
            tables[name] = []
        elif name is not None and cols is None:
            cols = line.split("\t")
        elif name is not None:
            vals = line.split("\t")
            tables[name].append(dict(zip(cols, vals + [""] * (len(cols) - len(vals)))))
    return tables


def check(tables):
    t = lambda n: tables.get(n, [])  # noqa: E731
    errs = []
    def need(ok, msg):
        if not ok:
            errs.append(msg)

    prop = {r["Property"]: r["Value"] for r in t("Property")}
    need(prop.get("ALLUSERS") == "1", "§2 not per-machine (ALLUSERS != 1)")
    need(prop.get("ProductName") == "HostsPolice", "§3 ProductName is not HostsPolice")
    need(prop.get("UpgradeCode") == UPGRADE_CODE, "§2 UpgradeCode changed")
    need(any(r["Attributes"] == "2" for r in t("Upgrade")), "§2 downgrades not refused")

    dirs = {r["Directory"]: r for r in t("Directory")}
    inst = dirs.get("INSTALLFOLDER", {})
    need(inst.get("Directory_Parent") == "ProgramFiles64Folder" and inst.get("DefaultDir") == "hostspd",
         "§3/§4 install folder is not <ProgramFiles64>\\hostspd")

    locks = t("MsiLockPermissionsEx")
    need(len(locks) == 1 and locks[0]["LockObject"] == "INSTALLFOLDER" and locks[0]["Table"] == "CreateFolder"
         and locks[0]["SDDLText"] == SDDL and not locks[0]["Condition"],
         "§4 folder DACL is not exactly the protected SDDL")
    need(not t("LockPermissions"), "§4 legacy LockPermissions rows present")

    names = {r["FileName"].split("|")[-1] for r in t("File")}
    need(names == FILES, f"§4 files are {sorted(names)}")
    comps = {r["Component"]: r for r in t("Component")}
    need(all(comps.get(r["Component_"], {}).get("Directory_") == "INSTALLFOLDER" for r in t("File")),
         "§4 a file is outside the install folder")

    svc = t("ServiceInstall")
    s = svc[0] if len(svc) == 1 else {}
    need(s.get("Name") == "hostspd-detector" and s.get("ServiceType") == "16" and s.get("StartType") == "2"
         and s.get("StartName") == "NT AUTHORITY\\LocalService" and not s.get("Password"),
         "§5/ADR-0026 service is not hostspd-detector, own process, automatic, LocalService")
    need(s.get("DisplayName") == "HostsPolice detector", "§3 service display name")
    cfg = {(r["Name"], r["ConfigType"], r["Argument"]) for r in t("MsiServiceConfig") if int(r["Event"] or 0) & 1}
    need(cfg == {("hostspd-detector", "5", "1"), ("hostspd-detector", "6", "SeChangeNotifyPrivilege")},
         "§5 SID type / required privileges are not exactly unrestricted + SeChangeNotifyPrivilege")
    need(not t("MsiServiceConfigFailureActions"), "§5 MSI's own failure actions are used (fail on 26H2, FX-25)")
    rec = t("Wix4ServiceConfig")
    need(len(rec) == 1 and (rec[0]["ServiceName"], rec[0]["FirstFailureActionType"], rec[0]["SecondFailureActionType"],
                            rec[0]["ThirdFailureActionType"], rec[0]["ResetPeriodInDays"],
                            rec[0]["RestartServiceDelayInSeconds"]) == ("hostspd-detector", "restart", "restart", "none", "1", "5"),
         "§5 recovery is not restart, restart, none, 5 s, reset 1 day")
    ctl = t("ServiceControl")
    need(len(ctl) == 1 and ctl[0]["Name"] == "hostspd-detector" and int(ctl[0]["Event"]) & 0xA3 == 0xA3,
         "§5 service not started on install, stopped on install/uninstall and deleted on uninstall")

    cas = {r["Action"] for r in t("CustomAction")}
    need(cas <= ALLOWED_CA, f"§2 custom actions beyond the Util service config: {sorted(cas - ALLOWED_CA)}")
    need({r["Name"] for r in t("Binary")} <= {"Wix4UtilCA_X64"}, "§2 unexpected Binary rows")

    run = [r for r in t("Registry") if "\\run" in r.get("Key", "").lower()]
    need(not run, "§6 a sign-in (Run) entry is registered")
    need(not t("Environment") and not t("IniFile"), "§2 environment or INI changes")
    reg = t("Registry")
    need(all(r["Root"] == "2" and r["Key"] == ACTIVE_SETUP and r["Component_"] == "AutoStart" for r in reg)
         and {r["Name"]: r["Value"] for r in reg}.get("StubPath") == STUB,
         "ADR-0031 registry writes other than the Active Setup entry, or its StubPath changed")
    need(comps.get("AutoStart", {}).get("Condition") == "AUTOSTART",
         "ADR-0031 the start at sign-in is not opt-in (AutoStart component not conditioned on AUTOSTART)")
    sc = t("Shortcut")
    need(len(sc) == 1 and sc[0]["Directory_"] == "ProgramMenuFolder" and sc[0]["Name"].split("|")[-1] == "HostsPolice"
         and sc[0]["Target"] == "[#AgentExe]", "§6 not exactly one Start menu shortcut HostsPolice to the agent")
    need(sc[0:1] and sc[0]["Icon_"] == "app.ico" and {r["Name"] for r in t("Icon")} == {"app.ico"}
         and prop.get("ARPPRODUCTICON") == "app.ico", "ADR-0030 the shortcut or Installed apps has no app icon")
    seq = {r["Action"]: r for r in t("InstallExecuteSequence")}
    need("LaunchApplication" not in seq and not any(a.startswith("Wix4CloseApplications") for a in seq),
         "§6 the MSI starts an application")
    ca = {r["Action"]: r for r in t("CustomAction")}.get("LaunchAgent", {})
    need({k: ca.get(k) for k in LAUNCH} == LAUNCH, "ADR-0030 LaunchAgent does not start the agent through explorer.exe")
    ui = {r["Action"]: r for r in t("InstallUISequence")}
    run, after = ui.get("LaunchAgent", {}), ui.get("ExecuteAction", {})
    need("LaunchAgent" not in seq and run.get("Condition") == LAUNCH_WHEN
         and int(run.get("Sequence") or 0) > int(after.get("Sequence") or 1 << 30),
         "ADR-0030 LaunchAgent is not in the UI sequence after ExecuteAction, on a first install only")
    return errs


def self_test():
    good = (Path(__file__).parent / "testdata" / "tables-good.txt").read_text(encoding="utf-8")
    assert check(parse(good)) == [], check(parse(good))
    bad = {
        "SDDL inherited": ("D:PAI(", "D:AI("),
        "Users write": ("(A;OICI;0x1200a9;;;BU)", "(A;OICI;FA;;;BU)"),
        "LocalSystem": ("NT AUTHORITY\\LocalService", "LocalSystem"),
        "restricted SID": ("hostspd-detector\t5\t5\t1\t", "hostspd-detector\t5\t5\t3\t"),
        "extra privilege": ("SeChangeNotifyPrivilege\tService", "SeChangeNotifyPrivilege[~]SeDebugPrivilege\tService"),
        "no recovery": ("\trestart\trestart\tnone\t", "\tnone\tnone\tnone\t"),
        "demand start": ("\t16\t2\t32769", "\t16\t3\t32769"),
        "folder renamed": ("ProgramFiles64Folder\thostspd", "ProgramFiles64Folder\tHostsPolice"),
        "per-user": ("ALLUSERS\t1", "ALLUSERS\t2"),
        "extra custom action": ("Wix4SchedServiceConfig_X64\t1\t", "Evil\t34\tINSTALLFOLDER\tcmd.exe\t\nWix4SchedServiceConfig_X64\t1\t"),
        "extra file": ("License\tLicense\tLICENSE.txt", "License\tLicense\thosts"),
        "run entry": ("## Shortcut", "## Registry\nRegistry\tRoot\tKey\tName\tValue\tComponent_\nr\t2\tSoftware\\Microsoft\\Windows\\CurrentVersion\\Run\thostspd-agent\t[#AgentExe]\tAgent\n## Shortcut"),
        "service named hostspd (ADR-0026)": ("Service\thostspd-detector\tHostsPolice detector", "Service\thostspd\tHostsPolice detector"),
        "no downgrade guard": ("\t1033\t2\t\tWIX_DOWNGRADE_DETECTED", "\t1033\t0\t\tWIX_DOWNGRADE_DETECTED"),
        "agent launched directly, maybe elevated": ('\t"[WindowsFolder]explorer.exe" "[#AgentExe]"', '\t"[#AgentExe]"'),
        "launch from the elevated sequence": ("InstallServices\tVersionNT\t5800", "InstallServices\tVersionNT\t5800\nLaunchAgent\tNOT Installed AND NOT WIX_UPGRADE_DETECTED\t6601"),
        "launch on upgrades": ("LaunchAgent\tNOT Installed AND NOT WIX_UPGRADE_DETECTED\t", "LaunchAgent\tNOT Installed\t"),
        "start at sign-in for everyone": ("\t260\tAUTOSTART\t", "\t260\t\t"),
        "stub writes HKLM": ("add HKCU\\Software", "add HKLM\\Software"),
        "shortcut without icon": ("\t[#AgentExe]\t\t\t\tapp.ico\t", "\t[#AgentExe]\t\t\t\t\t"),
    }
    for name, (a, b) in bad.items():
        assert good.count(a) == 1, f"mutation {name!r}: anchor not found once"
        assert check(parse(good.replace(a, b))), f"mutation {name!r} passed the check"
    print(f"check_msi self-test: ok (1 good dump, {len(bad)} mutations refused)")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        sys.exit(0)
    errors = check(parse(Path(sys.argv[1]).read_text(encoding="utf-8-sig")))
    for e in errors:
        print("ADR-0025:", e)
    print("check_msi:", "ok" if not errors else f"{len(errors)} rule(s) broken")
    sys.exit(1 if errors else 0)
