# FX-22 UAC driver (not product code): run as SYSTEM on the Winlogon (secure) desktop of the
# console session through PsExec (-s -i <session> -x), like testing/lab/session.ps1's LogonUI
# step. Waits for the UAC prompt, opens its details, records what it shows (names and texts;
# never a password), then answers:
#   -Action no           press No / cancel
#   -Action yes          consent prompt: press Yes
#   -Action credentials  credential prompt: pick -AdminUser, type the password from -PwFile
#                        (deleted on reading), press Yes
# ASCII only (PowerShell 5.1).
param([Parameter(Mandatory)][ValidateSet('no', 'yes', 'credentials', 'probe')][string]$Action, [Parameter(Mandatory)][string]$Out,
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
        'probe' {
            $other = Visible | Where-Object { $_.Current.AutomationId -match 'Choose' } | Select-Object -First 1
            if ($other -and (Press $other)) { $o += 'opened more choices'; Start-Sleep 3 }
            $o += 'after more choices (all, offscreen included):'
            $o += @($AE::RootElement.FindAll($Sc::Descendants, $All) | ForEach-Object { "  [$($_.Current.Name -replace '\s+', ' ')] $($_.Current.ControlType.ProgrammaticName -replace 'ControlType\.', '') id=[$($_.Current.AutomationId)] off=$($_.Current.IsOffscreen)" })
            $no = Visible | Where-Object { $_.Current.ControlType -eq $CT::Button -and $_.Current.AutomationId -match 'Cancel' } | Select-Object -First 1
            if ($no -and (Press $no)) { $o += 'pressed No' } else { $o += 'no No button found' }
        }
        'no' { if ($no -and (Press $no)) { $o += 'pressed No' } else { $o += 'no No button found' } }
        'yes' { if ($yes -and (Press $yes)) { $o += 'pressed Yes' } else { $o += 'no Yes button found' } }
        'credentials' {
            # "More choices" opens CredentialsList; each account is a ListItem holding its name,
            # often scrolled off-screen. Pick the one for -AdminUser, then type the password only
            # if the account shown above the password box is that user (never any other account).
            $other = Visible | Where-Object { $_.Current.AutomationId -match 'Choose' } | Select-Object -First 1
            if ($other -and (Press $other)) { $o += 'opened more choices'; Start-Sleep 2 }
            $nameCond = New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $AdminUser)
            $item = @($AE::RootElement.FindAll($Sc::Descendants, (New-Object Windows.Automation.PropertyCondition($AE::ControlTypeProperty, $CT::ListItem))) |
                Where-Object { $_.FindFirst($Sc::Descendants, $nameCond) }) | Select-Object -First 1
            if (-not $item) { throw "no list item for $AdminUser" }
            $scroll = Pat $item ([Windows.Automation.ScrollItemPattern]); if ($scroll) { $scroll.ScrollIntoView() }
            $si = Pat $item ([Windows.Automation.SelectionItemPattern]); if ($si) { $si.Select() } else { [void](Press $item) }
            $o += 'admin item selected'; Start-Sleep 2
            $shown = @(Visible | Where-Object { $_.Current.AutomationId -eq 'StaticTextField_0' } | ForEach-Object { $_.Current.Name })
            $pw = Visible | Where-Object { $_.Current.ControlType -eq $CT::Edit -and $_.Current.IsPassword } | Select-Object -First 1
            $o += "accounts shown: $($shown.Count); first is the test admin: $($shown[0] -eq $AdminUser)"
            if (-not $pw -or $shown[0] -ne $AdminUser) {
                $no = Visible | Where-Object { $_.Current.AutomationId -eq 'CancelButton' } | Select-Object -First 1
                if ($no) { [void](Press $no) }; throw 'test admin not the selected account: pressed No, no password typed'
            }
            $secret = (Get-Content -Raw $PwFile).Trim(); Remove-Item -Force $PwFile
            $pw.SetFocus(); (Pat $pw ([Windows.Automation.ValuePattern])).SetValue($secret); $secret = $null; $o += 'password typed'
            $yes = Visible | Where-Object { $_.Current.AutomationId -eq 'OkButton' } | Select-Object -First 1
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
