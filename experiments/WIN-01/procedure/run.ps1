# WIN-01 acceptance in the lab: the FX-11 protocol (OD-08 budget, LAB-003 ground truth) and the
# FX-15 protocol (forged events) through hostspd-win + hostspd-core, using the
# `crates/win/examples/console.rs` harness as the monitor. The PoC only dumps and forges (FX-15).
# Lab lock required (held by the caller). Restores hosts, NRPT, the ground-truth server, the
# FX-15 user and every hostspd-* session; compares the state before and after.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out,
      [Parameter(Mandatory)][string]$Python)
$ErrorActionPreference = 'Continue'
$src = "$Root\src"
$console = "$src\target\release\examples\console.exe"
$poc = "$src\target\release\poc-hostspd-monitor.exe"
$gt = "$src\testing\windows\ground-truth"
New-Item -ItemType Directory -Force "$Out\fx11", "$Out\fx15" | Out-Null

function Get-State {
  [ordered]@{
    hosts = (Get-FileHash C:\Windows\System32\drivers\etc\hosts).Hash
    nrpt = @(Get-DnsClientNrptRule).Count
    udp53 = @(Get-NetUDPEndpoint -LocalPort 53 -ErrorAction SilentlyContinue).Count
    sessions = (@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }) -join ',')
    fx15_user = [bool](Get-LocalUser hostspd-fx15 -ErrorAction SilentlyContinue)
    tasks = @(Get-ScheduledTask -TaskName 'hostspd-*' -ErrorAction SilentlyContinue).Count
  }
}
$before = Get-State
@{ build = (Get-CimInstance Win32_OperatingSystem).BuildNumber
   ubr = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR
   console_sha256 = (Get-FileHash $console).Hash; poc_sha256 = (Get-FileHash $poc).Hash
   state = $before } | ConvertTo-Json -Compress | Set-Content "$Out\state-before.json"

# FX-11 with the LAB-003 ground-truth server and NRPT rule.
try {
  $r = Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{
    CommandLine = "$Python $gt\dns_server.py 127.0.0.53 $Out\fx11\dns-log.jsonl"; CurrentDirectory = $Root }
  Set-Content "$Root\dns_server.pid" $r.ProcessId
  & "$gt\nrpt-add.ps1"
  Start-Sleep 2
  & "$src\experiments\FX-11\procedure\fx11.ps1" -Out "$Out\fx11" -Exe $console -Session hostspd-detector
} finally {
  & "$gt\nrpt-remove.ps1" -PidFile "$Root\dns_server.pid" | Set-Content "$Out\fx11\ground-truth-removed.txt"
}

# FX-15: the PoC forges and dumps; the WIN-01 harness classifies.
& "$src\experiments\FX-15\procedure\fx15.ps1" -Exe $poc -Monitor $console -Out "$Out\fx15"

foreach ($s in @(logman query -ets | Where-Object { $_ -match '^\s*hostspd' } | ForEach-Object { ($_.Trim() -split '\s+')[0] })) {
  if ($before.sessions -notmatch [regex]::Escape($s)) { logman stop $s -ets 2>&1 | Out-Null }
}
$after = Get-State
$changed = @($before.Keys | Where-Object { $before[$_] -ne $after[$_] })
"restore: changed=[$($changed -join ',')] ok=$($changed.Count -eq 0)" | Tee-Object "$Out\restore.txt"
