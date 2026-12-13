# FX-02 / FX-04 discovery capture: hosts vs DNS vs collisions, cold and warm cache.
# Needs: lab lock held, ground-truth DNS server on 127.0.0.53 with NRPT rule for .hostspd.test.
# Restores hosts byte-exact and stops its own ETW session in `finally`.
param([Parameter(Mandatory)][string]$Out, [int]$Reps = 10)
$ErrorActionPreference = 'Stop'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$session = 'hostspd-fx02'
$guid = '{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts is not at baseline' }

$fixture = @"

# hostspd FX-02 fixture (synthetic, removed at end of run)
192.0.2.10 h4.hostspd.test
2001:db8::10 h6.hostspd.test
127.0.0.1 lo.hostspd.test
0.0.0.0 null.hostspd.test
:: null6.hostspd.test
192.0.2.30 c1.hostspd.test
2001:db8::30 c1.hostspd.test
192.0.2.40 c2.hostspd.test
2001:db8::40 c2.hostspd.test
"@
# name, type, expected source (ground truth design; the DNS log confirms the DNS side)
$scenarios = @(
  @('h4.hostspd.test','A','hosts'), @('h6.hostspd.test','AAAA','hosts'),
  @('lo.hostspd.test','A','hosts'), @('null.hostspd.test','A','hosts'), @('null6.hostspd.test','AAAA','hosts'),
  @('c1.hostspd.test','A','collision-same'), @('c1.hostspd.test','AAAA','collision-same'),
  @('c2.hostspd.test','A','collision-diff'),
  @('d4.hostspd.test','A','dns'), @('d6.hostspd.test','AAAA','dns'), @('nx.hostspd.test','A','nxdomain'),
  # negative controls: not in hosts, answered by other local sources or real DNS
  @('localhost','A','builtin-localhost'), @($env:COMPUTERNAME.ToLower(),'A','local-hostname'), @('www.example.com','A','dns-internet')
)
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
# Each stimulus runs in a runspace of this same process (same PID) with a timeout: run1 hung
# for 15 min inside Resolve-DnsName after the resolver had already answered (see README).
$rs = [runspacefactory]::CreateRunspace(); $rs.Open()
$body = {
  param($name, $type, $api)
  $t = if ($type -eq 'AAAA') { 28 } else { 1 }
  try {
    if ($api -eq 'DnsQuery_W-std') { [Stim]::Dq($name, $t, 0) }
    elseif ($api -eq 'DnsQuery_W-bypass') { [Stim]::Dq($name, $t, 8) }
    elseif ($api -eq 'gai-unspec') { [Stim]::Gai($name, 0) }
    elseif ($api -eq 'gai-family') { [Stim]::Gai($name, $(if ($t -eq 28) { 23 } else { 2 })) }
    elseif ($api -eq 'Resolve-DnsName') { (Resolve-DnsName $name -Type $type -ErrorAction Stop | ? { $_.IPAddress } | % IPAddress) -join ',' }
    else { ([System.Net.Dns]::GetHostAddresses($name) | % IPAddressToString) -join ',' }
  } catch { 'ERR:' + $_.Exception.Message.Split("`n")[0] }
}
function Stimulus($name, $type, $api, $phase, $src, $rep) {
  $t0 = [DateTime]::UtcNow
  $ps = [powershell]::Create(); $ps.Runspace = $script:rs
  [void]$ps.AddScript($body).AddArgument($name).AddArgument($type).AddArgument($api)
  $h = $ps.BeginInvoke()
  if ($h.AsyncWaitHandle.WaitOne(15000)) { $res = ($ps.EndInvoke($h) | Out-String).Trim(); $ps.Dispose() }
  else { $res = 'TIMEOUT'; $script:rs = [runspacefactory]::CreateRunspace(); $script:rs.Open() }  # abandon the hung one
  $stim.Add([ordered]@{ ts = $t0.ToString('o'); end = [DateTime]::UtcNow.ToString('o'); name = $name; type = $type;
    api = $api; phase = $phase; expected = $src; rep = $rep; pid = $PID; result = $res })
  Start-Sleep -Milliseconds 150
}

$etl = Join-Path $Out 'capture.etl'
try {
  Add-Content -LiteralPath $hosts -Value $fixture -Encoding ascii
  Start-Sleep 2
  logman start $session -p $guid 0xffffffffffffffff 0xff -o $etl -ets | Out-Null
  for ($r = 1; $r -le $Reps; $r++) {
    foreach ($s in $scenarios) {
      foreach ($api in 'Resolve-DnsName', 'GetHostAddresses', 'DnsQuery_W-std', 'DnsQuery_W-bypass', 'gai-unspec', 'gai-family') {
        ipconfig /flushdns | Out-Null; Start-Sleep -Milliseconds 300
        Stimulus $s[0] $s[1] $api 'cold' $s[2] $r
        Stimulus $s[0] $s[1] $api 'warm' $s[2] $r
      }
    }
  }
  # FX-04 P09: a DNS answer cached BEFORE the same name/IP is added to hosts.
  ipconfig /flushdns | Out-Null; Start-Sleep -Milliseconds 300
  Stimulus 'c3.hostspd.test' 'A' 'Resolve-DnsName' 'dns-before-hosts' 'dns' 0
  Add-Content -LiteralPath $hosts -Value '192.0.2.50 c3.hostspd.test' -Encoding ascii
  Start-Sleep 2
  Stimulus 'c3.hostspd.test' 'A' 'Resolve-DnsName' 'after-hosts-add' 'collision-same' 0
  Stimulus 'c3.hostspd.test' 'A' 'GetHostAddresses' 'after-hosts-add' 'collision-same' 0
  Stimulus 'c3.hostspd.test' 'A' 'gai-family' 'after-hosts-add' 'collision-same' 0
  Stimulus 'c3.hostspd.test' 'A' 'DnsQuery_W-std' 'after-hosts-add' 'collision-same' 0
}
finally {
  logman stop $session -ets | Out-Null
  Copy-Item -LiteralPath $backup -Destination $hosts -Force
  Clear-DnsClientCache
  $h = (Get-FileHash $hosts).Hash
  "hosts restored: $h match=$($h -eq $baseline)" | Tee-Object (Join-Path $Out 'restore.txt')
}
$stim | % { $_ | ConvertTo-Json -Compress } | Set-Content (Join-Path $Out 'stimuli.jsonl') -Encoding utf8

# Decode: every event, every payload field by name (from the provider manifest via TDH).
Get-WinEvent -Path $etl -Oldest | % {
  $x = [xml]$_.ToXml(); $d = [ordered]@{}
  foreach ($n in $x.Event.EventData.Data) { $d[$n.Name] = $n.'#text' }
  [ordered]@{ ts = $_.TimeCreated.ToUniversalTime().ToString('o'); id = $_.Id; v = $_.Version; pid = $_.ProcessId;
    tid = $_.ThreadId; act = "$($_.ActivityId)"; kw = '0x{0:x}' -f $_.Keywords; data = $d } | ConvertTo-Json -Compress -Depth 4
} | Set-Content (Join-Path $Out 'events.jsonl') -Encoding utf8
Get-FileHash $etl | % { "$($_.Hash)  capture.etl" } | Set-Content (Join-Path $Out 'etl.sha256')
