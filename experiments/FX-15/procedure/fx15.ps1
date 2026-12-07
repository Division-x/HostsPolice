# FX-15: can an ordinary process forge Microsoft-Windows-DNS-Client events that a consumer
# receives? A temporary standard user (random password, kept only in memory) and, for comparison,
# this elevated user run the PoC `--forge` mode, writing forged 3018 v2 events that name a victim
# process of this user as the requester. The PoC `--dump` (raw) and `--console` (classifier) modes
# record what a consumer sees. Lab lock required. Removes the user, task and hosts entry.
# WIN-01: -Monitor runs the classifier from another binary (the hostspd-win harness); the PoC
# still dumps and forges. Default: the PoC for all three, as in runs 1-5.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out, [int]$Count = 200, [string]$Monitor = '')
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$root = 'C:\ProgramData\hostspd-fx15'
New-Item -ItemType Directory -Force $Out, "$root\out" | Out-Null
Copy-Item $Exe "$root\monitor.exe" -Force
$console = "$root\monitor.exe"
if ($Monitor) { Copy-Item $Monitor "$root\console.exe" -Force; $console = "$root\console.exe" }
icacls $root /inheritance:r /grant '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
icacls "$root\out" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null

$u = 'hostspd-fx15'
$pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | ForEach-Object { [char]$_ }) + '!a1'
New-LocalUser $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd FX-15 test identity' | Out-Null
Add-LocalGroupMember -SID S-1-5-32-545 -Member $u

# A real hosts name, so genuine events of the victim flow alongside the forged ones.
[IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd FX-15`r`n192.0.2.151 real.fx15.hostspd.test`r`n", [Text.Encoding]::ASCII)
Start-Sleep 2; ipconfig /flushdns | Out-Null

$dump = Start-Process "$root\monitor.exe" -ArgumentList '--dump', '--for', '70' -RedirectStandardOutput "$Out\dump.tsv" -RedirectStandardError "$Out\dump.err" -PassThru -WindowStyle Hidden
$mon = Start-Process $console -ArgumentList '--console', '--for', '70' -RedirectStandardOutput "$Out\monitor.out" -RedirectStandardError "$Out\monitor.err" -PassThru -WindowStyle Hidden
Start-Sleep 5
# Victim: a long-lived process of this user that also resolves a real hosts name.
$victim = Start-Process powershell.exe -ArgumentList '-NoProfile', '-Command', "1..40 | % { [Net.Dns]::GetHostAddresses('real.fx15.hostspd.test') | Out-Null; Start-Sleep 1 }" -PassThru -WindowStyle Hidden
Start-Sleep 3

# Forger 1: the standard user. A credentialed process started from this SSH session dies with
# 0xc0000142 (no window station), and Users have no batch-logon right (FX-07). So, as in FX-06,
# an elevated task of the interactive user starts it from session 1 through secondary logon; the
# password goes through a file only Administrators and SYSTEM can read, deleted on first read.
# It forges the victim's real name, so a PID + name + type binding alone would accept it.
New-Item -ItemType Directory -Force "$root\secret" | Out-Null
icacls "$root\secret" /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' | Out-Null
Set-Content "$root\secret\s.txt" "$u|$pw"
@"
`$u, `$pw = (Get-Content '$root\secret\s.txt') -split '\|', 2; Remove-Item '$root\secret\s.txt' -Force
`$c = New-Object PSCredential `$u, (ConvertTo-SecureString `$pw -AsPlainText -Force)
try {
  `$p = Start-Process '$root\monitor.exe' -Credential `$c -WorkingDirectory '$root\out' -ArgumentList '--forge', $($victim.Id), $Count, 'real.fx15.hostspd.test' -RedirectStandardOutput '$root\out\forge-std.txt' -RedirectStandardError '$root\out\forge-std.err' -WindowStyle Hidden -PassThru -Wait
  'std_exit=0x{0:x}' -f `$p.ExitCode | Set-Content '$root\out\std-exit.txt'
} catch { 'std_exit=ERR ' + `$_.Exception.Message | Set-Content '$root\out\std-exit.txt' }
"@ | Set-Content "$root\launch-std.ps1"
$me = (Get-CimInstance Win32_ComputerSystem).UserName
$act = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File $root\launch-std.ps1"
$set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 2)
Register-ScheduledTask hostspd-fx15 -Action $act -Settings $set -Principal (New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Highest) -Force | Out-Null
Start-ScheduledTask hostspd-fx15
$t0 = Get-Date; while (-not (Test-Path "$root\out\std-exit.txt") -and ((Get-Date) - $t0).TotalSeconds -lt 30) { Start-Sleep 1 }
Start-Sleep 2
Get-Content "$root\out\std-exit.txt" -ErrorAction SilentlyContinue | Set-Content "$Out\task.txt"
Unregister-ScheduledTask hostspd-fx15 -Confirm:$false
# Forger 2: this (elevated) user, an obviously fake name.
Start-Process "$root\monitor.exe" -ArgumentList '--forge', $victim.Id, $Count -RedirectStandardOutput "$Out\forge-admin.txt" -RedirectStandardError "$Out\forge-admin.err" -Wait -WindowStyle Hidden

$victim.WaitForExit(60000) | Out-Null
$dump.WaitForExit(90000) | Out-Null; $mon.WaitForExit(90000) | Out-Null
Copy-Item "$root\out\*" $Out -Force
"victim_pid=$($victim.Id) me_sid=$([Security.Principal.WindowsIdentity]::GetCurrent().User.Value) std_sid=$((Get-LocalUser $u).SID.Value) dnscache_pid=$((Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId)" | Set-Content "$Out\identity.txt"

# Restore.
Remove-LocalUser $u
Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$u" } | Remove-CimInstance -ErrorAction SilentlyContinue
Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
$hostsOk = (Get-FileHash $hosts).Hash -eq (Get-FileHash $backup).Hash
"user_left=$([bool](Get-LocalUser $u -ErrorAction SilentlyContinue)) profile_left=$(Test-Path "C:\Users\$u") task_left=$([bool](Get-ScheduledTask hostspd-fx15 -ErrorAction SilentlyContinue)) etw_sessions=$(@(logman query -ets | Select-String 'hostspd').Count) hosts_restored=$hostsOk root_left=$(Test-Path $root)" | Set-Content "$Out\restore.txt"
