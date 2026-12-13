# FX-14 (start): instrument the lab for the lifecycle transitions and leave it running.
# - The PoC raw dump runs inside a real service with ADR-0016's identity (LocalService,
#   unrestricted service SID, SeChangeNotifyPrivilege only), appending every DNS-Client event to
#   results\dump.tsv.
# - Three drivers resolve a hosts name once a second and log each attempt (ground truth):
#   SYSTEM (session 0), the interactive owner account (its session), and a temporary standard
#   test user (started at its logon, for fast user switching).
# - A SYSTEM sampler logs, every 10 s: service state and PID, the Dnscache PID, the ETW session's
#   loss counters, and which identity has the console.
# Transitions are marked with fx14-mark.ps1; fx14-stop.ps1 collects and restores. Lab lock
# required. Prints the test user's password once (for the owner's console login); never stored.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out, [int]$Hours = 8)
$ErrorActionPreference = 'Stop'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$svc = 'hostspd-fx14'; $test = 'hostspd-user-a'
$owner = (Get-CimInstance Win32_ComputerSystem).UserName
$bin = "$Out\bin"; $results = "$Out\results"; $drivers = "$Out\drivers"
New-Item -ItemType Directory -Force $bin, $results, $drivers | Out-Null

# Initial state.
@("build=$([Environment]::OSVersion.Version) ubr=$((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR)",
  "hosts_sha256=$((Get-FileHash $hosts).Hash)", "baseline_sha256=$((Get-FileHash $backup).Hash)",
  "etw_hostspd=$(@(logman query -ets | Select-String hostspd).Count)",
  "test_user_exists=$([bool](Get-LocalUser $test -ErrorAction SilentlyContinue))",
  "dnscache_pid=$((Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId)") | Set-Content "$Out\initial.txt"

# Binaries and scripts: only Administrators and SYSTEM write; everyone who runs them reads.
Copy-Item $Exe "$bin\monitor.exe" -Force
Copy-Item "$PSScriptRoot\driver.ps1", "$PSScriptRoot\sampler.ps1" $bin -Force
icacls $bin /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' '*S-1-5-19:(OI)(CI)RX' | Out-Null
# SYSTEM writes only where users cannot (results); user drivers write to drivers.
icacls $results /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' | Out-Null
icacls $drivers /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null

# Test user (standard). Its password is shown once for the owner's console login.
$pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 12 | ForEach-Object { [char]$_ }) + '!a1'
New-LocalUser $test -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd FX-14 test identity' | Out-Null
Add-LocalGroupMember -SID S-1-5-32-545 -Member $test

[IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd FX-14`r`n192.0.2.141 sys.fx14.hostspd.test`r`n192.0.2.142 u1.fx14.hostspd.test`r`n192.0.2.143 u2.fx14.hostspd.test`r`n", [Text.Encoding]::ASCII)
Start-Sleep 2; ipconfig /flushdns | Out-Null

# Detector service (ADR-0016 identity).
$secs = $Hours * 3600
sc.exe create $svc binPath= "`"$bin\monitor.exe`" --service --dump --for $secs --log `"$results\dump.tsv`" --out `"$results\service-result.txt`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
sc.exe sidtype $svc unrestricted | Out-Null
sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
$ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$svc")).Translate([Security.Principal.SecurityIdentifier]).Value
icacls $results /grant "*${ssid}:(OI)(CI)M" | Out-Null
sc.exe start $svc | Out-Null
Start-Sleep 3

# Drivers and sampler.
$set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
$ps = { param($a) New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass $a" }
Register-ScheduledTask 'hostspd-fx14-sys' -Action (& $ps "-File $bin\driver.ps1 -Name sys.fx14.hostspd.test -Log $results\sys.log -Stop $bin\stop.flag") -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount) -Force | Out-Null
Register-ScheduledTask 'hostspd-fx14-sampler' -Action (& $ps "-File $bin\sampler.ps1 -Out $results\sampler.log -Stop $bin\stop.flag -Service $svc -Owner `"$owner`" -Test $test") -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount) -Force | Out-Null
Register-ScheduledTask 'hostspd-fx14-u1' -Action (& $ps "-File $bin\driver.ps1 -Name u1.fx14.hostspd.test -Log $drivers\u1.log -Stop $bin\stop.flag") -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId $owner -LogonType Interactive -RunLevel Limited) -Force | Out-Null
Register-ScheduledTask 'hostspd-fx14-u2' -Action (& $ps "-File $bin\driver.ps1 -Name u2.fx14.hostspd.test -Log $drivers\u2.log -Stop $bin\stop.flag") -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $test) -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId $test -LogonType Interactive -RunLevel Limited) -Force | Out-Null
'hostspd-fx14-sys', 'hostspd-fx14-sampler', 'hostspd-fx14-u1' | ForEach-Object { Start-ScheduledTask $_ }
Start-Sleep 5
& "$PSScriptRoot\fx14-mark.ps1" -Out $Out -Label 'start'
"service=$((Get-Service $svc).Status) tasks=$((Get-ScheduledTask 'hostspd-fx14-*' | ForEach-Object { $_.TaskName + ':' + $_.State }) -join ',')"
"TEST_USER=$test TEST_PASSWORD=$pw"
