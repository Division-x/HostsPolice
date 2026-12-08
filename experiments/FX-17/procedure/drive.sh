#!/usr/bin/env bash
# FX-17 driver, run from the repository root on the workstation:
#   experiments/FX-17/procedure/drive.sh <run-name>
# Takes the lab lock, builds the harness on the lab, runs setup -> run (SYSTEM task) -> fetch ->
# cleanup, and releases the lock. Raw logs land in experiments/FX-17/raw/<run-name>/.
set -euo pipefail
RUN=${1:?run name}
SCRIPT=${2:-run.ps1}   # run.ps1, or diag-scm.ps1 for run 4
LAB='C:\AgentLab\Workspace'
ROOT="$LAB\\hostspd\\FX-17"
W="$ROOT\\$RUN"
HERE=experiments/FX-17
OUT=$HERE/raw/$RUN
SHA=$(git rev-parse HEAD)
ps() { ssh -o BatchMode=yes winlab "$1" 2>&1 | grep -v -i 'post-quantum\|store now\|pq.html' || true; }

[ -z "$(git status --porcelain -- "$HERE/harness" "$HERE/procedure")" ] || { echo "commit the harness and procedure first"; exit 1; }
echo "== lock"
ps "\$lock='$LAB\\hostspd.lab.lock'; \$info=@{owner='Division-x (agent)';item='FX-17';branch='$(git branch --show-current)';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(2).ToString('o');changes='temporary service hostspd-fx17 (LocalService), task hostspd-fx17-run (SYSTEM), work folder FX-17 with ACLs for the two test accounts'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | tee /dev/stderr | grep -q LOCKED

finish() {
    echo "== cleanup"
    ps "& ([scriptblock]::Create((Get-Content -Raw '$W\\cleanup.ps1'))) -Root '$ROOT'" | tee "$OUT/state-after.json"
    ps "Remove-Item '$LAB\\hostspd.lab.lock' -Force; if(Test-Path '$LAB\\hostspd.lab.lock'){'LOCK STILL THERE'}else{'lock released'}"
}
mkdir -p "$OUT"
trap finish EXIT

echo "== build"
ps "New-Item -ItemType Directory -Force '$ROOT\\harness\\src','$W\\cred' | Out-Null"
R=${ROOT//\\//}; WS=${W//\\//}
scp -q $HERE/harness/Cargo.toml "winlab:$R/harness/"
scp -q $HERE/harness/src/main.rs "winlab:$R/harness/src/"
ps "cd '$ROOT\\harness'; cargo build --release 2>&1 | Select-Object -Last 1"

echo "== setup"
ps "icacls '$W\\cred' /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null"
scp -q docs/lab/private/test-accounts.txt "winlab:$WS/cred/accounts.txt"
scp -q $HERE/procedure/*.ps1 "winlab:$WS/"
ps "powershell -NoProfile -ExecutionPolicy Bypass -File '$W\\setup.ps1' -W '$W' -Exe '$ROOT\\harness\\target\\release\\fx17-harness.exe'" | tee /dev/stderr | grep -q 'setup ok'

echo "== run (SYSTEM task)"
ps "\$a=New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -ExecutionPolicy Bypass -File $W\\$SCRIPT -W $W'; Register-ScheduledTask hostspd-fx17-run -Action \$a -User 'NT AUTHORITY\\SYSTEM' -RunLevel Highest -Force | Out-Null; Start-ScheduledTask hostspd-fx17-run; 'started'"
for _ in $(seq 1 120); do
    sleep 5
    [ "$(ps "Test-Path '$W\\out\\run.done'" | tr -d '\r')" = True ] && break
done

if [ "$SCRIPT" = diag-scm.ps1 ]; then
    echo "== owner's own session-1 tokens (MCP: elevated, then limited through runas /trustlevel)"
    ps "icacls '$W\\out' /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null"
    CMD="& '$W\\bin\\fx17.exe' scm Dnscache '$W\\out\\scm-owner-elevated-s1.log'; runas /trustlevel:0x20000 '$W\\bin\\fx17.exe scm Dnscache $W\\out\\scm-owner-limited-s1.log'; Start-Sleep 3; 'mcp done'"
    python3 scripts/lab/mcp_call.py call PowerShell "$(CMD=$CMD python3 -c 'import json,os; print(json.dumps({"command": os.environ["CMD"]}))')" | tail -3
fi

echo "== fetch"
scp -q "winlab:$WS/out/*" "$OUT/"
echo "commit=$SHA" > "$OUT/commit.txt"

