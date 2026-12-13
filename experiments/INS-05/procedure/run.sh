#!/usr/bin/env bash
# INS-05 lab run (ADR-0031): the installer's "Start HostsPolice at sign-in, for every user".
#   run.sh <msi> <restore-msi> <run-name>
# (D) an administrator ticks the box: the entry is written, and a new sign-in starts the agent as
# that user, not elevated; (E) that user turns the switch off: the next sign-in does not start it;
# uninstall removes the entry; (F) a standard user leaves the box unticked: no entry; (G) a silent
# install with AUTOSTART=1 writes the entry. Uses INS-04's ed.ps1 for the shared verbs.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
MSI=${1:?msi}; OLD=${2:?restore msi}; OUT=experiments/INS-05/raw/${3:?run name}
W='C:\AgentLab\Workspace\hostspd\INS-04'; LOCK='C:\AgentLab\Workspace\hostspd.lab.lock'
labps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -f UTF-8 -t UTF-16LE | base64 -w0)" | tr -d '\r' | sed 's/DESKTOP-[A-Z0-9]*/<lab>/g'; }
ed() { echo "> $*"; labps "& '$W\ed.ps1' $*"; }
ed5() { echo "> ed5 $*"; labps "& '$W\ed5.ps1' $*"; }
signin() { ed switch hostspd-user-a; ed logoff "$1"; ed switch "$1"; sleep 20; }
mkdir -p "$OUT"; exec > >(tee "$OUT/log.txt") 2>&1
labps "if (Test-Path '$LOCK') { 'busy'; exit 3 }; Set-Content '$LOCK' '{\"owner\":\"Division-x\",\"item\":\"INS-05\",\"changes\":\"HostsPolice uninstalled and reinstalled; temporary admin hostspd-admin-t; console switched\"}'; 'locked'" | grep -q locked || { echo "lab busy: not executed"; exit 3; }
labps "New-Item -ItemType Directory -Force '$W' | Out-Null"
for f in experiments/INS-04/procedure/ed.ps1 experiments/INS-05/procedure/ed5.ps1 experiments/FX-22/procedure/uac.ps1; do scp -q -o LogLevel=ERROR "$f" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/"; done
scp -q -o LogLevel=ERROR "$MSI" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/new.msi"
scp -q -o LogLevel=ERROR "$OLD" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/old.msi"
echo "commit $(git rev-parse --short HEAD); msi $(basename "$MSI") sha256 $(sha256sum "$MSI" | cut -c1-64)"
labps "'windows ' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').DisplayVersion + ' build ' + [Environment]::OSVersion.Version.Build + '.' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR"
ed before; ed uninstall
ed admin-create | tee /dev/stderr | grep -q 'admin created' || { echo 'not executed: leftover test admin'; labps "Remove-Item '$LOCK'"; exit 1; }
echo "== D: administrator ticks the box"
ed switch hostspd-admin-t; ed esc
# A new profile's first minute opens windows of its own (run2: the dialog's clicks landed elsewhere).
sleep 60; ed esc
ed install-ui "'$W\new.msi'"; ed5 dialog tick; ed uac yes; ed wait-install; ed5 entry
echo "-- new sign-in"
signin hostspd-admin-t; ed5 user hostspd-admin-t; ed agents
echo "== E: the user turns it off; next sign-in"
ed5 run-off hostspd-admin-t; signin hostspd-admin-t; ed5 user hostspd-admin-t; ed agents
ed uninstall; ed5 entry
echo "== F: standard user, box unticked"
ed switch hostspd-user-a; ed esc
ed install-ui "'$W\new.msi'"; ed5 dialog notick; ed uac credentials; ed wait-install; ed5 entry
ed uninstall
echo "== G: silent install, AUTOSTART=1"
ed5 install-qn "'$W\new.msi'"; ed uninstall; ed5 entry
echo "== restore"
ed switch before; ed logoff hostspd-admin-t; ed restore "'$W\old.msi'"; ed teardown
labps "Remove-Item '$LOCK'"
scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/INS-04/out/dialog.png" "${TMPDIR:-/tmp}/ins05-dialog.png" 2>/dev/null || true
echo "done"
