# SVC-01 lifecycle and soak (start): the FX-14 transitions and the OD-08 24 h soak through the
# detector service. Leaves it running; lifecycle-stop.ps1 collects and restores.
# - hostspd-service (lab-sink build) as ADR-0016 says, SCM recovery: restart.
# - Three FX-14 drivers resolve a hosts name once a second and log each attempt (ground truth):
#   SYSTEM (session 0), the owner (their session), a temporary standard user (at its logon).
# - A SYSTEM sampler logs every 60 s: the service's state, PID, working set, private bytes and
#   handles, the Dnscache PID and who has the console.
# Transitions: the agent marks them with ../../FX-14/procedure/fx14-mark.ps1 (dnscache-kill,
# lock, or a label for what the owner does at the console). Lab lock required. Prints the test
# user's password once, for the owner's console login; it is never stored.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$svc = 'hostspd-detector'; $test = 'hostspd-svc01-u'
$owner = (Get-CimInstance Win32_ComputerSystem).UserName
$fx14 = "$Root\src\experiments\FX-14\procedure"
$bin = "$Out\bin"; $results = "$Out\results"; $drivers = "$Out\drivers"
if ((Get-FileHash $hosts).Hash -ne $baseline -or (Get-Service $svc -ErrorAction SilentlyContinue) -or (Get-LocalUser $test -ErrorAction SilentlyContinue)) { throw 'not at baseline' }
New-Item -ItemType Directory -Force $bin, $results, $drivers | Out-Null

@("build=$((Get-CimInstance Win32_OperatingSystem).BuildNumber) ubr=$((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR)",
  "service_sha256=$((Get-FileHash "$Root\bin\hostspd-service.exe").Hash)",
  "etw_hostspd=$(@(logman query -ets | Select-String hostspd).Count)",
  "dnscache_pid=$((Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId)") | Set-Content "$Out\initial.txt"

Copy-Item "$Root\bin\hostspd-service.exe" "$bin\hostspd-service.exe" -Force
Copy-Item "$fx14\driver.ps1", "$PSScriptRoot\lifecycle-sampler.ps1" $bin -Force
icacls $bin /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
icacls $results /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' | Out-Null
icacls $drivers /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null

$pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 12 | ForEach-Object { [char]$_ }) + '!a1'
New-LocalUser $test -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd SVC-01 test identity' | Out-Null
Add-LocalGroupMember -SID S-1-5-32-545 -Member $test

[IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd SVC-01 lifecycle`r`n192.0.2.181 sys.lc.hostspd.test`r`n192.0.2.182 u1.lc.hostspd.test`r`n192.0.2.183 u2.lc.hostspd.test`r`n", [Text.Encoding]::ASCII)
Start-Sleep 2; ipconfig /flushdns | Out-Null

sc.exe create $svc binPath= "`"$bin\hostspd-service.exe`" --sink `"$results\sink.txt`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
sc.exe sidtype $svc unrestricted | Out-Null
sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
sc.exe failure $svc reset= 86400 actions= restart/1000/restart/1000/restart/1000 | Out-Null
sc.exe failureflag $svc 1 | Out-Null
$ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$svc")).Translate([Security.Principal.SecurityIdentifier]).Value
icacls $results /grant "*${ssid}:(OI)(CI)M" | Out-Null
& "$fx14\fx14-mark.ps1" -Out $Out -Label 'start'
sc.exe start $svc | Out-Null
Start-Sleep 3
if ((Get-Service $svc).Status -ne 'Running') { throw 'service did not start' }

$set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
$ps = { param($a) New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass $a" }
Register-ScheduledTask 'hostspd-svc01-sys' -Action (& $ps "-File $bin\driver.ps1 -Name sys.lc.hostspd.test -Log $results\sys.log -Stop $bin\stop.flag") -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount) -Force | Out-Null
Register-ScheduledTask 'hostspd-svc01-sampler' -Action (& $ps "-File $bin\lifecycle-sampler.ps1 -Out $results\sampler.log -Stop $bin\stop.flag -Service $svc -Owner `"$owner`" -Test $test") -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount) -Force | Out-Null
Register-ScheduledTask 'hostspd-svc01-u1' -Action (& $ps "-File $bin\driver.ps1 -Name u1.lc.hostspd.test -Log $drivers\u1.log -Stop $bin\stop.flag") -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId $owner -LogonType Interactive -RunLevel Limited) -Force | Out-Null
Register-ScheduledTask 'hostspd-svc01-u2' -Action (& $ps "-File $bin\driver.ps1 -Name u2.lc.hostspd.test -Log $drivers\u2.log -Stop $bin\stop.flag") -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $test) -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId $test -LogonType Interactive -RunLevel Limited) -Force | Out-Null
'hostspd-svc01-sys', 'hostspd-svc01-sampler', 'hostspd-svc01-u1' | ForEach-Object { Start-ScheduledTask $_ }
"started; test user $test password (for the owner's console login, not stored): $pw"
