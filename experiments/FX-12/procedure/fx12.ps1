# FX-12: can a least-privileged service identity consume Microsoft-Windows-DNS-Client in real
# time? Runs the PoC capture (`--service`) as a real service under each identity, with the same
# load, and records the counters or the exact error. Lab lock required. Restores everything.
param(
  [Parameter(Mandatory)][string]$Exe,   # poc-hostspd-monitor.exe built from this commit
  [Parameter(Mandatory)][string]$Out,   # output directory (created)
  [int]$Secs = 120,
  [string[]]$Only = @()                 # run only these variant letters (e.g. b, h)
)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$plu = (Get-LocalGroup -SID 'S-1-5-32-559').Name
# The binary lives where only Administrators/SYSTEM can write (variant a runs it as LocalSystem);
# the service identities get read/execute there, and write access only to $results.
$bin = Join-Path $Out 'bin'; $results = Join-Path $Out 'results'
New-Item -ItemType Directory -Force $bin, $results | Out-Null
Copy-Item $Exe "$bin\monitor.exe" -Force
icacls $bin /inheritance:r /grant '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-19:(OI)(CI)RX' | Out-Null
icacls $results /grant '*S-1-5-19:(OI)(CI)M' | Out-Null

# name, account, sid type, privilege list, add to Performance Log Users
$variants = @(
  @{ n = 'hostspd-fx12a'; acct = 'LocalSystem';                 sid = 'none';         privs = '';                        plu = $false },
  @{ n = 'hostspd-fx12b'; acct = 'NT AUTHORITY\LocalService';   sid = 'unrestricted'; privs = '';                        plu = $false },
  @{ n = 'hostspd-fx12c'; acct = 'NT AUTHORITY\LocalService';   sid = 'restricted';   privs = 'SeChangeNotifyPrivilege'; plu = $false },
  @{ n = 'hostspd-fx12d'; acct = 'NT AUTHORITY\LocalService';   sid = 'restricted';   privs = '';                        plu = $false },
  @{ n = 'hostspd-fx12e'; acct = 'NT SERVICE\hostspd-fx12e';    sid = 'unrestricted'; privs = '';                        plu = $false },
  @{ n = 'hostspd-fx12f'; acct = 'NT SERVICE\hostspd-fx12f';    sid = 'unrestricted'; privs = '';                        plu = $true  },
  @{ n = 'hostspd-fx12g'; acct = 'NT SERVICE\hostspd-fx12g';    sid = 'restricted';   privs = 'SeChangeNotifyPrivilege'; plu = $true  },
  @{ n = 'hostspd-fx12h'; acct = 'NT AUTHORITY\LocalService';   sid = 'unrestricted'; privs = 'SeChangeNotifyPrivilege'; plu = $false }
)
$Only = @($Only | ForEach-Object { $_ -split "," } | Where-Object { $_ })   # -File passes "b,h" as one string
if ($Only) { $variants = @($variants | Where-Object { $Only -contains $_.n.Substring($_.n.Length - 1) }) }

[IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n# hostspd FX-12`r`n192.0.2.120 fx12.hostspd.test`r`n", [Text.Encoding]::ASCII)
Start-Sleep 2; ipconfig /flushdns | Out-Null

foreach ($v in $variants) {
  $n = $v.n; $res = Join-Path $results "$n.txt"; Remove-Item $res -ErrorAction SilentlyContinue
  $bp = "`"$bin\monitor.exe`" --service --for $Secs --out `"$res`""
  sc.exe create $n binPath= $bp obj= $v.acct type= own start= demand | Out-Null
  if ($v.sid -ne 'none') { sc.exe sidtype $n $v.sid | Out-Null }
  if ($v.privs) { sc.exe privs $n $v.privs | Out-Null }
  $ssid = (New-Object Security.Principal.NTAccount("NT SERVICE\$n")).Translate([Security.Principal.SecurityIdentifier]).Value
  icacls $bin /grant "*${ssid}:(OI)(CI)RX" | Out-Null
  icacls $results /grant "*${ssid}:(OI)(CI)M" | Out-Null
  if ($v.plu) { Add-LocalGroupMember -Group $plu -Member "NT SERVICE\$n" }
  $cfg = (sc.exe qc $n) -join ' '; $sidt = (sc.exe qsidtype $n) -join ' '; $pv = (sc.exe qprivs $n) -join ' '
  $start = (sc.exe start $n) -join ' '
  Start-Sleep 3
  $sw = [Diagnostics.Stopwatch]::StartNew(); $lookups = 0; $errors = 0
  while ($sw.Elapsed.TotalSeconds -lt ($Secs - 10)) {
    try { [Net.Dns]::GetHostAddresses('fx12.hostspd.test') | Out-Null; $lookups++ } catch { $errors++ }
    Start-Sleep -Milliseconds 1000
  }
  $t = 0; while ($t -lt 60 -and (Get-Service $n).Status -ne 'Stopped') { Start-Sleep 2; $t += 2 }
  $exit = (Get-CimInstance Win32_Service -Filter "Name='$n'").ExitCode   # sc.exe output is localized
  $result = if (Test-Path $res) { (Get-Content $res -Raw).Trim() } else { 'no result file' }
  [ordered]@{ variant = $n; account = $v.acct; sid_type = $v.sid; privileges = $v.privs; plu = $v.plu;
    start = $start; win32_exit = $exit; lookups = $lookups; lookup_errors = $errors; result = $result;
    sc_qsidtype = $sidt; sc_qprivs = $pv } | ConvertTo-Json -Compress | Add-Content (Join-Path $Out 'results.jsonl')
  if ($v.plu) { Remove-LocalGroupMember -Group $plu -Member "NT SERVICE\$n" }
  sc.exe stop $n 2>&1 | Out-Null
  sc.exe delete $n | Out-Null
  logman stop hostspd-poc -ets 2>&1 | Out-Null
}

Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
Remove-Item $bin -Recurse -Force
$left = @(Get-Service 'hostspd-fx12*' -ErrorAction SilentlyContinue).Count
$pluLeft = @(Get-LocalGroupMember -Group $plu -ErrorAction SilentlyContinue).Count
$etw = @(logman query -ets | Select-String 'hostspd').Count
$hostsOk = (Get-FileHash $hosts).Hash -eq (Get-FileHash $backup).Hash
"services_left=$left plu_members=$pluLeft etw_sessions=$etw hosts_restored=$hostsOk" | Set-Content (Join-Path $Out 'restore.txt')
