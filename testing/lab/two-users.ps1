# hostspd Phase 2 exit run: two users, one machine (LAB-007). See testing/lab/README.md.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File two-users.ps1 `
#     -Source <git URL, repo path or bundle> -Commit <40-hex sha> -WorkDir <new dir> [-Operator <name>]
#
# Two standard test accounts sign in at the console by Fast User Switching. With -PasswordFile
# the script switches users itself through session.ps1 (LAB-010, nobody at the console);
# otherwise the person at the console does it when asked (lines starting with OWNER). Each account's
# agent starts from its Run value at sign-in. The script then drives both agents through
# agent-probe.ps1, run in each account's own session by a scheduled task (UI Automation does not
# cross sessions), and checks:
#   - both sessions resolve their own names at once; each history holds exactly what the
#     service attributed to that (SID, session) and nothing else (invariant 4);
#   - popup, aggregation, mutes and global mute (F-12..F-16);
#   - F-21 resets: service restart, logoff and logon (script), lock (the owner's switch);
#   - agent resources (OD-14) idle and through LAB-004, which runs with the agents connected.
# Then it restores everything, the test profiles' keys included, and compares the state before
# and after. Prints one verdict per check and RESULT: PASS|FAIL; exits 0 only on PASS.
# Needs an elevated admin, an owner signed in at the console, the two accounts signed out, AC
# power, Python for LAB-004. -Rehearse tries everything that needs no switching first (above). Never prints SIDs, user names of the machine or session numbers.
# ASCII only (PowerShell 5.1).
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][string]$WorkDir,
    [string]$Operator = 'unspecified',
    [string[]]$Accounts = @('hostspd-user-a', 'hostspd-user-b'),
    [string]$Python = 'C:\AgentLab\Tools\python\cpython-3.14.10-windows-x86_64-none\python.exe',
    [int]$WaitMinutes = 30,
    [switch]$NoRegression,  # trial runs only: LAB-004 is then 'not executed' and the run fails
    # Rehearsal without anyone at the console: the console user's own session is the only
    # account (agent started by a task), no switching, no lock or logoff checks, nobody signed
    # out, LAB-004 with -Quick. It proves the script's plumbing; it is never a LAB-007 verdict.
    [switch]$Rehearse,
    # Remote switching (LAB-010): a file with one 'account password' line per test account (the
    # private notes). Read once, deleted at once; each sign-in gets its own short-lived file,
    # readable only by SYSTEM and Administrators, that session.ps1 deletes. Never logged.
    [string]$PasswordFile = ''
)
$ErrorActionPreference = 'Continue'
$Src = Join-Path $WorkDir 'src'; $Logs = Join-Path $WorkDir 'logs'; $Priv = Join-Path $WorkDir 'private'
$Shared = 'C:\ProgramData\hostspd-lab007'; $Bin = Join-Path $Shared 'bin'
$Svc = 'hostspd-detector'   # the agent's default service name; LAB-004 installs the same
$HostsFile = "$env:SystemRoot\System32\drivers\etc\hosts"
$Results = New-Object System.Collections.ArrayList
$Pw = @{}
if ($PasswordFile) {
    foreach ($l in @(Get-Content $PasswordFile -ErrorAction SilentlyContinue)) { $k, $v = "$l".Trim() -split '\s+', 2; if ($k -and $v) { $Pw[$k] = $v } }
    Remove-Item -Force $PasswordFile -ErrorAction SilentlyContinue
}
$Tag = @{ $Accounts[0] = 'A'; $Accounts[1] = 'B' }   # labels used in every output line
# Variable names are case-insensitive: script-level names here must not match a loop variable.
# Progress goes to the console, never to the pipeline: functions that call it return values.
function Say([string]$t) { $l = "$((Get-Date).ToString('HH:mm:ss')) $t"; $l | Add-Content (Join-Path $WorkDir 'progress.log'); [Console]::Out.WriteLine($l); [Console]::Out.Flush() }
function Add-Result([string]$Verdict, [string]$Check, [string]$Detail) {
    [void]$Results.Add([pscustomobject]@{ Verdict = $Verdict; Check = $Check; Detail = $Detail }); Say "$Verdict $Check"
}
Add-Type 'using System; using System.Runtime.InteropServices; public static class Lab7 { [DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId(); [DllImport("wtsapi32.dll")] public static extern bool WTSLogoffSession(IntPtr server, int id, bool wait); }'

