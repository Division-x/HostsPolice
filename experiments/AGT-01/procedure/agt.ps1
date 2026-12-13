# AGT-01 lab driver (runs elevated over SSH). Usage: agt.ps1 <cmd> [arg]
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\AGT-01'; $Bin = "$W\bin"; $Svc = 'hostspd-agt01'
$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$user = (Get-CimInstance Win32_ComputerSystem).UserName
function InSession([string]$exe, [string]$argv, [string]$task, [switch]$Wait) {
  $a = New-ScheduledTaskAction -Execute $exe -Argument $argv
  $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
  $s = New-ScheduledTaskSettingsSet -Hidden -ExecutionTimeLimit (New-TimeSpan -Hours 3) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
  Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null
  Start-ScheduledTask -TaskName $task
  if ($Wait) { $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-ScheduledTask $task).State -eq 'Running' -and ((Get-Date)-$t).TotalSeconds -lt 60); "task result: $((Get-ScheduledTaskInfo $task).LastTaskResult)" | Out-Host; Unregister-ScheduledTask $task -Confirm:$false }
}
function Probe([string]$mode, [string]$arg) {
  $out = "$W\out\$mode"; Remove-Item "$out*" -Force -ErrorAction SilentlyContinue
  InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\probe.ps1`" -Mode $mode -Arg `"$arg`" -Out `"$out`"" 'hostspd-agt01-probe' -Wait
  $out
}
switch ($Cmd) {
  'setup' {
    New-Item -ItemType Directory -Force $Bin, "$W\out" | Out-Null
    icacls "$W\out" /grant "${user}:(OI)(CI)M" | Out-Null
    Copy-Item "$W\src\target\release\hostspd-agent.exe", "$W\src\target\release\hostspd-service.exe" $Bin -Force
    if (-not (Get-Service $Svc -EA 0)) {
      sc.exe create $Svc binPath= "`"$Bin\hostspd-service.exe`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
      sc.exe sidtype $Svc unrestricted | Out-Null; sc.exe privs $Svc SeChangeNotifyPrivilege | Out-Null
      $sid = (New-Object Security.Principal.NTAccount("NT SERVICE\$Svc")).Translate([Security.Principal.SecurityIdentifier]).Value
      icacls $Bin /grant "*${sid}:(OI)(CI)RX" | Out-Null
    }
    if (-not (Test-Path "$W\state\hosts.orig")) { Copy-Item $hosts "$W\state\hosts.orig" }
    $orig = [IO.File]::ReadAllBytes("$W\state\hosts.orig")
    $fx = "`r`n192.0.2.10 agt01-a.hostspd.test`r`n0.0.0.0 agt01-b.hostspd.test`r`n::1 agt01-c.hostspd.test`r`n192.0.2.11 agt01-d.hostspd.test`r`n192.0.2.12 agt01-d.hostspd.test`r`n"
    [IO.File]::WriteAllBytes($hosts, $orig + [Text.Encoding]::ASCII.GetBytes($fx)); ipconfig /flushdns | Out-Null
    'setup ok'
  }
  'svc-start' { sc.exe start $Svc | Out-Null; Start-Sleep 3; (Get-Service $Svc).Status }
  'svc-stop' { sc.exe stop $Svc | Out-Null; Start-Sleep 3; (Get-Service $Svc).Status }
  'agent' { InSession "$Bin\hostspd-agent.exe" "--service $Svc $Arg" 'hostspd-agt01-agent'; Start-Sleep 2; Get-Process hostspd-agent -EA 0 | % { "pid $($_.Id) session $($_.SessionId) ws $([int]($_.WorkingSet64/1MB))MB" } }
  'agent-stop' { Stop-ScheduledTask hostspd-agt01-agent -EA 0; Get-Process hostspd-agent -EA 0 | Stop-Process -Force; Unregister-ScheduledTask hostspd-agt01-agent -Confirm:$false -EA 0; 'stopped' }
  'resolve' { $o = Probe 'resolve' $Arg; Get-Content $o -EA 0 }
  'uia' { $o = Probe 'uia' ''; Get-Content $o -Encoding UTF8 -EA 0 }
  'resolve4' { $o = Probe 'resolve4' $Arg; Get-Content $o -EA 0 }
  'linger' { $o = Probe 'linger' $Arg; Get-Content $o -EA 0 }
  'wins' { $o = Probe 'wins' ''; Get-Content $o -Encoding UTF8 -EA 0 }
  'fullscreen' { InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\fullscreen.ps1`" -Sec $Arg" 'hostspd-agt01-fs'; 'started' }
  'fs-clean' { Unregister-ScheduledTask hostspd-agt01-fs -Confirm:$false -EA 0; 'ok' }
  'focus' { $o = Probe 'focus' $Arg; Get-Content $o -EA 0 }
  'esc' { $o = Probe 'esc' ''; Get-Content $o -EA 0 }
  'measure' { & "$W\measure.ps1" -Sec ([int]($Arg -split ':')[0]) -Label ($Arg -split ':')[1] }
  'tray' { $o = Probe 'tray' $Arg; Get-Content $o -Encoding UTF8 -EA 0 }
  'invoke' { $o = Probe 'invoke' $Arg; Get-Content $o -EA 0 }
  'capture' { $o = Probe 'capture' ''; Get-Content "$o.txt" -EA 0 }
  'teardown' {
    & $PSCommandPath agent-stop | Out-Null
    Get-ScheduledTask 'hostspd-agt01*' -EA 0 | % { Stop-ScheduledTask $_.TaskName -EA 0; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
    if (Get-Service $Svc -EA 0) { sc.exe stop $Svc | Out-Null; Start-Sleep 3; sc.exe delete $Svc | Out-Null }
    if (Test-Path "$W\state\hosts.orig") { [IO.File]::WriteAllBytes($hosts, [IO.File]::ReadAllBytes("$W\state\hosts.orig")); ipconfig /flushdns | Out-Null; Remove-Item "$W\state\hosts.orig" }
    'teardown ok'
  }
}
