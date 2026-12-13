# FX-17 setup, run over SSH by the lab account (administrator) with the lab lock held.
# Creates the run folder, its ACLs, the events file, the configurations and the credential
# files, and records the initial state. Needs $W\cred\accounts.txt ("user password" lines,
# copied from the private notes just before; deleted here).
param([Parameter(Mandatory)][string]$W, [Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
foreach ($d in 'bin', 'out', 'cfg', 'secret', 'cred') { New-Item -ItemType Directory -Force "$W\$d" | Out-Null }
Copy-Item $Exe "$W\bin\fx17.exe" -Force

# secret and cred: SYSTEM and Administrators only (the workspace grants Users RX by inheritance).
foreach ($d in 'secret', 'cred') {
    icacls "$W\$d" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
}
icacls "$W\secret" /grant '*S-1-5-19:(OI)(CI)R' | Out-Null      # LocalService reads the events
icacls "$W\bin" /grant '*S-1-5-19:(OI)(CI)RX' | Out-Null
icacls "$W\cfg" /grant '*S-1-5-19:(OI)(CI)R' | Out-Null
icacls "$W\out" /grant '*S-1-5-19:(OI)(CI)M' 'hostspd-user-a:(OI)(CI)M' 'hostspd-user-b:(OI)(CI)M' | Out-Null

# Credentials: one file per account, user then password. Never on a command line.
foreach ($l in Get-Content "$W\cred\accounts.txt") {
    $u, $p = $l -split ' ', 2
    $tag = if ($u -like '*-a') { 'a' } else { 'b' }
    [IO.File]::WriteAllText("$W\cred\$tag.txt", "$u`n$p`n")
}
Remove-Item "$W\cred\accounts.txt" -Force

# Events routed by (SID, session). SIDs stay in this lab-only file; logs use the labels.
$S1 = (Get-Process explorer | Select-Object -First 1).SessionId
$sid = @{}
foreach ($t in 'a', 'b') {
    $sid[$t] = (New-Object Security.Principal.NTAccount "hostspd-user-$t").Translate([Security.Principal.SecurityIdentifier]).Value
}
$ev = foreach ($t in 'a', 'b') { foreach ($s in 0, $S1) { foreach ($n in 1, 2) {
    "USER-$($t.ToUpper())|$($sid[$t])|$s|$($t.ToUpper())-S$s-$n" } } }
Set-Content "$W\secret\events.txt" $ev -Encoding ascii

# Configurations. {SVC} is replaced by the server with its own service SID.
$pipe = '\\.\pipe\hostspd-fx17'
# 0x12019b = FILE_READ_DATA|FILE_WRITE_DATA|FILE_READ_ATTRIBUTES|FILE_WRITE_ATTRIBUTES|READ_CONTROL|SYNCHRONIZE:
# no FILE_CREATE_PIPE_INSTANCE (0x4), which GENERIC_WRITE would include.
$prod = 'O:{SVC}D:P(A;;FA;;;{SVC})(A;;0x12019b;;;IU)'
$au = 'O:{SVC}D:P(A;;FA;;;{SVC})(A;;0x12019b;;;IU)(A;;0x12019b;;;AU)'
function Cfg($name, $sddl, $reject, $first, $fake, $events) {
    $c = @("pipe=$pipe", "sddl=$sddl", "reject_remote=$reject", "first=$first", "fake=$fake", "log=$W\out\$name.log")
    if ($events) { $c += "events=$W\secret\events.txt" }
    Set-Content "$W\cfg\$name.cfg" $c -Encoding ascii
}
Cfg 'server-prod' $prod 1 1 0 $true
Cfg 'server-remote-control' $au 0 1 0 $true
Cfg 'server-remote-flag' $au 1 1 0 $true
Cfg 'server-prod-nofirst' $prod 1 0 0 $true
foreach ($who in 'a1', 'b0', 'sys', 'b0busy', 'first-a1') { foreach ($f in 0, 1) {
    Cfg "squat-$who-f$f" 'D:(A;;GA;;;WD)' 0 $f 1 $false } }

# Initial state.
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
[ordered]@{
    build            = "$($cv.CurrentBuild).$($cv.UBR)"
    display_version  = $cv.DisplayVersion
    services         = @(Get-Service 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object Name)
    tasks            = @(Get-ScheduledTask 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object TaskName)
    pipes            = @(Get-ChildItem '\\.\pipe\' | Where-Object Name -like 'hostspd*' | ForEach-Object Name)
    fx17_processes   = @(Get-Process fx17 -ErrorAction SilentlyContinue).Count
    test_accounts    = @(Get-LocalUser 'hostspd-user-*' | ForEach-Object { "$($_.Name) enabled=$($_.Enabled)" })
    lanmanserver     = "$((Get-Service LanmanServer).Status)"
    console_session  = $S1
    exe_sha256       = (Get-FileHash "$W\bin\fx17.exe").Hash
} | ConvertTo-Json | Set-Content "$W\out\state-before.json"
"setup ok, console session $S1"
