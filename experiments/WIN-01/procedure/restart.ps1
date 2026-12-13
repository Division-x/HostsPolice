# WIN-01: Dnscache restart through the harness (criterion 3). Hosts fixture h4; 30 AF_UNSPEC
# lookups, Dnscache killed as in FX-14 (the SCM restarts it under a new PID), 30 more lookups.
# Expected: detections continue after the restart (the harness re-resolves the PID from the SCM).
# Lab lock required (held by the caller). Restores hosts; the harness's session ends on its own.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts not at baseline' }
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class R {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct AI { public int flags, family, socktype, protocol; public IntPtr addrlen; public string canon; public IntPtr addr, next; }
  [DllImport("ws2_32.dll", CharSet=CharSet.Unicode)] static extern int GetAddrInfoW(string n, string s, ref AI h, out IntPtr r);
  [DllImport("ws2_32.dll")] static extern void FreeAddrInfoW(IntPtr p);
  [DllImport("ws2_32.dll")] static extern int WSAStartup(ushort v, byte[] d);
  static R() { WSAStartup(0x202, new byte[512]); }
  public static int Gai(string n) { AI h = new AI(); IntPtr r; int s = GetAddrInfoW(n, null, ref h, out r); if (r != IntPtr.Zero) FreeAddrInfoW(r); return s; }
}
'@
$stim = @()
function Burst($phase) { foreach ($i in 1..30) { $script:stim += "$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())`t$phase`t$([R]::Gai('h4.hostspd.test'))"; Start-Sleep -Milliseconds 200 } }
try {
  [IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd WIN-01 restart`r`n192.0.2.10 h4.hostspd.test`r`n", [Text.Encoding]::ASCII)
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  $mon = Start-Process "$Root\src\target\release\examples\console.exe" -ArgumentList '--for', '40', '--trace', "$Out\trace.tsv" -RedirectStandardOutput "$Out\monitor.out" -RedirectStandardError "$Out\monitor.err" -PassThru -WindowStyle Hidden
  Start-Sleep 3
  Burst 'before'
  $old = (Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId
  $shared = @(Get-CimInstance Win32_Service | Where-Object ProcessId -eq $old).Count
  if ($shared -ne 1) { throw "Dnscache shares its process ($shared services)" }
  $k = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  Stop-Process -Id $old -Force
  $t0 = Get-Date
  do { Start-Sleep -Milliseconds 200; $new = Get-CimInstance Win32_Service -Filter "Name='Dnscache'" } while (($new.State -ne 'Running' -or $new.ProcessId -eq $old) -and ((Get-Date) - $t0).TotalSeconds -lt 60)
  "kill_ms=$k old_pid=$old new_pid=$($new.ProcessId) state=$($new.State) after_ms=$([int]((Get-Date) - $t0).TotalMilliseconds)" | Set-Content "$Out\restart.txt"
  Start-Sleep 1
  Burst 'after'
  $mon.WaitForExit(60000) | Out-Null
} finally {
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  $stim | Set-Content "$Out\stimuli.tsv"
  "hosts_restored=$((Get-FileHash $hosts).Hash -eq $baseline) dnscache=$((Get-Service Dnscache).Status) sessions=$(@(logman query -ets | Select-String hostspd).Count)" | Set-Content "$Out\restore.txt"
  # Keep only the test name, resolver changes and loss; the full trace holds every process's names.
  if (Test-Path "$Out\trace.tsv") {
    Select-String -Path "$Out\trace.tsv" -Pattern "hostspd\.test|`tlost|`tresolver" | ForEach-Object { $_.Line } | Set-Content "$Out\trace-test.tsv"
    Remove-Item "$Out\trace.tsv"
  }
}
Get-Content "$Out\restart.txt", "$Out\restore.txt"
