# AGT-02's probe plus the A11Y-01 `flags` mode. Runs in the interactive session (scheduled task,
# limited token). Never prints names to public output.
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
  $p = Get-Process hostspd-agent -ErrorAction SilentlyContinue | Select-Object -First 1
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
switch ($Mode) {
  'resolve' { $r = try { [Net.Dns]::GetHostAddresses($Arg) | Out-Null; 'ok' } catch { 'fail' }; $r | Set-Content $Out }
  'resolve4' { $r = (ping.exe -4 -n 1 -w 200 $Arg) -join ' '; ($r -match '192|0\.0\.0\.0') | Set-Content $Out }
  'linger' { [Net.Dns]::GetHostAddresses($Arg) | Out-Null; Start-Sleep 5; 'ok' | Set-Content $Out }
  'tray' {
    $tw = [Windows.Automation.AutomationElement]::RootElement.FindFirst([Windows.Automation.TreeScope]::Children, (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')))
    $all = $tw.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    $hit = @($all | Where-Object { $_.Current.Name -like 'hostspd*' })
    $btns = @($all | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button } | % { $_.Current.AutomationId + '/' + $_.Current.ClassName })
    $o = @("found=$($hit.Count)", "buttons=$($btns -join ';')")
    foreach ($h in $hit) { $o += "name=$($h.Current.Name) class=$($h.Current.ClassName)" }
    if ($Arg -eq 'invoke' -and $hit.Count -gt 0) { $hit[0].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); $o += 'invoked' }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'wins' {
    $p = (Get-Process hostspd-agent | Select -First 1).Id; $o = @()
    [W]::EnumWindows({ param($h, $l) $pp = 0; [W]::GetWindowThreadProcessId($h, [ref]$pp) | Out-Null
      if ($pp -eq $p) { $c = New-Object Text.StringBuilder 256; $t = New-Object Text.StringBuilder 256; [W]::GetClassNameW($h, $c, 256) | Out-Null; [W]::GetWindowTextW($h, $t, 256) | Out-Null
        $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
        $script:o += "h=$h vis=$([W]::IsWindowVisible($h)) style=0x$('{0:x}' -f [int64][W]::GetWindowLongPtrW($h,-16)) ex=0x$('{0:x}' -f [int64][W]::GetWindowLongPtrW($h,-20)) owner=$([W]::GetWindow($h,4)) class=$c title=$t rect=$($r.L),$($r.T),$($r.R),$($r.B)" }
      $true }, [IntPtr]::Zero) | Out-Null
    $script:o | Set-Content -Encoding UTF8 $Out
  }
  'focus' {
    $m = [Windows.UI.Shell.FocusSessionManager,Windows.UI.Shell,ContentType=WindowsRuntime]::GetDefault()
    if ($Arg -eq 'on') { $null = $m.TryStartFocusSession() } elseif ($Arg -eq 'off') { $m.DeactivateFocus() }
    "supported=$([Windows.UI.Shell.FocusSessionManager,Windows.UI.Shell,ContentType=WindowsRuntime]::IsSupported) active=$($m.IsFocusActive)" | Set-Content $Out
  }
  'esc' {
    # Keyboard check: focus the card's Dismiss button through UI Automation, and press Esc only
    # if the agent's card really is the foreground window (never into another window).
    Add-Type -AssemblyName System.Windows.Forms
    $w = AgentWindows | Where-Object { $_.Current.Name -match 'Confirmed|Inferred' } | Select-Object -First 1
    if (-not $w) { 'no card' | Set-Content $Out; break }
    $b = $w.FindFirst([Windows.Automation.TreeScope]::Descendants, (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, 'Dismiss')))
    $b.SetFocus(); Start-Sleep -Milliseconds 300
    $fg = [W]::GetForegroundWindow(); $h = [IntPtr]$w.Current.NativeWindowHandle
    if ($fg -ne $h) { "not foreground ($fg vs $h): no key sent" | Set-Content $Out; break }
    [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 500
    "esc sent; card still shown: $(@(AgentWindows | Where-Object { $_.Current.NativeWindowHandle -eq [int]$h }).Count -gt 0)" | Set-Content $Out
  }
  'uia' {
    $o = @("fg=$([W]::GetForegroundWindow())")
    foreach ($w in AgentWindows) { $o += "WINDOW|$($w.Current.Name)|hwnd=$($w.Current.NativeWindowHandle)"; $o += Dump $w 1 }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'invoke' {
    $done = 'not found'
    foreach ($w in AgentWindows) {
      $c = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Arg)
      $b = $w.FindFirst([Windows.Automation.TreeScope]::Descendants, $c)
      if ($b) { $b.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); $done = 'invoked'; break }
    }
    $done | Set-Content $Out
  }
  'settings' {
    # A second start asks the running agent for its settings window (in this process, so no task
    # start takes the foreground), then captures the agent's windows.
    Start-Process -FilePath $Arg -ArgumentList '--show settings'
    $t = Get-Date
    do { Start-Sleep -Milliseconds 250; $w = AgentWindows | Where-Object { $_.Current.Name -like '*Settings*' -or $_.Current.Name -like '*Ajustes*' } } while (-not $w -and ((Get-Date) - $t).TotalSeconds -lt 8)
    Start-Sleep -Milliseconds 600
    $o = @("fg=$([W]::GetForegroundWindow())")
    foreach ($w in AgentWindows) { $o += "WINDOW|$($w.Current.Name)|hwnd=$($w.Current.NativeWindowHandle)"; $o += Dump $w 1 }
    $o | Set-Content -Encoding UTF8 "$Out.txt"
    & $PSCommandPath -Mode capture -Out "$Out-cap"
  }
  'act' {
    # Arg: element name. Toggle, select or invoke it, whichever pattern it offers; report its state.
    $done = 'not found'
    foreach ($w in AgentWindows) {
      $b = $w.FindFirst([Windows.Automation.TreeScope]::Descendants, (New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $Arg)))
      if (-not $b) { continue }
      $pats = @($b.GetSupportedPatterns() | % { $_.ProgrammaticName }) -join ','
      $tp = $null; $sp = $null; $ip = $null
      if ($b.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$tp)) { $tp.Toggle(); $done = 'toggled' }
      elseif ($b.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$sp)) { $sp.Select(); $done = 'selected' }
      elseif ($b.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$ip)) { $ip.Invoke(); $done = 'invoked' }
      Start-Sleep -Milliseconds 400
      $done += " patterns=$pats"
      break
    }
    $o = @($done)
    foreach ($w in AgentWindows) {
      foreach ($e in $w.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
        $tp = $null; $sp = $null
        if ($e.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$tp)) { $o += "state|$($e.Current.Name)|$($tp.Current.ToggleState)" }
        elseif ($e.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$sp)) { $o += "state|$($e.Current.Name)|$($sp.Current.IsSelected)" }
      }
    }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'keys' {
    # Keyboard: keys go only to the agent's settings window, and only while it is the foreground
    # window. Arg: SendKeys sequence, one step per '|'. Reports the focused element after each.
    Add-Type -AssemblyName System.Windows.Forms
    $w = AgentWindows | Where-Object { $_.Current.Name -match 'Settings|Ajustes' } | Select-Object -First 1
    if (-not $w) { 'no settings window' | Set-Content $Out; break }
    $h = [IntPtr]$w.Current.NativeWindowHandle; $o = @()
    # This probe was just started, so Windows lets it hand the foreground to the agent's window.
    [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
    $f = [Windows.Automation.AutomationElement]::FocusedElement
    $o += "start -> $($f.Current.ControlType.ProgrammaticName)|$($f.Current.Name)"
    foreach ($k in $Arg -split '\|') {
      if ([W]::GetForegroundWindow() -ne $h) { $o += "not foreground: stopped before $k"; break }
      [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 350
      $f = [Windows.Automation.AutomationElement]::FocusedElement
      $o += "$k -> $($f.Current.ControlType.ProgrammaticName)|$($f.Current.Name)"
    }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'audio' {
    # F-18: audio sessions of the agent's process on the default render device (Core Audio).
    # Arg: a name to resolve first, so that a card (and its sound) is due.
    Add-Type @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice d); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMMDevice { int Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IAudioSessionManager2 { int a(); int b(); int GetSessionEnumerator(out IAudioSessionEnumerator e); }
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IAudioSessionEnumerator { int GetCount(out int n); int GetSession(int i, out IAudioSessionControl2 s); }
[Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IAudioSessionControl2 { int GetState(out int s); int a(); int b(); int c(); int d(); int e(); int f(); int g(); int h(); int i(); int j(); int GetProcessId(out uint pid); }
public static class Aud { public static string Sessions(uint pid) {
  var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice d; en.GetDefaultAudioEndpoint(0, 1, out d);
  var iid = typeof(IAudioSessionManager2).GUID; object o; d.Activate(ref iid, 23, IntPtr.Zero, out o);
  IAudioSessionEnumerator se; ((IAudioSessionManager2)o).GetSessionEnumerator(out se); int n; se.GetCount(out n); string r = "";
  for (int i = 0; i < n; i++) { IAudioSessionControl2 s; se.GetSession(i, out s); uint p; s.GetProcessId(out p); int st; s.GetState(out st); if (p == pid) r += "session state=" + st + ";"; }
  return r == "" ? "none" : r; } }
"@
    $p = (Get-Process hostspd-agent | Select-Object -First 1).Id
    $before = [Aud]::Sessions([uint32]$p)
    if ($Arg) { try { [Net.Dns]::GetHostAddresses($Arg) | Out-Null } catch { } }
    Start-Sleep -Milliseconds 1500
    "before $before" , "after $([Aud]::Sessions([uint32]$p))" | Set-Content $Out
  }
  'rects' {
    $o = @()
    foreach ($w in AgentWindows) { $o += "WINDOW|$($w.Current.Name)|$($w.Current.BoundingRectangle)"
      foreach ($e in $w.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) { $o += "$($e.Current.ControlType.ProgrammaticName)|$($e.Current.Name.Substring(0,[Math]::Min(20,$e.Current.Name.Length)))|$($e.Current.BoundingRectangle)" } }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'toasts' {
    # This user's toasts in the notification centre for the agent's AUMID. Arg: a name to resolve first.
    if ($Arg) { try { [Net.Dns]::GetHostAddresses($Arg) | Out-Null } catch { }; Start-Sleep -Seconds 3 }
    $null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    $h = @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('hostspd.agent'))
    $c = 0; foreach ($x in $h) { if ($Arg -and $x.Content.GetXml() -like "*$Arg*") { $c++ } }
    "toasts $($h.Count) matching $c" | Set-Content $Out
  }
  'flags' {
    # A11Y-01: content view and UIA flags of every element of the agent's windows.
    $o = @()
    foreach ($w in AgentWindows) {
      $o += "WINDOW|$($w.Current.Name)"; $tw = [Windows.Automation.TreeWalker]::ContentViewWalker; $k = $tw.GetFirstChild($w)
      while ($k) { $o += "  content-view|$($k.Current.ControlType.ProgrammaticName)|$($k.Current.Name)"; $k = $tw.GetNextSibling($k) }
      foreach ($e in $w.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
        $o += "  $($e.Current.ControlType.ProgrammaticName -replace 'ControlType\.','')|$($e.Current.Name)|content=$($e.Current.IsContentElement)|control=$($e.Current.IsControlElement)|offscreen=$($e.Current.IsOffscreen)|focusable=$($e.Current.IsKeyboardFocusable)"
      }
    }
    $o | Set-Content -Encoding UTF8 $Out
  }
  'capture' {
    $i = 0
    foreach ($w in AgentWindows) {
      $h = [IntPtr]$w.Current.NativeWindowHandle; $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
      $bmp = New-Object Drawing.Bitmap ([Math]::Max(1,$r.R - $r.L)), ([Math]::Max(1,$r.B - $r.T))
      $g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc(); [W]::PrintWindow($h, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
      $bmp.Save("$Out-$i.png"); $bmp.Dispose(); $i++
      "w$i rect=$($r.L),$($r.T),$($r.R),$($r.B) dpi=$([W]::GetDpiForWindow($h)) aware=$script:aware" | Add-Content "$Out.info"
    }
    "$i" | Set-Content "$Out.txt"
  }
}
