#!/usr/bin/env bash
# UPD-01 lab run (ADR-0032 §3): the elevated writer's InstallUpdate, end to end, with two lab
# builds that carry the test key (--cfg hostspd_update_test_key): A = 0.90.0 installed, B = 0.90.1
# signed with the test key. The "agent" is writer-drive (hostspd_win::ui::writer, the agent's own
# code), started through the shell as the console user. Cases, with A installed and its agent
# running in the console session:
#   (1) B with a wrong signature          -> BadSignature, nothing installed
#   (2) A signed as 0.90.0 (equal)        -> Rejected
#   (3) A signed as 0.89.0 (lower)        -> Rejected
#   (4) B, the user says No to UAC        -> Cancelled, nothing changes
#   (5) B, an administrator says Yes      -> UpdateStarted, B installed, the agent restarts as B
#   (6) as (5) for a standard user, with the administrator's credentials
#   run.sh <restore-msi> <run-name>       (the owner's release, reinstalled at the end)
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
OLD=${1:?restore msi}; OUT=experiments/UPD-01/raw/${2:?run name}
KEY=experiments/UPD-01/procedure/TEST-ONLY-update-key.pem  # public on purpose: TEST_KEY, never released
W='C:\AgentLab\Workspace\hostspd\UPD-01'; E='C:\AgentLab\Workspace\hostspd\INS-04'
LOCK='C:\AgentLab\Workspace\hostspd.lab.lock'; A=0.90.0; B=0.90.1
labps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -f UTF-8 -t UTF-16LE | base64 -w0)" | tr -d '\r' | sed 's/DESKTOP-[A-Z0-9]*/<lab>/g'; }
ed() { echo "> $*"; labps "& '$E\ed.ps1' $*"; }
up() { echo "> upd $*"; labps "& '$W\upd.ps1' $*"; }
drive() { up drive "'update $W\\$1 $W\\$2 $3'"; [ "${4:-}" ] && ed uac "$4"; up drive-wait; up state; }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
mkdir -p "$OUT"; exec > >(tee "$OUT/log.txt") 2>&1
labps "if (Test-Path '$LOCK') { 'busy'; exit 3 }; Set-Content '$LOCK' '{\"owner\":\"Division-x\",\"item\":\"UPD-01\",\"changes\":\"HostsPolice uninstalled, lab builds installed and upgraded, owner release reinstalled; temporary admin hostspd-admin-t; console switched\"}'; 'locked'" | grep -q locked || { echo "lab busy: not executed"; exit 3; }
echo "commit $(git rev-parse --short HEAD)"
labps "'windows ' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').DisplayVersion + ' build ' + [Environment]::OSVersion.Version.Build + '.' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR"

echo "== build A and B (test key)"
labps "New-Item -ItemType Directory -Force '$W','$E' | Out-Null; Remove-Item -Recurse -Force '$W\src-*' -ErrorAction SilentlyContinue"
# Run1: this copy came after the builds, so nothing was built.
scp -q -o LogLevel=ERROR experiments/UPD-01/procedure/upd.ps1 "winlab:C:/AgentLab/Workspace/hostspd/UPD-01/"
for v in $A $B; do
  d="$tmp/src-$v"; mkdir -p "$d"; git archive HEAD | tar -x -C "$d"
  sed -i "0,/^version = \".*\"$/s//version = \"$v\"/" "$d/Cargo.toml"
  python3 -I scripts/release/version.py "$d" >/dev/null
  (cd "$tmp" && tar -cf "src-$v.tar" "src-$v")
  scp -q -o LogLevel=ERROR "$tmp/src-$v.tar" "winlab:C:/AgentLab/Workspace/hostspd/UPD-01/"
  labps "Set-Location '$W'; tar -xf src-$v.tar; Remove-Item src-$v.tar; 'unpacked $v'"
  up build $v | tee /dev/stderr | grep -q "^built " || { echo "build $v failed: not executed"; labps "Remove-Item '$LOCK'"; exit 1; }
done
for f in experiments/INS-04/procedure/ed.ps1 experiments/FX-22/procedure/uac.ps1; do scp -q -o LogLevel=ERROR "$f" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/"; done
scp -q -o LogLevel=ERROR "$OLD" "winlab:C:/AgentLab/Workspace/hostspd/INS-04/old.msi"
labps "Copy-Item '$W\HostsPolice-$A-x64.msi' '$E\new.msi' -Force"

echo "== sign (test key)"
for v in $A $B; do scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/UPD-01/HostsPolice-$v-x64.msi" "$tmp/"; done
sha256sum "$tmp"/*.msi | sed "s#$tmp/##"
openssl pkey -in "$KEY" -pubout -out "$tmp/test.pub.pem" 2>/dev/null
sign() { cp "$tmp/HostsPolice-$1-x64.msi" "$tmp/$3.msi"; RELEASE_SIGNING_KEY=$(cat "$KEY") python3 -I scripts/release/sign.py "$tmp/$3.msi" "$2" "$tmp/test.pub.pem" >/dev/null && mv "$tmp/$3.msi.sig" "$tmp/$3.sig"; }
sign $B $B good; sign $A $A equal; sign $A 0.89.0 lower
python3 -c "import sys;b=bytearray(open(sys.argv[1],'rb').read());b[10]^=1;open(sys.argv[2],'wb').write(b)" "$tmp/good.sig" "$tmp/bad.sig"
for f in good.msi good.sig bad.sig equal.msi equal.sig lower.msi lower.sig; do scp -q -o LogLevel=ERROR "$tmp/$f" "winlab:C:/AgentLab/Workspace/hostspd/UPD-01/"; done

echo "== setup: A installed, test administrator at the console"
ed before; ed uninstall; ed install-qn "'$E\new.msi'"
ed admin-create | tee /dev/stderr | grep -q 'admin created' || { echo 'not executed: leftover test admin'; ed restore "'$E\old.msi'"; labps "Remove-Item '$LOCK'"; exit 1; }
ed switch hostspd-admin-t; sleep 60; ed esc; up agent-start; up state
echo "== 1: wrong signature"; drive good.msi bad.sig $B yes
echo "== 2: equal version"; drive equal.msi equal.sig $A yes
echo "== 3: lower version"; drive lower.msi lower.sig 0.89.0 yes
echo "== 4: UAC No"; drive good.msi good.sig $B no
echo "== 5: administrator, Yes"; drive good.msi good.sig $B yes; up upgrade-wait $B; ed agents
echo "== 6: standard user, credentials"
ed uninstall; ed install-qn "'$E\new.msi'"; up state
ed switch hostspd-user-a; ed esc; up agent-start
drive good.msi good.sig $B credentials; up upgrade-wait $B; ed agents
echo "== restore"
ed uninstall; ed switch before; ed logoff hostspd-admin-t; ed restore "'$E\old.msi'"; ed teardown
labps "Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -like '*\hostspd-*' | Stop-Process -Force; Remove-Item -Recurse -Force \"\$env:ProgramData\hostspd\update\" -ErrorAction SilentlyContinue; 'update folder removed'"
labps "Remove-Item '$LOCK'"
echo "done"
