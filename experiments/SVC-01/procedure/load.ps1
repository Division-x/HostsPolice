# SVC-01 load soak: the service under sustained load, run by the agent alone (no wall-clock
# soak). Installs hostspd-service (lab-sink build) as ADR-0016 says; 4 workers resolve 4 hosts
# names, $PerWorker times each; every 10 s the service's working set, private bytes, handles and
# PID are sampled. Then stop through the SCM, SCM events, restore. Lab lock required.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out, [int]$PerWorker = 25000)
$ErrorActionPreference = 'Continue'
$svc = 'hostspd-detector'; $bin = "$Root\bin"; $exe = "$bin\hostspd-service.exe"
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$names = 1..4 | ForEach-Object { "ld$_.svc01.hostspd.test" }
New-Item -ItemType Directory -Force "$Out\svc" | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline -or (Get-Service $svc -ErrorAction SilentlyContinue)) { 'not at baseline'; exit 1 }
$sessionsBefore = (@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }) -join ',')
"service_sha256=$((Get-FileHash $exe).Hash) per_worker=$PerWorker workers=4" | Set-Content "$Out\setup.txt"
$t0 = Get-Date; $ssid = $null; $workers = @()
try {
  [IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd SVC-01 load`r`n" + (($names | ForEach-Object -Begin { $i = 190 } -Process { $i++; "192.0.2.$i $_" }) -join "`r`n") + "`r`n", [Text.Encoding]::ASCII)
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  sc.exe create $svc binPath= "`"$exe`" --sink `"$Out\svc\sink.txt`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
  sc.exe sidtype $svc unrestricted | Out-Null
  sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
  $ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$svc")).Translate([Security.Principal.SecurityIdentifier]).Value
  icacls $bin /grant "*${ssid}:(OI)(CI)RX" | Out-Null
  icacls "$Out\svc" /grant "*${ssid}:(OI)(CI)M" | Out-Null
  sc.exe start $svc | Out-Null
  Start-Sleep 3
  $svcPid = (Get-CimInstance Win32_Service -Filter "Name='$svc'").ProcessId
  $workers = foreach ($n in $names) {
    Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\load-worker.ps1`" -Name $n -Count $PerWorker -Out `"$Out\worker-$n.txt`"" -PassThru -WindowStyle Hidden
  }
  do {
    $s = Get-CimInstance Win32_Service -Filter "Name='$svc'"
    $p = Get-Process -Id $s.ProcessId -ErrorAction SilentlyContinue
    "$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())`t$($s.State)`t$($s.ProcessId)`t$($p.WorkingSet64)`t$($p.PrivateMemorySize64)`t$($p.HandleCount)" | Add-Content "$Out\sampler.tsv"
    Start-Sleep 10
  } while (@($workers | Where-Object { -not $_.HasExited }).Count -gt 0)
  Start-Sleep 5
  $stopAt = Get-Date
  sc.exe stop $svc | Out-Null
  $w = Get-Date
  do { Start-Sleep -Milliseconds 200; $s = Get-CimInstance Win32_Service -Filter "Name='$svc'" } while ($s.State -ne 'Stopped' -and ((Get-Date) - $w).TotalSeconds -lt 60)
  Start-Sleep 2
  $scm = @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Service Control Manager'; Id = 7031, 7034; StartTime = $t0 } -ErrorAction SilentlyContinue | Where-Object { $_.Properties[0].Value -eq $svc })
  @("state=$($s.State) exit=$($s.ExitCode) specific=$($s.ServiceSpecificExitCode) first_pid=$svcPid",
    "scm_7031_7034=$($scm.Count)",
    "etw_sessions_after_stop=$(@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }).Count)") | Set-Content "$Out\svc\stop.txt"
} finally {
  $workers | Where-Object { -not $_.HasExited } | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
  if ((Get-Service $svc -ErrorAction SilentlyContinue).Status -eq 'Running') { sc.exe stop $svc | Out-Null; Start-Sleep 3 }
  sc.exe delete $svc | Out-Null
  if ($ssid) { icacls $bin /remove "*$ssid" | Out-Null }
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  foreach ($x in @(logman query -ets | Where-Object { $_ -match '^\s*hostspd' } | ForEach-Object { ($_.Trim() -split '\s+')[0] })) {
    if ($sessionsBefore -notmatch [regex]::Escape($x)) { logman stop $x -ets 2>&1 | Out-Null }
  }
  "service_left=$([bool](Get-Service $svc -ErrorAction SilentlyContinue)) hosts_restored=$((Get-FileHash $hosts).Hash -eq $baseline) sessions=$(@(logman query -ets | Select-String hostspd).Count)" | Tee-Object "$Out\restore.txt"
}
# Per-name detection counts only (the sink lines hold SIDs): the raw sink stays on the lab.
$counts = @{}; foreach ($n in $names) { $counts[$n] = 0 }
foreach ($l in [IO.File]::ReadLines("$Out\svc\sink.txt")) { $n = ($l -split ' ', 3)[1]; if ($counts.ContainsKey($n) -and $l -match '\| Confirmed') { $counts[$n]++ } }
$names | ForEach-Object { "$_`t$($counts[$_])" } | Set-Content "$Out\svc\detections.tsv"
New-Item -ItemType Directory -Force "$Root\private" | Out-Null
Move-Item "$Out\svc\sink.txt" "$Root\private\load-sink-raw.txt" -Force
Get-Content "$Out\svc\stop.txt", "$Out\svc\detections.tsv"
