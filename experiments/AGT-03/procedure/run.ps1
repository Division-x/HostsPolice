# AGT-03: does the agent show its "Not monitoring" notice in a session that is not at the console?
# Run elevated on the lab with the lab lock held, the owner signed in at the console and
# hostspd-user-a signed out. Needs testing/lab/{agent-probe.ps1,session.ps1} in -Tools.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File run.ps1 -Source <bundle> -Commit <sha> `
#     -WorkDir <new dir> -Tools <dir> -PasswordFile <file: 'hostspd-user-a <password>'>
#
# Builds the service and the agent, signs A in remotely (its agent starts from its Run value),
# then, for each condition, records what the session reports (SHQueryUserNotificationState) and
# stops the service for 40 s while polling A's agent windows every 2 s:
#   console    A at the console, unlocked (control: the notice is known to show here)
#   disc       A disconnected by WTSDisconnectSession/WTSConnectSession, not locked (LAB-011's way)
#   lock-con   A locked (LockWorkStation in A's session), still at the console
#   lock-disc  A locked, then the owner's session connected (the manual switch of LAB-007)
# Restores everything and compares the state. Prints no SIDs, machine user names or passwords.
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][string]$WorkDir,
    [Parameter(Mandatory)][string]$Tools,
    [Parameter(Mandatory)][string]$PasswordFile,
    [string]$User = 'hostspd-user-a'
)
$ErrorActionPreference = 'Continue'
$Src = "$WorkDir\src"; $Logs = "$WorkDir\logs"; $Priv = "$WorkDir\private"
$Shared = 'C:\ProgramData\hostspd-agt03'; $Bin = "$Shared\bin"; $Svc = 'hostspd-detector'
$RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run'; $AgentExe = "$Bin\hostspd-agent.exe"
New-Item -ItemType Directory -Force $WorkDir, $Logs, $Priv | Out-Null
$pw = ("$(Get-Content -Raw $PasswordFile)".Trim() -split '\s+', 2)[1]; Remove-Item -Force $PasswordFile
function Say([string]$t) { $l = "$((Get-Date).ToString('HH:mm:ss')) $t"; $l | Add-Content "$WorkDir\observations.log"; [Console]::Out.WriteLine($l) }
Add-Type 'using System; using System.Runtime.InteropServices; public static class Agt3 { [DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId(); }'
function Get-Sid([string]$u) { (New-Object Security.Principal.NTAccount($u)).Translate([Security.Principal.SecurityIdentifier]).Value }
function Get-Session { foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'explorer.exe'") { if ((Invoke-CimMethod -InputObject $p -MethodName GetOwner -ErrorAction SilentlyContinue).User -eq $User) { return [int]$p.SessionId } }; $null }
function At-Console { $s = Get-Session; $null -ne $s -and $s -eq [int][Agt3]::WTSGetActiveConsoleSessionId() }
function Get-Agent { foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'hostspd-agent.exe'") { if ("$($p.ExecutablePath)" -like "$Bin\*") { return $p } }; $null }
function Use-Hive([scriptblock]$Body) {
    $sid = Get-Sid $User
    if (Test-Path "Registry::HKEY_USERS\$sid") { return & $Body "Registry::HKEY_USERS\$sid" }
    $path = (Get-CimInstance Win32_UserProfile | Where-Object SID -eq $sid).LocalPath
    reg.exe load 'HKU\hostspd-agt03-hive' "$path\NTUSER.DAT" 2>&1 | Out-Null
    try { & $Body 'Registry::HKEY_USERS\hostspd-agt03-hive' }
    finally { [gc]::Collect(); [gc]::WaitForPendingFinalizers(); for ($i = 0; $i -lt 10; $i++) { reg.exe unload 'HKU\hostspd-agt03-hive' 2>&1 | Out-Null; if ($LASTEXITCODE -eq 0) { break }; Start-Sleep -Milliseconds 500 } }
}
function Get-State {
    [ordered]@{
        hosts    = (Get-FileHash "$env:SystemRoot\System32\drivers\etc\hosts").Hash
        etw      = @(logman query -ets 2>&1 | Where-Object { "$_" -match '^\s*hostspd' }).Count
        procs    = @(Get-Process -ErrorAction SilentlyContinue | Where-Object ProcessName -like '*hostspd*').Count
        services = @(Get-Service -ErrorAction SilentlyContinue | Where-Object Name -like '*hostspd*').Count
        tasks    = @(Get-ScheduledTask -TaskName 'hostspd*' -ErrorAction SilentlyContinue).Count
        shared   = Test-Path $Shared
        signedin = $null -ne (Get-Session)
        a_keys   = Use-Hive { param($h) "run=$([bool](Get-ItemProperty "$h\$RunKey" -Name 'hostspd-agent' -ErrorAction SilentlyContinue)) tray=$(@(Get-ChildItem "$h\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue | Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like '*hostspd-agent.exe' }).Count) aumid=$(Test-Path "$h\Software\Classes\AppUserModelId\hostspd.agent") sender=$(Test-Path "$h\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\hostspd.agent")" }
    }
}
# A task in A's session: the probe (windows mode) or a command.
function In-Session([string]$exe, [string]$arg, [string]$name) {
    $a = New-ScheduledTaskAction -Execute $exe -Argument $arg
    $p = New-ScheduledTaskPrincipal -UserId $User -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName "hostspd-agt03-$name" -Action $a -Principal $p -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force | Out-Null
    Start-ScheduledTask -TaskName "hostspd-agt03-$name"
}
function Probe {
    $out = "$Shared\out\windows.txt"; Remove-Item $out -ErrorAction SilentlyContinue
    In-Session 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Bin\agent-probe.ps1`" -Mode windows -Out `"$out`"" 'probe'
    $t = Get-Date; while (-not (Test-Path $out) -and ((Get-Date) - $t).TotalSeconds -lt 30) { Start-Sleep -Milliseconds 300 }
    Start-Sleep -Milliseconds 200
    Unregister-ScheduledTask -TaskName 'hostspd-agt03-probe' -Confirm:$false -ErrorAction SilentlyContinue
    $r = @{}; foreach ($l in @(Get-Content $out -ErrorAction SilentlyContinue)) { $k, $v = "$l" -split ' ', 2; $r[$k] = "$v" }
    if (-not (Test-Path $out)) { $r['error'] = 'no probe result' }
    $r
}
function Look([string]$cond, [string]$what) { $r = Probe; Say "$cond $what console=$(At-Console) quns=$($r['quns']) toplevel=$($r['toplevel']) titles=[$($r['titles'])]$(if ($r['error']) { ' ' + $r['error'] })"; $r }
function Outage([string]$cond) {
    $null = Look $cond 'before'
    sc.exe stop $Svc | Out-Null; $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Stopped' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    $t = Get-Date; $seen = $null
    do { $r = Look $cond ('down+{0:N0}s' -f ((Get-Date) - $t).TotalSeconds); if (-not $seen -and $r['titles'] -like '*Not monitoring*') { $seen = ((Get-Date) - $t).TotalSeconds }; Start-Sleep -Seconds 2 } while (((Get-Date) - $t).TotalSeconds -lt 40)
    sc.exe start $Svc | Out-Null; $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Running' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    Start-Sleep -Seconds 12   # agent reconnect backoff (up to 10 s)
    $null = Look $cond 'after-restart'
    Say ("RESULT {0}: notice {1}" -f $cond, $(if ($seen) { 'seen after {0:N0} s' -f $seen } else { 'NOT seen in 40 s' }))
}
function Switch-To([string]$u, [switch]$New) {
    $a = @{ Verb = 'switch'; User = $u }; $f = $null
    if ($New) { $f = "$env:ProgramData\labpw-$([guid]::NewGuid()).txt"; New-Item -ItemType File $f | Out-Null; icacls $f /inheritance:r /grant:r '*S-1-5-18:F' '*S-1-5-32-544:F' | Out-Null; [IO.File]::WriteAllText($f, $pw); $a['PasswordFile'] = $f }
    try { $r = & "$Tools\session.ps1" @a 2>&1 | Select-Object -Last 1 } finally { if ($f) { Remove-Item -Force $f -ErrorAction SilentlyContinue } }
    $who = if ($u -eq $User) { 'A' } else { 'console user' }; $res = [string]$r -replace '\(session.*$', ''
    Say "switch to ${who}: $res"
}

