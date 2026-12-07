# SVC-01 in the lab, everything the agent can do without the owner at the console:
#   0. install hostspd-service (lab-sink build) as ADR-0016 says: LocalService, unrestricted
#      service SID, SeChangeNotifyPrivilege only; SCM recovery: restart;
#   1. FX-11 (OD-08 budget, LAB-003 ground truth) with the service as the monitor;
#   2. isolation with FX-06-style identities (owner elevated/limited, a temporary standard user
#      in the owner's session and in session 0, SYSTEM, the SSH account);
#   3. Dnscache killed during a capture (the SCM restarts it under a new PID);
#   4. the service process killed (the SCM recovery action restarts it);
#   5. stop through the SCM.
# Then removes the service, the user and its profile, the tasks, the fixture, and compares the
# state before and after. Lab lock required (held by the caller). SIDs stay on the lab: the
# copies for the repository carry labels (SID-OWNER, SID-TEST-USER, SID-SYSTEM, SID-SSH).
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out,
      [Parameter(Mandatory)][string]$Python, [int]$IdleSec = 600,
      [switch]$Quick)   # a short FX-11, to try the procedure
$ErrorActionPreference = 'Continue'
$svc = 'hostspd-detector'; $user = 'hostspd-svc01'
$src = "$Root\src"; $bin = "$Root\bin"; $exe = "$bin\hostspd-service.exe"
$gt = "$src\testing\windows\ground-truth"; $proc = "$src\experiments\SVC-01\procedure"
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$shared = 'C:\ProgramData\hostspd-svc01'
$priv = "$Root\private"   # SIDs and raw sink: never fetched
New-Item -ItemType Directory -Force "$Out\fx11", "$Out\svc", $priv | Out-Null
$sink = "$Out\svc\sink.txt"

