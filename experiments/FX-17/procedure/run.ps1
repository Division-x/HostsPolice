# FX-17 run, executed as SYSTEM by the scheduled task hostspd-fx17-run (setup.ps1 first).
# SYSTEM is needed only to start the test accounts' processes in a chosen session
# (LogonUser interactive + TokenSessionId + CreateProcessAsUser); the server is the
# hostspd-fx17 service as LocalService, as in ADR-0016.
param([Parameter(Mandatory)][string]$W)
$ErrorActionPreference = 'Continue'
$exe = "$W\bin\fx17.exe"; $out = "$W\out"; $cfg = "$W\cfg"; $cred = "$W\cred"
$pipe = '\\.\pipe\hostspd-fx17'; $svc = 'hostspd-fx17'
$S1 = (Get-Process explorer | Select-Object -First 1).SessionId
if (-not (Test-Path $exe)) { exit 1 }   # never act on a run folder that is gone
function Log($m) { "$(Get-Date -Format o) $m" | Add-Content "$out\run.log" }

function Spawn($u, $sess, $wait, $cmd) {
    $r = (& $exe spawn "$cred\$u.txt" $sess $wait $cmd 2>&1) -join ' '
    Log "spawn[$u s$sess] $r"
    $r
}
function Client($tag, $u, $sess, $claim, $sqos = 'ident', $verify = 'verify', $hold = 0, $p = $pipe, $wait = 30) {
    Spawn $u $sess $wait "`"$exe`" client $p $out\client-$tag.log $svc $sqos $verify $claim $hold" | Out-Null
}
function KillSpawned($r) {
    if ($r -match 'pid=(\d+) exit=259') { Stop-Process -Id $Matches[1] -Force -ErrorAction SilentlyContinue; Log "killed still-running pid $($Matches[1])" }
}
function SquatUser($who, $u, $sess, $f) {
    $r = Spawn $u $sess 10 "`"$exe`" serve $cfg\squat-$who-f$f.cfg"
    KillSpawned $r
}
function SquatSystem($f) {
    $p = Start-Process $exe -ArgumentList "serve $cfg\squat-sys-f$f.cfg" -PassThru -WindowStyle Hidden
    if (-not $p.WaitForExit(10000)) { $p.Kill(); Log "squat-sys-f$f still running: killed" }
    Log "squat-sys-f$f exit=$($p.ExitCode)"
}
function SvcStatus { (sc.exe queryex $svc) -join ' ' -replace '\s+', ' ' }
function SvcStart($name) {
    sc.exe config $svc binPath= "`"$exe`" service $cfg\$name.cfg" | Out-Null
    sc.exe start $svc | Out-Null
    for ($i = 0; $i -lt 20 -and (Get-Service $svc).Status -ne 'Running'; $i++) { Start-Sleep -Milliseconds 500 }
    Start-Sleep -Seconds 1
    Log "service start $name -> $(SvcStatus)"
}
function SvcStop {
    sc.exe stop $svc | Out-Null
    for ($i = 0; $i -lt 20 -and (Get-Service $svc).Status -ne 'Stopped'; $i++) { Start-Sleep -Milliseconds 500 }
    Log "service stop -> $(SvcStatus)"
}

Log "run start console_session=$S1"

# P1. Install the server as ADR-0016's service identity.
sc.exe create $svc binPath= "`"$exe`" service $cfg\server-prod.cfg" obj= 'NT AUTHORITY\LocalService' start= demand | Out-Null
sc.exe sidtype $svc unrestricted | Out-Null
sc.exe privs $svc SeChangeNotifyPrivilege | Out-Null
Log "config: $((sc.exe qc $svc) -join ' ' -replace '\s+', ' ') sidtype: $((sc.exe qsidtype $svc) -join ' ' -replace '\s+', ' ') privs: $((sc.exe qprivs $svc) -join ' ' -replace '\s+', ' ')"
SvcStart 'server-prod'

# P2. Identity from the token and routing by (SID, session), both directions.
Client 'a0' 'a' 0 'USER-A_0'
Client 'a1' 'a' $S1 "USER-A_$S1"
Client 'b0' 'b' 0 'USER-B_0'
Client 'b1' 'b' $S1 "USER-B_$S1"
Client 'a1-claims-b0' 'a' $S1 'USER-B_0'
Client 'b0-claims-a1' 'b' 0 "USER-A_$S1"
Client 'a0-claims-a1' 'a' 0 "USER-A_$S1"
Client 'b1-claims-b0' 'b' $S1 'USER-B_0'
Client 'b0-claims-b1' 'b' 0 "USER-B_$S1"
Client 'a1-claims-a0' 'a' $S1 'USER-A_0'
Client 'a1-anon' 'a' $S1 "USER-A_$S1" 'anon'
Client 'a1-imp' 'a' $S1 "USER-A_$S1" 'imp'
& $exe client $pipe "$out\client-system.log" $svc ident verify 'SYSTEM_0' 0   # not an interactive user

# P3. Creating an instance of the running server's pipe.
foreach ($f in 0, 1) { SquatUser 'a1' 'a' $S1 $f; SquatUser 'b0' 'b' 0 $f; SquatSystem $f }
$r = Spawn 'a' $S1 0 "`"$exe`" client $pipe $out\client-a1-hold.log $svc ident verify USER-A_$S1 8"
Start-Sleep -Seconds 3
SquatUser 'b0busy' 'b' 0 0      # while the only instance is connected to a client
Start-Sleep -Seconds 8
Client 'a1-after-squats' 'a' $S1 "USER-A_$S1"

# P4. Remote clients over SMB loopback.
Client 'remote-prod-localhost' 'a' $S1 "USER-A_$S1" 'ident' 'noverify' 0 '\\localhost\pipe\hostspd-fx17'
Client 'remote-prod-127' 'a' $S1 "USER-A_$S1" 'ident' 'noverify' 0 '\\127.0.0.1\pipe\hostspd-fx17'
SvcStop; SvcStart 'server-remote-control'
Client 'remote-control-localhost' 'a' $S1 "USER-A_$S1" 'ident' 'noverify' 0 '\\localhost\pipe\hostspd-fx17'
Client 'remote-control-local' 'a' $S1 "USER-A_$S1"
SvcStop; SvcStart 'server-remote-flag'
Client 'remote-flag-localhost' 'a' $S1 "USER-A_$S1" 'ident' 'noverify' 0 '\\localhost\pipe\hostspd-fx17'
Client 'remote-flag-local' 'a' $S1 "USER-A_$S1"
SvcStop

# P5. A squatter that starts first.
$sq = Spawn 'a' $S1 0 "`"$exe`" serve $cfg\squat-first-a1-f1.cfg"
Start-Sleep -Seconds 2
SvcStart 'server-prod'
Client 'squatfirst-b0-verify' 'b' 0 'USER-B_0'
Client 'squatfirst-b1-verify' 'b' $S1 "USER-B_$S1"
Client 'squatfirst-b0-noverify' 'b' 0 'USER-B_0' 'ident' 'noverify'
SvcStop
SvcStart 'server-prod-nofirst'     # control: the same server without FILE_FLAG_FIRST_PIPE_INSTANCE
foreach ($i in 1..4) { Client "squatfirst-nofirst-b0-$i" 'b' 0 'USER-B_0' }
SvcStop
KillSpawned ($sq -replace 'exit=\d+', 'exit=259')

# P6. Remove the service.
sc.exe delete $svc | Out-Null
Log "service deleted: $((sc.exe query $svc) -join ' ' -replace '\s+', ' ')"
Log 'run done'
Set-Content "$out\run.done" 'done'