$Owner = ((Get-CimInstance Win32_ComputerSystem).UserName -split '\\')[-1]
$problems = @()
if (-not $Owner) { $problems += 'nobody at the console' }
if ($null -ne (Get-Session)) { $problems += 'A already signed in' }
if (Get-Service $Svc -ErrorAction SilentlyContinue) { $problems += 'service exists' }
if (Test-Path $Shared) { $problems += "$Shared exists" }
if (-not $pw) { $problems += 'no password' }
if ($problems) { Say "precondition failed: $($problems -join '; ')"; exit 1 }
$before = Get-State; $before.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" } | Set-Content "$Logs\state-before.txt"
$os = Get-CimInstance Win32_OperatingSystem; $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Say "AGT-03 commit $Commit windows $($os.Caption) $($cv.DisplayVersion) $($os.BuildNumber).$($cv.UBR)"
try {
    Say 'build'
    git init -q $Src 2>&1 | Out-Null; git -C $Src fetch -q $Source '+refs/*:refs/agt03/*' 2>&1 | Out-Null
    git -C $Src -c advice.detachedHead=false checkout -q --detach $Commit 2>&1 | Out-Null
    if ((git -C $Src rev-parse HEAD 2>$null) -ne $Commit) { throw 'commit not found' }
    $env:CARGO_TARGET_DIR = "$WorkDir\target"; $env:CARGO_TERM_COLOR = 'never'
    foreach ($b in @(@('service', 'build -p hostspd-service --release --locked --features lab-sink'), @('agent', 'build -p hostspd-agent --release --locked'))) {
        $p = Start-Process cargo -ArgumentList $b[1] -WorkingDirectory $Src -NoNewWindow -PassThru -RedirectStandardOutput "$Logs\build-$($b[0]).log" -RedirectStandardError "$Logs\build-$($b[0]).log.err"
        $null = $p.Handle; $p.WaitForExit(); if ($p.ExitCode -ne 0) { throw "build of $($b[0]) failed" }
    }
    New-Item -ItemType Directory -Force $Bin, "$Shared\out", "$Shared\cfg" | Out-Null
    Copy-Item "$env:CARGO_TARGET_DIR\release\hostspd-service.exe", "$env:CARGO_TARGET_DIR\release\hostspd-agent.exe", "$Tools\agent-probe.ps1" $Bin
    icacls $Shared /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
    icacls "$Shared\out" /grant "${User}:(OI)(CI)M" | Out-Null; icacls "$Shared\cfg" /grant "${User}:(OI)(CI)M" | Out-Null
    sc.exe create $Svc binPath= "`"$Bin\hostspd-service.exe`" --sink `"$Priv\sink.txt`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
    sc.exe sidtype $Svc unrestricted | Out-Null; sc.exe privs $Svc SeChangeNotifyPrivilege | Out-Null
    icacls $Priv /grant "*$(Get-Sid "NT SERVICE\$Svc"):(OI)(CI)M" | Out-Null
    sc.exe start $Svc | Out-Null; $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Running' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    if ((Get-Service $Svc).Status -ne 'Running') { throw 'service did not start' }
    $v = "`"$AgentExe`" --lang en --settings `"$Shared\cfg\settings.ini`""
    Use-Hive { param($h) New-Item -Force "$h\$RunKey" -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty "$h\$RunKey" -Name 'hostspd-agent' -Value $v } | Out-Null

    Switch-To $User -New
    $t = Get-Date; while (-not (Get-Agent) -and ((Get-Date) - $t).TotalSeconds -lt 60) { Start-Sleep 1 }
    if (-not (Get-Agent)) { throw 'agent did not start at sign-in' }
    Start-Sleep -Seconds 8
    Outage 'console'
    Switch-To $Owner; Start-Sleep -Seconds 3
    Outage 'disc'
    Switch-To $User; Start-Sleep -Seconds 3
    In-Session 'rundll32.exe' 'user32.dll,LockWorkStation' 'lock'; Start-Sleep -Seconds 5
    Unregister-ScheduledTask -TaskName 'hostspd-agt03-lock' -Confirm:$false -ErrorAction SilentlyContinue
    Outage 'lock-con'
    Switch-To $Owner; Start-Sleep -Seconds 3
    Outage 'lock-disc'
} catch {
    Say "ERROR $($_.Exception.Message)"
} finally {
    Say 'restore'
    Get-Process hostspd-agent -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Bin\*" } | Stop-Process -Force
    & "$Tools\session.ps1" logoff -User $User 2>&1 | ForEach-Object { Say "logoff: $_" }
    $t = Get-Date; while ((Get-CimInstance Win32_UserProfile | Where-Object SID -eq (Get-Sid $User)).Loaded -and ((Get-Date) - $t).TotalSeconds -lt 60) { Start-Sleep 2 }
    Use-Hive { param($h)
        Remove-ItemProperty "$h\$RunKey" -Name 'hostspd-agent' -ErrorAction SilentlyContinue
        Get-ChildItem "$h\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue | Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like '*\hostspd-agt03\bin\hostspd-agent.exe' } | Remove-Item -Recurse -Force
        Remove-Item "$h\Software\Classes\AppUserModelId\hostspd.agent" -Recurse -ErrorAction SilentlyContinue
        Remove-Item "$h\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\hostspd.agent" -Recurse -ErrorAction SilentlyContinue
    } | Out-Null
    Get-ScheduledTask -TaskName 'hostspd-agt03-*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask -TaskName $_.TaskName -ErrorAction SilentlyContinue; Unregister-ScheduledTask -TaskName $_.TaskName -Confirm:$false }
    if (Get-Service $Svc -ErrorAction SilentlyContinue) { sc.exe stop $Svc | Out-Null; Start-Sleep 3; sc.exe delete $Svc | Out-Null }
    Start-Sleep 2
    Remove-Item -Recurse -Force $Shared, $Src, "$WorkDir\target" -ErrorAction SilentlyContinue
    Remove-Item -Force "$env:ProgramData\labpw-*", "$env:ProgramData\labsess-*" -ErrorAction SilentlyContinue
    $after = Get-State; $after.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" } | Set-Content "$Logs\state-after.txt"
    $changed = @($before.Keys | Where-Object { "$($before[$_])" -ne "$($after[$_])" })
    Say "restore: changed=[$($changed -join ',')] ok=$($changed.Count -eq 0)"
}