function Get-State {
  [ordered]@{
    hosts = (Get-FileHash $hosts).Hash
    nrpt = @(Get-DnsClientNrptRule).Count
    udp53 = @(Get-NetUDPEndpoint -LocalPort 53 -ErrorAction SilentlyContinue).Count
    sessions = (@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }) -join ',')
    service = [bool](Get-Service $svc -ErrorAction SilentlyContinue)
    user = [bool](Get-LocalUser $user -ErrorAction SilentlyContinue)
    profile = [bool](Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$user" })
    tasks = @(Get-ScheduledTask -TaskName 'hostspd-*' -ErrorAction SilentlyContinue).Count
    shared = Test-Path $shared
    dnscache = (Get-Service Dnscache).Status.ToString()
  }
}
$before = Get-State
if ($before.hosts -ne $baseline -or $before.service -or $before.user) { "not at baseline: $($before | ConvertTo-Json -Compress)"; exit 1 }
@{ build = (Get-CimInstance Win32_OperatingSystem).BuildNumber
   ubr = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR
   service_sha256 = (Get-FileHash $exe).Hash; state = $before } | ConvertTo-Json -Compress | Set-Content "$Out\state-before.json"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Svc01R {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct AI { public int flags, family, socktype, protocol; public IntPtr addrlen; public string canon; public IntPtr addr, next; }
  [DllImport("ws2_32.dll", CharSet=CharSet.Unicode)] static extern int GetAddrInfoW(string n, string s, ref AI h, out IntPtr r);
  [DllImport("ws2_32.dll")] static extern void FreeAddrInfoW(IntPtr p);
  [DllImport("ws2_32.dll")] static extern int WSAStartup(ushort v, byte[] d);
  static Svc01R() { WSAStartup(0x202, new byte[512]); }
  public static int Gai(string n) { AI h = new AI(); IntPtr r; int s = GetAddrInfoW(n, null, ref h, out r); if (r != IntPtr.Zero) FreeAddrInfoW(r); return s; }
}
'@
function Ms { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
function Mark($t) { "$(Ms)`t$t" | Add-Content "$Out\marks.tsv" }
function SvcInfo { Get-CimInstance Win32_Service -Filter "Name='$svc'" }
function WaitSvc($state, $notPid = 0) {
  $t0 = Get-Date
  do { Start-Sleep -Milliseconds 200; $s = SvcInfo } while (($s.State -ne $state -or ($notPid -and $s.ProcessId -eq $notPid)) -and ((Get-Date) - $t0).TotalSeconds -lt 60)
  $s
}
function Burst($name, $tag, $n = 20) {
  foreach ($i in 1..$n) { "$(Ms)`t$tag`t$name`t$([Svc01R]::Gai($name))" | Add-Content "$Out\bursts.tsv"; Start-Sleep -Milliseconds 200 }
}
function AddHosts($lines) {
  [IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd SVC-01`r`n" + ($lines -join "`r`n") + "`r`n", [Text.Encoding]::ASCII)
  Start-Sleep 2; ipconfig /flushdns | Out-Null
}
$t0 = Get-Date
$me = (Get-CimInstance Win32_ComputerSystem).UserName
$ssid = $null
try {
  # 0. Install. Demand start in the lab; the installer (Phase 2+) sets automatic start.
  sc.exe create $svc binPath= "`"$exe`" --sink `"$sink`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
  sc.exe sidtype $svc unrestricted | Out-Null
  sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
  sc.exe failure $svc reset= 86400 actions= restart/1000/restart/1000/restart/1000 | Out-Null
  sc.exe failureflag $svc 1 | Out-Null
  $ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$svc")).Translate([Security.Principal.SecurityIdentifier]).Value
  icacls $bin /grant "*${ssid}:(OI)(CI)RX" | Out-Null
  icacls "$Out\svc" /grant "*${ssid}:(OI)(CI)M" | Out-Null
  # From the registry: sc.exe output is localized.
  $k = Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$svc"
  [ordered]@{ account = $k.ObjectName; start = $k.Start; type = $k.Type; sid_type = $k.ServiceSidType
    required_privileges = ($k.RequiredPrivileges -join ','); failure_actions = [bool]$k.FailureActions
    failure_on_nonzero_exit = $k.FailureActionsOnNonCrashFailures } | ConvertTo-Json -Compress | Set-Content "$Out\svc\config.txt"
  Mark 'start'; sc.exe start $svc | Out-Null
  $s = WaitSvc 'Running'; $pid0 = $s.ProcessId; Mark "running pid=$pid0"; Start-Sleep 3

  # 1. FX-11 with the service as the monitor.
  try {
    $r = Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{
      CommandLine = "$Python $gt\dns_server.py 127.0.0.53 $Out\fx11\dns-log.jsonl"; CurrentDirectory = $Root }
    Set-Content "$Root\dns_server.pid" $r.ProcessId
    & "$gt\nrpt-add.ps1"
    Start-Sleep 2
    Mark 'fx11'
    $short = if ($Quick) { @{ NoHosts = 8; Toggle = 2; PlainReps = 1; PosReps = 4; IdleSec = 5 } } else { @{ IdleSec = $IdleSec } }
    & "$src\experiments\FX-11\procedure\fx11.ps1" -Out "$Out\fx11" -MonitorPid $pid0 @short
  } finally {
    & "$gt\nrpt-remove.ps1" -PidFile "$Root\dns_server.pid" | Set-Content "$Out\fx11\ground-truth-removed.txt"
  }

  # 2. Isolation: one name per identity, all at once.
  Mark 'isolation'
  New-Item -ItemType Directory -Force "$shared\out" | Out-Null
  Copy-Item "$proc\stim.ps1", "$proc\launch-as.ps1" $shared -Force
  icacls "$shared\out" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
  $pw = (-join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | ForEach-Object { [char]$_ })) + '!a1'
  New-LocalUser $user -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd SVC-01 test identity' | Out-Null
  Add-LocalGroupMember -SID S-1-5-32-545 -Member $user
  $ids = [ordered]@{ 'iso-a' = 'owner-elevated'; 'iso-b' = 'owner-limited'; 'iso-sys' = 'system'; 'iso-s0' = 'test-user-session0'; 'iso-std' = 'test-user-session'; 'iso-ssh' = 'ssh' }
  $i = 170; AddHosts @($ids.Keys | ForEach-Object { $i++; "192.0.2.$i $_.hostspd.test" })
  $set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 5)
  function Task($name, $arg, $principal) {
    $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass $arg" -WorkingDirectory $shared
    Register-ScheduledTask -TaskName $name -Action $a -Settings $set -Principal $principal -Force | Out-Null
    Start-ScheduledTask $name
  }
  $st = { param($n) "-File $shared\stim.ps1 -Name $n.hostspd.test -Label $n -Dir $shared\out" }
  Task 'hostspd-svc01-a' (& $st 'iso-a') (New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Highest)
  Task 'hostspd-svc01-b' (& $st 'iso-b') (New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Limited)
  Task 'hostspd-svc01-sys' (& $st 'iso-sys') (New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount)
  # The test user in session 0: secondary logon from this (SSH, session 0) process. A batch task
  # needs "log on as a batch job", which FX-06's user had through Performance Log Users.
  Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass $(& $st 'iso-s0')" -WorkingDirectory $env:SystemRoot -WindowStyle Hidden `
    -Credential (New-Object PSCredential $user, (ConvertTo-SecureString $pw -AsPlainText -Force))
  $secret = "$shared\secret-$(Get-Random).txt"
  Set-Content $secret "$user|$pw|$(& $st 'iso-std')"; icacls $secret /inheritance:r /grant '*S-1-5-32-544:F' | Out-Null
  Task 'hostspd-svc01-launch' "-File $shared\launch-as.ps1 -Secret $secret" (New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Highest)
  & "$shared\stim.ps1" -Name 'iso-ssh.hostspd.test' -Label 'iso-ssh' -Dir "$shared\out"
  # Up to 90 s: a first logon creates the user's profile.
  $w = Get-Date
  while (@(Get-ChildItem "$shared\out\stim-*.txt" -ErrorAction SilentlyContinue).Count -lt $ids.Count -and ((Get-Date) - $w).TotalSeconds -lt 90) { Start-Sleep 2 }
  Get-ScheduledTask -TaskName 'hostspd-svc01-*' | ForEach-Object { "$($_.TaskName) last_result=0x{0:x}" -f ($_ | Get-ScheduledTaskInfo).LastTaskResult } | Set-Content "$Out\svc\tasks.txt"
  Copy-Item "$shared\out\stim-*.txt" $priv -Force

  # 3. Dnscache killed during a capture.
  AddHosts @('192.0.2.161 rs.svc01.hostspd.test', '192.0.2.162 rc.svc01.hostspd.test')
  Burst 'rs.svc01.hostspd.test' 'dnscache-before'
  $old = (Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId
  if (@(Get-CimInstance Win32_Service | Where-Object ProcessId -eq $old).Count -eq 1) {
    Mark "dnscache-kill old=$old"; Stop-Process -Id $old -Force
    $d = Get-Date
    do { Start-Sleep -Milliseconds 200; $n = Get-CimInstance Win32_Service -Filter "Name='Dnscache'" } while (($n.State -ne 'Running' -or $n.ProcessId -eq $old) -and ((Get-Date) - $d).TotalSeconds -lt 60)
    Mark "dnscache-running new=$($n.ProcessId)"
  } else { Mark 'dnscache-kill-skipped shared process' }
  Start-Sleep 1
  Burst 'rs.svc01.hostspd.test' 'dnscache-after'

  # 4. The service process killed: the SCM recovery action restarts it.
  Mark "service-kill pid=$pid0"; Stop-Process -Id $pid0 -Force
  $s = WaitSvc 'Running' $pid0; Mark "service-running pid=$($s.ProcessId)"; Start-Sleep 3
  Burst 'rc.svc01.hostspd.test' 'service-restarted'

  # 5. Stop through the SCM.
  $stopAt = Get-Date; Mark 'stop'; sc.exe stop $svc | Out-Null
  $s = WaitSvc 'Stopped'
  Mark "stopped exit=$($s.ExitCode) specific=$($s.ServiceSpecificExitCode)"
  Start-Sleep 2
  $ev = @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Service Control Manager'; Id = 7031, 7034; StartTime = $t0 } -ErrorAction SilentlyContinue |
    Where-Object { $_.Properties[0].Value -eq $svc })
  "scm_7031_7034_since_install=$($ev.Count) after_stop=$(@($ev | Where-Object TimeCreated -ge $stopAt).Count) ids=$(($ev | ForEach-Object Id) -join ',')" | Set-Content "$Out\svc\stop.txt"
  "etw_sessions_after_stop=$(@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }).Count)" | Add-Content "$Out\svc\stop.txt"
} finally {
  if ((SvcInfo).State -eq 'Running') { sc.exe stop $svc | Out-Null; WaitSvc 'Stopped' | Out-Null }
  sc.exe delete $svc | Out-Null
  if ($ssid) { icacls $bin /remove "*$ssid" | Out-Null }
  Get-ScheduledTask -TaskName 'hostspd-svc01-*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false
  Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like "*$shared\stim.ps1*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Start-Sleep 2
  if (Get-LocalUser $user -ErrorAction SilentlyContinue) { Remove-LocalUser $user }
  Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$user" } | Remove-CimInstance -ErrorAction SilentlyContinue
  Remove-Item -Recurse -Force $shared -ErrorAction SilentlyContinue
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  foreach ($s in @(logman query -ets | Where-Object { $_ -match '^\s*hostspd' } | ForEach-Object { ($_.Trim() -split '\s+')[0] })) {
    if ($before.sessions -notmatch [regex]::Escape($s)) { logman stop $s -ets 2>&1 | Out-Null }
  }
  $after = Get-State
  $changed = @($before.Keys | Where-Object { $before[$_] -ne $after[$_] })
  "restore: changed=[$($changed -join ',')] ok=$($changed.Count -eq 0)" | Tee-Object "$Out\restore.txt"
}

