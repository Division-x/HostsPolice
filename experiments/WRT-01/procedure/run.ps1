# WRT-01 UAC runs (ADR-0023 HYP rows 2-4), elevated over SSH with the lab lock held. Test
# harness, not product code. The "agent" is examples\writer-drive.exe (hostspd_win::ui::writer),
# started by a scheduled task with the session user's limited token, as the real agent runs; the
# UAC prompt is answered by FX-22's uac.ps1 (copied next to this script) as SYSTEM on the
# secure desktop.
#   run.ps1 -Phase setup   -Bin <dir with hostspd-writer.exe, writer-drive.exe> [-PwFile f]
#   run.ps1 -Phase case    -Session <user> -Uac <no|yes|credentials> -Tag <name> [-Precreate] [-PwFile f]
#   run.ps1 -Phase cleanup
# -Precreate: the session user (a standard user) creates C:\ProgramData\hostspd first (HYP4).
# Passwords come in -PwFile ('<password>'), deleted on reading. ASCII only (PowerShell 5.1).
param([Parameter(Mandatory)][ValidateSet('setup', 'case', 'cleanup')][string]$Phase, [string]$Bin = '', [string]$Session = '',
      [string]$Uac = 'no', [string]$Tag = 'case', [switch]$Precreate, [string]$PwFile = '')
