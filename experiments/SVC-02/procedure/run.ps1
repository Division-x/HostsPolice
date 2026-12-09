# SVC-02 run, as SYSTEM (scheduled task): only SYSTEM can start the test accounts' processes in
# a chosen session (LogonUser interactive, TokenSessionId, CreateProcessAsUser: FX-17's `spawn`).
# All identities connect and resolve at the same time. Then the SIDs are replaced by labels in
# the copies that leave the lab.
param([Parameter(Mandatory)][string]$W)
$S1 = (Get-Process explorer | Select-Object -First 1).SessionId
$owner = (Get-CimInstance Win32_ComputerSystem).UserName
$fx17 = "$W\bin\fx17.exe"
$client = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File $W\client.ps1"
$ids = @(
    @{ Label = 'A-S0'; Cred = 'a'; Session = 0; Name = 'a0.svc02.hostspd.test' }
    @{ Label = 'A-S1'; Cred = 'a'; Session = $S1; Name = 'a1.svc02.hostspd.test' }
    @{ Label = 'B-S0'; Cred = 'b'; Session = 0; Name = 'b0.svc02.hostspd.test' }
    @{ Label = 'B-S1'; Cred = 'b'; Session = $S1; Name = 'b1.svc02.hostspd.test' }
)
foreach ($i in $ids) {
    & $fx17 spawn "$W\cred\$($i.Cred).txt" $i.Session 0 "$client -Label $($i.Label) -Name $($i.Name) -W $W" *>> "$W\out\run.log"
}
# The owner in its own session, with its limited token (a task, as winlogon's logon gives it).
$a = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File $W\client.ps1 -Label OWNER-S1 -Name own.svc02.hostspd.test -W $W"
Register-ScheduledTask hostspd-svc02-owner -Action $a -Principal (New-ScheduledTaskPrincipal -UserId $owner -LogonType Interactive -RunLevel Limited) -Force | Out-Null
Start-ScheduledTask hostspd-svc02-owner
# SYSTEM is not an interactive user: the DACL must refuse it (negative case).
& "$W\bin\pipe_client.exe" 5 *> "$W\out\SYS.txt"
$labels = @($ids | ForEach-Object { $_.Label }) + 'OWNER-S1'
$t = Get-Date
while (@($labels | Where-Object { -not (Test-Path "$W\out\$_.done") }).Count -gt 0 -and ((Get-Date) - $t).TotalSeconds -lt 120) { Start-Sleep 2 }
"waited $([int]((Get-Date) - $t).TotalSeconds) s; missing: $(@($labels | Where-Object { -not (Test-Path "$W\out\$_.done") }) -join ',')" | Add-Content "$W\out\run.log"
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
foreach ($f in @(Get-ChildItem "$W\out\*.who") + @(Get-Item "$W\private\sink.txt", "$W\private\sink.txt.notes")) {
    $text = Get-Content -Raw $f.FullName
    Set-Content "$W\out\$($f.Name).labelled" (Label $text) -NoNewline
    if ($f.Extension -eq '.who') { Move-Item $f.FullName "$W\private\" -Force }
}
foreach ($f in Get-ChildItem "$W\out\*.txt") { Set-Content $f.FullName (Label (Get-Content -Raw $f.FullName)) -NoNewline }
"S1=$S1" | Add-Content "$W\out\run.log"
'done' | Set-Content "$W\out\run.done"
