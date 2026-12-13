# FX-09b: browsers with their own DoH (Chrome policy secure mode, Firefox TRR mode 3), then a
# passive 5-minute capture of the machine's normal activity to count request shapes.
# Policies/prefs are set only for this run and removed in `finally`. Lab lock required.
param([Parameter(Mandatory)][string]$Out, [int]$PassiveSeconds = 300)
$ErrorActionPreference = 'Continue'
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$exe = 'C:\ProgramData\hostspd-poc\poc-hostspd-monitor.exe'
$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$ff = 'C:\Program Files\Mozilla Firefox\firefox.exe'
$pol = 'HKLM:\SOFTWARE\Policies\Google\Chrome'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts not at baseline' }
if (Test-Path $pol) { throw 'Chrome policy key already exists; not touching it' }
$tmp = Join-Path $Out 'profiles'; New-Item -ItemType Directory -Force "$tmp\ff" | Out-Null
Set-Content "$tmp\ff\user.js" @'
user_pref("network.trr.mode", 3);
user_pref("network.trr.uri", "https://mozilla.cloudflare-dns.com/dns-query");
'@
$mon = $null
try {
  Add-Content -LiteralPath $hosts -Value "`r`n127.0.0.1 doh-chrome.hostspd.test`r`n127.0.0.1 doh-firefox.hostspd.test" -Encoding ascii
  New-Item $pol -Force | Out-Null
  Set-ItemProperty $pol DnsOverHttpsMode 'secure'
  Set-ItemProperty $pol DnsOverHttpsTemplates 'https://cloudflare-dns.com/dns-query'
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  logman start hostspd-fx09b -p '{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}' 0xffffffffffffffff 0xff -o "$Out\doh.etl" -ets | Out-Null
  $mon = Start-Process $exe -ArgumentList '--console', '--for', '600' -RedirectStandardOutput "$Out\monitor.out" -RedirectStandardError "$Out\monitor.err" -PassThru -WindowStyle Hidden
  Start-Sleep 3
  foreach ($r in 1..3) {
    $p = Start-Process $chrome -ArgumentList '--headless=new','--disable-gpu','--no-first-run',"--user-data-dir=$tmp\chrome",'--dump-dom','http://doh-chrome.hostspd.test:9/' -PassThru -WindowStyle Hidden
    if (-not $p.WaitForExit(20000)) { $p.Kill() }
    $p = Start-Process $ff -ArgumentList '--headless','--no-remote','-profile',"$tmp\ff",'--screenshot',"$tmp\ff.png",'http://doh-firefox.hostspd.test:9/' -PassThru -WindowStyle Hidden
    if (-not $p.WaitForExit(25000)) { $p.Kill() }
    Add-Content "$Out\stimuli.txt" "rep $r done $([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
  }
  Start-Sleep 2
  logman stop hostspd-fx09b -ets | Out-Null
  Get-Process chrome, firefox -ErrorAction SilentlyContinue | ? SessionId -eq 0 | Stop-Process -Force
  # Did the browser fetch something for our names? Chrome's net-export is not used; the page
  # output tells whether the name resolved (connection refused on 127.0.0.1:9) or not.
  # Passive capture of normal activity (no stimuli from us).
  logman start hostspd-fx09p -p '{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}' 0x8000000000000000 4 -o "$Out\passive.etl" -ets | Out-Null
  Start-Sleep $PassiveSeconds
  logman stop hostspd-fx09p -ets | Out-Null
}
finally {
  if ($mon) { Stop-Process -Id $mon.Id -Force -ErrorAction SilentlyContinue }
  foreach ($s in 'hostspd-poc', 'hostspd-fx09b', 'hostspd-fx09p') { logman stop $s -ets 2>&1 | Out-Null }
  Get-Process chrome, firefox -ErrorAction SilentlyContinue | ? SessionId -eq 0 | Stop-Process -Force -ErrorAction SilentlyContinue
  Remove-Item $pol -Recurse -Force -ErrorAction SilentlyContinue
  if (-not (Get-ChildItem 'HKLM:\SOFTWARE\Policies\Google' -ErrorAction SilentlyContinue)) { Remove-Item 'HKLM:\SOFTWARE\Policies\Google' -Force -ErrorAction SilentlyContinue }
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  "hosts restored match=$((Get-FileHash $hosts).Hash -eq $baseline); chrome policy present=$(Test-Path $pol)" | Tee-Object "$Out\restore.txt"
}
# DoH part: our names only.
Get-WinEvent -Path "$Out\doh.etl" -Oldest | % {
  $x = [xml]$_.ToXml(); $d = [ordered]@{}; foreach ($e in $x.Event.EventData.Data) { $d[$e.Name] = $e.'#text' }
  if ("$($d['QueryName'])" -notlike 'doh-*.hostspd.test') { return }
  [ordered]@{ ms = ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds(); id = $_.Id; pid = $_.ProcessId; data = $d } | ConvertTo-Json -Compress -Depth 4
} | Set-Content "$Out\doh-events.jsonl" -Encoding utf8
# Passive part: aggregate request shapes per resolver request (QueryBlob); no names leave the lab.
$req = @{}
Get-WinEvent -Path "$Out\passive.etl" -Oldest | ? { $_.Id -in 3016, 3019 -and $_.Version -ge 2 } | % {
  $x = [xml]$_.ToXml(); $d = @{}; foreach ($e in $x.Event.EventData.Data) { $d[$e.Name] = $e.'#text' }
  $k = "$($d['ClientPID'])-$($d['QueryBlob'])"
  if (-not $req[$k]) { $req[$k] = @{ types = @{}; opts = [uint64]0; wire = $false; pid = $d['ClientPID'] } }
  if ($_.Id -eq 3019) { $req[$k].wire = $true; return }
  if ($req[$k].types.Count -eq 0) { $req[$k].opts = [uint64]$d['QueryOptions'] }  # caller's options: first lookup only
  $req[$k].types[$d['QueryType']] = 1
}
$shape = $req.Values | % {
  $t = $_.types.Keys -join '+'
  $s = if (($_.opts -band 0x8) -ne 0) { 'bypass-cache' } elseif ($_.types.Count -ge 2) { 'dual-family' } else { "single-family(t$t)" }
  $img = try { (Get-Process -Id $_.pid -ErrorAction Stop).ProcessName } catch { '<exited>' }
  [pscustomobject]@{ shape = $s; process = $img }
}
$shape | Group-Object shape | % { [ordered]@{ shape = $_.Name; requests = $_.Count } | ConvertTo-Json -Compress } | Set-Content "$Out\passive-shapes.jsonl" -Encoding utf8
$shape | Group-Object shape, process | Sort-Object Count -Descending | % { [ordered]@{ shape_process = $_.Name; requests = $_.Count } | ConvertTo-Json -Compress } | Set-Content "$Out\passive-shapes-by-process.jsonl" -Encoding utf8
