# BEN-01 lab driver: measurements of the INSTALLED product (F-40). Run elevated over SSH with the
# lab lock held by run.sh; LAB-014's ed.ps1 does install, fixture, users and teardown.
# Test harness, not product code. ASCII only (PowerShell 5.1). Usage: ben.ps1 <cmd> [arg] [arg2]
#   msi-time <msi> <n>   n cycles of msiexec /i then /x, each timed (ms); leaves nothing installed
#   sample <label> <s>   every second for <s> s: working set, private bytes and CPU time of the
#                        service and of the console user's agent; out\<label>.csv and a summary
#   load <name> <n>      starts 2 workers in the console user's session, each resolving <name> n times
#                        (SVC-01's load-worker.ps1); returns at once
#   load-done            waits for the workers, prints their counts
#   writer-watch <s>     samples hostspd-writer every 50 ms for <s> s: peak working set and lifetime
#   editor-time <n>      in the console user's session: n times, asks the agent for the editor
#                        (hostspd-agent --show editor), times until its window exists, closes it
param([string]$Cmd, [string]$Arg = '', [string]$Arg2 = '')
$W = 'C:\AgentLab\Workspace\hostspd\LAB-014'; $Out = "$W\out"; $Pf = "$env:ProgramFiles\hostspd"
$user = (Get-CimInstance Win32_ComputerSystem).UserName
New-Item -ItemType Directory -Force $Out | Out-Null
function InSession([string]$exe, [string]$argv, [string]$task, [switch]$Wait) {
  $a = New-ScheduledTaskAction -Execute $exe -Argument $argv
  $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
  $s = New-ScheduledTaskSettingsSet -Hidden -ExecutionTimeLimit (New-TimeSpan -Hours 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
  Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null
  Start-ScheduledTask -TaskName $task
  if ($Wait) { $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-ScheduledTask $task).State -eq 'Running' -and ((Get-Date)-$t).TotalSeconds -lt 600); Unregister-ScheduledTask $task -Confirm:$false }
}
function Agent { $s = (Get-Process explorer -IncludeUserName -EA 0 | Where-Object UserName -eq $user | Select-Object -First 1).SessionId; Get-Process hostspd-agent -EA 0 | Where-Object SessionId -eq $s | Select-Object -First 1 }
function Pct([double[]]$v, [double]$p) { $v = @($v | Sort-Object); if (-not $v.Count) { return 0 }; $v[[math]::Min($v.Count - 1, [math]::Floor($p * $v.Count))] }
switch ($Cmd) {
  'msi-time' {
    for ($i = 1; $i -le [int]$Arg2; $i++) {
      $t = Get-Date; $p = Start-Process msiexec -ArgumentList '/i', "`"$Arg`"", '/qn', '/norestart' -Wait -PassThru
      $ti = [int]((Get-Date) - $t).TotalMilliseconds; $ei = $p.ExitCode
      $code = (Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall' | Where-Object { (Get-ItemProperty $_.PSPath).DisplayName -eq 'HostsPolice' }).PSChildName
      $t = Get-Date; $p = Start-Process msiexec -ArgumentList '/x', $code, '/qn', '/norestart' -Wait -PassThru
      "cycle $i install_ms $ti exit $ei uninstall_ms $([int]((Get-Date) - $t).TotalMilliseconds) exit $($p.ExitCode)"
    }
    # ed.ps1 setup refuses a ProgramData\hostspd left from before: remove it when it holds no file.
    $Pd = "$env:ProgramData\hostspd"
    if ((Test-Path $Pd) -and -not (Get-ChildItem $Pd -Recurse -File -EA 0)) { Remove-Item $Pd -Recurse -Force; 'empty ProgramData\hostspd removed' }
  }
  'sample' {
    $n = [int]$Arg2; $cores = [Environment]::ProcessorCount; $rows = @()
    $svc = Get-Process hostspd-service -EA 0 | Select-Object -First 1; $ag = Agent
    if (-not $svc -or -not $ag) { "sample: service $([bool]$svc) agent $([bool]$ag)"; return }
    $c0 = @{ s = $svc.TotalProcessorTime.TotalMilliseconds; a = $ag.TotalProcessorTime.TotalMilliseconds }; $t0 = Get-Date
    for ($i = 0; $i -lt $n; $i++) {
      Start-Sleep -Seconds 1; $svc.Refresh(); $ag.Refresh()
      $rows += [pscustomobject]@{ t = [int]((Get-Date) - $t0).TotalSeconds; svc_ws = $svc.WorkingSet64; svc_priv = $svc.PrivateMemorySize64; svc_cpu_ms = $svc.TotalProcessorTime.TotalMilliseconds; svc_handles = $svc.HandleCount; agent_ws = $ag.WorkingSet64; agent_priv = $ag.PrivateMemorySize64; agent_cpu_ms = $ag.TotalProcessorTime.TotalMilliseconds; agent_handles = $ag.HandleCount }
    }
    $rows | Export-Csv -NoTypeInformation "$Out\$Arg.csv"
    $wall = ((Get-Date) - $t0).TotalMilliseconds
    foreach ($k in 'svc', 'agent') {
      $p = if ($k -eq 'svc') { $svc } else { $ag }; $cpu = $p.TotalProcessorTime.TotalMilliseconds - $c0[$k.Substring(0, 1)]
      $ws = @($rows | ForEach-Object { $_."${k}_ws" / 1MB })
      "{0} {1}: ws median {2:N1} MB max {3:N1} MB peak {4:N1} MB private {5:N1} MB handles {6} cpu {7:N0} ms in {8:N0} s = {9:N3} % of one core, {10:N3} % of {11} cores" -f $Arg, $k, (Pct $ws 0.5), ($ws | Measure-Object -Maximum).Maximum, ($p.PeakWorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB), $p.HandleCount, $cpu, ($wall / 1000), (100 * $cpu / $wall), (100 * $cpu / $wall / $cores), $cores
    }
  }
  'load' {
    Remove-Item "$Out\load-*.txt" -EA 0
    foreach ($i in 1, 2) { InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\load-worker.ps1`" -Name $Arg -Count $Arg2 -Out `"$Out\load-$i.txt`"" "hostspd-ben01-load-$i" }
    'load started'
  }
  'load-done' {
    $t = Get-Date; while (@(Get-ChildItem "$Out\load-*.txt" -EA 0).Count -lt 2 -and ((Get-Date) - $t).TotalSeconds -lt 900) { Start-Sleep 2 }
    foreach ($i in 1, 2) { Unregister-ScheduledTask "hostspd-ben01-load-$i" -Confirm:$false -EA 0 }
    Get-Content "$Out\load-*.txt" | ForEach-Object { $f = $_ -split "`t"; "worker $($f[0]) ok $($f[1]) failed $($f[2]) in $([int64]$f[4] - [int64]$f[3]) ms" }
  }
  'writer-watch' {
    $t = Get-Date; $peak = 0; $first = $null; $last = $null; $ids = @{}
    while (((Get-Date) - $t).TotalSeconds -lt [int]$Arg) {
      foreach ($w in @(Get-Process hostspd-writer -EA 0)) { $ids[$w.Id] = 1; if (-not $first) { $first = Get-Date }; $last = Get-Date; try { $peak = [math]::Max($peak, $w.PeakWorkingSet64) } catch {} }
      Start-Sleep -Milliseconds 50
    }
    "writer processes $($ids.Count) peak working set $('{0:N1}' -f ($peak / 1MB)) MB seen for $(if ($first) { [int]($last - $first).TotalMilliseconds } else { 0 }) ms"
  }
  'editor-time' {
    $f = "$Out\editor-time.txt"; Remove-Item $f -EA 0
    icacls $Out /grant "${user}:(OI)(CI)M" | Out-Null
    InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\editor-time.ps1`" -Exe `"$Pf\hostspd-agent.exe`" -N $Arg -Out `"$f`"" 'hostspd-ben01-editor' -Wait
    Get-Content $f -EA 0
  }
}
