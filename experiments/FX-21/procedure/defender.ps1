# FX-21 Defender case (owner go-ahead 2026-12-10): how Defender reacts to a hosts entry that
# blocks a Microsoft name (HostsFileHijack). Elevated, lab lock held:
#   powershell -NoProfile -ExecutionPolicy Bypass -File defender.ps1 -Out <dir>
# Candidates are tried one at a time, each written in place (keeps the descriptor) and watched
# for 60 s; the run stops at the first detection. hosts is restored exactly after every case.
param([Parameter(Mandatory)][string]$Out,
      [string[]]$Candidates = @('0.0.0.0 telemetry.microsoft.com', '0.0.0.0 vortex.data.microsoft.com', '0.0.0.0 settings-win.data.microsoft.com', '127.0.0.1 www.microsoft.com'))
$ErrorActionPreference = 'Stop'
$Hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$Baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $Hosts).Hash -ne $Baseline) { throw 'hosts not at baseline' }
Add-Type 'using System; using System.Runtime.InteropServices; public static class Fx21d { [DllImport("advapi32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool SetFileSecurityW(string f, uint info, byte[] sd); public static int SetSd(string f, uint info, byte[] sd) { return SetFileSecurityW(f, info, sd) ? 0 : Marshal.GetLastWin32Error(); } }'
$base = [IO.File]::ReadAllBytes($Hosts); $sddl = (Get-Acl $Hosts).Sddl; $attrs = [string](Get-Item $Hosts -Force).Attributes
$raw = New-Object Security.AccessControl.RawSecurityDescriptor($sddl); $sd = New-Object byte[] $raw.BinaryLength; $raw.GetBinaryForm($sd, 0)
Copy-Item $Hosts "C:\AgentLab\Backups\hostspd\FX-21-defender-$(Get-Date -Format yyyyMMddTHHmmss).hosts"
"case`tresult" | Set-Content "$Out\defender.tsv"
function Note([string]$c, [string]$r) { "$c`t$r" | Add-Content "$Out\defender.tsv"; [Console]::Out.WriteLine("$c :: $r") }
function Events([datetime]$since) {
    @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Windows Defender/Operational'; StartTime = $since } -ErrorAction SilentlyContinue |
        Where-Object { $_.Id -in 1006, 1007, 1008, 1015, 1116, 1117, 1118, 1119, 5007 } |
        ForEach-Object { "$($_.Id)@$($_.TimeCreated.ToString('HH:mm:ss')) $(($_.Message -split "`n" | Where-Object { $_ -match 'Nombre|Name|Acci|Action|Ruta|Path|Estado|Status' } | ForEach-Object { $_.Trim() }) -join ' | ')" })
}
function Restore {
    if (-not (Test-Path $Hosts)) { [IO.File]::WriteAllBytes($Hosts, $base); icacls $Hosts /setowner 'NT AUTHORITY\SYSTEM' | Out-Null }
    Set-ItemProperty $Hosts -Name Attributes -Value $attrs
    for ($i = 0; $i -lt 10; $i++) { try { [IO.File]::WriteAllBytes($Hosts, $base); break } catch { Start-Sleep -Milliseconds 500 } }
    if ((Get-Acl $Hosts).Owner -ne 'NT AUTHORITY\SYSTEM') { icacls $Hosts /setowner 'NT AUTHORITY\SYSTEM' | Out-Null }
    $null = [Fx21d]::SetSd($Hosts, 0x2 -bor 0x4, $sd)
    ipconfig /flushdns | Out-Null
    (Get-FileHash $Hosts).Hash -eq $Baseline -and (Get-Acl $Hosts).Sddl -eq $sddl -and [string](Get-Item $Hosts -Force).Attributes -eq $attrs
}
$mp = Get-MpComputerStatus
Note 'env' "defender $($mp.AMProductVersion) engine $($mp.AMEngineVersion) signatures $($mp.AntivirusSignatureVersion) rt=$($mp.RealTimeProtectionEnabled) tamper=$($mp.IsTamperProtected)"
$det0 = @(Get-MpThreatDetection -ErrorAction SilentlyContinue).Count
Note 'before' "detections=$det0"
try {
    foreach ($entry in $Candidates) {
        $since = (Get-Date).AddSeconds(-1); $want = $base + [Text.Encoding]::ASCII.GetBytes("$entry`r`n")
        $w = try { [IO.File]::WriteAllBytes($Hosts, $want); 'written' } catch { "write refused: $($_.Exception.InnerException.GetType().Name)" }
        $t = Get-Date; $seen = $null; $states = @()
        do {
            Start-Sleep -Seconds 2
            $exists = Test-Path $Hosts; $h = if ($exists) { try { (Get-FileHash $Hosts).Hash } catch { 'locked' } } else { 'missing' }
            $s = if (-not $exists) { 'missing' } elseif ($h -eq $Baseline) { 'reverted-to-baseline' } elseif ($h -eq 'locked') { 'locked' } elseif ($h -eq [BitConverter]::ToString((New-Object Security.Cryptography.SHA256Managed).ComputeHash($want)).Replace('-', '')) { 'entry-present' } else { 'other-content' }
            if ($states.Count -eq 0 -or $states[-1] -notlike "$s@*") { $states += "$s@$([int]((Get-Date) - $t).TotalSeconds)s" }
            $det = @(Get-MpThreatDetection -ErrorAction SilentlyContinue).Count
            if (-not $seen -and $det -gt $det0) { $seen = [int]((Get-Date) - $t).TotalSeconds }
        } while (((Get-Date) - $t).TotalSeconds -lt 60)
        $content = if ((Test-Path $Hosts) -and $states[-1] -like 'other-content*') { 'lines now: ' + (@(Get-Content $Hosts | Where-Object { $_ -and $_ -notmatch '^\s*#' }) -join ' / ') } else { '' }
        $threat = @(Get-MpThreat -ErrorAction SilentlyContinue | ForEach-Object { "$($_.ThreatName) severity=$($_.SeverityID) active=$($_.IsActive)" }) -join '; '
        $dets = @(Get-MpThreatDetection -ErrorAction SilentlyContinue | Select-Object -Last 1 | ForEach-Object { "action=$($_.ActionSuccess) status=$($_.ThreatStatusID) resources=$(@($_.Resources) -join ',')" }) -join ''
        Note "candidate [$entry]" "$w; detection_after_s=$(if ($seen) { $seen } else { 'none' }); file=[$($states -join ' -> ')] $content; threats=[$threat]; last_detection=[$dets]; events=[$((Events $since) -join ' || ')]"
        $r = Restore; Note 'restore' "ok=$r"
        if (-not $r) { throw 'restore failed' }
        if ($seen) { break }
        $det0 = @(Get-MpThreatDetection -ErrorAction SilentlyContinue).Count
    }
} finally {
    $r = Restore
    Note 'final' "restored=$r detections=$(@(Get-MpThreatDetection -ErrorAction SilentlyContinue).Count)"
}
