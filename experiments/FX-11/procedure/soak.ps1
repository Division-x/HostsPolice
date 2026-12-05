# FX-11 soak: the PoC monitor runs 24 h (SYSTEM, session 0, scheduled task hostspd-soak) while a
# low-rate load resolves a hosts name every second and a DNS name every 10 s. Every 5 minutes the
# monitor's working set, private bytes, handles, threads and CPU time are sampled. Lab lock required.
param([Parameter(Mandatory)][string]$Out, [int]$Hours = 24)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$exe = 'C:\AgentLab\Workspace\hostspd\POC-01\src\target\release\poc-hostspd-monitor.exe'
New-Item -ItemType Directory -Force $Out | Out-Null
$secs = $Hours * 3600
[IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd FX-11 soak`r`n192.0.2.90 soak.hostspd.test`r`n", [Text.Encoding]::ASCII)
Start-Sleep 2; ipconfig /flushdns | Out-Null
$mon = Start-Process $exe -ArgumentList '--console', '--for', "$($secs + 60)" -RedirectStandardOutput "$Out\monitor.out" -RedirectStandardError "$Out\monitor.err" -PassThru -WindowStyle Hidden
Start-Sleep 3
$sw = [Diagnostics.Stopwatch]::StartNew(); $n = 0; $nextSample = 0; $errors = 0
while ($sw.Elapsed.TotalSeconds -lt $secs) {
  try { [Net.Dns]::GetHostAddresses('soak.hostspd.test') | Out-Null } catch { $errors++ }
  if ($n % 10 -eq 0) { try { [Net.Dns]::GetHostAddresses('www.example.com') | Out-Null } catch { $errors++ } }
  $n++
  if ($sw.Elapsed.TotalSeconds -ge $nextSample) {
    $p = Get-Process -Id $mon.Id -ErrorAction SilentlyContinue
    $row = if ($p) { [ordered]@{ t_s = [int]$sw.Elapsed.TotalSeconds; alive = $true; ws_mb = [Math]::Round($p.WorkingSet64 / 1MB, 2); private_mb = [Math]::Round($p.PrivateMemorySize64 / 1MB, 2); handles = $p.HandleCount; threads = $p.Threads.Count; cpu_ms = [int]$p.TotalProcessorTime.TotalMilliseconds; resolutions = $n; errors = $errors } }
           else { [ordered]@{ t_s = [int]$sw.Elapsed.TotalSeconds; alive = $false; resolutions = $n; errors = $errors } }
    $row | ConvertTo-Json -Compress | Add-Content "$Out\samples.jsonl"
    $nextSample += 300
  }
  Start-Sleep -Milliseconds 1000
}
$mon.WaitForExit(120000) | Out-Null
"exit_code=$($mon.ExitCode)" | Set-Content "$Out\monitor-exit.txt"
logman stop hostspd-poc -ets 2>&1 | Out-Null
Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
"done $(Get-Date -Format o) hosts=$((Get-FileHash $hosts).Hash)" | Set-Content "$Out\done.txt"
