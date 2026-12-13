#!/usr/bin/env bash
# A11Y-01 manual lab runs (from AGT-01's): sends HEAD as a bundle and builds on the lab; runs PowerShell there.
set -euo pipefail
labps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -t UTF-16LE | base64 -w0)" | tr -d '\r'; }
W='C:\AgentLab\Workspace\hostspd\A11Y-01'
case "$1" in
  ps) shift; labps "$*" ;;
  sync)
    cd "$(git rev-parse --show-toplevel)"
    t=$(mktemp -d); git bundle create -q "$t/s.bundle" HEAD
    labps "New-Item -ItemType Directory -Force '$W' | Out-Null"
    scp -q -o LogLevel=ERROR "$t/s.bundle" "winlab:C:/AgentLab/Workspace/hostspd/A11Y-01/s.bundle"; rm -rf "$t"
    labps "Set-Location '$W'; if (-not (Test-Path src)) { git clone -q s.bundle src 2>&1 } ; Set-Location src; git fetch -q ../s.bundle HEAD 2>&1; git checkout -q -f FETCH_HEAD 2>&1; git log --oneline -1" ;;
  push) for f in agt.ps1 probe.ps1 narrate.ps1; do scp -q -o LogLevel=ERROR "$(dirname "$0")/$f" "winlab:C:/AgentLab/Workspace/hostspd/A11Y-01/$f"; done; echo pushed ;;
  agt) shift; labps "& '$W\agt.ps1' $*" ;;
  pull) scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/A11Y-01/out/$2" "$3" ;;
  build) shift; labps "Set-Location '$W\src'; \$env:CARGO_TERM_COLOR='never'; cargo build --release --locked -p hostspd-agent $* 2>&1 | Select-Object -Last 60; 'exit ' + \$LASTEXITCODE" ;;
  cargo) shift; labps "Set-Location '$W\src'; \$env:CARGO_TERM_COLOR='never'; cargo $* 2>&1 | Select-Object -Last 80; 'exit ' + \$LASTEXITCODE" ;;
esac
