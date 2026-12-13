# FX-09: client coverage. Each client resolves its own hosts name (-> 127.0.0.1) 3 times while the
# PoC monitor runs (--console) and a DNS-Client ETW capture records the request shape. Lock required.
param([Parameter(Mandatory)][string]$Out, [int]$Reps = 3)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$exe = 'C:\ProgramData\hostspd-poc\poc-hostspd-monitor.exe'
$py = 'C:\AgentLab\Tools\python\cpython-3.14.10-windows-x86_64-none\python.exe'
$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
$ff = 'C:\Program Files\Mozilla Firefox\firefox.exe'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts not at baseline' }
$tmp = Join-Path $Out 'profiles'; New-Item -ItemType Directory -Force $tmp | Out-Null
$clients = [ordered]@{
  'curl'      = { param($n) curl.exe -s -m 2 "http://${n}:9/" | Out-Null }
  'ping'      = { param($n) ping.exe -n 1 -w 300 $n | Out-Null }
  'ping4'     = { param($n) ping.exe -4 -n 1 -w 300 $n | Out-Null }
  'pygai'     = { param($n) & $py -c "import socket; socket.getaddrinfo('$n', 80)" }
  'pyghbn'    = { param($n) & $py -c "import socket; socket.gethostbyname('$n')" }
  'node'      = { param($n) node -e "require('dns').lookup('$n', () => {})" }
  'ps5iwr'    = { param($n) try { Invoke-WebRequest "http://${n}:9/" -TimeoutSec 2 -UseBasicParsing | Out-Null } catch {} }
  'nslookup'  = { param($n) nslookup.exe $n 2>&1 | Out-Null }
  'edge'      = { param($n) $p = Start-Process $edge -ArgumentList '--headless=new','--disable-gpu','--no-first-run',"--user-data-dir=$tmp\edge",'--dump-dom',"http://${n}:9/" -PassThru -WindowStyle Hidden; if (-not $p.WaitForExit(15000)) { $p.Kill() } }
  'chrome'    = { param($n) $p = Start-Process $chrome -ArgumentList '--headless=new','--disable-gpu','--no-first-run',"--user-data-dir=$tmp\chrome",'--dump-dom',"http://${n}:9/" -PassThru -WindowStyle Hidden; if (-not $p.WaitForExit(15000)) { $p.Kill() } }
  'firefox'   = { param($n) $p = Start-Process $ff -ArgumentList '--headless','--no-remote','-profile',"$tmp\ff",'--screenshot',"$tmp\ff.png","http://${n}:9/" -PassThru -WindowStyle Hidden; if (-not $p.WaitForExit(20000)) { $p.Kill() } }
}
New-Item -ItemType Directory -Force "$tmp\ff" | Out-Null
$stim = [Collections.Generic.List[object]]::new()
$mon = $null
try {
  $fix = "`r`n# hostspd FX-09 fixture`r`n" + (($clients.Keys | % { "127.0.0.1 n-$_.hostspd.test" }) -join "`r`n")
  Add-Content -LiteralPath $hosts -Value $fix -Encoding ascii
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  logman start hostspd-fx09 -p '{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}' 0xffffffffffffffff 0xff -o "$Out\capture.etl" -ets | Out-Null
  $mon = Start-Process $exe -ArgumentList '--console', '--for', '600' -RedirectStandardOutput "$Out\monitor.out" -RedirectStandardError "$Out\monitor.err" -PassThru -WindowStyle Hidden
  Start-Sleep 3
  for ($r = 1; $r -le $Reps; $r++) {
    foreach ($c in $clients.Keys) {
      $n = "n-$c.hostspd.test"
      $t0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
      try { & $clients[$c] $n } catch { "client $c failed: $($_.Exception.Message)" | Add-Content "$Out\client-errors.txt" }
      $stim.Add([ordered]@{ ms = $t0; end = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds(); client = $c; name = $n; rep = $r })
      Start-Sleep -Milliseconds 500
    }
  }
  Start-Sleep 2
}
finally {
  if ($mon) { Stop-Process -Id $mon.Id -Force -ErrorAction SilentlyContinue }
  logman stop hostspd-poc -ets 2>&1 | Out-Null
  logman stop hostspd-fx09 -ets 2>&1 | Out-Null
  Get-Process msedge, chrome, firefox -ErrorAction SilentlyContinue | ? SessionId -eq 0 | Stop-Process -Force -ErrorAction SilentlyContinue
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  "hosts restored match=$((Get-FileHash $hosts).Hash -eq $baseline)" | Tee-Object "$Out\restore.txt"
}
$stim | % { $_ | ConvertTo-Json -Compress } | Set-Content "$Out\stimuli.jsonl" -Encoding utf8
Get-WinEvent -Path "$Out\capture.etl" -Oldest | % {
  $x = [xml]$_.ToXml(); $d = [ordered]@{}
  foreach ($e in $x.Event.EventData.Data) { $d[$e.Name] = $e.'#text' }
  $nm = "$($d['QueryName'])"
  if ($nm -notlike 'n-*.hostspd.test') { return }   # only our fixture names leave the lab
  [ordered]@{ ms = ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds(); id = $_.Id; v = $_.Version; pid = $_.ProcessId; data = $d } | ConvertTo-Json -Compress -Depth 4
} | Set-Content "$Out\events.jsonl" -Encoding utf8
