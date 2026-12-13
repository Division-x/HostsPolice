# SVC-02 run, as SYSTEM (scheduled task): only SYSTEM can start the test accounts' processes in
# a chosen session (LogonUser interactive, TokenSessionId, CreateProcessAsUser: FX-17's `spawn`).
# All identities connect and resolve at the same time. Then the SIDs are replaced by labels in
# the copies that leave the lab.
param([Parameter(Mandatory)][string]$W)
$S1 = (Get-Process explorer | Select-Object -First 1).SessionId
$owner = (Get-CimInstance Win32_ComputerSystem).UserName
$fx17 = "$W\bin\fx17.exe"
# Each client connects, then resolves its own fixture name 20 times (pipe_client --resolve) and
# writes what it receives to its file. Started directly, without a shell: a test account's cmd.exe
# lost its output in session 0 and did not start in session 1 (run 3). No quotes inside: PowerShell
# 5.1 splits a native argument at embedded quotes (run 2); the work folder has no spaces.
function ClientCmd($label, $name) { "$W\bin\pipe_client.exe 45 --resolve $name 20 --out $W\out\$label.txt" }
$ids = @(
    @{ Label = 'A-S0'; Cred = 'a'; Session = 0; Name = 'a0.svc02.hostspd.test' }
    @{ Label = 'A-S1'; Cred = 'a'; Session = $S1; Name = 'a1.svc02.hostspd.test' }
    @{ Label = 'B-S0'; Cred = 'b'; Session = 0; Name = 'b0.svc02.hostspd.test' }
    @{ Label = 'B-S1'; Cred = 'b'; Session = $S1; Name = 'b1.svc02.hostspd.test' }
)
$pids = @{}
foreach ($i in $ids) {
    $r = & $fx17 spawn "$W\cred\$($i.Cred).txt" $i.Session 0 (ClientCmd $i.Label $i.Name) 2>&1
    "$r" | Add-Content "$W\out\run.log"
    if ("$r" -match 'pid=(\d+)') { $pids[$i.Label] = [int]$Matches[1] }
}
# The owner in its own session, with its limited token (a task, as winlogon's logon gives it).
$a = New-ScheduledTaskAction -Execute "$W\bin\pipe_client.exe" -Argument ((ClientCmd 'OWNER-S1' 'own.svc02.hostspd.test') -replace '^\S+ ', '')
Register-ScheduledTask hostspd-svc02-owner -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $owner -LogonType Interactive -RunLevel Limited) -Force | Out-Null
Start-ScheduledTask hostspd-svc02-owner
Start-Sleep 2
$o = Get-CimInstance Win32_Process -Filter "Name='pipe_client.exe'" | Where-Object { $_.CommandLine -like '*own.svc02*' } | Select-Object -First 1
if ($o) { $pids['OWNER-S1'] = [int]$o.ProcessId }
# Who each client really runs as: the process owner and session, while it runs (SIDs: private).
foreach ($k in $pids.Keys) {
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$($pids[$k])"
    $sid = if ($p) { (Invoke-CimMethod -InputObject $p -MethodName GetOwnerSid).Sid } else { '' }
    "$k|$sid|$($p.SessionId)" | Set-Content "$W\private\$k.who"
}
# SYSTEM is not an interactive user: the DACL must refuse it (negative case).
Start-Process -Wait -FilePath "$W\bin\pipe_client.exe" -ArgumentList "5 --out $W\out\SYS.txt"
$labels = @($ids | ForEach-Object { $_.Label }) + 'OWNER-S1'
$t = Get-Date
function Missing { @($labels | Where-Object { -not (Select-String -Quiet -Path "$W\out\$_.txt" -Pattern '^end ' -ErrorAction SilentlyContinue) }) }
while ((Missing).Count -gt 0 -and ((Get-Date) - $t).TotalSeconds -lt 90) { Start-Sleep 2 }
"waited $([int]((Get-Date) - $t).TotalSeconds) s; missing: $((Missing) -join ',')" | Add-Content "$W\out\run.log"
Start-Sleep 12   # one more counters line in the notes (every 10 s)

# Labels for SIDs in everything that leaves the lab.
$map = [ordered]@{}
foreach ($t in 'a', 'b') { $map[(New-Object Security.Principal.NTAccount "hostspd-user-$t").Translate([Security.Principal.SecurityIdentifier]).Value] = "USER-$($t.ToUpper())" }
$map[(New-Object Security.Principal.NTAccount $owner).Translate([Security.Principal.SecurityIdentifier]).Value] = 'OWNER'
$map[(New-Object Security.Principal.NTAccount 'NT SERVICE\hostspd-detector').Translate([Security.Principal.SecurityIdentifier]).Value] = 'SID-SERVICE'
$map['S-1-5-18'] = 'SYSTEM'
function Label([string]$text) {
    foreach ($k in $map.Keys) { $text = $text.Replace($k, $map[$k]) }
    $text -replace 'S-1-5-[0-9-]+', 'SID-OTHER'
}
foreach ($f in @(Get-ChildItem "$W\private\*.who") + @(Get-Item "$W\private\sink.txt", "$W\private\sink.txt.notes")) {
    Set-Content "$W\out\$($f.Name).labelled" (Label (Get-Content -Raw $f.FullName)) -NoNewline
}
foreach ($f in Get-ChildItem "$W\out\*.txt") { Set-Content $f.FullName (Label (Get-Content -Raw $f.FullName)) -NoNewline }
"S1=$S1" | Add-Content "$W\out\run.log"
'done' | Set-Content "$W\out\run.done"
