# INS-05 lab verbs, next to INS-04's ed.ps1 in the same work folder, run elevated over SSH with
# the lab lock held by run.sh. Test harness, not product code. ASCII only (PowerShell 5.1).
#   dialog tick|notick  in the console user's session: the setup dialog's checkbox set as asked,
#                       then Install (UI Automation)
#   entry               the machine's Active Setup entry for HostsPolice, if any
#   user <name>         that signed-in user's own Run value and Active Setup version
#   install-qn <msi>  msiexec /i <msi> AUTOSTART=1 /qn, then the entry
#   run-off <name>      removes that user's Run value, as the settings switch does when turned off
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\INS-04'
$As = 'SOFTWARE\Microsoft\Active Setup\Installed Components\{9D0A9865-5DAD-40FC-823D-5D215FE50F87}'
$Run = 'Software\Microsoft\Windows\CurrentVersion\Run'
$user = (Get-CimInstance Win32_ComputerSystem).UserName
function Hku([string]$name) { "Registry::HKEY_USERS\$((New-Object Security.Principal.NTAccount($name)).Translate([Security.Principal.SecurityIdentifier]).Value)" }
switch ($Cmd) {
  'dialog' {
    $c = @"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
`$AE = [Windows.Automation.AutomationElement]; `$o = @()
try {
  `$t = Get-Date; `$win = `$null
  do { Start-Sleep -Milliseconds 500; `$win = `$AE::RootElement.FindFirst([Windows.Automation.TreeScope]::Children, (New-Object Windows.Automation.PropertyCondition(`$AE::NameProperty, 'HostsPolice Setup'))) } while (-not `$win -and ((Get-Date) - `$t).TotalSeconds -lt 60)
  if (-not `$win) { throw 'no setup dialog' }
  `$all = `$win.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
  `$o += 'dialog: ' + ((`$all | ForEach-Object { '[' + `$_.Current.Name + '|' + (`$_.Current.ControlType.ProgrammaticName -replace 'ControlType\.', '') + '|' + ((`$_.GetSupportedPatterns() | ForEach-Object { `$_.ProgrammaticName -replace 'PatternIdentifiers\.Pattern', '' }) -join ',') + ']' }) -join ' ')
  # Windows Installer's controls show to UI Automation as bare panes, with no toggle or invoke,
  # and a task's process may not take the foreground (SetForegroundWindow refused). So, as a
  # user does: mouse clicks at the controls' centres. A click gives the dialog the foreground,
  # and UAC then prompts on the secure desktop. DPI-aware, so UIA's and the cursor's
  # coordinates are both physical pixels.
  Add-Type -Namespace K -Name M -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, System.UIntPtr e);'
  [void][K.M]::SetProcessDPIAware()
  function Click(`$name) {
    `$e = `$win.FindFirst([Windows.Automation.TreeScope]::Descendants, (New-Object Windows.Automation.PropertyCondition(`$AE::NameProperty, `$name)))
    `$r = `$e.Current.BoundingRectangle
    [void][K.M]::SetCursorPos([int](`$r.X + `$r.Width / 2), [int](`$r.Y + `$r.Height / 2)); Start-Sleep -Milliseconds 200
    [K.M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [K.M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
    'clicked [' + `$name + ']'
  }
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  `$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; `$bmp = New-Object Drawing.Bitmap `$b.Width, `$b.Height
  [Drawing.Graphics]::FromImage(`$bmp).CopyFromScreen(`$b.Location, [Drawing.Point]::Empty, `$b.Size); `$bmp.Save('$W\out\dialog.png')
  if ('$Arg' -eq 'tick') { `$o += Click 'Start HostsPolice at sign-in, for every user' }
  `$o += Click 'Install'
} catch { `$o += 'error ' + `$_.Exception.Message }
`$o | Set-Content '$W\out\dialog.txt'
"@
    Remove-Item "$W\out\dialog.txt" -ErrorAction SilentlyContinue
    $e = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))
    $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -EncodedCommand $e"
    $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName 'hostspd-ins04-dialog' -Action $a -Principal $p -Force | Out-Null
    Start-ScheduledTask 'hostspd-ins04-dialog'
    $t = Get-Date; do { Start-Sleep 1 } while (-not (Test-Path "$W\out\dialog.txt") -and ((Get-Date) - $t).TotalSeconds -lt 90)
    Unregister-ScheduledTask 'hostspd-ins04-dialog' -Confirm:$false
    Get-Content "$W\out\dialog.txt" -ErrorAction SilentlyContinue
  }
  'entry' {
    $k = Get-ItemProperty "HKLM:\$As" -ErrorAction SilentlyContinue
    if ($k) { "active setup entry: yes, Version=$($k.Version)"; "stub: $($k.StubPath)" } else { 'active setup entry: none' }
  }
  'user' {
    $h = Hku $Arg
    if (-not (Test-Path $h)) { "$Arg not signed in"; break }
    $r = (Get-ItemProperty "$h\$Run" -ErrorAction SilentlyContinue).'hostspd-agent'
    "$Arg run value: $(if ($r) { $r } else { 'none' })"
    "$Arg active setup version: $((Get-ItemProperty "$h\$As" -ErrorAction SilentlyContinue).Version)"
  }
  'install-qn' {
    $x = Start-Process msiexec -ArgumentList '/i', "`"$Arg`"", 'AUTOSTART=1', '/qn', '/norestart' -Wait -PassThru
    "msiexec exit $($x.ExitCode)"; & $PSCommandPath entry
  }
  'run-off' { Remove-ItemProperty "$(Hku $Arg)\$Run" -Name 'hostspd-agent' -ErrorAction SilentlyContinue; "run value removed: $(-not (Get-ItemProperty "$(Hku $Arg)\$Run" -ErrorAction SilentlyContinue).'hostspd-agent')" }
}
