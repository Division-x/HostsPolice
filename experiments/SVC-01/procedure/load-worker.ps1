# SVC-01 load worker: resolve one hosts name (GetAddrInfoW, AF_UNSPEC) $Count times, as fast as a
# 1 ms sleep allows; log successes and failures as two counts at the end.
param([string]$Name, [int]$Count, [string]$Out)
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class LoadR {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct AI { public int flags, family, socktype, protocol; public IntPtr addrlen; public string canon; public IntPtr addr, next; }
  [DllImport("ws2_32.dll", CharSet=CharSet.Unicode)] static extern int GetAddrInfoW(string n, string s, ref AI h, out IntPtr r);
  [DllImport("ws2_32.dll")] static extern void FreeAddrInfoW(IntPtr p);
  [DllImport("ws2_32.dll")] static extern int WSAStartup(ushort v, byte[] d);
  static LoadR() { WSAStartup(0x202, new byte[512]); }
  public static int Gai(string n) { AI h = new AI(); IntPtr r; int s = GetAddrInfoW(n, null, ref h, out r); if (r != IntPtr.Zero) FreeAddrInfoW(r); return s; }
}
'@
$ok = 0; $fail = 0; $t0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
for ($i = 0; $i -lt $Count; $i++) { if ([LoadR]::Gai($Name) -eq 0) { $ok++ } else { $fail++ }; Start-Sleep -Milliseconds 1 }
"$Name`t$ok`t$fail`t$t0`t$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())" | Set-Content $Out
