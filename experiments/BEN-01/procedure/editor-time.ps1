# BEN-01: editor open time, in the console user's session (scheduled task, limited token).
# N times: start `hostspd-agent --show editor` (the running agent opens its editor), time until a
# visible window of the agent titled "... Hosts file" / "... Archivo hosts" exists (polled every
# 10 ms), close it with WM_CLOSE (no changes, so it closes), wait 3 s. Test harness only.
param([string]$Exe, [int]$N, [string]$Out)
trap { "error $_" | Add-Content $Out; exit 1 }
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class E {
  public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static IntPtr Find(uint pid) {
    IntPtr r = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      var s = new StringBuilder(256); GetWindowTextW(h, s, 256); var t = s.ToString();
      if (t.EndsWith("Hosts file") || t.EndsWith("Archivo hosts")) { r = h; return false; } return true; }, IntPtr.Zero);
    return r;
  }
}
"@
$me = (Get-Process -Id $PID).SessionId
$agent = Get-Process hostspd-agent | Where-Object SessionId -eq $me | Select-Object -First 1
if (-not $agent) { 'error no agent in this session' | Set-Content $Out; exit 1 }
if ([E]::Find([uint32]$agent.Id) -ne [IntPtr]::Zero) { 'error editor already open' | Set-Content $Out; exit 1 }
for ($i = 1; $i -le $N; $i++) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  Start-Process $Exe -ArgumentList '--show', 'editor'
  $h = [IntPtr]::Zero
  while ($h -eq [IntPtr]::Zero -and $sw.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 10; $h = [E]::Find([uint32]$agent.Id) }
  $ms = $sw.ElapsedMilliseconds
  if ($h -eq [IntPtr]::Zero) { "open $i timeout" | Add-Content $Out; continue }
  "open $i ms $ms" | Add-Content $Out
  Start-Sleep -Seconds 2; [void][E]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  $sw.Restart(); while ([E]::Find([uint32]$agent.Id) -ne [IntPtr]::Zero -and $sw.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 50 }
  if ([E]::Find([uint32]$agent.Id) -ne [IntPtr]::Zero) { "close $i failed" | Add-Content $Out; break }
  Start-Sleep -Seconds 3
}
