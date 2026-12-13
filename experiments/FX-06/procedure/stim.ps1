# Resolve one hosts fixture name 5 times (AF_UNSPEC via .NET) and record who did it.
param([string]$Name, [string]$Label)
$o = 'C:\ProgramData\hostspd-poc\out'
1..5 | % { try { [System.Net.Dns]::GetHostAddresses($Name) | Out-Null } catch {}; Start-Sleep -Milliseconds 300 }
"$Label pid=$PID session=$((Get-Process -Id $PID).SessionId) user=$([Security.Principal.WindowsIdentity]::GetCurrent().User.Value.Split('-')[-1]) elevated=$(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(544))" | Set-Content "$o\stim-$Label.txt"
