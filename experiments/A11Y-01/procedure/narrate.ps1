# A11Y-01: what Narrator says for the agent's windows. Runs in the console session (scheduled
# task, the console user's elevated token: Narrator's own windows are above a limited token), in ONE process so that no task start steals the foreground in between.
# The default render endpoint is muted for the whole run and its state restored at the end: the
# text comes from Narrator's speech recap (read through UI Automation), never from the speakers.
# Keys are sent only while an agent window (or Narrator's own recap window) is in front.
# Usage: narrate.ps1 -Mode discover|run -Agent <hostspd-agent.exe> -Name <fixture name> -Out <file>
param([string]$Mode, [string]$Agent = '', [string]$Name = '', [string]$Out)
$ErrorActionPreference = 'Stop'
"start" | Set-Content "$Out.started"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice d); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMMDevice { int Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IAudioEndpointVolume { int a(); int b(); int c(); int d(); int e(); int f(); int g(); int h(); int i(); int j(); int k(); int SetMute(bool m, IntPtr ctx); int GetMute(out bool m); }
public static class N {
  static IAudioEndpointVolume Vol() { var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice d; Marshal.ThrowExceptionForHR(en.GetDefaultAudioEndpoint(0, 1, out d));
    var iid = typeof(IAudioEndpointVolume).GUID; object o; Marshal.ThrowExceptionForHR(d.Activate(ref iid, 23, IntPtr.Zero, out o)); return (IAudioEndpointVolume)o; }
  public static bool GetMute() { bool m; Marshal.ThrowExceptionForHR(Vol().GetMute(out m)); return m; }
  public static void SetMute(bool m) { Marshal.ThrowExceptionForHR(Vol().SetMute(m, IntPtr.Zero)); }
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern void SwitchToThisWindow(IntPtr h, bool alt);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr x);
  // vk list pressed in order and released in reverse; 0x2D Insert (Narrator key) is extended.
  public static void Chord(byte[] vks) {
    foreach (var v in vks) keybd_event(v, 0, v == 0x2D || v == 0x24 || v == 0x25 || v == 0x26 || v == 0x27 || v == 0x28 ? 1u : 0u, UIntPtr.Zero);
    for (int i = vks.Length - 1; i >= 0; i--) keybd_event(vks[i], 0, (vks[i] == 0x2D || vks[i] == 0x24 || vks[i] == 0x25 || vks[i] == 0x26 || vks[i] == 0x27 || vks[i] == 0x28 ? 1u : 0u) | 2u, UIntPtr.Zero);
  }
  public static uint Pid(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }
}
"@
$log = New-Object Collections.Generic.List[string]
function L([string]$s) { $log.Add($s); $log | Set-Content -Encoding UTF8 $Out }
$U = [Windows.Automation.AutomationElement]; $TS = [Windows.Automation.TreeScope]
function Procs([string]$n) { @(Get-Process $n -ErrorAction SilentlyContinue | ForEach-Object { $_.Id }) }
function FgOwner { $p = [N]::Pid([N]::GetForegroundWindow()); (Get-Process -Id $p -ErrorAction SilentlyContinue).ProcessName }
function TopOf([int[]]$pids) { @($U::RootElement.FindAll($TS::Children, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $pids -contains $_.Current.ProcessId }) }
# Raw-view walk (XAML island content included), with names and values.
function Texts($e, [int]$d = 0) {
  $tw = [Windows.Automation.TreeWalker]::RawViewWalker; $c = $tw.GetFirstChild($e)
  while ($c -and $d -lt 12) {
    $v = $null; $val = if ($c.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$v)) { ' value=' + $v.Current.Value } else { '' }
    ('  ' * $d) + "$($c.Current.ControlType.ProgrammaticName -replace 'ControlType\.','')|$($c.Current.Name)$val"
    Texts $c ($d + 1); $c = $tw.GetNextSibling($c)
  }
}
# Keys go only to an agent window in front; otherwise the step stops and says so.
function Keys([string]$label, [object[]]$chords, [int]$ms = 900) {
  foreach ($c in $chords) {
    if ((FgOwner) -ne 'hostspd-agent') { L "  $label stopped: foreground is $(FgOwner)"; return }
    [N]::Chord([byte[]]$c); Start-Sleep -Milliseconds $ms
  }
}
# Narrator's speech recap (Narrator key + Alt + X): read every text it lists, then close it.
function Recap([string]$label) {
  $nar = Procs 'Narrator'
  $before = @(TopOf $nar | ForEach-Object { $_.Current.NativeWindowHandle })
  [N]::Chord([byte[]](0x2D, 0x12, 0x58)); $t = Get-Date; $w = $null
  do { Start-Sleep -Milliseconds 300; $w = TopOf $nar | Where-Object { $before -notcontains $_.Current.NativeWindowHandle } | Select-Object -First 1 } while (-not $w -and ((Get-Date) - $t).TotalSeconds -lt 6)
  if (-not $w) { L "RECAP ${label}: no recap window (Narrator windows: $((TopOf $nar | % { $_.Current.Name }) -join ';'))"; return }
  Start-Sleep -Seconds 3
  # The recap is one text box holding everything Narrator said since it started: log only what
  # is new since the previous recap.
  $ed = $w.FindFirst($TS::Descendants, (New-Object Windows.Automation.PropertyCondition($U::ControlTypeProperty, [Windows.Automation.ControlType]::Edit)))
  $v = $null; $all = if ($ed -and $ed.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$v)) { $v.Current.Value } else { '' }
  $new = if ($all.StartsWith($script:said)) { $all.Substring($script:said.Length) } else { $all }
  $script:said = $all
  L "RECAP $label window=$($w.Current.Name)"; foreach ($x in ($new -split "`r?`n" | Where-Object { $_.Trim() })) { L "  > $x" }
  $h = [IntPtr]$w.Current.NativeWindowHandle
  [N]::PostMessageW($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 600
}
function AgentWin([string]$pattern) { TopOf (Procs 'hostspd-agent') | Where-Object { $_.Current.Name -match $pattern } | Select-Object -First 1 }
function Front($w) { $h = [IntPtr]$w.Current.NativeWindowHandle; [N]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400
  if ([N]::GetForegroundWindow() -ne $h) { [N]::SwitchToThisWindow($h, $true); Start-Sleep -Milliseconds 700 } }
