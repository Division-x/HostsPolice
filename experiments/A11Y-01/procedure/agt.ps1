# A11Y-01 lab driver (based on AGT-01's) (runs elevated over SSH). Usage: agt.ps1 <cmd> [arg]
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\A11Y-01'; $Bin = "$W\bin"; $Svc = 'hostspd-a11y01'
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
  InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\probe.ps1`" -Mode $mode -Arg `"$arg`" -Out `"$out`"" 'hostspd-a11y01-probe' -Wait
  $out
}
switch ($Cmd) {
  'setup' {
    New-Item -ItemType Directory -Force $Bin, "$W\out", "$W\state" | Out-Null
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value
    if (-not (Test-Path "$W\state\narrator.reg")) {
      reg export "HKU\$sid\Software\Microsoft\Narrator" "$W\state\narrator.reg" /y | Out-Null
      reg export "HKU\$sid\Software\Microsoft\Windows NT\CurrentVersion\Accessibility" "$W\state\accessibility.reg" /y | Out-Null
      reg export "HKU\$sid\Control Panel\Accessibility" "$W\state\cpaccessibility.reg" /y | Out-Null
    }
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
    $fx = "`r`n192.0.2.10 a11y01-a.hostspd.test`r`n0.0.0.0 a11y01-b.hostspd.test`r`n::1 a11y01-c.hostspd.test`r`n192.0.2.11 a11y01-d.hostspd.test`r`n192.0.2.12 a11y01-d.hostspd.test`r`n"
    [IO.File]::WriteAllBytes($hosts, $orig + [Text.Encoding]::ASCII.GetBytes($fx)); ipconfig /flushdns | Out-Null
    'setup ok'
  }
  'svc-start' { sc.exe start $Svc | Out-Null; Start-Sleep 3; (Get-Service $Svc).Status }
  'svc-stop' { sc.exe stop $Svc | Out-Null; Start-Sleep 3; (Get-Service $Svc).Status }
  'agent' { InSession "$Bin\hostspd-agent.exe" "--service $Svc --settings `"$W\out\cfg\settings.ini`" $Arg" 'hostspd-a11y01-agent'; Start-Sleep 2; Get-Process hostspd-agent -EA 0 | % { "pid $($_.Id) session $($_.SessionId) ws $([int]($_.WorkingSet64/1MB))MB" } }
  'agent-stop' { Stop-ScheduledTask hostspd-a11y01-agent -EA 0; Get-Process hostspd-agent -EA 0 | Stop-Process -Force; Unregister-ScheduledTask hostspd-a11y01-agent -Confirm:$false -EA 0; 'stopped' }
  'resolve' { $o = Probe 'resolve' $Arg; Get-Content $o -EA 0 }
  'flags' { $o = Probe 'flags' ''; Get-Content $o -Encoding UTF8 -EA 0 }
  'uia' { $o = Probe 'uia' ''; Get-Content $o -Encoding UTF8 -EA 0 }
  'resolve4' { $o = Probe 'resolve4' $Arg; Get-Content $o -EA 0 }
  'linger' { $o = Probe 'linger' $Arg; Get-Content $o -EA 0 }
  'wins' { $o = Probe 'wins' ''; Get-Content $o -Encoding UTF8 -EA 0 }
  'fullscreen' { InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\fullscreen.ps1`" -Sec $Arg" 'hostspd-a11y01-fs'; 'started' }
  'fs-clean' { Unregister-ScheduledTask hostspd-a11y01-fs -Confirm:$false -EA 0; 'ok' }
  'focus' { $o = Probe 'focus' $Arg; Get-Content $o -EA 0 }
  'esc' { $o = Probe 'esc' ''; Get-Content $o -EA 0 }
  'measure' { & "$W\measure.ps1" -Sec ([int]($Arg -split ':')[0]) -Label ($Arg -split ':')[1] }
  'tray' { $o = Probe 'tray' $Arg; Get-Content $o -Encoding UTF8 -EA 0 }
  'invoke' { $o = Probe 'invoke' $Arg; Get-Content $o -EA 0 }
  'settings' { $o = Probe 'settings' "$Bin\hostspd-agent.exe"; Get-Content "$o.txt" -EA 0 }
  'act' { $o = Probe 'act' $Arg; Get-Content $o -Encoding UTF8 -EA 0 }
  'file' { Get-ChildItem "$W\out\cfg" -EA 0 | % { "== $($_.Name)"; Get-Content $_.FullName } }
  'reg' {
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value; $H = "Registry::HKEY_USERS\$sid"
    "run $((Get-ItemProperty "$H\Software\Microsoft\Windows\CurrentVersion\Run" -Name hostspd-agent -EA 0).'hostspd-agent' -replace '^.*\\','...\')"
    "aumid $(Test-Path "$H\Software\Classes\AppUserModelId\hostspd.agent") $((Get-ItemProperty "$H\Software\Classes\AppUserModelId\hostspd.agent" -EA 0).DisplayName)"
    "notif $(@(Get-ChildItem "$H\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings" -EA 0 | ? { $_.PSChildName -like 'hostspd*' }).Count)"
  }
  'keys' { $o = Probe 'keys' $Arg; Get-Content $o -Encoding UTF8 -EA 0 }
  'audio' { $o = Probe 'audio' $Arg; Get-Content $o -EA 0 }
  'rects' { $o = Probe 'rects' ''; Get-Content $o -Encoding UTF8 -EA 0 }
  'toasts' { $o = Probe 'toasts' $Arg; Get-Content $o -EA 0 }
  'capture' { $o = Probe 'capture' ''; Get-Content "$o.txt" -EA 0 }
  'narrate' {
    # Arg: discover|run. Up to 4 minutes; the probe mutes and restores the audio itself.
    $out = "$W\out\narrate-$Arg.txt"; Remove-Item "$out*" -Force -EA 0; $task = 'hostspd-a11y01-narrate'
    $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\narrate.ps1`" -Mode $Arg -Agent `"$Bin\hostspd-agent.exe`" -Name a11y01-a.hostspd.test -Out `"$out`""
    $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
    $s = New-ScheduledTaskSettingsSet -Hidden -ExecutionTimeLimit (New-TimeSpan -Minutes 10) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
    Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null; Start-ScheduledTask -TaskName $task
    $t = Get-Date; do { Start-Sleep 1 } while ((Get-ScheduledTask $task).State -eq 'Running' -and ((Get-Date)-$t).TotalSeconds -lt 240)
    "task state: $((Get-ScheduledTask $task).State) result: $((Get-ScheduledTaskInfo $task).LastTaskResult)"
    Stop-ScheduledTask $task -EA 0; Unregister-ScheduledTask $task -Confirm:$false
    Get-Content $out -Encoding UTF8 -EA 0
    $pend = Select-String -Path $out -Pattern 'RESTORE PENDING mute=(\w+)' -EA 0
    if ($pend) {
      Get-Process Narrator -EA 0 | Stop-Process -Force; Start-Sleep 1; 'narrator killed by the driver'
      $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\narrate.ps1`" -Mode unmute -Name $($pend.Matches[0].Groups[1].Value) -Out `"$out.unmute`""
      Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null; Start-ScheduledTask -TaskName $task
      $t = Get-Date; do { Start-Sleep 1 } while ((Get-ScheduledTask $task).State -eq 'Running' -and ((Get-Date)-$t).TotalSeconds -lt 60)
      Unregister-ScheduledTask $task -Confirm:$false; Get-Content "$out.unmute" -EA 0
    }
  }
  'a11ystate' {
    # The console user's Narrator and accessibility keys (values only), to compare before/after.
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value; $H = "Registry::HKEY_USERS\$sid"
    foreach ($k in 'Software\Microsoft\Narrator', 'Software\Microsoft\Windows NT\CurrentVersion\Accessibility', 'Software\Microsoft\Windows NT\CurrentVersion\AccessibilityTemp', 'Control Panel\Accessibility') {
      if (-not (Test-Path "$H\$k")) { "$k : absent"; continue }
      foreach ($i in @(Get-Item "$H\$k") + @(Get-ChildItem "$H\$k" -Recurse -EA 0)) {
        foreach ($v in $i.GetValueNames()) { "$($i.Name -replace '^HKEY_USERS\\[^\\]+\\','')\$v = $($i.GetValue($v))" } }
    }
    "narrator running: $(@(Get-Process Narrator -EA 0).Count)"
  }
  'teardown' {
    & $PSCommandPath agent-stop | Out-Null
    Get-ScheduledTask 'hostspd-a11y01-narrate' -EA 0 | % { Stop-ScheduledTask $_.TaskName -EA 0 }
    Get-ScheduledTask 'hostspd-a11y01*' -EA 0 | % { Stop-ScheduledTask $_.TaskName -EA 0; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value; $H = "Registry::HKEY_USERS\$sid"
    Remove-ItemProperty "$H\Software\Microsoft\Windows\CurrentVersion\Run" -Name hostspd-agent -EA 0
    Remove-Item "$H\Software\Classes\AppUserModelId\hostspd.agent" -Recurse -EA 0
    Get-ChildItem "$H\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings" -EA 0 | ? { $_.PSChildName -like 'hostspd*' } | Remove-Item -Recurse
    Get-ChildItem "$H\Control Panel\NotifyIconSettings" -EA 0 | ? { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like "$W*" } | Remove-Item -Recurse
    Remove-Item -Recurse "$W\out\cfg" -EA 0
    # Narrator writes its defaults on first start: put back the keys exported before the runs
    # (AccessibilityTemp was absent before them on this lab).
    Get-Process Narrator -EA 0 | Stop-Process -Force
    if (Test-Path "$W\state\narrator.reg") {
      Remove-Item "$H\Software\Microsoft\Narrator", "$H\Software\Microsoft\Windows NT\CurrentVersion\AccessibilityTemp" -Recurse -Force -EA 0
      foreach ($f in 'narrator', 'accessibility', 'cpaccessibility') { reg import "$W\state\$f.reg" 2>&1 | Out-Null; Remove-Item "$W\state\$f.reg" }
    }
    if (Get-Service $Svc -EA 0) { sc.exe stop $Svc | Out-Null; Start-Sleep 3; sc.exe delete $Svc | Out-Null }
    if (Test-Path "$W\state\hosts.orig") { [IO.File]::WriteAllBytes($hosts, [IO.File]::ReadAllBytes("$W\state\hosts.orig")); ipconfig /flushdns | Out-Null; Remove-Item "$W\state\hosts.orig" }
    'teardown ok'
  }
}
