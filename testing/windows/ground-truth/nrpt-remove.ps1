# Remove the hostspd NRPT rule and stop the ground-truth server. Idempotent.
param([string]$PidFile = 'C:\AgentLab\Workspace\hostspd\FX-02\dns_server.pid')
Get-DnsClientNrptRule | ? { $_.Comment -eq 'hostspd-LAB003' } | % { Remove-DnsClientNrptRule -Name $_.Name -Force }
if (Test-Path $PidFile) { Stop-Process -Id (Get-Content $PidFile) -Force -ErrorAction SilentlyContinue; Remove-Item $PidFile }
Clear-DnsClientCache
"NRPT rules left: $((Get-DnsClientNrptRule | Measure-Object).Count); UDP/53 listeners: $((Get-NetUDPEndpoint -LocalPort 53 -ErrorAction SilentlyContinue | Measure-Object).Count)"
