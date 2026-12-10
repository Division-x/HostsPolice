# FX-23: DNS cache flush without a resolution API. See ../README.md.
# Run elevated on the lab with the lab lock held, the owner signed in at the console:
#   powershell -NoProfile -ExecutionPolicy Bypass -File run.ps1 -Out <new dir>
# For each method (ipconfig by absolute path, MSFT_DNSClientCache.Clear over CIM, the
# undocumented DnsFlushResolverCache export) and each token (this elevated one, and the console
# user's limited token through a scheduled task): prime the cache, flush, and record what is
# left, whether a hosts entry still resolves, and every other resolver setting before and after.
# One test entry (RFC 5737 / RFC 6761) is added to hosts in place (keeps the descriptor, FX-21)
# and removed at the end. ASCII only (PowerShell 5.1).
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$Hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$Baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
New-Item -ItemType Directory -Force $Out | Out-Null
if ((Get-FileHash $Hosts).Hash -ne $Baseline) { throw 'hosts not at baseline' }
$base = [IO.File]::ReadAllBytes($Hosts); $sddl = (Get-Acl $Hosts).Sddl
$Owner = (Get-CimInstance Win32_ComputerSystem).UserName
"case`tresult" | Set-Content "$Out\observations.tsv"
function Note([string]$c, [string]$r) { "$c`t$r" | Add-Content "$Out\observations.tsv"; [Console]::Out.WriteLine("$c :: $r") }
# The flush methods, as a script both tokens run (the limited one through a task).
$flush = @'
param([string]$Method, [string]$Result)
$ErrorActionPreference = 'Stop'
try {
    switch ($Method) {
        'ipconfig' { $o = & "$env:SystemRoot\System32\ipconfig.exe" /flushdns 2>&1; "exit=$LASTEXITCODE out=$((@($o) | Where-Object { "$_".Trim() } | ForEach-Object { "$_".Trim() }) -join ' ')" }
        'cim'      { $r = Invoke-CimMethod -Namespace root/StandardCimv2 -ClassName MSFT_DNSClientCache -MethodName Clear; "return=$($r.ReturnValue)" }
        'dnsapi'   { Add-Type 'using System.Runtime.InteropServices; public static class F23 { [DllImport("dnsapi.dll", SetLastError=true)] public static extern bool DnsFlushResolverCache(); }'; $ok = [F23]::DnsFlushResolverCache(); "ok=$ok err=$([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }
    }
} catch { "error $($_.Exception.Message -replace '\s+', ' ')" }
'@
# The elevated runs use the in-memory copy; the file is only for the limited task, which may
# write only to its own results folder (never to anything the elevated side runs).
$flushFile = "$Out\flush.ps1"; $flush | Set-Content $flushFile
$Lim = "$Out\limited"; New-Item -ItemType Directory -Force $Lim | Out-Null
icacls $Lim /grant "*S-1-5-32-545:(OI)(CI)M" | Out-Null
function Resolver {
    [ordered]@{
        dnscache  = [string](Get-Service Dnscache).Status
        servers   = (@(Get-DnsClientServerAddress -AddressFamily IPv4 | ForEach-Object { "$($_.InterfaceIndex)=$($_.ServerAddresses -join '+')" }) -join ';').GetHashCode()
        nrpt      = @(Get-DnsClientNrptRule).Count
        global    = ((Get-DnsClientGlobalSetting | Select-Object SuffixSearchList, UseDevolution, DevolutionLevel | ConvertTo-Json -Compress)).GetHashCode()
        doh       = @(Get-DnsClientDohServerAddress -ErrorAction SilentlyContinue).Count
        hosts     = (Get-FileHash $Hosts).Hash.Substring(0, 12)
    }
}
function Cache { $c = @(Get-DnsClientCache -ErrorAction SilentlyContinue); "entries=$($c.Count) test=$(@($c | Where-Object Entry -like '*.hostspd.test').Count) example=$(@($c | Where-Object Entry -like '*example.*').Count)" }
function Resolves([string]$n) { try { @([Net.Dns]::GetHostAddresses($n) | ForEach-Object { $_.IPAddressToString }) -join ',' } catch { '' } }
function Prime { $null = Resolves 'example.com'; $null = Resolves 'example.net'; $null = Resolves 'fx23-hosts.hostspd.test'; $null = Resolves 'fx23-missing.hostspd.test' }
function Run-Limited([string]$method) {
    $res = "$Lim\$method.txt"; Remove-Item $res -ErrorAction SilentlyContinue
    $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -Command `"& '$flushFile' -Method $method | Set-Content '$res'`""
    $p = New-ScheduledTaskPrincipal -UserId $Owner -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName 'hostspd-fx23' -Action $a -Principal $p -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force | Out-Null
    Start-ScheduledTask -TaskName 'hostspd-fx23'
    $t = Get-Date; while (-not (Test-Path $res) -and ((Get-Date) - $t).TotalSeconds -lt 30) { Start-Sleep -Milliseconds 300 }
    Start-Sleep -Milliseconds 300
    Unregister-ScheduledTask -TaskName 'hostspd-fx23' -Confirm:$false
    if (Test-Path $res) { (Get-Content $res) -join ' ' } else { 'no result' }
}
$os = Get-CimInstance Win32_OperatingSystem; $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Note 'env' "$($os.Caption) $($cv.DisplayVersion) $($os.BuildNumber).$($cv.UBR)"
try {
    [IO.File]::WriteAllBytes($Hosts, $base + [Text.Encoding]::ASCII.GetBytes("192.0.2.231 fx23-hosts.hostspd.test`r`n"))
    Start-Sleep -Milliseconds 500
    $r0 = Resolver; Note 'resolver before' (($r0.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' ')
    foreach ($tok in 'elevated', 'limited') {
        foreach ($m in 'ipconfig', 'cim', 'dnsapi') {
            Prime; $before = Cache
            $res = if ($tok -eq 'elevated') { & ([scriptblock]::Create($flush)) -Method $m } else { Run-Limited $m }
            Start-Sleep -Milliseconds 300
            $after = Cache
            $hostsOk = (Resolves 'fx23-hosts.hostspd.test') -eq '192.0.2.231'
            $r1 = Resolver; $diff = @($r0.Keys | Where-Object { $r0[$_] -ne $r1[$_] })
            Note "$m $tok" "result=[$res] cache_before=[$before] cache_after=[$after] hosts_entry_resolves_after=$hostsOk other_resolver_changes=[$($diff -join ',')]"
        }
    }
} catch {
    Note 'ERROR' "$($_.Exception.Message)"
} finally {
    Get-ScheduledTask -TaskName 'hostspd-fx23' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false
    [IO.File]::WriteAllBytes($Hosts, $base); & "$env:SystemRoot\System32\ipconfig.exe" /flushdns | Out-Null
    Note 'final' "hash_ok=$((Get-FileHash $Hosts).Hash -eq $Baseline) sd_identical=$((Get-Acl $Hosts).Sddl -eq $sddl) tasks=$(@(Get-ScheduledTask -TaskName 'hostspd-fx23' -ErrorAction SilentlyContinue).Count)"
}