# Labels instead of SIDs; the raw sink moves to the private folder.
$label = @{ 'S-1-5-18' = 'SID-SYSTEM' }
$label[[Security.Principal.WindowsIdentity]::GetCurrent().User.Value] = 'SID-SSH'
$label[(New-Object Security.Principal.NTAccount($me)).Translate([Security.Principal.SecurityIdentifier]).Value] = 'SID-OWNER'
$expect = @{}
foreach ($f in Get-ChildItem "$priv\stim-*.txt") {
  $l, $n, $sid, $sess = (Get-Content $f) -split '\|'
  if (-not $label[$sid]) { $label[$sid] = 'SID-TEST-USER' }
  $expect[$n] = "$($label[$sid]) session $sess"
  "$l|$n|$($label[$sid])|$sess" | Add-Content "$Out\svc\identities.txt"
}
$lines = Get-Content $sink | Where-Object { $_ -match ' [a-z0-9.-]+\.hostspd\.test -> ' } | ForEach-Object {
  if ($_ -match ' sid (S-[0-9-]+)$') { $l = $label[$Matches[1]]; if (-not $l) { $l = 'SID-OTHER' }; $_ -replace ' sid S-[0-9-]+$', " sid $l" } else { $_ }
}
$lines | Set-Content "$Out\svc\sink-labelled.txt"
$lines | Set-Content "$Out\fx11\monitor.out"
Move-Item $sink "$priv\sink-raw.txt" -Force
# Isolation score: every iso-* detection must carry its stimulus's identity.
$iso = foreach ($n in $expect.Keys) {
  $d = @($lines | Where-Object { $_ -match " $([regex]::Escape($n)) -> " })
  $ok = @($d | Where-Object { $_ -match "\| session (\d+) pid \d+ sid (\S+)$" -and "$($Matches[2]) session $($Matches[1])" -eq $expect[$n] })
  "$n expect=[$($expect[$n])] detections=$($d.Count) matching=$($ok.Count) leaks=$($d.Count - $ok.Count)"
}
$iso | Set-Content "$Out\svc\isolation.txt"
$iso
