# FX-22 UAC driver (not product code): run as SYSTEM on the Winlogon (secure) desktop of the
# console session through PsExec (-s -i <session> -x), like testing/lab/session.ps1's LogonUI
# step. Waits for the UAC prompt, opens its details, records what it shows (names and texts;
# never a password), then answers:
#   -Action no           press No / cancel
#   -Action yes          consent prompt: press Yes
#   -Action credentials  credential prompt: pick -AdminUser, type the password from -PwFile
#                        (deleted on reading), press Yes
# ASCII only (PowerShell 5.1).
param([Parameter(Mandatory)][ValidateSet('no', 'yes', 'credentials')][string]$Action, [Parameter(Mandatory)][string]$Out,
      [string]$AdminUser = '', [string]$PwFile = '', [int]$WaitSec = 40)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$AE = [Windows.Automation.AutomationElement]; $Sc = [Windows.Automation.TreeScope]; $All = [Windows.Automation.Condition]::TrueCondition
$CT = [Windows.Automation.ControlType]
function Visible { @($AE::RootElement.FindAll($Sc::Descendants, $All) | Where-Object { -not $_.Current.IsOffscreen }) }
function Pat($e, $p) { $x = $null; if ($e.TryGetCurrentPattern($p::Pattern, [ref]$x)) { $x } else { $null } }
function Press($e) { $i = Pat $e ([Windows.Automation.InvokePattern]); if ($i) { $i.Invoke(); return $true }; $false }
function Dump { Visible | ForEach-Object { "  [$($_.Current.Name -replace '\s+', ' ')] $($_.Current.ControlType.ProgrammaticName -replace 'ControlType\.', '') id=[$($_.Current.AutomationId)]$(if ($_.Current.IsPassword) { ' (password)' })" } }
$o = @()
try {
    $t = Get-Date; $root = $null
    do { $root = Visible | Where-Object { $_.Current.ControlType -eq $CT::Button } | Select-Object -First 1; if (-not $root) { Start-Sleep -Milliseconds 300 } } while (-not $root -and ((Get-Date) - $t).TotalSeconds -lt $WaitSec)
    if (-not $root) { throw 'no prompt on the secure desktop' }
    $o += ('prompt after {0:N1} s' -f ((Get-Date) - $t).TotalSeconds)
    Start-Sleep -Milliseconds 800
    # "Show more details": a link or button whose name differs by language; take the first hyperlink.
    $more = Visible | Where-Object { $_.Current.ControlType -eq $CT::Hyperlink } | Select-Object -First 1
    if ($more -and (Press $more)) { $o += "opened details [$($more.Current.Name)]"; Start-Sleep -Milliseconds 800 }
    $o += 'prompt contents:'; $o += Dump
    $buttons = @(Visible | Where-Object { $_.Current.ControlType -eq $CT::Button })
    # The prompt's own buttons: Yes is the first of the last two (Yes, No), in any language.
    $yes = $buttons | Where-Object { $_.Current.AutomationId -match 'Yes|OK' } | Select-Object -First 1
    $no = $buttons | Where-Object { $_.Current.AutomationId -match 'No|Cancel' } | Select-Object -First 1
    switch ($Action) {
        'no' { if ($no -and (Press $no)) { $o += 'pressed No' } else { $o += 'no No button found' } }
        'yes' { if ($yes -and (Press $yes)) { $o += 'pressed Yes' } else { $o += 'no Yes button found' } }
        'credentials' {
            $tile = Visible | Where-Object { $_.Current.Name -like "*$AdminUser*" -and $_.Current.ControlType -ne $CT::Edit } | Select-Object -First 1
            if (-not $tile) {
                $other = Visible | Where-Object { $_.Current.ControlType -in $CT::Hyperlink, $CT::Button } | Where-Object { $_.Current.AutomationId -match 'More|Choose|Choice' } | Select-Object -First 1
                if ($other -and (Press $other)) { $o += 'opened more choices'; Start-Sleep 1 }
                $tile = Visible | Where-Object { $_.Current.Name -like "*$AdminUser*" -and $_.Current.ControlType -ne $CT::Edit } | Select-Object -First 1
            }
            if ($tile) { $si = Pat $tile ([Windows.Automation.SelectionItemPattern]); if ($si) { $si.Select() } else { [void](Press $tile) }; $o += 'admin tile selected'; Start-Sleep 1 }
            else { $o += 'admin tile not found' }
            $edits = @(Visible | Where-Object { $_.Current.ControlType -eq $CT::Edit })
            $user = $edits | Where-Object { -not $_.Current.IsPassword } | Select-Object -First 1
            $pw = $edits | Where-Object { $_.Current.IsPassword } | Select-Object -First 1
            if ($user) { (Pat $user ([Windows.Automation.ValuePattern])).SetValue($AdminUser); $o += 'user name typed' }
            if (-not $pw) { throw 'no password box' }
            $secret = (Get-Content -Raw $PwFile).Trim(); Remove-Item -Force $PwFile
            $pw.SetFocus(); (Pat $pw ([Windows.Automation.ValuePattern])).SetValue($secret); $secret = $null; $o += 'password typed'
            $yes = @(Visible | Where-Object { $_.Current.ControlType -eq $CT::Button -and $_.Current.AutomationId -match 'Yes|OK|Submit' }) | Select-Object -First 1
            if ($yes -and (Press $yes)) { $o += 'pressed Yes' } else { $o += 'no Yes button found' }
        }
    }
    Start-Sleep 2
    $o += "prompt still shown: $(@(Visible | Where-Object { $_.Current.ControlType -eq $CT::Button }).Count -gt 0)"
} catch {
    $o += "error $($_.Exception.Message)"; $o += Dump
} finally {
    if ($PwFile) { Remove-Item -Force $PwFile -ErrorAction SilentlyContinue }
    $o | Set-Content $Out
}
