# FX-22 orchestrator, elevated over SSH with the lab lock held. See ../README.md.
#   run.ps1 -Phase setup                      folders, writer build, copies, test admin account
#   run.ps1 -Phase case -Session <user> -Writer <pf|public> -Mode <normal|nocheck|squat> -Uac <no|yes|credentials> -Tag <name>
#   run.ps1 -Phase cleanup                    removes everything setup made, and checks it
# The test administrator's password comes in -PwFile ('hostspd-admin-t <password>'), deleted on
# reading. ASCII only (PowerShell 5.1).
param([Parameter(Mandatory)][ValidateSet('setup', 'case', 'cleanup')][string]$Phase, [string]$Session = '', [string]$Writer = 'pf',
      [string]$Mode = 'normal', [string]$Uac = 'no', [string]$Tag = 'case', [string]$PwFile = '')
$ErrorActionPreference = 'Stop'
$Root = 'C:\ProgramData\hostspd-fx22'; $Bin = "$Root\bin"; $OutDir = "$Root\out"
$Pf = 'C:\Program Files\hostspd'; $Pub = 'C:\Users\Public\hostspd-fx22'; $Admin = 'hostspd-admin-t'
$PsExec = 'C:\AgentLab\Tools\PSTools\PsExec64.exe'
function Get-Sess([string]$u) { foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'explorer.exe'") { if ((Invoke-CimMethod -InputObject $p -MethodName GetOwner -ErrorAction SilentlyContinue).User -eq $u) { return [int]$p.SessionId } }; $null }
switch ($Phase) {
    'setup' {
        New-Item -ItemType Directory -Force $Bin, $OutDir | Out-Null
        icacls $Root /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
        icacls $OutDir /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
        New-Item -ItemType Directory -Force "$Root\secrets" | Out-Null   # password hand-over: SYSTEM and Administrators only
        icacls "$Root\secrets" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
        Copy-Item "$PSScriptRoot\agent.ps1", "$PSScriptRoot\uac.ps1" $Bin
        & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /optimize /out:"$Bin\writer.exe" "$PSScriptRoot\writer.cs" | Out-Null
        if (-not (Test-Path "$Bin\writer.exe")) { throw 'writer build failed' }
        New-Item -ItemType Directory -Force $Pf, $Pub | Out-Null
        Copy-Item "$Bin\writer.exe" $Pf; Copy-Item "$Bin\writer.exe" $Pub
        "writer sha256 $((Get-FileHash "$Bin\writer.exe").Hash)"
        "pf acl: $((icacls $Pf | Select-Object -First 8) -join ' ; ')" -replace 'S-1-5-21-[0-9-]+', '<machine-sid>'
        "public acl: $((icacls $Pub | Select-Object -First 8) -join ' ; ')" -replace 'S-1-5-21-[0-9-]+', '<machine-sid>'
        if (-not (Get-LocalUser $Admin -ErrorAction SilentlyContinue)) {
            $pw = ("$(Get-Content -Raw $PwFile)".Trim() -split '\s+', 2)[1]; Remove-Item -Force $PwFile
            New-LocalUser $Admin -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd FX-22 test administrator (temporary)' | Out-Null
            Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $Admin
            "created $Admin (Administrators)"
        }
    }
    'case' {
        $sess = Get-Sess $Session; if ($null -eq $sess) { throw "$Session not signed in" }
        $w = if ($Writer -eq 'pf') { "$Pf\writer.exe" } else { "$Pub\writer.exe" }
        $aOut = "$OutDir\$Tag-agent.txt"; $uOut = "$Bin\$Tag-uac.txt"; Remove-Item $aOut, $uOut -ErrorAction SilentlyContinue
        $uArgs = "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Bin\uac.ps1`" -Action $Uac -Out `"$uOut`""
        if ($Uac -eq 'credentials') {
            $pf2 = "$Root\secrets\pw-$([guid]::NewGuid().ToString('N')).txt"
            [IO.File]::WriteAllText($pf2, ("$(Get-Content -Raw $PwFile)".Trim() -split '\s+', 2)[1]); Remove-Item -Force $PwFile
            $uArgs += " -AdminUser $Admin -PwFile `"$pf2`""
        }
        $drv = $null
        if ($Mode -ne 'normal' -or $Writer -eq 'pf') {
            $drv = Start-Process $PsExec -PassThru -WindowStyle Hidden -ArgumentList "-accepteula -nobanner -s -i $sess -x powershell $uArgs"
        }
        $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$Bin\agent.ps1`" -Writer `"$w`" -Out `"$aOut`" -Mode $Mode"
        $p = New-ScheduledTaskPrincipal -UserId $Session -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName 'hostspd-fx22-agent' -Action $a -Principal $p -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force | Out-Null
        Start-Sleep -Seconds 2
        Start-ScheduledTask -TaskName 'hostspd-fx22-agent'
        $t = Get-Date; while (-not (Test-Path $aOut) -and ((Get-Date) - $t).TotalSeconds -lt 90) { Start-Sleep -Milliseconds 500 }
        if ($drv) { $null = $drv.WaitForExit(30000); if (-not $drv.HasExited) { Stop-Process -Id $drv.Id -Force } }
        Unregister-ScheduledTask -TaskName 'hostspd-fx22-agent' -Confirm:$false
        Get-ChildItem "$Root\secrets" -Filter 'pw-*' -ErrorAction SilentlyContinue | Remove-Item -Force
        "== $Tag (session user $Session, writer $Writer, mode $Mode, uac $Uac)"
        '-- agent:'; Get-Content $aOut -ErrorAction SilentlyContinue
        '-- uac:'; Get-Content $uOut -ErrorAction SilentlyContinue
        $t = Get-Date; while ((Get-Process writer -ErrorAction SilentlyContinue) -and ((Get-Date) - $t).TotalSeconds -lt 15) { Start-Sleep -Milliseconds 300 }
        $left = @(Get-Process writer -ErrorAction SilentlyContinue); if ($left) { "writer still running after 15 s: killed $($left.Count)"; $left | Stop-Process -Force }
    }
    'cleanup' {
        Get-ScheduledTask -TaskName 'hostspd-fx22-*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false
        Get-Process writer -ErrorAction SilentlyContinue | Stop-Process -Force
        if (Get-LocalUser $Admin -ErrorAction SilentlyContinue) { Remove-LocalUser $Admin }
        Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$Admin" } | Remove-CimInstance -ErrorAction SilentlyContinue
        Remove-Item -Recurse -Force $Root, $Pf, $Pub -ErrorAction SilentlyContinue
        "left: account=$([bool](Get-LocalUser $Admin -ErrorAction SilentlyContinue)) profile=$(@(Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like "*\$Admin" }).Count) folders=$(@($Root, $Pf, $Pub | Where-Object { Test-Path $_ }).Count) tasks=$(@(Get-ScheduledTask -TaskName 'hostspd-fx22-*' -ErrorAction SilentlyContinue).Count)"
    }
}
