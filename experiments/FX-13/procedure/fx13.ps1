# FX-13: does PID reuse break the 3006 -> 3018 binding, and does the Process Start Key help?
# Two identities (this elevated SSH user, and SYSTEM through a scheduled task) run tight loops of
# short-lived `ping -n 1` processes, each resolving a hosts name that encodes its identity
# (a-<n> for this user, s-<n> for SYSTEM). The PoC `--dump` mode records every 3006/3016-3020
# with extended SID, session and Process Start Key. Ground truth = the name prefix.
# Lab lock required. Restores hosts and removes the task.
param(
  [Parameter(Mandatory)][string]$Exe,
  [Parameter(Mandatory)][string]$Out,
  [int]$Secs = 180,
  [int]$Names = 500,
  [int]$Loops = 2                       # parallel loops per identity
)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
New-Item -ItemType Directory -Force $Out | Out-Null
# SYSTEM runs loop-s.cmd from $Out: only Administrators and SYSTEM may write there.
icacls $Out /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' | Out-Null
$lines = foreach ($i in 0..($Names - 1)) { "192.0.2.$(1 + $i % 250) a-$i.fx13.hostspd.test"; "198.51.100.$(1 + $i % 250) s-$i.fx13.hostspd.test" }
[IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd FX-13`r`n" + ($lines -join "`r`n") + "`r`n", [Text.Encoding]::ASCII)
Start-Sleep 2; ipconfig /flushdns | Out-Null

# One loop script per identity; stops when the stop file appears.
$stop = Join-Path $Out 'stop.flag'; Remove-Item $stop -ErrorAction SilentlyContinue
foreach ($p in 'a', 's') {
  "@echo off`r`n:loop`r`nfor /L %%i in (0,1,$($Names - 1)) do (`r`n  ping -n 1 -w 1 $p-%%i.fx13.hostspd.test >nul`r`n  if exist `"$stop`" goto :eof`r`n)`r`ngoto loop`r`n" |
    Set-Content (Join-Path $Out "loop-$p.cmd") -Encoding Ascii
}

$dump = Start-Process $Exe -ArgumentList '--dump', '--for', "$($Secs + 20)" -RedirectStandardOutput "$Out\dump.tsv" -RedirectStandardError "$Out\dump.err" -PassThru -WindowStyle Hidden
Start-Sleep 5
$act = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c `"$Out\loop-s.cmd`""
$set = New-ScheduledTaskSettingsSet -MultipleInstances Parallel
Register-ScheduledTask hostspd-fx13 -Action $act -User 'SYSTEM' -RunLevel Highest -Settings $set -Force | Out-Null
$mine = foreach ($k in 1..$Loops) {
  Start-ScheduledTask hostspd-fx13
  Start-Process cmd.exe -ArgumentList '/c', "`"$Out\loop-a.cmd`"" -PassThru -WindowStyle Hidden
}
Start-Sleep $Secs
New-Item -ItemType File $stop | Out-Null
Start-Sleep 5
Stop-ScheduledTask hostspd-fx13 -ErrorAction SilentlyContinue
Unregister-ScheduledTask hostspd-fx13 -Confirm:$false
$mine | Where-Object { !$_.HasExited } | ForEach-Object { Stop-Process -Id $_.Id -Force }
$dump.WaitForExit(60000) | Out-Null

Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
$me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$task = @(Get-ScheduledTask hostspd-fx13 -ErrorAction SilentlyContinue).Count
$etw = @(logman query -ets | Select-String 'hostspd').Count
$hostsOk = (Get-FileHash $hosts).Hash -eq (Get-FileHash $backup).Hash
"me_sid=$me" | Set-Content (Join-Path $Out 'identity.txt')
"task_left=$task etw_sessions=$etw hosts_restored=$hostsOk" | Set-Content (Join-Path $Out 'restore.txt')
