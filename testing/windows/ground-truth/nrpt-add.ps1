# Route only *.hostspd.test to the ground-truth server on the lab loopback. Idempotent.
param([string]$Server = '127.0.0.53')
if (-not (Get-DnsClientNrptRule | ? { $_.Comment -eq 'hostspd-LAB003' })) {
  Add-DnsClientNrptRule -Namespace '.hostspd.test' -NameServers $Server -Comment 'hostspd-LAB003'
}
Clear-DnsClientCache
