# FX-11: OD-08 budget, end to end through the PoC monitor. Needs the LAB-003 server + NRPT rule.
# Negatives (must never be Confirmed):
#   N-nohosts : c1 is in hosts with the SAME address as DNS, but DnsQuery_W asks with
#               NO_HOSTS_FILE (0x40) / NO_HOSTS_FILE|BYPASS_CACHE (0x48): DNS answers, same name+IP.
#   N-toggle  : d4 put in hosts with its DNS address, resolved (positive), removed, resolved again
#               from DNS (negative, same name+IP, the monitor's hosts snapshot may still list it).
#   N-plain   : DNS-only / NXDOMAIN names, 4 APIs, cold and warm.
# Positives: h4 (hosts only) and c3 (hosts == DNS) on AF_UNSPEC and bypass paths; d4 in N-toggle.
# Then an idle window for CPU. Lab lock required.
param([Parameter(Mandatory)][string]$Out, [int]$NoHosts = 400, [int]$Toggle = 150, [int]$PlainReps = 63, [int]$PosReps = 100, [int]$IdleSec = 600,
      # WIN-01: the monitor binary and its ETW session (defaults: the PoC, as in runs 1-2).
      [string]$Exe = 'C:\AgentLab\Workspace\hostspd\POC-01\src\target\release\poc-hostspd-monitor.exe',
      [string]$Session = 'hostspd-poc', [string[]]$ExtraArgs = @(),
      # SVC-01: measure a monitor that is already running (the service); its output is its own.
      [int]$MonitorPid = 0)
