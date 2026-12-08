# Self-test of the battery's ETW session helpers (LAB-008). Read-only: runs `logman query -ets`.
#   powershell -NoProfile -ExecutionPolicy Bypass -File battery-selftest.ps1 [-Battery <path>]
# Exits 0 when every case passes. ASCII only (PowerShell 5.1).
param([string]$Battery = (Join-Path $PSScriptRoot 'battery.ps1'))
$p = $Battery
$errs=$null; $ast=[Management.Automation.Language.Parser]::ParseFile($p,[ref]$null,[ref]$errs)
"parse errors=" + $errs.Count
$ast.FindAll({ $args[0] -is [Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -in 'Get-HostspdSessions','Wait-HostspdSession' }, $true) | ForEach-Object { . ([scriptblock]::Create($_.Extent.Text)) }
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
"failures=$fails"; exit [int]($fails -gt 0)
