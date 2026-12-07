# SVC-01 lifecycle and soak (stop): stop through the SCM, collect power and session events,
# label SIDs, restore everything. The raw sink (with SIDs) goes to $Root\private, never fetched.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$svc = 'hostspd-detector'; $test = 'hostspd-svc01-u'
$fx14 = "$Root\src\experiments\FX-14\procedure"; $results = "$Out\results"
& "$fx14\fx14-mark.ps1" -Out $Out -Label 'stop'
New-Item -ItemType File -Force "$Out\bin\stop.flag" | Out-Null
Start-Sleep 70   # the sampler sleeps 60 s
Get-ScheduledTask 'hostspd-svc01-*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask $_.TaskName; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
$t0 = [DateTime]::FromFileTimeUtc([long]((Get-Content "$results\transitions.log" | Select-Object -First 1) -split "`t")[0]).ToLocalTime()
$stopAt = Get-Date
sc.exe stop $svc | Out-Null
$w = Get-Date
do { Start-Sleep -Milliseconds 200; $s = Get-CimInstance Win32_Service -Filter "Name='$svc'" } while ($s.State -ne 'Stopped' -and ((Get-Date) - $w).TotalSeconds -lt 60)
Start-Sleep 2
$scm = @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Service Control Manager'; Id = 7031, 7034; StartTime = $t0 } -ErrorAction SilentlyContinue | Where-Object { $_.Properties[0].Value -eq $svc })
@("state=$($s.State) exit=$($s.ExitCode) specific=$($s.ServiceSpecificExitCode)",
  "scm_7031_7034_since_start=$($scm.Count) after_stop=$(@($scm | Where-Object TimeCreated -ge $stopAt).Count)",
  "etw_sessions_after_stop=$(@(logman query -ets | Where-Object { $_ -match '^\s*hostspd' }).Count)") | Set-Content "$results\stop.txt"
sc.exe delete $svc | Out-Null

# Power and session events since the start (time, provider, id, session id only; no names).
$ev = @()
$ev += Get-WinEvent -FilterHashtable @{ LogName = 'System'; StartTime = $t0; ProviderName = 'Microsoft-Windows-Kernel-Power', 'Microsoft-Windows-Power-Troubleshooter', 'Microsoft-Windows-Kernel-General', 'Service Control Manager' } -ErrorAction SilentlyContinue
$ev += Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-TerminalServices-LocalSessionManager/Operational'; StartTime = $t0 } -ErrorAction SilentlyContinue
$ev | Sort-Object TimeCreated | ForEach-Object {
  $sid = ([xml]$_.ToXml()).Event.UserData.EventXML.SessionID
  $param = if ($_.ProviderName -eq 'Service Control Manager') { (([xml]$_.ToXml()).Event.EventData.Data | Select-Object -First 1).'#text' } else { '' }
  if ($_.ProviderName -ne 'Service Control Manager' -or $param -match 'DNS|hostspd') { "$($_.TimeCreated.ToUniversalTime().ToFileTimeUtc())`t$($_.ProviderName)`t$($_.Id)`t$sid`t$param" }
} | Set-Content "$results\events.tsv"

# SIDs to labels, before the test user is removed.
$owner = (Get-CimInstance Win32_ComputerSystem).UserName
$label = @{ 'S-1-5-18' = 'SID-SYSTEM' }
try { $label[(New-Object Security.Principal.NTAccount($test)).Translate([Security.Principal.SecurityIdentifier]).Value] = 'SID-TEST-USER' } catch {}
foreach ($p in Get-CimInstance Win32_UserProfile | Where-Object { -not $_.Special }) {
  if (-not $label[$p.SID]) { try { if ((New-Object Security.Principal.SecurityIdentifier($p.SID)).Translate([Security.Principal.NTAccount]).Value -eq $owner) { $label[$p.SID] = 'SID-OWNER' } } catch {} }
}
New-Item -ItemType Directory -Force "$Root\private" | Out-Null
Get-Content "$results\sink.txt" | Where-Object { $_ -match ' [a-z0-9.-]+\.hostspd\.test -> ' } | ForEach-Object {
  if ($_ -match ' sid (S-[0-9-]+)$') { $l = $label[$Matches[1]]; if (-not $l) { $l = 'SID-OTHER' }; $_ -replace ' sid S-[0-9-]+$', " sid $l" } else { $_ }
} | Set-Content "$results\sink-labelled.txt"
Move-Item "$results\sink.txt" "$Root\private\lifecycle-sink-raw.txt" -Force

Remove-LocalUser $test -ErrorAction SilentlyContinue
Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$test" } | Remove-CimInstance -ErrorAction SilentlyContinue
Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
Remove-Item "$Out\bin" -Recurse -Force -ErrorAction SilentlyContinue
"service_left=$([bool](Get-Service $svc -ErrorAction SilentlyContinue)) tasks_left=$(@(Get-ScheduledTask 'hostspd-svc01-*' -ErrorAction SilentlyContinue).Count) user_left=$([bool](Get-LocalUser $test -ErrorAction SilentlyContinue)) profile_left=$(@(Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$test*" }).Count) etw_sessions=$(@(logman query -ets | Select-String 'hostspd').Count) hosts_restored=$((Get-FileHash $hosts).Hash -eq (Get-FileHash $backup).Hash)" | Set-Content "$Out\restore.txt"
Get-Content "$results\stop.txt", "$Out\restore.txt"
