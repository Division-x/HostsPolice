# SVC-02 setup, run over SSH by the lab account (administrator) with the lab lock held.
# Records the initial state, then: work folders and ACLs, credential files, the hosts fixture,
# and the product service `hostspd-detector` (lab-sink build) installed as ADR-0016 says.
param([Parameter(Mandatory)][string]$W)
$ErrorActionPreference = 'Stop'
$svc = 'hostspd-detector'
$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$S1 = (Get-Process explorer | Select-Object -First 1).SessionId
$owner = (Get-CimInstance Win32_ComputerSystem).UserName
function State {
    [ordered]@{
        hosts         = (Get-FileHash $hosts).Hash
        services      = @(Get-Service 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object Name)
        tasks         = @(Get-ScheduledTask 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object TaskName)
        pipes         = @(Get-ChildItem '\\.\pipe\' | Where-Object Name -like 'hostspd*' | ForEach-Object Name)
        sessions      = @(logman query -ets | Where-Object { $_ -match '^\s*hostspd' })
        test_accounts = @(Get-LocalUser 'hostspd-user-*' | ForEach-Object { "$($_.Name) enabled=$($_.Enabled)" })
        dnscache      = "$((Get-Service Dnscache).Status)"
    }
}
$before = State
if ($before.hosts -ne $baseline -or $before.services -or $before.pipes -or $before.sessions) { "not at baseline: $($before | ConvertTo-Json -Compress)"; exit 1 }
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
[ordered]@{ build = "$($cv.CurrentBuild).$($cv.UBR)"; display_version = $cv.DisplayVersion; console_session = $S1
    service_sha256 = (Get-FileHash "$W\bin\hostspd-service.exe").Hash; client_sha256 = (Get-FileHash "$W\bin\pipe_client.exe").Hash
    state = $before } | ConvertTo-Json -Depth 4 | Set-Content "$W\out\state-before.json"

# private and cred: SYSTEM and Administrators only (the workspace grants Users RX by inheritance).
foreach ($d in 'private', 'cred') {
    icacls "$W\$d" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
}
icacls "$W\out" /grant 'hostspd-user-a:(OI)(CI)M' 'hostspd-user-b:(OI)(CI)M' "${owner}:(OI)(CI)M" | Out-Null
foreach ($l in Get-Content "$W\cred\accounts.txt") {
    $u, $p = $l -split ' ', 2
    $tag = if ($u -like '*-a') { 'a' } else { 'b' }
    [IO.File]::WriteAllText("$W\cred\$tag.txt", "$u`n$p`n")
}
Remove-Item "$W\cred\accounts.txt" -Force

# One fixture name per identity (hosts-only, TEST-NET-1 addresses).
Copy-Item $hosts "$W\private\hosts.backup"
$fixture = "`r`n# hostspd SVC-02`r`n" + ((Get-Content "$W\fixture.txt") -join "`r`n") + "`r`n"
[IO.File]::WriteAllBytes($hosts, [IO.File]::ReadAllBytes("$W\private\hosts.backup") + [Text.Encoding]::ASCII.GetBytes($fixture))
ipconfig /flushdns | Out-Null

# The product service with its pipe; the sink (SIDs) goes to the private folder.
sc.exe create $svc binPath= "`"$W\bin\hostspd-service.exe`" --sink `"$W\private\sink.txt`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
sc.exe sidtype $svc unrestricted | Out-Null
sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
$ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$svc")).Translate([Security.Principal.SecurityIdentifier]).Value
icacls "$W\bin" /grant "*${ssid}:(OI)(CI)RX" | Out-Null
icacls "$W\private" /grant "*${ssid}:(OI)(CI)M" | Out-Null
sc.exe start $svc | Out-Null
$t = Get-Date
do { Start-Sleep -Milliseconds 200; $s = Get-CimInstance Win32_Service -Filter "Name='$svc'" } while ($s.State -ne 'Running' -and ((Get-Date) - $t).TotalSeconds -lt 30)
if ($s.State -ne 'Running') { "service not running: $($s.State) $($s.ExitCode)/$($s.ServiceSpecificExitCode)"; exit 1 }
"setup ok, console session $S1"
