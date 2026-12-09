# hostspd lab battery: UI Automation probe for the agent GUI check (AGT-01, ADR-0017 rule 11).
# Run by battery.ps1 through a scheduled task in the interactive user's session (UI Automation
# does not cross sessions), with a limited token. Writes one result file; never touches windows
# other than the agent's. ASCII only (PowerShell 5.1).
#
#   agent-probe.ps1 -Mode alert|quiet|invoke|windows|quit -Arg <name, button or agent path> -Out <file>
#
#   alert   resolve Arg, wait up to 10 s for an agent card naming it; report its title, its
#           unnamed focusable controls, the process line and whether it took the foreground
#   quiet   resolve Arg, wait 4 s; report the agent's window titles (none expected)
#   invoke  invoke the agent button named Arg
#   windows the agent's window titles, and whether the taskbar shows a button for it
#   quit    start the agent at Arg again with --show menu (it asks the running one for its menu),
#           wait for the menu and invoke Quit. Done here, not in a later task: the menu closes
#           when it loses the foreground, as a tray menu should, and starting a task takes it
param([Parameter(Mandatory)][string]$Mode, [string]$Arg = '', [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
trap { "error $($_.Exception.Message)" | Set-Content $Out; exit 1 }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public static class ProbeW { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); }'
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
    default { $o += "error unknown mode $Mode" }
}
$o | Set-Content -Encoding UTF8 $Out
