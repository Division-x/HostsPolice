# FX-08: passivity under load. Latency with monitor off/on (alternating blocks), burst load with
# recall/drops/ETW loss/CPU/memory, and resolution errors when the monitor is killed mid-burst.
# Needs the LAB-003 server + NRPT rule (d4.hostspd.test). Lab lock required.
param([Parameter(Mandatory)][string]$Out, [int]$N = 2000, [int]$Blocks = 3, [int]$Threads = 8, [int]$BurstSec = 15)
$ErrorActionPreference = 'Stop'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$exe = 'C:\ProgramData\hostspd-poc\poc-hostspd-monitor.exe'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts not at baseline' }
Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Bench {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct AI { public int flags, family, socktype, protocol; public IntPtr addrlen; public string canon; public IntPtr addr, next; }
  [DllImport("ws2_32.dll", CharSet=CharSet.Unicode)] static extern int GetAddrInfoW(string n, string s, ref AI h, out IntPtr r);
  [DllImport("ws2_32.dll")] static extern void FreeAddrInfoW(IntPtr p);
  [DllImport("ws2_32.dll")] static extern int WSAStartup(ushort v, byte[] d);
  static Bench() { WSAStartup(0x202, new byte[512]); }
  public static int Once(string n) { AI h = new AI(); IntPtr r; int s = GetAddrInfoW(n, null, ref h, out r); if (r != IntPtr.Zero) FreeAddrInfoW(r); return s; }
  // Microseconds per call.
  public static double[] Lat(string n, int count) { var a = new double[count]; var sw = new Stopwatch();
    for (int i = 0; i < count; i++) { sw.Restart(); Once(n); sw.Stop(); a[i] = sw.Elapsed.TotalMilliseconds * 1000; } return a; }
  // Returns {calls on hosts name, calls on dns name, errors}.
  public static long[] Burst(string hostsName, string dnsName, int threads, int ms) {
    long h = 0, d = 0, e = 0; var until = DateTime.UtcNow.AddMilliseconds(ms); var ts = new Thread[threads];
    for (int t = 0; t < threads; t++) { int k = t; ts[t] = new Thread(() => { long lh = 0, ld = 0, le = 0;
      while (DateTime.UtcNow < until) { bool useHosts = ((lh + ld) % 2 == 0); int s = Once(useHosts ? hostsName : dnsName); if (s != 0) le++; if (useHosts) lh++; else ld++; }
      Interlocked.Add(ref h, lh); Interlocked.Add(ref d, ld); Interlocked.Add(ref e, le); }); ts[t].Start(); }
    foreach (var t in ts) t.Join(); return new long[] { h, d, e }; }
  // One thread, `rate` calls/s alternating hosts/DNS names, for `ms`. Returns {hosts calls, errors}.
  public static long[] Paced(string hostsName, string dnsName, int rate, int ms) {
    long h = 0, e = 0; var sw = Stopwatch.StartNew(); long i = 0;
    while (sw.ElapsedMilliseconds < ms) { if (i * 1000 / rate > sw.ElapsedMilliseconds) { Thread.Sleep(1); continue; }
      bool useHosts = (i % 2 == 0); if (Once(useHosts ? hostsName : dnsName) != 0) e++; if (useHosts) h++; i++; }
    return new long[] { h, e }; }
}
'@
function Pct($a, $p) { $s = $a | Sort-Object; $s[[int][Math]::Floor(($s.Count - 1) * $p)] }
function StartMon($tag, $secs) {
  Start-Process $exe -ArgumentList '--console', '--for', "$secs" -RedirectStandardOutput "$Out\mon-$tag.out" -RedirectStandardError "$Out\mon-$tag.err" -PassThru -WindowStyle Hidden
}
$res = [Collections.Generic.List[object]]::new()
try {
  Add-Content -LiteralPath $hosts -Value "`r`n127.0.0.1 load-h.hostspd.test" -Encoding ascii
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  [Bench]::Once('d4.hostspd.test') | Out-Null; [Bench]::Once('load-h.hostspd.test') | Out-Null   # warm
  # 1) latency, alternating off/on blocks
  for ($b = 1; $b -le $Blocks; $b++) {
    foreach ($state in 'off', 'on') {
      $m = $null; if ($state -eq 'on') { $m = StartMon "lat$b" 120; Start-Sleep 3 }
      foreach ($nm in 'load-h.hostspd.test', 'd4.hostspd.test') {
        $a = [Bench]::Lat($nm, $N)
        $res.Add([ordered]@{ test = 'latency'; block = $b; monitor = $state; name = $nm; n = $N; p50_us = (Pct $a 0.5); p95_us = (Pct $a 0.95); p99_us = (Pct $a 0.99); mean_us = ($a | Measure-Object -Average).Average })
      }
      if ($m) { Stop-Process -Id $m.Id -Force; logman stop hostspd-poc -ets 2>&1 | Out-Null; Start-Sleep 1 }
    }
  }
  # 2) burst with monitor on (clean exit after the burst so it prints its counters)
  $m = StartMon 'burst' ($BurstSec + 12); Start-Sleep 3
  $cpu0 = (Get-Process -Id $m.Id).TotalProcessorTime.TotalMilliseconds
  $job = [Bench]::Burst('load-h.hostspd.test', 'd4.hostspd.test', $Threads, $BurstSec * 1000)
  $proc = Get-Process -Id $m.Id
  $lm = (logman query hostspd-poc -ets) -join "`n"
  $etw = Get-CimInstance Win32_PerfRawData_Counters_EventTracingforWindowsSession | ? Name -eq 'hostspd-poc'
  $res.Add([ordered]@{ test = 'burst'; threads = $Threads; seconds = $BurstSec; hosts_calls = $job[0]; dns_calls = $job[1]; errors = $job[2];
    monitor_cpu_ms = [int]($proc.TotalProcessorTime.TotalMilliseconds - $cpu0); monitor_ws_mb = [Math]::Round($proc.WorkingSet64 / 1MB, 1); monitor_private_mb = [Math]::Round($proc.PrivateMemorySize64 / 1MB, 1); etw_events_lost = $etw.EventsLost })
  Set-Content "$Out\logman-during-burst.txt" $lm
  $m.WaitForExit(60000) | Out-Null
  $res.Add([ordered]@{ test = 'burst-reported'; lines = ((Get-Content "$Out\mon-burst.out" | ? { $_ -match 'load-h.hostspd.test' }).Count) })
  # 2b) realistic paced load: does anything get lost below saturation?
  foreach ($rate in 100, 1000) {
    $m = StartMon "paced$rate" 35; Start-Sleep 3
    $before = (Get-CimInstance Win32_PerfRawData_Counters_EventTracingforWindowsSession | ? Name -eq 'hostspd-poc').EventsLost
    $pj = [Bench]::Paced('load-h.hostspd.test', 'd4.hostspd.test', $rate, 20000)
    $after = (Get-CimInstance Win32_PerfRawData_Counters_EventTracingforWindowsSession | ? Name -eq 'hostspd-poc').EventsLost
    $m.WaitForExit(60000) | Out-Null
    $res.Add([ordered]@{ test = 'paced'; rate_per_s = $rate; hosts_calls = $pj[0]; errors = $pj[1]; etw_events_lost = ($after - $before);
      reported = ((Get-Content "$Out\mon-paced$rate.out" | ? { $_ -match 'load-h.hostspd.test' }).Count); monitor = ((Get-Content "$Out\mon-paced$rate.err") -join ' ') })
  }
  # 3) baseline burst without monitor, then monitor killed in the middle of a burst
  $j0 = [Bench]::Burst('load-h.hostspd.test', 'd4.hostspd.test', $Threads, $BurstSec * 1000)
  $res.Add([ordered]@{ test = 'burst-no-monitor'; hosts_calls = $j0[0]; dns_calls = $j0[1]; errors = $j0[2] })
  $m = StartMon 'kill' 120; Start-Sleep 3
  $killer = Start-Job -ScriptBlock { param($id, $s) Start-Sleep $s; Stop-Process -Id $id -Force } -ArgumentList $m.Id, ([int]($BurstSec / 2))
  $jk = [Bench]::Burst('load-h.hostspd.test', 'd4.hostspd.test', $Threads, $BurstSec * 1000)
  Receive-Job $killer -Wait | Out-Null
  $res.Add([ordered]@{ test = 'burst-monitor-killed-midway'; hosts_calls = $jk[0]; dns_calls = $jk[1]; errors = $jk[2] })
}
finally {
  Get-Process poc-hostspd-monitor -ErrorAction SilentlyContinue | ? SessionId -eq 0 | Stop-Process -Force
  logman stop hostspd-poc -ets 2>&1 | Out-Null
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  "hosts restored match=$((Get-FileHash $hosts).Hash -eq $baseline)" | Tee-Object "$Out\restore.txt"
}
$res | % { $_ | ConvertTo-Json -Compress } | Set-Content "$Out\results.jsonl" -Encoding utf8
Get-Content "$Out\results.jsonl"
Get-Content "$Out\mon-burst.err"
