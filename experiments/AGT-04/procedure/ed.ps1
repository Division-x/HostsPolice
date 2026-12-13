# AGT-04 lab driver (from AGT-02's), run elevated over SSH with the lab lock held. Test harness,
# not product code. Usage: ed.ps1 <cmd> [arg]. ASCII only (PowerShell 5.1).
#   setup            binaries to bin, the writer to Program Files\hostspd (OD-15), the detector
#                    service, hosts saved (bytes and SDDL) and a fixture appended in place
#   agent [args]     the agent in the console user's session (limited token)
#   show <surface>   a second start: --show editor|settings|menu
#   probe <mode> [arg]  probe.ps1 in the session (uia, capture, act, set, keys)
#   uac <yes|no|credentials>  answers the next UAC prompt (credentials: the temporary
#                    administrator hostspd-admin-t) (FX-22 uac.ps1 as SYSTEM on the secure desktop)
#   narrate          Narrator over the editor (Tab, toggle, row menu, discard)
#   state            hosts hash, SDDL and attributes against the saved ones; backups count
#   external <line>  appends a line to hosts in place, as another program would (F-35)
#   teardown         everything back; hosts byte-identical with its original SDDL
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\AGT-04'; $Bin = "$W\bin"; $Svc = 'hostspd-agt04'
$Hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$Pf = "$env:ProgramFiles\hostspd"; $Pd = "$env:ProgramData\hostspd"
$PsExec = 'C:\AgentLab\Tools\PSTools\PsExec64.exe'
$user = (Get-CimInstance Win32_ComputerSystem).UserName
function InSession([string]$exe, [string]$argv, [string]$task, [switch]$Wait) {
  $a = New-ScheduledTaskAction -Execute $exe -Argument $argv
  $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
  $s = New-ScheduledTaskSettingsSet -Hidden -ExecutionTimeLimit (New-TimeSpan -Hours 3) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
  Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null
  Start-ScheduledTask -TaskName $task
  if ($Wait) { $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-ScheduledTask $task).State -eq 'Running' -and ((Get-Date)-$t).TotalSeconds -lt 60); Unregister-ScheduledTask $task -Confirm:$false }
}
function Probe([string]$mode, [string]$arg) {
  $out = "$W\out\$mode"; Remove-Item "$out*" -Force -ErrorAction SilentlyContinue
  InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\probe.ps1`" -Mode $mode -Arg `"$arg`" -Out `"$out`"" 'hostspd-agt04-probe' -Wait
  if (Test-Path "$out.err") { "probe error: $(Get-Content "$out.err")" }
  $out
}
function State {
  $a = Get-Acl $Hosts; $o = Get-Content "$W\state\orig.txt" -ErrorAction SilentlyContinue
  $now = "sha256=$((Get-FileHash $Hosts).Hash) sddl=$($a.Sddl) attrs=$((Get-Item -Force $Hosts).Attributes)"
  "hosts $now"; if ($o) { "same as saved: $($now -eq $o)" }
  "backups: $(@(Get-ChildItem "$Pd\backups" -ErrorAction SilentlyContinue).Count)"
}
switch ($Cmd) {
  'setup' {
    if (Test-Path $Pf) { throw "$Pf exists" }; if (Test-Path $Pd) { throw "$Pd exists" }
    New-Item -ItemType Directory -Force $Bin, "$W\out", "$W\state", $Pf | Out-Null
    icacls "$W\out" /grant "${user}:(OI)(CI)M" | Out-Null
    Copy-Item "$W\src\target\release\hostspd-agent.exe", "$W\src\target\release\hostspd-service.exe" $Bin -Force
    Copy-Item "$W\src\target\release\hostspd-writer.exe" $Pf
    if (-not (Get-Service $Svc -ErrorAction SilentlyContinue)) {
      sc.exe create $Svc binPath= "`"$Bin\hostspd-service.exe`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
      sc.exe sidtype $Svc unrestricted | Out-Null; sc.exe privs $Svc SeChangeNotifyPrivilege | Out-Null
      $sid = (New-Object Security.Principal.NTAccount("NT SERVICE\$Svc")).Translate([Security.Principal.SecurityIdentifier]).Value
      icacls $Bin /grant "*${sid}:(OI)(CI)RX" | Out-Null
    }
    Copy-Item $Hosts "$W\state\hosts.orig"
    $a = Get-Acl $Hosts
    "sha256=$((Get-FileHash $Hosts).Hash) sddl=$($a.Sddl) attrs=$((Get-Item -Force $Hosts).Attributes)" | Set-Content "$W\state\orig.txt"
    $fx = "`r`n# hostspd AGT-04 lab fixture`r`n192.0.2.40 agt04-a.hostspd.test agt04-b.hostspd.test # lab`r`n#0.0.0.0 agt04-off.hostspd.test`r`n::1 agt04-v6.hostspd.test`r`n"
    $orig = [IO.File]::ReadAllBytes("$W\state\hosts.orig")
    [IO.File]::WriteAllBytes($Hosts, $orig + [Text.Encoding]::ASCII.GetBytes($fx)); ipconfig /flushdns | Out-Null
    "writer sha256 $((Get-FileHash "$Pf\hostspd-writer.exe").Hash)"
    'setup ok'
  }
  'svc-start' { sc.exe start $Svc | Out-Null; Start-Sleep 3; (Get-Service $Svc).Status }
  'agent' {
    InSession "$Bin\hostspd-agent.exe" "--service $Svc --settings `"$W\out\cfg\settings.ini`" $Arg" 'hostspd-agt04-agent'; Start-Sleep 2
    Get-Process hostspd-agent -ErrorAction SilentlyContinue | ForEach-Object { "pid $($_.Id) session $($_.SessionId) ws $([int]($_.WorkingSet64/1MB))MB" }
  }
  'show' { InSession "$Bin\hostspd-agent.exe" "--show $Arg" 'hostspd-agt04-show' -Wait; Start-Sleep 1; 'shown' }
  'agent-stop' { Stop-ScheduledTask hostspd-agt04-agent -ErrorAction SilentlyContinue; Get-Process hostspd-agent -ErrorAction SilentlyContinue | Stop-Process -Force; Unregister-ScheduledTask hostspd-agt04-agent -Confirm:$false -ErrorAction SilentlyContinue; 'stopped' }
  'probe' {
    $m, $a = $Arg -split '::', 2
    $o = Probe $m $a
    if (Test-Path $o) { Get-Content $o -Encoding UTF8 }; if (Test-Path "$o.txt") { Get-Content "$o.txt" -Encoding UTF8 }
  }
  'uac' {
    # The console user's session (another signed-in user may have an explorer too).
    $sess = (Get-Process hostspd-agent, explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -eq $user } | Select-Object -First 1).SessionId
    $uOut = "$W\out\uac-$Arg.txt"; Remove-Item $uOut -ErrorAction SilentlyContinue
    $more = ''
    if ($Arg -eq 'credentials') {
      # The temporary administrator's random password (secrets\admin.txt), copied for uac.ps1 to delete.
      $pf = "$W\secrets\pw-$([guid]::NewGuid().ToString('N')).txt"; Copy-Item "$W\secrets\admin.txt" $pf
      $more = " -AdminUser hostspd-admin-t -PwFile `"$pf`""
    }
    # In the foreground: OpenSSH ends every process of the connection when it closes. Run this
    # verb in the background on the caller's side, then press Save.
    Start-Process $PsExec -Wait -WindowStyle Hidden -ArgumentList "-accepteula -nobanner -s -i $sess -x powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\uac.ps1`" -Action $Arg -Out `"$uOut`" -WaitSec 60$more"
    Get-ChildItem "$W\secrets" -Filter 'pw-*' -ErrorAction SilentlyContinue | Remove-Item -Force
    Get-Content $uOut -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch '^\s+\[' }
  }
  'narrate' {
    # Narrator over the editor (narrate.ps1, from A11Y-01): up to 4 minutes; the probe mutes the
    # audio for the run and restores it; the recap text is read through UI Automation.
    $out = "$W\out\narrate.txt"; Remove-Item "$out*" -Force -ErrorAction SilentlyContinue; $task = 'hostspd-agt04-narrate'
    $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\narrate.ps1`" -Mode run -Agent `"$Bin\hostspd-agent.exe`" -Out `"$out`""
    $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
    $s = New-ScheduledTaskSettingsSet -Hidden -ExecutionTimeLimit (New-TimeSpan -Minutes 10) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
    Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null; Start-ScheduledTask -TaskName $task
    $t = Get-Date; do { Start-Sleep 1 } while ((Get-ScheduledTask $task).State -eq 'Running' -and ((Get-Date)-$t).TotalSeconds -lt 240)
    "task state: $((Get-ScheduledTask $task).State)"
    Stop-ScheduledTask $task -ErrorAction SilentlyContinue; Unregister-ScheduledTask $task -Confirm:$false
    Get-Content $out -Encoding UTF8 -ErrorAction SilentlyContinue
    if (Select-String -Path $out -Pattern 'RESTORE PENDING' -ErrorAction SilentlyContinue) { Get-Process Narrator -ErrorAction SilentlyContinue | Stop-Process -Force; 'narrator killed by the driver: unmute by hand (narrate.ps1 -Mode unmute)' }
    # A Narrator ended by force restarts itself unless its running mark is cleared: clear it, then
    # look again after 15 s, and close it and its settings window if it came back.
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value
    Set-ItemProperty "Registry::HKEY_USERS\$sid\Software\Microsoft\Narrator\NoRoam" -Name RunningState -Value 0 -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 15
    $back = @(Get-Process Narrator -ErrorAction SilentlyContinue)
    if ($back) { $back | Stop-Process -Force; Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force; Set-ItemProperty "Registry::HKEY_USERS\$sid\Software\Microsoft\Narrator\NoRoam" -Name RunningState -Value 0 }
    "narrator after 15 s: $($back.Count) (closed if any)"
  }
  'state' { State }
  'external' { [IO.File]::AppendAllText($Hosts, "$Arg`r`n"); 'appended' }
  'teardown' {
    & $PSCommandPath agent-stop | Out-Null
    Get-ScheduledTask 'hostspd-agt04*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask $_.TaskName -ErrorAction SilentlyContinue; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
    Get-Process hostspd-writer -ErrorAction SilentlyContinue | Stop-Process -Force
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value; $H = "Registry::HKEY_USERS\$sid"
    Get-ChildItem "$H\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue | Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like "$W*" } | Remove-Item -Recurse
    if (Get-Service $Svc -ErrorAction SilentlyContinue) { sc.exe stop $Svc | Out-Null; Start-Sleep 3; sc.exe delete $Svc | Out-Null }
    if (Test-Path "$W\state\hosts.orig") {
      # In place: hosts keeps the descriptor the writer put back, checked against the saved one.
      [IO.File]::WriteAllBytes($Hosts, [IO.File]::ReadAllBytes("$W\state\hosts.orig")); ipconfig /flushdns | Out-Null
    }
    if (Get-LocalUser hostspd-admin-t -ErrorAction SilentlyContinue) { Remove-LocalUser hostspd-admin-t }
    Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like '*\hostspd-admin-t' } | Remove-CimInstance -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $Pf, $Pd, "$W\out\cfg", "$W\secrets" -ErrorAction SilentlyContinue
    State
    "left: service=$([bool](Get-Service $Svc -ErrorAction SilentlyContinue)) folders=$(@($Pf, $Pd | Where-Object { Test-Path $_ }).Count) admin=$([bool](Get-LocalUser hostspd-admin-t -ErrorAction SilentlyContinue)) tasks=$(@(Get-ScheduledTask -TaskName 'hostspd-agt04*' -ErrorAction SilentlyContinue).Count) agents=$(@(Get-Process hostspd-agent -ErrorAction SilentlyContinue).Count)"
  }
}
