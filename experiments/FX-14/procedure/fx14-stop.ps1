# FX-14 (stop): stop the instrumentation, collect power and session events, restore everything.
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$svc = 'hostspd-fx14'; $test = 'hostspd-user-a'
& "$PSScriptRoot\fx14-mark.ps1" -Out $Out -Label 'stop'
New-Item -ItemType File -Force "$Out\bin\stop.flag" | Out-Null
Start-Sleep 15
Get-ScheduledTask 'hostspd-fx14-*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask $_.TaskName; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
sc.exe stop $svc 2>&1 | Out-Null; Start-Sleep 3
sc.exe delete $svc | Out-Null
logman stop hostspd-dump -ets 2>&1 | Out-Null

# Power and session events since the start (time, provider, id, session id only; no names).
$t0 = [DateTime]::FromFileTimeUtc([long]((Get-Content "$Out\results\transitions.log" | Select-Object -First 1) -split "`t")[0]).ToLocalTime()
$ev = @()
$ev += Get-WinEvent -FilterHashtable @{ LogName = 'System'; StartTime = $t0; ProviderName = 'Microsoft-Windows-Kernel-Power', 'Microsoft-Windows-Power-Troubleshooter', 'Microsoft-Windows-Kernel-General', 'Service Control Manager' } -ErrorAction SilentlyContinue
$ev += Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-TerminalServices-LocalSessionManager/Operational'; StartTime = $t0 } -ErrorAction SilentlyContinue
$ev | Sort-Object TimeCreated | ForEach-Object {
  $sid = ([xml]$_.ToXml()).Event.UserData.EventXML.SessionID
  $param = if ($_.ProviderName -eq 'Service Control Manager') { (([xml]$_.ToXml()).Event.EventData.Data | Select-Object -First 1).'#text' } else { '' }
  if ($_.ProviderName -ne 'Service Control Manager' -or $param -match 'DNS|hostspd') { "$($_.TimeCreated.ToUniversalTime().ToFileTimeUtc())`t$($_.ProviderName)`t$($_.Id)`t$sid`t$param" }
} | Set-Content "$Out\results\events.tsv"

# Restore.
Remove-LocalUser $test -ErrorAction SilentlyContinue
Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$test" } | Remove-CimInstance -ErrorAction SilentlyContinue
Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
Remove-Item "$Out\bin" -Recurse -Force -ErrorAction SilentlyContinue
"service_left=$([bool](Get-Service $svc -ErrorAction SilentlyContinue)) tasks_left=$(@(Get-ScheduledTask 'hostspd-fx14-*' -ErrorAction SilentlyContinue).Count) user_left=$([bool](Get-LocalUser $test -ErrorAction SilentlyContinue)) profile_left=$(@(Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$test*" }).Count) etw_sessions=$(@(logman query -ets | Select-String 'hostspd').Count) hosts_restored=$((Get-FileHash $hosts).Hash -eq (Get-FileHash $backup).Hash)" | Set-Content "$Out\restore.txt"
Get-Content "$Out\restore.txt"
