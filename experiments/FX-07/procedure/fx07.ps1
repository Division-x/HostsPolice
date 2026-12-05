# FX-07: which identities can consume Microsoft-Windows-DNS-Client in real time?
# Creates two local test users (random passwords, reset on every run and kept only in memory), runs probe.cmd
# under each identity through a scheduled task, collects outputs. Lab lock required.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$root = 'C:\ProgramData\hostspd-poc'
New-Item -ItemType Directory -Force "$root\out", $Out | Out-Null
Copy-Item $Exe "$root\poc-hostspd-monitor.exe" -Force
Copy-Item (Join-Path $PSScriptRoot 'probe.cmd') "$root\probe.cmd" -Force
icacls "$root\out" /grant '*S-1-5-32-545:(OI)(CI)M' '*S-1-5-19:(OI)(CI)M' '*S-1-5-20:(OI)(CI)M' | Out-Null
$cred = @{}
foreach ($u in 'hostspd-std', 'hostspd-plu') {
  $pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | % { [char]$_ }) + '!a1'
  $sec = ConvertTo-SecureString $pw -AsPlainText -Force
  if (-not (Get-LocalUser $u -ErrorAction SilentlyContinue)) { New-LocalUser $u -Password $sec -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd FX-07 test identity' | Out-Null }
  else { Set-LocalUser $u -Password $sec }
  Add-LocalGroupMember -SID S-1-5-32-545 -Member $u -ErrorAction SilentlyContinue
  $cred[$u] = $pw
}
Add-LocalGroupMember -SID S-1-5-32-559 -Member 'hostspd-plu' -ErrorAction SilentlyContinue  # Performance Log Users
$interactive = (Get-CimInstance Win32_ComputerSystem).UserName
$cases = @(
  @{ label = 'std'; user = 'hostspd-std'; logon = 'Password' },
  @{ label = 'plu'; user = 'hostspd-plu'; logon = 'Password' },
  @{ label = 'admin-limited'; user = $interactive; logon = 'Interactive'; run = 'Limited' },
  @{ label = 'admin-elevated'; user = $interactive; logon = 'Interactive'; run = 'Highest' },
  @{ label = 'localservice'; user = 'NT AUTHORITY\LOCALSERVICE'; logon = 'ServiceAccount' },
  @{ label = 'networkservice'; user = 'NT AUTHORITY\NETWORKSERVICE'; logon = 'ServiceAccount' },
  @{ label = 'system'; user = 'NT AUTHORITY\SYSTEM'; logon = 'ServiceAccount' }
)
$results = foreach ($c in $cases) {
  $name = "hostspd-fx07-$($c.label)"
  $act = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c $root\probe.cmd $($c.label)"
  $set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 2)
  $reg = 'ok'
  try {
    if ($c.logon -eq 'Password') {
      Register-ScheduledTask -TaskName $name -Action $act -Settings $set -User $c.user -Password $cred[$c.user] -Force | Out-Null
    } else {
      $p = if ($c.logon -eq 'Interactive') { New-ScheduledTaskPrincipal -UserId $c.user -LogonType Interactive -RunLevel $c.run }
           else { New-ScheduledTaskPrincipal -UserId $c.user -LogonType ServiceAccount -RunLevel Highest }
      Register-ScheduledTask -TaskName $name -Action $act -Settings $set -Principal $p -Force | Out-Null
    }
    Start-ScheduledTask $name
    $t0 = Get-Date
    while (-not (Test-Path "$root\out\$($c.label)-done.txt") -and ((Get-Date) - $t0).TotalSeconds -lt 60) { Start-Sleep 1 }
    Start-Sleep 1
  } catch { $reg = 'ERR: ' + $_.Exception.Message.Split("`n")[0] }
  $info = Get-ScheduledTaskInfo $name -ErrorAction SilentlyContinue
  Unregister-ScheduledTask $name -Confirm:$false -ErrorAction SilentlyContinue
  logman stop "hostspd-fx07-$($c.label)" -ets 2>&1 | Out-Null
  [ordered]@{ label = $c.label; task = $reg; last_result = ('0x{0:x}' -f $info.LastTaskResult);
    done = (Test-Path "$root\out\$($c.label)-done.txt") }
}
$results | % { $_ | ConvertTo-Json -Compress } | Set-Content "$Out\tasks.jsonl" -Encoding utf8
Copy-Item "$root\out\*" $Out -Force
"hostspd sessions left: $((logman query -ets | Select-String hostspd).Count)"
