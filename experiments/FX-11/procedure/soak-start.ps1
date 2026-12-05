# Registers and starts scheduled task hostspd-soak (SYSTEM, session 0) running soak.ps1 for 24 h.
# Remove afterwards: Unregister-ScheduledTask hostspd-soak -Confirm:$false. Lab lock required.
param([string]$Dir = 'C:\AgentLab\Workspace\hostspd\FX-11', [int]$Hours = 24)
$a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File $Dir\soak.ps1 -Out $Dir\soak -Hours $Hours" -WorkingDirectory $Dir
$s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Hours ($Hours + 2)) -DisallowStartOnRemoteAppSession
$p = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
Register-ScheduledTask -TaskName 'hostspd-soak' -Action $a -Settings $s -Principal $p -Force | Out-Null
Start-ScheduledTask 'hostspd-soak'
Start-Sleep 20
(Get-ScheduledTask 'hostspd-soak').State
Get-Content "$Dir\soak\samples.jsonl" -ErrorAction SilentlyContinue
