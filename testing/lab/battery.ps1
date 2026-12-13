# hostspd lab battery: ADR-0017 rule 10, LAB-006. See testing/lab/README.md.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File battery.ps1 `
#     -Source <git URL, repo path or bundle> -Commit <40-hex sha> -WorkDir <new dir> [-Operator <name>]
#
# Tests one commit (never a working tree) on this Windows machine: fetches it, builds it natively,
# runs the tests and the smoke checks below, restores the machine and compares its state with the
# state before. Prints one verdict per check and exits 0 only on PASS. ASCII only (PowerShell 5.1).
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][string]$WorkDir,
    [string]$Operator = 'unspecified'
)
$ErrorActionPreference = 'Continue'
$SupportedBuilds = @(26300) # ADR-0014: 26H2 only
$Src = Join-Path $WorkDir 'src'
$Logs = Join-Path $WorkDir 'logs'
$Results = New-Object System.Collections.ArrayList

function Add-Result([string]$Verdict, [string]$Check, [string]$Detail) {
    [void]$Results.Add([pscustomobject]@{ Verdict = $Verdict; Check = $Check; Detail = $Detail })
}

# Runs a native command in $Src with output to logs\<name>.log; returns the exit code.
# Waits for the process itself, not with -Wait: that waits for every descendant too, and MSVC's
# linker can leave VCTIP.EXE running for many minutes (LAB-009). The handle is read at once so
# that ExitCode is still available after the process exits.
function Invoke-Logged([string]$Name, [string]$Exe, [string]$ArgLine) {
    $log = Join-Path $Logs "$Name.log"
    $p = Start-Process -FilePath $Exe -ArgumentList $ArgLine -WorkingDirectory $Src -NoNewWindow `
        -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
    $null = $p.Handle
    $p.WaitForExit()
    return $p.ExitCode
}

# Sums the "test result:" lines of a cargo test log.
function Get-TestCounts([string]$Name) {
    $c = @{ passed = 0; failed = 0; ignored = 0 }
    foreach ($f in "$Logs\$Name.log", "$Logs\$Name.log.err") {
        if (-not (Test-Path $f)) { continue }
        foreach ($m in (Select-String -Path $f -Pattern 'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored')) {
            $c.passed += [int]$m.Matches[0].Groups[1].Value
            $c.failed += [int]$m.Matches[0].Groups[2].Value
            $c.ignored += [int]$m.Matches[0].Groups[3].Value
        }
    }
    return $c
}

# hostspd-* ETW sessions. logman's exit code is checked (LAB-008): an empty list means "no
# session", never "logman failed". After three failed tries the list is one 'logman-failed:<code>'
# entry, which fails the checks and the restore comparison instead of passing them.
function Get-HostspdSessions {
    for ($i = 1; $i -le 3; $i++) {
        $out = logman query -ets 2>&1; $code = $LASTEXITCODE
        if ($code -eq 0) { return @($out | Where-Object { "$_" -match '^\s*hostspd' } | ForEach-Object { ("$_".Trim() -split '\s+')[0] } | Sort-Object) }
        Start-Sleep -Milliseconds 500
    }
    return @("logman-failed:$code")
}

# Waits up to $Seconds for an ETW session; returns found (bool), seconds waited, last session list.
function Wait-HostspdSession([string]$Name, [int]$Seconds) {
    $t = Get-Date
    do {
        $ss = Get-HostspdSessions
        if ($ss -contains $Name) { return $true, ((Get-Date) - $t).TotalSeconds, $ss }
        Start-Sleep -Milliseconds 500
    } while (((Get-Date) - $t).TotalSeconds -lt $Seconds)
    return $false, ((Get-Date) - $t).TotalSeconds, $ss
}

# Installs the product service as $Name with ADR-0016's identity (LocalService, unrestricted
# service SID, SeChangeNotifyPrivilege only) and grants its SID read access to $Bin. Returns the
# service SID, which Remove-BatteryService needs.
function Install-BatteryService([string]$Name) {
    sc.exe create $Name binPath= "`"$(Join-Path $Bin 'hostspd-service.exe')`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
    sc.exe sidtype $Name unrestricted | Out-Null
    sc.exe privs $Name SeChangeNotifyPrivilege | Out-Null
    $sid = (New-Object Security.Principal.NTAccount("NT SERVICE\$Name")).Translate([Security.Principal.SecurityIdentifier]).Value
    icacls $Bin /grant "*${sid}:(OI)(CI)RX" | Out-Null
    return $sid
}

# Waits up to 30 s for a service state; returns the Win32_Service object.
function Wait-ServiceState([string]$Name, [string]$State) {
    $t = Get-Date
    do { Start-Sleep -Milliseconds 200; $s = Get-CimInstance Win32_Service -Filter "Name='$Name'" } while ($s.State -ne $State -and ((Get-Date) - $t).TotalSeconds -lt 30)
    return $s
}

function Remove-BatteryService([string]$Name, [string]$Sid) {
    if ((Get-Service $Name -ErrorAction SilentlyContinue).Status -eq 'Running') { sc.exe stop $Name | Out-Null; Wait-ServiceState $Name 'Stopped' | Out-Null }
    sc.exe delete $Name | Out-Null
    if ($Sid) { icacls $Bin /remove "*$Sid" | Out-Null }
}

# The product pipe exists (listed without opening it: opening would connect to it).
function Test-HostspdPipe { @([IO.Directory]::GetFiles('\\.\pipe\')) -contains '\\.\pipe\hostspd-detector' }

function Get-HostspdProcesses {
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like '*hostspd*' } | ForEach-Object { $_.Id } | Sort-Object)
}

# Tray icons the shell remembers for hostspd-agent executables, in the console user's hive.
function Get-AgentTrayIcons {
    $user = (Get-CimInstance Win32_ComputerSystem).UserName
    if (-not $user) { return 'no console user' }
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value
    @(Get-ChildItem "Registry::HKEY_USERS\$sid\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue |
        Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like '*\hostspd-agent.exe' }).Count
}

# What the agent's settings (AGT-02, ADR-0022) write in the console user's hive: the Run value,
# the AUMID key and the sender entry Windows adds for it. Values are not printed (paths).
function Get-AgentKeys {
    $user = (Get-CimInstance Win32_ComputerSystem).UserName
    if (-not $user) { return 'no console user' }
    $sid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value
    $h = "Registry::HKEY_USERS\$sid\Software"
    $run = [bool](Get-ItemProperty "$h\Microsoft\Windows\CurrentVersion\Run" -Name 'hostspd-agent' -ErrorAction SilentlyContinue)
    "run=$run aumid=$(Test-Path "$h\Classes\AppUserModelId\hostspd.agent") sender=$(Test-Path "$h\Microsoft\Windows\CurrentVersion\Notifications\Settings\hostspd.agent")"
}

