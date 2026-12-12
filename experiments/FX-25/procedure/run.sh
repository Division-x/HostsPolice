#!/usr/bin/env bash
# FX-25: build the throwaway MSI with WiX v6 on the lab twice, install it, read what Windows made
# of it, uninstall it, restore. Usage: SVC=<hostspd-service.exe> run.sh <run-name>. The full msiexec
# logs name the machine and accounts: only excerpts are committed. Uses LAB-012's lab.sh for PowerShell.
set -uo pipefail
RUN=${1:?run name}; D=$(cd "$(dirname "$0")" && pwd); L="$D/../../LAB-012/procedure/lab.sh"
OUT="$D/../raw/$RUN"; mkdir -p "$OUT"; LOG="$OUT/log.txt"; : > "$LOG"
SHA=$(git rev-parse --short HEAD); echo "commit $SHA" >> "$LOG"
W='C:\AgentLab\Workspace\hostspd\FX-25'
ps() { "$L" ps "$1" 2>&1 | tee -a "$LOG"; }
state() { "$L" ps "[pscustomobject]@{ services=@(Get-Service hostspd* | % Name); folder=(Test-Path 'C:\Program Files\HostsPolice-FX25'); products=@(Get-CimInstance Win32_Product -Filter \"Name like 'HostsPolice%'\" | % Name); work=(Test-Path '$W') } | ConvertTo-Json -Compress"; }
"$L" ps "\$lock='C:\\AgentLab\\Workspace\\hostspd.lab.lock'; if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }; \$info=@{owner='Division-x';item='FX-25';run='$RUN';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(1).ToString('o');changes='FX-25: WiX v6 dotnet tool in $W, MSI install/uninstall of service hostspd-fx25 in Program Files\\HostsPolice-FX25'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | grep -q LOCKED || { echo "lock not acquired: not executed" | tee -a "$LOG"; exit 3; }
state > "$OUT/state-before.json"
"$L" ps "New-Item -ItemType Directory -Force '$W' | Out-Null" >/dev/null
scp -q -o LogLevel=ERROR "$D/wix.wxs" "${SVC:?set SVC to a built hostspd-service.exe}" "winlab:C:/AgentLab/Workspace/hostspd/FX-25/"
echo "== tool" >> "$LOG"
ps "Set-Location '$W'; dotnet tool install wix --version 6.0.2 --tool-path tools 2>&1 | Select-Object -Last 2; & .\tools\wix.exe --version; & .\tools\wix.exe extension add WixToolset.Util.wixext/6.0.2 2>&1"
echo "== build x2" >> "$LOG"
ps "Set-Location '$W'; foreach (\$n in 'a','b') { & .\tools\wix.exe build -arch x64 -pdbtype none -ext WixToolset.Util.wixext wix.wxs -o \"fx25-\$n.msi\" 2>&1; 'exit ' + \$LASTEXITCODE; Start-Sleep 2 }; Get-FileHash fx25-*.msi | % { \$_.Hash + '  ' + (Split-Path \$_.Path -Leaf) + '  ' + (Get-Item \$_.Path).Length }; foreach (\$n in 'a','b') { & .\tools\wix.exe msi decompile "fx25-\$n.msi" -o "fx25-\$n.wxs" 2>&1 | Out-Null }; 'decompiled differ: ' + ((Compare-Object (Get-Content fx25-a.wxs) (Get-Content fx25-b.wxs) | Measure-Object).Count); Compare-Object (Get-Content fx25-a.wxs) (Get-Content fx25-b.wxs) | Select-Object -First 6 | % { \$_.SideIndicator + ' ' + \$_.InputObject.Trim() }"
echo "== install" >> "$LOG"
ps "Set-Location '$W'; \$p=Start-Process msiexec -ArgumentList '/i','fx25-a.msi','/qn','/l*v','install.log' -Wait -PassThru; 'msiexec exit ' + \$p.ExitCode"
echo "== installed" >> "$LOG"
ps "Set-Location '$W'; Get-Content install.log -Encoding Unicode | Select-String 'Return value 3|Error 19|Error: ' | Select-Object -First 5 | % Line; sc.exe qc hostspd-fx25; sc.exe qsidtype hostspd-fx25; sc.exe qprivs hostspd-fx25; sc.exe qfailure hostspd-fx25; 'folder sddl: ' + (Get-Acl 'C:\Program Files\HostsPolice-FX25').Sddl; icacls 'C:\Program Files\HostsPolice-FX25'"
echo "== uninstall" >> "$LOG"
ps "Set-Location '$W'; \$p=Start-Process msiexec -ArgumentList '/x','fx25-a.msi','/qn','/l*v','uninstall.log' -Wait -PassThru; 'msiexec exit ' + \$p.ExitCode; 'service left: ' + [bool](Get-Service hostspd-fx25 -ErrorAction SilentlyContinue); 'folder left: ' + (Test-Path 'C:\Program Files\HostsPolice-FX25')"
for f in install.log uninstall.log; do scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/FX-25/$f" "$OUT/$f" 2>/dev/null; done
"$L" ps "Set-Location C:\; Remove-Item -Recurse -Force '$W'" >/dev/null
state > "$OUT/state-after.json"
if cmp -s "$OUT/state-before.json" "$OUT/state-after.json"; then
  "$L" ps "Remove-Item 'C:\\AgentLab\\Workspace\\hostspd.lab.lock'; 'lock released'" >> "$LOG"
else echo "FAIL restore: state differs, lock KEPT" | tee -a "$LOG"; fi
