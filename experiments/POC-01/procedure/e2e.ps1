# POC-01 end-to-end check: run the PoC monitor headless, drive stimuli, record its output.
# Needs: lab lock, ground-truth DNS server + NRPT rule (LAB-003), monitor built at -Exe.
param([Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Exe, [int]$Reps = 5)
$ErrorActionPreference = 'Stop'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts is not at baseline' }
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class Stim {
  [DllImport("dnsapi.dll", CharSet=CharSet.Unicode)] static extern int DnsQuery_W(string n, ushort t, uint o, IntPtr x, out IntPtr r, IntPtr res);
  [DllImport("dnsapi.dll")] static extern void DnsRecordListFree(IntPtr p, int t);
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct AI { public int flags, family, socktype, protocol; public IntPtr addrlen; public string canon; public IntPtr addr, next; }
  [DllImport("ws2_32.dll", CharSet=CharSet.Unicode)] static extern int GetAddrInfoW(string n, string s, ref AI h, out IntPtr r);
  [DllImport("ws2_32.dll")] static extern void FreeAddrInfoW(IntPtr p);
  [DllImport("ws2_32.dll")] static extern int WSAStartup(ushort v, byte[] d);
  public static string Dq(string n, ushort t, uint o) { IntPtr r; int s = DnsQuery_W(n, t, o, IntPtr.Zero, out r, IntPtr.Zero); if (r != IntPtr.Zero) DnsRecordListFree(r, 1); return "status=" + s; }
  public static string Gai(string n, int fam) { WSAStartup(0x202, new byte[512]); AI h = new AI(); h.family = fam; IntPtr r; int s = GetAddrInfoW(n, null, ref h, out r); int c = 0;
    for (IntPtr p = r; p != IntPtr.Zero; p = ((AI)Marshal.PtrToStructure(p, typeof(AI))).next) c++; if (r != IntPtr.Zero) FreeAddrInfoW(r); return "status=" + s + " n=" + c; }
}
'@
$stim = [Collections.Generic.List[object]]::new()
function S($name, $type, $api, $expected) {
  $t = if ($type -eq 'AAAA') { 28 } else { 1 }
  $t0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $r = switch ($api) {
    'gai-unspec' { [Stim]::Gai($name, 0) }
    'gai-family' { [Stim]::Gai($name, $(if ($t -eq 28) { 23 } else { 2 })) }
    'DnsQuery_W-std' { [Stim]::Dq($name, $t, 0) }
    'DnsQuery_W-bypass' { [Stim]::Dq($name, $t, 8) }
  }
  $stim.Add([ordered]@{ ms = $t0; name = $name; type = $type; api = $api; expected = $expected; result = $r })
  Start-Sleep -Milliseconds 400   # > PENDING_MS so Inferred lines land before the next stimulus
}
$mon = $null
try {
  Add-Content -LiteralPath $hosts -Encoding ascii -Value @"

# hostspd POC-01 fixture (synthetic, removed at end of run)
192.0.2.10 h4.hostspd.test
2001:db8::10 h6.hostspd.test
192.0.2.30 c1.hostspd.test
2001:db8::30 c1.hostspd.test
"@
  Start-Sleep 2
  $mon = Start-Process -FilePath $Exe -ArgumentList '--console' -PassThru -WindowStyle Hidden `
    -RedirectStandardOutput (Join-Path $Out 'monitor.out') -RedirectStandardError (Join-Path $Out 'monitor.err')
  Start-Sleep 3
  for ($r = 1; $r -le $Reps; $r++) {
    Clear-DnsClientCache; Start-Sleep -Milliseconds 300
    foreach ($api in 'gai-unspec', 'gai-family', 'DnsQuery_W-std', 'DnsQuery_W-bypass') {
      S 'h4.hostspd.test' 'A' $api 'hosts'
      S 'h6.hostspd.test' 'AAAA' $api 'hosts'
      S 'c1.hostspd.test' 'A' $api 'hosts (DNS has same name+IP)'
      S 'd4.hostspd.test' 'A' $api 'dns'            # first: cold (wire)
      S 'd4.hostspd.test' 'A' $api 'dns (warm cache)'
      S 'nx.hostspd.test' 'A' $api 'nxdomain'
      S 'www.example.com' 'A' $api 'dns-internet'
    }
  }
  # P09: DNS answer cached, then the same name+IP added to hosts.
  Clear-DnsClientCache; Start-Sleep -Milliseconds 300
  S 'c3.hostspd.test' 'A' 'gai-unspec' 'dns (before hosts add)'
  Add-Content -LiteralPath $hosts -Value '192.0.2.50 c3.hostspd.test' -Encoding ascii
  Start-Sleep 3
  S 'c3.hostspd.test' 'A' 'gai-unspec' 'hosts (after add, DNS had it cached)'
  S 'c3.hostspd.test' 'A' 'gai-family' 'hosts (after add, DNS had it cached)'
  Start-Sleep 2
}
finally {
  if ($mon) { Stop-Process -Id $mon.Id -Force -ErrorAction SilentlyContinue }
  logman stop hostspd-poc -ets 2>&1 | Out-Null   # killed process cannot stop its own session
  Copy-Item -LiteralPath $backup -Destination $hosts -Force
  Clear-DnsClientCache
  $h = (Get-FileHash $hosts).Hash
  "hosts restored: $h match=$($h -eq $baseline)" | Tee-Object (Join-Path $Out 'restore.txt')
  "hostspd sessions left: $((logman query -ets | Select-String 'hostspd').Count)" | Tee-Object -Append (Join-Path $Out 'restore.txt')
}
$stim | % { $_ | ConvertTo-Json -Compress } | Set-Content (Join-Path $Out 'stimuli.jsonl') -Encoding utf8
