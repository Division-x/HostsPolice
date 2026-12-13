# Self-test of the battery's ETW session helpers (LAB-008) and of Invoke-Logged (LAB-009).
# Read-only except a temporary log folder and a 20 s child process, both removed.
#   powershell -NoProfile -ExecutionPolicy Bypass -File battery-selftest.ps1 [-Battery <path>]
# Exits 0 when every case passes. ASCII only (PowerShell 5.1).
param([string]$Battery = (Join-Path $PSScriptRoot 'battery.ps1'))
$p = $Battery
$errs=$null; $ast=[Management.Automation.Language.Parser]::ParseFile($p,[ref]$null,[ref]$errs)
"parse errors=" + $errs.Count
$ast.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -in 'Get-HostspdSessions','Wait-HostspdSession','Invoke-Logged' }, $true) | ForEach-Object { . ([scriptblock]::Create($_.Extent.Text)) }
$fails=0; function Check($name, $ok) { if (-not $ok) { $script:fails++ }; "{0} {1}" -f ($(if ($ok) {'PASS'} else {'FAIL'})), $name }
$ss = Get-HostspdSessions
Check "real logman: list without sentinel [$($ss -join ',')]" (-not ("$ss" -match 'logman-failed'))
$t=Get-Date; $f,$took,$l = Wait-HostspdSession 'hostspd-none' 3
Check ("missing session: not found after {0:N1} s" -f $took) ((-not $f) -and $took -ge 3)
function logman { $global:LASTEXITCODE = 5; 'Error: simulated' }
$t=Get-Date; $ss = Get-HostspdSessions; $d=((Get-Date)-$t).TotalSeconds
Check ("failing logman: [$($ss -join ',')] after {0:N1} s (3 tries)" -f $d) (($ss -join ',') -eq 'logman-failed:5')
Check "failing logman: -contains name is false" (-not ($ss -contains 'hostspd-detector'))
$f,$took,$l = Wait-HostspdSession 'hostspd-detector' 2
Check ("failing logman: wait not found, last [$($l -join ',')]") ((-not $f) -and ("$l" -match 'logman-failed'))
$before=@{sessions=''}; $after=@{sessions=(@('logman-failed:5') -join ',')}
$unlisted = @($before.sessions, $after.sessions | Where-Object { "$_" -match 'logman-failed' })
Check "restore: unlisted sessions detected" ($unlisted.Count -eq 1)
$before=@{sessions=''}; $after=@{sessions=''}
$unlisted = @($before.sessions, $after.sessions | Where-Object { "$_" -match 'logman-failed' })
Check "restore: normal empty lists not flagged" ($unlisted.Count -eq 0)
Remove-Item function:logman
# Invoke-Logged returns when its process exits, even if a descendant lingers (LAB-009: VCTIP.EXE),
# and returns that process's exit code.
$Src = $env:TEMP; $Logs = Join-Path $env:TEMP "hostspd-selftest-$PID"; New-Item -ItemType Directory -Force $Logs | Out-Null
$t=Get-Date; $rc = Invoke-Logged 'linger' 'cmd.exe' '/c start "" /b powershell -NoProfile -Command Start-Sleep 20 & exit 7'; $d=((Get-Date)-$t).TotalSeconds
Check ("lingering descendant: returned after {0:N1} s with exit $rc" -f $d) ($d -lt 10 -and $rc -eq 7)
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*Start-Sleep 20*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Remove-Item -Recurse -Force $Logs -ErrorAction SilentlyContinue
"failures=$fails"; exit [int]($fails -gt 0)