$ErrorActionPreference = 'Stop'
$Root = 'C:\ProgramData\hostspd-wrt01'; $Tools = "$Root\bin"; $OutDir = "$Root\out"
$Pf = "$env:ProgramFiles\hostspd"; $Pd = "$env:ProgramData\hostspd"; $Admin = 'hostspd-admin-t'
$Hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$PsExec = 'C:\AgentLab\Tools\PSTools\PsExec64.exe'
function Get-Sess([string]$u) { foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'explorer.exe'") { if ((Invoke-CimMethod -InputObject $p -MethodName GetOwner -ErrorAction SilentlyContinue).User -eq $u) { return [int]$p.SessionId } }; $null }
function Run-Task([string]$name, [string]$user, [string]$cmd, [string]$done, [int]$sec) {
    $a = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/s /c `"$cmd`""
    $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName $name -Action $a -Principal $p -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force | Out-Null
    Start-ScheduledTask -TaskName $name
    $t = Get-Date; while (-not (Test-Path $done) -and ((Get-Date) - $t).TotalSeconds -lt $sec) { Start-Sleep -Milliseconds 300 }
    Stop-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue; Unregister-ScheduledTask -TaskName $name -Confirm:$false
}
function State { $a = Get-Acl $Hosts; "hosts sha256=$((Get-FileHash $Hosts).Hash) owner=$($a.Owner) sddl=$($a.Sddl) attrs=$((Get-Item -Force $Hosts).Attributes)" }
switch ($Phase) {
    'setup' {
        if (Test-Path $Pf) { throw "$Pf exists" }; if (Test-Path $Pd) { throw "$Pd exists" }
        New-Item -ItemType Directory -Force $Tools, $OutDir, $Pf | Out-Null
        icacls $Root /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
        icacls $OutDir /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
        New-Item -ItemType Directory -Force "$Root\secrets" | Out-Null
        icacls "$Root\secrets" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
        Copy-Item "$Bin\hostspd-writer.exe" $Pf; Copy-Item "$Bin\writer-drive.exe", "$PSScriptRoot\uac.ps1" $Tools
        "writer sha256 $((Get-FileHash "$Pf\hostspd-writer.exe").Hash)"
        Copy-Item $Hosts "$Root\orig.hosts"
        [IO.File]::WriteAllBytes("$Tools\new.hosts", [byte[]]([IO.File]::ReadAllBytes($Hosts) + [Text.Encoding]::ASCII.GetBytes("`r`n192.0.2.232 wrt01-uac.hostspd.test`r`n")))
        State
        if ($PwFile -and -not (Get-LocalUser $Admin -ErrorAction SilentlyContinue)) {
            $pw = "$(Get-Content -Raw $PwFile)".Trim(); Remove-Item -Force $PwFile
            New-LocalUser $Admin -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd WRT-01 test administrator (temporary)' | Out-Null
            Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $Admin
            "created $Admin (Administrators)"
        }
    }
    'case' {
        $sess = Get-Sess $Session; if ($null -eq $sess) { throw "$Session not signed in" }
        $before = State
        if ($Precreate) {
            $done = "$OutDir\$Tag-precreate.txt"
            Run-Task 'hostspd-wrt01-pre' $Session "mkdir `"$Pd`" & echo done> `"$done`"" $done 30
            "precreated by $Session`: exists=$(Test-Path $Pd) owner=$((Get-Acl $Pd).Owner -replace '^.*\\', '<host>\')"
            $pdSddl = (Get-Acl $Pd).Sddl
        }
        $aOut = "$OutDir\$Tag-agent.txt"; $uOut = "$Tools\$Tag-uac.txt"; Remove-Item $aOut, $uOut -ErrorAction SilentlyContinue
        $uArgs = "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Tools\uac.ps1`" -Action $Uac -Out `"$uOut`""
        if ($Uac -eq 'credentials') {
            $pf2 = "$Root\secrets\pw-$([guid]::NewGuid().ToString('N')).txt"
            [IO.File]::WriteAllText($pf2, "$(Get-Content -Raw $PwFile)".Trim()); Remove-Item -Force $PwFile
            $uArgs += " -AdminUser $Admin -PwFile `"$pf2`""
        }
        $drv = Start-Process $PsExec -PassThru -WindowStyle Hidden -ArgumentList "-accepteula -nobanner -s -i $sess -x powershell $uArgs"
        # Parent of every writer process while the case runs (HYP3).
        $watch = Start-Job -ScriptBlock { $seen = @{}; $t = Get-Date; while (((Get-Date) - $t).TotalSeconds -lt 75) { Get-CimInstance Win32_Process -Filter "Name='hostspd-writer.exe'" | ForEach-Object { if (-not $seen[$_.ProcessId]) { $pp = Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ParentProcessId)"; $seen[$_.ProcessId] = "writer pid=$($_.ProcessId) parent pid=$($_.ParentProcessId) parent=$($pp.Name)" } }; Start-Sleep -Milliseconds 100 }; $seen.Values }
        Start-Sleep -Seconds 2
        $cmd = "`"$Tools\writer-drive.exe`" save `"$Tools\new.hosts`" > `"$aOut.tmp`" 2>&1 & move /y `"$aOut.tmp`" `"$aOut`""
        Run-Task 'hostspd-wrt01-agent' $Session $cmd $aOut 90
        $null = $drv.WaitForExit(30000); if (-not $drv.HasExited) { Stop-Process -Id $drv.Id -Force }
        $parents = Receive-Job $watch -Wait -AutoRemoveJob
        Get-ChildItem "$Root\secrets" -Filter 'pw-*' -ErrorAction SilentlyContinue | Remove-Item -Force
        "== $Tag (session user $Session, uac $Uac, precreate $Precreate)"
        '-- agent:'; Get-Content $aOut -ErrorAction SilentlyContinue
        '-- writer processes:'; $parents
        '-- uac:'; Get-Content $uOut -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch '^\s+\[' }
        "-- before: $before"
        "-- after:  $(State)"
        if ($Precreate) { "-- precreated folder unchanged: $((Get-Acl $Pd).Sddl -eq $pdSddl) backups inside: $(Test-Path "$Pd\backups")" }
        if (Test-Path "$Pd\backups") { "-- backups: $(@(Get-ChildItem "$Pd\backups").Count)" }
        # Put hosts back byte-exact (in place: the descriptor stays as it is) for the next case.
        [IO.File]::WriteAllBytes($Hosts, [IO.File]::ReadAllBytes("$Root\orig.hosts")); ipconfig /flushdns | Out-Null
        if ($Precreate) { Remove-Item -Recurse -Force $Pd }
        "-- restored: $(State)"
        $left = @(Get-Process hostspd-writer, writer-drive -ErrorAction SilentlyContinue); if ($left) { "left running: $($left.Count), killed"; $left | Stop-Process -Force }
    }
    'cleanup' {
        Get-ScheduledTask -TaskName 'hostspd-wrt01-*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask -TaskName $_.TaskName; Unregister-ScheduledTask -TaskName $_.TaskName -Confirm:$false }
        Get-Process hostspd-writer, writer-drive -ErrorAction SilentlyContinue | Stop-Process -Force
        if (Test-Path "$Root\orig.hosts") { [IO.File]::WriteAllBytes($Hosts, [IO.File]::ReadAllBytes("$Root\orig.hosts")); ipconfig /flushdns | Out-Null }
        if (Get-LocalUser $Admin -ErrorAction SilentlyContinue) { Remove-LocalUser $Admin }
        Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$Admin" } | Remove-CimInstance -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force $Root, $Pf, $Pd -ErrorAction SilentlyContinue
        State
        "left: account=$([bool](Get-LocalUser $Admin -ErrorAction SilentlyContinue)) profile=$(@(Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$Admin" }).Count) folders=$(@($Root, $Pf, $Pd | Where-Object { Test-Path $_ }).Count) tasks=$(@(Get-ScheduledTask -TaskName 'hostspd-wrt01-*' -ErrorAction SilentlyContinue).Count)"
    }
}
