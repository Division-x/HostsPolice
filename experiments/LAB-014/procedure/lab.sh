#!/usr/bin/env bash
# LAB-014 lab runs (AGT-04's lab.sh): sends HEAD as a bundle and builds on the lab; runs PowerShell there.
set -euo pipefail
labps() { ssh -o BatchMode=yes -o LogLevel=ERROR winlab "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf '%s' "\$ProgressPreference='SilentlyContinue'; $1" | iconv -f UTF-8 -t UTF-16LE | base64 -w0)" | tr -d '\r'; }
W='C:\AgentLab\Workspace\hostspd\LAB-014'
case "$1" in
  ps) shift; labps "$*" ;;
  sync)
    cd "$(git rev-parse --show-toplevel)"
    t=$(mktemp -d); git bundle create -q "$t/s.bundle" HEAD
    labps "New-Item -ItemType Directory -Force '$W' | Out-Null"
    scp -q -o LogLevel=ERROR "$t/s.bundle" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/s.bundle"; rm -rf "$t"
    labps "Set-Location '$W'; if (-not (Test-Path src)) { git clone -q s.bundle src 2>&1 } ; Set-Location src; git fetch -q ../s.bundle HEAD 2>&1; git checkout -q -f FETCH_HEAD 2>&1; git log --oneline -1" ;;
  push)
    d=$(dirname "$0")
    for f in ed.ps1 ../../LAB-012/procedure/probe.ps1 ../../../installer/smoke.ps1; do scp -q -o LogLevel=ERROR "$d/$f" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/$(basename $f)"; done
    scp -q -o LogLevel=ERROR "$d/../../FX-22/procedure/uac.ps1" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/uac.ps1"; echo pushed ;;
  ed) shift; labps "& '$W\ed.ps1' $*" ;;
  pull) scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/out/$2" "$3" ;;
  build) shift; labps "Set-Location '$W\src'; \$env:CARGO_TERM_COLOR='never'; cargo build --release --locked -p hostspd-agent -p hostspd-service -p hostspd-writer $* 2>&1 | Select-Object -Last 40; 'exit ' + \$LASTEXITCODE" ;;
esac
