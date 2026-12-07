# FX-16: the FX-11 stimuli (negatives and positives) under a file ETW session on the DNS-Client
# provider, as in FX-02, with the LAB-003 server and NRPT rule as ground truth. fx11.ps1 runs
# unchanged; no monitor runs (-MonitorPid is this script, -IdleSec 1: idle.json is meaningless
# and is not kept). Only fixture names (*.hostspd.test) and the fields the corpus reads leave the
# lab. Lab lock required. Restores hosts, NRPT, UDP/53 and the sessions, then checks them.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out,
      [Parameter(Mandatory)][string]$Python, [switch]$Quick)
$ErrorActionPreference = 'Stop'
$src = "$Root\src"; $gt = "$src\testing\windows\ground-truth"
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$session = 'hostspd-fx16'; $guid = '{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}'
$etl = "$Root\private\fx16-capture.etl"   # every process's names: never fetched
New-Item -ItemType Directory -Force $Out, "$Root\private" | Out-Null
function Get-State {
  [ordered]@{ hosts = (Get-FileHash $hosts).Hash; nrpt = @(Get-DnsClientNrptRule).Count
    udp53 = @(Get-NetUDPEndpoint -LocalPort 53 -ErrorAction SilentlyContinue).Count
    sessions = (@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }) -join ',') }
}
$before = Get-State
if ($before.hosts -ne $baseline -or $before.sessions) { throw "not at baseline: $($before | ConvertTo-Json -Compress)" }
try {
  $r = Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{
    CommandLine = "$Python $gt\dns_server.py 127.0.0.53 $Out\dns-log.jsonl"; CurrentDirectory = $Root }
  Set-Content "$Root\dns_server.pid" $r.ProcessId
  & "$gt\nrpt-add.ps1"
  Start-Sleep 2
  logman start $session -p $guid 0xffffffffffffffff 0xff -o $etl -ets | Out-Null
  $short = if ($Quick) { @{ NoHosts = 8; Toggle = 2; PlainReps = 1; PosReps = 4 } } else { @{} }
  & "$src\experiments\FX-11\procedure\fx11.ps1" -Out $Out -MonitorPid $PID -IdleSec 1 @short
  # Buffers lost and written, from logman (its labels are localized: "perdidos"/"lost").
  $q = logman query $session -ets
  $lost = ($q | Select-String '(perdidos|lost)\s*:\s*(\d+)').Matches | ForEach-Object { $_.Groups[2].Value }
  $written = ($q | Select-String '(escritos|written)\s*:\s*(\d+)').Matches | ForEach-Object { $_.Groups[2].Value }
  "buffers_lost=$lost buffers_written=$written" | Set-Content "$Out\loss.txt"
} finally {
  logman stop $session -ets 2>&1 | Out-Null
  & "$gt\nrpt-remove.ps1" -PidFile "$Root\dns_server.pid" | Set-Content "$Out\ground-truth-removed.txt"
  Remove-Item "$Out\idle.json" -ErrorAction SilentlyContinue
  $after = Get-State
  $changed = @($before.Keys | Where-Object { "$($before[$_])" -ne "$($after[$_])" })
  "restore: changed=[$($changed -join ',')] ok=$($changed.Count -eq 0)" | Tee-Object "$Out\restore-state.txt"
}
$keep = 'QueryName', 'QueryType', 'QueryOptions', 'Status', 'QueryStatus', 'QueryResults', 'ClientPID', 'QueryBlob'
Get-WinEvent -Path $etl -Oldest | ForEach-Object {
  $x = [xml]$_.ToXml(); $d = [ordered]@{}
  foreach ($e in $x.Event.EventData.Data) { if ($keep -contains $e.Name) { $d[$e.Name] = $e.'#text' } }
  if ("$($d['QueryName'])" -notlike '*.hostspd.test') { return }   # only fixture names leave the lab
  [ordered]@{ ms = ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds(); id = $_.Id; v = $_.Version; pid = $_.ProcessId; data = $d } | ConvertTo-Json -Compress -Depth 4
} | Set-Content "$Out\events.jsonl" -Encoding utf8
Get-FileHash $etl | ForEach-Object { "$($_.Hash)  fx16-capture.etl (kept on the lab)" } | Set-Content "$Out\etl.sha256"
"events exported: $((Get-Content "$Out\events.jsonl").Count)"