# --- Sessions, agents, profiles -------------------------------------------------------------
function Get-Sid([string]$u) { (New-Object Security.Principal.NTAccount($u)).Translate([Security.Principal.SecurityIdentifier]).Value }
# 0xFFFFFFFF (no session attached) while the console switches: kept as -1.
function Get-Console { $c = [int64][Lab7]::WTSGetActiveConsoleSessionId(); if ($c -gt [int]::MaxValue) { -1 } else { [int]$c } }
# Windows Home has no logoff.exe.
function Invoke-Logoff([int]$Session) { [Lab7]::WTSLogoffSession([IntPtr]::Zero, $Session, $false) | Out-Null }
# Session of each account's explorer.exe (signed in), keyed by account.
function Get-UserSessions {
    $r = @{}
    foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'explorer.exe'") {
        # A process may exit between the query and GetOwner.
        $u = (Invoke-CimMethod -InputObject $p -MethodName GetOwner -ErrorAction SilentlyContinue).User
        if ($u) { $r[$u] = [int]$p.SessionId }
    }
    $r
}
# The agent process of an account (ours: started from $Bin), or $null.
function Get-Agent([string]$u) {
    foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'hostspd-agent.exe'") {
        if ((Invoke-CimMethod -InputObject $p -MethodName GetOwner -ErrorAction SilentlyContinue).User -eq $u -and "$($p.ExecutablePath)" -like "$Bin\*") { return Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue }
    }
    $null
}
function Get-Profile([string]$u) { Get-CimInstance Win32_UserProfile | Where-Object { $_.SID -eq (Get-Sid $u) } }
# Runs $Body with the account's HKCU path as argument, mounting its hive when it is not loaded.
function Use-Hive([string]$u, [scriptblock]$Body) {
    $sid = Get-Sid $u
    if (Test-Path "Registry::HKEY_USERS\$sid") { return & $Body "Registry::HKEY_USERS\$sid" }
    $mount = 'hostspd-lab007-hive'
    reg.exe load "HKU\$mount" "$((Get-Profile $u).LocalPath)\NTUSER.DAT" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { return 'hive-not-mounted' }
    try { & $Body "Registry::HKEY_USERS\$mount" }
    finally {
        [gc]::Collect(); [gc]::WaitForPendingFinalizers()
        for ($i = 0; $i -lt 10; $i++) { reg.exe unload "HKU\$mount" 2>&1 | Out-Null; if ($LASTEXITCODE -eq 0) { break }; Start-Sleep -Milliseconds 500; [gc]::Collect() }
    }
}
$RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run'
# What LAB-007 could leave in a test profile. Values are not printed (paths).
function Get-ProfileState([string]$u) {
    $p = Get-Profile $u
    $keys = Use-Hive $u {
        param($h)
        $run = Get-ItemProperty "$h\$RunKey" -ErrorAction SilentlyContinue
        $runNames = @($run.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | ForEach-Object { $_.Name } | Sort-Object) -join ','
        $tray = @(Get-ChildItem "$h\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue | Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like '*\hostspd-agent.exe' }).Count
        "run=[$runNames] tray=$tray aumid=$(Test-Path "$h\Software\Classes\AppUserModelId\hostspd.agent") sender=$(Test-Path "$h\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\hostspd.agent")"
    }
    "profile=$([bool]$p) loaded=$($p.Loaded) $keys appdata=$(Test-Path "$($p.LocalPath)\AppData\Roaming\hostspd") files=$(@(Get-ChildItem -Recurse -Force -ErrorAction SilentlyContinue "$($p.LocalPath)" -Filter '*hostspd*').Count)"
}
function Remove-AgentKeys([string]$u, [switch]$TrayOnly) {
    Use-Hive $u {
        param($h)
        Get-ChildItem "$h\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue |
            Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like '*\hostspd-lab007\bin\hostspd-agent.exe' } | Remove-Item -Recurse -Force
        if ($TrayOnly) { return }
        Remove-ItemProperty "$h\$RunKey" -Name 'hostspd-agent' -ErrorAction SilentlyContinue
        Remove-Item "$h\Software\Classes\AppUserModelId\hostspd.agent" -Recurse -ErrorAction SilentlyContinue
        Remove-Item "$h\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\hostspd.agent" -Recurse -ErrorAction SilentlyContinue
    } | Out-Null
}
function Get-LabState {
    [ordered]@{
        hosts     = (Get-FileHash $HostsFile).Hash
        sessions  = @(logman query -ets 2>&1 | Where-Object { "$_" -match '^\s*hostspd' }).Count
        processes = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like '*hostspd*' }).Count
        services  = @(Get-Service -ErrorAction SilentlyContinue | Where-Object { $_.Name -like '*hostspd*' }).Count
        tasks     = @(Get-ScheduledTask -TaskName 'hostspd*' -ErrorAction SilentlyContinue).Count
        pipe      = @([IO.Directory]::GetFiles('\\.\pipe\')) -contains '\\.\pipe\hostspd-detector'
        shared    = Test-Path $Shared
        dnscache  = [string](Get-Service Dnscache).Status
    }
}

