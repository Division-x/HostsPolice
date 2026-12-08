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
function Invoke-Logged([string]$Name, [string]$Exe, [string]$ArgLine) {
    $log = Join-Path $Logs "$Name.log"
    $p = Start-Process -FilePath $Exe -ArgumentList $ArgLine -WorkingDirectory $Src -NoNewWindow `
        -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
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

function Get-HostspdProcesses {
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like '*hostspd*' } | ForEach-Object { $_.Id } | Sort-Object)
}

# Everything the battery could change. Compared before and after (restore check).
function Get-LabState {
    [ordered]@{
        hosts     = (Get-FileHash "$env:SystemRoot\System32\drivers\etc\hosts").Hash
        sessions  = (Get-HostspdSessions) -join ','
        processes = (Get-HostspdProcesses) -join ','
        services  = @(Get-Service -ErrorAction SilentlyContinue | Where-Object { $_.Name -like '*hostspd*' } | ForEach-Object { $_.Name } | Sort-Object) -join ','
        dnscache  = [string](Get-Service Dnscache).Status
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
            $svc = 'hostspd-battery-svc'; $exe = Join-Path $Bin 'hostspd-service.exe'; $ssid = $null
            if (-not $isAdmin) { return 'not executed', 'creating a service needs an elevated admin' }
            $ss = Get-HostspdSessions
            if ($ss -contains 'hostspd-detector') { return 'failed', 'an ETW session hostspd-detector already exists (not ours to stop)' }
            if ("$ss" -match 'logman-failed') { return 'failed', "ETW sessions could not be listed ($ss)" }
            $wait = { param($state) $t = Get-Date; do { Start-Sleep -Milliseconds 200; $s = Get-CimInstance Win32_Service -Filter "Name='$svc'" } while ($s.State -ne $state -and ((Get-Date) - $t).TotalSeconds -lt 30); $s }
            try {
                # ADR-0016 identity: LocalService, unrestricted service SID, SeChangeNotifyPrivilege only.
                sc.exe create $svc binPath= "`"$exe`"" obj= 'NT AUTHORITY\LocalService' type= own start= demand | Out-Null
                sc.exe sidtype $svc unrestricted | Out-Null
                sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
                $ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$svc")).Translate([Security.Principal.SecurityIdentifier]).Value
                icacls $Bin /grant "*${ssid}:(OI)(CI)RX" | Out-Null
                sc.exe start $svc | Out-Null
                $s = & $wait 'Running'
                if ($s.State -ne 'Running') { return 'failed', "state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                # The service starts its session before it reports Running; the wait only absorbs
                # a slow listing. On failure, say what the service and logman showed (LAB-008).
                $found, $took, $ss = Wait-HostspdSession 'hostspd-detector' 15
                if (-not $found) {
                    $s = Get-CimInstance Win32_Service -Filter "Name='$svc'"
                    return 'failed', ("no ETW session after {0:N1} s; service {1}, exit {2}/{3}; sessions [{4}]" -f $took, $s.State, $s.ExitCode, $s.ServiceSpecificExitCode, ($ss -join ','))
                }
                sc.exe stop $svc | Out-Null
                $s = & $wait 'Stopped'
                if ($s.State -ne 'Stopped' -or $s.ExitCode -ne 0) { return 'failed', "stop: state $($s.State), exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)" }
                $ss = Get-HostspdSessions
                if ($ss -contains 'hostspd-detector') { return 'failed', 'stopped, but its ETW session is still running' }
                if ("$ss" -match 'logman-failed') { return 'failed', "stopped, but ETW sessions could not be listed ($ss)" }
                return 'passed', ('Running as LocalService with its session (listed after {0:N1} s); Stopped with exit 0 and no session left' -f $took)
            } finally {
                if ((Get-Service $svc -ErrorAction SilentlyContinue).Status -eq 'Running') { sc.exe stop $svc | Out-Null; & $wait 'Stopped' | Out-Null }
                sc.exe delete $svc | Out-Null
                if ($ssid) { icacls $Bin /remove "*$ssid" | Out-Null }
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