function CloseWin($w) { if ($w) { [N]::PostMessageW([IntPtr]$w.Current.NativeWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 600 } }
function WaitWin([string]$pattern) { $t = Get-Date; do { Start-Sleep -Milliseconds 300; $w = AgentWin $pattern } while (-not $w -and ((Get-Date) - $t).TotalSeconds -lt 8); $w }

if ($Mode -eq 'unmute') { if (-not (Procs 'Narrator')) { [N]::SetMute([bool]::Parse($Name)) }; L "audio muted: $([N]::GetMute()) narrator: $((Procs 'Narrator').Count)"; exit 0 }
$wasMuted = [N]::GetMute(); L "audio muted before: $wasMuted"
$startedNarrator = $false
$script:said = ''
try {
  [N]::SetMute($true); L "audio muted now: $([N]::GetMute())"
  if (-not (Procs 'Narrator')) { Start-Process "$env:windir\System32\Narrator.exe"; $startedNarrator = $true }
  $t = Get-Date; do { Start-Sleep -Milliseconds 500 } while (-not (Procs 'Narrator') -and ((Get-Date) - $t).TotalSeconds -lt 15)
  Start-Sleep -Seconds 6
  L "narrator pids: $((Procs 'Narrator') -join ',') started-here: $startedNarrator fg: $(FgOwner)"
  foreach ($w in TopOf (Procs 'Narrator')) { L "NARRATOR WINDOW|$($w.Current.Name)|$($w.Current.ClassName)"; foreach ($x in Texts $w | Select-Object -First 40) { L "  $x" } }
  # Narrator Home opens with Narrator and takes the foreground: minimize it (Narrator keeps running).
  foreach ($w in @($U::RootElement.FindAll($TS::Children, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match '^(Narrador|Narrator)$' })) {
    $wp = $null; if ($w.TryGetCurrentPattern([Windows.Automation.WindowPattern]::Pattern, [ref]$wp)) { $wp.SetWindowVisualState([Windows.Automation.WindowVisualState]::Minimized); L "narrator home minimized" } }
  Start-Sleep -Seconds 1
  if ($Mode -eq 'discover') { Recap 'discover' }
  if ($Mode -eq 'run') {
    $TAB = @(, [byte[]](0x09)); $DOWN = @(, [byte[]](0x28)); $SCAN = @(, [byte[]](0x2D, 0x20)); $TOP = @(, [byte[]](0x11, 0x24)); $UP = @(, [byte[]](0x26))  # Narrator key + Space: scan mode on/off
    # 1. Popup: a hosts-file detection shows the card; bring it in front, then Tab through it.
    try { [Net.Dns]::GetHostAddresses($Name) | Out-Null } catch { }
    $w = WaitWin 'Confirmed|Inferred|Confirmado|Inferido'
    if ($w) { L "POPUP shown: $($w.Current.Name)"; Front $w; Keys 'popup' ($TAB * 5); $b = (AgentWin 'Confirmed|Inferred|Confirmado|Inferido').FindFirst($TS::Descendants, (New-Object Windows.Automation.PropertyCondition($U::NameProperty, $(if ($w.Current.Name -match 'Confirmado|Inferido') { 'Silenciar' } else { 'Mute' }))))
      if ($b) { $b.SetFocus(); Start-Sleep -Seconds 2 }; Keys 'popup-scan' ($SCAN + $UP * 10 + $DOWN * 8 + $SCAN) 2500; Recap 'popup'; $w = AgentWin 'Confirmed|Inferred|Confirmado|Inferido'; if ($w) { Front $w; Keys 'popup-esc' @(, [byte[]](0x1B)) } } else { L "POPUP not shown" }
    Start-Sleep -Seconds 1
    # 2. Tray menu (a second start asks the running agent for it; the menu takes the focus).
    Start-Process -FilePath $Agent -ArgumentList '--show menu'; Start-Sleep -Seconds 2
    L "MENU fg: $(FgOwner)"; Keys 'menu' ($DOWN * 6); Recap 'menu'
    if ((FgOwner) -eq 'hostspd-agent') { [N]::Chord([byte[]](0x1B)) }; Start-Sleep -Seconds 1
    # 3. History window.
    Start-Process -FilePath $Agent; $w = WaitWin 'Recent detections|Detecciones recientes'
    if ($w) { L "HISTORY shown: $($w.Current.Name)"; Front $w; Keys 'history' ($TAB * 3); $b = $w.FindFirst($TS::Descendants, (New-Object Windows.Automation.PropertyCondition($U::NameProperty, $(if ($w.Current.Name -match 'Detecciones') { 'Borrar' } else { 'Clear' }))))
      if ($b) { $b.SetFocus(); Start-Sleep -Seconds 2 }; Keys 'history-scan' ($SCAN + $UP * 6 + $DOWN * 6 + $SCAN) 2500; Recap 'history'; CloseWin (AgentWin 'Recent detections|Detecciones recientes') } else { L "HISTORY not shown" }
    # 4. Settings window: Tab through every control, arrows inside the radio group.
    Start-Process -FilePath $Agent -ArgumentList '--show settings'; $w = WaitWin 'Settings|Ajustes'
    if ($w) { L "SETTINGS shown: $($w.Current.Name)"; Front $w; Keys 'settings' ($TAB * 7); Recap 'settings-tab'; CloseWin (AgentWin 'Settings|Ajustes') } else { L "SETTINGS not shown" }
  }
} catch { L "ERROR $_" }
finally {
  # Exit Narrator with its own toggle (Ctrl + Windows + Enter). The
  # audio is restored only once Narrator is gone; otherwise the driver kills it and restores it.
  if ($startedNarrator) { [N]::Chord([byte[]](0x11, 0x5B, 0x0D)); $t = Get-Date; do { Start-Sleep -Milliseconds 500 } while ((Procs 'Narrator') -and ((Get-Date) - $t).TotalSeconds -lt 10) }
  L "narrator left running: $((Procs 'Narrator').Count)"
  if (-not (Procs 'Narrator')) { [N]::SetMute($wasMuted); L "audio muted restored: $([N]::GetMute()) (was $wasMuted)" } else { L "RESTORE PENDING mute=$wasMuted" }
}
