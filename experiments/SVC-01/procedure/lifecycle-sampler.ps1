# SVC-01 sampler (SYSTEM): every 60 s, the service's state and resources (OD-08 soak).
# Log line: FILETIME <tab> state <tab> pid <tab> working set <tab> private bytes <tab> handles
#           <tab> dnscache pid <tab> console identity (owner/test/none/other)
param([string]$Out, [string]$Stop, [string]$Service, [string]$Owner, [string]$Test)
while (-not (Test-Path $Stop)) {
  $s = Get-CimInstance Win32_Service -Filter "Name='$Service'"
  $p = if ($s.ProcessId) { Get-Process -Id $s.ProcessId -ErrorAction SilentlyContinue }
  $d = (Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId
  $u = (Get-CimInstance Win32_ComputerSystem).UserName
  $who = if (-not $u) { 'none' } elseif ($u -eq $Owner) { 'owner' } elseif ($u -like "*\$Test") { 'test' } else { 'other' }
  [IO.File]::AppendAllText($Out, "$([DateTime]::UtcNow.ToFileTimeUtc())`t$($s.State)`t$($s.ProcessId)`t$($p.WorkingSet64)`t$($p.PrivateMemorySize64)`t$($p.HandleCount)`t$d`t$who`r`n")
  Start-Sleep 60
}
