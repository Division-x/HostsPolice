# DEP-01: is real-time ETW event loss visible to the consumer through each binding?
# Runs the PoC `--loss-probe` in three modes (raw windows-sys, ferrisetw, ferrisetw + lost-event
# GUID) with and without a slow callback, under a load of `localhost` lookups (no network
# traffic). The kernel's counters for the session are the ground truth.
# Lab lock required. Touches only: ETW session hostspd-dep01, its own load processes.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out,
      [int]$Secs = 20, [int]$Loaders = 4, [int]$Reps = 2)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null

# Initial state.
@{ build = (Get-CimInstance Win32_OperatingSystem).BuildNumber
   ubr = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').UBR
   exe_sha256 = (Get-FileHash $Exe).Hash
   hostspd_sessions_before = @(logman query -ets | Select-String 'hostspd') -join ';'
   started = (Get-Date).ToString('o') } | ConvertTo-Json -Compress | Set-Content "$Out\state-before.json"

# Cleanup, written before the procedure (lab protocol §5.3).
function Cleanup {
  Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" |
    Where-Object { $_.CommandLine -like '*hostspd-dep01-load*' } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  logman stop hostspd-dep01 -ets 2>&1 | Out-Null
}

function Start-Load([int]$seconds) {
  $cmd = "`$null='hostspd-dep01-load'; `$end=(Get-Date).AddSeconds($seconds); while((Get-Date) -lt `$end){ [Net.Dns]::GetHostAddresses('localhost') | Out-Null }"
  1..$Loaders | ForEach-Object {
    Start-Process powershell.exe -ArgumentList '-NoProfile', '-Command', $cmd -WindowStyle Hidden -PassThru
  }
}

try {
  foreach ($rep in 1..$Reps) {
    foreach ($spin in 0, 1000) {
      foreach ($mode in 'raw', 'ferris', 'ferris-lost') {
        $load = Start-Load ($Secs + 8)
        Start-Sleep 3
        $line = & $Exe --loss-probe $mode $Secs $spin 2>&1 | Out-String
        $load | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
        "{`"rep`":$rep,`"loaders`":$Loaders,`"secs`":$Secs,`"result`":$($line.Trim() | ConvertTo-Json -Compress)}" |
          Add-Content "$Out\results.jsonl"
        Start-Sleep 3
      }
    }
  }
} finally {
  Cleanup
  $left = @(logman query -ets | Select-String 'hostspd-dep01').Count
  $loaders = @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*hostspd-dep01-load*' }).Count
  "restore: hostspd-dep01 sessions=$left load processes=$loaders ok=$($left -eq 0 -and $loaders -eq 0)" | Tee-Object "$Out\restore.txt"
}
