# Lab session control without anyone at the console (Windows 11 Home: no RDP, tscon, logoff.exe).
# Run elevated on the lab. Needs Sysinternals PsExec (signed by Microsoft) at -PsExec.
#
#   session.ps1 list                         interactive sessions: user, id, state, console
#   session.ps1 switch <user> [-PasswordFile f]  bring <user>'s session to the console; a user with
#                                            no session is signed in through LogonUI (password
#                                            typed by UI Automation as SYSTEM on the Winlogon
#                                            desktop); an existing session is connected by
#                                            WTSConnectSession as SYSTEM (no password needed)
#   session.ps1 logoff <user>                sign <user> out (WTSLogoffSession)
#
# The password never appears on a command line or in a log (LAB-002): -PasswordFile names a file
# holding it, which this script deletes after reading. Toward the SYSTEM child it travels in a
# file readable only by SYSTEM and Administrators, which the child deletes after reading.
#
# Internal verbs, run as SYSTEM through PsExec: wts-connect, wts-disconnect, logonui.
param(
    [Parameter(Mandatory)][ValidateSet('list', 'switch', 'logoff', 'wts-connect', 'wts-disconnect', 'logonui')][string]$Verb,
    [string]$User = '',
    [string]$PasswordFile = '',
    [int]$Id = -1,
    [string]$Out = '',
    [string]$PsExec = 'C:\AgentLab\Tools\PSTools\PsExec64.exe'
)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class LabWts {
  [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSDisconnectSession(IntPtr h, int id, bool wait);
  [DllImport("wtsapi32.dll", SetLastError=true, CharSet=CharSet.Unicode)] public static extern bool WTSConnectSessionW(int logonId, int targetId, string pw, bool wait);
  [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSLogoffSession(IntPtr h, int id, bool wait);
  [DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId();
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
}
'@
function Get-Console { $c = [LabWts]::WTSGetActiveConsoleSessionId(); if ($c -eq [uint32]::MaxValue) { -1 } else { [int]$c } }
function Get-Sessions {
    $m = @{}
    Get-CimInstance Win32_Process -Filter "Name='explorer.exe'" | ForEach-Object {
        $o = Invoke-CimMethod -InputObject $_ -MethodName GetOwner -ErrorAction SilentlyContinue
        if ($o -and $o.User) { $m[$o.User] = $_.SessionId }
    }
    $m
}
function Invoke-AsSystem([string[]]$a, [int]$Session = -1, [switch]$Winlogon) {
    $f = Join-Path $env:TEMP "labsess-$([guid]::NewGuid()).txt"
    $px = @('-accepteula', '-nobanner', '-s')
    if ($Session -ge 0) { $px += @('-i', "$Session") }
    if ($Winlogon) { $px += '-x' }
    # PsExec reports on stderr; that is not an error here (the result comes back in $f).
    $ErrorActionPreference = 'Continue'
    & $PsExec @px powershell -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath @a -Out $f 2>&1 | Out-Null
    $r = Get-Content $f -ErrorAction SilentlyContinue; Remove-Item $f -ErrorAction SilentlyContinue; $r
}
function Write-Out($lines) { if ($Out) { $lines | Set-Content $Out } else { $lines } }

switch ($Verb) {
    'wts-connect' { $c = Get-Console; Write-Out "connect $Id -> console $c : $([LabWts]::WTSConnectSessionW($Id, $c, '', $true)) err $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }
    'wts-disconnect' { Write-Out "disconnect $Id : $([LabWts]::WTSDisconnectSession([IntPtr]::Zero, $Id, $true)) err $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }
    'logonui' {
        # SYSTEM, Winlogon desktop of the console session: lift the lock curtain, pick the user's
        # tile, type the password, submit. Element names are LogonUI's (any display language).
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        $AE = [Windows.Automation.AutomationElement]; $Sc = [Windows.Automation.TreeScope]; $AllC = [Windows.Automation.Condition]::TrueCondition
        function Find([scriptblock]$f, [int]$sec = 8) { $t0 = Get-Date; do { $e = @($AE::RootElement.FindAll($Sc::Descendants, $AllC) | Where-Object { -not $_.Current.IsOffscreen } | Where-Object $f) | Select-Object -First 1; if ($e) { return $e }; Start-Sleep -Milliseconds 300 } while (((Get-Date) - $t0).TotalSeconds -lt $sec); $null }
        function Pat($e, $p) { $x = $null; if ($e.TryGetCurrentPattern($p::Pattern, [ref]$x)) { $x } else { $null } }
        $o = @()
        try {
            $lsv = Find { $_.Current.AutomationId -eq 'LockScrollViewer' } 3
            if ($lsv) { $sp = Pat $lsv ([Windows.Automation.ScrollPattern]); if ($sp) { $sp.SetScrollPercent(-1, 100); $o += 'curtain up' }; Start-Sleep 2 }
            $item = Find { $_.Current.ControlType -eq [Windows.Automation.ControlType]::ListItem -and $_.Current.Name -like "* $User" } 5
            if ($item) {
                $si = Pat $item ([Windows.Automation.SelectionItemPattern]); if ($si) { $si.Select() } else { (Pat $item ([Windows.Automation.InvokePattern])).Invoke() }
                $o += 'tile selected'; Start-Sleep 2
            } else { $o += 'no tile (already selected?)' }
            $pw = Find { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Edit -and $_.Current.IsPassword }
            if (-not $pw) { throw 'no password box' }
            $secret = (Get-Content -Raw $PasswordFile).Trim(); Remove-Item -Force $PasswordFile
            $pw.SetFocus(); (Pat $pw ([Windows.Automation.ValuePattern])).SetValue($secret); $secret = $null; $o += 'password typed'
            $sub = Find { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button -and $_.Current.AutomationId -match 'Submit' } 2
            if ($sub) { (Pat $sub ([Windows.Automation.InvokePattern])).Invoke(); $o += 'submitted' }
            else { [LabWts]::keybd_event(0x0D, 0, 0, [UIntPtr]::Zero); [LabWts]::keybd_event(0x0D, 0, 2, [UIntPtr]::Zero); $o += 'enter' }
        } catch {
            $o += "error $($_.Exception.Message)"
            $o += @($AE::RootElement.FindAll($Sc::Descendants, $AllC) | Where-Object { -not $_.Current.IsOffscreen } | ForEach-Object { "  [$($_.Current.Name -replace '\s+', ' ')] $($_.Current.ControlType.ProgrammaticName) id [$($_.Current.AutomationId)]" })
        }
        Write-Out $o
    }
    'list' { $c = Get-Console; (Get-Sessions).GetEnumerator() | Sort-Object Value | ForEach-Object { '{0} session {1}{2}' -f $_.Key, $_.Value, $(if ($_.Value -eq $c) { ' (console)' }) }; "console $c" }
    'logoff' {
        $s = (Get-Sessions)[$User]; if ($null -eq $s) { "$User not signed in"; break }
        "logoff $User session ${s}: $([LabWts]::WTSLogoffSession([IntPtr]::Zero, $s, $true))"
        $t = Get-Date; while ((Get-Sessions).ContainsKey($User) -and ((Get-Date) - $t).TotalSeconds -lt 60) { Start-Sleep 2 }
        "signed out $(-not (Get-Sessions).ContainsKey($User))"
    }
    'switch' {
        $s = (Get-Sessions)[$User]; $c = Get-Console
        if ($null -ne $s -and $s -eq $c) { "$User already at the console (session $s)"; break }
        if ($null -ne $s) {
            Invoke-AsSystem @('wts-connect', '-Id', "$s")
        } else {
            if (-not $PasswordFile -or -not (Test-Path $PasswordFile)) { throw "$User has no session: -PasswordFile needed" }
            # Hand-over file for the SYSTEM child: SYSTEM and Administrators only.
            $hand = Join-Path $env:ProgramData "labsess-$([guid]::NewGuid()).txt"
            New-Item -ItemType File $hand | Out-Null
            icacls $hand /inheritance:r /grant:r '*S-1-5-18:F' '*S-1-5-32-544:F' | Out-Null
            [IO.File]::WriteAllText($hand, (Get-Content -Raw $PasswordFile).Trim())
            Remove-Item -Force $PasswordFile
            if ($c -ge 0 -and (@((Get-Sessions).Values) -contains $c)) { Invoke-AsSystem @('wts-disconnect', '-Id', "$c"); Start-Sleep 5 }
            $t = Get-Date; do { Start-Sleep 1; $c = Get-Console } while ($c -lt 0 -and ((Get-Date) - $t).TotalSeconds -lt 15)
            try { Invoke-AsSystem @('logonui', '-User', $User, '-PasswordFile', $hand) -Session $c -Winlogon }
            finally { Remove-Item -Force $hand -ErrorAction SilentlyContinue }
        }
        $t = Get-Date; do { Start-Sleep 2; $now = Get-Sessions } while (-not ($now.ContainsKey($User) -and $now[$User] -eq (Get-Console)) -and ((Get-Date) - $t).TotalSeconds -lt 90)
        "at console: $($now.ContainsKey($User) -and $now[$User] -eq (Get-Console)) (session $($now[$User]), console $(Get-Console))"
    }
}
