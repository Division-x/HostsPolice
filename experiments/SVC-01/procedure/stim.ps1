# SVC-01 isolation stimulus: resolve one hosts fixture name 5 times (AF_UNSPEC via .NET) and
# record who did it. The record holds the SID: it stays on the lab (run.ps1 labels it).
param([string]$Name, [string]$Label, [string]$Dir)
1..5 | ForEach-Object { try { [System.Net.Dns]::GetHostAddresses($Name) | Out-Null } catch {}; Start-Sleep -Milliseconds 300 }
$id = [Security.Principal.WindowsIdentity]::GetCurrent()
"$Label|$Name|$($id.User.Value)|$((Get-Process -Id $PID).SessionId)" | Set-Content "$Dir\stim-$Label.txt"
