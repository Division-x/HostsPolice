#!/usr/bin/env bash
# Keeps access to the windows-lab MCP (docs/lab/windows-lab.md §1):
#   winlab.sh run <cmd> [args] run the agent CLI (or any command) with a freshly fetched token
#   winlab.sh check            tunnel up, 401 without token, tools listed with token
#   winlab.sh rotate           new token on the lab, verified, automatic rollback; then check
#   winlab.sh install-tunnel   install/enable the supervised tunnel (systemd --user)
#   winlab.sh battery <commit> [item]  lab battery (testing/lab/battery.ps1) under the lab lock
#   winlab.sh regression <commit> [dir] [-Quick]  per-build OD-08 run (testing/lab/regression.ps1), LAB-004
#   winlab.sh two-users <commit> [dir] [-NoRegression|-Rehearse|-Remote]  Phase 2 exit run (testing/lab/two-users.ps1), LAB-007;
#                                    -Remote: the script switches users itself (LAB-010, docs/lab/private/test-accounts.txt);
#                                    -Remote -NoRegression: the same, without LAB-004 (trial)
# The token only ever lives in process environments: never printed, never written on Linux.
set -euo pipefail
set +x
here=$(cd "$(dirname "$0")" && pwd)
unit=windows-lab-tunnel.service
die() { echo "winlab: $*" >&2; exit 1; }

fetch_token() {
  ssh -o BatchMode=yes winlab '((Get-Content -LiteralPath C:\AgentLab\Config\windows-mcp.toml | Select-String "^auth_key =").Line.Split([char]34))[1]' 2>/dev/null | tr -d '\r\n'
}
tunnel_up() { ss -ltn 2>/dev/null | grep -q '127\.0\.0\.1:8000 '; }
ensure_tunnel() {
  tunnel_up && return 0
  systemctl --user start "$unit" 2>/dev/null || die "tunnel down and $unit not installed: run '$0 install-tunnel'"
  for _ in $(seq 20); do tunnel_up && return 0; sleep 1; done
  die "tunnel did not come up (journalctl --user -u $unit)"
}
# Runs a PowerShell script on the lab without cmd/ssh quoting (-EncodedCommand).
labps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -t UTF-16LE | base64 -w0)"; }
lab_root='C:\AgentLab\Workspace'

# ADR-0017 rules 10-11, LAB-006. The battery script is this checkout's, not the tested commit's
# (an external PR cannot change what tests it); the commit travels as a bundle, so the lab needs no
# network access to GitHub. The lock is released only if the battery's restore check passed.
battery() {
  local commit item run dir tmp rc
  commit=$(git rev-parse --verify "${1:?usage: winlab.sh battery <commit> [item]}^{commit}")
  item=${2:-LAB-006}
  run=$(date +%Y%m%dT%H%M%S)-${commit:0:12}
  dir="$lab_root\\hostspd\\battery\\$run"
  tmp=$(mktemp -d)
  git update-ref refs/battery/tmp "$commit"
  git bundle create -q "$tmp/src.bundle" refs/battery/tmp; git update-ref -d refs/battery/tmp
  labps "\$lock='$lab_root\\hostspd.lab.lock'
if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }
\$info=@{owner='$(git config user.name) battery';item='$item';branch='$(git branch --show-current)';commit='$commit';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(1).ToString('o');changes='lab battery: build and tests in battery\\$run, hostspd-* ETW sessions'} | ConvertTo-Json -Compress
\$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close()
New-Item -ItemType Directory -Force '$dir' | Out-Null" || { rm -rf "$tmp"; die "lock not acquired: battery not executed"; }
  scp -q -o LogLevel=ERROR "$tmp/src.bundle" "$here/../../testing/lab/battery.ps1" "winlab:${dir//\\//}/"
  rm -rf "$tmp"
  set +e
  labps "& '$dir\\battery.ps1' -Source '$dir\\src.bundle' -Commit $commit -WorkDir '$dir\\run' -Operator '$(git config user.name)'; exit \$LASTEXITCODE" | tr -d '\r'
  rc=${PIPESTATUS[0]}; set -e
  if labps "if (Select-String -Quiet -Path '$dir\\run\\summary.txt' -Pattern '^passed +restore') { Remove-Item '$dir\\src.bundle'; Remove-Item '$lab_root\\hostspd.lab.lock'; exit 0 } else { exit 1 }"; then
    echo "winlab: lock released (restore passed)"
  else
    die "restore not verified: lock KEPT, recover by hand (docs/lab/windows-lab.md §6)"
  fi
  return "$rc"
}

