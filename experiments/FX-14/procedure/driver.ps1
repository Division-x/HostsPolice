# FX-14 driver: resolve one hosts name once a second until the stop flag exists.
# Log line: FILETIME (UTC) <tab> seq <tab> ok <tab> pid <tab> session
param([string]$Name, [string]$Log, [string]$Stop)
$p = [Diagnostics.Process]::GetCurrentProcess()
$seq = 0
while (-not (Test-Path $Stop)) {
  $ok = 1
  try { [Net.Dns]::GetHostAddresses($Name) | Out-Null } catch { $ok = 0 }
  [IO.File]::AppendAllText($Log, "$([DateTime]::UtcNow.ToFileTimeUtc())`t$seq`t$ok`t$($p.Id)`t$($p.SessionId)`r`n")
  $seq++
  Start-Sleep -Milliseconds 1000
}