$ErrorActionPreference = 'Stop'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$exe = $Exe
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts not at baseline' }
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class R {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct AI { public int flags, family, socktype, protocol; public IntPtr addrlen; public string canon; public IntPtr addr, next; }
  [DllImport("ws2_32.dll", CharSet=CharSet.Unicode)] static extern int GetAddrInfoW(string n, string s, ref AI h, out IntPtr r);
  [DllImport("ws2_32.dll")] static extern void FreeAddrInfoW(IntPtr p);
  [DllImport("ws2_32.dll")] static extern int WSAStartup(ushort v, byte[] d);
  [DllImport("dnsapi.dll", CharSet=CharSet.Unicode)] static extern int DnsQuery_W(string n, short t, int o, IntPtr x, out IntPtr r, IntPtr z);
  [DllImport("dnsapi.dll")] static extern void DnsRecordListFree(IntPtr p, int t);
  static R() { WSAStartup(0x202, new byte[512]); }
  public static int Gai(string n, int family) { AI h = new AI(); h.family = family; IntPtr r; int s = GetAddrInfoW(n, null, ref h, out r); if (r != IntPtr.Zero) FreeAddrInfoW(r); return s; }
  public static int Dq(string n, int opts) { IntPtr r; int s = DnsQuery_W(n, 1, opts, IntPtr.Zero, out r, IntPtr.Zero); if (r != IntPtr.Zero) DnsRecordListFree(r, 1); return s; }
}
'@
$base = [IO.File]::ReadAllText($backup)
$fixture = "`r`n# hostspd FX-11 fixture`r`n192.0.2.10 h4.hostspd.test`r`n192.0.2.30 c1.hostspd.test`r`n2001:db8::30 c1.hostspd.test`r`n192.0.2.50 c3.hostspd.test`r`n"
function SetHosts([bool]$withD4) { $t = $base + $fixture; if ($withD4) { $t += "192.0.2.20 d4.hostspd.test`r`n" }; [IO.File]::WriteAllText($hosts, $t, [Text.Encoding]::ASCII) }
$stim = [Collections.Generic.List[object]]::new()
function Stim($kind, $name, $api, $phase, [scriptblock]$call) {
  if ($phase -eq 'cold') { ipconfig /flushdns | Out-Null }
  $t0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $rc = & $call
  $stim.Add([ordered]@{ ms = $t0; kind = $kind; name = $name; api = $api; phase = $phase; rc = $rc })
  Start-Sleep -Milliseconds 120
}
$apis = [ordered]@{
  'gai-unspec' = { param($n) [R]::Gai($n, 0) }
  'gai-inet'   = { param($n) [R]::Gai($n, 2) }
  'dq-std'     = { param($n) [R]::Dq($n, 0) }
  'dq-bypass'  = { param($n) [R]::Dq($n, 8) }
}
$mon = $null
try {
  SetHosts $false; Start-Sleep 2; ipconfig /flushdns | Out-Null
  if ($MonitorPid) { $mon = Get-Process -Id $MonitorPid } else {
  $mon = Start-Process $exe -ArgumentList (@('--console', '--for', '7200') + $ExtraArgs) -RedirectStandardOutput "$Out\monitor.out" -RedirectStandardError "$Out\monitor.err" -PassThru -WindowStyle Hidden }
  Start-Sleep 3
  # N-nohosts: same name + same IP answered by DNS while hosts has it
  for ($i = 0; $i -lt $NoHosts; $i++) {
    $o = if ($i % 4 -eq 3) { 0x40 } else { 0x48 }
    Stim 'neg-collision-nohosts' 'c1.hostspd.test' ('dq-0x{0:x}' -f $o) 'na' { [R]::Dq('c1.hostspd.test', $o) }
  }
  # N-plain
  for ($r = 0; $r -lt $PlainReps; $r++) {
    foreach ($n in 'd6.hostspd.test', 'c2.hostspd.test', "nx$r.hostspd.test") {
      foreach ($a in $apis.Keys) { foreach ($ph in 'cold', 'warm') { Stim 'neg-plain' $n $a $ph { & $apis[$a] $n } } }
    }
  }
  # Positives
  for ($r = 0; $r -lt $PosReps; $r++) {
    foreach ($n in 'h4.hostspd.test', 'c3.hostspd.test') {
      foreach ($a in 'gai-unspec', 'dq-bypass') { Stim 'pos' $n $a 'na' { & $apis[$a] $n } }
    }
  }
  # N-toggle: positive with d4 in hosts, negative right after removing it (same name, same IP)
  for ($i = 0; $i -lt $Toggle; $i++) {
    SetHosts $true; Start-Sleep -Milliseconds 300
    Stim 'pos-toggle' 'd4.hostspd.test' 'gai-unspec' 'na' { [R]::Gai('d4.hostspd.test', 0) }
    SetHosts $false; Start-Sleep -Milliseconds 300
    Stim 'neg-collision-toggle' 'd4.hostspd.test' 'gai-unspec' 'na' { [R]::Gai('d4.hostspd.test', 0) }
    Start-Sleep -Milliseconds 700   # keep consecutive d4 stimuli apart for line attribution
  }
  Start-Sleep 3
  $cpuA = (Get-Process -Id $mon.Id).TotalProcessorTime.TotalMilliseconds
  $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep $IdleSec
  $p = Get-Process -Id $mon.Id
  [ordered]@{ idle_s = [Math]::Round($t.Elapsed.TotalSeconds, 1); cpu_ms = [int]($p.TotalProcessorTime.TotalMilliseconds - $cpuA); ws_mb = [Math]::Round($p.WorkingSet64 / 1MB, 1); handles = $p.HandleCount } | ConvertTo-Json -Compress | Set-Content "$Out\idle.json"
}
finally {
  if ($mon -and -not $MonitorPid) {
    Stop-Process -Id $mon.Id -Force -ErrorAction SilentlyContinue
    logman stop $Session -ets 2>&1 | Out-Null
  }
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  "hosts restored match=$((Get-FileHash $hosts).Hash -eq $baseline)" | Tee-Object "$Out\restore.txt"
  $stim | % { $_ | ConvertTo-Json -Compress } | Set-Content "$Out\stimuli.jsonl" -Encoding utf8
}