# LAB-004: per-build regression run (testing/lab/regression.ps1) under the lab lock, as battery()
# does. The run's evidence (no SIDs: the raw sink stays on the lab) is copied back to <local-dir>.
# The lock is released only if the restore check passed, or nothing was changed (precondition).
regression() {
  local commit run dir tmp rc dest extra
  commit=$(git rev-parse --verify "${1:?usage: winlab.sh regression <commit> [local-dir] [-Quick]}^{commit}")
  extra=${3:-}; [[ "$extra" =~ ^(-Quick)?$ ]] || die "only -Quick may follow the local dir"
  run=$(date +%Y%m%dT%H%M%S)-${commit:0:12}
  dest=${2:-experiments/LAB-004/raw/$run}
  dir="$lab_root\\hostspd\\LAB-004\\$run"
  tmp=$(mktemp -d)
  git update-ref refs/regression/tmp "$commit"
  git bundle create -q "$tmp/src.bundle" refs/regression/tmp; git update-ref -d refs/regression/tmp
  labps "\$lock='$lab_root\\hostspd.lab.lock'
if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }
\$info=@{owner='$(git config user.name) regression';item='LAB-004';branch='$(git branch --show-current)';commit='$commit';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(3).ToString('o');changes='LAB-004 run: hostspd-detector service, hosts fixture, NRPT rule + DNS server on 127.0.0.53, temporary user and tasks, Dnscache restart'} | ConvertTo-Json -Compress
\$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close()
New-Item -ItemType Directory -Force '$dir\\tools' | Out-Null" || { rm -rf "$tmp"; die "lock not acquired: regression run not executed"; }
  scp -q -o LogLevel=ERROR "$tmp/src.bundle" "$here/../../testing/lab/regression.ps1" "$here/../../testing/lab/verdict.py" "winlab:${dir//\\//}/tools/"
  rm -rf "$tmp"
  set +e
  labps "& '$dir\\tools\\regression.ps1' -Source '$dir\\tools\\src.bundle' -Commit $commit -WorkDir '$dir\\work' $extra; exit \$LASTEXITCODE" | tr -d '\r'
  rc=${PIPESTATUS[0]}; set -e
  mkdir -p "$dest"
  scp -q -r -o LogLevel=ERROR "winlab:${dir//\\//}/work/run" "winlab:${dir//\\//}/work/summary.txt" "$dest/" || echo "winlab: evidence not fully copied to $dest" >&2
  if labps "if (Select-String -Quiet -Path '$dir\\work\\summary.txt' -Pattern '^(passed +restore|precondition failed)') { Remove-Item '$dir\\tools\\src.bundle'; Remove-Item '$lab_root\\hostspd.lab.lock'; exit 0 } else { exit 1 }"; then
    echo "winlab: lock released (restore passed or nothing changed); evidence in $dest"
  else
    die "restore not verified: lock KEPT, recover by hand (docs/lab/windows-lab.md §6)"
  fi
  return "$rc"
}

