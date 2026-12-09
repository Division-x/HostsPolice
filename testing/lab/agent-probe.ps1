# hostspd lab battery: UI Automation probe for the agent GUI check (AGT-01, AGT-02, ADR-0017 rule 11).
# Run by battery.ps1 through a scheduled task in the interactive user's session (UI Automation
# does not cross sessions), with a limited token. Writes one result file; never touches windows
# other than the agent's. ASCII only (PowerShell 5.1).
#
#   agent-probe.ps1 -Mode alert|quiet|invoke|windows|quit|settings|toasts -Arg <name, button or agent path> [-Act <names>] -Out <file>
#
#   alert   resolve Arg, wait up to 10 s for an agent card naming it; report its title, its
#           unnamed focusable controls, the process line and whether it took the foreground
#   quiet   resolve Arg, wait 4 s; report the agent's window titles (none expected)
#   invoke  invoke the agent button named Arg
#   windows the agent's window titles, and whether the taskbar shows a button for it
#   quit    start the agent at Arg again with --show menu (it asks the running one for its menu),
#           wait for the menu and invoke Quit. Done here, not in a later task: the menu closes
#           when it loses the foreground, as a tray menu should, and starting a task takes it
#   settings start the agent at Arg again with --show menu, invoke Settings... (AGT-02); report the
#           window title, controls without a name, the unreadable-settings banner and the states;
#           hand the window the foreground (this probe may: it was just started) and report which
#           controls Tab focuses (keys go only to that window, only while it is in front); then
#           toggle or select each control named in Act ('|'-separated) and report the states again
#   toasts  resolve Arg; report this user's toasts for the agent's AUMID (ADR-0022) that name it,
#           the first text line of the latest, and the agent's window titles
param([Parameter(Mandatory)][string]$Mode, [string]$Arg = '', [string]$Act = '', [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
trap { "error $($_.Exception.Message)" | Set-Content $Out; exit 1 }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public static class ProbeW { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }'
$AE = [Windows.Automation.AutomationElement]
$Scope = [Windows.Automation.TreeScope]

function Get-AgentWindows {
    $p = Get-Process hostspd-agent -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $p) { return @() }
    $c = New-Object Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $p.Id)
    @($AE::RootElement.FindAll($Scope::Children, $c) | Where-Object { $_.Current.Name })
}
function Get-Titles { @(Get-AgentWindows | ForEach-Object { $_.Current.Name }) -join ' | ' }
function Resolve-Name([string]$n) { try { [Net.Dns]::GetHostAddresses($n) | Out-Null } catch { } }
# Toggle and selection states of a window's controls: 'name=state;...'.
function Get-States($w) {
    $r = @()
    foreach ($e in $w.FindAll($Scope::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
        $tp = $null; $sp = $null
        if ($e.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$tp)) { $r += "$($e.Current.Name)=$($tp.Current.ToggleState)" }
        elseif ($e.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$sp)) { $r += "$($e.Current.Name)=$($sp.Current.IsSelected)" }
    }
    $r -join ';'
}

