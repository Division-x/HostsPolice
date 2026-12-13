# FX-17 diagnostic (runs 4-6): can a token read a service's PID from the SCM, by session and by
# how the token was made? Runs as SYSTEM (task hostspd-fx17-run) after setup.ps1. Run 6 adds the
# owner's own non-elevated token in the real console session (a task with RunLevel Limited).
param([Parameter(Mandatory)][string]$W)
$exe = "$W\bin\fx17.exe"; $out = "$W\out"; $cred = "$W\cred"
if (-not (Test-Path $exe)) { exit 1 }
$S1 = (Get-Process explorer | Select-Object -First 1).SessionId
function Log($m) { "$(Get-Date -Format o) $m" | Add-Content "$out\run.log" }
Log "diag start console_session=$S1"
& $exe scm Dnscache "$out\scm-system-s0.log"
foreach ($u in 'a', 'b') { foreach ($s in 0, $S1) {
    $r = (& $exe spawn "$cred\$u.txt" $s 20 "`"$exe`" scm Dnscache $out\scm-$u-s$s.log" 2>&1) -join ' '
    Log "spawn[$u s$s] $r"
    $r = (& $exe spawn "$cred\$u.txt" $s 20 "cmd.exe /c sc.exe query Dnscache > $out\sc-$u-s$s.txt 2>&1" 2>&1) -join ' '
    Log "spawn[$u s$s sc.exe] $r"
} }
# The console user's own token, not elevated, in its real session (logon by winlogon).
icacls $out /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
$owner = (Get-Process explorer -IncludeUserName | Select-Object -First 1).UserName
$a = New-ScheduledTaskAction -Execute $exe -Argument "scm Dnscache $out\scm-owner-limited-s$S1.log"
$p = New-ScheduledTaskPrincipal -UserId $owner -LogonType Interactive -RunLevel Limited
Register-ScheduledTask hostspd-fx17-owner -Action $a -Principal $p -Force | Out-Null
Start-ScheduledTask hostspd-fx17-owner
Start-Sleep -Seconds 5
Unregister-ScheduledTask hostspd-fx17-owner -Confirm:$false
Log 'diag done'
Set-Content "$out\run.done" 'done'