# LAB-007: two users signed in by Fast User Switching (the owner switches at the console when a
# line starting with OWNER asks), as regression() does: this checkout's scripts, the commit as a
# bundle, the lock released only if the restore check passed or nothing was changed. The run's
# summary, logs and LAB-004 evidence (no SIDs: the raw sinks stay on the lab) go to <local-dir>.
# Progress is line-buffered, so the OWNER lines show as they come.
two_users() {
  local commit run dir tmp rc dest extra
  commit=$(git rev-parse --verify "${1:?usage: winlab.sh two-users <commit> [local-dir] [-NoRegression|-Rehearse|-Remote]}^{commit}")
  extra=${3:-}; [[ "$extra" =~ ^(-NoRegression|-Rehearse|-Remote)?$ ]] || die "only -NoRegression, -Rehearse or -Remote may follow the local dir"
  # Git-ignored, so it lives in the main checkout even when this runs from a worktree.
  local pwfile="${WINLAB_ACCOUNTS:-$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/docs/lab/private/test-accounts.txt}"
  if [ "$extra" = -Remote ]; then [ -s "$pwfile" ] || die "-Remote needs $pwfile"; fi
  run=$(date +%Y%m%dT%H%M%S)-${commit:0:12}
  dest=${2:-experiments/LAB-007/raw/$run}
  dir="$lab_root\\hostspd\\LAB-007\\$run"
  tmp=$(mktemp -d)
  git update-ref refs/two-users/tmp "$commit"
  git bundle create -q "$tmp/src.bundle" refs/two-users/tmp; git update-ref -d refs/two-users/tmp
  labps "\$lock='$lab_root\\hostspd.lab.lock'
if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }
\$info=@{owner='$(git config user.name) two-users';item='LAB-007';branch='$(git branch --show-current)';commit='$commit';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(4).ToString('o');changes='LAB-007 run: hostspd-detector service, hosts fixture, Run values in the two test profiles, their sign-in and sign-out, tasks, C:\\ProgramData\\hostspd-lab007, then a LAB-004 run'} | ConvertTo-Json -Compress
\$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close()
New-Item -ItemType Directory -Force '$dir\\tools' | Out-Null" || { rm -rf "$tmp"; die "lock not acquired: two-users run not executed"; }
  scp -q -o LogLevel=ERROR "$tmp/src.bundle" "$here/../../testing/lab/two-users.ps1" "$here/../../testing/lab/agent-probe.ps1" \
    "$here/../../testing/lab/regression.ps1" "$here/../../testing/lab/verdict.py" "$here/../../testing/lab/session.ps1" "winlab:${dir//\\//}/tools/"
  rm -rf "$tmp"
  if [ "$extra" = -Remote ]; then
    # The passwords travel in a file (never a command line); two-users.ps1 deletes it on reading.
    scp -q -o LogLevel=ERROR "$pwfile" "winlab:${dir//\\//}/tools/pw.txt"
    extra="-PasswordFile '$dir\\tools\\pw.txt'"
    [ "${4:-}" = -NoRegression ] && extra="$extra -NoRegression"
  fi
  set +e
  labps "& '$dir\\tools\\two-users.ps1' -Source '$dir\\tools\\src.bundle' -Commit $commit -WorkDir '$dir\\work' -Operator '$(git config user.name)' $extra; exit \$LASTEXITCODE" | stdbuf -oL tr -d '\r'
  rc=${PIPESTATUS[0]}; set -e
  labps "Remove-Item -Force '$dir\\tools\\pw.txt' -ErrorAction SilentlyContinue" >/dev/null || true
  mkdir -p "$dest/logs"
  scp -q -o LogLevel=ERROR "winlab:${dir//\\//}/work/summary.txt" "$dest/" || echo "winlab: summary not copied" >&2
  for f in progress.log state-before.txt state-after.txt od14-lab004.csv; do
    scp -q -o LogLevel=ERROR "winlab:${dir//\\//}/work/logs/$f" "$dest/logs/" 2>/dev/null || true
  done
  if [ "$extra" != -NoRegression ]; then
    mkdir -p "$dest/lab004"
    scp -q -r -o LogLevel=ERROR "winlab:${dir//\\//}/work/lab004/run" "winlab:${dir//\\//}/work/lab004/summary.txt" "$dest/lab004/" || echo "winlab: LAB-004 evidence not fully copied" >&2
  fi
  if labps "if (Select-String -Quiet -Path '$dir\\work\\summary.txt' -Pattern '^(passed +restore|precondition failed)') { Remove-Item '$dir\\tools\\src.bundle'; Remove-Item '$lab_root\\hostspd.lab.lock'; exit 0 } else { exit 1 }"; then
    echo "winlab: lock released (restore passed or nothing changed); evidence in $dest"
  else
    die "restore not verified: lock KEPT, recover by hand (docs/lab/windows-lab.md §6)"
  fi
  return "$rc"
}

check() {
  ensure_tunnel
  local code tok n
  code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' \
    -H 'Accept: application/json, text/event-stream' --data '{}' http://127.0.0.1:8000/mcp || true)
  [ "$code" = 401 ] || die "expected 401 without token, got $code"
  tok=$(fetch_token); [ -n "$tok" ] || die "could not read the token over SSH"
  n=$(WINLAB_MCP_TOKEN=$tok python3 "$here/mcp_call.py" tools | grep -c '^{"name"' || true)
  [ "$n" -gt 0 ] || die "MCP rejected the current token"
  echo "winlab: OK (tunnel up, auth enforced, $n tools)"
}

case "${1:-}" in
  run)
    shift; [ $# -gt 0 ] || die "usage: $0 run <command> [args]"; ensure_tunnel
    WINLAB_MCP_TOKEN=$(fetch_token); [ -n "$WINLAB_MCP_TOKEN" ] || die "could not read the token over SSH"
    export WINLAB_MCP_TOKEN
    exec "$@" ;;
  check) check ;;
  battery) shift; battery "$@" ;;
  regression) shift; regression "$@" ;;
  two-users) shift; two_users "$@" ;;
  rotate)
    scp -q "$here/Rotate-McpToken.ps1" 'winlab:C:/AgentLab/Workspace/hostspd/Rotate-McpToken.ps1'
    set +e
    ssh -o BatchMode=yes winlab 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\AgentLab\Workspace\hostspd\Rotate-McpToken.ps1' | tr -d '\r'
    rc=${PIPESTATUS[0]}; set -e
    [ "$rc" = 0 ] || die "rotation not applied (exit $rc); SSH access unaffected"
    check
    echo "winlab: running agent sessions keep the old token: restart them with '$0 run <agent>'" ;;
  install-tunnel)
    mkdir -p ~/.config/systemd/user
    install -m 644 "$here/$unit" ~/.config/systemd/user/"$unit"
    systemctl --user daemon-reload
    # A hand-started forward would hold the port; the unit takes over.
    pkill -f 'ssh .*-L 127.0.0.1:8000:127.0.0.1:8000 winlab' || true
    systemctl --user enable --now "$unit"
    check ;;
  *) sed -n '2,9p' "$0"; exit 2 ;;
esac
