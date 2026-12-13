# LAB-014 (from AGT-02's): runs in the interactive session (scheduled task, limited token).
param([string]$Mode, [string]$Arg = '', [string]$Out)
$ErrorActionPreference = 'Stop'
trap { "$_" | Set-Content "$Out.err"; exit 1 }
"start" | Set-Content "$Out.started"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder b, int n);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetThreadDpiAwarenessContext();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
"@
$script:aware = [W]::SetProcessDpiAwarenessContext([IntPtr](-4))
function AgentWindows {
  # This session's agent only: LAB-014 keeps the other user's agent running in its own session.
  $me = (Get-Process -Id $PID).SessionId
  $p = Get-Process hostspd-agent -ErrorAction SilentlyContinue | Where-Object SessionId -eq $me | Select-Object -First 1
  if (-not $p) { return @() }
  $c = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
  @([Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $c))
}
function Dump($e, $d) {
  $r = @()
  $kids = $e.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)
  foreach ($k in $kids) {
    $ct = $k.Current.ControlType.ProgrammaticName -replace 'ControlType\.',''
    $r += ('  ' * $d) + "$ct|$($k.Current.Name)|focusable=$($k.Current.IsKeyboardFocusable)|enabled=$($k.Current.IsEnabled)"
    $r += Dump $k ($d + 1)
  }
  $r
}
# <name> or <name>#<n>: the n-th (from 1) element with that name.
function Find([string]$name, $type) {
  $n = 1; if ($name -match '^(.*)#(\d+)$') { $name = $Matches[1]; $n = [int]$Matches[2] }
  foreach ($w in AgentWindows) {
    $c = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $name)
    foreach ($e in $w.FindAll([Windows.Automation.TreeScope]::Descendants, $c)) {
      if (-not $type -or $e.Current.ControlType -eq $type) { $n--; if ($n -eq 0) { return $e } }
    }
  }
  $null
}
switch ($Mode) {
  'uia' {
    $o = @("fg=$([W]::GetForegroundWindow())")
    foreach ($w in AgentWindows) { $o += "WINDOW|$($w.Current.Name)|hwnd=$($w.Current.NativeWindowHandle)"; $o += Dump $w 1 }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'act' {
    # Arg: element name. Toggle, select or invoke it, whichever pattern it offers.
    $b = Find $Arg $null; $done = 'not found'
    if ($b) {
      $tp = $null; $sp = $null; $ip = $null
      if ($b.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$tp)) { $tp.Toggle(); $done = 'toggled' }
      elseif ($b.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$ip)) { $ip.Invoke(); $done = 'invoked' }
      elseif ($b.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$sp)) { $sp.Select(); $done = 'selected' }
      else { $done = "no pattern: $(@($b.GetSupportedPatterns() | % { $_.ProgrammaticName }) -join ',')" }
    }
    Start-Sleep -Milliseconds 400
    $done | Set-Content $Out
  }
  'set' {
    # Arg: <edit name>=<text>: sets the value of the first edit with that name (the row being edited).
    $n, $v = $Arg -split '=', 2
    $e = Find $n ([Windows.Automation.ControlType]::Edit); $done = 'not found'
    if ($e) {
      $vp = $null
      if ($e.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$vp)) { $e.SetFocus(); $vp.SetValue($v); $done = "set: $($vp.Current.Value)" } else { $done = 'no value pattern' }
    }
    Start-Sleep -Milliseconds 400
    $done | Set-Content -Encoding UTF8 $Out
  }
  'front' {
    # Arg: window title regex. UAC shows its prompt only for the foreground window; otherwise it
    # flashes a taskbar shield (a detection card or a probe may have taken the foreground).
    $w = AgentWindows | Where-Object { $_.Current.Name -match $Arg } | Select-Object -First 1
    if (-not $w) { 'no such window' | Set-Content $Out; break }
    $h = [IntPtr]$w.Current.NativeWindowHandle
    $was = [W]::GetForegroundWindow(); $c = New-Object Text.StringBuilder 64; [W]::GetClassName($was, $c, 64) | Out-Null
    [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
    if ([W]::GetForegroundWindow() -ne $h) {
      # The foreground lock refuses a background process; a key event (Alt down/up) lifts it.
      [W]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [W]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
      [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
    }
    $wp = 0; [W]::GetWindowThreadProcessId($was, [ref]$wp) | Out-Null; $wn = (Get-Process -Id $wp -ErrorAction SilentlyContinue).Name
    if ([W]::GetForegroundWindow() -ne $h -and "$c" -eq 'Windows.UI.Core.CoreWindow') {
      # A shell surface (Start, search, a first-run flyout) keeps the foreground: Escape closes it.
      Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 600
      [W]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [W]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
      [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
    }
    "front $([W]::GetForegroundWindow() -eq $h) (was $c of $wn)" | Set-Content $Out
  }
  'keys' {
    # Arg: <window title regex>::<SendKeys steps separated by |>. Keys go only to that agent
    # window, and only while it is the foreground window.
    Add-Type -AssemblyName System.Windows.Forms
    $rx, $ks = $Arg -split '::', 2
    $w = AgentWindows | Where-Object { $_.Current.Name -match $rx } | Select-Object -First 1
    if (-not $w) { 'no such window' | Set-Content $Out; break }
    $h = [IntPtr]$w.Current.NativeWindowHandle; $o = @()
    [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
    foreach ($k in $ks -split '\|') {
      if ([W]::GetForegroundWindow() -ne $h) { $o += "not foreground: stopped before $k"; break }
      [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 350
      $f = [Windows.Automation.AutomationElement]::FocusedElement
      $o += "$k -> $($f.Current.ControlType.ProgrammaticName)|$($f.Current.Name)"
    }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'menu' {
    # A second start from this (foreground) process opens the running agent's tray menu; Arg:
    # an item to invoke. Reports the menu, then the agent's windows.
    $exe = (Get-Process hostspd-agent | Select-Object -First 1).Path
    Start-Process -FilePath $exe -ArgumentList '--show menu'; Start-Sleep -Milliseconds 1500
    $o = @(); foreach ($w in AgentWindows) { $o += "WINDOW|$($w.Current.Name)"; $o += Dump $w 1 }
    if ($Arg) { $b = Find $Arg $null; if ($b) { $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); $o += "invoked $Arg" } else { $o += "not found $Arg" }; Start-Sleep -Milliseconds 1500
      foreach ($w in AgentWindows) { $o += "AFTER|$($w.Current.Name)" } }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'resolve' {
    # Arg: a name, resolved as this user (the product never resolves; this is the test's client).
    $r = try { ([Net.Dns]::GetHostAddresses($Arg) | ForEach-Object { $_.ToString() }) -join ',' } catch { 'fail' }
    "addrs $r" | Set-Content $Out
  }
  'card' {
    # Arg: a name; waits up to 10 s for an agent window whose title holds it.
    $t = Get-Date; $w = $null
    do { Start-Sleep -Milliseconds 300; $w = AgentWindows | Where-Object { $_.Current.Name -like "*$Arg*" } | Select-Object -First 1 } while (-not $w -and ((Get-Date) - $t).TotalSeconds -lt 10)
    "card $(if ($w) { $w.Current.Name } else { 'none' })" | Set-Content -Encoding UTF8 $Out
  }
  'capture' {
    $i = 0
    foreach ($w in AgentWindows) {
      $h = [IntPtr]$w.Current.NativeWindowHandle; $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
      $bmp = New-Object Drawing.Bitmap ([Math]::Max(1,$r.R - $r.L)), ([Math]::Max(1,$r.B - $r.T))
      $g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc(); [W]::PrintWindow($h, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
      $bmp.Save("$Out-$i.png"); $bmp.Dispose(); $i++
      "w$i $($w.Current.Name) rect=$($r.L),$($r.T),$($r.R),$($r.B) dpi=$([W]::GetDpiForWindow($h))" | Add-Content -Encoding UTF8 "$Out.txt"
    }
    if ($i -eq 0) { 'no windows' | Set-Content "$Out.txt" }
  }
}
