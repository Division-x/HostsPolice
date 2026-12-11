#!/usr/bin/env bash
# FX-24: FX-02's capture on the current lab UBR (ADR-0014), from the repository root:
#   experiments/FX-24/procedure/drive.sh <run-name> <private-dir>
# Takes the lab lock, sends HEAD as a bundle, starts the LAB-003 ground truth (DNS server on
# 127.0.0.53 + NRPT rule), runs experiments/FX-02/procedure/capture.ps1 unchanged (10 reps),
# removes the ground truth, fetches the unsanitized files to <private-dir> (never committed),
# sanitizes them with FX-02's sanitize.py into experiments/FX-24/raw/<run-name>/, compares the
# state with the state before, and releases the lock only if it matches.
set -euo pipefail
RUN=${1:?run name}; PRIV=${2:?private dir outside the repository}
LAB='C:\AgentLab\Workspace'
W="$LAB\\hostspd\\FX-24\\$RUN"; WS=${W//\\//}
PY='C:\AgentLab\Tools\python\cpython-3.14.10-windows-x86_64-none\python.exe'
OUT=experiments/FX-24/raw/$RUN
SHA=$(git rev-parse HEAD)
ps() { ssh -o BatchMode=yes -o LogLevel=ERROR -o ServerAliveInterval=30 winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -t UTF-16LE | base64 -w0)" 2>&1 | tr -d '\r' | grep -av -i 'post-quantum\|store now\|pq.html\|CLIXML\|<Objs' || true; }
STATE="[ordered]@{ hosts = (Get-FileHash C:\\Windows\\System32\\drivers\\etc\\hosts).Hash; nrpt = @(Get-DnsClientNrptRule).Count; udp53 = @(Get-NetUDPEndpoint -LocalPort 53 -ErrorAction SilentlyContinue).Count; sessions = (@(logman query -ets | Where-Object { \$_ -match '^\\s*hostspd' }) -join ','); dnscache = [string](Get-Service Dnscache).Status } | ConvertTo-Json -Compress"

[ -z "$(git status --porcelain -- experiments/FX-02 testing/windows/ground-truth)" ] || { echo "commit first"; exit 1; }
echo "== lock"
ps "\$lock='$LAB\\hostspd.lab.lock'; if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }; \$info=@{owner='Division-x (agent)';item='FX-24';branch='$(git branch --show-current)';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(2).ToString('o');changes='FX-02 capture: hosts fixture, ETW session hostspd-fx02, NRPT rule + DNS server on 127.0.0.53, work folder FX-24'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | tee /dev/stderr | grep -q LOCKED
mkdir -p "$OUT" "$PRIV"
ps "$STATE" | tail -1 > "$OUT/state-before.json"
cat "$OUT/state-before.json"
finish() {
    echo "== ground truth removal and state"
    ps "& '$W\\src\\testing\\windows\\ground-truth\\nrpt-remove.ps1' -PidFile '$W\\dns_server.pid'"
    ps "$STATE" | tail -1 > "$OUT/state-after.json"
    cat "$OUT/state-after.json"
    if cmp -s "$OUT/state-before.json" "$OUT/state-after.json"; then
        ps "Remove-Item -Recurse -Force '$W\\src', '$W\\src.bundle', '$W\\run\\capture.etl' -ErrorAction SilentlyContinue; Remove-Item '$LAB\\hostspd.lab.lock'; 'lock released'"
    else
        echo "state differs: lock KEPT, recover by hand (docs/lab/windows-lab.md §6)"
    fi
}
trap finish EXIT

tmp=$(mktemp -d); git bundle create -q "$tmp/src.bundle" HEAD
ps "New-Item -ItemType Directory -Force '$W\\run' | Out-Null"
scp -q -o LogLevel=ERROR "$tmp/src.bundle" "winlab:$WS/"; rm -rf "$tmp"
ps "cd '$W'; git clone -q src.bundle src 2>&1; git -C src -c advice.detachedHead=false checkout -q $SHA 2>&1; git -C src log --oneline -1"
echo "== ground truth"
ps "\$r = Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{ CommandLine = '$PY $W\\src\\testing\\windows\\ground-truth\\dns_server.py 127.0.0.53 $W\\run\\dns-log.jsonl'; CurrentDirectory = '$W' }; Set-Content '$W\\dns_server.pid' \$r.ProcessId
& '$W\\src\\testing\\windows\\ground-truth\\nrpt-add.ps1'; Start-Sleep 2; (Resolve-DnsName d4.hostspd.test -DnsOnly -ErrorAction SilentlyContinue).IPAddress"
echo "== capture (about 30 min)"
ps "& '$W\\src\\experiments\\FX-02\\procedure\\capture.ps1' -Out '$W\\run' -Reps 10 2>&1 | Select-Object -Last 5; (Get-CimInstance Win32_OperatingSystem).BuildNumber + '.' + (Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion').UBR | Set-Content '$W\\run\\build.txt'"
echo "== fetch"
for f in events.jsonl stimuli.jsonl restore.txt etl.sha256 build.txt; do scp -q -o LogLevel=ERROR "winlab:$WS/run/$f" "$PRIV/"; done
ps "& '$W\\src\\testing\\windows\\ground-truth\\nrpt-remove.ps1' -PidFile '$W\\dns_server.pid'" >/dev/null
scp -q -o LogLevel=ERROR "winlab:$WS/run/dns-log.jsonl" "$PRIV/"
host=$(ps '$env:COMPUTERNAME' | tail -1)
python3 experiments/FX-02/analysis/sanitize.py "$PRIV" "$OUT" "$host"
cp "$PRIV/build.txt" "$PRIV/restore.txt" "$PRIV/etl.sha256" "$OUT/"
(cd "$OUT" && sha256sum events.jsonl stimuli.jsonl dns-log.jsonl > SHA256SUMS)
echo "commit=$SHA" > "$OUT/commit.txt"