$o = @()
switch ($Mode) {
    'alert' {
        Resolve-Name $Arg
        $t = Get-Date; $w = $null
        do {
            Start-Sleep -Milliseconds 250
            $w = Get-AgentWindows | Where-Object { $_.Current.Name -like "*$Arg*" } | Select-Object -First 1
        } while (-not $w -and ((Get-Date) - $t).TotalSeconds -lt 10)
        if (-not $w) { $o += 'card none'; $o += "titles $(Get-Titles)"; break }
        $all = @($w.FindAll($Scope::Descendants, [Windows.Automation.Condition]::TrueCondition))
        $unnamed = @($all | Where-Object { $_.Current.IsKeyboardFocusable -and -not $_.Current.Name }).Count
        $self = (Get-Process -Id $PID).ProcessName + '.exe'
        $o += "card $($w.Current.Name)"
        $o += "unnamed $unnamed"
        $o += "process $(@($all | Where-Object { $_.Current.Name -eq $self }).Count -gt 0)"
        $o += "foreground $([ProbeW]::GetForegroundWindow() -eq [IntPtr]$w.Current.NativeWindowHandle)"
    }
    'quiet' {
        Resolve-Name $Arg
        Start-Sleep -Seconds 4
        $o += "titles $(Get-Titles)"
    }
    'invoke' {
        $done = $false
        foreach ($w in Get-AgentWindows) {
            $c = New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $Arg)
            $b = $w.FindFirst($Scope::Descendants, $c)
            if ($b) { $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); $done = $true; break }
        }
        Start-Sleep -Milliseconds 500
        $o += "invoked $done"
        $o += "titles $(Get-Titles)"
    }
    'windows' {
        $o += "titles $(Get-Titles)"
        $bar = $AE::RootElement.FindFirst($Scope::Children, (New-Object Windows.Automation.PropertyCondition($AE::ClassNameProperty, 'Shell_TrayWnd')))
        $btn = @($bar.FindAll($Scope::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like 'hostspd-agent*' }).Count
        $o += "taskbar $btn"
    }
    'quit' {
        Start-Process -FilePath $Arg -ArgumentList '--show menu'
        $t = Get-Date; $b = $null
        do {
            Start-Sleep -Milliseconds 200
            $c = New-Object Windows.Automation.PropertyCondition($AE::NameProperty, 'Quit')
            foreach ($w in Get-AgentWindows) { $b = $w.FindFirst($Scope::Descendants, $c); if ($b) { break } }
        } while (-not $b -and ((Get-Date) - $t).TotalSeconds -lt 8)
        if ($b) { $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
        $o += "invoked $([bool]$b)"
        $o += "titles $(Get-Titles)"
    }
    'settings' {
        Start-Process -FilePath $Arg -ArgumentList '--show menu'
        $item = 'Settings' + [char]0x2026
        $t = Get-Date; $b = $null
        do {
            Start-Sleep -Milliseconds 200
            $c = New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $item)
            foreach ($w in Get-AgentWindows) { $b = $w.FindFirst($Scope::Descendants, $c); if ($b) { break } }
        } while (-not $b -and ((Get-Date) - $t).TotalSeconds -lt 8)
        if (-not $b) { $o += 'window none'; $o += "titles $(Get-Titles)"; break }
        $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        $t = Get-Date; $w = $null
        do {
            Start-Sleep -Milliseconds 250
            $w = Get-AgentWindows | Where-Object { $_.Current.Name -like '*Settings' } | Select-Object -First 1
        } while (-not $w -and ((Get-Date) - $t).TotalSeconds -lt 8)
        if (-not $w) { $o += 'window none'; $o += "titles $(Get-Titles)"; break }
        Start-Sleep -Milliseconds 500
        $all = @($w.FindAll($Scope::Descendants, [Windows.Automation.Condition]::TrueCondition))
        $kinds = 'ControlType.Button', 'ControlType.RadioButton', 'ControlType.ComboBox', 'ControlType.CheckBox', 'ControlType.Edit'
        $o += "window $($w.Current.Name)"
        $o += "unnamed $(@($all | Where-Object { ($_.Current.IsKeyboardFocusable -or $kinds -contains $_.Current.ControlType.ProgrammaticName) -and -not $_.Current.Name }).Count)"
        $o += "banner $(@($all | Where-Object { $_.Current.Name -like 'Your settings could not be read*' }).Count -gt 0)"
        $o += "dnd $(@($all | Where-Object { $_.Current.Name -like '*cannot see Do Not Disturb*' }).Count -gt 0)"
        $o += "before $(Get-States $w)"
        # Keyboard first: acting through UI Automation moves the focus to the control acted on.
        Add-Type -AssemblyName System.Windows.Forms
        $h = [IntPtr]$w.Current.NativeWindowHandle
        [ProbeW]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
        $f = @([Windows.Automation.AutomationElement]::FocusedElement.Current.Name)
        foreach ($i in 1..5) {
            if ([ProbeW]::GetForegroundWindow() -ne $h) { $f += '(not in front: stopped)'; break }
            [Windows.Forms.SendKeys]::SendWait('{TAB}'); Start-Sleep -Milliseconds 300
            $f += [Windows.Automation.AutomationElement]::FocusedElement.Current.Name
        }
        $o += "tabs $($f -join ' > ')"
        foreach ($n in @($Act -split '\|' | Where-Object { $_ })) {
            $e = $w.FindFirst($Scope::Descendants, (New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $n)))
            $tp = $null; $sp = $null
            if (-not $e) { $o += "missing $n" }
            elseif ($e.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$tp)) { $tp.Toggle() }
            elseif ($e.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$sp)) { $sp.Select() }
            Start-Sleep -Milliseconds 400
        }
        $o += "after $(Get-States $w)"
    }
    'toasts' {
        if ($Arg) { Resolve-Name $Arg }
        $null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
        $t = Get-Date
        do {
            Start-Sleep -Milliseconds 500
            $h = @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('hostspd.agent'))
            $m = @($h | Where-Object { $Arg -and $_.Content.GetXml() -like "*$Arg*" })
        } while ($Arg -and $m.Count -eq 0 -and ((Get-Date) - $t).TotalSeconds -lt 8)
        $o += "toasts $($h.Count)"
        $o += "matching $($m.Count)"
        if ($m.Count -gt 0) { $o += "first $($m[-1].Content.GetElementsByTagName('text').Item(0).InnerText)" }
        $o += "titles $(Get-Titles)"
    }
    default { $o += "error unknown mode $Mode" }
}
$o | Set-Content -Encoding UTF8 $Out