# Everything the battery could change. Compared before and after (restore check).
function Get-LabState {
    [ordered]@{
        hosts     = (Get-FileHash "$env:SystemRoot\System32\drivers\etc\hosts").Hash
        hostsacl  = "$((Get-Acl "$env:SystemRoot\System32\drivers\etc\hosts").Sddl) $((Get-Item -Force "$env:SystemRoot\System32\drivers\etc\hosts").Attributes)"
        writer    = "pf=$(Test-Path (Join-Path $env:ProgramFiles 'hostspd')) pd=$(Test-Path (Join-Path $env:ProgramData 'hostspd'))"
        sessions  = (Get-HostspdSessions) -join ','
        processes = (Get-HostspdProcesses) -join ','
        services  = @(Get-Service -ErrorAction SilentlyContinue | Where-Object { $_.Name -like '*hostspd*' } | ForEach-Object { $_.Name } | Sort-Object) -join ','
        dnscache  = [string](Get-Service Dnscache).Status
        tasks     = @(Get-ScheduledTask -TaskName 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object { $_.TaskName } | Sort-Object) -join ','
        pipe      = [string](Test-HostspdPipe)
        trayicons = Get-AgentTrayIcons
        agentkeys = Get-AgentKeys
    }
}

# ---------------------------------------------------------------------------------------------
# Smoke checks of real binaries. A Windows-facing or GUI feature adds its check here, in the same
# PR (testing/lab/README.md). Applies: does the tested commit contain the feature? Run: returns
# @(verdict, detail). Binaries are in $Bin; the build has already passed.
# ---------------------------------------------------------------------------------------------
$SmokeChecks = @(
    @{
        Name    = 'poc loss probe (DEP-01): session starts, reports, stops'
        Applies = { Test-Path "$Src\poc\hostspd-monitor\src\lossprobe.rs" }
        Run     = {
            $exe = Join-Path $Bin 'poc-hostspd-monitor.exe'
            foreach ($mode in 'raw', 'ferris', 'ferris-lost') {
                $out = (& $exe --loss-probe $mode 2 0 2>&1 | Out-String).Trim()
                if ($LASTEXITCODE -ne 0) { return 'failed', "$mode exit $LASTEXITCODE" }
                try { $j = $out | ConvertFrom-Json } catch { return 'failed', "$mode output is not JSON" }
                if ($j.query_error -ne 0) { return 'failed', "$mode ControlTraceW QUERY error $($j.query_error)" }
                $ss = Get-HostspdSessions
                if ($ss -contains 'hostspd-dep01') { return 'failed', "$mode left its session running" }
                if ("$ss" -match 'logman-failed') { return 'failed', "after $mode, ETW sessions could not be listed ($ss)" }
            }
            return 'passed', '3 modes; QUERY ok; session gone after each'
        }
    }
    @{
        Name    = 'detector service (SVC-01): SCM start as LocalService, ETW session, SCM stop'
        Applies = { Test-Path "$Src\crates\service\src\main.rs" }
        Run     = {
            $svc = 'hostspd-battery-svc'; $ssid = $null
            if (-not $isAdmin) { return 'not executed', 'creating a service needs an elevated admin' }
            $ss = Get-HostspdSessions
            if ($ss -contains 'hostspd-detector') { return 'failed', 'an ETW session hostspd-detector already exists (not ours to stop)' }
            if ("$ss" -match 'logman-failed') { return 'failed', "ETW sessions could not be listed ($ss)" }
            if (Test-HostspdPipe) { return 'failed', 'the pipe hostspd-detector already exists (not ours)' }
            try {
                $ssid = Install-BatteryService $svc
                sc.exe start $svc | Out-Null
                $s = Wait-ServiceState $svc 'Running'
                if ($s.State -ne 'Running') { return 'failed', "state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                # The service starts its session before it reports Running; the wait only absorbs
                # a slow listing. On failure, say what the service and logman showed (LAB-008).
                $found, $took, $ss = Wait-HostspdSession 'hostspd-detector' 15
                if (-not $found) {
                    $s = Get-CimInstance Win32_Service -Filter "Name='$svc'"
                    return 'failed', ("no ETW session after {0:N1} s; service {1}, exit {2}/{3}; sessions [{4}]" -f $took, $s.State, $s.ExitCode, $s.ServiceSpecificExitCode, ($ss -join ','))
                }
                sc.exe stop $svc | Out-Null
                $s = Wait-ServiceState $svc 'Stopped'
                if ($s.State -ne 'Stopped' -or $s.ExitCode -ne 0) { return 'failed', "stop: state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                $ss = Get-HostspdSessions
                if ($ss -contains 'hostspd-detector') { return 'failed', 'stopped, but its ETW session is still running' }
                if ("$ss" -match 'logman-failed') { return 'failed', "stopped, but ETW sessions could not be listed ($ss)" }
                return 'passed', ('Running as LocalService with its session (listed after {0:N1} s); Stopped with exit 0 and no session left' -f $took)
            } finally {
                Remove-BatteryService $svc $ssid
            }
        }
    }
    @{
        Name    = 'agent pipe (SVC-02): owner, no foreign instance, own detection, hosts notice'
        Applies = { Test-Path "$Src\crates\win\src\pipe.rs" }
        Run     = {
            # The service with its pipe; a client started by a task in the interactive user's
            # session (the pipe admits interactive users only) resolves a hosts fixture name and
            # must receive it, then a hosts change. Names stay in the lab-only work folder.
            $svc = 'hostspd-battery-svc'; $ssid = $null; $task = 'hostspd-battery-pipe'
            $name = 'svc02-smoke.hostspd.test'; $addr = '192.0.2.123'
            $hosts = "$env:SystemRoot\System32\drivers\etc\hosts"; $orig = $null
            $dir = Join-Path $WorkDir 'pipe'; $out = Join-Path $dir 'client.txt'
            $client = Join-Path $Bin 'examples\pipe_client.exe'
            if (-not $isAdmin) { return 'not executed', 'creating a service and a task needs an elevated admin' }
            $user = (Get-CimInstance Win32_ComputerSystem).UserName
            if (-not $user) { return 'not executed', 'needs an interactive user logged on at the console' }
            if (-not (Test-Path $client)) { return 'failed', 'examples\pipe_client.exe was not built' }
            $ss = Get-HostspdSessions
            if ($ss -contains 'hostspd-detector' -or "$ss" -match 'logman-failed') { return 'failed', "ETW sessions: [$($ss -join ',')]" }
            if (Test-HostspdPipe) { return 'failed', 'the pipe hostspd-detector already exists (not ours)' }
            try {
                New-Item -ItemType Directory -Force $dir | Out-Null
                Copy-Item $client $dir
                icacls $dir /grant "${user}:(OI)(CI)M" | Out-Null
                $orig = [IO.File]::ReadAllBytes($hosts)
                [IO.File]::WriteAllBytes($hosts, $orig + [Text.Encoding]::ASCII.GetBytes("`r`n$addr $name # hostspd battery`r`n"))
                ipconfig /flushdns | Out-Null
                $ssid = Install-BatteryService $svc
                sc.exe start $svc | Out-Null
                $s = Wait-ServiceState $svc 'Running'
                if ($s.State -ne 'Running') { return 'failed', "service state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                # Nobody else creates an instance: not even this elevated admin (no FILE_CREATE_PIPE_INSTANCE).
                try {
                    $squat = New-Object IO.Pipes.NamedPipeServerStream('hostspd-detector', [IO.Pipes.PipeDirection]::InOut, -1)
                    $squat.Dispose(); return 'failed', 'an elevated admin could create a second pipe instance'
                } catch [UnauthorizedAccessException] { } catch { return 'failed', "second instance: unexpected error $($_.Exception.GetType().Name)" }
                # The client connects, then resolves the fixture 3 times as the same user and session.
                $action = New-ScheduledTaskAction -Execute "$dir\pipe_client.exe" -Argument "40 --resolve $name 3 --out `"$out`""
                $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
                Register-ScheduledTask -TaskName $task -Action $action -Principal $principal -Force | Out-Null
                Start-ScheduledTask -TaskName $task
                $t = Get-Date; $resolved = $false; $restored = $false
                do {
                    Start-Sleep -Milliseconds 500
                    $lines = @(Get-Content $out -ErrorAction SilentlyContinue)
                    $resolved = @($lines | Where-Object { $_ -match "^resolution $([regex]::Escape($name)) \S+ $([regex]::Escape($addr))$" }).Count -gt 0
                    if ($resolved -and -not $restored) {
                        # The hosts change the client must hear about.
                        [IO.File]::WriteAllBytes($hosts, $orig); ipconfig /flushdns | Out-Null; $restored = $true
                    }
                } while (-not ($lines -match '^(hosts-changed|end )') -and ((Get-Date) - $t).TotalSeconds -lt 45)
                $lines = @(Get-Content $out -ErrorAction SilentlyContinue)
                $own = @($lines | Where-Object { $_ -like 'owner *' }) -contains "owner $ssid"
                $hello = $lines.Count -gt 1 -and $lines[1] -match '^hello \d+$'
                $other = @($lines | Where-Object { $_ -match '^resolution ' -and $_ -notmatch "^resolution $([regex]::Escape($name)) " }).Count
                $notice = @($lines -match '^hosts-changed$').Count -gt 0
                $broken = @($lines -match '^end (error|closed)').Count -gt 0
                $problems = @()
                if (-not $own) { $problems += 'pipe owner is not the service SID' }
                if (-not $hello) { $problems += 'no Hello first' }
                if (-not $resolved) { $problems += 'own detection not received' }
                if (-not $notice) { $problems += 'no hosts-changed after the hosts change' }
                if ($broken) { $problems += "client: $(@($lines -match '^end ')[0])" }
                sc.exe stop $svc | Out-Null
                $s = Wait-ServiceState $svc 'Stopped'
                if ($s.State -ne 'Stopped' -or $s.ExitCode -ne 0) { $problems += "stop: state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                if (Test-HostspdPipe) { $problems += 'pipe still listed after the stop' }
                if ($problems.Count -gt 0) { return 'failed', ($problems -join '; ') }
                return 'passed', "owner = service SID; second instance refused; own detection received; hosts-changed received; $other other resolutions; stopped with exit 0, pipe gone"
            } finally {
                Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
                Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
                Get-Process pipe_client -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$dir*" } | Stop-Process -Force
                Remove-BatteryService $svc $ssid
                if ($orig) { [IO.File]::WriteAllBytes($hosts, $orig); ipconfig /flushdns | Out-Null }
                Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
            }
        }
    }
    @{
        Name    = 'agent GUI (AGT-01, AGT-02, AGT-04): card, mute, degraded notice, settings window, editor, menu quit, OD-14 resources'
        Applies = { Test-Path "$Src\crates\agent\src\app.rs" }
        Run     = {
            # The service, a hosts fixture name, and the agent started by a task in the interactive
            # user's session with a limited token. testing/lab/agent-probe.ps1 drives it through UI
            # Automation in that session. Names stay in the lab-only work folder.
            $svc = 'hostspd-battery-svc'; $ssid = $null
            $name = 'agt01-smoke.hostspd.test'; $addr = '192.0.2.124'
            $hosts = "$env:SystemRoot\System32\drivers\etc\hosts"; $orig = $null
            $dir = Join-Path $WorkDir 'agent'
            $tasks = 'hostspd-battery-agent', 'hostspd-battery-probe'
            # AGT-02: the agent's own test settings file, unreadable at the first start.
            $cfg = Join-Path $dir 'cfg\settings.ini'; $bad = "version = 99`r`nlanguage = es`r`n"
            $runKey = $null; $runWas = $null
            if (-not $isAdmin) { return 'not executed', 'creating a service and tasks needs an elevated admin' }
            $user = (Get-CimInstance Win32_ComputerSystem).UserName
            if (-not $user) { return 'not executed', 'needs an interactive user logged on at the console' }
            if (Get-Process hostspd-agent -ErrorAction SilentlyContinue) { return 'failed', 'an agent is already running (not ours)' }
            $ss = Get-HostspdSessions
            if ($ss -contains 'hostspd-detector' -or "$ss" -match 'logman-failed') { return 'failed', "ETW sessions: [$($ss -join ',')]" }
            if (Test-HostspdPipe) { return 'failed', 'the pipe hostspd-detector already exists (not ours)' }
            $usid = (New-Object Security.Principal.NTAccount($user)).Translate([Security.Principal.SecurityIdentifier]).Value
            $hku = "Registry::HKEY_USERS\$usid\Software"
            $aumidKey = "$hku\Classes\AppUserModelId\hostspd.agent"
            if (Test-Path $aumidKey) { return 'failed', 'the AUMID key hostspd.agent already exists (not ours)' }
            $runKey = "$hku\Microsoft\Windows\CurrentVersion\Run"
            # A Run value the user already has is put back afterwards.
            $runWas = (Get-ItemProperty $runKey -Name 'hostspd-agent' -ErrorAction SilentlyContinue).'hostspd-agent'
            function Start-InSession([string]$Task, [string]$Exe, [string]$ArgLine) {
                $a = New-ScheduledTaskAction -Execute $Exe -Argument $ArgLine
                $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
                $s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
                Register-ScheduledTask -TaskName $Task -Action $a -Principal $p -Settings $s -Force | Out-Null
                Start-ScheduledTask -TaskName $Task
            }
            # Runs the probe in the session; returns its lines as a hashtable (first word -> rest).
            function Invoke-Probe([string]$Mode, [string]$Arg, [string]$Act = '') {
                $out = Join-Path $dir "probe-$Mode.txt"; Remove-Item $out -ErrorAction SilentlyContinue
                Start-InSession 'hostspd-battery-probe' 'powershell.exe' "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$dir\agent-probe.ps1`" -Mode $Mode -Arg `"$Arg`" -Act `"$Act`" -Out `"$out`""
                $t = Get-Date
                while (-not (Test-Path $out) -and ((Get-Date) - $t).TotalSeconds -lt 40) { Start-Sleep -Milliseconds 300 }
                Start-Sleep -Milliseconds 200
                $r = @{}
                foreach ($l in @(Get-Content $out -ErrorAction SilentlyContinue)) { $k, $v = "$l" -split ' ', 2; $r[$k] = "$v" }
                Unregister-ScheduledTask -TaskName 'hostspd-battery-probe' -Confirm:$false -ErrorAction SilentlyContinue
                return $r
            }
            try {
                New-Item -ItemType Directory -Force $dir | Out-Null
                Copy-Item (Join-Path $Bin 'hostspd-agent.exe'), "$Src\testing\lab\agent-probe.ps1" $dir
                icacls $dir /grant "${user}:(OI)(CI)M" | Out-Null
                New-Item -ItemType Directory -Force (Split-Path $cfg) | Out-Null
                [IO.File]::WriteAllText($cfg, $bad)
                $orig = [IO.File]::ReadAllBytes($hosts)
                [IO.File]::WriteAllBytes($hosts, $orig + [Text.Encoding]::ASCII.GetBytes("`r`n$addr $name # hostspd battery`r`n"))
                ipconfig /flushdns | Out-Null
                $ssid = Install-BatteryService $svc
                sc.exe start $svc | Out-Null
                $s = Wait-ServiceState $svc 'Running'
                if ($s.State -ne 'Running') { return 'failed', "service state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                $agentArgs = "--service $svc --lang en --settings `"$cfg`""
                Start-InSession 'hostspd-battery-agent' "$dir\hostspd-agent.exe" $agentArgs
                Start-Sleep -Seconds 3
                $agent = Get-Process hostspd-agent -ErrorAction SilentlyContinue | Select-Object -First 1
                if (-not $agent) { return 'failed', 'the agent did not start' }
                $problems = @(); $passed = @()

                # AGT-02: an unreadable settings file gives defaults and a notice; the file is kept.
                $t = Get-Date
                do { Start-Sleep -Seconds 1; $r = Invoke-Probe 'windows' '' } while ($r['titles'] -notlike '*Your settings could not be read*' -and ((Get-Date) - $t).TotalSeconds -lt 10)
                if ($r['titles'] -notlike '*Your settings could not be read*') { $problems += "no unreadable-settings notice (titles [$($r['titles'])])" }
                else { $null = Invoke-Probe 'invoke' 'OK' }
                if ([IO.File]::ReadAllText($cfg) -ne $bad) { $problems += 'the unreadable settings file was changed at start' }
                else { $passed += 'unreadable settings: notice, defaults, file kept' }
                # The console user's explorer, not the first one: other users may have sessions too.
                $console = @(Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -eq $user } | ForEach-Object { $_.SessionId })
                if ($console -notcontains $agent.SessionId) { $problems += 'agent not in the console session' }

                # A confirmed card: named controls, own process name (F-03), foreground kept.
                $r = Invoke-Probe 'alert' $name
                if ($r['card'] -notlike "*Confirmed*$name*") { $problems += "no Confirmed card (card [$($r['card'])], titles [$($r['titles'])], error [$($r['error'])])" }
                else {
                    if ($r['unnamed'] -ne '0') { $problems += "$($r['unnamed']) unnamed focusable controls" }
                    if ($r['process'] -ne 'True') { $problems += 'own-session process name not shown' }
                    if ($r['foreground'] -ne 'False') { $problems += 'the card took the foreground' }
                    $passed += 'Confirmed card with named controls and process name, foreground kept'
                }
                $r = Invoke-Probe 'windows' ''
                if ($r['taskbar'] -ne '0') { $problems += 'the agent has a taskbar button' }

                # Mute for this session: the card goes, and the name stays quiet.
                $r = Invoke-Probe 'invoke' 'Mute for this session'
                if ($r['invoked'] -ne 'True' -or $r['titles']) { $problems += "mute: invoked $($r['invoked']), titles [$($r['titles'])]" }
                $r = Invoke-Probe 'quiet' $name
                if ($r['titles']) { $problems += "muted name still shown [$($r['titles'])]" } else { $passed += 'session mute holds' }

                # OD-14: idle resources (128 MB, 3 % CPU), sampled for 30 s with nothing shown.
                $cores = [Environment]::ProcessorCount
                $agent.Refresh(); $c0 = $agent.TotalProcessorTime.TotalSeconds; $t0 = Get-Date
                Start-Sleep -Seconds 30
                $agent.Refresh(); $cpu = 100 * ($agent.TotalProcessorTime.TotalSeconds - $c0) / (((Get-Date) - $t0).TotalSeconds * $cores)
                $mb = [math]::Round($agent.PeakWorkingSet64 / 1MB, 1)
                if ($mb -gt 128) { $problems += "peak working set $mb MB > 128" }
                if ($cpu -gt 3) { $problems += ('idle CPU {0:N2} % > 3' -f $cpu) }
                $passed += ('peak working set {0} MB, idle CPU {1:N2} % of {2} cores' -f $mb, $cpu, $cores)

                # Service gone: a degraded notice, never silence; it clears when the service is back.
                # The notice comes after a 10 s grace; the agent retries every 10 s at most.
                sc.exe stop $svc | Out-Null; Wait-ServiceState $svc 'Stopped' | Out-Null
                $t = Get-Date
                do { Start-Sleep -Seconds 2; $r = Invoke-Probe 'windows' '' } while ($r['titles'] -notlike '*Not monitoring*' -and ((Get-Date) - $t).TotalSeconds -lt 25)
                $down = ((Get-Date) - $t).TotalSeconds
                if ($r['titles'] -notlike '*Not monitoring*') { $problems += "no degraded notice within 25 s of the service stop (titles [$($r['titles'])])" }
                sc.exe start $svc | Out-Null; Wait-ServiceState $svc 'Running' | Out-Null
                $t = Get-Date
                do { Start-Sleep -Seconds 2; $r = Invoke-Probe 'windows' '' } while ($r['titles'] -like '*Not monitoring*' -and ((Get-Date) - $t).TotalSeconds -lt 25)
                $up = ((Get-Date) - $t).TotalSeconds
                if ($r['titles'] -like '*Not monitoring*') { $problems += 'degraded notice still shown 25 s after the service came back' }
                else { $passed += ('degraded notice {0:N0} s after the stop, cleared {1:N0} s after the start' -f $down, $up) }
                # A restarted service resets the mutes (F-21): the name shows again.
                $r = Invoke-Probe 'alert' $name
                if ($r['card'] -notlike "*$name*") { $problems += 'mute survived a service restart' }
                else { $null = Invoke-Probe 'invoke' 'Dismiss'; $passed += 'mutes reset by a service restart' }

                # AGT-02: Settings... from the menu opens the window: named controls, the banner,
                # the Do Not Disturb note, keyboard; switch to native toasts, sound, start at sign-in.
                $exe = "$dir\hostspd-agent.exe"
                $acts = 'Play a sound with each alert|Windows notification|Start HostsPolice when I sign in'
                $r = Invoke-Probe 'settings' $exe $acts
                if ($r['window'] -notlike '*Settings') { $problems += "settings window did not open from the menu (titles [$($r['titles'])])" }
                else {
                    if ($r['unnamed'] -ne '0') { $problems += "settings: $($r['unnamed']) controls without a name" }
                    if ($r['banner'] -ne 'True') { $problems += 'settings: no unreadable-settings banner' }
                    if ($r['dnd'] -ne 'True') { $problems += 'settings: no Do Not Disturb note (T-03)' }
                    if ($r['before'] -ne 'HostsPolice popup=True;Windows notification=False;Play a sound with each alert=Off;Tell me when a new version is out=On;Start HostsPolice when I sign in=Off') { $problems += "settings: defaults not shown [$($r['before'])]" }
                    if ($r['after'] -ne 'HostsPolice popup=False;Windows notification=True;Play a sound with each alert=On;Tell me when a new version is out=On;Start HostsPolice when I sign in=On') { $problems += "settings: changes not applied [$($r['after'])]" }
                    if ($r['tabs'] -notlike 'Show HostsPolice in > HostsPolice popup > Windows notification > Play a sound with each alert > Tell me when a new version is out > Start HostsPolice when I sign in > Close*') { $problems += "settings: Tab order [$($r['tabs'])]" }
                    $passed += 'settings window from the menu: named controls, banner, DND note, Tab order, changes applied'
                }
                $kept = Join-Path (Split-Path $cfg) 'settings.unreadable.ini'
                # ADR-0028: the update switch, and the time of the last check (0, or set if the agent's
                # first check, 5 minutes after its start, has run).
                $want = "^# hostspd settings: preferences only`nversion = 1`nlanguage = auto`nalerts = native`nsound = on`nupdate_check = on`nupdate_checked = [0-9]{1,20}`n$"
                if (-not (Test-Path $cfg) -or [IO.File]::ReadAllText($cfg) -cnotmatch $want) { $problems += 'settings file content is not the expected preferences (or --lang was saved)' }
                elseif (-not (Test-Path $kept) -or [IO.File]::ReadAllText($kept) -ne $bad) { $problems += 'the unreadable file was not kept aside' }
                else { $passed += 'saved preferences only; unreadable file kept aside' }
                if ((Get-ItemProperty $runKey -Name 'hostspd-agent' -ErrorAction SilentlyContinue).'hostspd-agent' -ne "`"$exe`"") { $problems += 'start at sign-in: Run value not written' }
                if ((Get-ItemProperty $aumidKey -ErrorAction SilentlyContinue).DisplayName -ne 'HostsPolice') { $problems += 'native mode: AUMID key not written' }

                # OD-14 with the settings window open.
                $agent.Refresh(); $c0 = $agent.TotalProcessorTime.TotalSeconds; $t0 = Get-Date
                Start-Sleep -Seconds 30
                $agent.Refresh(); $cpu = 100 * ($agent.TotalProcessorTime.TotalSeconds - $c0) / (((Get-Date) - $t0).TotalSeconds * $cores)
                $mb = [math]::Round($agent.PeakWorkingSet64 / 1MB, 1)
                if ($mb -gt 128) { $problems += "settings open: peak working set $mb MB > 128" }
                if ($cpu -gt 3) { $problems += ('settings open: CPU {0:N2} % > 3' -f $cpu) }
                $passed += ('settings open: peak working set {0} MB, CPU {1:N2} %' -f $mb, $cpu)
                $null = Invoke-Probe 'close' 'Settings'

                # AGT-04: Edit hosts file... from the menu opens the editor, reading hosts as the
                # user: named controls, the fixture's row, a toggle counted then discarded; a change
                # by another program reloads it (HostsChanged); OD-14 with it open. No save here: a
                # save needs the UAC prompt answered (experiments/AGT-04).
                $r = Invoke-Probe 'editor' $exe $name
                if ($r['window'] -notlike '*Hosts file') { $problems += "editor did not open from the menu (titles [$($r['titles'])])" }
                else {
                    if ($r['unnamed'] -ne '0') { $problems += "editor: $($r['unnamed']) controls without a name" }
                    if ($r['row'] -ne 'True') { $problems += 'editor: no row for the fixture' }
                    if ($r['footer'] -ne 'No changes' -or $r['toggled'] -ne '1 unsaved change' -or $r['discarded'] -ne 'No changes') { $problems += "editor: footer [$($r['footer'])] toggled [$($r['toggled'])] discarded [$($r['discarded'])]" }
                    $name2 = 'agt04-smoke.hostspd.test'
                    [IO.File]::AppendAllText($hosts, "192.0.2.126 $name2`r`n")
                    $t = Get-Date
                    do { Start-Sleep -Seconds 1; $r = Invoke-Probe 'rows' $name2 } while ($r['rows'] -ne '1' -and ((Get-Date) - $t).TotalSeconds -lt 15)
                    if ($r['rows'] -ne '1') { $problems += "editor: no reload after a change by another program (rows [$($r['rows'])])" }
                    else { $passed += 'editor from the menu: named controls, fixture row, toggle counted and discarded, reload on HostsChanged' }
                    $agent.Refresh(); $c0 = $agent.TotalProcessorTime.TotalSeconds; $t0 = Get-Date
                    Start-Sleep -Seconds 30
                    $agent.Refresh(); $cpu = 100 * ($agent.TotalProcessorTime.TotalSeconds - $c0) / (((Get-Date) - $t0).TotalSeconds * $cores)
                    $mb = [math]::Round($agent.PeakWorkingSet64 / 1MB, 1)
                    if ($mb -gt 128) { $problems += "editor open: peak working set $mb MB > 128" }
                    if ($cpu -gt 3) { $problems += ('editor open: CPU {0:N2} % > 3' -f $cpu) }
                    $passed += ('editor open: peak working set {0} MB, CPU {1:N2} %' -f $mb, $cpu)
                    $r = Invoke-Probe 'close' 'Hosts file'
                    if ($r['titles'] -like '*Hosts file*') { $problems += 'editor: did not close without changes' }
                }

                # Native mode: a detection is a Windows toast, classification first, no card.
                $r = Invoke-Probe 'toasts' $name
                if ([int]$r['matching'] -lt 1 -or $r['first'] -notlike 'Confirmed*') { $problems += "native: no Confirmed toast (toasts $($r['toasts']), matching $($r['matching']), first [$($r['first'])])" }
                elseif ($r['titles'] -like "*$name*") { $problems += 'native: a card was shown as well' }
                else { $passed += 'native toast, Confirmed first, no card' }

                # A second start opens the menu of the running one; Quit ends it.
                $r = Invoke-Probe 'quit' "$dir\hostspd-agent.exe"
                $t = Get-Date
                while ((Get-Process hostspd-agent -ErrorAction SilentlyContinue) -and ((Get-Date) - $t).TotalSeconds -lt 5) { Start-Sleep -Milliseconds 200 }
                if (Get-Process hostspd-agent -ErrorAction SilentlyContinue) { $problems += "Quit from the menu did not end the agent (invoked $($r['invoked']), titles [$($r['titles'])])" }
                else { $passed += 'second start opened the menu, Quit ended the agent' }

                # AGT-02: the settings persist across a restart; the toasts went with the agent.
                $r = Invoke-Probe 'toasts' ''
                if ($r['toasts'] -ne '0') { $problems += "native toasts left after Quit: $($r['toasts'])" }
                Start-InSession 'hostspd-battery-agent' $exe $agentArgs
                Start-Sleep -Seconds 3
                $r = Invoke-Probe 'settings' $exe $acts.Replace('Windows notification', 'HostsPolice popup')
                if ($r['before'] -ne 'HostsPolice popup=False;Windows notification=True;Play a sound with each alert=On;Tell me when a new version is out=On;Start HostsPolice when I sign in=On' -or $r['banner'] -ne 'False') { $problems += "settings not kept across a restart [$($r['before'])], banner $($r['banner'])" }
                else { $passed += 'settings kept across a restart' }
                if ($r['after'] -ne 'HostsPolice popup=True;Windows notification=False;Play a sound with each alert=Off;Tell me when a new version is out=On;Start HostsPolice when I sign in=Off') { $problems += "settings: switching back failed [$($r['after'])]" }
                if (Get-ItemProperty $runKey -Name 'hostspd-agent' -ErrorAction SilentlyContinue) { $problems += 'start at sign-in off: Run value still there' }
                if (Test-Path $aumidKey) { $problems += 'popup mode: AUMID key still there' }
                $r = Invoke-Probe 'quit' $exe
                $t = Get-Date
                while ((Get-Process hostspd-agent -ErrorAction SilentlyContinue) -and ((Get-Date) - $t).TotalSeconds -lt 5) { Start-Sleep -Milliseconds 200 }
                if (Get-Process hostspd-agent -ErrorAction SilentlyContinue) { $problems += 'the restarted agent did not quit' }

                if ($problems.Count -gt 0) { return 'failed', ($problems -join '; ') }
                return 'passed', ($passed -join '; ')
            } finally {
                foreach ($t in $tasks) {
                    Stop-ScheduledTask -TaskName $t -ErrorAction SilentlyContinue
                    Unregister-ScheduledTask -TaskName $t -Confirm:$false -ErrorAction SilentlyContinue
                }
                Get-Process hostspd-agent -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$dir*" } | Stop-Process -Force
                Remove-BatteryService $svc $ssid
                if ($orig) { [IO.File]::WriteAllBytes($hosts, $orig); ipconfig /flushdns | Out-Null }
                # AGT-02: the Run value as it was, no AUMID key, no sender entry Windows added for it.
                if ($runKey) {
                    if ($runWas) { Set-ItemProperty $runKey -Name 'hostspd-agent' -Value $runWas }
                    else { Remove-ItemProperty $runKey -Name 'hostspd-agent' -ErrorAction SilentlyContinue }
                    Remove-Item $aumidKey -Recurse -ErrorAction SilentlyContinue
                    Remove-Item "$hku\Microsoft\Windows\CurrentVersion\Notifications\Settings\hostspd.agent" -Recurse -ErrorAction SilentlyContinue
                }
                # The shell remembers every tray icon by executable path: forget this one.
                Get-ChildItem "Registry::HKEY_USERS\$usid\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue |
                    Where-Object { "$((Get-ItemProperty $_.PSPath).ExecutablePath)" -like "$dir*" } | Remove-Item -Recurse -Force
                Start-Sleep -Milliseconds 500
                Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
            }
        }
    }
    @{
        Name    = 'hosts writer (WRT-01): checks, refusals, save, restore, flush, watch window, retention'
        Applies = { Test-Path "$Src\crates\writer\src\main.rs" }
        Run     = {
            # Plays the agent with examples\writer-drive.exe against the real writer installed
            # where ADR-0023 rule 1 puts it. Elevated over SSH, runas does not prompt. Every case
            # checks the result code, hosts' bytes and descriptor, and the backups; hosts is put
            # back byte-exact at the end (its descriptor is never touched by this check).
            if (-not $isAdmin) { return 'not executed', 'installing the writer and writing hosts need an elevated admin' }
            $drive = Join-Path $Bin 'examples\writer-drive.exe'
            if (-not (Test-Path $drive)) { return 'failed', 'examples\writer-drive.exe was not built' }
            $hosts = "$env:SystemRoot\System32\drivers\etc\hosts"; $etc = Split-Path $hosts
            $pf = Join-Path $env:ProgramFiles 'hostspd'; $pd = Join-Path $env:ProgramData 'hostspd'; $bk = Join-Path $pd 'backups'
            $link = Join-Path $etc 'hosts.hostspd-battery-link'
            $dir = Join-Path $WorkDir 'writer'
            if (Test-Path $pf) { return 'failed', "$pf already exists (not ours)" }
            if (Test-Path $pd) { return 'failed', "$pd already exists (not ours)" }
            $orig = [IO.File]::ReadAllBytes($hosts); $sddl = (Get-Acl $hosts).Sddl; $attrs = [string](Get-Item $hosts -Force).Attributes
            $name = 'wrt01-battery.hostspd.test'
            Unregister-Event -SourceIdentifier 'hostspd-wrt01-ipconfig' -ErrorAction SilentlyContinue
            # Nested functions read $st by dynamic scope and change only its contents.
            $st = @{ problems = New-Object Collections.ArrayList; passed = New-Object Collections.ArrayList; cur = $orig }
            function Drive([string[]]$a) { (& $drive @a 2>&1 | Out-String).Trim() }
            function Code([string]$out) { if ($out -match 'result=(\w+)') { $Matches[1] } elseif ($out -match 'failure=(\S+)') { "failure:$($Matches[1])" } else { 'none' } }
            function Same { ([Convert]::ToBase64String([IO.File]::ReadAllBytes($hosts)) -eq $args[0]) }
            function Backups { @(Get-ChildItem $bk -Filter 'hosts-*.bak' -ErrorAction SilentlyContinue) }
            # Flushes: ipconfig.exe starts seen by WMI (the battery itself runs none until cleanup).
            # The DNS cache cannot show it: the resolver re-reads hosts on every change anyway.
            function Flushes { @(Get-Event -SourceIdentifier 'hostspd-wrt01-ipconfig' -ErrorAction SilentlyContinue).Count }
            # The result code, hosts equal to $st.cur, and the descriptor as it was.
            function Expect([string]$case, [string]$want, [string]$out) {
                $got = Code $out
                if ($got -ne $want) { [void]$st.problems.Add("$case`: $got, expected $want"); return }
                if (-not (Same ([Convert]::ToBase64String($st.cur)))) { [void]$st.problems.Add("$case`: hosts bytes not as expected"); return }
                if ((Get-Acl $hosts).Sddl -ne $sddl) { [void]$st.problems.Add("$case`: descriptor changed"); return }
                [void]$st.passed.Add("$case=$got")
            }
            try {
                New-Item -ItemType Directory -Force $dir, $pf | Out-Null
                Copy-Item (Join-Path $Bin 'hostspd-writer.exe') $pf
                Register-CimIndicationEvent -Query "SELECT * FROM Win32_ProcessStartTrace WHERE ProcessName='ipconfig.exe'" -SourceIdentifier 'hostspd-wrt01-ipconfig'
                # Agent side: a second instance of its pipe name fails; an unprotected writer is not started.
                $o = Drive @('pipe-taken'); if ($o -ne 'second_instance_refused=true') { [void]$st.problems.Add("pipe-taken: $o") } else { [void]$st.passed.Add('pipe-taken refused') }
                Copy-Item (Join-Path $Bin 'hostspd-writer.exe') $dir
                $o = Drive @('--writer', "$dir\hostspd-writer.exe", 'list')
                if ($o -notmatch 'failure=NotProtected') { [void]$st.problems.Add("unprotected writer: $(Code $o)") } else { [void]$st.passed.Add('unprotected writer not started') }

                # Save (adds a fixture entry): Saved, exact bytes, same descriptor, backup of the old bytes.
                $new = [byte[]]($orig + [Text.Encoding]::ASCII.GetBytes("`r`n192.0.2.231 $name # hostspd battery`r`n"))
                [IO.File]::WriteAllBytes("$dir\new.hosts", $new)
                $st.cur = $new
                $o = Drive @('save', "$dir\new.hosts"); Expect 'save' 'Saved' $o
                $b = Backups
                if ($b.Count -ne 1 -or (Get-FileHash $b[0].FullName).Hash -ne (Get-FileHash -InputStream ([IO.MemoryStream]::new($orig))).Hash) { [void]$st.problems.Add("save: backup of the previous bytes missing ($($b.Count))") }
                if ((Get-Acl $pd).Sddl -notmatch '^O:BA.*D:P\(A;OICI;FA;;;SY\)\(A;OICI;FA;;;BA\)$') { [void]$st.problems.Add('backup folder not created protected') }
                Start-Sleep -Seconds 1
                $n = Flushes; if ($n -ne 1) { [void]$st.problems.Add("save: $n flushes, expected 1") }

                # Refusals: hosts, its descriptor, the backups and the DNS cache stay as they are.
                $o = Drive @('save', "$dir\new.hosts", '--wrong-hash'); Expect 'wrong hash' 'Conflict' $o
                foreach ($m in 'bad-version', 'wrong-kind', 'oversize') { $o = Drive @($m); Expect $m 'Rejected' $o }
                $o = Drive @('restore', '12345'); Expect 'unknown backup' 'Rejected' $o
                Set-ItemProperty $hosts -Name IsReadOnly -Value $true
                $o = Drive @('save', "$dir\new.hosts"); Set-ItemProperty $hosts -Name IsReadOnly -Value $false; Expect 'read-only' 'ReadOnly' $o
                cmd /c mklink /H "$link" "$hosts" | Out-Null
                $o = Drive @('save', "$dir\new.hosts"); Remove-Item -Force $link; Expect 'extra hard link' 'Unsafe' $o
                if ((Backups).Count -ne 1) { [void]$st.problems.Add("refusals wrote backups ($((Backups).Count))") }
                if ((Flushes) -ne 1) { [void]$st.problems.Add("refused operations flushed ($((Flushes) - 1))") } else { [void]$st.passed.Add('no flush on refusals') }

                # Watch window: a change 2 s after the write is reported (T12).
                $two = [byte[]]($new + [Text.Encoding]::ASCII.GetBytes("# two`r`n")); [IO.File]::WriteAllBytes("$dir\two.hosts", $two)
                $job = Start-Job -ScriptBlock { param($d, $f) (& $d 'save' $f 2>&1 | Out-String).Trim() } -ArgumentList $drive, "$dir\two.hosts"
                $t = Get-Date; while (-not (Same ([Convert]::ToBase64String($two))) -and ((Get-Date) - $t).TotalSeconds -lt 20) { Start-Sleep -Milliseconds 100 }
                Start-Sleep -Seconds 2
                $st.cur = [byte[]]($two + [Text.Encoding]::ASCII.GetBytes("# changed by the battery`r`n")); [IO.File]::WriteAllBytes($hosts, $st.cur)
                $o = Receive-Job $job -Wait -AutoRemoveJob; Expect 'change in watch window' 'ChangedAfterSave' $o
                Start-Sleep -Seconds 1
                if ((Flushes) -ne 2) { [void]$st.problems.Add("verified save: $((Flushes) - 1) flushes, expected 1") } else { [void]$st.passed.Add('one flush per verified save') }

                # Retention: 25 older backups placed by hand, one save keeps the newest 20.
                1..25 | ForEach-Object { [IO.File]::WriteAllBytes((Join-Path $bk ('hosts-{0:D13}.bak' -f $_)), [byte[]](35)) }
                [IO.File]::WriteAllBytes("$dir\same.hosts", $st.cur)
                $o = Drive @('save', "$dir\same.hosts"); Expect 'retention save' 'Saved' $o
                $left = Backups
                if ($left.Count -ne 20 -or @($left | Where-Object { $_.Name -le 'hosts-0000000000008.bak' }).Count -ne 0) { [void]$st.problems.Add("retention: $($left.Count) kept") } else { [void]$st.passed.Add('retention 20') }

                # Restore the first backup (the original bytes): the list, then Restore, one elevation.
                $ids = @((Drive @('list')) -split "`r?`n" | Where-Object { $_ -match '^backup id=(\d+)' } | ForEach-Object { [uint64]($_ -replace '^backup id=(\d+).*', '$1') })
                $first = @($ids | Where-Object { $_ -gt 1000000000000 } | Sort-Object)[0]
                $o = Drive @('restore', "$first"); $st.cur = $orig; Expect 'restore' 'Saved' $o

                # A backup folder a non-administrator owns, and one that is a junction: refused, untouched.
                Remove-Item -Recurse -Force $pd
                New-Item -ItemType Directory $pd | Out-Null
                icacls $pd /setowner '*S-1-5-32-545' | Out-Null; icacls $pd /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
                $o = Drive @('save', "$dir\new.hosts"); Expect 'user-owned ProgramData\hostspd' 'Unsafe' $o
                if ((Get-Acl $pd).Owner -notmatch 'Users|Usuarios' -or (Test-Path $bk)) { [void]$st.problems.Add('the refused folder was changed') }
                Remove-Item -Recurse -Force $pd
                New-Item -ItemType Directory "$dir\elsewhere" | Out-Null; cmd /c mklink /J "$pd" "$dir\elsewhere" | Out-Null
                $o = Drive @('save', "$dir\new.hosts"); Expect 'junction ProgramData\hostspd' 'Unsafe' $o
                if (@(Get-ChildItem "$dir\elsewhere").Count -ne 0) { [void]$st.problems.Add('something was written through the junction') }

                if ($st.problems.Count -gt 0) { return 'failed', ($st.problems -join '; ') }
                return 'passed', ($st.passed -join ', ')
            } finally {
                Unregister-Event -SourceIdentifier 'hostspd-wrt01-ipconfig' -ErrorAction SilentlyContinue
                Get-Event -SourceIdentifier 'hostspd-wrt01-ipconfig' -ErrorAction SilentlyContinue | Remove-Event
                if (Test-Path $link) { Remove-Item -Force $link }
                Set-ItemProperty $hosts -Name IsReadOnly -Value $false -ErrorAction SilentlyContinue
                if (-not (Same ([Convert]::ToBase64String($orig)))) { [IO.File]::WriteAllBytes($hosts, $orig) }
                ipconfig /flushdns | Out-Null
                Get-ChildItem $etc -Filter 'hosts.hostspd-*' -Force -ErrorAction SilentlyContinue | Remove-Item -Force
                if ((Get-Item $pd -Force -ErrorAction SilentlyContinue).Attributes -match 'ReparsePoint') { cmd /c rmdir "$pd" }
                Remove-Item -Recurse -Force $pd, $pf -ErrorAction SilentlyContinue
            }
        }
    }
)

# --- Preconditions --------------------------------------------------------------------------
$os = Get-CimInstance Win32_OperatingSystem
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$build = [int]$os.BuildNumber
$windows = "$($os.Caption) $($cv.DisplayVersion) $build.$($cv.UBR) $($os.OSArchitecture)"
$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
$isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$perfLog = @([Security.Principal.WindowsIdentity]::GetCurrent().Groups | ForEach-Object { $_.Value }) -contains 'S-1-5-32-559'
$EtwAllowed = $isAdmin -or $perfLog

$problems = @()
if ($os.ProductType -ne 1) { $problems += 'not a Windows desktop (ADR-0017 rule 9)' }
if ($SupportedBuilds -notcontains $build) { $problems += "build $build not supported (ADR-0014)" }
foreach ($tool in 'git', 'cargo', 'rustup') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { $problems += "$tool missing" }
}
if ((Test-Path $WorkDir) -and @(Get-ChildItem -Force $WorkDir).Count -gt 0) { $problems += 'WorkDir is not empty' }
# Rule 12: no secrets in the build or test environment.
$scrubbed = @(Get-ChildItem Env: | Where-Object { $_.Name -match '(?i)token|secret|passw|credential|api_?key|^GH_|^GITHUB_' } | ForEach-Object { $_.Name })
foreach ($n in $scrubbed) { Remove-Item "Env:$n" }

$before = Get-LabState
$startedSessions = Get-HostspdSessions
$startedProcesses = Get-HostspdProcesses
if ($problems.Count -gt 0) {
    Add-Result 'failed' 'preconditions' ($problems -join '; ')
} else {
    $who = if ($isAdmin) { 'elevated admin' } elseif ($perfLog) { 'Performance Log Users' } else { 'standard user' }
    Add-Result 'passed' 'preconditions' "desktop build $build, $who, $($scrubbed.Count) secret-like env vars removed"
}

try {
    if ($problems.Count -eq 0) {
        New-Item -ItemType Directory -Force $Src, $Logs | Out-Null
        # --- Checkout: the exact commit, verified --------------------------------------------
        git -C $Src init -q 2>&1 | Out-Null
        git -C $Src fetch -q $Source $Commit 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { git -C $Src fetch -q $Source '+refs/*:refs/battery-src/*' 2>&1 | Out-Null }
        git -C $Src -c advice.detachedHead=false checkout -q --detach $Commit 2>&1 | Out-Null
        $head = (git -C $Src rev-parse HEAD 2>$null)
        if ($head -ne $Commit) {
            Add-Result 'failed' 'checkout' 'commit not found in the source, or HEAD differs from it'
        } else {
            Add-Result 'passed' 'checkout' $Commit
            $env:CARGO_TARGET_DIR = Join-Path $WorkDir 'target'
            $env:CARGO_TERM_COLOR = 'never'
            $Bin = Join-Path $env:CARGO_TARGET_DIR 'release'
            Push-Location $Src # rust-toolchain.toml of the tested commit applies
            $toolchain = ((& rustc -V 2>$null) -join '') + ' / ' + (((& rustup show active-toolchain 2>$null) -join '') -split ' ')[0]
            Pop-Location

            # --- Build and tests (release: one build serves the tests and the smoke checks) ---
            $rc = Invoke-Logged 'build' 'cargo' 'build --workspace --release --locked'
            if ($rc -ne 0) {
                Add-Result 'failed' 'build (cargo build --workspace --release --locked)' "exit $rc, logs\build.log.err"
            } else {
                Add-Result 'passed' 'build (cargo build --workspace --release --locked)' $toolchain

                $rc = Invoke-Logged 'test' 'cargo' 'test --workspace --release --locked'
                $c = Get-TestCounts 'test'
                $v = if ($rc -eq 0 -and $c.failed -eq 0 -and $c.passed -gt 0) { 'passed' } else { 'failed' }
                Add-Result $v 'tests (cargo test --workspace)' "exit $rc, $($c.passed) passed, $($c.failed) failed, $($c.ignored) ignored"

                $rc = Invoke-Logged 'test-lab' 'cargo' 'test --workspace --release --locked -- --ignored'
                $c = Get-TestCounts 'test-lab'
                if ($rc -ne 0 -or $c.failed -gt 0) {
                    Add-Result 'failed' 'needs:windows-lab tests (-- --ignored)' "exit $rc, $($c.passed) passed, $($c.failed) failed"
                } elseif ($c.passed -eq 0) {
                    Add-Result 'skipped' 'needs:windows-lab tests (-- --ignored)' 'the commit has none'
                } else {
                    Add-Result 'passed' 'needs:windows-lab tests (-- --ignored)' "$($c.passed) passed"
                }

                # --- Smoke checks ---------------------------------------------------------------
                foreach ($check in $SmokeChecks) {
                    if (-not (& $check.Applies)) {
                        Add-Result 'skipped' $check.Name 'not in this commit'
                    } elseif (-not $EtwAllowed) {
                        Add-Result 'not executed' $check.Name 'needs an elevated admin or Performance Log Users'
                    } else {
                        $r = & $check.Run
                        Add-Result $r[0] $check.Name $r[1]
                    }
                }
            }
        }
    }
} finally {
    # --- Restore: stop what the battery started, then compare with the state before ----------
    foreach ($s in (Get-HostspdSessions)) {
        if ($s -like 'hostspd*' -and $startedSessions -notcontains $s) { logman stop $s -ets 2>&1 | Out-Null }
    }
    foreach ($p in (Get-HostspdProcesses)) {
        if ($startedProcesses -notcontains $p) { Stop-Process -Id $p -Force -ErrorAction SilentlyContinue }
    }
    # Values stay in logs\restore.log: the summary is pasted into public PRs.
    $after = Get-LabState
    $changed = @($before.Keys | Where-Object { $before[$_] -ne $after[$_] })
    New-Item -ItemType Directory -Force $Logs | Out-Null
    "before $($before | ConvertTo-Json -Compress)", "after  $($after | ConvertTo-Json -Compress)" | Set-Content (Join-Path $Logs 'restore.log')
    $unlisted = @($before.sessions, $after.sessions | Where-Object { "$_" -match 'logman-failed' })
    if ($unlisted.Count -gt 0) {
        Add-Result 'failed' 'restore (state after == state before)' 'ETW sessions could not be listed (logman failed); state not verified'
    } elseif ($changed.Count -eq 0) {
        Add-Result 'passed' 'restore (state after == state before)' "unchanged: $($before.Keys -join ', ')"
    } else {
        Add-Result 'failed' 'restore (state after == state before)' "changed: $($changed -join ', ') (logs\restore.log)"
    }
}

# --- Summary ---------------------------------------------------------------------------------
$fail = @($Results | Where-Object { $_.Verdict -eq 'failed' -or $_.Verdict -eq 'not executed' }).Count
$verdict = if ($fail -eq 0) { 'PASS' } else { 'FAIL' }
$lines = @(
    'hostspd lab battery (ADR-0017 rule 10)',
    "battery   sha256 $((Get-FileHash $PSCommandPath).Hash.ToLower())",
    "commit    $Commit",
    "windows   $windows",
    "operator  $Operator",
    "date      $((Get-Date).ToString('yyyy-MM-ddTHH:mm:ssK'))",
    ''
)
$lines += $Results | ForEach-Object { '{0,-13}{1} -- {2}' -f $_.Verdict, $_.Check, $_.Detail }
$counts = ($Results | Group-Object Verdict | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', '
$lines += '', "RESULT: $verdict ($counts)"
New-Item -ItemType Directory -Force $WorkDir | Out-Null
$lines | Set-Content -Encoding ASCII (Join-Path $WorkDir 'summary.txt')
$lines | Write-Output
# The sources and build tree are not kept; the summary and logs are.
Remove-Item -Recurse -Force $Src, (Join-Path $WorkDir 'target') -ErrorAction SilentlyContinue
if ($verdict -eq 'PASS') { exit 0 } else { exit 1 }
