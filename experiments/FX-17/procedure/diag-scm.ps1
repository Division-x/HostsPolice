# FX-17 diagnostic (run 4): can a token read a service's PID from the SCM, by session and by
# how the token was made? Runs as SYSTEM (task hostspd-fx17-run) after setup.ps1. The owner's
# own session-1 tokens are tested separately through the MCP (README, run 4).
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
Log 'diag done'
Set-Content "$out\run.done" 'done'
