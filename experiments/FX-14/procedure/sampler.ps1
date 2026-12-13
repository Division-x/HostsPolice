# FX-14 sampler (SYSTEM): every 10 s, the detector's state and the ETW session's loss counters.
# Log line: FILETIME <tab> service state <tab> service pid <tab> dnscache pid <tab> console
# identity (owner/test/none/other) <tab> explorer sessions <tab> ETW loss lines (logman, localized)
param([string]$Out, [string]$Stop, [string]$Service, [string]$Owner, [string]$Test)
while (-not (Test-Path $Stop)) {
  $s = Get-CimInstance Win32_Service -Filter "Name='$Service'"
  $d = (Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId
  $u = (Get-CimInstance Win32_ComputerSystem).UserName
  $who = if (-not $u) { 'none' } elseif ($u -eq $Owner) { 'owner' } elseif ($u -like "*\$Test") { 'test' } else { 'other' }
  $ex = (@(Get-Process explorer -ErrorAction SilentlyContinue).SessionId | Sort-Object) -join ','
  $loss = (@(logman query hostspd-dump -ets 2>&1 | Select-String -Pattern 'perdid|lost|Lost') | ForEach-Object { ($_.Line -replace '\s+', ' ').Trim() }) -join ' | '
  [IO.File]::AppendAllText($Out, "$([DateTime]::UtcNow.ToFileTimeUtc())`t$($s.State)`t$($s.ProcessId)`t$d`t$who`t$ex`t$loss`r`n")
  Start-Sleep 10
}