# --- Probes in a session ---------------------------------------------------------------------
# Starts agent-probe.ps1 by a task as $u (an account, the owner, or SYSTEM) in its session.
function Start-Probe([string]$u, [string]$Mode, [string]$Arg = '', [string]$Act = '') {
    $k = if ($Tag[$u]) { $Tag[$u] } elseif ($u -eq 'SYSTEM') { 'S' } else { 'O' }
    $out = Join-Path $Shared "out-$k\$Mode.txt"; Remove-Item $out -ErrorAction SilentlyContinue
    $task = "hostspd-lab007-probe-$k"
    $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Bin\agent-probe.ps1`" -Mode $Mode -Arg `"$Arg`" -Act `"$Act`" -Out `"$out`""
    $p = if ($u -eq 'SYSTEM') { New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount } else { New-ScheduledTaskPrincipal -UserId $u -LogonType Interactive -RunLevel Limited }
    $s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
    Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null
    Start-ScheduledTask -TaskName $task
    [pscustomobject]@{ Out = $out; Task = $task }
}
# Waits for a started probe; returns its lines as a hashtable (first word -> rest).
function Wait-Probe($h, [int]$Seconds = 60) {
    $t = Get-Date
    while (-not (Test-Path $h.Out) -and ((Get-Date) - $t).TotalSeconds -lt $Seconds) { Start-Sleep -Milliseconds 300 }
    Start-Sleep -Milliseconds 200
    $r = @{}
    foreach ($l in @(Get-Content $h.Out -ErrorAction SilentlyContinue)) { $k, $v = "$l" -split ' ', 2; $r[$k] = "$v" }
    if (-not (Test-Path $h.Out)) { $r['error'] = 'probe gave no result' }
    Unregister-ScheduledTask -TaskName $h.Task -Confirm:$false -ErrorAction SilentlyContinue
    $r
}
function Probe([string]$u, [string]$Mode, [string]$Arg = '', [string]$Act = '') { Wait-Probe (Start-Probe $u $Mode $Arg $Act) }
$AgentExe = Join-Path $Bin 'hostspd-agent.exe'

# History rows per name, read in the session, against the service's attributions to the same
# (SID, session) since the last reading: equal, and no name of anyone else (invariant 4). The
# history list creates only the rows it shows (about 8), so each reading is cleared after it
# (Clear, F-20; queue and mutes are kept) and 8 rows or more fail as possibly cut short.
$HistSince = @{}
function Test-History([string]$u, [string[]]$Own) {
    $r = Probe $u 'history' $AgentExe 'clear'
    if ($r['window'] -eq 'none' -or $r['error']) { return $false, "$($Tag[$u]): history did not open [$($r['error'])$($r['titles'])]" }
    $got = @{}; foreach ($x in @($r['names'] -split ';' | Where-Object { $_ })) { $n, $c = $x -split '='; $got[$n] = [int]$c }
    $sid = Get-Sid $u; $sess = (Get-UserSessions)[$u]
    $since = $HistSince[$u]; $HistSince[$u] = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    $want = @{}
    foreach ($line in @(Get-Content "$Priv\sink.txt" -ErrorAction SilentlyContinue)) {
        if ($line -match '^(\d+) (\S+) -> .* \| session (\d+) pid \d+ sid (\S+)$' -and [int64]$Matches[1] -ge $since -and [int]$Matches[3] -eq $sess -and $Matches[4] -eq $sid) { $want[$Matches[2]] = 1 + [int]$want[$Matches[2]] }
    }
    $foreign = @($got.Keys | Where-Object { $Own -notcontains $_ })
    $diff = @(($got.Keys + $want.Keys) | Sort-Object -Unique | Where-Object { $got[$_] -ne $want[$_] })
    $d = "$($Tag[$u]): rows $($r['rows']), attributed $(($want.Values | Measure-Object -Sum).Sum), foreign $($foreign.Count)"
    if ($foreign.Count -gt 0 -or $diff.Count -gt 0 -or [int]$r['rows'] -eq 0 -or [int]$r['rows'] -ge 8) { return $false, "$d, differing names $($diff.Count)$(if ([int]$r['rows'] -ge 8) { ', 8 rows or more: possibly cut short' })" }
    return $true, $d
}
# Waits up to $Seconds until the account's agent windows match (or stop matching) $Like.
function Wait-Titles([string]$u, [string]$Like, [bool]$Present, [int]$Seconds) {
    $t = Get-Date
    do { $r = Probe $u 'windows'; $has = $r['titles'] -like $Like; if ($has -eq $Present) { return $true, ((Get-Date) - $t).TotalSeconds }; Start-Sleep -Seconds 2 } while (((Get-Date) - $t).TotalSeconds -lt $Seconds)
    # Failed: the last look, for diagnosis (titles are the agent's own, no hostnames here).
    return $false, ((Get-Date) - $t).TotalSeconds, "titles [$($r['titles'])] quns $($r['quns']) toplevel $($r['toplevel'])"
}
# Remote switch (LAB-010). -New: the account has no session, so its password is handed over.
function Switch-To([string]$u, [hashtable]$seen, [switch]$New) {
    # A hashtable: in an array splat '-PasswordFile' would bind as a positional value.
    $a = @{ Verb = 'switch'; User = $u }; $f = $null
    if ($New) {
        $f = Join-Path $env:ProgramData "labpw-$([guid]::NewGuid()).txt"
        New-Item -ItemType File $f | Out-Null
        icacls $f /inheritance:r /grant:r '*S-1-5-18:F' '*S-1-5-32-544:F' | Out-Null
        [IO.File]::WriteAllText($f, "$($Pw[$u])")
        $a['PasswordFile'] = $f
    }
    try { $r = & "$PSScriptRoot\session.ps1" @a 2>&1 | Select-Object -Last 1 }
    finally { if ($f) { Remove-Item -Force $f -ErrorAction SilentlyContinue } }
    $seen[(Get-Console)] = $true
    $who = if ($Tag.ContainsKey($u)) { $Tag[$u] } else { 'console user' }
    $res = [string]$r -replace '\(session.*$', ''
    Say "switch to ${who}: $res"
}
# A switching step: done by the script with -PasswordFile ($Act), otherwise asked of the person
# at the console. Either way it waits until $Done is true.
function Wait-Owner([string]$Text, [scriptblock]$Done, [scriptblock]$Act) {
    $t = Get-Date; $seen = @{}
    if ($PasswordFile) { Say "SWITCH $Text (remote)"; & $Act $seen } else { Say "OWNER $Text" }
    do {
        $seen[(Get-Console)] = $true
        if (& $Done $seen) { Say 'OWNER step observed'; return $true }
        Start-Sleep -Seconds 3
    } while (((Get-Date) - $t).TotalMinutes -lt $WaitMinutes)
    Say 'OWNER step not observed in time'; $false
}
function Sample-Agent($p) { $p.Refresh(); [pscustomobject]@{ Cpu = $p.TotalProcessorTime.TotalSeconds; Peak = $p.PeakWorkingSet64; At = Get-Date } }

# --- Preconditions --------------------------------------------------------------------------
New-Item -ItemType Directory -Force $WorkDir, $Logs, $Priv | Out-Null
$os = Get-CimInstance Win32_OperatingSystem
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$windows = "$($os.Caption) $($cv.DisplayVersion) $($os.BuildNumber).$($cv.UBR) $($os.OSArchitecture)"
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$Owner = (Get-CimInstance Win32_ComputerSystem).UserName
$problems = @()
if ($os.ProductType -ne 1) { $problems += 'not a Windows desktop' }
if ([int]$os.BuildNumber -ne 26300) { $problems += "build $($os.BuildNumber) not supported (ADR-0014)" }
if (-not $isAdmin) { $problems += 'needs an elevated admin' }
if (-not $Owner) { $problems += 'nobody signed in at the console' }
if ($Rehearse -and $Owner) { $Accounts = @(($Owner -split '\\')[-1]); $Tag = @{ $Accounts[0] = 'A' } }
foreach ($u in $(if ($Rehearse) { @() } else { $Accounts })) {
    $lu = Get-LocalUser $u -ErrorAction SilentlyContinue
    if (-not $lu -or -not (Get-Profile $u)) { $problems += "$($Tag[$u]): account or profile missing (LAB-002)"; continue }
    if (@(Get-LocalGroupMember -SID 'S-1-5-32-544' -ErrorAction SilentlyContinue | Where-Object { $_.SID.Value -eq $lu.SID.Value }).Count) { $problems += "$($Tag[$u]): is an administrator" }
    if ((Get-UserSessions).ContainsKey($u)) { $problems += "$($Tag[$u]): already signed in" }
}
if ($PasswordFile) {
    foreach ($u in $Accounts) { if (-not $Pw[$u]) { $problems += "$($Tag[$u]): no password in -PasswordFile" } }
    if (-not (Test-Path "$PSScriptRoot\session.ps1")) { $problems += 'session.ps1 missing (LAB-010)' }
    if (-not (Test-Path 'C:\AgentLab\Tools\PSTools\PsExec64.exe')) { $problems += 'PsExec missing (LAB-010)' }
}
if (Get-Service $Svc -ErrorAction SilentlyContinue) { $problems += "service $Svc already exists" }
if (Test-Path $Shared) { $problems += "$Shared already exists" }
if (Get-Process hostspd-agent -ErrorAction SilentlyContinue) { $problems += 'an agent is already running' }
if (-not $NoRegression -and -not (Test-Path $Python)) { $problems += 'Python not found (LAB-004)' }
if ((Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Where-Object BatteryStatus -eq 1)) { $problems += 'on battery' }
$header = @("hostspd Phase 2 exit run: two users (LAB-007)$(if ($Rehearse) { ', REHEARSAL' })", "script    sha256 $((Get-FileHash $PSCommandPath).Hash.ToLower())", "commit    $Commit", "windows   $windows", "operator  $Operator", "date      $((Get-Date).ToString('yyyy-MM-ddTHH:mm:ssK'))", '')
if ($problems.Count) { $l = $header + "precondition failed: $($problems -join '; ')"; $l | Set-Content -Encoding ASCII (Join-Path $WorkDir 'summary.txt'); $l; exit 1 }

$Before = Get-LabState
# The console user's profile is not inspected in a rehearsal (only its tray entry is removed).
$ProfBefore = @{}; if (-not $Rehearse) { foreach ($u in $Accounts) { $ProfBefore[$u] = Get-ProfileState $u } }
$Before.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" } | Set-Content "$Logs\state-before.txt"
$ProfBefore.GetEnumerator() | ForEach-Object { "$($Tag[$_.Key]) $($_.Value)" } | Add-Content "$Logs\state-before.txt"
$hostsOrig = [IO.File]::ReadAllBytes($HostsFile)
$ssid = $null; $tStart = Get-Date

# Fixture: three names per account, one both resolve, one for the owner, one for SYSTEM.
$Names = [ordered]@{}
foreach ($k in 'a1', 'a2', 'a3', 'b1', 'b2', 'b3', 'shared', 'owner', 'system') { $Names[$k] = "lab007-$k.hostspd.test" }
$Own = @{ $Accounts[0] = @($Names.a1, $Names.a2, $Names.a3, $Names.shared) }
if (-not $Rehearse) { $Own[$Accounts[1]] = @($Names.b1, $Names.b2, $Names.b3, $Names.shared) }

try {
    # --- Build and set up -------------------------------------------------------------------
    Say 'build'
    New-Item -ItemType Directory -Force $Src | Out-Null
    git -C $Src init -q 2>&1 | Out-Null
    git -C $Src fetch -q $Source $Commit 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { git -C $Src fetch -q $Source '+refs/*:refs/lab007-src/*' 2>&1 | Out-Null }
    git -C $Src -c advice.detachedHead=false checkout -q --detach $Commit 2>&1 | Out-Null
    if ((git -C $Src rev-parse HEAD 2>$null) -ne $Commit) { throw 'commit not found in the source' }
    $env:CARGO_TARGET_DIR = Join-Path $WorkDir 'target'; $env:CARGO_TERM_COLOR = 'never'
    foreach ($b in @(@('service', 'build -p hostspd-service --release --locked --features lab-sink'), @('agent', 'build -p hostspd-agent --release --locked'))) {
        # Not -Wait: it also waits for MSVC's lingering VCTIP.EXE (LAB-009).
        $p = Start-Process cargo -ArgumentList $b[1] -WorkingDirectory $Src -NoNewWindow -PassThru -RedirectStandardOutput "$Logs\build-$($b[0]).log" -RedirectStandardError "$Logs\build-$($b[0]).log.err"
        $null = $p.Handle; $p.WaitForExit()
        if ($p.ExitCode -ne 0) { throw "build of $($b[0]) failed, exit $($p.ExitCode)" }
    }
    New-Item -ItemType Directory -Force $Bin | Out-Null
    Copy-Item "$env:CARGO_TARGET_DIR\release\hostspd-service.exe", "$env:CARGO_TARGET_DIR\release\hostspd-agent.exe", "$PSScriptRoot\agent-probe.ps1" $Bin
    # Readable by every user (the agents and probes run from here); each probe writes only to its
    # own output folder, each agent's test settings file is its own (never the user's AppData).
    icacls $Shared /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
    foreach ($k in 'A', 'B', 'O', 'S') { New-Item -ItemType Directory -Force "$Shared\out-$k" | Out-Null }
    foreach ($u in $Accounts) { icacls "$Shared\out-$($Tag[$u])" /grant "${u}:(OI)(CI)M" | Out-Null; New-Item -ItemType Directory -Force "$Shared\cfg-$($Tag[$u])" | Out-Null; icacls "$Shared\cfg-$($Tag[$u])" /grant "${u}:(OI)(CI)M" | Out-Null }
    icacls "$Shared\out-O" /grant "${Owner}:(OI)(CI)M" | Out-Null

    $fix = ''; $i = 71; foreach ($nm in $Names.Values) { $fix += "192.0.2.$i $nm # hostspd LAB-007`r`n"; $i++ }
    [IO.File]::WriteAllBytes($HostsFile, $hostsOrig + [Text.Encoding]::ASCII.GetBytes("`r`n$fix"))
    ipconfig /flushdns | Out-Null

    sc.exe create $Svc binPath= "`"$Bin\hostspd-service.exe`" --sink `"$Priv\sink.txt`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
    sc.exe sidtype $Svc unrestricted | Out-Null
    sc.exe privs $Svc SeChangeNotifyPrivilege | Out-Null
    $ssid = Get-Sid "NT SERVICE\$Svc"
    icacls $Priv /grant "*${ssid}:(OI)(CI)M" | Out-Null
    sc.exe start $Svc | Out-Null
    $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Running' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    if ((Get-Service $Svc).Status -ne 'Running') { throw 'service did not start' }

    # Start at sign-in (F-10, ADR-0022): the agent's own Run value, with a test settings file.
    foreach ($u in $(if ($Rehearse) { @() } else { $Accounts })) {
        $v = "`"$AgentExe`" --lang en --settings `"$Shared\cfg-$($Tag[$u])\settings.ini`""
        $w = Use-Hive $u { param($h) New-Item -Force "$h\$RunKey" -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty "$h\$RunKey" -Name 'hostspd-agent' -Value $v; 'ok' }
        if ($w -ne 'ok') { throw "$($Tag[$u]): Run value not written ($w)" }
    }

    # --- Owner step 1: both accounts sign in ------------------------------------------------
    if ($Rehearse) {
        $a = New-ScheduledTaskAction -Execute $AgentExe -Argument "--lang en --settings `"$Shared\cfg-A\settings.ini`""
        $pr = New-ScheduledTaskPrincipal -UserId $Owner -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName 'hostspd-lab007-agent' -Action $a -Principal $pr -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0) -Force | Out-Null
        icacls "$Shared\cfg-A" /grant "${Owner}:(OI)(CI)M" | Out-Null
        Start-ScheduledTask -TaskName 'hostspd-lab007-agent'
        $t = Get-Date; while (-not (Get-Agent $Accounts[0]) -and ((Get-Date) - $t).TotalSeconds -lt 30) { Start-Sleep -Seconds 1 }
        $ok = [bool](Get-Agent $Accounts[0])
    } else { $ok = Wait-Owner "1: switch user to $($Accounts[0]), then switch user to $($Accounts[1]), then switch back to your own account" {
        param($seen)
        $s = Get-UserSessions
        (Get-Agent $Accounts[0]) -and (Get-Agent $Accounts[1]) -and $s[($Owner -split '\\')[-1]] -eq (Get-Console)
    } {
        param($seen)
        Switch-To $Accounts[0] $seen -New; Start-Sleep -Seconds 20
        Switch-To $Accounts[1] $seen -New; Start-Sleep -Seconds 20
        Switch-To ($Owner -split '\\')[-1] $seen
    } }
    if (-not $ok) { throw 'owner step 1 not observed' }
    $Ag = @{}; foreach ($u in $Accounts) { $Ag[$u] = Get-Agent $u; $HistSince[$u] = [DateTimeOffset]::new($Ag[$u].StartTime).ToUnixTimeMilliseconds() }
    if ($Rehearse) { Add-Result 'skipped' 'start at sign-in (F-10)' 'rehearsal: agent started by a task' }
    else { Add-Result 'passed' 'start at sign-in (F-10)' 'both agents started from their Run value at a real Fast User Switching sign-in' }
    # Connected: the service registered both (the agent retries every 10 s at most).
    $t = Get-Date
    do { Start-Sleep -Seconds 2; $reg = 0; $c = @(Get-Content "$Priv\sink.txt.notes" -ErrorAction SilentlyContinue | Select-String 'registered: (\d+)' | Select-Object -Last 1); if ($c) { $reg = [int]$c.Matches[0].Groups[1].Value } } while ($reg -lt $Accounts.Count -and ((Get-Date) - $t).TotalSeconds -lt 40)
    Say "service registered $reg agents"

    # --- Concurrent resolution and isolation (invariant 4) ----------------------------------
    $h = @(
        Start-Probe $Accounts[0] 'resolve' "$($Names.a1)*4|$($Names.shared)*3"
        if (-not $Rehearse) {
            Start-Probe $Accounts[1] 'resolve' "$($Names.b1)*4|$($Names.shared)*2"
            Start-Probe $Owner 'resolve' "$($Names.owner)*5|$($Names.shared)*3"
        }
        Start-Probe 'SYSTEM' 'resolve' "$($Names.system)*5|$($Names.shared)*2"
    )
    $res = @($h | ForEach-Object { Wait-Probe $_ 90 })
    Start-Sleep -Seconds 3
    $bad = @($res | Where-Object { $_['failed'] -ne '0' -or -not $_['ran'] })
    $iso = @(foreach ($u in $Accounts) { , (Test-History $u $Own[$u]) })
    $fail = @($iso | Where-Object { -not $_[0] })
    $d = "$($h.Count) identities resolved at once ($(($res | ForEach-Object { $_['ran'] }) -join '/') lookups, $($bad.Count) probes with failures); $(($iso | ForEach-Object { $_[1] }) -join '; ')"
    Add-Result $(if ($fail.Count -or $bad.Count -or $reg -lt $Accounts.Count) { 'failed' } else { 'passed' }) 'two sessions at once, 0 leaks (invariant 4)' "$d; service registered $reg"

    # --- Popup and aggregation (F-12..F-14), per account ------------------------------------
    $problems = @(); $passed = @()
    foreach ($u in $Accounts) {
        $x = $Tag[$u]; $first = $Own[$u][0]; $want = @{ $first = 4; $Names.shared = if ($x -eq 'A') { 3 } else { 2 } }
        $seen = @()
        foreach ($k in 1, 2) {
            $c = $null
            foreach ($n in $want.Keys) { if ($seen -notcontains $n) { $r = Probe $u 'card' $n; if ($r['count'] -ne '0') { $c = $n; break } } }
            if (-not $c) { $problems += "${x}: card $k missing [$($r['titles'])]"; break }
            if ($r['cards'] -ne '1') { $problems += "${x}: $($r['cards']) cards on screen (F-12)" }
            if ([int]$r['count'] -ne $want[$c]) { $problems += "${x}: card count $($r['count']), expected $($want[$c]) (F-13)" }
            if ($k -eq 1) { Start-Sleep -Seconds 12; if ((Probe $u 'card' $c)['count'] -eq '0') { $problems += "${x}: card gone before Dismiss (F-14)" } }
            $null = Probe $u 'invoke' 'Dismiss'; $seen += $c
        }
        if ((Probe $u 'windows')['titles']) { $problems += "${x}: a window is left after two Dismiss" }
        $passed += "${x}: one card at a time, counts x4 and x$($want[$Names.shared]), stays 12 s until Dismiss"
    }
    Add-Result $(if ($problems.Count) { 'failed' } else { 'passed' }) 'popup and aggregation (F-12..F-14)' $(if ($problems.Count) { $problems -join '; ' } else { $passed -join '; ' })

    # --- Per-name mutes (F-15) and global mute (F-16), per account --------------------------
    $problems = @(); $passed = @()
    foreach ($u in $Accounts) {
        $x = $Tag[$u]; $n2 = $Own[$u][1]; $n3 = $Own[$u][2]; $n1 = $Own[$u][0]
        $r = Probe $u 'alert' $n2
        if ($r['card'] -notlike "*$n2*") { $problems += "${x}: no card for name 2 [$($r['card'])]"; continue }
        $r = Probe $u 'invoke' 'Mute for this session'
        if ($r['invoked'] -ne 'True' -or $r['titles']) { $problems += "${x}: session mute did not close the card" }
        if ((Probe $u 'quiet' $n2)['titles']) { $problems += "${x}: session-muted name shown" }
        $r = Probe $u 'alert' $n3
        if ($r['card'] -notlike "*$n3*") { $problems += "${x}: no card for name 3" } else {
            $r = Probe $u 'invoke' 'Mute'
            if ($r['invoked'] -ne 'True' -or $r['titles']) { $problems += "${x}: timed mute did not close the card" }
            if ((Probe $u 'quiet' $n3)['titles']) { $problems += "${x}: timed-muted name shown" }
        }
        $null = Probe $u 'menu' $AgentExe 'toggle'
        if ((Probe $u 'menu' $AgentExe)['mute'] -ne 'On') { $problems += "${x}: Mute all did not turn on" }
        if ((Probe $u 'quiet' $n1)['titles'] -like "*$n1*") { $problems += "${x}: card shown under Mute all" }
        $null = Probe $u 'menu' $AgentExe 'toggle'
        if ((Probe $u 'menu' $AgentExe)['mute'] -ne 'Off') { $problems += "${x}: Mute all did not turn off" }
        $r = Probe $u 'alert' $n1
        if ($r['card'] -notlike "*$n1*") { $problems += "${x}: no card after Mute all off" } else { $null = Probe $u 'invoke' 'Dismiss' }
        $hr = Test-History $u $Own[$u]
        if (-not $hr[0]) { $problems += "history while muted: $($hr[1])" }
        $passed += "${x}: session and timed mute keep the name quiet, Mute all on/off, history kept recording ($($hr[1]))"
    }
    Add-Result $(if ($problems.Count) { 'failed' } else { 'passed' }) 'mutes and global mute (F-15, F-16)' $(if ($problems.Count) { $problems -join '; ' } else { $passed -join '; ' })

    # Mutes to be reset: name 2 muted for the session and Mute all on, in both.
    function Set-Mutes([string]$u) {
        $n2 = $Own[$u][1]
        $r = Probe $u 'alert' $n2
        if ($r['card'] -like "*$n2*") { $null = Probe $u 'invoke' 'Mute for this session' }   # a name still muted gives no card: fine
        $null = Probe $u 'menu' $AgentExe 'toggle'
        (Probe $u 'menu' $AgentExe)['mute'] -eq 'On'
    }
    # After a reset: Mute all off and name 2 shows a card again.
    function Test-Reset([string]$u) {
        $n2 = $Own[$u][1]
        $m = (Probe $u 'menu' $AgentExe)['mute']
        $r = Probe $u 'alert' $n2
        $card = $r['card'] -like "*$n2*"
        if ($card) { $null = Probe $u 'invoke' 'Dismiss' }
        if ($m -eq 'Off' -and $card) { return $true, "$($Tag[$u]): Mute all off, name shown again" }
        return $false, "$($Tag[$u]): Mute all $m, card [$($r['card'])]"
    }

    # --- F-21: service restart ----------------------------------------------------------------
    $problems = @(); $passed = @()
    foreach ($u in $Accounts) { if (-not (Set-Mutes $u)) { $problems += "$($Tag[$u]): mutes not set" } }
    sc.exe stop $Svc | Out-Null; $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Stopped' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    foreach ($u in $Accounts) { $w = Wait-Titles $u '*Not monitoring*' $true 30; if (-not $w[0]) { $problems += "$($Tag[$u]): no Not monitoring notice ($($w[2]))" } else { $passed += ('{0}: notice after {1:N0} s' -f $Tag[$u], $w[1]) } }
    sc.exe start $Svc | Out-Null; $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Running' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    foreach ($u in $Accounts) { $w = Wait-Titles $u '*Not monitoring*' $false 30; if (-not $w[0]) { $problems += "$($Tag[$u]): notice still shown" } else { $passed += ('{0}: cleared after {1:N0} s' -f $Tag[$u], $w[1]) } }
    # The agents reconnect with a backoff of up to 10 s: wait until the new instance has them all.
    $t = Get-Date
    do { Start-Sleep -Seconds 2; $since = @(Get-Content "$Priv\sink.txt.notes"); $i = [array]::FindLastIndex($since, [Predicate[string]] { param($l) $l -match ' running;' }); $c = @($since[$i..($since.Count - 1)] | Select-String 'registered: (\d+)' | Select-Object -Last 1); $regNow = if ($c) { [int]$c.Matches[0].Groups[1].Value } else { 0 } } while ($regNow -lt $Accounts.Count -and ((Get-Date) - $t).TotalSeconds -lt 40)
    if ($regNow -lt $Accounts.Count) { $problems += "new service instance registered $regNow agents in 40 s" }
    foreach ($u in $Accounts) { $r = Test-Reset $u; if ($r[0]) { $passed += $r[1] } else { $problems += $r[1] } }
    Add-Result $(if ($problems.Count) { 'failed' } else { 'passed' }) 'F-21 reset: service restart' $(if ($problems.Count) { $problems -join '; ' } else { $passed -join '; ' })

    # --- F-21: logoff of B (script), then lock of A and logon of B (owner) -------------------
    if ($Rehearse) { Add-Result 'skipped' 'F-21 reset: lock' 'rehearsal'; Add-Result 'skipped' 'F-21 reset: logoff and logon' 'rehearsal' } else {
    foreach ($u in $Accounts) { if (-not (Set-Mutes $u)) { Say "$($Tag[$u]): mutes not set before lock/logoff" } }
    $svcPid = (Get-CimInstance Win32_Service -Filter "Name='$Svc'").ProcessId
    $bSess = (Get-UserSessions)[$Accounts[1]]
    Invoke-Logoff $bSess
    $t = Get-Date; do { Start-Sleep -Seconds 1 } while (((Get-Agent $Accounts[1]) -or (Get-UserSessions).ContainsKey($Accounts[1])) -and ((Get-Date) - $t).TotalSeconds -lt 90)
    $gone = -not (Get-Agent $Accounts[1]) -and -not (Get-UserSessions).ContainsKey($Accounts[1])
    $aSess = (Get-UserSessions)[$Accounts[0]]
    $ok = Wait-Owner "2: switch user to $($Accounts[0]) (unlock it), then switch user to $($Accounts[1]) (sign in again), then switch back to your own account" {
        param($seen)
        $s = Get-UserSessions
        $seen[$aSess] -and (Get-Agent $Accounts[1]) -and $s[($Owner -split '\\')[-1]] -eq (Get-Console)
    } {
        param($seen)
        Switch-To $Accounts[0] $seen; Start-Sleep -Seconds 5
        Switch-To $Accounts[1] $seen -New; Start-Sleep -Seconds 20
        Switch-To ($Owner -split '\\')[-1] $seen
    }
    if (-not $ok) { throw 'owner step 2 not observed' }
    Start-Sleep -Seconds 5
    $sameA = (Get-Agent $Accounts[0]).Id -eq $Ag[$Accounts[0]].Id
    $sameSvc = (Get-CimInstance Win32_Service -Filter "Name='$Svc'").ProcessId -eq $svcPid
    $r = Test-Reset $Accounts[0]
    Add-Result $(if ($r[0] -and $sameA -and $sameSvc) { 'passed' } else { 'failed' }) 'F-21 reset: lock' "$($r[1]); same agent process $sameA, same service process $sameSvc (so only the lock could reset)"
    $t = Get-Date; do { Start-Sleep -Seconds 2; $reg2 = [int](@(Get-Content "$Priv\sink.txt.notes" | Select-String 'registered: (\d+)' | Select-Object -Last 1).Matches[0].Groups[1].Value) } while ($reg2 -le $reg -and ((Get-Date) - $t).TotalSeconds -lt 40)
    $r = Test-Reset $Accounts[1]
    Add-Result $(if ($gone -and $r[0]) { 'passed' } else { 'failed' }) 'F-21 reset: logoff and logon' "B: agent and session ended at logoff $gone; after signing in again $($r[1])"
    $Ag[$Accounts[1]] = Get-Agent $Accounts[1]
    $HistSince[$Accounts[1]] = [DateTimeOffset]::new($Ag[$Accounts[1]].StartTime).ToUnixTimeMilliseconds()
    }

    # --- History after everything, and OD-14 idle ------------------------------------------
    $hist = @(foreach ($u in $Accounts) { , (Test-History $u $Own[$u]) })
    $rows = @{}; foreach ($u in $Accounts) { $rows[$u] = (Probe $u 'history' $AgentExe)['names'] }
    $s0 = @{}; foreach ($u in $Accounts) { $s0[$u] = Sample-Agent $Ag[$u] }
    Start-Sleep -Seconds 30
    $idle = @(); $over = @()
    foreach ($u in $Accounts) {
        $s1 = Sample-Agent $Ag[$u]; $cpu = 100 * ($s1.Cpu - $s0[$u].Cpu) / (($s1.At - $s0[$u].At).TotalSeconds * [Environment]::ProcessorCount); $mb = [math]::Round($s1.Peak / 1MB, 1)
        $idle += ('{0}: peak {1} MB, idle CPU {2:N2} %' -f $Tag[$u], $mb, $cpu); if ($mb -gt 128 -or $cpu -gt 3) { $over += $Tag[$u] }
    }

    # --- LAB-004 with both agents connected ---------------------------------------------------
    [IO.File]::WriteAllBytes($HostsFile, $hostsOrig); ipconfig /flushdns | Out-Null
    sc.exe stop $Svc | Out-Null; $t = Get-Date; do { Start-Sleep -Milliseconds 300 } while ((Get-Service $Svc).Status -ne 'Stopped' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    sc.exe delete $Svc | Out-Null; Start-Sleep -Seconds 2
    if ($NoRegression) { Add-Result 'not executed' 'LAB-004 with the agents connected' '-NoRegression (trial run)' }
    else {
        Say 'LAB-004 (about 25 min)'
        $samples = "$Logs\od14-lab004.csv"; 'time,account,working_set_mb,cpu_s' | Set-Content $samples
        $ids = ($Accounts | ForEach-Object { "$($Tag[$_])=$($Ag[$_].Id)" }) -join ','
        @"
while (`$true) {
    foreach (`$x in '$ids'.Split(',')) {
        `$k, `$i = `$x.Split('='); `$p = Get-Process -Id `$i -ErrorAction SilentlyContinue
        if (`$p) { [string]::Format([Globalization.CultureInfo]::InvariantCulture, '{0},{1},{2:F1},{3:F3}', (Get-Date).ToString('s'), `$k, (`$p.WorkingSet64 / 1MB), `$p.TotalProcessorTime.TotalSeconds) | Add-Content '$samples' }
    }
    Start-Sleep 10
}
"@ | Set-Content "$Logs\sampler.ps1"
        $sampler = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$Logs\sampler.ps1`""
        $s0 = @{}; foreach ($u in $Accounts) { $s0[$u] = Sample-Agent $Ag[$u] }
        $quick = if ($Rehearse) { @{ Quick = $true } } else { @{} }
        & "$PSScriptRoot\regression.ps1" -Source $Source -Commit $Commit -WorkDir "$WorkDir\lab004" -Python $Python @quick *>&1 | Set-Content "$Logs\lab004.log"
        $rc = $LASTEXITCODE
        Stop-Process -Id $sampler.Id -Force -ErrorAction SilentlyContinue
        $lab004 = (Get-Content "$WorkDir\lab004\summary.txt" -ErrorAction SilentlyContinue | Select-String '^RESULT') -join ''
        $notes = "$WorkDir\lab004\run\svc\sink.txt.notes"
        $regMax = (@(Get-Content $notes -ErrorAction SilentlyContinue | Select-String 'registered: (\d+)' | ForEach-Object { [int]$_.Matches[0].Groups[1].Value }) + 0 | Measure-Object -Maximum).Maximum
        $alive = @($Accounts | Where-Object { (Get-Agent $_).Id -eq $Ag[$_].Id }).Count
        $histAfter = @{}; foreach ($u in $Accounts) { $histAfter[$u] = (Probe $u 'history' $AgentExe)['names'] }
        $leak = @($Accounts | Where-Object { $histAfter[$_] -ne $rows[$_] })
        foreach ($u in $Accounts) {
            $s1 = Sample-Agent $Ag[$u]; $cpu = 100 * ($s1.Cpu - $s0[$u].Cpu) / (($s1.At - $s0[$u].At).TotalSeconds * [Environment]::ProcessorCount); $mb = [math]::Round($s1.Peak / 1MB, 1)
            $idle += ('{0} through LAB-004: peak {1} MB, mean CPU {2:N2} %' -f $Tag[$u], $mb, $cpu); if ($mb -gt 128 -or $cpu -gt 3) { $over += $Tag[$u] }
        }
        $n = $Accounts.Count
        # A rehearsal runs LAB-004 -Quick (FAIL on its trial counts by design), and the console
        # user is one of LAB-004's identities, so its history does change.
        $ok = $regMax -ge $n -and $alive -eq $n -and ($Rehearse -or ($rc -eq 0 -and $lab004 -match 'PASS' -and $leak.Count -eq 0))
        Add-Result $(if ($ok) { 'passed' } else { 'failed' }) 'LAB-004 with the agents connected' "$(if ($Rehearse) { 'rehearsal, -Quick: ' })$lab004; its service registered up to $regMax agents per instance; agents alive $alive/$n; histories unchanged by LAB-004's resolutions: $($leak.Count -eq 0)"
    }
    Add-Result $(if ($over.Count) { 'failed' } else { 'passed' }) 'agent resources (OD-14: 128 MB, 3 % idle CPU)' ($idle -join '; ')
    $fail = @($hist | Where-Object { -not $_[0] })
    Add-Result $(if ($fail.Count) { 'failed' } else { 'passed' }) 'histories at the end, 0 leaks (invariant 4)' (($hist | ForEach-Object { $_[1] }) -join '; ')
} catch {
    Add-Result 'failed' 'run' "$($_.Exception.Message)"
} finally {
    Say 'restore'
    # Quit both agents (menu Quit), then sign both accounts out.
    foreach ($u in $Accounts) { if (Get-Agent $u) { $null = Probe $u 'quit' $AgentExe } }
    Start-Sleep -Seconds 2
    $quit = @($Accounts | Where-Object { Get-Agent $_ }).Count -eq 0
    Get-Process hostspd-agent -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Bin\*" } | Stop-Process -Force
    # Never the console user's own session (a rehearsal's only account).
    if (-not $Rehearse) {
        foreach ($u in $Accounts) { $s = (Get-UserSessions)[$u]; if ($null -ne $s) { Invoke-Logoff $s } }
        $t = Get-Date; do { Start-Sleep -Seconds 2 } while (@($Accounts | Where-Object { (Get-UserSessions).ContainsKey($_) -or (Get-Profile $_).Loaded }).Count -and ((Get-Date) - $t).TotalSeconds -lt 120)
    }
    foreach ($u in $Accounts) { Remove-AgentKeys $u -TrayOnly:$Rehearse }
    Get-ScheduledTask -TaskName 'hostspd-lab007-*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask -TaskName $_.TaskName -ErrorAction SilentlyContinue; Unregister-ScheduledTask -TaskName $_.TaskName -Confirm:$false }
    if (Get-Service $Svc -ErrorAction SilentlyContinue) { sc.exe stop $Svc | Out-Null; Start-Sleep -Seconds 3; sc.exe delete $Svc | Out-Null }
    if ($ssid) { icacls $Priv /remove "*$ssid" | Out-Null }
    [IO.File]::WriteAllBytes($HostsFile, $hostsOrig); ipconfig /flushdns | Out-Null
    Start-Sleep -Seconds 2
    Remove-Item -Recurse -Force $Shared -ErrorAction SilentlyContinue
    Remove-Item -Force "$env:ProgramData\labpw-*", "$env:ProgramData\labsess-*" -ErrorAction SilentlyContinue   # password hand-over files
    $After = Get-LabState
    $changed = @($Before.Keys | Where-Object { "$($Before[$_])" -ne "$($After[$_])" })
    $profChanged = @($(if ($Rehearse) { @() } else { $Accounts }) | Where-Object { (Get-ProfileState $_) -ne $ProfBefore[$_] } | ForEach-Object { $Tag[$_] })
    $After.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" } | Set-Content "$Logs\state-after.txt"
    if (-not $Rehearse) { foreach ($u in $Accounts) { "$($Tag[$u]) $(Get-ProfileState $u)" | Add-Content "$Logs\state-after.txt" } }
    Add-Result $(if ($changed.Count -or $profChanged.Count) { 'failed' } else { 'passed' }) 'restore' "machine changed=[$($changed -join ',')]; test profiles changed=[$($profChanged -join ',')]; agents quit from their menu $quit; $(if ($Rehearse) { 'rehearsal: nobody signed out' } else { 'both accounts signed out' })"
    Remove-Item -Recurse -Force $Src, (Join-Path $WorkDir 'target'), "$WorkDir\lab004\src" -ErrorAction SilentlyContinue
}

$failed = @($Results | Where-Object { $_.Verdict -ne 'passed' })
$lines0 = @($Results | ForEach-Object { '{0,-13} {1} :: {2}' -f $_.Verdict, $_.Check, $_.Detail })
$result = if ($Rehearse) { "RESULT: REHEARSAL (not a LAB-007 verdict), failed $(@($Results | Where-Object { $_.Verdict -eq 'failed' }).Count)" }
elseif ($failed.Count -eq 0 -and $Results.Count -gt 0) { 'RESULT: PASS' } else { 'RESULT: FAIL' }
$lines = $header + $lines0 + '' + ("duration  {0:N0} min" -f ((Get-Date) - $tStart).TotalMinutes) + $result
$lines | Set-Content -Encoding ASCII (Join-Path $WorkDir 'summary.txt')
$lines
if ($Rehearse) { if (@($Results | Where-Object { $_.Verdict -eq 'failed' }).Count) { exit 1 } else { exit 0 } }
if ($failed.Count -eq 0) { exit 0 } else { exit 1 }
