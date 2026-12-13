$hosts = 'C:\Windows\System32\drivers\etc\hosts'; $o = 'C:\AgentLab\Workspace\hostspd\FX-09\run4'
New-Item -ItemType Directory -Force $o | Out-Null
$pol = 'HKLM:\SOFTWARE\Policies\Google\Chrome'
$py = 'C:\AgentLab\Tools\python\cpython-3.14.10-windows-x86_64-none\python.exe'
$srv = Start-Process $py -ArgumentList '-m','http.server','8099','--bind','127.0.0.1' -RedirectStandardError "$o\http.log" -PassThru -WindowStyle Hidden -WorkingDirectory $o
try {
  Add-Content -LiteralPath $hosts -Value "`r`n127.0.0.1 doh-chrome.hostspd.test" -Encoding ascii
  foreach ($mode in 'secure', 'off') {
    if ($mode -eq 'secure') { New-Item $pol -Force | Out-Null; Set-ItemProperty $pol DnsOverHttpsMode 'secure'; Set-ItemProperty $pol DnsOverHttpsTemplates 'https://cloudflare-dns.com/dns-query' }
    else { Remove-Item $pol -Recurse -Force }
    Start-Sleep 2; ipconfig /flushdns | Out-Null
    $p = Start-Process 'C:\Program Files\Google\Chrome\Application\chrome.exe' -ArgumentList '--headless=new','--disable-gpu','--no-first-run',"--user-data-dir=$o\chrome-$mode",'--dump-dom',"http://doh-chrome.hostspd.test:8099/?mode=$mode" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$o\dom-$mode.html"
    if (-not $p.WaitForExit(25000)) { $p.Kill() }
    Get-Process chrome -ErrorAction SilentlyContinue | ? SessionId -eq 0 | Stop-Process -Force
  }
} finally {
  Stop-Process -Id $srv.Id -Force
  Remove-Item $pol -Recurse -Force -ErrorAction SilentlyContinue
  if (-not (Get-ChildItem 'HKLM:\SOFTWARE\Policies\Google' -ErrorAction SilentlyContinue)) { Remove-Item 'HKLM:\SOFTWARE\Policies\Google' -Force -ErrorAction SilentlyContinue }
  Copy-Item C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts $hosts -Force; ipconfig /flushdns | Out-Null
  "hosts restored match=$((Get-FileHash $hosts).Hash -eq '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'); policy=$(Test-Path $pol)"
}
Get-Content "$o\http.log" | Select-String 'mode='
foreach ($m in 'secure','off') { "dom-$m bytes: $((Get-Item "$o\dom-$m.html").Length)" }
