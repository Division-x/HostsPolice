#!/usr/bin/env bash
# SVC-02 two-session lab run (FX-06 style), from the repository root on the workstation:
#   experiments/SVC-02/procedure/drive.sh <run-name>
# Takes the lab lock, sends HEAD as a bundle and builds on the lab (hostspd-service with
# lab-sink, the pipe_client example, FX-17's harness for `spawn`), runs setup -> run (SYSTEM
# task) -> fetch -> cleanup, and releases the lock only if cleanup restored the state.
# Raw files land in experiments/SVC-02/raw/<run-name>/ (SIDs replaced by labels on the lab).
set -euo pipefail
RUN=${1:?run name}
LAB='C:\AgentLab\Workspace'
ROOT="$LAB\\hostspd\\SVC-02\\exp"
W="$ROOT\\$RUN"
HERE=experiments/SVC-02
OUT=$HERE/raw/$RUN
SHA=$(git rev-parse HEAD)
ps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -t UTF-16LE | base64 -w0)" 2>&1 | tr -d '\r' | grep -v -i 'post-quantum\|store now\|pq.html' || true; }

[ -z "$(git status --porcelain -- crates "$HERE/procedure" experiments/FX-17/harness)" ] || { echo "commit the code and procedure first"; exit 1; }
echo "== lock"
ps "\$lock='$LAB\\hostspd.lab.lock'; if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }; \$info=@{owner='Division-x (agent)';item='SVC-02';branch='$(git branch --show-current)';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(2).ToString('o');changes='service hostspd-detector (LocalService, lab-sink), hosts fixture, tasks hostspd-svc02-* (SYSTEM, owner), test-account processes, work folder SVC-02\\exp'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | tee /dev/stderr | grep -q LOCKED

mkdir -p "$OUT"
finish() {
    echo "== cleanup"
    ps "& '$W\\cleanup.ps1' -Root '$ROOT' -W '$W'" | tee "$OUT/state-after.json"
    if python3 - "$OUT/state-before.json" "$OUT/state-after.json" <<'PY'
import json, sys
b = json.load(open(sys.argv[1], encoding="utf-8-sig"))["state"]
a = json.load(open(sys.argv[2], encoding="utf-8-sig"))
bad = [k for k in b if b[k] != a.get(k)]
if not a.get("work_folder_gone"):
    bad.append("work_folder")
if not str(a.get("service_stop")).startswith(("Stopped exit 0/", "no service")):
    bad.append("service_stop")
print("restore:", "ok" if not bad else f"DIFFERS {bad}")
sys.exit(1 if bad else 0)
PY
    then
        ps "Remove-Item '$LAB\\hostspd.lab.lock' -Force; if(Test-Path '$LAB\\hostspd.lab.lock'){'LOCK STILL THERE'}else{'lock released'}"
    else
        echo "restore not verified: lock KEPT, recover by hand (docs/lab/windows-lab.md §6)"
    fi
}
trap finish EXIT

echo "== build"
tmp=$(mktemp -d); git bundle create -q "$tmp/src.bundle" HEAD
ps "New-Item -ItemType Directory -Force '$W\\bin','$W\\out','$W\\private','$W\\cred' | Out-Null"
WS=${W//\\//}
scp -q -o LogLevel=ERROR "$tmp/src.bundle" "winlab:$WS/"; rm -rf "$tmp"
ps "\$env:CARGO_TERM_COLOR='never'; cd '$W'; git clone -q src.bundle src 2>&1; cd src; git -c advice.detachedHead=false checkout -q $SHA 2>&1
cargo build --release --locked -p hostspd-service --features lab-sink 2>&1 | Select-Object -Last 1
cargo build --release --locked -p hostspd-win --example pipe_client 2>&1 | Select-Object -Last 1
cd experiments\\FX-17\\harness; cargo build --release 2>&1 | Select-Object -Last 1
Copy-Item '$W\\src\\target\\release\\hostspd-service.exe', '$W\\src\\target\\release\\examples\\pipe_client.exe' '$W\\bin\\'
Copy-Item '$W\\src\\experiments\\FX-17\\harness\\target\\release\\fx17-harness.exe' '$W\\bin\\fx17.exe'
Copy-Item '$W\\src\\$HERE\\procedure\\*' '$W\\' -Exclude drive.sh
Remove-Item -Recurse -Force '$W\\src', '$W\\src.bundle'
Get-ChildItem '$W\\bin' | ForEach-Object Name"

echo "== setup"
scp -q -o LogLevel=ERROR docs/lab/private/test-accounts.txt "winlab:$WS/cred/accounts.txt"
ps "& '$W\\setup.ps1' -W '$W'" | tee /dev/stderr | grep -q 'setup ok'
scp -q -o LogLevel=ERROR "winlab:$WS/out/state-before.json" "$OUT/"

echo "== run (SYSTEM task)"
ps "\$a=New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -ExecutionPolicy Bypass -File $W\\run.ps1 -W $W'; Register-ScheduledTask hostspd-svc02-run -Action \$a -User 'NT AUTHORITY\\SYSTEM' -RunLevel Highest -Force | Out-Null; Start-ScheduledTask hostspd-svc02-run; 'started'"
for _ in $(seq 1 60); do
    sleep 5
    [ "$(ps "Test-Path '$W\\out\\run.done'")" = True ] && break
done

echo "== fetch"
for f in $(ps "Get-ChildItem '$W\\out' -File | Where-Object { \$_.Extension -ne '.who' } | ForEach-Object Name"); do
    scp -q -o LogLevel=ERROR "winlab:$WS/out/$f" "$OUT/"
done
echo "commit=$SHA" > "$OUT/commit.txt"
