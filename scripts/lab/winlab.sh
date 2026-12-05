#!/usr/bin/env bash
# Keeps access to the windows-lab MCP (docs/lab/windows-lab.md §1):
#   winlab.sh run <cmd> [args] run the agent CLI (or any command) with a freshly fetched token
#   winlab.sh check            tunnel up, 401 without token, tools listed with token
#   winlab.sh rotate           new token on the lab, verified, automatic rollback; then check
#   winlab.sh install-tunnel   install/enable the supervised tunnel (systemd --user)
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
  rotate)
    scp -q "$here/Rotate-McpToken.ps1" 'winlab:C:/AgentLab/Workspace/hostspd/Rotate-McpToken.ps1'
    set +e
    ssh -o BatchMode=yes winlab 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\AgentLab\Workspace\hostspd\Rotate-McpToken.ps1' | tr -d '\r'
    rc=${PIPESTATUS[0]}; set -e
    [ "$rc" = 0 ] || die "rotation not applied (exit $rc); SSH access unaffected"
    check
    echo "winlab: running Claude sessions keep the old token: restart them with '$0 run <agent>'" ;;
  install-tunnel)
    mkdir -p ~/.config/systemd/user
    install -m 644 "$here/$unit" ~/.config/systemd/user/"$unit"
    systemctl --user daemon-reload
    # A hand-started forward would hold the port; the unit takes over.
    pkill -f 'ssh .*-L 127.0.0.1:8000:127.0.0.1:8000 winlab' || true
    systemctl --user enable --now "$unit"
    check ;;
  *) sed -n '2,7p' "$0"; exit 2 ;;
esac
