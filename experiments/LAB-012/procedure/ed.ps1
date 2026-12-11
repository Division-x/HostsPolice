# LAB-012 lab driver (AGT-04's ed.ps1 with LAB-012's steps), run elevated over SSH with the lab
# lock held by run.sh. Test harness, not product code. Usage: ed.ps1 <cmd> [arg]. ASCII only (PowerShell 5.1).
#   setup            binaries to bin, the writer to Program Files\hostspd (OD-15), the detector
#                    service, hosts saved (bytes and SDDL) and a fixture appended in place
#   agent [args]     the agent in the console user's session (limited token)
#   show <surface>   a second start: --show editor|settings|menu
#   probe <mode> [arg]  probe.ps1 in the session (uia, capture, act, set, keys)
#   uac <yes|no|credentials>  answers the next UAC prompt (credentials: the temporary
#                    administrator hostspd-admin-t) (FX-22 uac.ps1 as SYSTEM on the secure desktop)
#   admin-create     the temporary administrator hostspd-admin-t, random password in secrets\
#   switch <user>    bring <user> to the console (testing/lab/session.ps1; hostspd-admin-t signs in
#                    with its password file, deleted on reading)
#   logoff <user>    sign <user> out
#   readonly on|off  hosts' read-only attribute (refusal case)
#   hardlink on|off  a second hard link to hosts in the work folder (refusal case)
#   defender-mark    note the time; defender-events: Defender events 1116/1117 since then
#   defender-clean   Remove-MpThreat; active threats left
#   fixture          SHA-256 of hosts right after setup (the restore target)
#   has <text>       how many lines of hosts contain <text>
#   state            hosts hash, SDDL and attributes against the saved ones; backups count
#   external <line>  appends a line to hosts in place, as another program would (F-35)
#   teardown         everything back; hosts byte-identical with its original SDDL
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\LAB-012'; $Bin = "$W\bin"; $Svc = 'hostspd-lab012'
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
  InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\probe.ps1`" -Mode $mode -Arg `"$arg`" -Out `"$out`"" 'hostspd-lab012-probe' -Wait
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
    $fx = "`r`n# hostspd LAB-012 lab fixture`r`n192.0.2.40 lab012-fx-a.hostspd.test lab012-fx-b.hostspd.test # lab`r`n#0.0.0.0 lab012-fx-off.hostspd.test`r`n::1 lab012-fx-v6.hostspd.test`r`n"
    $orig = [IO.File]::ReadAllBytes("$W\state\hosts.orig")
    [IO.File]::WriteAllBytes($Hosts, $orig + [Text.Encoding]::ASCII.GetBytes($fx)); ipconfig /flushdns | Out-Null
    Copy-Item $Hosts "$W\state\fixture.hosts"
    "writer sha256 $((Get-FileHash "$Pf\hostspd-writer.exe").Hash)"
    'setup ok'
  }
  'svc-start' { sc.exe start $Svc | Out-Null; Start-Sleep 3; (Get-Service $Svc).Status }
  'agent' {
    InSession "$Bin\hostspd-agent.exe" "--service $Svc --settings `"$W\out\cfg\settings.ini`" $Arg" 'hostspd-lab012-agent'; Start-Sleep 2
    Get-Process hostspd-agent -ErrorAction SilentlyContinue | ForEach-Object { "pid $($_.Id) session $($_.SessionId) ws $([int]($_.WorkingSet64/1MB))MB" }
  }
  'show' { InSession "$Bin\hostspd-agent.exe" "--show $Arg" 'hostspd-lab012-show' -Wait; Start-Sleep 1; 'shown' }
  'esc' {
    # A new profile's first sign-in opens Start, which keeps the foreground: the agent's later
    # elevation then gets only a flashing taskbar shield, no prompt. Escape closes Start.
    $c = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("(New-Object -ComObject WScript.Shell).SendKeys('{ESC}')"))
    InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -EncodedCommand $c" 'hostspd-lab012-esc' -Wait; 'escaped'
  }
  'agent-stop' { Stop-ScheduledTask hostspd-lab012-agent -ErrorAction SilentlyContinue; Get-Process hostspd-agent -ErrorAction SilentlyContinue | Stop-Process -Force; Unregister-ScheduledTask hostspd-lab012-agent -Confirm:$false -ErrorAction SilentlyContinue; 'stopped' }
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
  'admin-create' {
    New-Item -ItemType Directory -Force "$W\secrets" | Out-Null
    icacls "$W\secrets" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
    $pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 20 | ForEach-Object { [char]$_ }) + '!7a'
    [IO.File]::WriteAllText("$W\secrets\admin.txt", $pw)
    New-LocalUser hostspd-admin-t -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd LAB-012 test administrator (temporary)' | Out-Null
    Add-LocalGroupMember -SID 'S-1-5-32-544' -Member hostspd-admin-t
    'admin created'
  }
  'switch' {
    $more = @{}
    if ($Arg -eq 'hostspd-admin-t' -and -not (Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -like '*\hostspd-admin-t' })) {
      $pf = "$W\secrets\pw-switch.txt"; Copy-Item "$W\secrets\admin.txt" $pf; $more = @{ PasswordFile = $pf }
    }
    & C:\AgentLab\Tools\session.ps1 switch $Arg @more 2>&1 | Select-Object -Last 1
    Remove-Item "$W\secrets\pw-switch.txt" -ErrorAction SilentlyContinue
    $t = Get-Date; do { Start-Sleep 2 } while (-not (Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -like "*\$Arg" }) -and ((Get-Date) - $t).TotalSeconds -lt 90)
    Start-Sleep 10
    icacls "$W\out" /grant "${Arg}:(OI)(CI)M" | Out-Null
    "console user: $((Get-CimInstance Win32_ComputerSystem).UserName -replace '^.*\\', '')"
  }
  'logoff' { & C:\AgentLab\Tools\session.ps1 logoff $Arg 2>&1 | Select-Object -Last 1 }
  'readonly' { $i = Get-Item -Force $Hosts; if ($Arg -eq 'on') { $i.Attributes = $i.Attributes -bor [IO.FileAttributes]::ReadOnly } else { $i.Attributes = $i.Attributes -band -bnot [IO.FileAttributes]::ReadOnly }; "attrs $((Get-Item -Force $Hosts).Attributes)" }
  'hardlink' { $l = "$W\state\hosts-link"; if ($Arg -eq 'on') { New-Item -ItemType HardLink -Path $l -Target $Hosts | Out-Null } else { Remove-Item -Force $l -ErrorAction SilentlyContinue }; "link $(Test-Path $l)" }
  'defender-mark' {
    # Remove-MpThreat acts on every active threat: the Defender case runs only with none active
    # before it (status 1 = detected), so that the clean-up touches only the one this run causes.
    $active = @(Get-MpThreatDetection -ErrorAction SilentlyContinue | Where-Object { $_.ThreatStatusID -eq 1 }).Count
    if ($active -ne 0) { "active threats before: $active (Defender case skipped)"; return }
    (Get-Date).ToString('o') | Set-Content "$W\state\defender-mark.txt"; 'marked'
  }
  'defender-events' {
    $since = [datetime](Get-Content "$W\state\defender-mark.txt")
    $ev = @(Get-WinEvent -LogName 'Microsoft-Windows-Windows Defender/Operational' -ErrorAction SilentlyContinue | Where-Object { $_.TimeCreated -ge $since -and $_.Id -in 1116, 1117 })
    "events 1116=$(@($ev | Where-Object Id -eq 1116).Count) 1117=$(@($ev | Where-Object Id -eq 1117).Count)"
    $ev | Where-Object Id -eq 1116 | Select-Object -First 1 | ForEach-Object { "threat: $(([xml]$_.ToXml()).Event.EventData.Data | Where-Object Name -eq 'Threat Name' | ForEach-Object { $_.'#text' })" }
  }
  'defender-clean' {
    if (Test-Path "$W\state\defender-mark.txt") { Remove-MpThreat -ErrorAction SilentlyContinue; Remove-Item "$W\state\defender-mark.txt"; Start-Sleep 3 }
    "active threats: $(@(Get-MpThreatDetection -ErrorAction SilentlyContinue | Where-Object { $_.ThreatStatusID -eq 1 }).Count)"
  }
  'fixture' { (Get-FileHash "$W\state\fixture.hosts").Hash }
  'has' { "has $(@(Get-Content $Hosts | Where-Object { $_ -like "*$Arg*" }).Count)" }
  'state' { State }
  'external' { [IO.File]::AppendAllText($Hosts, "$Arg`r`n"); 'appended' }
  'teardown' {
    & $PSCommandPath agent-stop | Out-Null
    & $PSCommandPath readonly off | Out-Null; & $PSCommandPath hardlink off | Out-Null
    & $PSCommandPath defender-clean | Out-Null
    Get-ScheduledTask 'hostspd-lab012*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask $_.TaskName -ErrorAction SilentlyContinue; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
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
    "left: service=$([bool](Get-Service $Svc -ErrorAction SilentlyContinue)) folders=$(@($Pf, $Pd | Where-Object { Test-Path $_ }).Count) admin=$([bool](Get-LocalUser hostspd-admin-t -ErrorAction SilentlyContinue)) tasks=$(@(Get-ScheduledTask -TaskName 'hostspd-lab012*' -ErrorAction SilentlyContinue).Count) agents=$(@(Get-Process hostspd-agent -ErrorAction SilentlyContinue).Count)"
  }
}
