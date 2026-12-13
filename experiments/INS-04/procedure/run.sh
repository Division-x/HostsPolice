#!/usr/bin/env bash
# INS-04 lab run (ADR-0030): does a double-click install start the agent as the installing user,
# not elevated, in their session, and does the Start menu show the app icon?
#   run.sh <msi> <restore-msi> <run-name>
# <msi>: the candidate built by CI. <restore-msi>: the MSI installed on the lab before the run
# (reinstalled at the end). Cases: (A) an administrator at the console, consent prompt; (B) the
# standard test user at the console, an administrator's credentials; (C) a silent install.
# Evidence in experiments/INS-04/raw/<run-name>/. Holds the lab lock for the whole run.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
MSI=${1:?msi}; OLD=${2:?restore msi}; OUT=experiments/INS-04/raw/${3:?run name}
D=experiments/INS-04/procedure; W='C:\AgentLab\Workspace\hostspd\INS-04'; LOCK='C:\AgentLab\Workspace\hostspd.lab.lock'
labps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -f UTF-8 -t UTF-16LE | base64 -w0)" | tr -d '\r'; }
ed() { echo "> $*"; labps "& '$W\ed.ps1' $*"; }
mkdir -p "$OUT"; exec > >(tee "$OUT/log.txt") 2>&1
labps "if (Test-Path '$LOCK') { 'busy'; exit 3 }; Set-Content '$LOCK' '{\"owner\":\"Division-x\",\"item\":\"INS-04\",\"changes\":\"HostsPolice uninstalled and reinstalled; temporary admin hostspd-admin-t; console switched\"}'; 'locked'" | grep -q locked || { echo "lab busy: not executed"; exit 3; }
labps "New-Item -ItemType Directory -Force '$W' | Out-Null"
for f in "$D/ed.ps1" experiments/FX-22/procedure/uac.ps1; do scp -q -o LogLevel=ERROR "$f" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/"; done
scp -q -o LogLevel=ERROR "$MSI" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/new.msi"
scp -q -o LogLevel=ERROR "$OLD" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/old.msi"
echo "commit $(git rev-parse --short HEAD); msi $(basename "$MSI") sha256 $(sha256sum "$MSI" | cut -c1-64)"
echo "app.ico sha256 $(sha256sum assets/icons/app.ico | cut -c1-64 | tr a-f A-F)"
labps "'windows ' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').DisplayVersion + ' build ' + [Environment]::OSVersion.Version.Build + '.' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR"
ed before; ed uninstall
ed admin-create | tee /dev/stderr | grep -q 'admin created' || { echo 'not executed: leftover test admin'; labps "Remove-Item '$LOCK'"; exit 1; }
echo "== A: administrator, double-click install, consent prompt"
ed switch hostspd-admin-t; ed esc
ed install-ui "'$W\new.msi'"; ed uac yes; ed wait-install; ed icon; ed shot
labps "Copy-Item '$W\out\start.png' '$W\out\start-A.png' -Force -ErrorAction SilentlyContinue"
ed uninstall
echo "== B: standard user, double-click install, administrator's credentials"
ed switch hostspd-user-a; ed esc
ed install-ui "'$W\new.msi'"; ed uac credentials; ed wait-install; ed icon
ed uninstall
echo "== C: silent install"
ed install-qn "'$W\new.msi'"; ed uninstall
echo "== restore"
ed switch before; ed logoff hostspd-admin-t; ed restore "'$W\old.msi'"; ed teardown
labps "Remove-Item '$LOCK'"
scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/INS-04/out/start-A.png" "${TMPDIR:-/tmp}/ins04-start-A.png" 2>/dev/null || true
echo "done"
